#!/usr/bin/env python3
"""
ln_report_pers.py — LNUI Report Designer (reportPersonalizations XML & .zip)
inspect, validate, pack, and unpack utility (ADR 0027).

Pure stdlib implementation maintaining strict parity with Rust `ln_model::report_pers`.
"""

from __future__ import annotations

import argparse
import json
import os
import posixpath
import re
import sys
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple


OS_JUNK_NAMES = {".DS_Store", "Thumbs.db", "desktop.ini"}
PRINTABLE_TAGS = ("field", "text", "label", "special")


def _props_dict(elem: ET.Element) -> Dict[str, str]:
    """Extracts `<properties><property><name>...</name><value>...</value></property></properties>`."""
    out: Dict[str, str] = {}
    props = elem.find("properties")
    if props is None:
        return out
    for prop in props.findall("property"):
        name = prop.findtext("name")
        if name is not None:
            out[name] = prop.findtext("value") or ""
    return out


def is_layout_active(pers: str, expr_pers: str) -> bool:
    """Returns True when a `<layout>` layer is active at runtime (`pers="yes"` or enabled `pers="new"`)."""
    if pers == "no":
        return False
    ep = expr_pers.strip().lower()
    if ep == "0" or ep.startswith("0 "):
        return False
    return pers in ("yes", "new")


def _normalize_rel_path(raw: str) -> str:
    norm = raw.replace("\\", "/").lstrip("./")
    return norm


def _load_bundle(target_path: Path) -> Tuple[str, Dict[str, bytes], List[str]]:
    """Loads an unpacked export directory or `.zip` bundle into memory."""
    if not target_path.exists():
        raise FileNotFoundError(f"Target path does not exist: {target_path}")

    files: Dict[str, bytes] = {}
    raw_entries: List[str] = []

    if target_path.is_dir():
        for root, _, filenames in os.walk(target_path):
            for fname in sorted(filenames):
                if fname in OS_JUNK_NAMES:
                    continue
                fp = Path(root) / fname
                rel = fp.relative_to(target_path).as_posix()
                files[rel] = fp.read_bytes()
        return "dir", files, raw_entries

    if target_path.is_file() and target_path.suffix.lower() == ".zip":
        with zipfile.ZipFile(target_path, "r") as zf:
            for info in zf.infolist():
                raw_entries.append(info.filename)
                if info.is_dir() or info.filename.endswith(("/", "\\")):
                    continue
                norm = _normalize_rel_path(info.filename)
                base = posixpath.basename(norm)
                if base in OS_JUNK_NAMES:
                    continue
                files[norm] = zf.read(info.filename)
        return "zip", files, raw_entries

    raise ValueError(f"Target must be a directory or .zip file: {target_path}")


def _find_pers_files(files: Dict[str, bytes]) -> List[str]:
    return sorted(
        k for k in files.keys()
        if "/" not in k and k.startswith("report_personalization_")
    )


def _parse_export_config(raw: bytes) -> Dict[str, Any]:
    root = ET.fromstring(raw.decode("utf-8", errors="strict"))
    if root.tag != "header":
        raise ValueError(f"Expected <header> root in ExportConfiguration_h, got <{root.tag}>")
    file_info = root.find("./selectionInfo/FileInfo")
    rng = root.find("./selectionInfo/reportPersonalization/range")
    lvl = root.find("./selectionInfo/reportPersonalization/level")
    return {
        "date": (root.findtext("date") or "").strip(),
        "version": (root.findtext("version") or "").strip(),
        "applicationRelease": (root.findtext("applicationRelease") or "").strip(),
        "file": file_info.attrib.get("file", "") if file_info is not None else "",
        "reportFrom": rng.attrib.get("reportFrom", "") if rng is not None else "",
        "reportTo": rng.attrib.get("reportTo", "") if rng is not None else "",
        "level": {
            "user": lvl.attrib.get("user", "0") if lvl is not None else "0",
            "company": lvl.attrib.get("company", "0") if lvl is not None else "0",
            "demRole": lvl.attrib.get("demRole", "0") if lvl is not None else "0",
        },
    }


def _parse_images_manifest(raw: bytes) -> List[Dict[str, str]]:
    root = ET.fromstring(raw.decode("utf-8", errors="strict"))
    if root.tag != "images":
        raise ValueError(f"Expected <images> root in report_images.xml, got <{root.tag}>")
    out: List[Dict[str, str]] = []
    for img in root.findall("image"):
        guid = img.attrib.get("guid", "")
        pers_el = img.find("pers")
        out.append({
            "guid": guid,
            "filename": guid.replace("/", "_"),
            "cpac": pers_el.attrib.get("cpac", "") if pers_el is not None else "",
            "cmod": pers_el.attrib.get("cmod", "") if pers_el is not None else "",
            "crep": pers_el.attrib.get("crep", "") if pers_el is not None else "",
            "culv": pers_el.attrib.get("culv", "") if pers_el is not None else "",
        })
    return out


def _extract_pers_context(pers_root: ET.Element) -> Tuple[str, Optional[ET.Element]]:
    if pers_root.tag != "reportPersonalizations":
        raise ValueError(f"Expected <reportPersonalizations> root, got <{pers_root.tag}>")
    cpac_el = pers_root.find("cpac")
    cmod_el = cpac_el.find("cmod") if cpac_el is not None else None
    crep_el = cmod_el.find("crep") if cmod_el is not None else None
    cpac = cpac_el.attrib.get("cpackage", "") if cpac_el is not None else ""
    cmod = cmod_el.attrib.get("cmodule", "") if cmod_el is not None else ""
    crep = crep_el.attrib.get("creport", "") if crep_el is not None else ""
    report_code = f"{cpac}{cmod}{crep}"
    rpt_el = pers_root.find(".//pxml/report")
    return report_code, rpt_el


def _extract_inputfields(rpt_el: ET.Element) -> List[Dict[str, str]]:
    out: List[Dict[str, str]] = []
    for inp in rpt_el.findall("./inputfields/inputfield"):
        props = _props_dict(inp)
        out.append({
            "field": props.get("field", ""),
            "sortMode": props.get("sortMode", "none"),
            "sortSequence": props.get("sortSequence", "99"),
            "domain": props.get("domain", ""),
        })
    return out


def _element_label(tag: str, props: Dict[str, str]) -> str:
    if tag == "text":
        return props.get("text", "")
    if tag == "field":
        return props.get("printExpression", "")
    if tag == "label":
        return props.get("label", "") or props.get("code", "")
    return props.get("type", "") or props.get("name", "")


def inspect_report_pers(
    target_path: Path | str,
    layout_filter: Optional[str] = None,
    active_only: bool = False,
) -> Dict[str, Any]:
    """Inspects an LNUI Report Designer export directory or `.zip` archive."""
    path = Path(target_path)
    source_kind, files, _ = _load_bundle(path)

    export_cfg: Dict[str, Any] = {}
    if "ExportConfiguration_h" in files:
        export_cfg = _parse_export_config(files["ExportConfiguration_h"])

    images: List[Dict[str, str]] = []
    if "report_images.xml" in files:
        images = _parse_images_manifest(files["report_images.xml"])

    pers_files = _find_pers_files(files)
    if not pers_files:
        raise ValueError("Missing report_personalization_* XML payload in bundle")

    pers_name = pers_files[0]
    pers_root = ET.fromstring(files[pers_name].decode("utf-8", errors="strict"))
    report_code, rpt_el = _extract_pers_context(pers_root)
    if rpt_el is None:
        raise ValueError(f"Missing <pxml><report> node in {pers_name}")

    rpt_props = _props_dict(rpt_el)
    page_width = int(rpt_props.get("pageWidth", "132") or "132")
    inputfields = _extract_inputfields(rpt_el)
    sorted_fields = [f for f in inputfields if f["sortMode"] != "none" and f["sortSequence"] != "99"]

    layouts_out: List[Dict[str, Any]] = []
    for lay in rpt_el.findall("./layouts/layout"):
        lid = lay.findtext("id") or ""
        if layout_filter and layout_filter not in lid:
            continue
        pers = lay.attrib.get("pers", "")
        seq_pers = lay.attrib.get("seqPers", "")
        lprops = _props_dict(lay)
        expr_pers = lprops.get("exprPers", "")
        active = is_layout_active(pers, expr_pers)
        if active_only and not active:
            continue

        rows_out: List[Dict[str, Any]] = []
        for row in lay.findall("row"):
            rid = row.findtext("id") or ""
            elems_out: List[Dict[str, Any]] = []
            for ch in row:
                if ch.tag not in PRINTABLE_TAGS:
                    continue
                props = _props_dict(ch)
                col_s = props.get("column", "").strip()
                len_s = props.get("printLength", "").strip()
                col = int(col_s) if col_s.lstrip("-").isdigit() else 0
                plen = int(len_s) if len_s.lstrip("-").isdigit() else 0
                dl_s = props.get("dataLength", "").strip()
                dlen = int(dl_s) if dl_s.isdigit() else 0
                elems_out.append({
                    "tag": ch.tag,
                    "column": col,
                    "printLength": plen,
                    "alignment": props.get("alignment", ""),
                    "labelOrExpr": _element_label(ch.tag, props),
                    "dataLength": dlen,
                    "printCondition": props.get("printCondition", ""),
                })
            rows_out.append({"id": rid, "elements": elems_out})

        layouts_out.append({
            "id": lid,
            "pers": pers,
            "seqPers": seq_pers,
            "exprPers": expr_pers,
            "active": active,
            "rowCount": len(rows_out),
            "rows": rows_out,
        })

    return {
        "target": str(path),
        "sourceKind": source_kind,
        "reportCode": report_code,
        "personalizationFile": pers_name,
        "version": pers_root.attrib.get("version", ""),
        "level": pers_root.attrib.get("level", ""),
        "pageWidth": page_width,
        "exportConfiguration": export_cfg,
        "images": images,
        "inputfieldCount": len(inputfields),
        "sortedInputfields": sorted_fields,
        "layouts": layouts_out,
    }


def _add_diag(
    diags: List[Dict[str, str]],
    code: str,
    severity: str,
    location: str,
    message: str,
) -> None:
    diags.append({
        "code": code,
        "severity": severity,
        "location": location,
        "message": message,
    })


def _check_zip_structure(raw_entries: List[str], files: Dict[str, bytes], diags: List[Dict[str, str]]) -> bool:
    """Validates RPD002 root-level ZIP archive contract. Returns True if wrapper-nested."""
    has_wrapper = False
    for entry in raw_entries:
        if "\\" in entry:
            _add_diag(
                diags,
                "RPD002",
                "ERROR",
                entry,
                "ZIP archive entry uses backslash '\\' instead of POSIX '/' separator.",
            )
        norm = entry.replace("\\", "/")
        parts = [p for p in norm.split("/") if p]
        if norm.startswith("/") or ".." in parts:
            _add_diag(
                diags,
                "RPD002",
                "ERROR",
                entry,
                "ZIP archive contains unsafe absolute or '..' path traversal segment.",
            )

    if "ExportConfiguration_h" not in files:
        nested = [k for k in files.keys() if k.endswith("/ExportConfiguration_h")]
        if nested:
            has_wrapper = True
            _add_diag(
                diags,
                "RPD002",
                "ERROR",
                nested[0],
                "Archive entries are nested inside a wrapper folder; LNUI requires ExportConfiguration_h and payloads at the ZIP root.",
            )
    return has_wrapper


def _check_rpt_parity(
    rpt_path: Path,
    pers_inputfields: List[Dict[str, str]],
    diags: List[Dict[str, str]],
) -> None:
    """Validates RPD007 (sort parity) and RPD011 (zero-row base layout trap) against DR_Report (.rpt)."""
    if not rpt_path.is_file():
        _add_diag(diags, "RPD001", "ERROR", str(rpt_path), f"Referenced .rpt file does not exist: {rpt_path}")
        return
    try:
        rpt_root = ET.parse(rpt_path).getroot()
    except ET.ParseError as e:
        _add_diag(diags, "RPD001", "ERROR", str(rpt_path), f"Malformed .rpt XML: {e}")
        return

    if rpt_root.tag != "DR_Report":
        _add_diag(diags, "RPD001", "ERROR", str(rpt_path), f"Expected <DR_Report> root in .rpt, got <{rpt_root.tag}>")
        return

    rpt_sorted: List[Tuple[int, str, str]] = []
    for inf in rpt_root.findall(".//InputField"):
        fname = (inf.findtext("fieldname") or "").strip()
        sseq_s = (inf.findtext("sortSequence") or "99").strip()
        smode = (inf.findtext("sortMode") or "1").strip()
        if smode != "1" and sseq_s != "99":
            seq_val = int(sseq_s) if sseq_s.isdigit() else 999
            rpt_sorted.append((seq_val, fname, smode))

    rpt_sorted.sort(key=lambda x: x[0])
    for idx, (seq_val, fname, _) in enumerate(rpt_sorted):
        if seq_val != idx:
            _add_diag(
                diags,
                "RPD007",
                "ERROR",
                str(rpt_path),
                f"DR_Report InputField '{fname}' has sortSequence={seq_val}, expected 0-based {idx}.",
            )

    rpt_names = [x[1] for x in rpt_sorted]
    pers_names = [
        f["field"] for f in pers_inputfields
        if f["sortMode"] != "none" and f["sortSequence"] != "99"
    ]
    if rpt_names != pers_names:
        _add_diag(
            diags,
            "RPD007",
            "ERROR",
            str(rpt_path),
            f"Dual-Layer Sort Parity mismatch: DR_Report sorted fields {rpt_names} != reportPersonalizations {pers_names}.",
        )

    base_layouts = rpt_root.findall(".//Layout")
    if base_layouts and all((lay.findtext("rows") or "").strip() == "0" for lay in base_layouts):
        _add_diag(
            diags,
            "RPD011",
            "WARNING",
            str(rpt_path),
            f"Zero-Row Base Layout Trap: all {len(base_layouts)} base <Layout> entries in .rpt have <rows>0</rows>. "
            "Mandatory sequence: close .rpt tab in LN Studio -> Put & Compile .rpt -> Import .zip (Overwrite) in LNUI.",
        )


def validate_report_pers(
    target_path: Path | str,
    rpt_path: Optional[Path | str] = None,
    strict: bool = False,
) -> Dict[str, Any]:
    """Validates an LNUI Report Designer bundle against RPD001-RPD011."""
    path = Path(target_path)
    source_kind, files, raw_entries = _load_bundle(path)
    diags: List[Dict[str, str]] = []

    has_wrapper = False
    if source_kind == "zip":
        has_wrapper = _check_zip_structure(raw_entries, files, diags)

    if has_wrapper:
        error_count = sum(1 for d in diags if d["severity"] == "ERROR")
        warning_count = sum(1 for d in diags if d["severity"] == "WARNING")
        return {
            "status": "FAIL",
            "target": str(path),
            "reportCode": "",
            "errorCount": error_count,
            "warningCount": warning_count,
            "diagnostics": diags,
        }

    # RPD001: Required files
    export_cfg: Optional[Dict[str, Any]] = None
    if "ExportConfiguration_h" not in files:
        _add_diag(diags, "RPD001", "ERROR", "ExportConfiguration_h", "Missing ExportConfiguration_h at bundle root.")
    else:
        try:
            export_cfg = _parse_export_config(files["ExportConfiguration_h"])
        except Exception as e:
            _add_diag(diags, "RPD001", "ERROR", "ExportConfiguration_h", f"Invalid ExportConfiguration_h XML: {e}")

    images_manifest: Optional[List[Dict[str, str]]] = None
    if "report_images.xml" not in files:
        _add_diag(diags, "RPD001", "ERROR", "report_images.xml", "Missing report_images.xml at bundle root.")
    else:
        try:
            images_manifest = _parse_images_manifest(files["report_images.xml"])
        except Exception as e:
            _add_diag(diags, "RPD001", "ERROR", "report_images.xml", f"Invalid report_images.xml: {e}")

    # RPD004: Image GUID parity
    if images_manifest is not None:
        expected_imgs = {f"report_images/{item['filename']}" for item in images_manifest if item["filename"]}
        actual_imgs = {k for k in files.keys() if k.startswith("report_images/")}
        for missing in sorted(expected_imgs - actual_imgs):
            _add_diag(diags, "RPD004", "ERROR", missing, f"Image referenced in report_images.xml is missing: {missing}")
        for extra in sorted(actual_imgs - expected_imgs):
            _add_diag(diags, "RPD004", "ERROR", extra, f"Unreferenced image file present under report_images/: {extra}")

    pers_files = _find_pers_files(files)
    report_code = ""
    pers_inputfields: List[Dict[str, str]] = []

    if not pers_files:
        _add_diag(
            diags,
            "RPD001",
            "ERROR",
            "report_personalization_*",
            "Missing report_personalization_<level>_<nn> XML file at bundle root.",
        )
    else:
        for pfile in pers_files:
            raw = files[pfile]
            # RPD003: BOM / CRLF check on raw bytes
            if raw.startswith(b"\xef\xbb\xbf"):
                _add_diag(diags, "RPD003", "ERROR", pfile, "UTF-8 BOM (0xEFBBBF) detected; LNUI requires UTF-8 without BOM.")
            if b"\r\n" in raw:
                _add_diag(diags, "RPD003", "ERROR", pfile, "CRLF (\\r\\n) line endings detected; LNUI requires LF (\\n) line endings.")

            try:
                pers_root = ET.fromstring(raw.decode("utf-8", errors="strict"))
                code, rpt_el = _extract_pers_context(pers_root)
                if not report_code:
                    report_code = code
            except Exception as e:
                _add_diag(diags, "RPD001", "ERROR", pfile, f"Invalid reportPersonalizations XML: {e}")
                continue

            if rpt_el is None:
                _add_diag(diags, "RPD001", "ERROR", pfile, "Missing <pxml><report> element.")
                continue

            # RPD010: ExportConfiguration_h metadata parity
            if export_cfg and report_code:
                rfrom = export_cfg.get("reportFrom", "")
                rto = export_cfg.get("reportTo", "")
                finfo = export_cfg.get("file", "")
                fstem = Path(finfo.replace("\\", "/")).stem if finfo else ""
                if (rfrom and rfrom == rto and rfrom != report_code) or (fstem and fstem != report_code):
                    _add_diag(
                        diags,
                        "RPD010",
                        "WARNING",
                        "ExportConfiguration_h",
                        f"Metadata mismatch: ExportConfiguration_h (range={rfrom}..{rto}, file={fstem}) != report code {report_code}.",
                    )

            # RPD006: Inputfields duplicate & sortSequence check
            inps = _extract_inputfields(rpt_el)
            if not pers_inputfields:
                pers_inputfields = inps
            seen_names = set()
            sorted_ended = False
            expected_seq = 1
            for inp in inps:
                fname = inp["field"]
                if fname in seen_names:
                    _add_diag(diags, "RPD006", "ERROR", pfile, f"Duplicate <inputfield> '{fname}'.")
                seen_names.add(fname)

                smode = inp["sortMode"]
                sseq = inp["sortSequence"]
                if smode != "none":
                    if sorted_ended:
                        _add_diag(
                            diags,
                            "RPD006",
                            "ERROR",
                            pfile,
                            f"Sorted <inputfield> '{fname}' (sortMode={smode}) appears after unsorted ('none') fields.",
                        )
                    elif sseq != str(expected_seq):
                        _add_diag(
                            diags,
                            "RPD006",
                            "ERROR",
                            pfile,
                            f"Sorted <inputfield> '{fname}' has sortSequence={sseq!r}, expected 1-based {expected_seq!r}.",
                        )
                    expected_seq += 1
                else:
                    sorted_ended = True
                    if sseq != "99":
                        _add_diag(
                            diags,
                            "RPD006",
                            "ERROR",
                            pfile,
                            f"Unsorted <inputfield> '{fname}' (sortMode='none') has sortSequence={sseq!r}, expected '99'.",
                        )

            # RPD005 / RPD008 / RPD009: Active layout geometry & ordering
            rpt_props = _props_dict(rpt_el)
            pw_s = rpt_props.get("pageWidth", "132").strip()
            page_width = int(pw_s) if pw_s.isdigit() else 132

            for lay in rpt_el.findall("./layouts/layout"):
                pers = lay.attrib.get("pers", "")
                lprops = _props_dict(lay)
                expr_pers = lprops.get("exprPers", "")
                if not is_layout_active(pers, expr_pers):
                    continue
                lid = lay.findtext("id") or "<unknown>"

                for row in lay.findall("row"):
                    rid = row.findtext("id") or "<unknown>"
                    loc = f"{lid}/{rid}"
                    prev_col = -1
                    order_flagged = False
                    intervals: List[Tuple[int, int, str, str, str]] = []

                    for ch in row:
                        if ch.tag not in PRINTABLE_TAGS:
                            continue
                        props = _props_dict(ch)
                        col_s = props.get("column", "").strip()
                        len_s = props.get("printLength", "").strip()
                        if not col_s.isdigit() or not len_s.isdigit():
                            continue
                        col = int(col_s)
                        plen = int(len_s)
                        if col <= 0 or plen <= 0:
                            continue

                        label = _element_label(ch.tag, props)
                        cond = props.get("printCondition", "").strip()

                        if col < prev_col and not order_flagged:
                            _add_diag(
                                diags,
                                "RPD009",
                                "WARNING",
                                loc,
                                f"XML element order out of left-to-right column sequence ({ch.tag} {label!r} at col={col} < prev={prev_col}).",
                            )
                            order_flagged = True
                        prev_col = max(prev_col, col)

                        end_col = col + plen - 1
                        if end_col > page_width:
                            _add_diag(
                                diags,
                                "RPD005",
                                "ERROR",
                                loc,
                                f"{ch.tag} {label!r} spans [{col}..{end_col}] exceeding pageWidth={page_width}.",
                            )

                        # RPD008: Text / literal clipping & field truncation
                        if ch.tag == "text":
                            txt = props.get("text", "")
                            if txt and len(txt) > plen:
                                _add_diag(
                                    diags,
                                    "RPD008",
                                    "WARNING",
                                    loc,
                                    f"<text> {txt!r} length {len(txt)} exceeds printLength={plen}.",
                                )
                        elif ch.tag == "field":
                            pe = props.get("printExpression", "").strip()
                            if len(pe) >= 2 and pe.startswith('"') and pe.endswith('"') and '"' not in pe[1:-1]:
                                lit = pe[1:-1]
                                if len(lit) > plen:
                                    _add_diag(
                                        diags,
                                        "RPD008",
                                        "WARNING",
                                        loc,
                                        f"String literal {lit!r} length {len(lit)} exceeds printLength={plen}.",
                                    )
                            else:
                                dl_s = props.get("dataLength", "").strip()
                                if dl_s.isdigit() and int(dl_s) > 0 and plen < int(dl_s):
                                    _add_diag(
                                        diags,
                                        "RPD008",
                                        "WARNING",
                                        loc,
                                        f"Field {pe or label!r} has printLength={plen} < dataLength={dl_s}.",
                                    )

                        intervals.append((col, end_col, ch.tag, label, cond))

                    intervals.sort(key=lambda x: (x[0], x[1]))
                    for i in range(len(intervals)):
                        a = intervals[i]
                        for j in range(i + 1, len(intervals)):
                            b = intervals[j]
                            if b[0] > a[1]:
                                break
                            # Same or empty printCondition means genuine column overlap
                            if not (a[4] and b[4] and a[4] != b[4]):
                                _add_diag(
                                    diags,
                                    "RPD005",
                                    "ERROR",
                                    loc,
                                    f"Column overlap: {a[2]} {a[3]!r} [{a[0]}..{a[1]}] overlaps {b[2]} {b[3]!r} [{b[0]}..{b[1]}].",
                                )

    if rpt_path is not None and pers_files:
        _check_rpt_parity(Path(rpt_path), pers_inputfields, diags)

    error_count = sum(1 for d in diags if d["severity"] == "ERROR")
    warning_count = sum(1 for d in diags if d["severity"] == "WARNING")
    failed = error_count > 0 or (strict and warning_count > 0)
    return {
        "status": "FAIL" if failed else "PASS",
        "target": str(path),
        "reportCode": report_code,
        "errorCount": error_count,
        "warningCount": warning_count,
        "diagnostics": diags,
    }


def pack_report_pers(
    src_dir: Path | str,
    out_zip: Optional[Path | str] = None,
    skip_validate: bool = False,
    strict: bool = False,
) -> Dict[str, Any]:
    """Validates and packs an unpacked LNUI Report Designer export directory into a root-level `.zip`."""
    src = Path(src_dir)
    if not src.is_dir():
        raise ValueError(f"pack requires an unpacked directory: {src}")

    if not skip_validate:
        report = validate_report_pers(src, strict=strict)
        if report["status"] != "PASS":
            raise ValueError(
                f"Validation failed for '{src}' (errors={report['errorCount']}, "
                f"warnings={report['warningCount']}, strict={strict}). Fix issues or pass --skip-validate."
            )

    zip_dest = Path(out_zip) if out_zip else src.parent / f"{src.name}.zip"
    zip_dest.parent.mkdir(parents=True, exist_ok=True)

    _, files, _ = _load_bundle(src)
    entries_written: List[str] = []
    with zipfile.ZipFile(zip_dest, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for rel in sorted(files.keys()):
            zf.writestr(rel, files[rel])
            entries_written.append(rel)

    # Verify root-level archive & byte-for-byte parity
    with zipfile.ZipFile(zip_dest, "r") as zf:
        for rel, expected_bytes in files.items():
            if rel not in zf.namelist():
                raise RuntimeError(f"Parity check failed: missing '{rel}' in {zip_dest}")
            if zf.read(rel) != expected_bytes:
                raise RuntimeError(f"Parity check failed: byte mismatch for '{rel}' in {zip_dest}")

    return {
        "status": "success",
        "sourceDir": str(src),
        "outputZip": str(zip_dest),
        "entryCount": len(entries_written),
        "entries": entries_written,
    }


def unpack_report_pers(
    zip_path: Path | str,
    out_dir: Optional[Path | str] = None,
) -> Dict[str, Any]:
    """Safely unpacks an LNUI Report Designer `.zip` archive after validating root-level structure."""
    zp = Path(zip_path)
    if not zp.is_file():
        raise FileNotFoundError(f"ZIP archive does not exist: {zp}")

    source_kind, files, raw_entries = _load_bundle(zp)
    assert source_kind == "zip"

    diags: List[Dict[str, str]] = []
    _check_zip_structure(raw_entries, files, diags)
    if any(d["severity"] == "ERROR" for d in diags):
        msgs = "; ".join(f"[{d['code']}] {d['message']}" for d in diags)
        raise ValueError(f"Refusing to unpack invalid archive '{zp}': {msgs}")

    dest = Path(out_dir) if out_dir else zp.parent / zp.stem
    dest.mkdir(parents=True, exist_ok=True)
    dest_resolved = dest.resolve()

    extracted: List[str] = []
    for rel, content in sorted(files.items()):
        target = (dest / rel).resolve()
        if not str(target).startswith(str(dest_resolved) + os.sep) and target != dest_resolved:
            raise ValueError(f"Unsafe extraction target outside destination: {rel}")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(content)
        extracted.append(rel)

    return {
        "status": "success",
        "sourceZip": str(zp),
        "outputDir": str(dest),
        "entryCount": len(extracted),
        "entries": extracted,
    }


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        prog="report-pers",
        description="Inspect, validate, pack, and unpack LNUI Report Designer (.zip/XML) personalizations.",
    )
    sub = parser.add_subparsers(dest="action", required=True)

    sp_insp = sub.add_parser("inspect", help="Inspect layout layers, columns, images, and inputfield sorts")
    sp_insp.add_argument("target", help="Export directory or .zip file")
    sp_insp.add_argument("--layout", help="Filter layouts by substring in layout id")
    sp_insp.add_argument("--active-only", action="store_true", help="Show only active (pers=yes/enabled new) layouts")
    sp_insp.add_argument("--json", action="store_true", help="Output JSON")

    sp_val = sub.add_parser("validate", help="Validate LNUI Report Designer bundle (RPD001-RPD011)")
    sp_val.add_argument("target", help="Export directory or .zip file")
    sp_val.add_argument("--rpt", help="Optional DR_Report (.rpt) file to check dual-layer sort & zero-row trap")
    sp_val.add_argument("--strict", action="store_true", help="Treat warnings as errors")
    sp_val.add_argument("--json", action="store_true", help="Output JSON")

    sp_pack = sub.add_parser("pack", help="Validate and package directory into root-level .zip")
    sp_pack.add_argument("dir", help="Unpacked Report Designer export directory")
    sp_pack.add_argument("--out", help="Output .zip path (defaults to <dir>.zip)")
    sp_pack.add_argument("--skip-validate", action="store_true", help="Skip pre-pack validation")
    sp_pack.add_argument("--strict", action="store_true", help="Treat validation warnings as blocking")
    sp_pack.add_argument("--json", action="store_true", help="Output JSON")

    sp_unp = sub.add_parser("unpack", help="Safely unpack root-level .zip export")
    sp_unp.add_argument("zip_path", help="Source .zip archive")
    sp_unp.add_argument("--out", help="Output directory (defaults to <zip_stem>)")
    sp_unp.add_argument("--json", action="store_true", help="Output JSON")

    args = parser.parse_args(argv)

    try:
        if args.action == "inspect":
            res = inspect_report_pers(args.target, layout_filter=args.layout, active_only=args.active_only)
            if args.json:
                print(json.dumps(res, indent=2, ensure_ascii=False))
            else:
                print(f"=== Report Personalization: {res['reportCode']} ({res['sourceKind']}) ===")
                print(f"  File: {res['personalizationFile']} (version={res['version']}, level={res['level']}, pageWidth={res['pageWidth']})")
                print(f"  Images: {len(res['images'])}, Inputfields: {res['inputfieldCount']} (sorted={len(res['sortedInputfields'])})")
                for sf in res["sortedInputfields"]:
                    print(f"    sort[{sf['sortSequence']}]: {sf['field']} ({sf['sortMode']})")
                print(f"  Layouts ({len(res['layouts'])}):")
                for lay in res["layouts"]:
                    state = "ACTIVE" if lay["active"] else "INACTIVE"
                    print(f"    - {lay['id']} [pers={lay['pers']}, exprPers={lay['exprPers']!r}, {state}, rows={lay['rowCount']}]")
                    for row in lay["rows"]:
                        cols = ", ".join(
                            f"{e['tag']}@{e['column']}+{e['printLength']}:{e['labelOrExpr']!r}"
                            for e in row["elements"] if e["column"] > 0
                        )
                        if cols:
                            print(f"        {row['id']}: {cols}")
            return 0

        if args.action == "validate":
            res = validate_report_pers(args.target, rpt_path=args.rpt, strict=args.strict)
            if args.json:
                print(json.dumps(res, indent=2, ensure_ascii=False))
            else:
                print(f"=== Report Personalization Validation: {res['reportCode'] or res['target']} ===")
                print(f"  Status: {res['status']} (errors={res['errorCount']}, warnings={res['warningCount']})")
                for d in res["diagnostics"]:
                    print(f"  [{d['severity']}] {d['code']} ({d['location']}): {d['message']}")
            return 0 if res["status"] == "PASS" else 1

        if args.action == "pack":
            res = pack_report_pers(args.dir, out_zip=args.out, skip_validate=args.skip_validate, strict=args.strict)
            if args.json:
                print(json.dumps(res, indent=2, ensure_ascii=False))
            else:
                print(f"[SUCCESS] Packed {res['entryCount']} root-level entries -> {res['outputZip']}")
            return 0

        if args.action == "unpack":
            res = unpack_report_pers(args.zip_path, out_dir=args.out)
            if args.json:
                print(json.dumps(res, indent=2, ensure_ascii=False))
            else:
                print(f"[SUCCESS] Unpacked {res['entryCount']} entries -> {res['outputDir']}")
            return 0
    except Exception as exc:
        if getattr(args, "json", False):
            print(json.dumps({"status": "error", "message": str(exc)}, indent=2, ensure_ascii=False))
        else:
            print(f"[ERROR] {exc}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    sys.exit(main())
