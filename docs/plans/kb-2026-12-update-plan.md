# Plan: Knowledge Base Release 2026.12 Expansion & Reusable TOC-Driven PDF ETL

- **Governing ADR**: [ADR 0029 — Knowledge Base Release 2026.12 Expansion & Reusable TOC-Driven PDF ETL](../adr/0029-kb-2026-12-update-and-toc-pdf-etl.md)
- **Local Spec**: [`.scratch/kb-2026-12-update/spec.md`](../../.scratch/kb-2026-12-update/spec.md)
- **Target Skills**: `erp-ln-progguide` & `ln_studio_skill`
- **Source Inventory**: 8 PDFs under `knowledge_docs/doc-2026/` (gitignored offline documentation drop)

---

## 1. Source-to-Target Ownership & Layout Matrix

| # | Source PDF (`knowledge_docs/doc-2026/`) | Pages / Edition | Target Skill | Target Location & Layout | Index / Hub Pointer |
|---|---|---|---|---|---|
| 1 | `Infor LN Public Interfaces & ProcessExtensions Reference Guide (Cloud) 102026.pdf` | 2,437p / `102026` (to `2027.01`) | `erp-ln-progguide` | `.agents/skills/erp-ln-progguide/references/public_interfaces/` | `references/PUBLIC_INTERFACES_INDEX.md` |
| 2 | `Infor LN Public Interfaces & ProcessExtensions Reference Guide(On‑premises) Enterprise 108  102026.pdf` | 41p / ES `10.8` (`102026`) | `erp-ln-progguide` | `.agents/skills/erp-ln-progguide/references/public_interfaces/zz_onprem_108_availability.md` (single deduplicated matrix) | `references/PUBLIC_INTERFACES_INDEX.md` |
| 3 | `Infor LN ExtensionsDevelopment Guide 202612.pdf` | 158p / `2026.12` | `erp-ln-progguide` | `.agents/skills/erp-ln-progguide/references/extensions/` (retire `odata_rest_api_extension_point.md`) | `references/EXTENSIONS_INDEX.md` (adds redirect note to `ODATA_INDEX.md`) |
| 4 | `Infor LN OData REST API Development Guide (Cloud) 23-11-2026.pdf` | 27p / `23-11-2026` | `erp-ln-progguide` | `.agents/skills/erp-ln-progguide/references/odata/` | `references/ODATA_INDEX.md` (linked from `erp-ln-progguide/SKILL.md`) |
| 5 | `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf` | 158p / `2026.12` | `erp-ln-progguide` | `.agents/skills/erp-ln-progguide/references/integration/` | `references/INTEGRATION_INDEX.md` (linked from `erp-ln-progguide/SKILL.md` + cross-linked from `STUDIO_INDEX.md`) |
| 6 | `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf` | 59p / `2026.12` | `ln_studio_skill` | `.agents/skills/ln_studio_skill/references/report_designer/` (9 chapters) | Existing tactical hub [REPORT_DESIGNER_GUIDE.md](../../.agents/skills/ln_studio_skill/references/REPORT_DESIGNER_GUIDE.md) |
| 7 | `Infor LN Studio ApplicationDevelopment Guide (Cloud andOn-premises) 202612.pdf` | 379p / `2026.12` | `ln_studio_skill` | `.agents/skills/ln_studio_skill/references/studio_guide/` (`ch01`–`ch12` in-place + `ch13_glossary.md`) | [STUDIO_INDEX.md](../../.agents/skills/ln_studio_skill/references/STUDIO_INDEX.md) |
| 8 | `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf` | 68p / `2026.12` | `ln_studio_skill` | `.agents/skills/ln_studio_skill/references/studio_admin/` | [STUDIO_INDEX.md](../../.agents/skills/ln_studio_skill/references/STUDIO_INDEX.md) |

---

## 2. Phased Execution Roadmap

### Phase 1: Reusable TOC-Driven PDF ETL Converter & Pipeline Hardening
1. Create a reusable TOC-driven PDF-to-Markdown converter `scripts/developer/kb_pipeline/convert_pdf_manual.py` powered by `pymupdf` (executed via a Python interpreter with `pymupdf` installed):
   - Split PDF manuals by embedded TOC (`doc.get_toc()`) into clean UTF-8 LF Markdown chapter files with consistent headings, normalized bullets, cleaned running headers/footers, and stable filenames.
   - Support custom chapter filename mappings (e.g., preserving `studio_guide/ch01`–`ch12` filenames in-place while adding `ch13_glossary.md`).
   - Optionally generate or update companion index sections while pruning stale chapter `.md` files when chapters are removed or renamed.
2. Harden `scripts/developer/kb_pipeline/update_pipeline.py`:
   - Match both `*Public Interfaces*.pdf` and optional spacing around `ProcessExtensions` cleanly.
   - Generalize `EDITION_RE` to extract either 6-digit (`102026`) or 8-digit (`25082026`) edition stamps.
   - Support optional manual PDF ingestion flags or directory conventions for the non-Public-Interfaces Release manuals.
3. Expand `scripts/developer/kb_pipeline/generate_indices.py` and `scripts/developer/kb_pipeline/validate_skill.py`:
   - Add `odata`, `integration`, `report_designer`, and `studio_admin` to `INDEX_GROUP_ORDER`, and add `ODATA_INDEX.md` and `INTEGRATION_INDEX.md` to `INDEX_FILES`.
   - Extend `validate_skill.py` catalog link checks to verify `EXTENSIONS_INDEX.md`, `ODATA_INDEX.md`, `INTEGRATION_INDEX.md`, `REPORT_DESIGNER_GUIDE.md`, and `STUDIO_INDEX.md` when present.
4. Add hermetic `unittest` coverage under `scripts/tests/` (using mock/in-memory TOC and page fixtures so tests pass without `pymupdf` installed).

### Phase 2: Ingest `erp-ln-progguide` Updates (Sources #1–#5)
1. **Cloud Public Interfaces (`102026`)**: Run `convert_pdf_interfaces.py` against the `102026` Cloud PDF -> `.agents/skills/erp-ln-progguide/references/public_interfaces/` (capturing `2026.12`–`2027.01` interfaces and new Process Extensions such as `MCP.ServiceCategoryMapping` / `ttext.web0001.get.mcp.*`).
2. **On-Premises Public Interfaces (`Enterprise 10.8 102026`)**: Generate `.agents/skills/erp-ln-progguide/references/public_interfaces/zz_onprem_108_availability.md` mapping all 27 On-Premises interfaces/process extensions to their canonical Cloud reference pages plus On-Premises 10.8 KB/availability notes (preventing duplicate search noise in `skill-ln doc-search`).
3. **Extensions Development Guide (`2026.12`)**: Convert the 158-page `2026.12` PDF into `.agents/skills/erp-ln-progguide/references/extensions/`, retire `extensions/odata_rest_api_extension_point.md`, and update `references/EXTENSIONS_INDEX.md` with a redirect note pointing to `ODATA_INDEX.md` plus new topics (`Validating query extensions` / `ttext1400m100`).
4. **OData REST API Development Guide (`Cloud 23-11-2026`)**: Convert into `.agents/skills/erp-ln-progguide/references/odata/` and generate `references/ODATA_INDEX.md` (covering `ttadv2570m700`, REST API Modeler, `Expose to AI`, testing prior to Check-In/Commit, Entity/Complex/Enum types, Actions, and Functions).
5. **Studio Integration Development Guide (`2026.12`)**: Convert into `.agents/skills/erp-ln-progguide/references/integration/` and generate `references/INTEGRATION_INDEX.md` (covering BII creation, 4GL integration hooks, method-specific guidelines, BDE events/web services, and OAGIS BODs).

### Phase 3: Ingest `ln_studio_skill` Updates (Sources #6–#8)
1. **Report Designer Development Guide (`2026.12`)**: Convert the 59-page PDF into `.agents/skills/ln_studio_skill/references/report_designer/` (9 chapters) and add a concise Official Manual chapter table at the bottom of [REPORT_DESIGNER_GUIDE.md](../../.agents/skills/ln_studio_skill/references/REPORT_DESIGNER_GUIDE.md) so the tactical hub preserves ADR 0027 workflows and passes ADR 0025 orphan checks.
2. **Studio Application Development Guide (`2026.12`)**: Update `.agents/skills/ln_studio_skill/references/studio_guide/ch01`–`ch12` in-place (preserving stable filenames) and add `ch13_glossary.md`.
3. **Studio Administration Guide (`2026.12`)**: Convert the 68-page PDF into `.agents/skills/ln_studio_skill/references/studio_admin/` and update [STUDIO_INDEX.md](../../.agents/skills/ln_studio_skill/references/STUDIO_INDEX.md) to cover Studio App Dev `2026.12`, Studio Administration `2026.12`, and a cross-link to `erp-ln-progguide/references/INTEGRATION_INDEX.md`.

### Phase 4: Best Practices Diff & Non-Mutating `ln-linter` Delta Audit
1. Diff `Extensions Development Guide 2026.12` against `.agents/skills/erp-ln-progguide/references/best_practices/01_extension_hooks_cookbook.md` (and sibling `best_practices/` documents if impacted):
   - Update OData extension guidance to point to REST API Modeler (`ttadv2570m700`).
   - Document `ttext1400m100` (`Validate Query Extensions`) and any `2026.12` governance/hook updates verified in the source PDF.
2. Produce a written **`ln-linter` Delta Report** (under `.scratch/kb-2026-12-update/` or PR summary) listing any newly discovered hooks, governance rules, or deprecated patterns for separate user approval — **without editing Rust `ln-linter` source code in this pass**.

### Phase 5: Skill Prompts & Index Regeneration
1. Update branching reference pointers in [erp-ln-progguide/SKILL.md](../../.agents/skills/erp-ln-progguide/SKILL.md) (linking `ODATA_INDEX.md` and `INTEGRATION_INDEX.md`) while keeping `SKILL.md <= 80` lines and YAML `description <= 45` words.
2. Confirm [ln_studio_skill/SKILL.md](../../.agents/skills/ln_studio_skill/SKILL.md) remains `<= 80` lines and `<= 45` description words (all new Studio/Report Designer docs link through `STUDIO_INDEX.md` and `REPORT_DESIGNER_GUIDE.md`).
3. Regenerate `index/INDEX.tsv`, `references/FUNCTION_INDEX.md`, and `references/PUBLIC_INTERFACES_INDEX.md` for `erp-ln-progguide`, and `index/INDEX.tsv` for `ln_studio_skill`.

### Phase 6: Acceptance Verification
1. Run `python scripts/developer/kb_pipeline/validate_skill.py --skill-dir .agents/skills/erp-ln-progguide` and `--skill-dir .agents/skills/ln_studio_skill` -> 0 errors.
2. Run `python scripts/run_checks.py --sync-skill` -> all 4 CI/Quality pillars pass and `~/.gemini/config/skills/` syncs cleanly.
3. Run live `skill-ln doc-search` smoke queries across `--skill progguide`, `--skill studio`, and `--skill all` verifying discoverability of:
   - `Expose to AI` / `ttadv2570m700` (OData)
   - `ttext1400m100` (Validate Query Extensions)
   - `MCP.ServiceCategoryMapping` (Public Interfaces `102026`)
   - `Business Interface Implementation` / BDE integration hooks
   - Report Designer advanced expressions & Studio Administration preferences
   - Non-duplicated search behavior for On-Premises 10.8 interfaces.
