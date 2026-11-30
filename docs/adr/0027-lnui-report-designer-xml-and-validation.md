# ADR 0027: LNUI Report Designer Personalization (`reportPersonalizations` XML / `.zip`) Skill, Validation, and Root-ZIP Tooling

- **Status**: Accepted
- **Date**: 2026-11-30
- **Target Skills**: `ln_studio_skill` (primary XML/CLI tooling) & `erp-ln-progguide` (boundary & cross-routing)
- **Prior ADRs**:
  - [`docs/adr/0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md`](0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md) *(Extended: Single-XML TDE `DR_Report` parity)*
  - [`docs/adr/0014-quality-hardening-ci-guardrails-and-mcp-execution-parity.md`](0014-quality-hardening-ci-guardrails-and-mcp-execution-parity.md) *(Preserved: `scripts/run_checks.py` unified checks gateway)*
  - [`docs/adr/0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md`](0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md) *(Preserved: Single-Source Skill Authority, `SKILL.md <= 80L`, `description <= 45w`)*

---

## 1. Context & Problem Statement

Customizing Infor LN reports exported from **LNUI Report Designer** (`.zip` bundles containing `ExportConfiguration_h`, `report_personalization_<level>_<nn>`, `report_images.xml`, and `report_images/`) surfaced five recurring failure modes across layout reordering, label widening, and sort-order changes:

1. **Wrapper-Folder `.zip` Packaging (`No data within selection`)**: Compressing the parent export folder places entries under `<report>/ExportConfiguration_h`, causing LNUI import to display no details and reject the archive. LNUI requires all bundle files at the `.zip` archive root with POSIX `/` paths.
2. **Multi-Layer `<layout>` Confusion (`pers` & `exprPers`)**: A single `<report>` inside `reportPersonalizations` simultaneously holds base stubs (`pers="no"`), active user overrides (`pers="yes"`), and suppressed alternate variants (`pers="new"` with `exprPers="0"` or `"0 and ..."`). Naive text replacement risks editing suppressed templates instead of the active runtime layout.
3. **Geometry, Clipping, and Encoding Traps**: Shifting columns or renaming headers (`<text>` vs `<field>` `"literal"` expressions) without recalculating `printLength`, `[column, column + printLength - 1]` bounds within `pageWidth`, and `<row>` left-to-right XML order causes truncation or overlap. Additionally, standard LNUI exports use UTF-8 **without BOM** and **LF (`\n`)** line endings with XML entities (`&quot;`) preserved.
4. **Dual-Layer Sort Divergence & Zero-Row Base Layout Trap**: LNUI compiles `report_personalization_*` into `g.pers.obj.id` (overriding visual layout rendering), whereas `repgen` generates `r.sort()` and break control strictly from LN Studio's `DR_Report` (`.rpt`). When base `.rpt` `<Layout>` entries have `<rows>0</rows>`, compiling `.rpt` *after* importing `.zip`—or letting an open `.rpt` editor tab overwrite disk edits with mismatched sort keys—causes detail/footer layouts to render blank.
5. **CLI Activity Resolution Bug in `skill-ln validate`**: `Commands::Validate` in `rust/bins/skill-ln/src/commands.rs` treated `<activity_path>` as a raw filesystem path without consulting `--workspace` via `WorkspaceContext` + `resolve_activity_path`, causing `Files Scanned: 0` when invoked by activity name.

---

## 2. Decisions

### Decision 1: Single-Source Skill Authority in `ln_studio_skill` + Cross-Routing in `erp-ln-progguide`
- House authoritative documentation in `.agents/skills/ln_studio_skill/references/REPORT_DESIGNER_GUIDE.md` and link it from `ln_studio_skill/SKILL.md` (`<= 80` lines, `description <= 45` words) and `ln_studio_skill/references/CLI_REFERENCE.md`.
- Add a concise boundary + cross-routing pointer from `.agents/skills/erp-ln-progguide/SKILL.md` separating 4GL `repgen` / `DR_Report` logic from LNUI Report Designer visual personalizations without duplicating reference prose.

### Decision 2: CLI-Only `report-pers` Subcommand (`inspect | validate | pack | unpack`) with Python + Rust Parity
- Expose `report-pers` as a CLI-only subcommand (preserving zero-bloat MCP tool budgets like `audit-4gl` and `import-dd-txt`) across both Python (`.agents/skills/ln_studio_skill/tools/ln_report_pers.py` wired into `ln_component_builder.py`) and native Rust (`ln_model::report_pers` wired into `skill-ln`).
- Enforce deterministic rules `RPD001`–`RPD011`:
  - **Errors (`RPD001`–`RPD007`)**: missing/malformed bundle XML (`RPD001`), non-root/backslash/traversal `.zip` entries (`RPD002`), UTF-8 BOM or CRLF in `report_personalization_*` (`RPD003`), `report_images.xml` GUID (`/` -> `_`) mismatch with `report_images/` (`RPD004`), active layout column overlap (excluding mutually distinct `printCondition` overlays) or `pageWidth` overflow (`RPD005`), duplicate `<inputfield>` or broken 1-based `sortSequence` (`RPD006`), and `.rpt` 0-based vs personalization 1-based sort parity mismatch (`RPD007`).
  - **Warnings (`RPD008`–`RPD011`, blocking under `--strict`)**: text/literal clipping or `printLength < dataLength` (`RPD008`), out-of-order `<row>` child elements (`RPD009`), `ExportConfiguration_h` report code mismatch (`RPD010`), and Zero-Row Base Layout Trap reminder when all `.rpt` `<Layout>` entries have `<rows>0</rows>` (`RPD011`).

### Decision 3: `skill-ln validate --workspace` Activity Resolution Fix
- Extract `resolve_validate_activity_path` in `rust/bins/skill-ln/src/commands.rs` so `skill-ln validate <activity_name> --workspace <ws>` resolves workspace activity folders identically to `build` while continuing to accept direct directory paths.

---

## 3. Consequences & Verification

- Engineers and agents follow one deterministic loop: **`Inspect-Active-Layout -> Edit -> Validate -> Root-Zip-Pack -> Compile-Before-Import`**.
- Mechanical errors (`No data within selection`, CRLF/BOM, column overlaps, image GUID mismatches, sort desync) fail deterministically in Python and Rust unit tests and via `python scripts/run_checks.py --sync-skill`.
