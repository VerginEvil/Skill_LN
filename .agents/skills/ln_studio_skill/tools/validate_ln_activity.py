#!/usr/bin/env python3
"""
LN Studio Four-Layer Activity & Component Validator (`validate` & `--fix`)

Audits an Activity or individual LN components across 4 verification layers:
  Layer 1: SCM .admin Registration, Read-Only Consistency & Activity Version Alignment
  Layer 2: XML Structure, Ecore Compliance & Session FormGroup Hierarchy Integrity
  Layer 3: Cross-Object Reference Integrity (Labels, Table Columns, Indexes, Menus)
  Layer 4: Static 4GL Script Verification & Object-Script Symbol Cross-Checking

By default, validate is strictly READ-ONLY.
When --fix is passed, safe non-destructive repairs are executed:
  - Auto-generate missing custom .lbl files
  - Synchronize .admin entries for untracked components
  - Never modifies or unlocks Read-Only files
"""

import argparse
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Dict, List, Optional, Set, Tuple, Union

from admin_sync import list_admin_components, scan_and_sync_activity, MANAGED_EXTENSIONS
from check_4gl_script import ScriptChecker, Diagnostic
from generate_ln_table import compact_tde_xml, generate_label_xml, has_multiline_outside_script
from ln_workspace_manager import detect_current_activity
from scm_guardrails import is_file_readonly, is_extension_component


VALID_DATATYPES = {1, 2, 3, 5, 6, 7, 9, 12, 14}


class ValidationReport:
    def __init__(self, target_path: Path):
        self.target_path = target_path
        self.diagnostics: List[Diagnostic] = []
        self.repaired_items: List[str] = []
        self.files_scanned = 0

    def add(self, file_path: str, line: int, col: int, severity: str, message: str, layer: int) -> None:
        diag = Diagnostic(file_path, line, col, severity, f"[Layer {layer}] {message}")
        self.diagnostics.append(diag)

    @property
    def errors(self) -> List[Diagnostic]:
        return [d for d in self.diagnostics if d.severity == "ERROR"]

    @property
    def warnings(self) -> List[Diagnostic]:
        return [d for d in self.diagnostics if d.severity == "WARNING"]


class ActivityValidator:
    def __init__(
        self,
        activity_path: Path,
        strict: bool = False,
        fix: bool = False,
        online: bool = False,
        probe_labels_fn=None,
        filter_patterns: Optional[List[str]] = None,
        target_files: Optional[List[Union[Path, str]]] = None,
    ):
        self.activity_path = activity_path.resolve()
        self.strict = strict
        self.fix = fix
        self.online = online
        self.probe_labels_fn = probe_labels_fn
        self.filter_patterns = [f.strip() for f in (filter_patterns or []) if f and f.strip()]
        self.target_files = [Path(f) for f in (target_files or []) if str(f).strip()]
        self.report = ValidationReport(self.activity_path)
        self.script_checker = ScriptChecker()

        # Cache of parsed components in activity
        self.tables: Dict[str, Dict[str, Any]] = {}
        self.sessions: Dict[str, Dict[str, Any]] = {}
        self.domains: Dict[str, Dict[str, Any]] = {}
        self.labels: Set[str] = set()
        self.reference_labels: Set[str] = set()
        self.server_labels: Set[str] = set()
        self.server_domains: Set[str] = set()
        self.server_components: Set[Tuple[str, str]] = set()
        self.libraries: Dict[str, Dict[str, Any]] = {}
        self.menus: Dict[str, Dict[str, Any]] = {}
        self.reports: Dict[str, Dict[str, Any]] = {}
        self.functions: Dict[str, Dict[str, Any]] = {}

        # Activity package detection
        self.packages: Set[str] = set()
        self._multiline_files: List[Path] = []
        self._command_labels: Set[str] = set()
        self._desc_labels: Set[str] = set()

    def run(self) -> ValidationReport:
        """Run all 4 validation layers."""
        self._discover_packages()

        # Pre-scan activity for index of all components
        self._index_activity_components()

        # Layer 1: SCM & Admin
        self._validate_layer1_scm()

        # Layer 2: XML & Structure
        self._validate_layer2_structure()

        # Layer 3: Cross references
        self._validate_layer3_cross_references()

        # Layer 4: 4GL scripts
        self._validate_layer4_scripts()

        if self._has_scope():
            self.report.diagnostics = [d for d in self.report.diagnostics if self._diag_matches_scope(d)]
            self._multiline_files = [p for p in self._multiline_files if self._path_matches_scope(p)]

        # Safe --fix execution if requested
        if self.fix:
            self._execute_safe_fixes()

        return self.report

    def _has_scope(self) -> bool:
        return bool(self.filter_patterns or self.target_files)

    def _path_matches_scope(self, candidate: Path) -> bool:
        if not self._has_scope():
            return True
        import fnmatch
        try:
            abs_cand = candidate.resolve()
        except OSError:
            abs_cand = candidate
        for tf in self.target_files:
            tf_path = tf if tf.is_absolute() else (self.activity_path / tf)
            try:
                if abs_cand == tf_path.resolve():
                    return True
            except OSError:
                if candidate == tf:
                    return True
        fname = candidate.name.lower()
        stem = candidate.stem.lower()
        try:
            rel = candidate.resolve().relative_to(self.activity_path).as_posix().lower()
        except Exception:
            rel = candidate.as_posix().lower()
        for pat in self.filter_patterns:
            p_low = pat.replace("\\", "/").lower()
            if fnmatch.fnmatch(fname, p_low) or fnmatch.fnmatch(stem, p_low) or fnmatch.fnmatch(rel, p_low):
                return True
        return False

    def _diag_matches_scope(self, diag: ValidationDiagnostic) -> bool:
        if not self._has_scope():
            return True
        p = Path(diag.file_path)
        if self._path_matches_scope(p):
            return True
        if p == self.activity_path or str(p).endswith(".admin"):
            msg_low = diag.message.lower()
            for tf in self.target_files:
                if tf.name.lower() in msg_low:
                    return True
            for pat in self.filter_patterns:
                needle = pat.strip("*").lower()
                if needle and needle in msg_low:
                    return True
        return False

    def _discover_packages(self) -> None:
        """Discover package directories inside activity."""
        for item in self.activity_path.iterdir():
            if item.is_dir() and not item.name.startswith("."):
                # Subdirs like 'table', 'session', 'label', 'menu' or package dirs like 'tx'
                sub_names = {sub.name for sub in item.iterdir() if sub.is_dir()}
                if sub_names & {"table", "session", "label", "menu", "library", "domain", ".admin"}:
                    self.packages.add(item.name.lower())

    def _index_activity_components(self) -> None:
        """Build in-memory cache of all components in activity for cross-reference checking."""
        for ext in MANAGED_EXTENSIONS:
            for p in self.activity_path.rglob(f"*{ext}"):
                if not p.is_file() or ".admin" in p.parts:
                    continue
                self.report.files_scanned += 1
                code = p.stem.lower()

                if ext == ".tbl":
                    self.tables[code] = self._parse_table_metadata(p)
                elif ext == ".ses":
                    self.sessions[code] = self._parse_session_metadata(p)
                elif ext == ".dmn":
                    self.domains[code] = {"path": p}
                elif ext == ".lbl":
                    self.labels.add(code)
                elif ext == ".lib":
                    self.libraries[code] = {"path": p}
                elif ext == ".mnu":
                    self.menus[code] = self._parse_menu_metadata(p)
                elif ext in (".rpt", ".rptdsrc"):
                    self.reports[code] = self._parse_report_metadata(p)
                elif ext in (".fnc", ".fun"):
                    self.functions[code] = {"path": p}

        # Also load workspace .reference/label/*.lbl for offline cross-package label validation
        ref_lbl_dir = self.activity_path.parent / ".reference" / "label"
        if ref_lbl_dir.is_dir():
            for p in ref_lbl_dir.glob("*.lbl"):
                if p.is_file():
                    self.reference_labels.add(p.stem.lower())

        if self.online or self.probe_labels_fn is not None:
            self._probe_online_labels()

    def _probe_online_labels(self) -> None:
        if self.probe_labels_fn is not None:
            for p in list(self.packages) + (["tc"] if "tc" not in self.packages else []):
                for row in self.probe_labels_fn(p) or []:
                    n = (row.get("name") if isinstance(row, dict) else str(row)).lower()
                    if n:
                        self.server_labels.add(n)
                        self.server_components.add(("label", n))
            return
        try:
            from ln_component_builder import get_server_client
            from ln_component_explorer import browse_components
            from ln_scm_engine import resolve_activity_scm_metadata, build_activity_context_xml

            meta = resolve_activity_scm_metadata(self.activity_path)
            dev_cp = meta.get("taskContext") or "ProjectServer"
            task_id = meta.get("taskName") or self.activity_path.name.split(" ")[0].strip("[]")
            context_xml = None
            if meta.get("labelUUID") or meta.get("baseVRC"):
                context_xml = build_activity_context_xml(
                    activity_name=task_id,
                    base_vrc=meta.get("baseVRC") or "B61O_a_ext",
                    connection_point=dev_cp,
                    activity_guid=meta.get("labelUUID") or task_id,
                    documentation=meta.get("taskDocumentation") or None,
                )

            client, _ = get_server_client(
                workspace_name=None,
                notify=False,
                auto_auth=False,
                target_activity=str(self.activity_path),
            )
            for p in list(self.packages) + (["tc"] if "tc" not in self.packages else []):
                for row in browse_components(client, package=p, comp_type="label", name_filter="%", connection_point=dev_cp, context_xml=context_xml):
                    n = (row.get("name") or "").lower()
                    if n:
                        self.server_labels.add(n)
                        self.server_components.add(("label", n))
                for row in browse_components(client, package=p, comp_type="domain", name_filter="%", connection_point=dev_cp, context_xml=context_xml):
                    n = (row.get("name") or "").lower()
                    if n:
                        self.server_domains.add(n)
                        self.server_components.add(("domain", n))
        except Exception as e:
            self.report.add(
                str(self.activity_path),
                1,
                1,
                "WARNING",
                f"--online server label probe failed: {e}",
                layer=3,
            )

    def _parse_table_metadata(self, path: Path) -> Dict[str, Any]:
        meta: Dict[str, Any] = {"path": path, "columns": set(), "indexes": []}
        try:
            tree = ET.parse(path)
            root = tree.getroot()
            meta["xml_root"] = root
            meta["table_code"] = root.findtext(".//{*}name") or path.stem
            meta["descriptionReference"] = root.findtext(".//{*}descriptionReference") or ""

            for col in root.findall(".//{*}Column"):
                cname = col.findtext("{*}name") or col.findtext("name")
                if cname:
                    meta["columns"].add(cname)
                    meta["columns"].add(f"{meta['table_code']}.{cname}")

            for idx in root.findall(".//{*}Index"):
                idx_cols = [
                    ic.findtext("{*}name") or ic.findtext("name")
                    for ic in idx.findall(".//{*}IndexColumn")
                    if (ic.findtext("{*}name") or ic.findtext("name"))
                ]
                meta["indexes"].append(idx_cols)
        except Exception as e:
            meta["error"] = str(e)
        return meta

    def _parse_session_metadata(self, path: Path) -> Dict[str, Any]:
        meta: Dict[str, Any] = {
            "path": path,
            "form_fields": set(),
            "form_field_names": [],
            "form_field_positions": [],
            "commands": set(),
            "form_commands_meta": [],
            "controller_tables": set(),
            "embedded_script": "",
            "groups": {},
        }
        try:
            tree = ET.parse(path)
            root = tree.getroot()
            meta["xml_root"] = root
            meta["session_code"] = root.findtext(".//{*}name") or path.stem
            meta["descriptionReference"] = root.findtext(".//{*}descriptionReference") or ""
            meta["controller_table"] = root.findtext(".//{*}ControllerTableRelationship/{*}toTable") or root.findtext(".//ControllerTableRelationship/toTable") or ""
            for tt in root.findall(".//{*}toTable"):
                if tt.text and tt.text.strip():
                    meta["controller_tables"].add(tt.text.strip().lower())
            expr_el = root.find(".//{*}expression")
            if expr_el is not None and expr_el.text:
                meta["embedded_script"] = expr_el.text

            for ff in root.findall(".//{*}FormField"):
                fn = ff.findtext("{*}fieldName") or ff.findtext("fieldName")
                fl = ff.findtext("{*}fieldLabel") or ff.findtext("fieldLabel")
                gid = (ff.findtext("{*}groupID") or ff.findtext("groupID") or "").strip()
                row = (ff.findtext("{*}rowScreenPosition") or ff.findtext("rowScreenPosition") or "").strip()
                col = (ff.findtext("{*}columnScreenPosition") or ff.findtext("columnScreenPosition") or "").strip()
                if fn:
                    meta["form_fields"].add(fn)
                    meta["form_field_names"].append(fn)
                    meta["form_field_positions"].append({"field": fn, "group": gid, "row": row, "col": col})
                if fl:
                    meta["form_fields"].add(fl)

            for cmd in root.findall(".//{*}FormCommand"):
                cn = cmd.findtext("{*}name") or cmd.findtext("name") or ""
                if cn:
                    meta["commands"].add(cn)
                meta["form_commands_meta"].append({
                    "name": cn,
                    "type": (cmd.findtext("{*}type") or cmd.findtext("type") or "").strip(),
                    "activationType": (cmd.findtext("{*}activationType") or cmd.findtext("activationType") or "").strip(),
                    "activationName": (cmd.findtext("{*}activationName") or cmd.findtext("activationName") or "").strip(),
                    "showAsButton": (cmd.findtext("{*}showAsButton") or cmd.findtext("showAsButton") or "").strip(),
                })

            for grp in root.findall(".//{*}FormGroup"):
                gn = grp.findtext("{*}groupID") or grp.findtext("groupID") or grp.findtext("{*}groupNumber") or grp.findtext("groupNumber")
                if gn:
                    meta["groups"][gn] = {
                        "parentGroup": grp.findtext("{*}parentGroup") or grp.findtext("parentGroup") or "",
                        "firstChildGroup": grp.findtext("{*}firstChildGroup") or grp.findtext("firstChildGroup") or "",
                        "nextGroup": grp.findtext("{*}nextGroup") or grp.findtext("nextGroup") or "",
                        "previousGroup": grp.findtext("{*}previousGroup") or grp.findtext("previousGroup") or "",
                    }
        except Exception as e:
            meta["error"] = str(e)
        return meta

    def _parse_menu_metadata(self, path: Path) -> Dict[str, Any]:
        meta: Dict[str, Any] = {"path": path, "choices": []}
        try:
            tree = ET.parse(path)
            root = tree.getroot()
            meta["xml_root"] = root
            for ch in root.findall(".//{*}MenuChoice"):
                meta["choices"].append({
                    "type": ch.findtext("{*}menuFieldType") or ch.findtext("menuFieldType"),
                    "target": (
                        ch.findtext("{*}menuFieldName")
                        or ch.findtext("menuFieldName")
                        or ch.findtext("{*}menuField")
                        or ch.findtext("menuField")
                    ),
                })
        except Exception as e:
            meta["error"] = str(e)
        return meta

    def _parse_report_metadata(self, path: Path) -> Dict[str, Any]:
        meta: Dict[str, Any] = {"path": path, "input_fields": [], "referenced_labels": set()}
        try:
            tree = ET.parse(path)
            root = tree.getroot()
            meta["xml_root"] = root
            meta["report_code"] = root.findtext(".//{*}name") or path.stem
            meta["descriptionReference"] = root.findtext(".//{*}descriptionReference") or ""
            dref = meta["descriptionReference"]
            if dref:
                meta["referenced_labels"].add(dref)

            for inp in root.findall(".//{*}InputField"):
                iname = inp.findtext("{*}name") or inp.findtext("name")
                idom = inp.findtext("{*}domain") or inp.findtext("domain")
                idref = inp.findtext("{*}descriptionReference") or inp.findtext("descriptionReference")
                meta["input_fields"].append({"name": iname, "domain": idom, "descriptionReference": idref})
                if idref:
                    meta["referenced_labels"].add(idref)

            for spec in root.findall(".//{*}ReportSpecial"):
                slbl = spec.findtext("{*}descriptionReference") or spec.findtext("descriptionReference") or spec.findtext("{*}label_code")
                if slbl:
                    meta["referenced_labels"].add(slbl)
        except Exception as e:
            meta["error"] = str(e)
        return meta

    # ----------------------------------------------------
    # Layer 1: SCM & Admin Validation
    # ----------------------------------------------------
    def _validate_layer1_scm(self) -> None:
        """Verify .admin registration, Read-Only consistency, and activity state."""
        admin_file = self.activity_path / ".admin"
        if not admin_file.exists():
            sev = "ERROR" if self.strict else "WARNING"
            self.report.add(str(self.activity_path), 1, 1, sev, "Activity missing .admin SCM file", layer=1)
            return

        try:
            registered_entries = list_admin_components(self.activity_path)
        except Exception as e:
            self.report.add(str(admin_file), 1, 1, "ERROR", f"Failed to parse .admin: {e}", layer=1)
            return

        registered_map = {entry["path"].replace("\\", "/"): entry for entry in registered_entries}

        # Check on-disk files against .admin
        disk_files: Set[str] = set()
        for p in self.activity_path.rglob("*"):
            if p.is_file() and p.suffix.lower() in MANAGED_EXTENSIONS:
                # Extension Modeler components (tx*, ess, est, etc.) are Read-Only "Get" mode in Studio.
                # Do not flag untracked or SCM check-out warnings for them.
                if is_extension_component(p):
                    continue

                rel = p.relative_to(self.activity_path).as_posix()
                disk_files.add(rel)

                if rel not in registered_map:
                    sev = "ERROR" if self.strict else "WARNING"
                    self.report.add(
                        str(p), 1, 1, sev,
                        f"Component '{rel}' exists on disk but is not registered in .admin.",
                        layer=1
                    )
                else:
                    entry = registered_map[rel]
                    is_ro = is_file_readonly(p)
                    if entry.get("isCreated") and not entry.get("isEverCheckedIn"):
                        ext = p.suffix.lower()
                        ctype = {
                            ".tbl": "table", ".ses": "session", ".dmn": "domain",
                            ".lib": "library", ".mnu": "menu", ".lbl": "label",
                            ".rpt": "report", ".rptdsrc": "report", ".msg": "message",
                            ".qst": "question", ".que": "question", ".fnc": "function",
                            ".fun": "function", ".add": "additional", ".bus": "businessobject",
                        }.get(ext, "")
                        stem = p.stem.lower()
                        has_online_probe = bool(self.server_labels or self.server_domains or self.server_components)
                        in_server = (ctype, stem) in self.server_components or (
                            ctype == "label" and stem in self.server_labels
                        ) or (
                            ctype == "domain" and stem in self.server_domains
                        )
                        if self.online and has_online_probe:
                            if not in_server:
                                self.report.add(
                                    str(p), 1, 1, "ERROR",
                                    f"[LOCAL-ONLY / NOT ON SERVER] Component '{rel}' (isCreated=True) was not found on server. Run 'skill-ln put-component' (DR_Create -> CheckOut -> Put).",
                                    layer=1,
                                )
                        else:
                            self.report.add(
                                str(p), 1, 1, "WARNING",
                                f"[LOCAL-ONLY / NOT YET DR_Create ON SERVER] Component '{rel}' exists only locally (isCreated=True). Run 'skill-ln put-component' before server/Eclipse validation.",
                                layer=1,
                            )
                    # If checked in, should normally be read-only
                    if not entry.get("isCheckedOut") and not is_ro:
                        pass  # Allow local modifications in working copy

        # Check missing disk files that are registered in .admin
        for rel_path in registered_map:
            # Extension Modeler components (tx*, ess, est, etc.) are Read-Only "Get" mode in Studio.
            # Do not flag missing-file errors for them.
            if is_extension_component(rel_path) or is_extension_component(self.activity_path / rel_path):
                continue
            if rel_path not in disk_files:
                self.report.add(
                    str(admin_file), 1, 1, "ERROR",
                    f"Component '{rel_path}' registered in .admin but not found on disk.",
                    layer=1
                )

    # ----------------------------------------------------
    # Layer 2: XML Structure & Ecore Compliance
    # ----------------------------------------------------
    def _validate_layer2_structure(self) -> None:
        """Validate XML root tag, Ecore datatype/facets, and Session FormGroup hierarchy."""
        for code, tdata in self.tables.items():
            path = tdata["path"]
            root = tdata.get("xml_root")
            if root is None:
                self.report.add(str(path), 1, 1, "ERROR", tdata.get("error", "Failed to parse XML"), layer=2)
                continue

            if not root.tag.endswith("Table"):
                self.report.add(str(path), 1, 1, "ERROR", f"Expected root <DR_Table>, found <{root.tag}>", layer=2)

            # Check columns & facets
            for col in root.findall(".//{*}Column"):
                cname = col.findtext("{*}name") or col.findtext("name") or "unknown"
                dtype_str = col.findtext(".//{*}nativeDatatype") or col.findtext(".//nativeDatatype")
                if not dtype_str or not dtype_str.isdigit():
                    self.report.add(str(path), 1, 1, "ERROR", f"Column '{cname}' missing valid nativeDatatype", layer=2)
                else:
                    dtype = int(dtype_str)
                    if dtype not in VALID_DATATYPES:
                        self.report.add(str(path), 1, 1, "ERROR", f"Column '{cname}' has invalid nativeDatatype {dtype}", layer=2)

            # Check indexes
            if not tdata.get("indexes"):
                self.report.add(str(path), 1, 1, "ERROR", "Table must define at least one <Index>", layer=2)

        # Validate Sessions & FormGroup Trees
        for code, sdata in self.sessions.items():
            path = sdata["path"]
            root = sdata.get("xml_root")
            if root is None:
                continue

            if not (root.tag.endswith("Session") or root.tag.endswith("Controller")):
                self.report.add(str(path), 1, 1, "ERROR", f"Expected root <DR_Session> or <DR_Controller>, found <{root.tag}>", layer=2)

            groups = sdata.get("groups", {})
            for gnum, ginfo in groups.items():
                parent = ginfo["parentGroup"]
                child = ginfo["firstChildGroup"]
                nxt = ginfo["nextGroup"]
                prev = ginfo["previousGroup"]

                if parent and parent != "0" and parent not in groups:
                    self.report.add(str(path), 1, 1, "ERROR", f"FormGroup {gnum} has non-existent parentGroup '{parent}'", layer=2)
                if child and child != "0" and child not in groups:
                    self.report.add(str(path), 1, 1, "ERROR", f"FormGroup {gnum} has non-existent firstChildGroup '{child}'", layer=2)
                if nxt and nxt != "0" and nxt not in groups:
                    self.report.add(str(path), 1, 1, "ERROR", f"FormGroup {gnum} has non-existent nextGroup '{nxt}'", layer=2)
                if prev and prev != "0" and prev not in groups:
                    self.report.add(str(path), 1, 1, "ERROR", f"FormGroup {gnum} has non-existent previousGroup '{prev}'", layer=2)

            for cmd in sdata.get("form_commands_meta", []):
                if cmd.get("showAsButton", "").lower() == "false" and (
                    cmd.get("type", "") in ("1", "user", "") or cmd.get("activationType", "") in ("5", "function", "")
                ):
                    self.report.add(
                        str(path), 1, 1, "WARNING",
                        f"FormCommand '{cmd.get('name', '')}' has <showAsButton>false</showAsButton>; dialog/user command may be hidden from toolbar.",
                        layer=2,
                    )

            seen_pos: Dict[Tuple[str, str, str], str] = {}
            for fp in sdata.get("form_field_positions", []):
                r, c, g, fn = fp.get("row", ""), fp.get("col", ""), fp.get("group", ""), fp.get("field", "")
                if r and r != "0" and c and c != "0":
                    key = (g, r, c)
                    if key in seen_pos and seen_pos[key] != fn:
                        self.report.add(
                            str(path), 1, 1, "WARNING",
                            f"FormField '{seen_pos[key]}' and '{fn}' overlap at row={r}, col={c} in groupID={g}.",
                            layer=2,
                        )
                    else:
                        seen_pos[key] = fn

            script_txt = sdata.get("embedded_script", "")
            if script_txt.strip():
                ctrl_tables = set(sdata.get("controller_tables", set()))
                if sdata.get("controller_table"):
                    ctrl_tables.add(sdata["controller_table"].lower())
                for fn in sdata.get("form_field_names", []):
                    f_low = fn.lower()
                    if not f_low or f_low == "label.only":
                        continue
                    is_tbl = "." in f_low and f_low.split(".", 1)[0] in ctrl_tables
                    if not is_tbl:
                        if not re.search(rf"\bextern\b[^\n]*\b{re.escape(f_low)}\b", script_txt, re.IGNORECASE):
                            self.report.add(
                                str(path), 1, 1, "WARNING",
                                f"Session FormField '{fn}' is not bound to a controller table and has no matching 'extern' declaration in embedded UI script.",
                                layer=3,
                            )
                for cmd in sdata.get("form_commands_meta", []):
                    if cmd.get("activationType", "") in ("5", "function") and cmd.get("activationName", ""):
                        act_name = cmd["activationName"]
                        if not re.search(rf"\bfunction\s+extern\b[^\n]*\b{re.escape(act_name)}\s*\(", script_txt, re.IGNORECASE):
                            self.report.add(
                                str(path), 1, 1, "WARNING",
                                f"FormCommand '{cmd.get('name', '')}' activationName '{act_name}' has no matching 'function extern' handler in embedded UI script.",
                                layer=3,
                            )

        # Report structure checks
        for code, rdata in self.reports.items():
            path = rdata["path"]
            root = rdata.get("xml_root")
            if root is None:
                continue
            if not root.tag.endswith("Report"):
                self.report.add(str(path), 1, 1, "ERROR", f"Expected root <DR_Report>, found <{root.tag}>", layer=2)

        # Single-line TDE XML check (Eclipse CMComponentProperties ClassCastException prevention)
        self._multiline_files = []
        for p in self.activity_path.rglob("*"):
            if not p.is_file() or p.suffix.lower() not in MANAGED_EXTENSIONS:
                continue
            if ".admin" in p.parts or ".metadata" in p.parts or is_extension_component(p):
                continue
            try:
                raw_txt = p.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            if "<" in raw_txt and has_multiline_outside_script(raw_txt):
                self._multiline_files.append(p)
                self.report.add(
                    str(p), 1, 1, "ERROR",
                    "Component XML must be single-line (no inter-tag whitespace/newlines outside CDATA/expression) for Eclipse CMComponentProperties compatibility.",
                    layer=2,
                )

    # ----------------------------------------------------
    # Layer 3: Cross-Object Reference Integrity
    # ----------------------------------------------------
    def _owner_pkg_for_path(self, comp_path: Path, comp_code: str) -> str:
        try:
            rel = comp_path.relative_to(self.activity_path)
            if rel.parts and rel.parts[0].lower() in self.packages:
                return rel.parts[0].lower()
        except Exception:
            pass
        return comp_code[:2].lower() if len(comp_code) >= 2 else ""

    def _validate_layer3_cross_references(self) -> None:
        """Verify label existence (modeling <pkg><fieldLabel> vs exact <descriptionReference>), table-column relationships, and index column validity."""
        # 1. Label cross-checks: (label_code, file_path, kind, owner_pkg)
        all_referenced_labels: Set[Tuple[str, str, str, str]] = set()

        for code, rdata in self.reports.items():
            opkg = self._owner_pkg_for_path(rdata["path"], code)
            for dref in rdata.get("referenced_labels", set()):
                all_referenced_labels.add((dref, str(rdata["path"]), "exact", opkg))

        for code, tdata in self.tables.items():
            opkg = self._owner_pkg_for_path(tdata["path"], code)
            dref = tdata.get("descriptionReference", "")
            if dref:
                self._desc_labels.add(dref.lower())
                all_referenced_labels.add((dref, str(tdata["path"]), "exact", opkg))

            root = tdata.get("xml_root")
            if root is not None:
                for col in root.findall(".//{*}Column"):
                    cdref = col.findtext("{*}descriptionReference") or col.findtext("descriptionReference")
                    if cdref:
                        all_referenced_labels.add((cdref, str(tdata["path"]), "exact", opkg))
                for idx in root.findall(".//{*}Index"):
                    idref = idx.findtext("{*}descriptionReference") or idx.findtext("descriptionReference")
                    if idref:
                        self._desc_labels.add(idref.lower())
                        all_referenced_labels.add((idref, str(tdata["path"]), "exact", opkg))

        for code, sdata in self.sessions.items():
            opkg = self._owner_pkg_for_path(sdata["path"], code)
            dref = sdata.get("descriptionReference", "")
            if dref:
                self._desc_labels.add(dref.lower())
                all_referenced_labels.add((dref, str(sdata["path"]), "exact", opkg))

            root = sdata.get("xml_root")
            if root is not None:
                for ff in root.findall(".//{*}FormField"):
                    fl = ff.findtext("{*}fieldLabel") or ff.findtext("fieldLabel")
                    if fl:
                        all_referenced_labels.add((fl, str(sdata["path"]), "field_label", opkg))
                for cmd in root.findall(".//{*}FormCommand"):
                    cl = cmd.findtext("{*}descriptionReference") or cmd.findtext("descriptionReference") or cmd.findtext("label_code")
                    if cl:
                        self._command_labels.add(cl.lower())
                        all_referenced_labels.add((cl, str(sdata["path"]), "exact", opkg))

        catalog = self.labels | self.reference_labels | self.server_labels
        for lbl_code, ref_path, kind, opkg in sorted(all_referenced_labels):
            lbl_lower = lbl_code.lower()
            if kind == "field_label":
                # Inherited base package 'tc' labels resolve without local pkg prefix unless overridden
                if lbl_lower.startswith("tc") and opkg != "tc":
                    if self.online or self.probe_labels_fn is not None:
                        if lbl_lower not in catalog and f"{opkg}{lbl_lower}" not in catalog:
                            self.report.add(
                                ref_path, 1, 1, "ERROR",
                                f"Referenced label '{lbl_code}' not found in server 'tc' or activity label catalog.",
                                layer=3,
                            )
                    continue

                prefixed = f"{opkg}{lbl_lower}" if opkg else lbl_lower
                found = (prefixed in catalog) or (lbl_lower in catalog)
                if not found:
                    self.report.add(
                        ref_path, 1, 1, "ERROR",
                        f"Referenced label '{prefixed}' (from fieldLabel '{lbl_code}') not found in activity label catalog.",
                        layer=3,
                    )
            else:
                is_local = any(lbl_lower.startswith(pkg) for pkg in self.packages)
                if is_local:
                    found = (lbl_lower in catalog) or any(
                        l == lbl_lower or l.endswith(lbl_lower) or lbl_lower.endswith(l) for l in catalog
                    )
                    if not found:
                        self.report.add(
                            ref_path, 1, 1, "ERROR",
                            f"Referenced label '{lbl_code}' not found in activity label catalog.",
                            layer=3,
                        )
                elif (self.online or self.probe_labels_fn is not None) and lbl_lower not in catalog:
                    self.report.add(
                        ref_path, 1, 1, "ERROR",
                        f"Referenced label '{lbl_code}' not found in activity or server label catalog.",
                        layer=3,
                    )

        # 2. Session controller table & form field cross-checks
        for code, sdata in self.sessions.items():
            ctrl_table = sdata.get("controller_table")
            if ctrl_table and ctrl_table in self.tables:
                table_cols = self.tables[ctrl_table]["columns"]
                for ff in sdata.get("form_fields", []):
                    if '.' in ff:
                        col_name = ff.split('.')[-1]
                        if ff not in table_cols and col_name not in table_cols:
                            self.report.add(
                                str(sdata["path"]), 1, 1, "WARNING",
                                f"Session FormField '{ff}' does not match any column in controller table '{ctrl_table}'.",
                                layer=3
                            )

        # 3. Table index column cross-checks
        for code, tdata in self.tables.items():
            cols = tdata.get("columns", set())
            for idx_cols in tdata.get("indexes", []):
                for ic in idx_cols:
                    if ic not in cols:
                        self.report.add(
                            str(tdata["path"]), 1, 1, "ERROR",
                            f"IndexColumn '{ic}' does not match any defined Column in table '{code}'.",
                            layer=3
                        )

        # 4. Menu choice targets
        for code, mdata in self.menus.items():
            for choice in mdata.get("choices", []):
                ctype = choice.get("type")
                target = (choice.get("target") or "").lower()
                if ctype == "1" and any(target.startswith(pkg) for pkg in self.packages):
                    if target not in self.sessions:
                        self.report.add(
                            str(mdata["path"]), 1, 1, "WARNING",
                            f"MenuChoice target session '{target}' not found in current activity.",
                            layer=3
                        )

        # 5. Report input domain cross-checks
        for code, rdata in self.reports.items():
            for inp in rdata.get("input_fields", []):
                dom = inp.get("domain") or ""
                if dom and any(dom.lower().startswith(pkg) for pkg in self.packages):
                    dom_base = dom.lower()
                    if dom_base not in self.domains:
                        self.report.add(
                            str(rdata["path"]), 1, 1, "WARNING",
                            f"Report input field '{inp.get('name')}' references unknown activity domain '{dom}'.",
                            layer=3
                        )

    # ----------------------------------------------------
    # Layer 4: Static 4GL Script Validation
    # ----------------------------------------------------
    def _validate_layer4_scripts(self) -> None:
        """Run static 4GL inspector (and Auditor4GL if available) on embedded <expression> scripts in .tbl, .ses, .lib, .rpt, .fnc."""
        auditor_inst = None
        online_dd_cache = None
        try:
            progguide_scripts = Path(__file__).resolve().parent.parent.parent / "erp-ln-progguide" / "scripts"
            if progguide_scripts.is_dir() and str(progguide_scripts) not in sys.path:
                sys.path.insert(0, str(progguide_scripts))
            from audit_4gl import Auditor4GL, DataDictionaryCache
            auditor_inst = Auditor4GL(skill_dir=progguide_scripts.parent, cloud_mode=False)
            if self.server_domains:
                online_dd_cache = DataDictionaryCache()
                for d in self.server_domains | set(self.domains.keys()):
                    online_dd_cache.domains[d] = {"name": d}
        except Exception:
            auditor_inst = None

        for comp_map, comp_type in [
            (self.tables, "table"),
            (self.sessions, "session"),
            (self.libraries, "library"),
            (self.reports, "report"),
            (self.functions, "function"),
        ]:
            for code, cdata in comp_map.items():
                path = cdata["path"]
                root = cdata.get("xml_root")
                if root is None:
                    try:
                        root = ET.parse(path).getroot()
                    except Exception:
                        continue

                expr = root.find(".//expression")
                if expr is not None and expr.text and expr.text.strip():
                    meta = {"type": comp_type, "file_path": str(path)}
                    if comp_type == "table":
                        meta["columns"] = cdata.get("columns", set())
                    elif comp_type == "session":
                        meta["form_fields"] = cdata.get("form_fields", set())
                        meta["commands"] = cdata.get("commands", set())
                    elif comp_type == "report":
                        meta["input_fields"] = {inp["name"] for inp in cdata.get("input_fields", []) if inp.get("name")}

                    diags = self.script_checker.check_script(
                        expr.text,
                        file_path=str(path),
                        owning_component=meta
                    )
                    seen_keys = set()
                    for d in diags:
                        seen_keys.add((d.line, d.severity, d.message))
                        self.report.add(d.file_path, d.line, d.col, d.severity, d.message, layer=4)

                    if auditor_inst is not None:
                        audit_mode = "dal2" if comp_type == "table" else "general"
                        a_diags = auditor_inst.audit_content(
                            expr.text,
                            file_path=str(path),
                            mode=audit_mode,
                            dd_cache=online_dd_cache,
                        )
                        for ad in a_diags:
                            if ad.severity == "INFO":
                                continue
                            k = (ad.line, ad.severity, ad.message)
                            if k not in seen_keys:
                                seen_keys.add(k)
                                self.report.add(ad.file_path, ad.line, ad.column, ad.severity, ad.message, layer=4)

    # ----------------------------------------------------
    # Safe Fixes Execution
    # ----------------------------------------------------
    def _default_app_and_version(self) -> Tuple[str, str]:
        m = re.search(r"\[([^\]]+)\]", self.activity_path.name)
        app = m.group(1) if m else "EXTce01108"
        ver = "B61O_a_ext"
        return app, ver

    def _execute_safe_fixes(self) -> None:
        """Compact writable multi-line XML, auto-create missing single-line .lbl files, and synchronize .admin entries."""
        # 0. Compact writable pretty-printed component XMLs
        for p in self._multiline_files:
            if p.exists() and not is_file_readonly(p):
                raw_txt = p.read_text(encoding="utf-8", errors="replace")
                compacted = compact_tde_xml(raw_txt)
                if compacted != raw_txt:
                    p.write_text(compacted, encoding="utf-8")
                    self.report.repaired_items.append(f"Compacted single-line XML: {p.name}")

        # 1. Missing labels
        missing_label_diags = [
            d for d in self.report.diagnostics
            if "Referenced label" in d.message and "not found in activity" in d.message
        ]
        app_code, ver_id = self._default_app_and_version()

        for d in missing_label_diags:
            m = re.search(r"Referenced label '([^']+)'", d.message)
            if not m:
                continue
            lbl_code = m.group(1).lower()

            pkg = None
            for p in self.packages:
                if lbl_code.startswith(p):
                    pkg = p
                    break
            if not pkg:
                continue

            lbl_dir = self.activity_path / pkg / "label"
            lbl_dir.mkdir(parents=True, exist_ok=True)
            lbl_file = lbl_dir / f"{lbl_code}.lbl"

            if not lbl_file.exists() and not is_file_readonly(lbl_file):
                lbl_ctx = 10 if lbl_code in self._command_labels else (2 if lbl_code in self._desc_labels else 1)
                xml_content = generate_label_xml(
                    name=lbl_code,
                    description=lbl_code,
                    version_id=ver_id,
                    application=app_code,
                    length=30,
                    context=lbl_ctx,
                )
                lbl_file.write_text(xml_content, encoding="utf-8")
                self.report.repaired_items.append(f"Auto-generated missing label: {lbl_file.name}")
                self.labels.add(lbl_code)

        # 2. Run .admin sync across activity
        sync_res = scan_and_sync_activity(self.activity_path)
        if sync_res.get("added"):
            self.report.repaired_items.append(
                f"Registered {len(sync_res['added'])} untracked component(s) in .admin"
            )


def validate_activity(
    activity_path: Path,
    strict: bool = False,
    fix: bool = False,
    online: bool = False,
    probe_labels_fn=None,
    filter_patterns: Optional[List[str]] = None,
    target_files: Optional[List[Union[Path, str]]] = None,
) -> ValidationReport:
    """Entrypoint function to validate an activity."""
    validator = ActivityValidator(
        activity_path,
        strict=strict,
        fix=fix,
        online=online,
        probe_labels_fn=probe_labels_fn,
        filter_patterns=filter_patterns,
        target_files=target_files,
    )
    return validator.run()


def main() -> None:
    parser = argparse.ArgumentParser(description="LN Studio Four-Layer Activity Validator")
    parser.add_argument("activity_path", nargs="?", type=Path, default=None,
                        help="Path to Activity folder (defaults to detected active activity)")
    parser.add_argument("--strict", action="store_true", help="Fail on warnings as well as errors")
    parser.add_argument("--fix", action="store_true", help="Perform safe non-destructive repairs (missing labels, admin sync)")
    parser.add_argument("--online", action="store_true", help="Probe server catalog via StudioComponent.GetBrowseList for unresolved labels")
    parser.add_argument("--filter", dest="filters", action="append", default=[], help="Filename or path glob filter (e.g. txinr*)")
    parser.add_argument("--files", nargs="+", default=[], help="Specific component file path(s) to report")
    parser.add_argument("--json", action="store_true", help="Output results in JSON format")
    args = parser.parse_args()

    act_path = args.activity_path
    if not act_path:
        act_info = detect_current_activity()
        if act_info and act_info.get("activity_path"):
            act_path = Path(act_info["activity_path"])
        else:
            print("Error: No activity path provided and none detected in workspace.", file=sys.stderr)
            sys.exit(1)

    if not act_path.exists():
        print(f"Error: Activity path does not exist: {act_path}", file=sys.stderr)
        sys.exit(1)

    validator = ActivityValidator(
        act_path,
        strict=args.strict,
        fix=args.fix,
        online=args.online,
        filter_patterns=args.filters,
        target_files=args.files,
    )
    report = validator.run()

    if args.json:
        out = {
            "activity_path": str(report.target_path),
            "files_scanned": report.files_scanned,
            "errors_count": len(report.errors),
            "warnings_count": len(report.warnings),
            "repaired_items": report.repaired_items,
            "diagnostics": [
                {
                    "file": d.file_path,
                    "line": d.line,
                    "col": d.col,
                    "severity": d.severity,
                    "message": d.message,
                }
                for d in report.diagnostics
            ]
        }
        print(json.dumps(out, indent=2))
    else:
        print(f"Validated Activity: {report.target_path}")
        print(f"Scanned {report.files_scanned} component file(s):")
        for d in report.diagnostics:
            print(f"  {d}")

        if report.repaired_items:
            print("\nSafe Repairs Applied:")
            for rep in report.repaired_items:
                print(f"  [REPAIRED] {rep}")

        print(f"\nSummary: {len(report.errors)} error(s), {len(report.warnings)} warning(s)")

    if report.errors or (args.strict and report.warnings):
        sys.exit(1)
    sys.exit(0)


if __name__ == "__main__":
    main()
