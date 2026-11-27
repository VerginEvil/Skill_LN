#!/usr/bin/env python3
"""
ln_studio_skill/tools/ln_scm_engine.py
Infor LN Studio Authentic BDE SCM Check-Out / Check-In Engine, Verification Receipts,
Anti-Deception Guardrail, Batch Activity SCM, and Extension Modeler Auto-Segregation.

REA Discovered Protocols (from Infor LN Studio 10.8 lnstudio_commoncore.jar & fourglstudio_connectivity.jar):
1. CheckOut: Calls BDE method 'CheckOut' with authentic payload:
     <{bde_name}>
       <name>{comp_name}</name>
       <type>{comp_type}</type>
       <versionID>{base_vrc}</versionID>
       <taskLabel>{activity_guid_or_name}</taskLabel>
       <taskName>{activity_name}</taskName>
       <optionalContent>yes</optionalContent>
     </{bde_name}>
2. CheckIn: Calls BDE method 'CheckIn' with the full component XML containing
   inserted/updated <Version><documentation>{comment}</documentation></Version>.
3. UndoCheckOut: Calls BDE method 'UndoCheckOut' with authentic payload:
     <{bde_name}>
       <name>{comp_name}</name>
       <type>{comp_type}</type>
       <versionID>see Activity ID</versionID>
       <optionalContent>yes</optionalContent>
     </{bde_name}>
4. Context Envelope: Sets <ActivityID> into ControlArea via setadditionalControlAreaElement.
5. Strict Anti-Deception Guardrail: Requires valid server response receipts before updating
   local .admin state or claiming success. Halts immediately on server rejections without rollback.
6. Extension Modeler Auto-Segregation: Segregates tx* extension components to Guide-and-Paste Markdown (ADR 0006).
7. Protocol-Level Safety: Hard-blocks automated End Activity / Deliver (ADR 0007 / ADR 0008).
"""

import os
import sys
import stat
import hashlib
import subprocess
import xml.etree.ElementTree as ET
from datetime import datetime, timezone
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Union, Any

from ln_server_client import LNStudioServerClient, BdeExecutionError
from ln_component_explorer import BDE_TYPE_MAP, _split_component_name
from scm_guardrails import (
    ReadOnlyComponentError,
    is_extension_component,
    assert_file_writable,
    is_project_scm_enabled,
)
from admin_sync import add_component, set_component_status, list_admin_components


# Architectural Dependency Order for SCM and compilation operations
DEPENDENCY_ORDER = [
    "domain",
    "table",
    "label",
    "session",
    "menu",
    "library",
    "function",
    "report",
    "message",
    "question",
    "additional",
    "extension",
]


class PreCommitBoundaryError(Exception):
    """
    Raised whenever an automated agent or command attempts to execute
    'End Activity', 'Commit Activity', 'CloseTask', or 'FinalizeActivity'.
    Enforces the mandatory human review gate in LN Studio (ADR 0007 / ADR 0008).
    """
    pass


class ServerSCMExecutionError(Exception):
    """
    Raised whenever the Infor LN ERP server rejects an SCM operation,
    returns an XML handling error, lock conflict, or fault response.
    Unsuppressible hard guardrail preventing false assertions (ADR 0011).
    """
    def __init__(self, message: str, raw_response: str = "", component_name: str = "", operation: str = ""):
        super().__init__(message)
        self.raw_response = raw_response
        self.component_name = component_name
        self.operation = operation


class VerificationReceipt(dict):
    """
    Itemized Verification Receipt proving that an SCM operation succeeded on the LN Server.
    Behaves as a dictionary and evaluates truthy in boolean contexts.
    """
    def __init__(self, **kwargs):
        super().__init__(**kwargs)
        self.__dict__ = self

    def __bool__(self) -> bool:
        return self.get("status") == "SUCCESS"

    def to_dict(self) -> Dict[str, Any]:
        return dict(self)

    def __str__(self) -> str:
        return (
            f"VerificationReceipt(\n"
            f"  Component: {self.get('component_name')} ({self.get('component_type')})\n"
            f"  Operation: {self.get('operation')}\n"
            f"  Status:    {self.get('status')}\n"
            f"  Version:   {self.get('version_id')}\n"
            f"  Activity:  {self.get('activity_name')}\n"
            f"  Server TS: {self.get('server_timestamp')}\n"
            f"  Token:     {self.get('receipt_token')}\n"
            f")"
        )


class CheckedOutPath(type(Path())):
    """Path subclass returned by checkout_component carrying the verification receipt."""
    receipt: Optional[VerificationReceipt] = None


def end_activity_gate(project_name: str, task_id: str) -> None:
    """
    Hard-blocks automated End Activity / Commit Activity per ADR 0007 governance.
    Instructs the developer to perform manual delivery approval in LN Studio.
    """
    raise PreCommitBoundaryError(
        f"[HARD-BLOCKED] End Activity / Commit Activity is prohibited by ADR 0007 governance. "
        f"Activity '{task_id}' in project '{project_name}' has been verified and deployed for testing. "
        f"Please open Infor LN Studio (Eclipse Workbench) to perform final human review and click 'End Activity'."
    )


def resolve_activity_scm_metadata(activity_dir: Path) -> Dict[str, str]:
    """
    Reads Label (labelUUID), ApplicationRelease (baseVRC), TaskName, TaskDescription, TaskDocumentation,
    TaskContext, DevelopmentTimeRepositoryAddress, and DevelopmentEnvironment from binary properties.index
    (or legacy text format).
    Falls back to activity_dir folder name parsing if properties.index is missing.
    """
    meta = {
        "labelUUID": "",
        "baseVRC": "",
        "taskName": "",
        "taskDescription": "",
        "taskDocumentation": "",
        "taskContext": "",
        "developmentEnvironment": "",
        "developmentTimeRepositoryAddress": "",
    }
    from properties_index import find_project_properties_index, PropertyBucket
    idx_p = find_project_properties_index(activity_dir)
    if idx_p and idx_p.exists():
        try:
            bucket = PropertyBucket.load(idx_p)
            meta["labelUUID"] = bucket.get_property("Label") or ""
            meta["baseVRC"] = bucket.get_property("ApplicationRelease") or ""
            meta["taskName"] = bucket.get_property("TaskName") or ""
            meta["taskDescription"] = bucket.get_property("TaskDescription") or ""
            meta["taskDocumentation"] = bucket.get_property("TaskDocumentation") or ""
            dev_addr = bucket.get_property("DevelopmentTimeRepositoryAddress") or ""
            meta["developmentTimeRepositoryAddress"] = dev_addr
            meta["taskContext"] = dev_addr or bucket.get_property("TaskContext") or ""
            meta["developmentEnvironment"] = bucket.get_property("DevelopmentEnvironment") or ""
        except Exception:
            try:
                raw_txt = idx_p.read_text(encoding="utf-8", errors="ignore")
                for line in raw_txt.splitlines():
                    if "=" in line:
                        k, v = line.split("=", 1)
                        k = k.strip()
                        v = v.strip()
                        if k == "Label": meta["labelUUID"] = v
                        elif k in ("ApplicationRelease", "baseVRC"): meta["baseVRC"] = v
                        elif k == "TaskName": meta["taskName"] = v
                        elif k == "TaskDescription": meta["taskDescription"] = v
                        elif k == "TaskDocumentation": meta["taskDocumentation"] = v
                        elif k == "DevelopmentTimeRepositoryAddress":
                            meta["developmentTimeRepositoryAddress"] = v
                            if not meta["taskContext"]: meta["taskContext"] = v
                        elif k == "TaskContext":
                            if not meta["taskContext"]: meta["taskContext"] = v
                        elif k == "DevelopmentEnvironment": meta["developmentEnvironment"] = v
            except Exception:
                pass

    folder_name = activity_dir.name
    if not meta["taskName"]:
        meta["taskName"] = folder_name.split(" ")[0].strip("[]")
    if not meta["labelUUID"]:
        meta["labelUUID"] = meta["taskName"]
    if not meta["taskContext"]:
        if "[" in folder_name and "]" in folder_name:
            proj = folder_name.split("[")[1].split("]")[0].strip()
            meta["taskContext"] = f"{proj}_dev"
    if not meta["developmentTimeRepositoryAddress"]:
        meta["developmentTimeRepositoryAddress"] = meta["taskContext"]
    if not meta["baseVRC"]:
        meta["baseVRC"] = "B61O_a_ext"

    return meta


def build_activity_context_xml(
    activity_name: str,
    base_vrc: str,
    connection_point: str,
    activity_guid: Optional[str] = None,
    description: str = "",
    documentation: Optional[str] = None,
) -> str:
    """
    Generates authentic <ActivityID> XML envelope discovered via REA in ProjectProperties.class:
    <ActivityID>
      <activityName>{activity_name}</activityName>
      <activityDescription>{description}</activityDescription>
      <activityUUID>{activity_guid}</activityUUID>
      <baseVRC>{base_vrc}</baseVRC>
      <activityContext>{connection_point}</activityContext>
      [<documentation>{documentation}</documentation>]
    </ActivityID>
    """
    guid = activity_guid or activity_name
    parts = [
        "<ActivityID>",
        f"<activityName>{activity_name}</activityName>",
        f"<activityDescription>{description}</activityDescription>",
        f"<activityUUID>{guid}</activityUUID>",
        f"<baseVRC>{base_vrc}</baseVRC>",
        f"<activityContext>{connection_point}</activityContext>",
    ]
    if documentation is not None:
        parts.append(f"<documentation>{documentation}</documentation>")
    parts.append("</ActivityID>")
    return "".join(parts)

def resolve_activity_context_xml(
    activity_dir: Optional[Path],
    project_name: str = ""
) -> Tuple[Optional[str], str]:
    """
    Resolves SCM context XML (<ActivityID>...</ActivityID>) and development connection point
    for an activity workspace or project. (ADR 0014 helper consolidation).
    """
    context_xml = None
    dev_cp = f"{project_name}_dev" if project_name else "ProjectServer"
    if activity_dir:
        meta = resolve_activity_scm_metadata(activity_dir)
        task_id = meta["taskName"] or activity_dir.name.split(" ")[0].strip("[]")
        label_uuid = meta["labelUUID"] or task_id
        dev_cp = meta.get("developmentTimeRepositoryAddress") or meta.get("taskContext") or dev_cp
        context_xml = build_activity_context_xml(
            activity_name=task_id,
            base_vrc=meta["baseVRC"],
            connection_point=dev_cp,
            activity_guid=label_uuid,
            description=meta.get("taskDescription", ""),
            documentation=meta.get("taskDocumentation") or None,
        )
    return context_xml, dev_cp



def build_checkout_payload(
    bde_name: str,
    comp_name: str,
    comp_type: str,
    base_vrc: str,
    activity_name: str,
    task_label: Optional[str] = None,
) -> str:
    """
    Generates authentic CheckOut request XML discovered via REA in CmCheckOut.class:
    <{bde_name}>
      <name>{comp_name}</name>
      <type>{comp_type}</type>
      <versionID>{base_vrc}</versionID>
      <taskLabel>{task_label}</taskLabel>
      <taskName>{activity_name}</taskName>
      <optionalContent>yes</optionalContent>
    </{bde_name}>
    """
    lbl = task_label or activity_name
    return (
        f"<{bde_name}>\n"
        f"  <name>{comp_name}</name>\n"
        f"  <type>{comp_type}</type>\n"
        f"  <versionID>{base_vrc}</versionID>\n"
        f"  <taskLabel>{lbl}</taskLabel>\n"
        f"  <taskName>{activity_name}</taskName>\n"
        f"  <optionalContent>yes</optionalContent>\n"
        f"</{bde_name}>"
    )


def build_uncheckout_payload(
    bde_name: str,
    comp_name: str,
    comp_type: str,
) -> str:
    """
    Generates authentic UndoCheckOut request XML discovered via REA in CmUnCheckOut.class:
    <{bde_name}>
      <name>{comp_name}</name>
      <type>{comp_type}</type>
      <versionID>see Activity ID</versionID>
      <optionalContent>yes</optionalContent>
    </{bde_name}>
    """
    return (
        f"<{bde_name}>\n"
        f"  <name>{comp_name}</name>\n"
        f"  <type>{comp_type}</type>\n"
        f"  <versionID>see Activity ID</versionID>\n"
        f"  <optionalContent>yes</optionalContent>\n"
        f"</{bde_name}>"
    )


def build_checkin_payload(raw_component_xml: str, comment: str) -> str:
    """
    Generates authentic CheckIn request XML discovered via REA in CmCheckIn.class / BaanSCMConnector.class:
    Inserts or updates <Version><documentation>{comment}</documentation></Version> inside the full
    component XML definition without any artificial <CheckInRequest> wrappers.
    """
    raw = raw_component_xml.strip()
    if not raw:
        raise ValueError("Cannot build CheckIn payload from empty component definition")

    try:
        root = ET.fromstring(raw)
    except ET.ParseError as e:
        raise ValueError(f"Malformed component XML: {e}")

    # Strip XML namespace if present on root tag for consistency
    version_el = root.find("Version")
    if version_el is None:
        version_el = ET.SubElement(root, "Version")

    doc_el = version_el.find("documentation")
    if doc_el is None:
        doc_el = ET.SubElement(version_el, "documentation")
    doc_el.text = comment

    return ET.tostring(root, encoding="utf-8").decode("utf-8")


def parse_scm_receipt(
    response_xml: str,
    comp_name: str,
    comp_type: str,
    operation: str,
    activity_name: str,
    activity_guid: str,
    base_vrc: str = "B61O_a_ext",
) -> VerificationReceipt:
    """
    Verifies that an Infor LN server SCM response represents true success.
    Raises ServerSCMExecutionError immediately if any error indicator is detected.
    Extracts version ID, timestamp, and generates a verification token.
    """
    raw = response_xml.strip() if response_xml else ""
    if not raw:
        raise ServerSCMExecutionError(
            f"Server returned empty response for {operation} on component '{comp_name}'.",
            raw_response=raw,
            component_name=comp_name,
            operation=operation,
        )

    # Detect known server error keywords and exceptions
    error_indicators = [
        "xml handling error",
        "jcabderesultexception",
        "lock conflict",
        "is not checked out",
        "action not allowed",
        "bdeexecutionerror",
    ]
    raw_lower = raw.lower()
    for ind in error_indicators:
        if ind in raw_lower:
            raise ServerSCMExecutionError(
                f"[SCM_SERVER_ERROR] Infor LN Server rejected {operation} on '{comp_name}': {ind}",
                raw_response=raw,
                component_name=comp_name,
                operation=operation,
            )

    try:
        root = ET.fromstring(raw)
    except ET.ParseError as e:
        raise ServerSCMExecutionError(
            f"Invalid XML returned by server for {operation} on '{comp_name}': {e}",
            raw_response=raw,
            component_name=comp_name,
            operation=operation,
        )

    # Check for XML error tags
    tag_clean = root.tag.split("}")[-1] if "}" in root.tag else root.tag
    if tag_clean.lower() in ("error", "fault", "exception"):
        err_msg = root.findtext(".//message") or root.findtext(".//description") or root.text or raw
        raise ServerSCMExecutionError(
            f"[SCM_SERVER_ERROR] Server returned error for {operation} on '{comp_name}': {err_msg}",
            raw_response=raw,
            component_name=comp_name,
            operation=operation,
        )

    # Extract version ID
    version_id = (
        root.findtext(".//versionID")
        or root.findtext(".//Version/versionID")
        or root.findtext(".//revision")
        or root.attrib.get("versionID")
        or base_vrc
    ).strip()

    # Extract or generate server timestamp
    server_ts = (
        root.findtext(".//dateTime")
        or root.findtext(".//timestamp")
        or root.findtext(".//serverTimestamp")
        or datetime.now(timezone.utc).isoformat()
    )

    receipt_token = hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]

    return VerificationReceipt(
        component_name=comp_name,
        component_type=comp_type,
        operation=operation,
        status="SUCCESS",
        server_timestamp=server_ts,
        version_id=version_id,
        activity_name=activity_name,
        activity_guid=activity_guid,
        receipt_token=receipt_token,
        raw_summary=raw[:200].replace("\n", " ").strip(),
    )


def find_component_file(activity_dir: Path, comp_name: str, comp_type: str) -> Optional[Path]:
    """
    Locates an existing component file in an activity folder across both:
    1. Eclipse standard layout: <pkg>/<type_singular>/<mod>/<comp_name>.<ext> (e.g. tx/table/cmg/txcmg010.tbl)
    2. Skill subfolder layout: <subfolder>/<comp_name>.<ext> (e.g. tables/txcmg010.tbl)
    3. Recursive filename matching.
    """
    info = BDE_TYPE_MAP.get(comp_type.lower())
    ext = info["ext"] if info else f".{comp_type[:3]}"
    subfolder = info["subfolder"] if info else f"{comp_type}s"
    pkg, mod, _ = _split_component_name(comp_name)

    type_singular = comp_type.lower()

    candidates = [
        activity_dir / pkg / type_singular / mod / f"{comp_name}{ext}",
        activity_dir / pkg / subfolder / mod / f"{comp_name}{ext}",
        activity_dir / subfolder / f"{comp_name}{ext}",
        activity_dir / type_singular / f"{comp_name}{ext}",
        activity_dir / f"{comp_name}{ext}",
    ]

    for cand in candidates:
        if cand.exists():
            return cand

    # Case-insensitive recursive glob
    target_name = f"{comp_name}{ext}".lower()
    try:
        for f in activity_dir.rglob(f"*{ext}"):
            if f.name.lower() == target_name:
                return f
    except Exception:
        pass

    return None


def get_target_component_path(activity_dir: Path, comp_name: str, comp_type: str) -> Path:
    """
    Determines the target path for writing a checked-out component.
    Prefers existing file location; otherwise defaults to Native Single-XML TDE layout.
    """
    existing = find_component_file(activity_dir, comp_name, comp_type)
    if existing:
        return existing

    info = BDE_TYPE_MAP.get(comp_type.lower())
    ext = info["ext"] if info else f".{comp_type[:3]}"
    pkg, mod, _ = _split_component_name(comp_name)

    from admin_sync import get_tde_component_rel_path
    rel_path = get_tde_component_rel_path(pkg, comp_type.lower(), mod, comp_name, ext)
    target = activity_dir / rel_path
    target.parent.mkdir(parents=True, exist_ok=True)
    return target


def find_standalone_script_file(activity_dir: Path, comp_name: str, comp_type: str) -> Optional[Path]:
    """Finds a matching standalone script file (.4gl, .dal, .cl, .st, .src, .rptdsrc) in the activity."""
    script_exts = [".4gl", ".dal", ".cl", ".st", ".src", ".rptdsrc"]
    info = BDE_TYPE_MAP.get(comp_type.lower(), {})
    ext = info.get("ext", "")

    # 1. Look in the same directory as the component XML
    comp_file = find_component_file(activity_dir, comp_name, comp_type)
    if comp_file:
        for sext in script_exts:
            cand = comp_file.with_suffix(sext)
            if cand.exists():
                return cand

    # 2. Look in scripts/ or dal/ or common script locations
    candidates = [
        activity_dir / "scripts" / f"{comp_name}.4gl",
        activity_dir / "scripts" / f"{comp_name}.cl",
        activity_dir / "dal" / f"{comp_name}.dal",
    ]
    for cand in candidates:
        if cand.exists():
            return cand

    # 3. Recursive search
    for sext in script_exts:
        for cand in activity_dir.rglob(f"{comp_name}{sext}"):
            if cand.is_file():
                return cand

    return None


def pre_put_script_merge_and_validate(
    activity_dir: Path,
    target_file: Path,
    comp_name: str,
    comp_type: str,
) -> str:
    """
    Pre-Put Script Merge & Non-Empty Source Guardrail:
    1. Checks if a standalone script (.4gl, .dal, .cl, .st, .src) exists in the activity directory.
    2. If present and newer or modified, merges it into the component XML (<expression>).
    3. Validates the Non-Empty Source Guardrail: if the component is script-bearing
       and the source expression is empty while an existing script existed on disk or in prior XML,
       aborts with ServerSCMExecutionError to prevent wiping out code on the server.
    4. Writes merged XML back to target_file and returns the final XML content.
    """
    from inject_ln_script import extract_script_from_xml, EXPRESSION_REGEX
    xml_content = target_file.read_text(encoding="utf-8")
    prior_script = extract_script_from_xml(xml_content)

    script_file = find_standalone_script_file(activity_dir, comp_name, comp_type)
    has_standalone = False
    standalone_code = ""
    if script_file and script_file.exists():
        standalone_code = script_file.read_text(encoding="utf-8")
        if standalone_code.strip():
            has_standalone = True

    # If standalone script exists and is different or newer
    if has_standalone:
        if (prior_script or "").strip() != standalone_code.strip() or script_file.stat().st_mtime >= target_file.stat().st_mtime:
            m = EXPRESSION_REGEX.search(xml_content)
            if m:
                start, end = m.span(1)
                xml_content = xml_content[:start] + f"<![CDATA[\n{standalone_code}\n]]>" + xml_content[end:]
            else:
                cdata_block = f"<Source><expression><![CDATA[\n{standalone_code}\n]]></expression></Source>"
                if comp_type.lower() in ("table", "session") or "<DR_Module" in xml_content:
                    if "</DR_Module>" in xml_content:
                        idx = xml_content.rfind("</DR_Module>")
                        xml_content = xml_content[:idx] + f"  {cdata_block}\n" + xml_content[idx:]
                    else:
                        root_close_idx = xml_content.rfind("</")
                        if root_close_idx != -1:
                            xml_content = xml_content[:root_close_idx] + f"  <DR_Module>\n    {cdata_block}\n  </DR_Module>\n" + xml_content[root_close_idx:]
                else:
                    root_close_idx = xml_content.rfind("</")
                    if root_close_idx != -1:
                        xml_content = xml_content[:root_close_idx] + f"  {cdata_block}\n" + xml_content[root_close_idx:]

            target_file.write_text(xml_content, encoding="utf-8")

    # Non-Empty Source Guardrail
    ctype_lower = comp_type.lower()
    current_script = extract_script_from_xml(xml_content)
    is_empty = current_script is None or not current_script.strip()
    if is_empty:
        had_prior = bool((prior_script and prior_script.strip()) or has_standalone)
        is_prohibited = (
            ctype_lower in ("session", "library", "function", "report")
            or (ctype_lower == "table" and had_prior)
        )
        if is_prohibited:
            raise ServerSCMExecutionError(
                f"[PRE-PUT GUARDRAIL] Aborted Put for '{comp_name}' ({comp_type}): "
                f"Outgoing payload contains an empty source <expression>, but a non-empty script exists on disk or in previous XML. "
                f"Wiping out code on the server is prohibited.",
                component_name=comp_name,
                operation="Put",
            )

    return xml_content


def checkout_component(
    client: LNStudioServerClient,
    comp_type: str,
    comp_name: str,
    activity_dir: Path,
    project_name: str,
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
) -> CheckedOutPath:
    """
    Checks out a component on the Infor LN Server via authentic BDE DR_*.CheckOut,
    downloads the authentic component XML, clears the OS Read-Only flag, updates .admin,
    and returns a CheckedOutPath with the VerificationReceipt attached.
    """
    # 1. ADR 0006 Guardrail: tx* Extension Modeler components cannot be checked out in Studio
    if is_extension_component(comp_name):
        raise ReadOnlyComponentError(
            f"[ERROR] Failure checking-out the component. "
            f"Action on '{comp_name}' is not allowed in LN Studio. "
            f"Use session ttext1500m000 in LN UI to process extensions."
        )

    info = BDE_TYPE_MAP.get(comp_type.lower())
    if not info:
        raise ValueError(f"Unsupported component type '{comp_type}'")

    bde_name = info["bde"]
    meta = resolve_activity_scm_metadata(activity_dir)
    task_id = meta["taskName"] or activity_dir.name.split(" ")[0].strip("[]")
    label_uuid = meta["labelUUID"] or task_id
    eff_base_vrc = base_vrc if base_vrc != "B61O_a_ext" and base_vrc else (meta["baseVRC"] or "B61O_a_ext")
    dev_cp = dev_connection or meta["taskContext"] or f"{project_name}_dev"

    scm_enabled, reason = is_project_scm_enabled(activity_dir)
    target_file = get_target_component_path(activity_dir, comp_name, comp_type)
    if not scm_enabled:
        if target_file.exists():
            try:
                os.chmod(target_file, stat.S_IWRITE | stat.S_IREAD)
            except Exception:
                pass
        rel_path = target_file.relative_to(activity_dir).as_posix()
        from admin_sync import admin_after_checkout, normalize_admin_path
        norm_rel = normalize_admin_path(rel_path)
        try:
            if not admin_after_checkout(activity_dir, norm_rel):
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=True,
                    is_dirty=True,
                )
        except Exception:
            try:
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=True,
                    is_dirty=True,
                )
            except Exception:
                pass

        receipt = VerificationReceipt(
            component_name=comp_name,
            component_type=comp_type,
            operation="CheckOut",
            status="SUCCESS",
            server_timestamp=datetime.now(timezone.utc).isoformat(),
            version_id=eff_base_vrc,
            activity_name=task_id,
            activity_guid=label_uuid,
            receipt_token=hashlib.sha256(f"NON_SCM_CKO:{comp_name}:{task_id}".encode()).hexdigest()[:16],
            raw_summary=f"Non-SCM project ({reason}): SCM server lock skipped; component is writable locally.",
            scm_mode="NON_SCM",
        )
        result_path = CheckedOutPath(target_file)
        result_path.receipt = receipt
        return result_path

    req_xml = build_checkout_payload(
        bde_name=bde_name,
        comp_name=comp_name,
        comp_type=comp_type,
        base_vrc=eff_base_vrc,
        activity_name=task_id,
        task_label=label_uuid,
    )
    context_xml = build_activity_context_xml(
        activity_name=task_id,
        base_vrc=eff_base_vrc,
        connection_point=dev_cp,
        activity_guid=label_uuid,
    )

    resp_xml = client.do_bde_call(
        bde_name=bde_name,
        method_name="CheckOut",
        request_xml=req_xml,
        connection_point=dev_cp,
        context_xml=context_xml,
    )

    # Parse and verify server receipt BEFORE any local file or .admin modification
    receipt = parse_scm_receipt(
        response_xml=resp_xml,
        comp_name=comp_name,
        comp_type=comp_type,
        operation="CheckOut",
        activity_name=task_id,
        activity_guid=label_uuid,
        base_vrc=eff_base_vrc,
    )

    # Locate or create target file
    target_file = get_target_component_path(activity_dir, comp_name, comp_type)
    if target_file.exists():
        try:
            os.chmod(target_file, stat.S_IWRITE | stat.S_IREAD)
        except Exception:
            pass

    from generate_ln_table import compact_tde_xml
    target_file.write_text(compact_tde_xml(resp_xml), encoding="utf-8")
    try:
        os.chmod(target_file, stat.S_IWRITE | stat.S_IREAD)
    except Exception:
        pass

    # Update .admin SCM cache
    from admin_sync import admin_after_checkout, normalize_admin_path
    rel_path = target_file.relative_to(activity_dir).as_posix()
    norm_rel = normalize_admin_path(rel_path)
    try:
        if not admin_after_checkout(activity_dir, norm_rel):
            set_component_status(
                activity_path=activity_dir,
                rel_path=rel_path,
                is_created=False,
                is_checked_out=True,
                is_dirty=True,
            )
    except Exception:
        try:
            set_component_status(
                activity_path=activity_dir,
                rel_path=rel_path,
                is_created=False,
                is_checked_out=True,
                is_dirty=True,
            )
        except Exception:
            pass

    result_path = CheckedOutPath(target_file)
    result_path.receipt = receipt
    return result_path


def uncheckout_component(
    client: LNStudioServerClient,
    comp_type: str,
    comp_name: str,
    activity_dir: Path,
    project_name: str,
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
) -> VerificationReceipt:
    """
    Reverts a checked-out component via DR_*.UndoCheckOut, sets the local file to Read-Only,
    and updates .admin with isCheckedOut=False. Returns VerificationReceipt.
    """
    info = BDE_TYPE_MAP.get(comp_type.lower())
    if not info:
        raise ValueError(f"Unsupported component type '{comp_type}'")

    bde_name = info["bde"]
    meta = resolve_activity_scm_metadata(activity_dir)
    task_id = meta["taskName"] or activity_dir.name.split(" ")[0].strip("[]")
    label_uuid = meta["labelUUID"] or task_id
    eff_base_vrc = base_vrc if base_vrc != "B61O_a_ext" and base_vrc else (meta["baseVRC"] or "B61O_a_ext")
    dev_cp = dev_connection or meta["taskContext"] or f"{project_name}_dev"

    scm_enabled, reason = is_project_scm_enabled(activity_dir)
    if not scm_enabled:
        target_file = find_component_file(activity_dir, comp_name, comp_type)
        if target_file and target_file.exists():
            rel_path = target_file.relative_to(activity_dir).as_posix()
            from admin_sync import admin_after_uncheckout, normalize_admin_path
            norm_rel = normalize_admin_path(rel_path)
            try:
                if not admin_after_uncheckout(activity_dir, norm_rel):
                    set_component_status(
                        activity_path=activity_dir,
                        rel_path=rel_path,
                        is_created=False,
                        is_checked_out=False,
                        is_dirty=False,
                    )
            except Exception:
                try:
                    set_component_status(
                        activity_path=activity_dir,
                        rel_path=rel_path,
                        is_created=False,
                        is_checked_out=False,
                        is_dirty=False,
                    )
                except Exception:
                    pass
        receipt = VerificationReceipt(
            component_name=comp_name,
            component_type=comp_type,
            operation="UndoCheckOut",
            status="SUCCESS",
            server_timestamp=datetime.now(timezone.utc).isoformat(),
            version_id=eff_base_vrc,
            activity_name=task_id,
            activity_guid=label_uuid,
            receipt_token=hashlib.sha256(f"NON_SCM_UNCKO:{comp_name}:{task_id}".encode()).hexdigest()[:16],
            raw_summary=f"Non-SCM project ({reason}): Reverted local checkout state in .admin.",
            scm_mode="NON_SCM",
        )
        return receipt

    req_xml = build_uncheckout_payload(
        bde_name=bde_name,
        comp_name=comp_name,
        comp_type=comp_type,
    )
    context_xml = build_activity_context_xml(
        activity_name=task_id,
        base_vrc=eff_base_vrc,
        connection_point=dev_cp,
        activity_guid=label_uuid,
    )

    resp_xml = client.do_bde_call(
        bde_name=bde_name,
        method_name="UndoCheckOut",
        request_xml=req_xml,
        connection_point=dev_cp,
        context_xml=context_xml,
    )

    receipt = parse_scm_receipt(
        response_xml=resp_xml,
        comp_name=comp_name,
        comp_type=comp_type,
        operation="UndoCheckOut",
        activity_name=task_id,
        activity_guid=label_uuid,
        base_vrc=eff_base_vrc,
    )

    target_file = find_component_file(activity_dir, comp_name, comp_type)
    if target_file and target_file.exists():
        try:
            os.chmod(target_file, stat.S_IREAD)
        except Exception:
            pass

        rel_path = target_file.relative_to(activity_dir).as_posix()
        from admin_sync import admin_after_uncheckout, normalize_admin_path
        norm_rel = normalize_admin_path(rel_path)
        try:
            if not admin_after_uncheckout(activity_dir, norm_rel):
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=False,
                    is_dirty=False,
                )
        except Exception:
            try:
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=False,
                    is_dirty=False,
                )
            except Exception:
                pass

    return receipt


def _is_missing_on_server_error(err: Exception) -> bool:
    msg = str(err).lower()
    return any(
        needle in msg
        for needle in ("not found", "does not exist", "unknownobject", "has not been checked out", "not checked out")
    )


def _ensure_dr_create_and_checkout(
    client: LNStudioServerClient,
    bde_name: str,
    comp_type: str,
    comp_name: str,
    content_xml: str,
    eff_base_vrc: str,
    task_id: str,
    label_uuid: str,
    dev_cp: str,
    context_xml: str,
) -> None:
    """Registers a new component on the server via DR_Create and checks it out into the current activity."""
    from generate_ln_table import compact_tde_xml
    compacted = compact_tde_xml(content_xml)
    try:
        client.do_bde_call(
            bde_name=bde_name,
            method_name="DR_Create",
            request_xml=compacted,
            connection_point=dev_cp,
            context_xml=context_xml,
            mode="BDE",
        )
    except Exception as create_err:
        if "already exist" not in str(create_err).lower():
            raise

    cko_payload = build_checkout_payload(
        bde_name=bde_name,
        comp_name=comp_name,
        comp_type=comp_type,
        base_vrc=eff_base_vrc,
        activity_name=task_id,
        task_label=label_uuid,
    )
    client.do_bde_call(
        bde_name=bde_name,
        method_name="CheckOut",
        request_xml=cko_payload,
        connection_point=dev_cp,
        context_xml=context_xml,
    )


def put_component(
    client: LNStudioServerClient,
    comp_type: str,
    comp_name: str,
    activity_dir: Path,
    project_name: str,
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
) -> VerificationReceipt:
    """
    Uploads modified component XML to the server Activity workarea via DR_*.Put
    with Pre-Put Script Merge & Non-Empty Source Guardrail, and updates .admin via after_put.
    For new/unregistered components, transparently runs DR_Create -> CheckOut -> Put.
    Returns VerificationReceipt.
    """
    info = BDE_TYPE_MAP.get(comp_type.lower())
    if not info:
        raise ValueError(f"Unsupported component type '{comp_type}'")

    bde_name = info["bde"]
    meta = resolve_activity_scm_metadata(activity_dir)
    task_id = meta["taskName"] or activity_dir.name.split(" ")[0].strip("[]")
    label_uuid = meta["labelUUID"] or task_id
    eff_base_vrc = base_vrc if base_vrc != "B61O_a_ext" and base_vrc else (meta["baseVRC"] or "B61O_a_ext")
    dev_cp = dev_connection or meta["taskContext"] or f"{project_name}_dev"

    target_file = find_component_file(activity_dir, comp_name, comp_type)
    if not target_file or not target_file.exists():
        raise FileNotFoundError(f"Component file not found for '{comp_name}' in {activity_dir}")

    # Pre-Put Script Merge & Non-Empty Source Guardrail
    from generate_ln_table import compact_tde_xml
    content = compact_tde_xml(pre_put_script_merge_and_validate(activity_dir, target_file, comp_name, comp_type))

    context_xml = build_activity_context_xml(
        activity_name=task_id,
        base_vrc=eff_base_vrc,
        connection_point=dev_cp,
        activity_guid=label_uuid,
    )

    try:
        resp_xml = client.do_bde_call(
            bde_name=bde_name,
            method_name="Put",
            request_xml=content,
            connection_point=dev_cp,
            context_xml=context_xml,
        )
    except Exception as e:
        if not _is_missing_on_server_error(e):
            raise
        _ensure_dr_create_and_checkout(
            client=client,
            bde_name=bde_name,
            comp_type=comp_type,
            comp_name=comp_name,
            content_xml=content,
            eff_base_vrc=eff_base_vrc,
            task_id=task_id,
            label_uuid=label_uuid,
            dev_cp=dev_cp,
            context_xml=context_xml,
        )
        resp_xml = client.do_bde_call(
            bde_name=bde_name,
            method_name="Put",
            request_xml=content,
            connection_point=dev_cp,
            context_xml=context_xml,
        )

    receipt = parse_scm_receipt(
        response_xml=resp_xml,
        comp_name=comp_name,
        comp_type=comp_type,
        operation="Put",
        activity_name=task_id,
        activity_guid=label_uuid,
        base_vrc=eff_base_vrc,
    )

    from admin_sync import admin_after_put, normalize_admin_path
    rel_path = target_file.relative_to(activity_dir).as_posix()
    norm_rel = normalize_admin_path(rel_path)
    try:
        admin_after_put(activity_dir, norm_rel)
    except Exception as e:
        print(f"[WARN] Failed to run admin_after_put for {norm_rel}: {e}", file=sys.stderr)

    return receipt


def checkin_component(
    client: LNStudioServerClient,
    comp_type: str,
    comp_name: str,
    activity_dir: Path,
    project_name: str,
    comment: str = "Automated check-in for LN UI Cloud testing",
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
) -> VerificationReceipt:
    """
    Uploads and checks in a component via DR_*.CheckIn with Pre-Put Script Merge & Non-Empty
    Source Guardrail, sets local file to Read-Only, and updates .admin via after_checkin.
    Returns VerificationReceipt.
    """
    if is_extension_component(comp_name):
        raise ReadOnlyComponentError(
            f"[ERROR] Failure checking-in the component. "
            f"Action on '{comp_name}' is not allowed in LN Studio. "
            f"Use session ttext1500m000 in LN UI to process extensions."
        )

    info = BDE_TYPE_MAP.get(comp_type.lower())
    if not info:
        raise ValueError(f"Unsupported component type '{comp_type}'")

    bde_name = info["bde"]
    meta = resolve_activity_scm_metadata(activity_dir)
    task_id = meta["taskName"] or activity_dir.name.split(" ")[0].strip("[]")
    label_uuid = meta["labelUUID"] or task_id
    eff_base_vrc = base_vrc if base_vrc != "B61O_a_ext" and base_vrc else (meta["baseVRC"] or "B61O_a_ext")
    dev_cp = dev_connection or meta["taskContext"] or f"{project_name}_dev"
    task_doc = meta["taskDocumentation"] or comment

    target_file = find_component_file(activity_dir, comp_name, comp_type)
    if not target_file or not target_file.exists():
        raise FileNotFoundError(f"Component file not found for '{comp_name}' in {activity_dir}")

    # Pre-Put Script Merge & Non-Empty Source Guardrail
    from generate_ln_table import compact_tde_xml
    content = pre_put_script_merge_and_validate(activity_dir, target_file, comp_name, comp_type)
    req_xml = compact_tde_xml(build_checkin_payload(content, comment))

    scm_enabled, reason = is_project_scm_enabled(activity_dir)
    if not scm_enabled:
        target_file.write_text(req_xml, encoding="utf-8")
        rel_path = target_file.relative_to(activity_dir).as_posix()
        from admin_sync import admin_after_checkin, normalize_admin_path
        norm_rel = normalize_admin_path(rel_path)
        try:
            if not admin_after_checkin(activity_dir, norm_rel):
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=False,
                    is_dirty=False,
                )
        except Exception:
            try:
                set_component_status(
                    activity_path=activity_dir,
                    rel_path=rel_path,
                    is_created=False,
                    is_checked_out=False,
                    is_dirty=False,
                )
            except Exception:
                pass
        receipt = VerificationReceipt(
            component_name=comp_name,
            component_type=comp_type,
            operation="CheckIn",
            status="SUCCESS",
            server_timestamp=datetime.now(timezone.utc).isoformat(),
            version_id=eff_base_vrc,
            activity_name=task_id,
            activity_guid=label_uuid,
            receipt_token=hashlib.sha256(f"NON_SCM_CKI:{comp_name}:{comment}".encode()).hexdigest()[:16],
            raw_summary=f"Non-SCM project ({reason}): Embedded check-in documentation '{comment}' into component definition.",
            scm_mode="NON_SCM",
        )
        return receipt

    context_xml = build_activity_context_xml(
        activity_name=task_id,
        base_vrc=eff_base_vrc,
        connection_point=dev_cp,
        activity_guid=label_uuid,
        documentation=task_doc,
    )

    try:
        resp_xml = client.do_bde_call(
            bde_name=bde_name,
            method_name="CheckIn",
            request_xml=req_xml,
            connection_point=dev_cp,
            context_xml=context_xml,
        )
    except Exception as e:
        if not _is_missing_on_server_error(e):
            raise
        _ensure_dr_create_and_checkout(
            client=client,
            bde_name=bde_name,
            comp_type=comp_type,
            comp_name=comp_name,
            content_xml=content,
            eff_base_vrc=eff_base_vrc,
            task_id=task_id,
            label_uuid=label_uuid,
            dev_cp=dev_cp,
            context_xml=context_xml,
        )
        resp_xml = client.do_bde_call(
            bde_name=bde_name,
            method_name="CheckIn",
            request_xml=req_xml,
            connection_point=dev_cp,
            context_xml=context_xml,
        )

    # Verify server response receipt BEFORE updating local file permissions or .admin
    receipt = parse_scm_receipt(
        response_xml=resp_xml,
        comp_name=comp_name,
        comp_type=comp_type,
        operation="CheckIn",
        activity_name=task_id,
        activity_guid=label_uuid,
        base_vrc=eff_base_vrc,
    )

    # Set to Read-Only upon verified server success
    try:
        os.chmod(target_file, stat.S_IREAD)
    except Exception:
        pass

    rel_path = target_file.relative_to(activity_dir).as_posix()
    from admin_sync import admin_after_checkin, normalize_admin_path
    norm_rel = normalize_admin_path(rel_path)
    try:
        if not admin_after_checkin(activity_dir, norm_rel):
            set_component_status(
                activity_path=activity_dir,
                rel_path=rel_path,
                is_created=False,
                is_checked_out=False,
                is_dirty=False,
            )
    except Exception:
        try:
            set_component_status(
                activity_path=activity_dir,
                rel_path=rel_path,
                is_created=False,
                is_checked_out=False,
                is_dirty=False,
            )
        except Exception:
            pass

    return receipt


# =========================================================================
# Ticket 03 & 04: Batch Activity SCM, Dirty Discovery & Extension Segregation
# =========================================================================

def get_component_type_from_extension(ext: str) -> Optional[str]:
    """Infers component type from file extension."""
    norm_ext = ext.lower()
    for c_type, info in BDE_TYPE_MAP.items():
        if info["ext"] == norm_ext:
            return c_type
    return None


def get_component(*args, **kwargs):
    """Delegates to ln_component_explorer.get_component for unified SCM engine access."""
    from ln_component_explorer import get_component as _explorer_get_component
    return _explorer_get_component(*args, **kwargs)


def discover_dirty_components(activity_dir: Path) -> List[Dict[str, Any]]:
    """
    Scans the activity workspace directory and returns a sorted list of dirty / modified components
    in architectural dependency order.
    Inspects:
    1. .admin cache (isCheckedOut=True or isDirty=True)
    2. Writable files on disk across managed component directories
    3. Git status (if workspace is inside a git repository)
    """
    found_map: Dict[str, Dict[str, Any]] = {}

    # 1. Inspect .admin cache
    try:
        admin_comps = list_admin_components(activity_dir)
        for c in admin_comps:
            if c.get("isCheckedOut") or c.get("isDirty"):
                rel_p = c["path"]
                full_p = activity_dir / rel_p
                ext = full_p.suffix.lower()
                comp_type = get_component_type_from_extension(ext)
                if comp_type:
                    comp_name = full_p.stem
                    found_map[comp_name] = {
                        "name": comp_name,
                        "type": comp_type,
                        "path": full_p,
                        "rel_path": rel_p,
                        "is_extension": is_extension_component(comp_name) or comp_type == "extension",
                    }
    except Exception:
        pass

    # 2. Inspect filesystem for writable or modified component files
    valid_exts = {info["ext"] for info in BDE_TYPE_MAP.values()}
    for root, dirs, files in os.walk(activity_dir):
        # Skip .metadata and RemoteSystemsTempFiles
        if any(ignored in root for ignored in (".metadata", "RemoteSystemsTempFiles", ".git")):
            continue
        for f in files:
            p = Path(root) / f
            ext = p.suffix.lower()
            if ext in valid_exts:
                comp_type = get_component_type_from_extension(ext)
                comp_name = p.stem
                if comp_type and comp_name not in found_map:
                    # Check writable status or modification
                    try:
                        is_writable = (p.stat().st_mode & stat.S_IWRITE) != 0
                    except Exception:
                        is_writable = False

                    if is_writable:
                        found_map[comp_name] = {
                            "name": comp_name,
                            "type": comp_type,
                            "path": p,
                            "rel_path": p.relative_to(activity_dir).as_posix(),
                            "is_extension": is_extension_component(comp_name) or comp_type == "extension",
                        }

    # 3. Inspect git status if workspace is a git repo
    try:
        git_res = subprocess.run(
            ["git", "status", "--porcelain", str(activity_dir)],
            capture_output=True,
            text=True,
            check=False,
        )
        if git_res.returncode == 0:
            for line in git_res.stdout.splitlines():
                if len(line) >= 4:
                    status_flag = line[:2]
                    git_rel = line[3:].strip().strip('"')
                    git_p = Path(git_rel)
                    ext = git_p.suffix.lower()
                    if ext in valid_exts:
                        comp_type = get_component_type_from_extension(ext)
                        comp_name = git_p.stem
                        if comp_type and comp_name not in found_map:
                            found_map[comp_name] = {
                                "name": comp_name,
                                "type": comp_type,
                                "path": activity_dir / git_rel if not git_p.is_absolute() else git_p,
                                "rel_path": git_rel,
                                "is_extension": is_extension_component(comp_name) or comp_type == "extension",
                            }
    except Exception:
        pass

    # Sort in architectural dependency order
    def _order_key(item: Dict[str, Any]) -> int:
        c_type = item.get("type", "").lower()
        if c_type in DEPENDENCY_ORDER:
            return DEPENDENCY_ORDER.index(c_type)
        return 99

    ordered_list = sorted(found_map.values(), key=_order_key)
    return ordered_list


def segregate_extension_components(
    components: List[Dict[str, Any]],
) -> Tuple[List[Dict[str, Any]], List[Dict[str, Any]]]:
    """
    Segregates standard LN Studio components from Extension Modeler components (ADR 0006).
    Returns (standard_components, extension_components).
    """
    standard = []
    extensions = []
    for c in components:
        comp_name = c["name"]
        comp_type = c.get("type", "")
        if is_extension_component(comp_name) or comp_type == "extension":
            extensions.append(c)
        else:
            standard.append(c)
    return standard, extensions


def format_extension_guide_markdown(
    segregated_components: List[Dict[str, Any]],
    activity_dir: Path,
) -> str:
    """
    Generates Guide-and-Paste Markdown documentation for LN UI session ttext1500m000
    for segregated Extension Modeler components (ADR 0006).
    """
    if not segregated_components:
        return ""

    lines = [
        "### Infor LN Extension Modeler Guide-and-Paste (ADR 0006)",
        "The following extension components are segregated from LN Studio BDE SCM.",
        "Please open Infor LN UI, navigate to session `ttext1500m000` (Extension Modeler), and paste the code:\n",
    ]

    for ext_comp in segregated_components:
        comp_name = ext_comp["name"]
        comp_path = ext_comp.get("path")
        code = ""
        if comp_path and Path(comp_path).exists():
            try:
                code = Path(comp_path).read_text(encoding="utf-8")
            except Exception:
                code = ""

        lines.append(f"#### Extension Component: `{comp_name}`")
        lines.append(f"- **Target Session**: `ttext1500m000`")
        lines.append(f"- **File Location**: `{comp_path}`")
        lines.append("```4gl")
        lines.append(code.strip())
        lines.append("```\n")

    return "\n".join(lines)


def checkout_activity(
    client: LNStudioServerClient,
    activity_dir: Path,
    project_name: str,
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
    components: Optional[List[Tuple[str, str]]] = None,
) -> Dict[str, Any]:
    """
    Batch Check-Out for all components in an activity.
    Iterates in architectural dependency order.
    Halts immediately on first failure without blind rollback.
    """
    from admin_sync import validate_activity_layout
    layout_errs = validate_activity_layout(activity_dir)
    if layout_errs:
        raise ValueError(
            f"Single-XML TDE layout violation in activity '{activity_dir}': "
            + "; ".join(layout_errs)
        )

    task_id = activity_dir.name.split(" ")[0].strip("[]")
    dev_cp = dev_connection or f"{project_name}_dev"

    if components:
        comp_list = []
        for c_type, c_name in components:
            comp_list.append({
                "name": c_name,
                "type": c_type,
                "is_extension": is_extension_component(c_name) or c_type == "extension",
            })
    else:
        comp_list = discover_dirty_components(activity_dir)
        if not comp_list:
            # Check all managed files in activity
            all_found = []
            for root, _, files in os.walk(activity_dir):
                for f in files:
                    ext = Path(f).suffix.lower()
                    c_type = get_component_type_from_extension(ext)
                    if c_type:
                        c_name = Path(f).stem
                        all_found.append({
                            "name": c_name,
                            "type": c_type,
                            "path": Path(root) / f,
                            "is_extension": is_extension_component(c_name) or c_type == "extension",
                        })
            comp_list = all_found

    def _order_key(item: Dict[str, Any]) -> int:
        c_type = item.get("type", "").lower()
        return DEPENDENCY_ORDER.index(c_type) if c_type in DEPENDENCY_ORDER else 99
    comp_list = sorted(comp_list, key=_order_key)

    standard_comps, extension_comps = segregate_extension_components(comp_list)
    receipts: List[VerificationReceipt] = []

    for comp in standard_comps:
        c_name = comp["name"]
        c_type = comp["type"]
        try:
            path_res = checkout_component(
                client=client,
                comp_type=c_type,
                comp_name=c_name,
                activity_dir=activity_dir,
                project_name=project_name,
                base_vrc=base_vrc,
                dev_connection=dev_cp,
            )
            if hasattr(path_res, "receipt") and path_res.receipt:
                receipts.append(path_res.receipt)
        except Exception as e:
            # Halt immediately on first failure without rolling back already successful check-outs
            raise ServerSCMExecutionError(
                f"Batch CheckOut halted on '{c_name}' ({c_type}): {e}. "
                f"Successfully checked out {len(receipts)} components prior to failure.",
                component_name=c_name,
                operation="CheckOut",
            ) from e

    # Touch timestamps to assist LN Studio UI cache
    try:
        activity_dir.touch(exist_ok=True)
    except Exception:
        pass

    return {
        "activity": task_id,
        "checked_out_count": len(receipts),
        "receipts": [r.to_dict() for r in receipts],
        "segregated_extensions": extension_comps,
        "extension_guide_markdown": format_extension_guide_markdown(extension_comps, activity_dir),
        "f5_refresh_prompt": "Please press F5 (Refresh) in Infor LN Studio (Eclipse) to display updated server checkout status.",
    }


def checkin_activity(
    client: LNStudioServerClient,
    activity_dir: Path,
    project_name: str,
    comment: str = "Automated activity check-in",
    base_vrc: str = "B61O_a_ext",
    dev_connection: Optional[str] = None,
    components: Optional[List[Tuple[str, str]]] = None,
) -> Dict[str, Any]:
    """
    Batch Check-In for all modified components in an activity with a single comment.
    Automatically segregates Extension Modeler components (ADR 0006).
    Iterates standard components in architectural dependency order.
    Halts immediately on first failure without blind rollback.
    """
    from admin_sync import validate_activity_layout
    layout_errs = validate_activity_layout(activity_dir)
    if layout_errs:
        raise ValueError(
            f"Single-XML TDE layout violation in activity '{activity_dir}': "
            + "; ".join(layout_errs)
        )

    task_id = activity_dir.name.split(" ")[0].strip("[]")
    dev_cp = dev_connection or f"{project_name}_dev"

    if components:
        comp_list = []
        for c_type, c_name in components:
            comp_list.append({
                "name": c_name,
                "type": c_type,
                "is_extension": is_extension_component(c_name) or c_type == "extension",
            })
    else:
        comp_list = discover_dirty_components(activity_dir)

    def _order_key(item: Dict[str, Any]) -> int:
        c_type = item.get("type", "").lower()
        return DEPENDENCY_ORDER.index(c_type) if c_type in DEPENDENCY_ORDER else 99
    comp_list = sorted(comp_list, key=_order_key)

    standard_comps, extension_comps = segregate_extension_components(comp_list)
    receipts: List[VerificationReceipt] = []

    for comp in standard_comps:
        c_name = comp["name"]
        c_type = comp["type"]
        try:
            receipt = checkin_component(
                client=client,
                comp_type=c_type,
                comp_name=c_name,
                activity_dir=activity_dir,
                project_name=project_name,
                comment=comment,
                base_vrc=base_vrc,
                dev_connection=dev_cp,
            )
            receipts.append(receipt)
        except Exception as e:
            # Halt immediately on first failure without reverting already successful check-ins
            raise ServerSCMExecutionError(
                f"Batch CheckIn halted on '{c_name}' ({c_type}): {e}. "
                f"Successfully checked in {len(receipts)} components prior to failure.",
                component_name=c_name,
                operation="CheckIn",
            ) from e

    # Touch timestamps to assist LN Studio UI cache
    try:
        activity_dir.touch(exist_ok=True)
    except Exception:
        pass

    return {
        "activity": task_id,
        "checked_in_count": len(receipts),
        "receipts": [r.to_dict() for r in receipts],
        "segregated_extensions": extension_comps,
        "extension_guide_markdown": format_extension_guide_markdown(extension_comps, activity_dir),
        "f5_refresh_prompt": "Please press F5 (Refresh) in Infor LN Studio (Eclipse) to display updated server check-in status.",
    }
