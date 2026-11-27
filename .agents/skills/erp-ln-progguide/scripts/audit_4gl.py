#!/usr/bin/env python3
"""
Standalone Baan 4GL & DAL Audit Engine (Semantic, Schema & AST Validator)

Statically audits Baan 4GL, DAL2, and UEDLL files against Infor LN Studio Build 0640
authoritative dictionaries, Data Dictionary Schema Cache (.ln_dd_cache.json),
CloudSuite Multi-Tenant restrictions, DAL2 contracts, and AST/Call-Graph transaction rules.

Upgraded Rules (ADR 0008):
- TBL001: Enforces `table t<tablename>` declaration in `declaration:` for all referenced tables.
- TBL002: Validates `<table>.<field>` references against `.ln_dd_cache.json` (with `--auto-fetch-dd`).
- DMN001: Validates `domain <domain_name>` declarations against `.ln_dd_cache.json` (with `--auto-fetch-dd`).
- SYN001: Pure-Python Tokenizer & Recursive-Descent AST block parser handling `#define` macros,
          comments (`|`), subqueries, and multi-line SQL (`select`/`selectdo`/`selectempty`/`selecteos`/`endselect`).
- CAV003: Intra-file Function Call Graph detecting direct and transitive nested transactions
          (calling a helper function containing `db.retry.point()` / `commit.transaction()` inside an active transaction).
- SQL008: Prohibits array subscripts or parentheses in SQL host variables (:ident(...)), preventing SQLState 42I03 Error 302.
- ARR002: Detects 1D domain string array declarations (domain <str_dmn> var(count)), enforcing 2D syntax 'string arr(len, count)'.

Zero external dependencies. Runs on pure Python 3.8+.
"""

import argparse
import difflib
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Set, Tuple, Union

SEVERITY_LEVELS = {"INFO": 0, "WARNING": 1, "ERROR": 2}

# Standard Bshell built-in table pseudo-fields valid on all LN tables
BSHELL_PSEUDO_FIELDS = {
    "_compnr",
    "record_len",
    "_index1",
    "_index2",
    "_index3",
    "_index4",
    "_index5",
    "_index6",
    "_index7",
    "_index8",
    "_index9",
    "_index10",
    "_index11",
    "_index12",
}

STD_EXTENSION_INCLUDES = {
    "bic_dal2",
    "bic_tableext",
    "bic_sessionext",
    "bic_text",
    "bic_interface",
    "bic_dam",
    "bic_view",
}

STD_FRAMEWORK_FUNCTIONS = {
    "get.extension.point.version",
    "ext.is.cdfs.of.ref.tables.selected",
    "ext.get.form.fields",
    "ext.get.session.indices",
    "ext.get.command.extensions",
    "ext.get.report.extensions",
    "ext.set.custom.field.values",
}


class Diagnostic:
    def __init__(
        self,
        file: str,
        line: int,
        column: int,
        severity: str,
        code: str,
        message: str,
        snippet: str = "",
    ):
        self.file = file
        self.line = line
        self.column = column
        self.severity = severity.upper()
        self.code = code
        self.message = message
        self.snippet = snippet.strip()

    @property
    def fix_suggestion(self) -> str:
        return self.message

    def to_dict(self) -> Dict[str, Any]:
        return {
            "file": self.file,
            "line": self.line,
            "column": self.column,
            "severity": self.severity,
            "code": self.code,
            "message": self.message,
            "snippet": self.snippet,
        }

    def __str__(self) -> str:
        prefix = f"[{self.severity}] {self.code} {self.file}:{self.line}:{self.column}: {self.message}"
        if self.snippet:
            return f"{prefix}\n       -> {self.snippet}"
        return prefix


# ============================================================================
# Data Dictionary Schema Cache (.ln_dd_cache.json) & Ecore XML Indexer
# ============================================================================


class DataDictionaryCache:
    """
    Manages `.ln_dd_cache.json` reading, updating, and Ecore XML parsing for
    Infor LN Tables (`.tbl`) and Domains (`.dmn`).
    """

    def __init__(self, cache_path: Optional[Path] = None, raw_data: Optional[Dict[str, Any]] = None):
        self.cache_path = Path(cache_path) if cache_path else None
        self.tables: Dict[str, Dict[str, Any]] = {}
        self.domains: Dict[str, Dict[str, Any]] = {}

        if raw_data is not None:
            self._ingest_dict(raw_data)
        elif self.cache_path and self.cache_path.exists():
            self.load(self.cache_path)

    @property
    def has_data(self) -> bool:
        return bool(self.tables or self.domains)

    def _ingest_dict(self, data: Dict[str, Any]) -> None:
        raw_tables = data.get("tables", {})
        if isinstance(raw_tables, dict):
            for tbl_name, tbl_info in raw_tables.items():
                t_key = tbl_name.lower().strip()
                if isinstance(tbl_info, list):
                    # Simplified format: {"tables": {"tcibd001": ["item", "dsca"]}}
                    self.tables[t_key] = {
                        "name": t_key,
                        "fields": {str(f).lower(): {"name": str(f).lower()} for f in tbl_info},
                        "indices": [],
                    }
                elif isinstance(tbl_info, dict):
                    raw_fields = tbl_info.get("fields", tbl_info.get("columns", {}))
                    fields_map: Dict[str, Dict[str, Any]] = {}
                    if isinstance(raw_fields, list):
                        for f in raw_fields:
                            if isinstance(f, dict):
                                fname = str(f.get("name", "")).lower()
                                if fname:
                                    fields_map[fname] = f
                            else:
                                fname = str(f).lower()
                                fields_map[fname] = {"name": fname}
                    elif isinstance(raw_fields, dict):
                        for fname, fmeta in raw_fields.items():
                            fields_map[fname.lower()] = fmeta if isinstance(fmeta, dict) else {"name": fname.lower()}
                    self.tables[t_key] = {
                        "name": t_key,
                        "description": tbl_info.get("description", ""),
                        "fields": fields_map,
                        "indices": tbl_info.get("indices", []),
                    }

        raw_domains = data.get("domains", {})
        if isinstance(raw_domains, list):
            for d in raw_domains:
                d_key = str(d).lower().strip()
                if d_key:
                    self.domains[d_key] = {"name": d_key}
        elif isinstance(raw_domains, dict):
            for d_name, d_info in raw_domains.items():
                d_key = d_name.lower().strip()
                self.domains[d_key] = d_info if isinstance(d_info, dict) else {"name": d_key}

    def load(self, path: Optional[Path] = None) -> None:
        target = Path(path) if path else self.cache_path
        if not target or not target.exists():
            return
        try:
            raw = json.loads(target.read_text(encoding="utf-8"))
            if isinstance(raw, dict):
                self._ingest_dict(raw)
        except Exception:
            pass

    def save(self, path: Optional[Path] = None) -> Optional[Path]:
        target = Path(path) if path else self.cache_path
        if not target:
            return None
        target.parent.mkdir(parents=True, exist_ok=True)
        payload = {
            "version": "1.0",
            "updated_at": datetime.now(timezone.utc).isoformat(),
            "tables": self.tables,
            "domains": self.domains,
        }
        target.write_text(json.dumps(payload, indent=2, ensure_ascii=False), encoding="utf-8")
        return target

    def has_table(self, table_name: str) -> bool:
        return table_name.lower() in self.tables

    def has_field(self, table_name: str, field_name: str) -> bool:
        t_key = table_name.lower()
        f_key = field_name.lower()
        if f_key in BSHELL_PSEUDO_FIELDS or re.match(r"^_index\d+$", f_key):
            return True
        if t_key not in self.tables:
            return False
        fields = self.tables[t_key].get("fields", {})
        return f_key in fields

    def has_domain(self, domain_name: str) -> bool:
        return domain_name.lower() in self.domains

    def get_field(self, table_name: str, field_name: str):
        t_key = table_name.lower()
        f_key = field_name.lower()
        if t_key not in self.tables:
            return None
        return self.tables[t_key].get("fields", {}).get(f_key)

    def get_domain(self, domain_name: str):
        d_key = domain_name.lower().strip()
        return self.domains.get(d_key)

    def update_table(
        self,
        table_name: str,
        fields: Dict[str, Any],
        indices: Optional[Any] = None,
        description: str = "",
    ) -> None:
        t_key = table_name.lower().strip()
        fields_map: Dict[str, Dict[str, Any]] = {}
        for fname, fmeta in fields.items():
            fields_map[fname.lower()] = fmeta if isinstance(fmeta, dict) else {"name": fname.lower()}
        self.tables[t_key] = {
            "name": t_key,
            "description": description,
            "fields": fields_map,
            "indices": indices if indices is not None else {},
        }

    def update_domain(
        self,
        domain_name: str,
        datatype: str = "string",
        length: Optional[int] = None,
        enum_values: Optional[List[str]] = None,
    ) -> None:
        d_key = domain_name.lower().strip()
        self.domains[d_key] = {
            "name": d_key,
            "datatype": datatype,
            "length": length,
            "enum_values": enum_values or [],
        }

    def index_xml_content(self, xml_content: str, hint_name: str = "") -> Optional[Dict[str, Any]]:
        """
        Parse a `.tbl` (`<DR_Table>`) or `.dmn` (`<DR_Domain>`) XML string and update
        in-memory cache. Supports both real Ecore (`<Column>/<datatype>/<name>`, `<Enumeration>`)
        and mock `<Field>` formats.
        """
        try:
            root = ET.fromstring(xml_content.strip())
        except ET.ParseError:
            return None

        for el in root.iter():
            if "}" in el.tag:
                el.tag = el.tag.split("}", 1)[1]

        root_tag = root.tag

        if root_tag == "DR_Table":
            tbl_name = (root.attrib.get("name") or root.findtext("name") or hint_name).strip().lower()
            if not tbl_name:
                return None
            desc = (root.findtext("description") or root.attrib.get("description") or "").strip()
            fields_map: Dict[str, Dict[str, Any]] = {}

            # 1. Real Ecore <Column> elements
            for col in root.findall(".//Column"):
                c_name = (col.attrib.get("name") or col.findtext("name") or "").strip().lower()
                if not c_name:
                    continue
                dt_node = col.find("datatype")
                dmn_name = ""
                native_dt = ""
                max_len = ""
                if dt_node is not None:
                    dmn_name = (dt_node.findtext("name") or dt_node.attrib.get("name") or "").strip()
                    native_dt = (dt_node.findtext("nativeDatatype") or dt_node.attrib.get("nativeDatatype") or "").strip()
                    for facet in dt_node.findall("Facet"):
                        if facet.findtext("type") == "maxLength":
                            max_len = facet.findtext("value") or ""
                if not dmn_name:
                    dmn_name = (col.attrib.get("domain") or col.findtext("domain") or "").strip()
                c_desc = (col.findtext("description") or col.attrib.get("description") or "").strip()
                is_mand = (col.findtext("isMandatory") or col.attrib.get("mandatory") or "false").lower() == "true"
                fields_map[c_name] = {
                    "name": c_name,
                    "domain": dmn_name,
                    "datatype": native_dt,
                    "maxLength": max_len,
                    "mandatory": is_mand,
                    "description": c_desc,
                }
                if dmn_name and dmn_name.lower() not in self.domains:
                    self.domains[dmn_name.lower()] = {
                        "name": dmn_name.lower(),
                        "datatype": native_dt,
                        "inferred_from_table": tbl_name,
                    }

            # 2. Legacy/mock <Field> elements
            for fld in root.findall(".//Field"):
                f_name = (fld.attrib.get("name") or fld.findtext("name") or "").strip().lower()
                if not f_name or f_name in fields_map:
                    continue
                dmn_name = (fld.attrib.get("domain") or fld.findtext("domain") or "").strip()
                native_dt = (fld.attrib.get("type") or fld.findtext("type") or "").strip()
                fields_map[f_name] = {
                    "name": f_name,
                    "domain": dmn_name,
                    "datatype": native_dt,
                    "mandatory": (fld.attrib.get("mandatory") or "false").lower() == "true",
                    "description": (fld.attrib.get("description") or fld.findtext("description") or "").strip(),
                }
                if dmn_name and dmn_name.lower() not in self.domains:
                    self.domains[dmn_name.lower()] = {
                        "name": dmn_name.lower(),
                        "datatype": native_dt,
                        "inferred_from_table": tbl_name,
                    }

            indices_list: List[Dict[str, Any]] = []
            for idx in root.findall(".//Index"):
                idx_name = (idx.attrib.get("name") or idx.findtext("name") or "").strip()
                is_pk = (idx.findtext("isPrimaryKey") or idx.attrib.get("primary") or "false").lower() == "true"
                is_uniq = (idx.findtext("isUnique") or idx.attrib.get("unique") or "false").lower() == "true"
                cols: List[str] = []
                for ic in idx.findall(".//IndexColumn"):
                    col_ref = (ic.findtext("column") or ic.attrib.get("column") or ic.attrib.get("name") or "").strip().lower()
                    if col_ref:
                        cols.append(col_ref)
                for mf in idx.findall(".//FieldRef"):
                    col_ref = (mf.attrib.get("name") or mf.text or "").strip().lower()
                    if col_ref:
                        cols.append(col_ref)
                indices_list.append({
                    "name": idx_name,
                    "primary": is_pk,
                    "unique": is_uniq,
                    "columns": cols,
                })

            entry = {
                "name": tbl_name,
                "description": desc,
                "fields": fields_map,
                "indices": indices_list,
            }
            self.tables[tbl_name] = entry
            return {"type": "table", "name": tbl_name, "entry": entry}

        elif root_tag == "DR_Domain":
            dmn_name = (root.attrib.get("name") or root.findtext("name") or hint_name).strip().lower()
            if not dmn_name:
                return None
            desc = (root.findtext("description") or root.attrib.get("description") or "").strip()
            dt_node = root.find("datatype")
            native_dt = ""
            facets: Dict[str, str] = {}
            if dt_node is not None:
                native_dt = (dt_node.findtext("nativeDatatype") or dt_node.attrib.get("nativeDatatype") or "").strip()
                for facet in dt_node.findall("Facet"):
                    ftype = (facet.findtext("type") or "").strip()
                    fval = (facet.findtext("value") or "").strip()
                    if ftype:
                        facets[ftype] = fval
            if not native_dt:
                native_dt = (root.attrib.get("type") or root.findtext("type") or "").strip()

            enums: Dict[str, Dict[str, Any]] = {}
            for en in root.findall(".//Enumeration"):
                e_name = (en.attrib.get("name") or en.findtext("name") or "").strip()
                if e_name:
                    enums[e_name] = {
                        "position": (en.findtext("position") or en.attrib.get("position") or "").strip(),
                        "description": (en.findtext("description") or en.attrib.get("description") or "").strip(),
                        "label": (en.findtext("descriptionReference") or "").strip(),
                    }
            for ev in root.findall(".//EnumValue"):
                e_name = (ev.attrib.get("name") or ev.attrib.get("const") or ev.findtext("name") or "").strip()
                if e_name and e_name not in enums:
                    enums[e_name] = {
                        "position": (ev.attrib.get("value") or "").strip(),
                        "description": (ev.attrib.get("description") or "").strip(),
                    }

            entry = {
                "name": dmn_name,
                "description": desc,
                "datatype": native_dt,
                "facets": facets,
                "enums": enums,
            }
            self.domains[dmn_name] = entry
            return {"type": "domain", "name": dmn_name, "entry": entry}

        return None

    def index_xml_file(self, xml_path: Path, save_cache: bool = True) -> Optional[Dict[str, Any]]:
        if not xml_path.exists():
            return None
        try:
            xml_text = xml_path.read_text(encoding="utf-8", errors="replace")
            res = self.index_xml_content(xml_text, hint_name=xml_path.stem)
            if res and save_cache and self.cache_path:
                self.save()
            return res
        except Exception:
            return None

    @staticmethod
    def _map_dd_txt_datatype(raw_dt: str) -> str:
        dt = re.sub(r"\s+", " ", raw_dt.strip().lower())
        if dt.startswith("utc"):
            return "14"
        if dt == "date":
            return "9"
        if dt.startswith("double"):
            return "2"
        if dt in ("long", "integer"):
            return "3"
        if dt in ("numeric", "float"):
            return "5"
        if dt.startswith("enum"):
            return "7"
        if dt == "byte":
            return "1"
        if dt in ("string", "multibyte", "multibyte string", "text"):
            return "6"
        return raw_dt.strip()

    def _merge_table_entry(
        self,
        tbl_name: str,
        fields_map: Dict[str, Dict[str, Any]],
        indices_map: Dict[str, List[str]],
        description: str = "",
    ) -> None:
        t_key = tbl_name.lower().strip()
        existing = self.tables.get(t_key)
        if not existing:
            self.tables[t_key] = {
                "name": t_key,
                "description": description,
                "fields": fields_map,
                "indices": indices_map,
            }
            return

        if description and not existing.get("description"):
            existing["description"] = description

        existing_fields = existing.setdefault("fields", {})
        if isinstance(existing_fields, dict):
            for f_key, f_meta in fields_map.items():
                if f_key not in existing_fields:
                    existing_fields[f_key] = f_meta
                else:
                    cur = existing_fields[f_key]
                    for k, v in f_meta.items():
                        if v not in (None, "", []):
                            if k not in cur or cur[k] in (None, ""):
                                cur[k] = v

        if indices_map:
            existing_indices = existing.get("indices")
            if isinstance(existing_indices, dict):
                for idx_k, cols in indices_map.items():
                    if idx_k not in existing_indices or not existing_indices[idx_k]:
                        existing_indices[idx_k] = cols
            elif not existing_indices:
                existing["indices"] = indices_map

    def _merge_domain_if_missing(self, dmn_name: str, datatype: str, length: str = "") -> None:
        d_key = dmn_name.lower().strip()
        if not d_key or d_key == "not applicab":
            return
        if d_key not in self.domains:
            entry: Dict[str, Any] = {"name": d_key, "datatype": datatype}
            if length:
                entry["length"] = length
            self.domains[d_key] = entry
        elif datatype and not self.domains[d_key].get("datatype"):
            self.domains[d_key]["datatype"] = datatype

    def ingest_dd_txt_content(self, text: str, source_name: str = "") -> Optional[Dict[str, Any]]:
        """
        Parse an Infor LN `ttadv4420m000` Table Definition `.txt` dump or `*-cdf.txt`
        Customer Defined Fields report and merge non-destructively into the cache.
        """
        lines = text.splitlines()
        is_cdf = "customer defined fields" in text.lower() or source_name.lower().endswith("-cdf.txt")

        if is_cdf:
            tbl_name = ""
            tbl_desc = ""
            fields_map: Dict[str, Dict[str, Any]] = {}
            re_cdf_tbl = re.compile(r"^\s*Table\s*:\s*([a-z]{5}\d{3})\b\s*(.*)$", re.IGNORECASE)
            re_cdf_row = re.compile(
                r"^\s*([a-z][a-z0-9_]*)\s*\[\s*\d+\s*\]\s+.*?\s+(Yes|No)\s+(Yes|No)\s+(Yes|No)\s+(Yes|No)\s+"
                r"(String|Date|UTC\s*Date(?:/Time|/)?|Numeric|Double|Long|Integer|Enumerate|Text|Multibyte(?:\s+String)?|Boolean)\s+"
                r"([a-z]{2})\s+([a-z0-9_.]+)\s+(Yes|No)\s+(Yes|No)\s+(Yes|No)\b",
                re.IGNORECASE,
            )
            for line in lines:
                m_t = re_cdf_tbl.match(line)
                if m_t:
                    tbl_name = m_t.group(1).lower()
                    tbl_desc = m_t.group(2).strip()
                    continue
                m_r = re_cdf_row.match(line)
                if m_r:
                    raw_field = m_r.group(1).lower()
                    f_name = raw_field if raw_field.startswith("cdf_") else f"cdf_{raw_field}"
                    dt_code = self._map_dd_txt_datatype(m_r.group(6))
                    dmn = f"{m_r.group(7).lower()}{m_r.group(8).lower()}"
                    fields_map[f_name] = {
                        "name": f_name,
                        "domain": dmn,
                        "datatype": dt_code,
                        "mandatory": False,
                    }
                    self._merge_domain_if_missing(dmn, dt_code)
            if not tbl_name or not fields_map:
                return None
            self._merge_table_entry(tbl_name, fields_map, {}, tbl_desc)
            return {"type": "cdf", "table": tbl_name, "fields": len(fields_map)}

        # Standard Table Definition dump (ttadv4420m000)
        tbl_name = ""
        tbl_desc = ""
        fields_map = {}
        combined_children: Dict[str, List[str]] = {}
        indices_map: Dict[str, List[str]] = {}
        current_combined: Optional[str] = None
        in_index_section = False

        re_tbl_hdr = re.compile(
            r"^\s*Table\s*:\s*([a-z]{2})\s+([a-z]{3})\s+(\d{3})\b\s*(.*)$",
            re.IGNORECASE,
        )
        re_field_row = re.compile(
            r"^\s*\d+\s+([a-z][a-z0-9_]*)\s+(.*?)\s+([a-z]{2}[a-z0-9_.]+)\s+"
            r"(UTC\s*Date(?:/Time|/)?|Multibyte(?:\s+String)?|Integer|String|Enumerate|Double|Long|Text|Date|Byte|Numeric|Float|Boolean)\s+"
            r"(?:\d+\s+)?(\d+)\s+(Yes|No)\s+(Yes|No)\b",
            re.IGNORECASE,
        )
        re_combined_row = re.compile(r"^\s*\d+\s+(cmb[a-z0-9_]*)\s+Not\s+applicab", re.IGNORECASE)
        re_child_row = re.compile(r"^\s+([a-z][a-z0-9_]*)\s+Child\s+Field\b", re.IGNORECASE)
        re_idx_row = re.compile(r"^\s*(\d+)\s+(.+?)\s+(Yes|No)\s+(Yes|No)\s*$", re.IGNORECASE)

        for line in lines:
            if not tbl_name:
                m_t = re_tbl_hdr.match(line)
                if m_t:
                    tbl_name = f"{m_t.group(1)}{m_t.group(2)}{m_t.group(3)}".lower()
                    desc_raw = re.sub(r"\s+Update\s+Reference\s+Message.*$", "", m_t.group(4), flags=re.IGNORECASE)
                    tbl_desc = desc_raw.strip()
                    continue

            if re.match(r"^\s*Index\s+Description\s+Index\s+Parts\b", line, re.IGNORECASE):
                in_index_section = True
                current_combined = None
                continue

            if in_index_section:
                m_idx = re_idx_row.match(line)
                if m_idx:
                    idx_num = m_idx.group(1)
                    mid_tokens = m_idx.group(2).strip().split()
                    parts_rev: List[str] = []
                    known_names = set(fields_map.keys()) | set(combined_children.keys())
                    for tok in reversed(mid_tokens):
                        tok_low = tok.lower()
                        if tok_low in known_names:
                            parts_rev.append(tok_low)
                        else:
                            break
                    expanded: List[str] = []
                    for part in reversed(parts_rev):
                        if part in combined_children:
                            expanded.extend(combined_children[part])
                        else:
                            expanded.append(part)
                    if expanded:
                        indices_map[idx_num] = expanded
                continue

            m_child = re_child_row.match(line)
            if m_child and current_combined:
                combined_children.setdefault(current_combined, []).append(m_child.group(1).lower())
                continue

            m_cmb = re_combined_row.match(line)
            if m_cmb:
                current_combined = m_cmb.group(1).lower()
                combined_children.setdefault(current_combined, [])
                continue

            m_fld = re_field_row.match(line)
            if m_fld:
                current_combined = None
                f_name = m_fld.group(1).lower()
                f_desc = m_fld.group(2).strip()
                dmn = m_fld.group(3).lower()
                dt_code = self._map_dd_txt_datatype(m_fld.group(4))
                phys_len = m_fld.group(5)
                mand = m_fld.group(6).lower() == "yes"
                fields_map[f_name] = {
                    "name": f_name,
                    "domain": dmn,
                    "datatype": dt_code,
                    "maxLength": phys_len,
                    "mandatory": mand,
                    "description": f_desc,
                }
                self._merge_domain_if_missing(dmn, dt_code, phys_len)

        if not tbl_name or not fields_map:
            return None
        self._merge_table_entry(tbl_name, fields_map, indices_map, tbl_desc)
        return {"type": "table", "table": tbl_name, "fields": len(fields_map), "indices": len(indices_map)}

    def ingest_dd_txt_dir(self, dd_dir: Path) -> Dict[str, int]:
        """Parse all `*.txt` and `*-cdf.txt` Data Dictionary dumps in `dd_dir`."""
        target_dir = Path(dd_dir)
        tables_count = 0
        cdf_count = 0
        if not target_dir.exists() or not target_dir.is_dir():
            return {"tables_imported": 0, "cdf_imported": 0}

        # Process base table dumps first, then *-cdf.txt so CDF fields merge onto base tables
        txt_files = sorted(target_dir.glob("*.txt"), key=lambda p: (1 if p.name.lower().endswith("-cdf.txt") else 0, p.name.lower()))
        for txt_path in txt_files:
            try:
                content = txt_path.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            res = self.ingest_dd_txt_content(content, source_name=txt_path.name)
            if res:
                if res.get("type") == "cdf":
                    cdf_count += 1
                else:
                    tables_count += 1
        return {"tables_imported": tables_count, "cdf_imported": cdf_count}


# ============================================================================
# Lightweight Pure-Python Tokenizer & Recursive-Descent AST Parser (SYN001 & CAV003)
# ============================================================================


@dataclass
class Token4GL:
    kind: str  # 'WORD', 'LBRACE', 'RBRACE', 'LPAREN', 'RPAREN', 'COLON', 'ASSIGN', 'DIRECTIVE', 'SYMBOL'
    value: str
    line: int
    column: int
    raw_line: str = ""


@dataclass
class FunctionASTNode:
    name: str
    line: int
    end_line: int = 0
    return_type: str = ""
    params: str = ""
    direct_tx_calls: List[Tuple[str, int, int, str]] = field(default_factory=list)
    direct_with_old_calls: List[Tuple[str, int, int, str]] = field(default_factory=list)
    callees: List[Tuple[str, int, int, str]] = field(default_factory=list)
    calls_inside_tx: List[Tuple[str, int, int, str, int]] = field(default_factory=list)
    nested_tx_starts: List[Tuple[str, int, int, str, int]] = field(default_factory=list)


class ASTParser4GL:
    """
    Zero-dependency pure-Python tokenizer & recursive-descent block/AST analyzer for Baan 4GL.
    Handles:
    - Preprocessor `#define` macros (including multi-line `\\` continuations)
    - Pipe comments (`|`) and string literals (`"..."`, `'...'`)
    - Multi-line `dllusage ... enddllusage` and `functionusage ... endfunctionusage`
    - Multi-line Embedded SQL (`select ... selectdo ... selectempty ... selecteos ... endselect`)
      while ignoring SQL subqueries inside parentheses `where exists (select ...)`
    - Control blocks (`if`/`endif`, `for =`/`endfor`, `while`/`endwhile`, `repeat`/`until`, `on case`/`endcase`)
    - Intra-file Function Call Graph and transaction state tracking for `CAV003`
    """

    def __init__(self, content: str, file_path: str = "<stdin>"):
        self.content = content
        self.file_path = file_path
        self.raw_lines = content.splitlines()
        self.cleaned_lines: List[str] = []
        self.tokens: List[Token4GL] = []
        self.diagnostics: List[Diagnostic] = []
        self.functions: Dict[str, FunctionASTNode] = {}

    def preprocess_and_tokenize(self) -> List[str]:
        """
        Strip comments, string literals, doc blocks, and preprocessor `#define` bodies,
        producing both cleaned code lines and a structured token stream.
        """
        in_multiline_doc = False
        in_define_continuation = False
        self.cleaned_lines = []
        self.tokens = []

        for line_no, raw_line in enumerate(self.raw_lines, start=1):
            stripped_lower = raw_line.strip().lower()

            # Multi-line doc blocks
            if in_multiline_doc:
                self.cleaned_lines.append("")
                if "enddllusage" in stripped_lower or "endfunctionusage" in stripped_lower:
                    in_multiline_doc = False
                continue

            if stripped_lower.startswith("dllusage") or stripped_lower.startswith("functionusage"):
                self.cleaned_lines.append("")
                in_multiline_doc = True
                continue

            # Strip strings and pipe comments first
            code_line, _ = strip_4gl_comments_and_strings(raw_line, False)
            code_stripped = code_line.strip()

            # Handle multi-line #define continuations so macro expansion bodies don't corrupt AST blocks
            if in_define_continuation:
                self.cleaned_lines.append("")
                if not code_stripped.endswith("\\"):
                    in_define_continuation = False
                continue

            if re.match(r"^\s*#\s*(define|pragma|ident|ifdef|ifndef|elif|else|endif|undef)\b", code_line, re.IGNORECASE):
                if code_stripped.endswith("\\"):
                    in_define_continuation = True
                self.cleaned_lines.append("")
                continue

            self.cleaned_lines.append(code_line)

            # Check #context_on / #context_off directives
            m_ctx_on = re.match(r'^\s*#context_on\s*(?:["\']([^"\']+)["\'])?', raw_line, re.IGNORECASE)
            if m_ctx_on:
                ctx_name = m_ctx_on.group(1) or "unknown"
                self.tokens.append(Token4GL("DIRECTIVE", f"#context_on:{ctx_name}", line_no, 1, raw_line))
                continue
            if re.match(r"^\s*#context_off\b", raw_line, re.IGNORECASE):
                self.tokens.append(Token4GL("DIRECTIVE", "#context_off", line_no, 1, raw_line))
                continue
            if re.match(r"^\s*#include\b", raw_line, re.IGNORECASE):
                continue

            # Tokenize cleaned line
            token_pattern = re.compile(
                r"(\{|\}|\(|\)|:=|==|<>|<=|>=|=|:|,|;|\b[a-zA-Z_][a-zA-Z0-9_.]*\b)"
            )
            for match in token_pattern.finditer(code_line):
                val = match.group(0)
                col = match.start() + 1
                if val == "{":
                    kind = "LBRACE"
                elif val == "}":
                    kind = "RBRACE"
                elif val == "(":
                    kind = "LPAREN"
                elif val == ")":
                    kind = "RPAREN"
                elif val == ":":
                    kind = "COLON"
                elif val in ("=", ":="):
                    kind = "ASSIGN"
                elif val[0].isalpha() or val[0] == "_":
                    kind = "WORD"
                else:
                    kind = "SYMBOL"
                self.tokens.append(Token4GL(kind, val, line_no, col, raw_line))

        return self.cleaned_lines

    def parse(self) -> Tuple[List[Diagnostic], Dict[str, FunctionASTNode]]:
        """
        Run recursive-descent / state-machine AST verification for block balance (SYN001)
        and build intra-file FunctionASTNodes for Call Graph transaction analysis (CAV003).
        """
        if not self.cleaned_lines and self.raw_lines:
            self.preprocess_and_tokenize()

        block_stack: List[Tuple[str, int, str]] = []  # (block_type, line_no, extra_state)
        context_stack: List[Tuple[str, int]] = []
        brace_stack: List[Tuple[str, int]] = []

        paren_depth = 0
        current_func: Optional[FunctionASTNode] = None
        tx_active_since_line: Optional[int] = None

        n = len(self.tokens)
        i = 0

        while i < n:
            tok = self.tokens[i]
            val_lower = tok.value.lower()

            # 1. Directives (#context_on / #context_off)
            if tok.kind == "DIRECTIVE":
                if tok.value.startswith("#context_on:"):
                    ctx_name = tok.value.split(":", 1)[1]
                    if context_stack:
                        parent_type, parent_line = context_stack[-1]
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                f"Nested '#context_on' is not allowed: block '{ctx_name}' opened inside '{parent_type}' (line {parent_line}).",
                                tok.raw_line,
                            )
                        )
                    context_stack.append((f'#context_on "{ctx_name}"', tok.line))
                elif tok.value == "#context_off":
                    if not context_stack:
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched '#context_off' without corresponding '#context_on'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        context_stack.pop()
                i += 1
                continue

            # 2. Parentheses tracking (used to distinguish SQL subqueries `(select ...)` from top-level `select`)
            if tok.kind == "LPAREN":
                paren_depth += 1
                i += 1
                continue
            if tok.kind == "RPAREN":
                paren_depth = max(0, paren_depth - 1)
                i += 1
                continue

            # 3. Curly Braces & Function body tracking
            if tok.kind == "LBRACE":
                brace_stack.append(("{", tok.line))
                i += 1
                continue
            if tok.kind == "RBRACE":
                if not brace_stack:
                    self.diagnostics.append(
                        Diagnostic(
                            self.file_path,
                            tok.line,
                            tok.column,
                            "ERROR",
                            "SYN001",
                            "Unmatched closing brace '}'.",
                            tok.raw_line,
                        )
                    )
                else:
                    brace_stack.pop()
                    if current_func and not brace_stack:
                        current_func.end_line = tok.line
                        current_func = None
                        tx_active_since_line = None
                i += 1
                continue

            # 4. Function Declarations: `function [extern] [<type>] <name>(...)`
            if tok.kind == "WORD" and val_lower == "function" and not brace_stack:
                # Look ahead for function name before `(`
                j = i + 1
                words_before_paren: List[Token4GL] = []
                while j < n and self.tokens[j].kind == "WORD" and self.tokens[j].line == tok.line:
                    words_before_paren.append(self.tokens[j])
                    j += 1
                if words_before_paren and j < n and self.tokens[j].kind == "LPAREN":
                    fn_tok = words_before_paren[-1]
                    fn_name = fn_tok.value.lower()
                    fn_node = FunctionASTNode(name=fn_name, line=tok.line)
                    self.functions[fn_name] = fn_node
                    current_func = fn_node
                    tx_active_since_line = None
                i += 1
                continue

            # 5. Control & SQL Block Keywords
            if tok.kind == "WORD":
                # ON CASE
                if val_lower == "on" and i + 1 < n and self.tokens[i + 1].kind == "WORD" and self.tokens[i + 1].value.lower() == "case":
                    block_stack.append(("case", tok.line, "open"))
                    i += 2
                    continue

                if val_lower == "endcase":
                    if not block_stack or block_stack[-1][0] != "case":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'endcase' without corresponding 'on case'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # SELECT / SELECTDO / SELECTEMPTY / SELECTEOS / ENDSELECT
                if val_lower == "select":
                    # Only top-level select (not inside parentheses subquery `where exists (select ...)`) requires endselect
                    if paren_depth == 0:
                        block_stack.append(("select", tok.line, "query"))
                    i += 1
                    continue

                if val_lower in ("selectdo", "selectempty", "selecteos"):
                    # Find nearest select block on stack
                    select_idx = -1
                    for idx in range(len(block_stack) - 1, -1, -1):
                        if block_stack[idx][0] == "select":
                            select_idx = idx
                            break
                    if select_idx == -1:
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                f"'{val_lower}' statement outside of an active 'select' block.",
                                tok.raw_line,
                            )
                        )
                    else:
                        # Update select phase
                        sel_type, sel_line, _ = block_stack[select_idx]
                        block_stack[select_idx] = (sel_type, sel_line, val_lower)
                    i += 1
                    continue

                if val_lower == "endselect":
                    if not block_stack or block_stack[-1][0] != "select":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'endselect' without corresponding 'select'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # FOR <var> = <init> TO <limit> (exclude SQL `for update`)
                if val_lower == "for":
                    if (
                        i + 2 < n
                        and self.tokens[i + 1].kind == "WORD"
                        and self.tokens[i + 1].value.lower() != "update"
                        and self.tokens[i + 2].kind == "ASSIGN"
                    ):
                        block_stack.append(("for", tok.line, "loop"))
                    i += 1
                    continue

                if val_lower == "endfor":
                    if not block_stack or block_stack[-1][0] != "for":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'endfor' without corresponding 'for'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # WHILE / ENDWHILE
                if val_lower == "while":
                    block_stack.append(("while", tok.line, "loop"))
                    i += 1
                    continue

                if val_lower == "endwhile":
                    if not block_stack or block_stack[-1][0] != "while":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'endwhile' without corresponding 'while'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # REPEAT / UNTIL
                if val_lower == "repeat":
                    block_stack.append(("repeat", tok.line, "loop"))
                    i += 1
                    continue

                if val_lower == "until":
                    if not block_stack or block_stack[-1][0] != "repeat":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'until' without corresponding 'repeat'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # IF / ENDIF
                if val_lower == "if":
                    block_stack.append(("if", tok.line, "cond"))
                    i += 1
                    continue

                if val_lower == "endif":
                    if not block_stack or block_stack[-1][0] != "if":
                        self.diagnostics.append(
                            Diagnostic(
                                self.file_path,
                                tok.line,
                                tok.column,
                                "ERROR",
                                "SYN001",
                                "Unmatched 'endif' without corresponding 'if'.",
                                tok.raw_line,
                            )
                        )
                    else:
                        block_stack.pop()
                    i += 1
                    continue

                # 6. Function Calls & Transaction State Tracking inside Function Bodies
                if current_func is not None and i + 1 < n and self.tokens[i + 1].kind == "LPAREN":
                    # Exclude the function's own declaration header on `current_func.line`
                    if tok.line != current_func.line or val_lower != current_func.name:
                        if val_lower in ("db.retry.point", "commit.transaction", "abort.transaction"):
                            current_func.direct_tx_calls.append((val_lower, tok.line, tok.column, tok.raw_line))
                            if val_lower == "db.retry.point":
                                if tx_active_since_line is not None:
                                    current_func.nested_tx_starts.append(
                                        (val_lower, tok.line, tok.column, tok.raw_line, tx_active_since_line)
                                    )
                                else:
                                    tx_active_since_line = tok.line
                            elif val_lower in ("commit.transaction", "abort.transaction"):
                                tx_active_since_line = None
                        elif val_lower == "with.old.object.values.do":
                            current_func.direct_with_old_calls.append((val_lower, tok.line, tok.column, tok.raw_line))
                        else:
                            current_func.callees.append((val_lower, tok.line, tok.column, tok.raw_line))
                            if tx_active_since_line is not None:
                                current_func.calls_inside_tx.append(
                                    (val_lower, tok.line, tok.column, tok.raw_line, tx_active_since_line)
                                )

            i += 1

        # End-of-file unclosed blocks (SYN001)
        while block_stack:
            blk_type, blk_line, _ = block_stack.pop()
            self.diagnostics.append(
                Diagnostic(
                    self.file_path,
                    blk_line,
                    1,
                    "ERROR",
                    "SYN001",
                    f"Unclosed '{blk_type}' statement opened at line {blk_line}.",
                )
            )

        while context_stack:
            ctx_type, ctx_line = context_stack.pop()
            self.diagnostics.append(
                Diagnostic(
                    self.file_path,
                    ctx_line,
                    1,
                    "ERROR",
                    "SYN001",
                    f"Unclosed '{ctx_type}' opened at line {ctx_line}.",
                )
            )

        while brace_stack:
            brace_char, brace_line = brace_stack.pop()
            self.diagnostics.append(
                Diagnostic(
                    self.file_path,
                    brace_line,
                    1,
                    "ERROR",
                    "SYN001",
                    f"Unclosed brace '{brace_char}' opened at line {brace_line}.",
                )
            )

        return self.diagnostics, self.functions

    def find_transitive_tx_functions(self) -> Dict[str, List[str]]:
        """
        Compute transitive closure over the intra-file Call Graph to identify every
        function that directly or transitively calls `db.retry.point()`,
        `commit.transaction()`, or `abort.transaction()`.
        Returns mapping: `func_name -> chain_description` (e.g. `["helper_b", "commit.transaction()"]`).
        """
        tx_map: Dict[str, List[str]] = {}
        for fname, fnode in self.functions.items():
            if fnode.direct_tx_calls:
                tx_fn = fnode.direct_tx_calls[0][0]
                tx_map[fname] = [f"{tx_fn}()"]

        # Iterative relaxation for transitive callers
        changed = True
        while changed:
            changed = False
            for fname, fnode in self.functions.items():
                if fname in tx_map:
                    continue
                for callee_name, _, _, _ in fnode.callees:
                    if callee_name in tx_map:
                        tx_map[fname] = [callee_name] + tx_map[callee_name]
                        changed = True
                        break
        return tx_map

    def find_transitive_with_old_functions(self) -> Dict[str, List[str]]:
        """
        Compute transitive closure over the intra-file Call Graph to identify every
        function that directly or transitively calls `with.old.object.values.do()`.
        """
        old_map: Dict[str, List[str]] = {}
        for fname, fnode in self.functions.items():
            if fnode.direct_with_old_calls:
                old_map[fname] = ["with.old.object.values.do()"]

        changed = True
        while changed:
            changed = False
            for fname, fnode in self.functions.items():
                if fname in old_map:
                    continue
                for callee_name, _, _, _ in fnode.callees:
                    if callee_name in old_map:
                        old_map[fname] = [callee_name] + old_map[callee_name]
                        changed = True
                        break
        return old_map


def load_syntax_dictionaries(skill_dir: Path) -> Dict[str, Any]:
    """Load syntax dictionaries from references/studio_syntax_completion.json or built-in defaults."""
    candidates = [
        skill_dir / "references" / "studio_syntax_completion.json",
        Path(__file__).resolve().parent.parent / "references" / "studio_syntax_completion.json",
        Path(__file__).resolve().parent.parent.parent / "ln_studio_skill" / "references" / "studio_syntax_completion.json",
    ]
    for c in candidates:
        if c.exists():
            try:
                return json.loads(c.read_text(encoding="utf-8"))
            except Exception:
                pass

    return {
        "program_sections": [
            "declaration:", "before.program:", "after.program:", "after.form.read:",
            "after.update.db.commit:", "before.display.object:", "before.new.object:",
            "on.error:", "functions:", "main.table.io:", "init.form:"
        ],
        "choice_sections": [
            "choice.abort.program:", "choice.update.db:", "choice.user.0:", "choice.user.1:",
            "choice.user.2:", "choice.user.3:", "choice.user.4:", "choice.user.5:",
            "choice.user.6:", "choice.user.7:", "choice.user.8:", "choice.user.9:",
            "choice.zoom:", "choice.end.program:", "choice.modify.set:", "choice.def.find:"
        ],
        "sub_sections": [
            "after.choice:", "after.delete:", "after.display.object:", "after.display:",
            "after.field:", "after.form:", "after.group:", "after.input:", "after.layout:",
            "after.read:", "after.rewrite:", "after.write:", "after.zoom:",
            "before.choice:", "before.delete:", "before.destroy.object:", "before.display.object:",
            "before.display:", "before.field:", "before.form:", "before.group:", "before.input:",
            "before.layout:", "before.open.object.set:", "before.read:", "before.rewrite:",
            "before.write:", "before.zoom:", "check.input:", "domain.error:", "init.field:",
            "init.form:", "init.group:", "on.choice:", "on.entry:", "on.exit:", "read.view:",
            "when.field.changes:"
        ],
        "dal_field_hook_suffixes": [
            {"suffix": ".is.never.applicable", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".is.applicable", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".is.readonly", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".is.derived", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".is.mandatory", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".is.valid", "returnValue": "extern boolean", "arguments": ""},
            {"suffix": ".update", "returnValue": "extern void", "arguments": "long i.mode"},
            {"suffix": ".make.valid", "returnValue": "extern long", "arguments": "long i.mode"},
            {"suffix": ".check", "returnValue": "extern long", "arguments": "long has_changed"},
            {"suffix": ".set.defaults", "returnValue": "extern long", "arguments": "long has_changed"}
        ]
    }


def load_functions_db(skill_dir: Path) -> Dict[str, Any]:
    """Load functions database from index/functions_db.json."""
    candidates = [
        skill_dir / "index" / "functions_db.json",
        Path(__file__).resolve().parent.parent / "index" / "functions_db.json",
    ]
    for c in candidates:
        if c.exists():
            try:
                raw = json.loads(c.read_text(encoding="utf-8"))
                db_ci: Dict[str, Any] = {}
                for k, v in raw.items():
                    db_ci[k.lower()] = v
                return db_ci
            except Exception:
                pass
    return {}


def strip_4gl_comments_and_strings(line: str, in_multiline_doc: bool) -> Tuple[str, bool]:
    """Strip string literals and pipe comments from a line, preserving code structure."""
    line_lower = line.strip().lower()
    if in_multiline_doc:
        if "enddllusage" in line_lower or "endfunctionusage" in line_lower:
            return "", False
        return "", True

    if line_lower.startswith("dllusage") or line_lower.startswith("functionusage"):
        return "", True

    res: List[str] = []
    i = 0
    n = len(line)
    in_str = False
    str_char = ""

    while i < n:
        c = line[i]
        if in_str:
            if c == "\\" and i + 1 < n:
                i += 2
                continue
            if c == str_char:
                in_str = False
            i += 1
            continue

        if c in ('"', "'"):
            in_str = True
            str_char = c
            res.append(" ")
            i += 1
            continue

        if c == "|":
            break

        res.append(c)
        i += 1

    return "".join(res), False


class Auditor4GL:
    def __init__(
        self,
        skill_dir: Optional[Path] = None,
        cloud_mode: bool = False,
        min_severity: str = "INFO",
        strict: bool = False,
        main_table: Optional[str] = None,
        dd_cache: Optional[Union[DataDictionaryCache, Dict[str, Any], Path, str]] = None,
        dd_dir: Optional[Union[Path, str]] = None,
        auto_fetch_dd: bool = False,
        auto_fetch_callback: Optional[Callable[[str, str], Optional[str]]] = None,
    ):
        if not skill_dir:
            skill_dir = Path(__file__).resolve().parent.parent

        self.skill_dir = skill_dir
        self.cloud_mode = cloud_mode
        self.min_severity_level = SEVERITY_LEVELS.get(min_severity.upper(), 0)
        self.strict = strict
        self.main_table = main_table.lower().strip() if main_table else None
        self.dd_dir = Path(dd_dir) if dd_dir else None
        self.auto_fetch_dd = auto_fetch_dd
        self.auto_fetch_callback = auto_fetch_callback

        if isinstance(dd_cache, DataDictionaryCache):
            self.dd_cache: Optional[DataDictionaryCache] = dd_cache
        elif isinstance(dd_cache, dict):
            self.dd_cache = DataDictionaryCache(raw_data=dd_cache)
        elif isinstance(dd_cache, (Path, str)):
            self.dd_cache = DataDictionaryCache(cache_path=Path(dd_cache))
        else:
            self.dd_cache = None

        self.syntax_dict = load_syntax_dictionaries(skill_dir)
        self.functions_db = load_functions_db(skill_dir)

        self.program_sections = set(s.lower() for s in self.syntax_dict.get("program_sections", []))
        self.choice_sections = set(s.lower() for s in self.syntax_dict.get("choice_sections", []))
        self.sub_sections = set(s.lower() for s in self.syntax_dict.get("sub_sections", []))

        self.dal_field_hooks: Dict[str, Dict[str, str]] = {}
        for h in self.syntax_dict.get("dal_field_hook_suffixes", []):
            if isinstance(h, dict):
                sfx = h.get("suffix", "").lower()
                self.dal_field_hooks[sfx] = h
            elif isinstance(h, str):
                self.dal_field_hooks[h.lower()] = {"suffix": h}

        self.all_known_sections = sorted(
            list(self.program_sections) + list(self.choice_sections) + list(self.sub_sections)
        )

    def is_valid_section_header(self, token: str) -> bool:
        t = token.lower().strip()
        if not t.endswith(":"):
            return False

        if t in self.program_sections or t in self.choice_sections or t in self.sub_sections:
            return True

        # Dynamic valid sections
        if t.startswith("field.") or t.startswith("choice."):
            return True
        if re.match(r"^group\.[0-9a-zA-Z_]+:$", t):
            return True
        if re.match(r"^form\.[0-9a-zA-Z_]+:$", t):
            return True
        if t.startswith("zoom.from."):
            return True
        if re.match(r"^(header|detail|before|after)\.[0-9]+:$", t):
            return True

        return False

    def detect_archetype(self, file_path: str, content: str) -> str:
        """Detect archetype mode: 'dal2', 'uedll', or 'general'."""
        path_lower = file_path.lower()
        if path_lower.endswith(".dal") or path_lower.endswith(".dalsrc") or "dal2" in path_lower:
            return "dal2"
        if path_lower.endswith(".ue") or "uedll" in path_lower:
            return "uedll"

        # Explicit session / session extension indicators
        is_session = (
            re.search(r"[a-z]{5}\d{3,4}[ms]\d{3}", path_lower) is not None
            or re.search(r"m\d{3}", path_lower) is not None
            or "bic_sessionext" in content.lower()
            or "bic_interface" in content.lower()
            or "/session" in path_lower.replace("\\", "/")
            or "\\session" in path_lower
            or "ess" in path_lower
        )
        if is_session:
            return "general"

        # Content heuristics
        if "function extern long before.save.object" in content.lower() or "dal.set.error.message" in content.lower() or "bic_tableext" in content.lower():
            return "dal2"
        if ("table" in path_lower or "est" in path_lower) and ("_ext.4gl" in path_lower or ".4gl" in path_lower or ".cln" in path_lower):
            return "dal2"
        if "bic_dal2" in content.lower():
            return "dal2"
        if "ue.before.save" in content.lower() or "ue.after.save" in content.lower():
            return "uedll"

        return "general"

    def infer_main_table(self, file_path: str, content: str, mode: str) -> Optional[str]:
        """Infer the component's main table from CLI configuration, filename, or DAL hook definitions."""
        if self.main_table:
            return self.main_table

        if file_path and file_path != "<stdin>":
            stem = Path(file_path).stem.lower()
            if stem.endswith("_ext"):
                stem = stem[:-4]
            # Standard LN table code: 5 letters + 3 digits (e.g., txsli001, tcibd001)
            if re.match(r"^[a-z]{5}\d{3}$", stem):
                return stem

        # Check DAL2 field hooks in script: `function extern <ret> <table>.<field>.<hook_suffix>(...)`
        if mode == "dal2":
            for sfx in self.dal_field_hooks:
                pattern = rf"\bfunction\s+extern\s+[a-zA-Z0-9_.]+\s+([a-z]{{5}}\d{{3}})\.[a-z0-9_]+{re.escape(sfx)}\s*\("
                m = re.search(pattern, content, re.IGNORECASE)
                if m:
                    return m.group(1).lower()

        return None

    def _resolve_dd_cache(self, file_path: str) -> DataDictionaryCache:
        """Locate or initialize the active DataDictionaryCache for the target file."""
        cache: Optional[DataDictionaryCache] = self.dd_cache

        if cache is None:
            search_dirs: List[Path] = []
            if file_path and file_path != "<stdin>":
                p = Path(file_path).resolve()
                search_dirs.extend([p.parent] + list(p.parents[:5]))
            search_dirs.append(Path.cwd())

            for d in search_dirs:
                candidate = d / ".ln_dd_cache.json"
                if candidate.exists():
                    cache = DataDictionaryCache(cache_path=candidate)
                    break

            if cache is None:
                default_path = (Path(file_path).resolve().parent if file_path and file_path != "<stdin>" else Path.cwd()) / ".ln_dd_cache.json"
                cache = DataDictionaryCache(cache_path=default_path)

        if self.dd_dir is not None and self.dd_dir.exists():
            cache.ingest_dd_txt_dir(self.dd_dir)

        return cache

    @staticmethod

    def _is_string_domain(domain_name: str, active_dd_cache: Optional[DataDictionaryCache] = None) -> bool:

        dmn_lower = domain_name.lower().strip()

        if active_dd_cache and active_dd_cache.has_domain(dmn_lower):

            meta = active_dd_cache.get_domain(dmn_lower)

            if meta:

                dt = str(meta.get("datatype") or "").lower()

                if dt in ("string", "multibyte string", "multibyte", "text", "6") or "str" in dt:

                    return True

                if dt in ("byte", "long", "double", "float", "numeric", "date", "utc", "enum", "boolean", "1", "2", "3", "4", "5", "7", "8", "9", "14"):

                    return False



        # Non-string domain leaf / suffix indicators (numeric, date, enum)

        non_string_suffixes = (

            "amnt", "qana", "wght", "amt", "docn", "lino", "pono", "sqnb",

            "year", "peri", "date", "dat", "time", "yesno", "bool", "trec", "stdd"

        )

        leaf = dmn_lower.split(".")[-1]

        if leaf in non_string_suffixes or any(dmn_lower.endswith("." + s) or dmn_lower.endswith("_" + s) for s in non_string_suffixes):

            return False



        # Known string domain indicators

        string_indicators = (

            "bpid", "ttyp", "orno", "item", "sotp", "cprj", "nama", "desc",

            "dsca", "text", "mess", "user", "code", "clan", "cntr"

        )

        if leaf in string_indicators or any(dmn_lower.endswith("." + s) for s in string_indicators):

            return True



        if dmn_lower.startswith("tccom.") or dmn_lower in ("tcorno", "tcitem", "tcsotp", "tcclot", "tccitg", "tcsern"):

            return True



        if "str" in dmn_lower:

            return True



        return False



    def _try_auto_fetch_dd(self, dd_cache: DataDictionaryCache, comp_type: str, comp_name: str, file_path: str) -> bool:
        """
        Attempt to fetch a missing `.tbl` or `.dmn` read-only from the server (or custom callback)
        and index it into `.ln_dd_cache.json`.
        """
        if not self.auto_fetch_dd:
            return False

        # 1. Custom callback hook (useful for unit tests & dependency injection)
        if self.auto_fetch_callback is not None:
            try:
                xml_str = self.auto_fetch_callback(comp_type, comp_name)
                if xml_str:
                    dd_cache.index_xml_content(xml_str, hint_name=comp_name)
                    if dd_cache.cache_path:
                        dd_cache.save()
                    return True
            except Exception:
                pass
            return False

        # 2. Local workspace `.tbl` / `.dmn` search before hitting network
        ext = ".tbl" if comp_type == "table" else ".dmn"
        if file_path and file_path != "<stdin>":
            base_dir = Path(file_path).resolve().parent
            for parent in [base_dir] + list(base_dir.parents[:3]):
                for match_file in parent.rglob(f"{comp_name}{ext}"):
                    if dd_cache.index_xml_file(match_file, save_cache=True):
                        return True

        # 3. Invoke ln_studio_skill ComponentExplorer / Server Client read-only
        try:
            tools_dir = Path(__file__).resolve().parent.parent.parent / "ln_studio_skill" / "tools"
            if tools_dir.exists() and str(tools_dir) not in sys.path:
                sys.path.insert(0, str(tools_dir))
            from ln_server_client import LNStudioServerClient
            from ln_component_explorer import ComponentExplorer

            ws_dir = Path(file_path).resolve().parent if file_path and file_path != "<stdin>" else Path.cwd()
            client = LNStudioServerClient(workspace_dir=ws_dir)
            explorer = ComponentExplorer(client)
            res = explorer.sync_reference(
                comp_type=comp_type,
                name_pattern=comp_name,
                workspace_dir=ws_dir,
                dd_cache_path=dd_cache.cache_path,
            )
            if res.get("synced_count", 0) > 0 and dd_cache.cache_path and dd_cache.cache_path.exists():
                dd_cache.load(dd_cache.cache_path)
                return True
        except Exception:
            pass

        return False

    def audit_content(
        self,
        content: str,
        file_path: str = "<stdin>",
        mode: Optional[str] = None,
        main_table: Optional[str] = None,
        dd_cache: Optional[Union[DataDictionaryCache, Dict[str, Any], Path, str]] = None,
        auto_fetch_dd: Optional[bool] = None,
    ) -> List[Diagnostic]:
        """Perform comprehensive semantic, schema, and AST static verification on 4GL script content."""
        explicit_mode = mode.lower().strip() if (mode and mode != "auto") else None
        if not mode or mode == "auto":
            mode = self.detect_archetype(file_path, content)

        effective_main_table = (
            main_table.lower().strip()
            if main_table
            else self.infer_main_table(file_path, content, mode)
        )
        effective_auto_fetch = self.auto_fetch_dd if auto_fetch_dd is None else auto_fetch_dd

        if isinstance(dd_cache, DataDictionaryCache):
            active_dd_cache = dd_cache
        elif isinstance(dd_cache, dict):
            active_dd_cache = DataDictionaryCache(raw_data=dd_cache)
        elif isinstance(dd_cache, (Path, str)):
            active_dd_cache = DataDictionaryCache(cache_path=Path(dd_cache))
        else:
            active_dd_cache = self._resolve_dd_cache(file_path)

        diagnostics: List[Diagnostic] = []
        lines = content.splitlines()

        # Run AST Tokenizer & Recursive-Descent Block/Call-Graph Parser (SYN001 & CAV003)
        ast_parser = ASTParser4GL(content, file_path)
        cleaned_lines = ast_parser.preprocess_and_tokenize()
        ast_diags, ast_functions = ast_parser.parse()
        diagnostics.extend(ast_diags)
        transitive_tx_map = ast_parser.find_transitive_tx_functions()
        transitive_with_old_map = ast_parser.find_transitive_with_old_functions()

        # Includes collection: `#include <header>` or `#include "header"`
        includes_found: Set[str] = set()
        for raw_line in lines:
            m_inc = re.match(r'^\s*#include\s+[<"]([a-zA-Z0-9_.]+)[>"]', raw_line)
            if m_inc:
                inc_name = m_inc.group(1).lower()
                if inc_name.endswith(".h"):
                    inc_name = inc_name[:-2]
                includes_found.add(inc_name)

        # Pass 1: Extract `table t<tablename>` declarations (TBL001),
        # local `domain <dmn> <var>` mappings (DMN002), `extern` vars & `ref` signatures (CAV005)
        declared_tables: Set[str] = set()
        local_var_domains: Dict[str, str] = {}
        extern_vars: Set[str] = set()
        func_ref_params: Dict[str, Set[int]] = {}
        used_dlls: Set[str] = set()

        def _extract_dll_script(lib_path: Path) -> str:
            txt = lib_path.read_text(encoding="utf-8", errors="replace")
            if "<expression>" in txt:
                m_ex = re.search(r"<expression>(.*?)</expression>", txt, re.DOTALL)
                if m_ex:
                    import html as _html
                    raw_ex = m_ex.group(1)
                    if raw_ex.startswith("<![CDATA[") and raw_ex.endswith("]]>"):
                        raw_ex = raw_ex[9:-3]
                    return _html.unescape(raw_ex)
            return txt

        def _index_func_ref_params(src_lines: List[str], lib_prefix: Optional[str] = None) -> None:
            re_fn_sig = re.compile(
                r"^\s*function\s+(?:extern\s+)?(?:[a-zA-Z0-9_.]+\s+)?([a-zA-Z0-9_.]+)\s*\((.*)\)\s*(?:\{)?\s*$",
                re.IGNORECASE,
            )
            for ln in src_lines:
                m_fn = re_fn_sig.match(ln)
                if not m_fn:
                    continue
                fn_l = m_fn.group(1).lower()
                params_raw = m_fn.group(2).strip()
                if not params_raw:
                    continue
                ref_idxs = {
                    idx
                    for idx, p in enumerate(params_raw.split(","))
                    if re.search(r"\bref\b", p, re.IGNORECASE)
                }
                if ref_idxs:
                    func_ref_params.setdefault(fn_l, set()).update(ref_idxs)
                    if lib_prefix:
                        func_ref_params.setdefault(f"{lib_prefix}.{fn_l}", set()).update(ref_idxs)

        for raw_l in lines:
            m_dll = re.match(r"^\s*#pragma\s+used\s+dll\s+o([a-zA-Z0-9_]+)\b", raw_l, re.IGNORECASE)
            if m_dll:
                used_dlls.add(m_dll.group(1).lower())

        for code_line in cleaned_lines:
            if re.search(r"\btable\b", code_line, re.IGNORECASE):
                for m_tbl in re.finditer(r"\bt([a-z]{5}\d{3})\b", code_line, re.IGNORECASE):
                    declared_tables.add(m_tbl.group(1).lower())
            for m_dom in re.finditer(r"\bdomain\s+([a-zA-Z][a-zA-Z0-9_.]*)\s+([^;\n)]+)", code_line, re.IGNORECASE):
                d_low = m_dom.group(1).lower()
                if d_low in ("error", "true", "false"):
                    continue
                for piece in m_dom.group(2).split(","):
                    v = re.split(r"[=(\[]", piece.strip(), maxsplit=1)[0].strip().lower()
                    if v and re.match(r"^[a-z_][a-z0-9_.]*$", v):
                        local_var_domains[v] = d_low
            m_ext = re.match(
                r"^\s*extern\s+(?:domain\s+[a-zA-Z0-9_.]+|long|double|string|boolean)\s+(.+)$",
                code_line,
                re.IGNORECASE,
            )
            if m_ext:
                for piece in m_ext.group(1).split(","):
                    v = re.split(r"[=(\[]", piece.strip(), maxsplit=1)[0].strip().lower()
                    if v and re.match(r"^[a-z_][a-z0-9_.]*$", v):
                        extern_vars.add(v)

        _index_func_ref_params(cleaned_lines)
        if used_dlls and file_path and file_path != "<stdin>":
            try:
                fp_dir = Path(file_path).resolve().parent
                search_roots = [fp_dir] + list(fp_dir.parents[:3])
                for dll_name in used_dlls:
                    found_dll = None
                    for root_d in search_roots:
                        for cand_glob in (
                            f"{dll_name}.lib",
                            f"{dll_name}.4gl",
                            f"{dll_name}.cln",
                            f"*/library/*/{dll_name}.lib",
                            f"Libraries/{dll_name}.*",
                            f"Lib/{dll_name}.*",
                        ):
                            matches = list(root_d.glob(cand_glob))
                            if matches:
                                found_dll = matches[0]
                                break
                        if found_dll:
                            break
                    if found_dll and found_dll.is_file():
                        dll_text = _extract_dll_script(found_dll)
                        _index_func_ref_params(dll_text.splitlines(), lib_prefix=dll_name)
            except Exception:
                pass

        first_domain_decl: Optional[Tuple[int, int, str, str]] = None

        in_case_block = False
        brace_depth = 0
        had_positive_brace = False
        current_func_name: Optional[str] = None
        current_func_ret_type: Optional[str] = None
        current_func_is_void: bool = False
        current_func_hook_suffix: Optional[str] = None
        func_table_super_line: Optional[Tuple[int, str]] = None
        reported_ext004_super_order: bool = False
        reported_tbl001: Set[Tuple[str, int]] = set()
        fetched_attempts: Set[Tuple[str, str]] = set()

        # Extension Modeler state
        path_lower = file_path.lower()
        norm_path = path_lower.replace("\\", "/")
        stem = Path(file_path).stem.lower() if file_path and file_path != "<stdin>" else ""
        content_lower = content.lower()
        has_context_directives = "#context_on" in content_lower or "#context_off" in content_lower
        has_ext_markers = (
            "_ext.4gl" in path_lower
            or "/est/" in norm_path
            or "/ess/" in norm_path
            or "table_extension" in path_lower
            or "session_extension" in path_lower
            or "bic_tableext" in content_lower
            or "bic_sessionext" in content_lower
        )
        is_extension = has_context_directives or (
            explicit_mode not in ("general", "session", "library", "table", "report")
            and has_ext_markers
        )
        is_session_ext = is_extension and (
            re.search(r"[a-z]{5}\d{3,4}[ms]\d{3}", path_lower) is not None
            or re.search(r"m\d{3}", path_lower) is not None
            or "bic_sessionext" in content_lower
            or "bic_interface" in content_lower
            or "/session" in path_lower.replace("\\", "/")
            or "\\session" in path_lower
            or "ess" in path_lower
        )
        is_table_ext = is_extension and not is_session_ext and (
            re.match(r"^(?:txest)?[a-z]{5}\d{3}(?:_ext)?$", stem) is not None
            or "bic_tableext" in content_lower
            or "/table" in path_lower.replace("\\", "/")
            or "\\table" in path_lower
            or "est" in path_lower
        )
        current_context: Optional[str] = None
        context_stack: List[Tuple[str, int]] = []
        in_additional_declarations: bool = False
        has_additional_declarations: bool = False
        found_get_extension_point_version: bool = False
        declarations_includes: Set[str] = set()
        dal_call_lines: List[Tuple[int, str]] = []

        # Precompiled regex patterns for inner audit loop
        re_assign = re.compile(r"^\s*([a-zA-Z0-9_]+(?:\.[a-zA-Z0-9_]+)*)\s*=(?!=)\s*(.+)$")
        re_cmp = re.compile(r"\b([a-zA-Z0-9_]+(?:\.[a-zA-Z0-9_]+)*)\s*(==|<>|!=|<=|>=|<|>|\bin\b)\s*([a-zA-Z0-9_]+(?:\.[a-zA-Z0-9_]+)*)\b")

        for line_no, raw_line in enumerate(lines, start=1):
            if re.search(r"\|\s*Additional generated declarations", raw_line, re.IGNORECASE):
                in_additional_declarations = True
                has_additional_declarations = True

            code_line = cleaned_lines[line_no - 1] if line_no - 1 < len(cleaned_lines) else ""
            code_line_stripped = code_line.strip()
            if not code_line_stripped:
                continue

            # Directives (#context_on / #context_off)
            m_ctx = re.match(r'^\s*#context_on\s*(?:["\']([^"\']+)["\'])?', raw_line, re.IGNORECASE)
            if m_ctx:
                in_additional_declarations = False
                ctx_name = (m_ctx.group(1) or "").strip()
                current_context = ctx_name.lower()
                if context_stack:
                    parent_name, parent_line = context_stack[-1]
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT003",
                            f"EXT003: Nested '#context_on' is not allowed: block '{ctx_name}' opened inside '{parent_name}' (line {parent_line}).",
                            raw_line,
                        )
                    )
                context_stack.append((f"#context_on \"{ctx_name}\"", line_no))

                ctx_lower = ctx_name.lower()
                is_cmd_hook = (
                    ctx_lower.startswith("function.")
                    and (ctx_lower.endswith(".before.command") or ctx_lower.endswith(".after.command")
                         or ctx_lower.endswith(".is.enabled") or ctx_lower.endswith(".is.visible"))
                ) or ctx_lower.endswith(".before.command") or ctx_lower.endswith(".after.command")

                is_dal_hook = (
                    ctx_lower in ("before.save.object", "after.save.object", "before.destroy.object",
                                  "after.destroy.object", "before.open.object.set", "after.open.object.set",
                                  "method.is.allowed", "set.object.defaults", "ue.before.save", "ue.after.save")
                    or any(ctx_lower.endswith(sfx) for sfx in self.dal_field_hooks)
                )

                if is_table_ext and is_cmd_hook:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT002",
                            f"Form Command hook '{ctx_name}' is not supported in Table Extension; Form Command hooks belong in Session Extensions.",
                            raw_line,
                        )
                    )
                elif is_session_ext and is_dal_hook:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT002",
                            f"Table DAL hook '{ctx_name}' is not supported in Session Extension; Table DAL hooks belong in Table Extensions.",
                            raw_line,
                        )
                    )

            if re.match(r"^\s*#context_off\b", raw_line, re.IGNORECASE):
                current_context = None
                if not context_stack:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT003",
                            "EXT003: Unmatched '#context_off' without corresponding '#context_on'.",
                            raw_line,
                        )
                    )
                else:
                    context_stack.pop()

            # EXT001: Check #include placement in Extension Scripts
            if is_extension:
                m_inc = re.match(r'^\s*#include\s+([<"][^>"]+[>"])', raw_line, re.IGNORECASE)
                if m_inc:
                    inc_raw = m_inc.group(1)
                    inc_clean = inc_raw.strip("<>\".h").lower()
                    if current_context == "declarations":
                        declarations_includes.add(inc_clean)
                    elif in_additional_declarations and (inc_clean in STD_EXTENSION_INCLUDES or inc_clean.startswith("bic_")):
                        declarations_includes.add(inc_clean)
                    else:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "EXT001",
                                f"Direct '#include {inc_raw}' outside '#context_on \"declarations\"' will not be compiled by Extension Modeler; move inside '#context_on \"declarations\"' block.",
                                raw_line,
                            )
                        )

            # EXT001: Track DAL calls in Extension Scripts
            if is_extension and re.search(r"\b(dal\.change\.object|dal\.set\.field|dal\.save\.object|dal\.new\.object|dal\.destroy\.object)\s*\(", code_line, re.IGNORECASE):
                dal_call_lines.append((line_no, raw_line))

            # Track case context for section header disambiguation
            if re.search(r"(?<![.\w])on\s+case(?![.\w])", code_line, re.IGNORECASE):
                in_case_block = True
            elif re.search(r"(?<![.\w])endcase(?![.\w])", code_line, re.IGNORECASE):
                in_case_block = False

            for ch in code_line:
                if ch == "{":
                    brace_depth += 1
                    had_positive_brace = True
                elif ch == "}":
                    brace_depth = max(0, brace_depth - 1)

            # ----------------------------------------------------
            # 1. Section Header Checks (SYN002)
            # ----------------------------------------------------
            sec_match = re.match(r"^([a-zA-Z0-9_.]+)\s*:$", code_line_stripped)
            if sec_match:
                raw_token = sec_match.group(1)
                header_name = raw_token.lower() + ":"

                if raw_token.lower() in ("default", "case"):
                    pass
                elif in_case_block and (raw_token.lower().startswith("case ") or raw_token.isupper()):
                    pass
                else:
                    if not self.is_valid_section_header(header_name):
                        closest = difflib.get_close_matches(header_name, self.all_known_sections, n=1, cutoff=0.6)
                        suggestion = f" Did you mean '{closest[0]}'?" if closest else ""
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "SYN002",
                                f"Unrecognized or misspelled section header '{header_name}'.{suggestion}",
                                raw_line,
                            )
                        )

            # ----------------------------------------------------
            # 2. Table Declaration (TBL001) & Schema Field/Domain Checks (TBL002, DMN001)
            # ----------------------------------------------------
            # 2a. Domain declarations: `domain <domain_name> <var>`
            for m_dmn in re.finditer(r"\bdomain\s+([a-zA-Z][a-zA-Z0-9_.]*)\b", code_line, re.IGNORECASE):
                dmn_name = m_dmn.group(1)
                dmn_lower = dmn_name.lower()
                if dmn_lower in ("error", "true", "false"):
                    continue
                if first_domain_decl is None:
                    first_domain_decl = (line_no, m_dmn.start(1) + 1, dmn_name, raw_line)
                if not active_dd_cache.has_domain(dmn_lower) and effective_auto_fetch:
                    if ("domain", dmn_lower) not in fetched_attempts:
                        fetched_attempts.add(("domain", dmn_lower))
                        self._try_auto_fetch_dd(active_dd_cache, "domain", dmn_lower, file_path)
                if (active_dd_cache.domains or effective_auto_fetch) and not active_dd_cache.has_domain(dmn_lower):
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            m_dmn.start(1) + 1,
                            "ERROR",
                            "DMN001",
                            f"Domain '{dmn_name}' does not exist in Data Dictionary cache (.ln_dd_cache.json).",
                            raw_line,
                        )
                    )

            # 2a-2. Rule ARR002: Detect 1D domain string array declarations

            for m_dmn_decl in re.finditer(r"\bdomain\s+([a-zA-Z][a-zA-Z0-9_.]*)\s+([^;\n]+)", code_line, re.IGNORECASE):

                d_name = m_dmn_decl.group(1)

                d_lower = d_name.lower()

                if self._is_string_domain(d_lower, active_dd_cache):

                    vars_chunk = m_dmn_decl.group(2)

                    for m_v in re.finditer(r"\b([a-zA-Z_][a-zA-Z0-9_.]*)\s*\(([^)]+)\)", vars_chunk):

                        v_name = m_v.group(1)

                        dim_expr = m_v.group(2).strip()

                        if "," not in dim_expr:

                            col_pos = m_dmn_decl.start(2) + m_v.start(1) + 1

                            diagnostics.append(

                                Diagnostic(

                                    file_path,

                                    line_no,

                                    col_pos,

                                    "WARNING",

                                    "ARR002",

                                    f"Domain string array '{v_name}' declared with 1D syntax; bshell treats this as string length. Use 2D syntax 'string arr(len, count)' and access with 'arr(1, idx)'.",

                                    raw_line,

                                )

                            )



            # 2b. Table field references: `<table>.<field>` (matching `([a-z]{5}\d{3})\.([a-z0-9_]+)`)
            for m_ref in re.finditer(r"(?<![a-zA-Z0-9_.])([a-z]{5}\d{3})\.([a-z0-9_]+)", code_line, re.IGNORECASE):
                prefix_before = code_line[: m_ref.start()].rstrip().lower()
                # Skip if preceded by `domain` or `zoom.from`
                if re.search(r"\bdomain$", prefix_before) or prefix_before.endswith("zoom.from"):
                    continue

                tbl_code = m_ref.group(1).lower()
                fld_code = m_ref.group(2).lower()
                col_pos = m_ref.start(1) + 1

                # Rule TBL001: Check table declaration in `declaration:` (excluding component's main table)
                if tbl_code != effective_main_table and tbl_code not in declared_tables:
                    if (tbl_code, line_no) not in reported_tbl001:
                        reported_tbl001.add((tbl_code, line_no))
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                col_pos,
                                "ERROR",
                                "TBL001",
                                f"Table '{tbl_code}' referenced via '{tbl_code}.{fld_code}' is missing 'table t{tbl_code}' in declaration: section.",
                                raw_line,
                            )
                        )

                # Rule TBL002: Validate field existence against `.ln_dd_cache.json`
                if not active_dd_cache.has_table(tbl_code) and effective_auto_fetch:
                    if ("table", tbl_code) not in fetched_attempts:
                        fetched_attempts.add(("table", tbl_code))
                        self._try_auto_fetch_dd(active_dd_cache, "table", tbl_code, file_path)

                if active_dd_cache.has_table(tbl_code):
                    if not active_dd_cache.has_field(tbl_code, fld_code):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                col_pos,
                                "ERROR",
                                "TBL002",
                                f"Field '{tbl_code}.{fld_code}' does not exist in Data Dictionary schema for table '{tbl_code}'.",
                                raw_line,
                            )
                        )
                elif effective_auto_fetch and ("table", tbl_code) in fetched_attempts:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            col_pos,
                            "ERROR",
                            "TBL002",
                            f"Table '{tbl_code}' (for '{tbl_code}.{fld_code}') could not be found in Data Dictionary cache or server.",
                            raw_line,
                        )
                    )

            # ----------------------------------------------------
            # 3. Function & DAL Hook Signatures (DAL002, DAL003)
            # ----------------------------------------------------
            # EXT003: Non-context statements & declarations check
            if is_extension and current_context is None and current_func_name is None:
                if code_line_stripped and not code_line_stripped.startswith("#"):
                    is_tbl_decl = bool(re.match(r"^\s*table\s+[a-zA-Z0-9_]+", code_line_stripped, re.IGNORECASE))
                    is_func_start = bool(re.match(r"^\s*(?:function\s+)?(?:extern\s+)?(?:[a-zA-Z0-9_.]+\s+)?[a-zA-Z0-9_.]+\s*\(", code_line_stripped, re.IGNORECASE))
                    if in_additional_declarations and is_tbl_decl:
                        pass
                    elif is_func_start:
                        pass
                    else:
                        is_var_decl = bool(re.match(
                            r"^(?:extern\s+|global\s+)?(?:domain\s+[a-zA-Z0-9_.]+|long|string|double|boolean)\s+",
                            code_line_stripped,
                            re.IGNORECASE,
                        ))
                        if is_var_decl:
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    1,
                                    "ERROR",
                                    "EXT003",
                                    "EXT003: Custom declaration placed outside '#context' block; custom declarations must reside inside '#context_on \"declarations\"'.",
                                    raw_line,
                                )
                            )
                        elif not is_tbl_decl:
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    1,
                                    "ERROR",
                                    "EXT003",
                                    "EXT003: Executable statement placed outside '#context' block; custom logic must reside inside '#context_on' blocks.",
                                    raw_line,
                                )
                            )

            func_decl_match = re.match(
                r"^\s*(?:function\s+)?(?:extern\s+)?(?:([a-zA-Z0-9_.]+)\s+)?([a-zA-Z0-9_.]+)\s*\((.*?)\)",
                code_line,
                re.IGNORECASE,
            )
            if func_decl_match:
                f_candidate = func_decl_match.group(2).lower()
                if f_candidate in ("return", "if", "while", "for", "on", "case", "select", "endselect", "endif", "endwhile", "endfor", "endcase", "break", "continue") or f_candidate.startswith(("db.", "dal.", "commit.", "abort.", "message", "ask.", "box", "show.")):
                    func_decl_match = None

            if func_decl_match:
                in_additional_declarations = False
                ret_type = (func_decl_match.group(1) or "").lower()
                func_name = func_decl_match.group(2).lower()
                params = func_decl_match.group(3).strip()
                current_func_name = func_name
                current_func_ret_type = ret_type
                current_func_is_void = (
                    ret_type == "void"
                    or (not ret_type and (func_name.endswith(".before.command") or func_name.endswith(".after.command")))
                )
                current_func_hook_suffix = None

                # EXT003: Anti-tamper & standard framework function boundary
                if is_extension:
                    is_std_framework_func = (
                        func_name in STD_FRAMEWORK_FUNCTIONS
                        or func_name.startswith("ext.get.")
                        or func_name.startswith("ext.is.")
                        or func_name == "get.extension.point.version"
                    )

                    if current_context is not None:
                        # Inside context block: standard framework function must not be wrapped
                        if is_std_framework_func:
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    1,
                                    "ERROR",
                                    "EXT003",
                                    f"EXT003: Standard framework function '{func_name}' must remain outside '#context' blocks in the immutable standard code section.",
                                    raw_line,
                                )
                            )
                    else:
                        # Outside context: only standard framework functions are permitted
                        if not is_std_framework_func:
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    1,
                                    "ERROR",
                                    "EXT003",
                                    f"EXT003: Custom function '{func_name}' declared outside '#context' block; custom functions must reside inside '#context_on' blocks.",
                                    raw_line,
                                )
                            )
                        else:
                            if func_name == "get.extension.point.version":
                                found_get_extension_point_version = True
                                if ret_type != "long":
                                    diagnostics.append(
                                        Diagnostic(
                                            file_path,
                                            line_no,
                                            1,
                                            "ERROR",
                                            "EXT003",
                                            f"EXT003: Standard framework function 'get.extension.point.version' has invalid return type '{ret_type or 'void'}'; expected 'long'.",
                                            raw_line,
                                        )
                                    )
                            elif func_name == "ext.is.cdfs.of.ref.tables.selected":
                                if ret_type not in ("boolean", "long"):
                                    diagnostics.append(
                                        Diagnostic(
                                            file_path,
                                            line_no,
                                            1,
                                            "ERROR",
                                            "EXT003",
                                            f"EXT003: Standard framework function '{func_name}' has invalid return type '{ret_type or 'void'}'; expected 'boolean'.",
                                            raw_line,
                                        )
                                    )
                            elif (func_name.startswith("ext.get.") or func_name in ("ext.get.form.fields", "ext.get.session.indices", "ext.get.command.extensions", "ext.get.report.extensions")) and ret_type not in ("void", ""):
                                diagnostics.append(
                                    Diagnostic(
                                        file_path,
                                        line_no,
                                        1,
                                        "ERROR",
                                        "EXT003",
                                        f"EXT003: Standard framework function '{func_name}' has invalid return type '{ret_type}'; expected 'void'.",
                                        raw_line,
                                    )
                                )

                # Check EXT002 on function declaration
                is_cmd_hook = (
                    func_name.startswith("function.")
                    and (func_name.endswith(".before.command") or func_name.endswith(".after.command")
                         or func_name.endswith(".is.enabled") or func_name.endswith(".is.visible"))
                ) or func_name.endswith(".before.command") or func_name.endswith(".after.command")
                is_dal_hook = (
                    func_name in ("before.save.object", "after.save.object", "before.destroy.object",
                                  "after.destroy.object", "before.open.object.set", "after.open.object.set",
                                  "method.is.allowed", "set.object.defaults", "ue.before.save", "ue.after.save")
                    or any(func_name.endswith(sfx) for sfx in self.dal_field_hooks)
                )

                if is_table_ext and is_cmd_hook:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT002",
                            f"Form Command hook '{func_name}' is not supported in Table Extension; Form Command hooks belong in Session Extensions.",
                            raw_line,
                        )
                    )
                elif is_session_ext and is_dal_hook:
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            1,
                            "ERROR",
                            "EXT002",
                            f"Table DAL hook '{func_name}' is not supported in Session Extension; Table DAL hooks belong in Table Extensions.",
                            raw_line,
                        )
                    )

                # Specific Extension & DAL Lifecycle Hooks
                if func_name == "before.save.object":
                    if ret_type in ("void", "boolean"):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'before.save.object' must return 'long' (returns error code or 0). Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                    if not re.search(r"\blong\s+[a-zA-Z0-9_.]+\b", params, re.IGNORECASE):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'before.save.object' must declare parameter 'long mode'. Found: '({params})'.",
                                raw_line,
                            )
                        )
                elif func_name == "after.save.object":
                    if ret_type and ret_type not in ("long", "void"):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'after.save.object' must return 'long' or 'void'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                elif func_name == "before.destroy.object":
                    if ret_type and ret_type not in ("long", "void"):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'before.destroy.object' must return 'long' or 'void'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                elif func_name == "after.destroy.object":
                    if ret_type and ret_type not in ("long", "void"):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'after.destroy.object' must return 'long' or 'void'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                elif func_name == "method.is.allowed":
                    if ret_type and ret_type != "boolean":
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'method.is.allowed' must return 'boolean'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                    if not re.search(r"\blong\s+[a-zA-Z0-9_.]+\b", params, re.IGNORECASE):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Hook 'method.is.allowed' must declare parameter 'long method'. Found: '({params})'.",
                                raw_line,
                            )
                        )
                elif func_name.endswith((".is.valid", ".is.readonly", ".is.mandatory", ".is.applicable", ".is.never.applicable")):
                    if ret_type and ret_type != "boolean":
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Field hook '{func_name}' must return 'boolean'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                elif func_name.startswith("function.") and (func_name.endswith(".is.enabled") or func_name.endswith(".is.visible")):
                    if ret_type and ret_type != "boolean":
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Command hook '{func_name}' must return 'boolean'. Found: '{ret_type}'.",
                                raw_line,
                            )
                        )
                elif func_name.startswith("function.") and (func_name.endswith(".before.command") or func_name.endswith(".after.command")):
                    if ret_type and ret_type not in ("void", "long"):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL002",
                                f"Command hook '{func_name}' must return 'void' or 'long'. Found: '{ret_type}'. Form Command execution hooks in Extension Modeler have a 'void' prototype.",
                                raw_line,
                            )
                        )

                # Check if this matches a DAL field hook suffix
                for sfx, sfx_def in self.dal_field_hooks.items():
                    if func_name.endswith(sfx):
                        current_func_hook_suffix = sfx
                        if "void" in sfx_def.get("returnValue", ""):
                            current_func_is_void = True
                        req_args = sfx_def.get("arguments", "")
                        if "long i.mode" in req_args:
                            if not re.search(r"\blong\s+i\.mode\b", params, re.IGNORECASE):
                                diagnostics.append(
                                    Diagnostic(
                                        file_path,
                                        line_no,
                                        1,
                                        "ERROR",
                                        "DAL002",
                                        f"DAL hook '{func_name}' must declare parameter 'long i.mode'. Found: '({params})'.",
                                        raw_line,
                                    )
                                )
                        elif "long has_changed" in req_args:
                            if not re.search(r"\blong\s+has_changed\b", params, re.IGNORECASE):
                                diagnostics.append(
                                    Diagnostic(
                                        file_path,
                                        line_no,
                                        1,
                                        "ERROR",
                                        "DAL002",
                                        f"DAL hook '{func_name}' must declare parameter 'long has_changed'. Found: '({params})'.",
                                        raw_line,
                                    )
                                )
                        break

            # DAL003 Check: return values inside void functions & DAL hooks
            if current_func_name is not None:
                ret_match = re.search(r"\breturn\s*(?:\((.*?)\)|([a-zA-Z0-9_.+\-*/\"':]+))", code_line, re.IGNORECASE)
                if ret_match:
                    ret_val = (ret_match.group(1) or ret_match.group(2) or "").strip()
                    if current_func_is_void and ret_val:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                1,
                                "ERROR",
                                "DAL003",
                                f"Return value '{ret_val}' inside void function/hook '{current_func_name}' is not allowed in Baan 4GL; compiler blocks with 'Return value for void function not allowed'. Use bare 'return' or 'return()' without an expression.",
                                raw_line,
                            )
                        )
                    if current_func_name == "get.extension.point.version":
                        if not ret_val.isdigit():
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    1,
                                    "ERROR",
                                    "EXT003",
                                    "EXT003: Standard framework function 'get.extension.point.version' modified; must return a valid integer version number (e.g. return(3)).",
                                    raw_line,
                                )
                            )
                    elif current_func_hook_suffix:
                        hook_info = self.dal_field_hooks.get(current_func_hook_suffix, {})
                        expected_ret = hook_info.get("returnValue", "")

                        if "boolean" in expected_ret:
                            if ret_val and ret_val.lower() not in ("true", "false", "0", "1"):
                                if "dalhookerror" in ret_val.lower() or ret_val.startswith("-"):
                                    diagnostics.append(
                                        Diagnostic(
                                            file_path,
                                            line_no,
                                            1,
                                            "ERROR",
                                            "DAL003",
                                            f"Boolean DAL hook '{current_func_name}' cannot return error code '{ret_val}'; must return true or false.",
                                            raw_line,
                                        )
                                    )
                        elif "void" in expected_ret:
                            if ret_val:
                                diagnostics.append(
                                    Diagnostic(
                                        file_path,
                                        line_no,
                                        1,
                                        "ERROR",
                                        "DAL003",
                                        f"Void DAL hook '{current_func_name}' cannot return a value '{ret_val}'.",
                                        raw_line,
                                    )
                                )

            # ----------------------------------------------------
            # 4. Prohibited Interactive UI & Transaction Controls in DAL / Table Extensions (DAL001, DAL005, DBG001)
            # ----------------------------------------------------
            if mode != "dal2":
                msg_matches = re.finditer(r"(?<![.\w])message\s*\(", code_line, re.IGNORECASE)
                for mm in msg_matches:
                    is_batch = mode == "batch" or "type 4" in content_lower or self.cloud_mode
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            mm.start() + 1,
                            "ERROR" if is_batch else "WARNING",
                            "DBG001",
                            f"Interactive 'message()' popup in non-dialog script will halt headless/batch execution; remove ephemeral debug messages before release.",
                            raw_line,
                        )
                    )
            if mode == "dal2":
                ui_matches = re.finditer(r"(?<![.\w])(message|ask\.enum|box|input\.string)\s*\(", code_line, re.IGNORECASE)
                for uim in ui_matches:
                    func_called = uim.group(1).lower()
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            uim.start() + 1,
                            "ERROR",
                            "DAL001",
                            f"Interactive dialog '{func_called}()' is prohibited in DAL scripts and Table Extension hooks; use 'dal.set.error.message()' instead.",
                            raw_line,
                        )
                    )

                trans_matches = re.finditer(r"(?<![.\w])(commit\.transaction|abort\.transaction|db\.retry\.point)\s*\(", code_line, re.IGNORECASE)
                for tm in trans_matches:
                    func_called = tm.group(1).lower()
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            tm.start() + 1,
                            "ERROR",
                            "DAL005",
                            f"Transaction control '{func_called}()' is prohibited in DAL/Table Extension hooks; transaction lifecycle is managed by the DAL engine.",
                            raw_line,
                        )
                    )

            # ----------------------------------------------------
            # 5. Raw DB Mutation in UI Script (DAL004)
            # ----------------------------------------------------
            if mode == "general":
                db_mut_matches = re.finditer(
                    r"(?<![.\w])(db\.insert|db\.update|db\.delete|db\.write)\s*\(\s*([a-zA-Z0-9_]+)", code_line, re.IGNORECASE
                )
                for dbm in db_mut_matches:
                    mut_fn = dbm.group(1).lower()
                    target_tbl = dbm.group(2).lower()
                    tbl_name = target_tbl[1:] if target_tbl.startswith("t") and len(target_tbl) > 1 else target_tbl
                    is_temp = "temp" in tbl_name or tbl_name.endswith("010")
                    if active_dd_cache.has_table(tbl_name):
                        desc = (active_dd_cache.tables.get(tbl_name, {}).get("description") or "").lower()
                        if "temp" in desc:
                            is_temp = True
                    if not is_temp:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                dbm.start() + 1,
                                "ERROR",
                                "DAL004",
                                f"Direct database mutation '{mut_fn}()' on table '{tbl_name}' in UI script violates Separation of Concerns; use DAL2 instead.",
                                raw_line,
                            )
                        )

            # ----------------------------------------------------
            # 6. Direct Transaction Statements in DAL/UEDLL Subroutines (CAV003)
            # ----------------------------------------------------
            if mode in ("dal2", "uedll"):
                tx_matches = re.finditer(
                    r"(?<![.\w])(db\.retry\.point|commit\.transaction|abort\.transaction)\s*\(",
                    code_line,
                    re.IGNORECASE,
                )
                for txm in tx_matches:
                    tx_fn = txm.group(1).lower()
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            line_no,
                            txm.start() + 1,
                            "WARNING",
                            "CAV003",
                            f"Nested transaction statement '{tx_fn}()' is prohibited in {mode.upper()} scripts; transaction boundaries are managed by the caller.",
                            raw_line,
                        )
                    )

            # ----------------------------------------------------
            # 7b. Date Domain Safety (DMN002) & Mandatory Zero Constraint (TBL003)
            # ----------------------------------------------------
            m_assign = re_assign.match(code_line)
            if m_assign:
                target_var = m_assign.group(1).lower()
                rhs_expr = m_assign.group(2).strip()

                is_target_date = False
                skip_date_heuristic = False
                target_parts = target_var.split(".")
                tbl_name = ""
                fld_name = ""
                if len(target_parts) == 1:
                    fld_name = target_parts[0]
                elif len(target_parts) == 2:
                    tbl_name, fld_name = target_parts[0], target_parts[1]
                elif len(target_parts) >= 3 and target_parts[1] == "cdf":
                    tbl_name = target_parts[0]
                    fld_name = target_parts[1] + "_" + target_parts[2]

                def _is_utc_domain(dmn: str, dt_s: str = "") -> bool:
                    dl = (dmn or "").strip().lower()
                    dtl = (dt_s or "").strip().lower()
                    return dl in ("tcdate", "tcutc") or "utc" in dl or dtl in ("12", "14") or "utc" in dtl

                def _is_julian_domain(dmn: str, dt_s: str = "") -> bool:
                    if _is_utc_domain(dmn, dt_s):
                        return False
                    dl = (dmn or "").strip().lower()
                    dtl = (dt_s or "").strip().lower()
                    return dl in ("tfgld.date", "cisli.date") or dl.endswith(".date") or dtl == "9" or ("date" in dtl and "utc" not in dtl)

                fld_info = None
                if target_var in local_var_domains:
                    loc_dmn = local_var_domains[target_var]
                    dd_dmn_dt = ""
                    if active_dd_cache and loc_dmn in active_dd_cache.domains:
                        dd_dmn_dt = str(active_dd_cache.domains[loc_dmn].get("datatype") or "")
                    if _is_utc_domain(loc_dmn, dd_dmn_dt):
                        skip_date_heuristic = True
                    elif _is_julian_domain(loc_dmn, dd_dmn_dt):
                        is_target_date = True
                elif tbl_name and fld_name and active_dd_cache and active_dd_cache.has_table(tbl_name):
                    fld_info = active_dd_cache.get_field(tbl_name, fld_name)
                    if fld_info:
                        domain_name = (fld_info.get("domain") or "").lower()
                        dt_str = str(fld_info.get("datatype") or "").lower()
                        if _is_utc_domain(domain_name, dt_str):
                            skip_date_heuristic = True
                        elif _is_julian_domain(domain_name, dt_str):
                            is_target_date = True

                if not is_target_date and not skip_date_heuristic:
                    var_leaf = target_parts[-1]
                    if var_leaf in ("docd", "dued", "date", "datt", "odat", "idat", "pdat", "rdat", "fdat", "tdat", "sdat", "edat", "bdat", "ldat", "vdat") or var_leaf.endswith(("_docd", "_dued", "_date")):
                        if not any(token in target_var for token in ("utc", "clld", "time")):
                            is_target_date = True

                # DMN002 Check
                if is_target_date:
                    m_utc_call = re.search(r"\b(date\.to\.utc|utc\.num)\s*\(", rhs_expr, re.IGNORECASE)
                    if m_utc_call:
                        called_utc_fn = m_utc_call.group(1).lower()
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                m_assign.start(1) + 1,
                                "ERROR",
                                "DMN002",
                                f"Assigning UTC timestamp (seconds) from '{called_utc_fn}()' to Date field '{target_var}' will trigger Fatal Error 205 (Value is out of range) at runtime. Date fields use Julian Day integers (~740k); use 'date.num()' or Julian date assignments directly.",
                                raw_line,
                            )
                        )

                # TBL003 Check: Mandatory numeric field assigned 0 (or tfacr500.line)
                if fld_info:
                    is_mandatory = fld_info.get("isMandatory") or fld_info.get("mandatory") or False
                    if is_mandatory:
                        is_assigning_zero = (
                            rhs_expr == "0"
                            or re.match(r"^0\s*;", rhs_expr)
                            or rhs_expr.lower() in ("tfacr500.line", "tfacr200.line")
                        )
                        if is_assigning_zero:
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    m_assign.start(1) + 1,
                                    "ERROR",
                                    "TBL003",
                                    f"Assigning '{rhs_expr}' to mandatory numeric column '{target_var}' will trigger Fatal Error 205 (Value is out of range) at runtime upon db.insert(). In Infor LN, mandatory numeric fields forbid 0. If zero is valid (e.g. invoice header line), define column as Mandatory: No.",
                                    raw_line,
                                )
                            )

                # STR001 Check: Un-sliced logname$ assigned to 16-char user field
                if "logname$" in rhs_expr.lower():
                    is_user_field = (
                        target_var.endswith(".user")
                        or fld_name == "user"
                        or (fld_info and (fld_info.get("domain") or "").lower() == "tfgld.user")
                    )
                    has_slice = (
                        re.search(r"\(1\s*;\s*16\)", rhs_expr)
                        or re.search(r"\[1\s*:\s*16\]", rhs_expr)
                    )
                    if is_user_field and not has_slice:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                m_assign.start(1) + 1,
                                "ERROR" if self.cloud_mode else "WARNING",
                                "STR001",
                                f"Un-sliced 'logname$' assigned to 16-character user field '{target_var}'. In Infor LN Cloud Single Sign-On (SSO), usernames often exceed 16 characters; use 'strip$(shiftl$(logname$))(1; 16)' to prevent string truncation errors.",
                                raw_line,
                            )
                        )

            # ----------------------------------------------------
            # 7c. Enum Domain Safety & Literal Checks (DMN003)
            # ----------------------------------------------------
            if active_dd_cache:
                for m_cmp in re_cmp.finditer(code_line):
                    op_left = m_cmp.group(1).lower()
                    op_right = m_cmp.group(3).lower()

                    pairs = [(op_left, op_right), (op_right, op_left)]
                    for col_candidate, val_candidate in pairs:
                        parts = col_candidate.split(".")
                        tbl_n = ""
                        fld_n = ""
                        if len(parts) == 2:
                            tbl_n, fld_n = parts[0], parts[1]
                        elif len(parts) >= 3 and parts[1] == "cdf":
                            tbl_n, fld_n = parts[0], parts[1] + "_" + parts[2]

                        if tbl_n and fld_n and active_dd_cache.has_table(tbl_n):
                            fld_m = active_dd_cache.get_field(tbl_n, fld_n)
                            if fld_m:
                                d_name = (fld_m.get("domain") or "").lower()
                                dt_type = str(fld_m.get("datatype") or "").lower()
                                is_enum_col = dt_type in ("enum", "7")
                                if not is_enum_col and d_name and active_dd_cache.has_domain(d_name):
                                    dm_meta = active_dd_cache.get_domain(d_name)
                                    is_enum_col = str(dm_meta.get("datatype") or "").lower() in ("enum", "7")

                                if is_enum_col and d_name:
                                    # Case 1: Compared against 0 (Advisory Warning)
                                    if val_candidate == "0":
                                        diagnostics.append(
                                            Diagnostic(
                                                file_path,
                                                line_no,
                                                m_cmp.start() + 1,
                                                "WARNING",
                                                "DMN003",
                                                f"Comparison of enum column '{col_candidate}' (domain '{d_name}') against 0. Verify if 0 is the intended empty state; custom domains often define explicit non-zero default symbols (e.g. '{d_name}.not.applic').",
                                                raw_line,
                                            )
                                        )
                                    # Case 2: Compared against integer literal >= 1 (Error)
                                    elif val_candidate.isdigit() and int(val_candidate) >= 1:
                                        diagnostics.append(
                                            Diagnostic(
                                                file_path,
                                                line_no,
                                                m_cmp.start() + 1,
                                                "ERROR",
                                                "DMN003",
                                                f"Integer literal '{val_candidate}' compared against enum column '{col_candidate}' (domain '{d_name}'). Use symbolic enum constant (e.g. '{d_name}.<symbol>') instead of raw integer literals to prevent logical inversions.",
                                                raw_line,
                                            )
                                        )
                                    # Case 3: Compared against another dotted constant (cross-domain enum)
                                    elif "." in val_candidate and not val_candidate.startswith("t" + tbl_n):
                                        # Check if constant starts with a different domain
                                        # e.g. tfcmg.stdd.selected vs txbsta
                                        c_parts = val_candidate.split(".")
                                        if len(c_parts) >= 2:
                                            # Try matching prefixes
                                            if not val_candidate.startswith(d_name + "."):
                                                const_domain = ".".join(c_parts[:-1])
                                                diagnostics.append(
                                                    Diagnostic(
                                                        file_path,
                                                        line_no,
                                                        m_cmp.start() + 1,
                                                        "ERROR",
                                                        "DMN003",
                                                        f"Cross-domain enum comparison: column '{col_candidate}' has domain '{d_name}' but is compared against constant '{val_candidate}' from domain '{const_domain}'. Cross-domain comparisons compile to conflicting integer values causing silent logical inversions.",
                                                        raw_line,
                                                    )
                                                )

            # ----------------------------------------------------
            # 7d. Rule SQL008: Array Subscript in SQL Host Variable (SQLState 42I03 / Error 302)
            # ----------------------------------------------------
            for m_host in re.finditer(r":([a-zA-Z_][a-zA-Z0-9_.]*)\s*[(\[]", code_line):
                host_var = m_host.group(1)
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        line_no,
                        m_host.start() + 1,
                        "ERROR",
                        "SQL008",
                        f"Array subscript or parentheses detected in SQL host variable ':{host_var}(...)'. Baan SQL precompiler does not support subscripts in host variables; stage array elements into scalar variables before the query.",
                        raw_line,
                    )
                )

            # ----------------------------------------------------
            # 7. Float Equality Anti-Pattern (CAV001)
            # ----------------------------------------------------
            if re.search(r"==\s*\d+\.\d+|\d+\.\d+\s*==", code_line) or re.search(r"==\s*0\.0\b|0\.0\s*==", code_line):
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        line_no,
                        1,
                        "WARNING",
                        "CAV001",
                        "Direct floating-point equality comparison '==' detected; use tolerance/epsilon check instead.",
                        raw_line,
                    )
                )

            # ----------------------------------------------------
            # 8. Function Call Catalog Inspections (CLD001, CLD002, INC001)
            # ----------------------------------------------------
            call_matches = re.finditer(r"\b([a-zA-Z0-9_]+(?:\.[a-zA-Z0-9_]+)+)\s*\(", code_line)
            for cm in call_matches:
                called_fn = cm.group(1)
                called_fn_ci = called_fn.lower()

                fn_info = self.functions_db.get(called_fn_ci)
                if fn_info:
                    if self.cloud_mode and not fn_info.get("trusted", True):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                cm.start() + 1,
                                "ERROR",
                                "CLD001",
                                f"Function '{called_fn}' is untrusted for Infor LN Cloud Multi-Tenant environments.",
                                raw_line,
                            )
                        )

                    if fn_info.get("deprecated", False):
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                cm.start() + 1,
                                "WARNING",
                                "CLD002",
                                f"Function '{called_fn}' is deprecated in Infor LN Studio catalog.",
                                raw_line,
                            )
                        )

                    req_inc = fn_info.get("include", "").lower().strip()
                    if req_inc and req_inc not in includes_found:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                cm.start() + 1,
                                "WARNING",
                                "INC001",
                                f"Function '{called_fn}' requires '#include <{req_inc}>', which is missing.",
                                raw_line,
                            )
                        )

            # EXT004: table.super() called before reading hook argument via get.*.arg()
            if current_func_name is not None:
                if func_table_super_line is None and re.search(r"(?<![.\w])table\.super\s*\(", code_line, re.IGNORECASE):
                    func_table_super_line = (line_no, raw_line)
                elif (
                    func_table_super_line is not None
                    and not reported_ext004_super_order
                    and re.search(r"(?<![.\w])get\.(?:long|double|string)\.arg\s*\(", code_line, re.IGNORECASE)
                ):
                    super_line, super_raw = func_table_super_line
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            super_line,
                            1,
                            "ERROR",
                            "EXT004",
                            f"EXT004: 'table.super()' called before reading hook argument via 'get.*.arg()' (line {line_no}); read hook arguments before calling 'table.super()' so nested DAL operations cannot clobber argument state.",
                            super_raw,
                        )
                    )
                    reported_ext004_super_order = True

            # Reset current function state when exiting function curly braces
            if had_positive_brace and brace_depth == 0:
                current_func_name = None
                current_func_ret_type = None
                current_func_is_void = False
                current_func_hook_suffix = None
                func_table_super_line = None
                reported_ext004_super_order = False
                had_positive_brace = False

        # ----------------------------------------------------
        # EXT001: Missing #include <bic_dam> or <bic_dal2> in declarations context
        # ----------------------------------------------------
        if is_extension and dal_call_lines:
            if "bic_dam" not in declarations_includes and "bic_dal2" not in declarations_includes:
                first_line, first_raw = dal_call_lines[0]
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        first_line,
                        1,
                        "ERROR",
                        "EXT001",
                        "Missing '#include <bic_dam>' (or '<bic_dal2>') inside '#context_on \"declarations\"'; Extension Modeler compiler will fail with unresolved reference to function 'dal.*'.",
                        first_raw,
                    )
                )

        # ----------------------------------------------------
        # 9. Intra-File Call Graph Nested Transaction Detection (CAV003)
        # ----------------------------------------------------
        for fn_name, fn_node in ast_functions.items():
            # 9a. Direct nested db.retry.point() inside an already open transaction in the same function
            for tx_fn, call_line, call_col, raw_l, start_line in fn_node.nested_tx_starts:
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        call_line,
                        call_col,
                        "ERROR",
                        "CAV003",
                        f"Nested transaction '{tx_fn}()' inside function '{fn_name}' while transaction opened at line {start_line} is still active.",
                        raw_l,
                    )
                )

            # 9b. Calling a helper function that directly or transitively starts/commits a transaction while inside an active transaction
            for callee_name, call_line, call_col, raw_l, start_line in fn_node.calls_inside_tx:
                if callee_name in transitive_tx_map:
                    chain = " -> ".join([callee_name] + transitive_tx_map[callee_name])
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            call_line,
                            call_col,
                            "ERROR",
                            "CAV003",
                            f"Nested transaction via call graph: '{fn_name}' calls '{callee_name}()' inside an active transaction (opened at line {start_line}), which executes '{chain}'.",
                            raw_l,
                        )
                    )

        # EXT003: Missing or removed standard framework function
        if is_extension and has_additional_declarations and not found_get_extension_point_version:
            diagnostics.append(
                Diagnostic(
                    file_path,
                    len(lines),
                    1,
                    "ERROR",
                    "EXT003",
                    "EXT003: Standard framework function 'get.extension.point.version' is missing or was removed; standard framework functions outside '#context' must not be deleted.",
                )
            )

        # EXT003: Unclosed context blocks
        while context_stack:
            ctx_type, ctx_line = context_stack.pop()
            diagnostics.append(
                Diagnostic(
                    file_path,
                    ctx_line,
                    1,
                    "ERROR",
                    "EXT003",
                    f"EXT003: Unclosed '{ctx_type}' directive (opened at line {ctx_line}).",
                    lines[ctx_line - 1] if 0 <= ctx_line - 1 < len(lines) else "",
                )
            )

        # ----------------------------------------------------
        # 10. DAL006: with.old.object.values.do() inside after.save.object (Direct or Transitive)
        # ----------------------------------------------------
        after_save_fn = ast_functions.get("after.save.object")
        if after_save_fn is not None:
            for _, call_line, call_col, raw_l in after_save_fn.direct_with_old_calls:
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        call_line,
                        call_col,
                        "ERROR",
                        "DAL006",
                        "DAL006: 'with.old.object.values.do()' is unsupported inside 'after.save.object()' (especially after 'table.super()' or during Runtime Layer '-DAL_UPDATE' saves). Capture pre-save values in 'before.save.object(long mode)' via an isolated table alias query instead.",
                        raw_l,
                    )
                )
            for callee_name, call_line, call_col, raw_l in after_save_fn.callees:
                if callee_name in transitive_with_old_map:
                    chain = " -> ".join([callee_name] + transitive_with_old_map[callee_name])
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            call_line,
                            call_col,
                            "ERROR",
                            "DAL006",
                            f"DAL006: 'after.save.object()' calls '{callee_name}()' which executes '{chain}'. 'with.old.object.values.do()' is unsupported inside 'after.save.object()'; capture pre-save values in 'before.save.object(long mode)' via an isolated table alias query instead.",
                            raw_l,
                        )
                    )

        # ----------------------------------------------------
        # 11. EXT004: Missing Runtime Layer negative modes (-DAL_NEW / -DAL_UPDATE) in Table Extension save hooks
        # ----------------------------------------------------
        if is_table_ext:
            save_hooks = ("before.save.object", "after.save.object")
            hook_uses_abs: Dict[str, bool] = {}
            reach_map: Dict[str, Set[str]] = {}
            for hook_name in save_hooks:
                if hook_name not in ast_functions:
                    continue
                h_node = ast_functions[hook_name]
                h_end = h_node.end_line if h_node.end_line > 0 else len(cleaned_lines)
                h_body = "\n".join(cleaned_lines[max(0, h_node.line - 1) : h_end])
                hook_uses_abs[hook_name] = bool(re.search(r"\babs\s*\(", h_body, re.IGNORECASE))
                visited: Set[str] = set()
                queue: List[str] = [hook_name]
                while queue:
                    cur = queue.pop(0)
                    if cur in visited or cur not in ast_functions:
                        continue
                    visited.add(cur)
                    for c_name, _, _, _ in ast_functions[cur].callees:
                        if c_name in ast_functions and c_name != "method.is.allowed" and c_name not in visited:
                            queue.append(c_name)
                reach_map[hook_name] = visited

            all_save_reachable: Set[str] = set()
            for vset in reach_map.values():
                all_save_reachable.update(vset)

            for fn_name in sorted(all_save_reachable, key=lambda fn: ast_functions[fn].line):
                callers_with_fn = [h for h, vset in reach_map.items() if fn_name in vset]
                if callers_with_fn and all(hook_uses_abs.get(h, False) for h in callers_with_fn):
                    continue
                fn_node = ast_functions[fn_name]
                fn_end = fn_node.end_line if fn_node.end_line > 0 else len(cleaned_lines)
                fn_slice = cleaned_lines[max(0, fn_node.line - 1) : fn_end]
                if any(re.search(r"\babs\s*\(", ln, re.IGNORECASE) for ln in fn_slice):
                    continue

                first_pos_new: Optional[Tuple[int, int]] = None
                has_neg_new = False
                first_pos_update: Optional[Tuple[int, int]] = None
                has_neg_update = False

                for offset, c_line in enumerate(fn_slice):
                    cur_line_no = max(1, fn_node.line) + offset
                    for m_new in re.finditer(r"(?<![.\w])DAL_NEW\b", c_line, re.IGNORECASE):
                        if c_line[: m_new.start()].rstrip().endswith("-"):
                            has_neg_new = True
                        elif first_pos_new is None:
                            first_pos_new = (cur_line_no, m_new.start() + 1)
                    for m_upd in re.finditer(r"(?<![.\w])DAL_UPDATE\b", c_line, re.IGNORECASE):
                        if c_line[: m_upd.start()].rstrip().endswith("-"):
                            has_neg_update = True
                        elif first_pos_update is None:
                            first_pos_update = (cur_line_no, m_upd.start() + 1)

                if first_pos_new is not None and not has_neg_new:
                    l_no, c_no = first_pos_new
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            l_no,
                            c_no,
                            "ERROR",
                            "EXT004",
                            f"EXT004: Table Extension save hook/helper '{fn_name}' checks 'DAL_NEW' without handling Runtime Layer mode '-DAL_NEW' (-1). Standard LN db.insert() bypassing DAL passes '-DAL_NEW'; handle both 'DAL_NEW' and '-DAL_NEW' (or normalize with 'abs()').",
                            lines[l_no - 1] if 0 <= l_no - 1 < len(lines) else "",
                        )
                    )
                if first_pos_update is not None and not has_neg_update:
                    l_no, c_no = first_pos_update
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            l_no,
                            c_no,
                            "ERROR",
                            "EXT004",
                            f"EXT004: Table Extension save hook/helper '{fn_name}' checks 'DAL_UPDATE' without handling Runtime Layer mode '-DAL_UPDATE' (-2). Standard LN db.update() bypassing DAL passes '-DAL_UPDATE'; handle both 'DAL_UPDATE' and '-DAL_UPDATE' (or normalize with 'abs()').",
                            lines[l_no - 1] if 0 <= l_no - 1 < len(lines) else "",
                        )
                    )

        self._audit_runtime_traps_and_sql(
            file_path, lines, cleaned_lines, active_dd_cache, diagnostics
        )

        # DMN001 Missing DD Cache Notice (INFO)
        if first_domain_decl is not None and not (active_dd_cache.domains or effective_auto_fetch):
            d_line, d_col, d_name, d_raw = first_domain_decl
            diagnostics.append(
                Diagnostic(
                    file_path,
                    d_line,
                    d_col,
                    "INFO",
                    "DMN001",
                    f"No Data Dictionary cache loaded (.ln_dd_cache.json / --dd-dir); domain existence (e.g. '{d_name}') was not verified against server DD. Pass --dd-cache, --dd-dir, or run validate --online.",
                    d_raw,
                )
            )

        # CAV005: External variable passed by reference (Compiler Warning Code 9)
        if extern_vars:
            skip_kw = {"if", "elseif", "while", "for", "switch", "on", "return", "select", "ref", "sizeof", "not", "and", "or"}
            re_call_head = re.compile(r"\b([a-zA-Z_][a-zA-Z0-9_.]*)\s*\(")
            re_explicit_ref = re.compile(r"^\s*ref\s+([a-zA-Z_][a-zA-Z0-9_.]*)\s*$", re.IGNORECASE)
            re_plain_ident = re.compile(r"^\s*([a-zA-Z_][a-zA-Z0-9_.]*)\s*$")
            for idx_l, c_line in enumerate(cleaned_lines):
                if re.match(r"^\s*function\b", c_line, re.IGNORECASE):
                    continue
                for m_call in re_call_head.finditer(c_line):
                    fn_name = m_call.group(1)
                    fn_low = fn_name.lower()
                    if fn_low in skip_kw:
                        continue
                    open_pos = m_call.end() - 1
                    depth = 0
                    end_pos = -1
                    for pos in range(open_pos, len(c_line)):
                        ch = c_line[pos]
                        if ch == "(":
                            depth += 1
                        elif ch == ")":
                            depth -= 1
                            if depth == 0:
                                end_pos = pos
                                break
                    if end_pos <= open_pos:
                        continue
                    arg_slice = c_line[open_pos + 1 : end_pos]
                    args_list: List[str] = []
                    cur_chars: List[str] = []
                    p_depth = 0
                    for ch in arg_slice:
                        if ch == "(":
                            p_depth += 1
                        elif ch == ")":
                            p_depth = max(0, p_depth - 1)
                        if ch == "," and p_depth == 0:
                            args_list.append("".join(cur_chars))
                            cur_chars = []
                        else:
                            cur_chars.append(ch)
                    if cur_chars or args_list:
                        args_list.append("".join(cur_chars))

                    ref_idxs = func_ref_params.get(fn_low, set())
                    for a_idx, raw_arg in enumerate(args_list):
                        m_er = re_explicit_ref.match(raw_arg)
                        cand_var = None
                        if m_er:
                            cand_var = m_er.group(1)
                        elif a_idx in ref_idxs:
                            m_pi = re_plain_ident.match(raw_arg)
                            if m_pi:
                                cand_var = m_pi.group(1)
                        if cand_var and cand_var.lower() in extern_vars:
                            l_no = idx_l + 1
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    l_no,
                                    m_call.start(1) + 1,
                                    "WARNING",
                                    "CAV005",
                                    f"Compiler Warning Code 9: External variable '{cand_var}' passed by reference to '{fn_name}()' (param #{a_idx + 1}). Copy to/from a local variable before calling to eliminate std_gen Code 9 warnings.",
                                    lines[idx_l] if idx_l < len(lines) else "",
                                )
                            )

        # Filter by severity
        filtered: List[Diagnostic] = []
        for d in diagnostics:
            if SEVERITY_LEVELS.get(d.severity, 0) >= self.min_severity_level:
                filtered.append(d)

        return filtered

    def _audit_runtime_traps_and_sql(
        self,
        file_path: str,
        lines: List[str],
        cleaned_lines: List[str],
        active_dd: Optional[DataDictionaryCache],
        diagnostics: List[Diagnostic],
    ) -> None:
        """Audit DAL007, STR002, CAV004, DMN004, and SQL009-SQL011 hygiene rules."""
        # 1. Collect local double variables and utc.to.local() targets
        double_vars: Set[str] = set()
        local_utc_vars: Set[str] = set()
        re_dbl_decl = re.compile(r"^\s*(?:static\s+|extern\s+)?double\s+([a-zA-Z0-9_.,\s]+)", re.IGNORECASE)
        re_dbl_param = re.compile(r"\bdouble\s+([a-zA-Z0-9_.]+)", re.IGNORECASE)
        re_utc_local = re.compile(r"^\s*([a-zA-Z0-9_.]+)\s*=\s*utc\.to\.local\s*\(", re.IGNORECASE)

        for cl in cleaned_lines:
            m_dd = re_dbl_decl.match(cl)
            if m_dd and "(" not in cl.split("double", 1)[1]:
                for part in m_dd.group(1).split(","):
                    v = part.strip().split("(")[0].strip().lower()
                    if v:
                        double_vars.add(v)
            for m_dp in re_dbl_param.finditer(cl):
                double_vars.add(m_dp.group(1).lower())
            m_ul = re_utc_local.match(cl)
            if m_ul:
                local_utc_vars.add(m_ul.group(1).lower())

        full_code = "\n".join(cleaned_lines).lower()
        has_utf8_bom = bool(
            re.search(r"chr\$\s*\(\s*239\s*\)", full_code)
            and (re.search(r"chr\$\s*\(\s*187\s*\)", full_code) or re.search(r"chr\$\s*\(\s*191\s*\)", full_code))
        )
        has_export_ctx = any(tok in full_code for tok in ("sprintf$", "seq.puts", "seq.write", ".csv"))

        re_dal_at_code = re.compile(r'dal\.set\.error\.message\s*\(\s*"@([^"\s]+)"', re.IGNORECASE)
        re_seq_open_wt = re.compile(r'seq\.open\s*\([^)]*,\s*"wt"\s*\)', re.IGNORECASE)
        re_utc_to_date = re.compile(r"\butc\.to\.date\s*\(\s*([^,)]+)", re.IGNORECASE)
        re_cmp = re.compile(r"\b([a-zA-Z0-9_.]+)\s*(==|<>|!=|=)\s*([a-zA-Z0-9_.]+)\b")

        in_sql = False
        sql_paren_depth = 0
        sql_stage = ""
        sql_start_line = 0
        sql_select_parts: List[str] = []
        sql_from_parts: List[str] = []
        sql_where_lines: List[Tuple[int, str]] = []

        def flush_sql_block() -> None:
            if not sql_start_line:
                return
            sel_text = " ".join(sql_select_parts).strip()
            sel_body = re.sub(r"^\s*select\s+(?:distinct\s+)?", "", sel_text, flags=re.IGNORECASE)
            unbound: List[str] = []
            for item in sel_body.split(","):
                it = item.strip()
                if re.match(r"^[a-z][a-z0-9_]*\.[a-z][a-z0-9_]*$", it, re.IGNORECASE):
                    unbound.append(it)
            if unbound:
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        sql_start_line,
                        1,
                        "WARNING",
                        "SQL010",
                        f"Unbound SQL select column(s) ({', '.join(unbound)}); bind into scalar ':l.*' host variables instead of mutating table buffers.",
                        lines[sql_start_line - 1] if sql_start_line - 1 < len(lines) else "",
                    )
                )

            where_full = " ".join(w for _, w in sql_where_lines)
            has_index_pred = False
            for w_lno, w_txt in sql_where_lines:
                if re.search(r"\b_index\d+\s*=\s*\{", w_txt, re.IGNORECASE):
                    has_index_pred = True
                    diagnostics.append(
                        Diagnostic(
                            file_path,
                            w_lno,
                            1,
                            "WARNING",
                            "SQL009",
                            "Legacy '_indexN = {...}' SQL predicate detected; prefer explicit leading column predicates for clarity and index stability.",
                            lines[w_lno - 1] if w_lno - 1 < len(lines) else "",
                        )
                    )

            if active_dd and sql_where_lines and not has_index_pred:
                from_text = " ".join(sql_from_parts)
                m_from = re.search(r"\bfrom\s+([a-z]{5}\d{3})(?:\s+(?!for\b|where\b|order\b|group\b|as\b|selectdo\b|selectempty\b|selecteos\b|endselect\b)([a-z][a-z0-9_]*))?", from_text, re.IGNORECASE)
                if m_from:
                    tbl_name = m_from.group(1).lower()
                    alias_name = (m_from.group(2) or tbl_name).lower()
                    tbl_meta = active_dd.tables.get(tbl_name)
                    raw_indices = tbl_meta.get("indices") if isinstance(tbl_meta, dict) else None
                    idx_lists: List[List[str]] = []
                    if isinstance(raw_indices, dict):
                        for cols in raw_indices.values():
                            if isinstance(cols, list) and cols:
                                idx_lists.append([str(c).lower() for c in cols])
                    elif isinstance(raw_indices, list):
                        for entry in raw_indices:
                            if isinstance(entry, dict) and entry.get("columns"):
                                idx_lists.append([str(c).lower() for c in entry["columns"]])

                    if idx_lists:
                        refs = {tbl_name, alias_name}
                        constrained: Set[str] = set()
                        for m_c in re.finditer(r"\b([a-z][a-z0-9_]*)\.([a-z0-9_]+)\s*(?:=|in\b|inrange\b|between\b)", where_full, re.IGNORECASE):
                            if m_c.group(1).lower() in refs:
                                constrained.add(m_c.group(2).lower())
                        if constrained and not any(idx[0] in constrained for idx in idx_lists):
                            first_where_line = sql_where_lines[0][0]
                            leaders = ", ".join(sorted({idx[0] for idx in idx_lists}))
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    first_where_line,
                                    1,
                                    "WARNING",
                                    "SQL011",
                                    f"SQL WHERE clause on '{tbl_name}' does not constrain any leading index column ({leaders}); verify index selectivity to prevent full table scans.",
                                    lines[first_where_line - 1] if first_where_line - 1 < len(lines) else "",
                                )
                            )

        for idx, cl in enumerate(cleaned_lines):
            line_no = idx + 1
            raw_line = lines[idx] if idx < len(lines) else ""
            raw_no_comment = raw_line.split("|", 1)[0]
            cl_stripped = cl.strip()
            cl_low = cl_stripped.lower()

            # DAL007: dal.set.error.message("@<code>")
            m_dal_at = re_dal_at_code.search(raw_no_comment)
            if m_dal_at and any(ch.isdigit() for ch in m_dal_at.group(1)):
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        line_no,
                        m_dal_at.start() + 1,
                        "ERROR",
                        "DAL007",
                        f"dal.set.error.message(\"@{m_dal_at.group(1)}\") prints literal text '{m_dal_at.group(1)}' instead of looking up message code; remove '@' prefix when passing a message code.",
                        raw_line,
                    )
                )

            # STR002: seq.open(..., "wt") with UTF-8 BOM
            if has_utf8_bom and re_seq_open_wt.search(raw_no_comment):
                diagnostics.append(
                    Diagnostic(
                        file_path,
                        line_no,
                        1,
                        "ERROR",
                        "STR002",
                        "seq.open(..., \"wt\") combined with raw UTF-8 BOM bytes risks encoding/CR-LF corruption; use binary mode \"wb\" when writing explicit UTF-8 BOM.",
                        raw_line,
                    )
                )

            # DMN004: utc.to.date() without utc.to.local() in export formatting context
            if has_export_ctx:
                m_utd = re_utc_to_date.search(cl)
                if m_utd:
                    arg0 = m_utd.group(1).strip().lower()
                    if "utc.to.local" not in arg0 and arg0 not in local_utc_vars:
                        diagnostics.append(
                            Diagnostic(
                                file_path,
                                line_no,
                                m_utd.start() + 1,
                                "WARNING",
                                "DMN004",
                                "utc.to.date() returns UTC rather than user local time; wrap with utc.to.local() (or use num.to.date()) for user-facing file exports.",
                                raw_line,
                            )
                        )

            # SQL state machine
            if not in_sql:
                if re.match(r"^\s*select\b", cl_low) and not cl_low.startswith("selectdo") and not cl_low.startswith("selectempty") and not cl_low.startswith("selecteos"):
                    in_sql = True
                    sql_paren_depth = cl_low.count("(") - cl_low.count(")")
                    sql_stage = "select"
                    sql_start_line = line_no
                    sql_select_parts = [cl_stripped]
                    sql_from_parts = []
                    sql_where_lines = []
                    if re.search(r"\bfrom\b", cl_low):
                        sql_stage = "from"
                        sql_from_parts.append(cl_stripped)
                    if re.search(r"\bwhere\b", cl_low):
                        sql_stage = "where"
                        sql_where_lines.append((line_no, cl_stripped))
                    if re.search(r"\b(selectdo|selectempty|selecteos|endselect)\b", cl_low):
                        flush_sql_block()
                        in_sql = False
                # CAV004: Direct = / <> / != on double vars or DD Double columns (outside SQL)
                if not in_sql and "double.cmp" not in cl_low:
                    for m_c in re_cmp.finditer(cl):
                        lhs, op, rhs = m_c.group(1).lower(), m_c.group(2), m_c.group(3).lower()
                        prefix = cl[: m_c.start()].lower()
                        is_cmp_op = op in ("<>", "!=", "==") or (
                            op == "=" and re.search(r"\b(?:if|elseif|while|until|return)\b|\(", prefix) is not None
                        )
                        if not is_cmp_op:
                            continue
                        def _is_dbl(tok: str) -> bool:
                            if tok in double_vars:
                                return True
                            if active_dd and "." in tok:
                                parts = tok.split(".", 1)
                                fld = active_dd.get_field(parts[0], parts[1])
                                if fld:
                                    dt = str(fld.get("datatype") or "").lower()
                                    if dt in ("2", "double"):
                                        return True
                            return False
                        if _is_dbl(lhs) or _is_dbl(rhs):
                            diagnostics.append(
                                Diagnostic(
                                    file_path,
                                    line_no,
                                    m_c.start() + 1,
                                    "ERROR",
                                    "CAV004",
                                    f"Direct '{op}' comparison on double value ('{m_c.group(1)} {op} {m_c.group(3)}'); use 'double.cmp(..., epsilon) {op} 0' to avoid floating-point precision errors.",
                                    raw_line,
                                )
                            )
            else:
                sql_paren_depth += cl_low.count("(") - cl_low.count(")")
                if sql_paren_depth <= 0 and re.match(r"^\s*(?:selectdo|selectempty|selecteos|endselect)\b", cl_low):
                    flush_sql_block()
                    in_sql = False
                    sql_start_line = 0
                elif sql_paren_depth <= 0 and re.match(r"^\s*(?:order\s+by|group\s+by|as\s+set)\b", cl_low):
                    sql_stage = "tail"
                elif sql_paren_depth <= 0 and re.match(r"^\s*where\b", cl_low):
                    sql_stage = "where"
                    sql_where_lines.append((line_no, cl_stripped))
                elif sql_paren_depth <= 0 and re.match(r"^\s*from\b", cl_low):
                    sql_stage = "from"
                    sql_from_parts.append(cl_stripped)
                else:
                    if sql_stage == "select":
                        sql_select_parts.append(cl_stripped)
                    elif sql_stage == "from":
                        sql_from_parts.append(cl_stripped)
                    elif sql_stage == "where":
                        sql_where_lines.append((line_no, cl_stripped))

        if in_sql and sql_start_line:
            flush_sql_block()

    def audit_path(self, target: Path, mode: Optional[str] = None) -> List[Diagnostic]:
        """Audit single file or recursively audit directory."""
        all_diags: List[Diagnostic] = []
        if target.is_file():
            text = target.read_text(encoding="utf-8", errors="replace")
            all_diags.extend(self.audit_content(text, str(target), mode=mode))
        elif target.is_dir():
            patterns = ["*.cln", "*.dal", "*.dalsrc", "*.lib", "*.ue", "*.3gl", "*.4gl", "*.spt"]
            matched_files: List[Path] = []
            for pat in patterns:
                matched_files.extend(target.rglob(pat))
            for f in sorted(set(matched_files)):
                text = f.read_text(encoding="utf-8", errors="replace")
                all_diags.extend(self.audit_content(text, str(f), mode=mode))
        else:
            raise FileNotFoundError(f"Path not found: {target}")

        return all_diags


def print_colored_summary(diagnostics: List[Diagnostic], total_files: int, execution_failed: bool):
    """Print human-readable ANSI colored diagnostic report."""
    err_count = sum(1 for d in diagnostics if d.severity == "ERROR")
    warn_count = sum(1 for d in diagnostics if d.severity == "WARNING")
    info_count = sum(1 for d in diagnostics if d.severity == "INFO")

    print("\n" + "=" * 70)
    print(" INFOR LN 4GL & DAL STATIC AUDIT REPORT")
    print("=" * 70)

    if not diagnostics:
        print("\n [PASSED] 0 issues detected across audited files.\n")
        return

    # Group by file
    by_file: Dict[str, List[Diagnostic]] = {}
    for d in diagnostics:
        by_file.setdefault(d.file, []).append(d)

    for fpath, items in by_file.items():
        print(f"\nFile: {fpath}")
        print("-" * len(f"File: {fpath}"))
        for d in items:
            badge = f"[{d.severity}]"
            print(f"  Line {d.line:4d}:{d.column:2d}  {d.code:6s}  {badge:9s}  {d.message}")
            if d.snippet:
                print(f"            | {d.snippet}")

    print("\n" + "-" * 70)
    status_str = "FAILED" if execution_failed else "PASSED"
    print(f"Summary: {total_files} file(s) audited. {err_count} errors, {warn_count} warnings, {info_count} info.")
    print(f"Audit Status: {status_str}")
    print("=" * 70 + "\n")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Standalone Infor LN 4GL & DAL Audit Engine against Studio Build 0640 standards."
    )
    parser.add_argument("target_path", help="Path to 4GL file (.cln, .dal, .ue, etc.) or directory")
    parser.add_argument(
        "--mode",
        choices=["auto", "general", "dal2", "uedll"],
        default="auto",
        help="Enforce specific script archetype rules (default: auto)",
    )
    parser.add_argument(
        "--cloud",
        action="store_true",
        help="Enforce Infor LN CloudSuite Multi-Tenant restrictions (prohibit untrusted functions)",
    )
    parser.add_argument(
        "--main-table",
        default=None,
        help="Component main table code (e.g. txsli001) exempted from TBL001 declaration check",
    )
    parser.add_argument(
        "--dd-cache",
        default=None,
        help="Path to .ln_dd_cache.json for TBL002 and DMN001 schema validation",
    )
    parser.add_argument(
        "--dd-dir",
        default=None,
        help="Directory of ttadv4420m000 Table Definitions (*.txt / *-cdf.txt) to ingest on the fly",
    )
    parser.add_argument(
        "--auto-fetch-dd",
        action="store_true",
        help="Automatically pull missing .tbl / .dmn definitions read-only from the server and update .ln_dd_cache.json",
    )
    parser.add_argument(
        "--format",
        choices=["text", "json"],
        default="text",
        help="Output format: text (human summary) or json (machine diagnostic array)",
    )
    parser.add_argument(
        "--severity",
        choices=["info", "warning", "error"],
        default="info",
        help="Minimum severity level to report (default: info)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Exit with non-zero exit code if ANY error or warning is reported",
    )
    parser.add_argument(
        "--skill-dir",
        default=None,
        help="Path to erp-ln-progguide directory (default: parent directory of script)",
    )

    args = parser.parse_args()
    target = Path(args.target_path)
    skill_dir = Path(args.skill_dir) if args.skill_dir else None

    auditor = Auditor4GL(
        skill_dir=skill_dir,
        cloud_mode=args.cloud,
        min_severity=args.severity,
        strict=args.strict,
        main_table=args.main_table,
        dd_cache=Path(args.dd_cache) if args.dd_cache else None,
        dd_dir=Path(args.dd_dir) if args.dd_dir else None,
        auto_fetch_dd=args.auto_fetch_dd,
    )

    try:
        diagnostics = auditor.audit_path(target, mode=args.mode)
    except Exception as e:
        print(f"Error during audit: {e}", file=sys.stderr)
        return 2

    err_count = sum(1 for d in diagnostics if d.severity == "ERROR")
    warn_count = sum(1 for d in diagnostics if d.severity == "WARNING")
    info_count = sum(1 for d in diagnostics if d.severity == "INFO")

    has_failures = err_count > 0 or (args.strict and warn_count > 0)
    total_files = 1 if target.is_file() else len(set(d.file for d in diagnostics)) or 1

    if args.format == "json":
        output = {
            "summary": {
                "total_files": total_files,
                "error_count": err_count,
                "warning_count": warn_count,
                "info_count": info_count,
                "status": "FAILED" if has_failures else "PASSED",
            },
            "diagnostics": [d.to_dict() for d in diagnostics],
        }
        print(json.dumps(output, indent=2, ensure_ascii=False))
    else:
        print_colored_summary(diagnostics, total_files, has_failures)

    return 1 if has_failures else 0


if __name__ == "__main__":
    sys.exit(main())
