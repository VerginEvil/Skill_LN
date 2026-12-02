# ADR 0029: Knowledge Base Release 2026.12 Expansion & Reusable TOC-Driven PDF ETL

- **Status**: Accepted
- **Date**: 2026-12-02
- **Target Skills**: `erp-ln-progguide` & `ln_studio_skill`
- **Companion Plan**: [`docs/plans/kb-2026-12-update-plan.md`](../plans/kb-2026-12-update-plan.md)
- **Local Spec**: [`.scratch/kb-2026-12-update/spec.md`](../../.scratch/kb-2026-12-update/spec.md)
- **Prior ADRs**:
  - [`docs/adr/0001-plan-skill-update-and-coding-best-practices.md`](0001-plan-skill-update-and-coding-best-practices.md) *(Extended: generalizes PDF ingestion beyond Public Interfaces)*
  - [`docs/adr/0002-ln-studio-skill-self-contained-toolchain.md`](0002-ln-studio-skill-self-contained-toolchain.md) *(Updated: refreshes `studio_guide` from September 2025 to Release 2026.12 and adds Studio Administration & Report Designer official manuals)*
  - [`docs/adr/0018-lean-skill-architecture-and-progressive-disclosure.md`](0018-lean-skill-architecture-and-progressive-disclosure.md) *(Preserved: `SKILL.md <= 80L`, branching references, and progressive disclosure)*
  - [`docs/adr/0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md`](0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md) *(Preserved: cross-skill ownership boundary, `description <= 45w`, zero top-level orphans)*
  - [`docs/adr/0027-lnui-report-designer-xml-and-validation.md`](0027-lnui-report-designer-xml-and-validation.md) *(Extended: pairs the tactical `REPORT_DESIGNER_GUIDE.md` hub with chapter-split official manual pages)*
  - [`docs/adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md`](0028-rust-single-source-of-truth-and-python-parity-retirement.md) *(Preserved: offline KB ETL under `scripts/developer/kb_pipeline/` and unified `skill-ln doc-search --skill progguide|studio|all`)*

---

## 1. Context & Problem Statement

A new Infor LN documentation drop (`knowledge_docs/doc-2026/`) introduces **Release 2026.12** updates alongside several official manuals never previously ingested into the repository's Knowledge Base:

1. **Stale Reference Corpora**: `erp-ln-progguide` still holds Public Interfaces edition `25082026` (2,361 pages, releases up to `2026.11`) and Extensions `01062026`, while `ln_studio_skill` still holds the September 2025 Application Development Guide.
2. **Structural Product Shifts in Release 2026.12**: The Extensions Development Guide (`2026.12`) removes the *OData REST API extension point* chapter because OData modeling moved to **REST API Modeler (`ttadv2570m700`)** in a dedicated OData REST API Development Guide (`23-11-2026`), and adds new topics such as *Validate Query Extensions (`ttext1400m100`)*. Retaining the old extension page creates contradictory guidance for AI agents.
3. **Newly Added Manuals Crossing Skill Boundaries**: The drop adds the *Studio Integration Development Guide (2026.12)*, *Report Designer Development Guide (2026.12)*, *Studio Administration Guide (2026.12)*, and *Public Interfaces & Process Extensions (On-premises) Enterprise 10.8 (102026)*.
4. **ETL Tooling Gaps**: `scripts/developer/kb_pipeline/` currently converts only CHM files, Public Interfaces PDFs (`convert_pdf_interfaces.py`), and legacy `.txt` Studio dumps (`convert_txt_studio_guide.py`). There is no reusable PDF-to-Markdown converter for standard TOC-structured Infor PDF manuals, and `update_pipeline.py` fails to parse 6-digit editions (`102026`) or filename variants without spaces (`ProcessExtensions`).

---

## 2. Decisions

### Decision 1: Cross-Skill Ownership Following ADR 0025
- Update **both** canonical skills according to ADR 0025 boundaries rather than dumping all manuals into `erp-ln-progguide`:
  - `erp-ln-progguide` owns 4GL coding, Public Interfaces, Extensions, OData REST API modeling, and 4GL Integration Hooks / BDE / OAGIS BODs.
  - `ln_studio_skill` owns LN Studio Application Development, LN Studio Administration, and LNUI Report Designer.
- Because `ln-kb` (`skill-ln doc-search`) scans `.md` files dynamically from `.agents/skills/*/references/` with `--skill progguide|studio|all`, Knowledge Base updates require **no Rust binary rebuild**.

### Decision 2: Deduplicated On-Premises 10.8 Availability Matrix
- Inspection of *Infor LN Public Interfaces & Process Extensions Reference Guide (On-premises) Enterprise 10.8 (102026)* confirms all 27 listed interfaces/process extensions already exist verbatim in the Cloud `102026` corpus.
- Rather than creating 27 duplicate `.md` files that would pollute `skill-ln doc-search` results, condense On-Premises 10.8 into a single deduplicated **`zz_onprem_108_availability.md`** matrix inside `references/public_interfaces/` linking to the canonical Cloud pages and recording On-Premises KB notes.

### Decision 3: Reusable TOC-Driven PDF ETL & Pipeline Hardening
- Build a reusable TOC-driven PyMuPDF converter (`convert_pdf_manual.py`) in `scripts/developer/kb_pipeline/` capable of ingesting any TOC-structured Infor PDF manual into clean UTF-8 Markdown chapter files with optional custom chapter filename maps and stale-file pruning.
- Harden `update_pipeline.py` (flexible filename matching and 6- or 8-digit edition parsing), expand `generate_indices.py` (`INDEX_GROUP_ORDER` and `INDEX_FILES` for new directories and index hubs), and extend `validate_skill.py` link checks.
- Keep unit tests in `scripts/tests/` 100% hermetic (mocking TOC/page structures so tests pass without `pymupdf` installed on standard CI Python runtimes), while running live PDF extraction via a Python interpreter with `pymupdf` installed.

### Decision 4: Studio Integration Guide Ownership in `erp-ln-progguide`
- Although titled *Infor LN Studio Integration Development Guide (2026.12)*, ~75% of its content covers 4GL Integration Hooks, Method-Specific Guidelines, BDE Events/Web Services, and OAGIS BODs implementation—tightly coupled to `extensions/bod_bde_extension_point.md` and `public_interfaces/ch31_bod_bde/`.
- Place it under `erp-ln-progguide/references/integration/` with `INTEGRATION_INDEX.md`, linked from `erp-ln-progguide/SKILL.md` and cross-linked from `ln_studio_skill/references/STUDIO_INDEX.md`.

### Decision 5: Standalone OData Guide & Retirement of Stale Extension Page
- Place the *OData REST API Development Guide (Cloud 23-11-2026)* under `erp-ln-progguide/references/odata/` with `ODATA_INDEX.md` (linked from `erp-ln-progguide/SKILL.md`).
- Delete the obsolete `references/extensions/odata_rest_api_extension_point.md` file and add an explicit pointer in `EXTENSIONS_INDEX.md` directing agents to `ODATA_INDEX.md`.

### Decision 6: Hub-and-Subfolder Pattern for `ln_studio_skill`
- Preserve `ln_studio_skill/references/REPORT_DESIGNER_GUIDE.md` as the concise tactical hub (ADR 0027 XML/ZIP workflows and `RPD001–RPD011`), while storing the 9 chapters of the official *Report Designer Development Guide (2026.12)* under `references/report_designer/` and linking them from a chapter table inside `REPORT_DESIGNER_GUIDE.md`.
- Update `references/studio_guide/ch01`–`ch12` in-place (preserving stable filenames + adding `ch13_glossary.md`) from the *Studio Application Development Guide (2026.12)*, store *Studio Administration Guide (2026.12)* under `references/studio_admin/`, and index both inside `STUDIO_INDEX.md`. Update `Pinned Build Identity` in `docs/glossary/GLOSSARY.md` to Release 2026.12.

### Decision 7: Best Practices Diff & Non-Mutating `ln-linter` Delta Audit
- Diff Release `2026.12` changes against `erp-ln-progguide/references/best_practices/` (especially `01_extension_hooks_cookbook.md`) to synchronize OData, `ttext1400m100`, and governance guidance.
- Audit whether any `2026.12` rule or hook changes affect Rust `ln-linter` (`audit-4gl`), emitting a non-mutating **delta report** for explicit user approval before modifying any Rust code.

---

## 3. Architecture & Ownership Matrix

| Corpus Group | Skill | Hub / Index Entry | `doc-search --skill` | Notes |
|---|---|---|---|---|
| `public_interfaces/` + `zz_onprem_108_availability.md` | `erp-ln-progguide` | `PUBLIC_INTERFACES_INDEX.md` | `progguide` / `all` | Cloud `102026` (`2027.01`) + On-Prem 10.8 matrix |
| `extensions/` | `erp-ln-progguide` | `EXTENSIONS_INDEX.md` | `progguide` / `all` | `2026.12`; `odata_rest_api_extension_point.md` retired |
| `odata/` | `erp-ln-progguide` | `ODATA_INDEX.md` | `progguide` / `all` | `ttadv2570m700`, REST API Modeler, `Expose to AI` |
| `integration/` | `erp-ln-progguide` | `INTEGRATION_INDEX.md` | `progguide` / `all` | BII, 4GL hooks, BDE, OAGIS BODs; cross-linked from Studio |
| `report_designer/` | `ln_studio_skill` | `REPORT_DESIGNER_GUIDE.md` | `studio` / `all` | Official `2026.12` guide backing ADR 0027 tactical hub |
| `studio_guide/` | `ln_studio_skill` | `STUDIO_INDEX.md` | `studio` / `all` | In-place `2026.12` update (`ch01`–`ch13`) |
| `studio_admin/` | `ln_studio_skill` | `STUDIO_INDEX.md` | `studio` / `all` | New `2026.12` Studio Administration Guide |

---

## 4. Consequences & Guardrails

- **Prompt Budget Discipline**: Adding `ODATA_INDEX.md` and `INTEGRATION_INDEX.md` to `erp-ln-progguide/SKILL.md` keeps it strictly within `<= 80` lines and `<= 45` description words; `ln_studio_skill/SKILL.md` requires zero line growth because `STUDIO_INDEX.md` and `REPORT_DESIGNER_GUIDE.md` already sit in its Branching Reference table.
- **Zero Orphan Guarantee**: Every new top-level index file in `ln_studio_skill/references/` and `erp-ln-progguide/references/` is reachable from its `SKILL.md` or existing hub, passing `run_checks.py` and `validate_skill.py`.
- **Hygiene & Scope Isolation**: Proprietary PDFs stay inside gitignored `knowledge_docs/`; tracked files contain zero workstation paths or private customer identifiers. Rust `ln-linter` changes remain out of scope until separately approved.
