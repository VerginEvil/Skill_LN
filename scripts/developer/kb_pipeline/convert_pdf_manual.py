#!/usr/bin/env python3
"""Reusable TOC-driven PDF-to-Markdown converter for Infor LN manuals.

Usage:
    python scripts/developer/kb_pipeline/convert_pdf_manual.py \
        --pdf <manual.pdf> --out-dir <target_dir> [--preset <name>] [--prune]

    python scripts/developer/kb_pipeline/convert_pdf_manual.py \
        --onprem-matrix --pdf <onprem_pi.pdf> --cloud-dir <public_interfaces> \
        --out-file <zz_onprem_108_availability.md>

Pure conversion helpers have zero third-party dependencies so unit tests run
hermetically; ``pymupdf`` is imported lazily only when reading an actual PDF.
"""

from __future__ import annotations

import argparse
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable

BULLET_RE = re.compile(r"^[\u25aa\u2022\u25cf\uf0b7\ufffd\u00b7]\s+")
CTRL_CHARS_RE = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f]")
FOOTER_LEFT_RE = re.compile(r"^\d+\s*\|\s*Infor LN\b.*$", re.IGNORECASE)
FOOTER_RIGHT_RE = re.compile(r"^Infor LN\b.*\|\s*\d+\s*$", re.IGNORECASE)
MD_LINK_RE = re.compile(r"(\[[^\]]*\])\(([^)]+)\)")
FUNC_NAME_RE = re.compile(r"^[A-Za-z][\w$]*(?:\.[\w$]+)+$")
KB_RE = re.compile(r"\bKB\d+\b", re.IGNORECASE)
REL_NOTE_RE = re.compile(r"(?:This (?:function|process extension) is available from|Available from)[^\n.]*\.?", re.IGNORECASE)


@dataclass(frozen=True)
class ChapterRange:
    index: int
    title: str
    filename: str
    start_page: int  # 1-based inclusive
    end_page: int    # 1-based inclusive


PRESETS: dict[str, dict] = {
    "extensions": {
        "skip_titles": {"contents"},
        "filename_map": {
            "About this guide": "about_this_guide.md",
            "Introduction": "introduction.md",
            "Personalization": "personalization.md",
            "Customer Defined Fields": "customer_defined_fields.md",
            "Extension Modeler": "extension_modeler.md",
            "Domain extension point": "domain_extension_point.md",
            "Table extension point": "table_extension_point.md",
            "Report extension point": "report_extension_point.md",
            "Session extension point": "session_extension_point.md",
            "BOD or BDE extension point": "bod_bde_extension_point.md",
            "Menu extension point": "menu_extension_point.md",
            "Process extension point": "process_extension_point.md",
            "Extension debugging": "extension_debugging.md",
            "New Component Development with Infor LN Studio": "new_component_development_ln_studio.md",
            "Governance": "governance.md",
            "Extension Deployment": "extension_deployment.md",
        },
    },
    "odata": {
        "skip_titles": {"contents"},
        "filename_map": {},
    },
    "integration": {
        "skip_titles": {"contents"},
        "filename_map": {},
    },
    "report_designer": {
        "skip_titles": {"contents"},
        "filename_map": {},
    },
    "studio_guide": {
        "skip_titles": {"contents", "about this guide"},
        "filename_map": {
            "LN Studio overview": "ch01_studio_overview.md",
            "Installation and configuration": "ch02_installation_and_configuration.md",
            "Activity based development": "ch03_activity_based_development.md",
            "Development procedure": "ch04_development_procedure.md",
            "InContext Modeling": "ch05_incontext_modeling.md",
            "LN Studio Limitations": "ch06_studio_limitations.md",
            "Wizards and Dialogs": "ch07_wizards_and_dialogs.md",
            "Multipage Editors": "ch08_multipage_editors.md",
            "Script Editor": "ch09_script_editor.md",
            "Perspectives": "ch10_perspectives.md",
            "Views": "ch11_views.md",
            "Infor LN Project Server": "ch12_project_server.md",
            "Glossary": "ch13_glossary.md",
        },
    },
    "studio_admin": {
        "skip_titles": {"contents"},
        "filename_map": {},
    },
}


def slugify_title(title: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "_", title.lower()).strip("_")
    return re.sub(r"_+", "_", slug) or "section"


def _normalize_key(text: str) -> str:
    return re.sub(r"\s+", " ", text.strip()).lower()


def build_chapter_ranges(
    toc: Iterable[tuple[int, str, int]],
    page_count: int,
    skip_titles: set[str] | None = None,
    filename_map: dict[str, str] | None = None,
) -> list[ChapterRange]:
    """Compute 1-based inclusive page ranges for top-level (L1) TOC entries."""
    skips = {_normalize_key(t) for t in (skip_titles or set())}
    fmap = {_normalize_key(k): v for k, v in (filename_map or {}).items()}
    l1_entries = [
        (re.sub(r"\s+", " ", title.strip()), max(1, min(page_count, int(pg))))
        for lvl, title, pg in toc
        if lvl == 1 and _normalize_key(title) not in skips
    ]
    ranges: list[ChapterRange] = []
    for idx, (title, start_pg) in enumerate(l1_entries, start=1):
        if idx < len(l1_entries):
            next_start = l1_entries[idx][1]
            end_pg = max(start_pg, next_start - 1)
        else:
            end_pg = max(start_pg, page_count)
        fname = fmap.get(_normalize_key(title))
        if not fname:
            fname = f"ch{idx:02d}_{slugify_title(title)}.md"
        ranges.append(ChapterRange(idx, title, fname, start_pg, end_pg))
    return ranges


def _neutralize_false_links(line: str) -> str:
    """Break non-link ``[text](target)`` PDF prose so validate_skill ignores it."""
    def _repl(match: re.Match[str]) -> str:
        bracket, target = match.group(1), match.group(2).strip()
        low = target.lower()
        if low.startswith(("http://", "https://", "mailto:", "#")):
            return match.group(0)
        path_part = low.partition("#")[0].strip()
        if path_part.endswith(".md"):
            return match.group(0)
        return f"{bracket} ({target})"

    return MD_LINK_RE.sub(_repl, line)


def clean_page_lines(
    raw_pages: list[str],
    chapter_title: str,
    subheadings: dict[str, int] | None = None,
    source_pdf: str = "",
) -> str:
    """Normalize extracted page texts into clean UTF-8 Markdown."""
    out: list[str] = [f"# {chapter_title}", ""]
    if source_pdf:
        out.extend([f"> Source: `{source_pdf}`", ""])

    title_key = _normalize_key(chapter_title)
    subs = subheadings or {}
    banner_re = re.compile(rf"^(?:Chapter\s+\d+\s*:?\s*)?{re.escape(chapter_title)}$", re.IGNORECASE)

    for page_text in raw_pages:
        lines = CTRL_CHARS_RE.sub("", page_text).splitlines()
        # Strip trailing 1-2 line Infor running footers per page
        while lines:
            tail = lines[-1].strip()
            if not tail or FOOTER_LEFT_RE.match(tail) or FOOTER_RIGHT_RE.match(tail) or _normalize_key(tail) == title_key:
                lines.pop()
            else:
                break
        # Strip leading running headers per page
        while lines:
            head = lines[0].strip()
            if not head or FOOTER_LEFT_RE.match(head) or FOOTER_RIGHT_RE.match(head):
                lines.pop(0)
            else:
                break

        for raw in lines:
            s = raw.strip()
            if not s:
                if out and out[-1] != "":
                    out.append("")
                continue
            if banner_re.match(s) and len(out) <= 5:
                continue
            if BULLET_RE.match(s):
                s = "- " + BULLET_RE.sub("", s).strip()
            else:
                norm = _normalize_key(s)
                lvl = subs.get(norm)
                if lvl is not None and not s.startswith("- "):
                    hashes = "##" if lvl == 2 else "###"
                    if out and out[-1] != "":
                        out.append("")
                    out.append(f"{hashes} {s}")
                    out.append("")
                    continue
            out.append(_neutralize_false_links(s))

    text = "\n".join(out)
    text = re.sub(r"\n{3,}", "\n\n", text).strip() + "\n"
    return text


def _chapter_subheadings(
    toc: Iterable[tuple[int, str, int]],
    start_page: int,
    end_page: int,
) -> dict[str, int]:
    subs: dict[str, int] = {}
    for lvl, title, pg in toc:
        if lvl in (2, 3) and start_page <= int(pg) <= end_page:
            subs.setdefault(_normalize_key(title), lvl)
    return subs


def convert_pages_to_chapters(
    pages: list[str],
    ranges: list[ChapterRange],
    toc: Iterable[tuple[int, str, int]],
    out_dir: Path,
    source_pdf: str = "",
    prune: bool = False,
) -> dict[str, int]:
    """Write chapter Markdown files from extracted page strings."""
    out_dir.mkdir(parents=True, exist_ok=True)
    expected: set[Path] = set()
    written = 0
    toc_list = list(toc)

    for ch in ranges:
        slice_pages = pages[ch.start_page - 1 : ch.end_page]
        subs = _chapter_subheadings(toc_list, ch.start_page, ch.end_page)
        md = clean_page_lines(slice_pages, ch.title, subheadings=subs, source_pdf=source_pdf)
        target = out_dir / ch.filename
        target.write_text(md, encoding="utf-8")
        expected.add(target.resolve())
        written += 1

    pruned = 0
    if prune:
        for existing in sorted(out_dir.glob("*.md")):
            if existing.resolve() not in expected:
                existing.unlink()
                pruned += 1

    return {"written": written, "pruned": pruned}


def render_manual_index(
    title: str,
    subtitle: str,
    chapter_prefix: str,
    chapters: list[ChapterRange],
    extra_sections: list[str] | None = None,
) -> str:
    """Render a concise Markdown index pointing to chapter files."""
    lines = [
        f"# {title}",
        "",
        subtitle,
        "",
        "## Chapters",
        "",
        "| # | Title | Pages | Reference |",
        "|---|---|---|---|",
    ]
    prefix = chapter_prefix.strip("/")
    for ch in chapters:
        rel = f"{prefix}/{ch.filename}" if prefix else ch.filename
        lines.append(f"| {ch.index} | [{ch.title}]({rel}) | p. {ch.start_page}–{ch.end_page} | `{rel}` |")
    if extra_sections:
        lines.append("")
        lines.extend(extra_sections)
    return "\n".join(lines).rstrip() + "\n"


def _clean_onprem_lines(pages: list[str]) -> list[str]:
    cleaned: list[str] = []
    for text in pages:
        for raw in text.splitlines():
            s = raw.strip()
            if not s or FOOTER_LEFT_RE.match(s) or FOOTER_RIGHT_RE.match(s):
                continue
            if re.search(r"\.{4,}\s*\d+$", s):
                continue
            cleaned.append(s)
    return cleaned


def build_onprem_availability_matrix(
    pages: list[str],
    cloud_pi_dir: Path,
    source_pdf: str = "",
) -> tuple[str, list[dict[str, str]]]:
    """Summarize On-Premises Public Interfaces into one deduplicated matrix file."""
    cloud_map: dict[str, str] = {}
    if cloud_pi_dir.is_dir():
        for p in sorted(cloud_pi_dir.rglob("*.md")):
            if p.parent == cloud_pi_dir:
                continue
            cloud_map[p.stem] = p.relative_to(cloud_pi_dir).as_posix()

    lines = _clean_onprem_lines(pages)
    entries: list[dict[str, str]] = []
    seen: set[str] = set()
    current_group = "General"

    for i, s in enumerate(lines):
        if s.startswith(("Public Interfaces for ", "Process Extensions for ")):
            current_group = s
            continue
        if not FUNC_NAME_RE.match(s):
            continue
        # Confirm it is an entry definition (not just a list mention) by peeking ahead
        window = lines[i + 1 : i + 10]
        if not any(
            w == "DLL:"
            or w.startswith(("Syntax:", "Usage:", "Technical information", "This function is available", "This process extension is available"))
            for w in window
        ):
            continue
        if s in seen:
            continue
        seen.add(s)

        dll = "-"
        note_parts: list[str] = []
        kbs: list[str] = []
        for idx, w in enumerate(window):
            if w == "DLL:" and idx + 1 < len(window):
                dll = window[idx + 1]
            for kb in KB_RE.findall(w):
                if kb.upper() not in kbs:
                    kbs.append(kb.upper())
            if REL_NOTE_RE.search(w):
                note_parts.append(w)

        kb_text = ", ".join(kbs) if kbs else "-"
        note = " ".join(note_parts).strip() or "Included in On-premises ES 10.8 guide."
        cloud_rel = cloud_map.get(s, "")
        entries.append(
            {
                "name": s,
                "group": current_group,
                "dll": dll,
                "kb": kb_text,
                "cloud_rel": cloud_rel,
                "note": note,
            }
        )

    out = [
        "# Infor LN Public Interfaces & Process Extensions — On-Premises (ES 10.8) Availability Matrix",
        "",
        f"Deduplicated availability reference for **Enterprise Server 10.8 (On-premises)** ({len(entries)} entries).",
        "Every interface and process extension below shares the canonical signature and parameter specification",
        "in the Cloud `public_interfaces/` pages linked below, avoiding duplicate search hits.",
        "",
    ]
    if source_pdf:
        out.extend([f"> Source PDF: `{source_pdf}`", ""])

    out.extend([
        "| Group | Public Interface / Process Extension | DLL | On-Premises KB / Release | Cloud Reference |",
        "|---|---|---|---|---|",
    ])
    for e in entries:
        link = f"[{e['name']}]({e['cloud_rel']})" if e["cloud_rel"] else f"`{e['name']}`"
        out.append(f"| {e['group']} | {link} | `{e['dll']}` | {e['kb']} | {e['note']} |")

    return "\n".join(out).rstrip() + "\n", entries


def extract_pdf_toc_and_pages(pdf_path: Path) -> tuple[list[tuple[int, str, int]], list[str]]:
    """Load TOC and plain text pages from a PDF using PyMuPDF."""
    try:
        import pymupdf
    except ImportError as exc:  # pragma: no cover
        raise RuntimeError(
            "PyMuPDF (pymupdf) is required to convert PDFs; run with a Python interpreter that has pymupdf installed."
        ) from exc

    doc = pymupdf.open(str(pdf_path))
    try:
        toc = [(int(lvl), str(title), int(pg)) for lvl, title, pg in doc.get_toc()]
        pages = [doc[i].get_text() for i in range(len(doc))]
        return toc, pages
    finally:
        doc.close()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Convert a TOC-structured Infor LN PDF manual to Markdown.")
    ap.add_argument("--pdf", required=True, help="Source PDF path")
    ap.add_argument("--out-dir", help="Output directory for chapter Markdown files")
    ap.add_argument("--preset", choices=sorted(PRESETS), help="Optional chapter mapping preset")
    ap.add_argument("--index-out", help="Optional Markdown index path to write")
    ap.add_argument("--index-title", default="Manual Index")
    ap.add_argument("--index-subtitle", default="")
    ap.add_argument("--index-prefix", default="")
    ap.add_argument("--prune", action="store_true", help="Remove stale *.md files in --out-dir")
    ap.add_argument("--onprem-matrix", action="store_true", help="Generate single-file On-Premises availability matrix")
    ap.add_argument("--cloud-dir", help="Cloud public_interfaces directory for --onprem-matrix cross-links")
    ap.add_argument("--out-file", help="Output Markdown file for --onprem-matrix")
    args = ap.parse_args(argv)

    pdf_path = Path(args.pdf)
    toc, pages = extract_pdf_toc_and_pages(pdf_path)

    if args.onprem_matrix:
        if not args.out_file:
            ap.error("--out-file is required with --onprem-matrix")
        cloud_dir = Path(args.cloud_dir) if args.cloud_dir else Path(args.out_file).parent
        md, entries = build_onprem_availability_matrix(pages, cloud_dir, source_pdf=pdf_path.name)
        out_file = Path(args.out_file)
        out_file.parent.mkdir(parents=True, exist_ok=True)
        out_file.write_text(md, encoding="utf-8")
        print(f"onprem matrix: {len(entries)} entries -> {out_file}")
        return 0

    if not args.out_dir:
        ap.error("--out-dir is required unless --onprem-matrix is set")

    preset_cfg = PRESETS.get(args.preset, {"skip_titles": {"contents"}, "filename_map": {}})
    ranges = build_chapter_ranges(
        toc,
        page_count=len(pages),
        skip_titles=preset_cfg["skip_titles"],
        filename_map=preset_cfg["filename_map"],
    )
    stats = convert_pages_to_chapters(
        pages,
        ranges,
        toc,
        Path(args.out_dir),
        source_pdf=pdf_path.name,
        prune=args.prune,
    )
    print(f"converted {len(pages)} pages -> {stats['written']} chapters (pruned={stats['pruned']})")

    if args.index_out:
        prefix = args.index_prefix or Path(args.out_dir).name
        idx_md = render_manual_index(args.index_title, args.index_subtitle, prefix, ranges)
        Path(args.index_out).write_text(idx_md, encoding="utf-8")
        print(f"wrote index -> {args.index_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
