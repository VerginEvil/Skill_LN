# ADR 0030: Label, Domain & Enum Sync Hardening and Dependency-Ordered Put

- **Status**: Accepted
- **Date**: 2026-12-09
- **Target Skills**: `ln_studio_skill` (canonical skill docs & native Rust `skill-ln`)
- **Prior ADRs**:
  - [`docs/adr/0018-lean-skill-architecture-and-progressive-disclosure.md`](0018-lean-skill-architecture-and-progressive-disclosure.md) *(Preserved: `SKILL.md <= 80` lines with branching references)*
  - [`docs/adr/0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md`](0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md) *(Extended: adds `<LabelVariant>` context `3` for enums, 10-char keywords, `.dmn` enum facet/doc parity, and UI vs. XML prefix distinction)*
  - [`docs/adr/0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md`](0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md) *(Preserved: Single-Source Skill Authority & `description <= 45` words)*
  - [`docs/adr/0026-oauth-oob-cli-verbs-admin-mpath-and-auditor-hardening.md`](0026-oauth-oob-cli-verbs-admin-mpath-and-auditor-hardening.md) *(Extended: escalates referenced `isCreated && isDirty` `.lbl`/`.dmn` stubs from warning to blocking error)*
  - [`docs/adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md`](0028-rust-single-source-of-truth-and-python-parity-retirement.md) *(Preserved: Rust SSOT for generators, validator, and CLI)*

---

## 1. Context & Problem Statement

Comparison of server-committed LN Studio 10.8 XML artifacts against locally generated/edited activity components revealed five recurring failure modes when adding or modifying labels, domains, enum constants, and table/session references:

1. **Offline `LOCAL-ONLY` `.lbl` / `.dmn` Stubs Without `DR_Create` (`put-component`)**:
   - When server OAuth2 credentials were expired/offline, writing `.lbl`/`.dmn` files locally plus `sync-admin` only populated Eclipse `.admin` (`isCreated=true, isDirty=true`). Because LN Studio resolves label and domain descriptions against the server JCA Data Dictionary, referencing those offline stubs caused domain, enum, and column descriptions to blank out upon server sync.
   - `validate --fix` also fabricated offline `.lbl` stub files (`length=30`, `description=lbl_code`) instead of halting, compounding placeholder label pollution.
2. **Package-Prefix Trap Across XML vs. LN Studio Table Editor UI**:
   - Table column labels store `txtxcmg011.rmkc` in `.lbl` `<name>` and `.tbl` `<Column><descriptionReference>`, whereas **LN Studio Table Editor UI** implicitly prepends the active package (`tx`) and expects `txcmg011.rmkc` (entering `txtxcmg011.rmkc` in UI triggers a `txtxtxcmg011.*` lookup failure).
   - `COMPONENT_XML_SCHEMA.md` also showed an erroneous `<fieldLabel>cmg011.btno</fieldLabel>` example (stripping `tx` from the table name) and an obsolete `<DR_Label><helpText>` schema lacking `<LabelVariant>`.
3. **`<LabelVariant>` Schema & Generator Drift**:
   - Server-committed `.lbl` files use `<keyword>` truncated to **10** uppercase characters, `<length>` matching exact character count of `<description>` (`chars().count()`, not domain `displayLength`), and `<context>3</context>` for enum constant labels.
   - `ln-model` previously truncated keywords at 14 characters, passed column `display_length` to table field labels, emitted `<context>1</context>` for enum labels, and used byte `.len()` instead of `.chars().count()` for `labelLengthDetail` in `session.rs`.
4. **`.dmn` Enum Facet & `<documentation/>` Mismatches**:
   - Server-committed enum domains (`nativeDatatype=7`) include `<documentation/>` immediately after `</Version>` and `<Facet><type>totalDigits</type>` (never `maxLength`), while `validator.rs` did not index or validate `.dmn` structure or `<Enumeration><descriptionReference>` targets.
5. **Alphabetical `BTreeMap` Ordering in `put-component --all-created`**:
   - `AdminFile.entries` uses `BTreeMap<String, AdministrationComponent>`, causing `put-component --all-created` to process `domain` before `label` and `session` before `table`, violating server Data Dictionary dependencies during `DR_Create`.

---

## 2. Decisions

1. **`Server-Backed Label/Domain Gate` (Hard Stop)**:
   - Agents MUST verify `login --status` before authoring new `.lbl`/`.dmn` files or editing Domain/Enum `<description>`, and push via `put-component`.
   - When server auth is unavailable or offline, agents MUST **STOP** and instruct the user to refresh OAuth2 or create Labels/Domains/Enums directly in LN Studio UI before editing `.tbl`/`.ses` files.
   - `skill-ln validate --fix` no longer auto-generates offline `.lbl` stub files; it strictly compacts Single-Line TDE XML and syncs existing `.admin` entries.
2. **`Package-Prefix Context Matrix` & Sibling Inspection**:
   - `SKILL.md` and `COMPONENT_XML_SCHEMA.md` explicitly distinguish raw XML (`<Column><descriptionReference>txtxcmg011.rmkc</descriptionReference>`) from LN Studio Table Editor UI input (`txcmg011.rmkc`), `.ses` `<FormField><fieldLabel>` (`txcmg011.rmkc`), and `.dmn` `<Enumeration><descriptionReference>` (`txcmg.rmkc005`), and fix `<fieldLabel>` in §4 from `cmg011.btno` to `txcmg011.btno`.
3. **Generator & Schema Parity (`ln-model` + `COMPONENT_XML_SCHEMA.md`)**:
   - `label.rs` truncates default `<keyword>` to 10 characters; `yaml_compiler.rs` emits `<context>3</context>` for enum constant labels and omits column `display_length` override on table field labels so `<length>` matches `description.chars().count()`; `session.rs` uses `.chars().count()` for `labelLengthDetail`.
   - `COMPONENT_XML_SCHEMA.md` §2 and §3 reflect authentic bare `<DR_Domain>` (`<documentation/>`, `totalDigits` on `nativeDatatype=7`, `<Enumeration>`) and `<DR_Label>` (`<LabelVariant>` with `context` `1`/`2`/`3`/`10`, `keyword <= 10`, `length == char_count`).
4. **`Referenced Unpushed Component Block` & Layer 2/3 Validator Rules (`validator.rs`)**:
   - Layer 2 enforces `<DR_Label>`/`<LabelVariant>` presence and `<length> >= char_count(description)` as `[ERROR]`, while `<length> > char_count(description)` and `<keyword> > 10` chars emit `[WARNING]` (preserving compatibility with padded server labels).
   - Layer 2 enforces `<documentation/>` on `.dmn` and `totalDigits` (blocking `maxLength`) on `nativeDatatype=7` enum domains as `[ERROR]`.
   - Layer 3 validates `<Enumeration><descriptionReference>`, flags enum labels missing `<context>3</context>` (`[WARNING]`, `[ERROR]` under `--strict`), and emits a blocking `[ERROR]` whenever any `.dmn`, `.tbl`, `.ses`, or `.rpt` references an unpushed (`isCreated && isDirty && !isEverCheckedIn` or untracked) `.lbl` or `.dmn` component—while keeping already-pushed (`isCreated && !isDirty`) components valid offline prior to check-in.
5. **`Dependency-Ordered Put` (`ln-scm` + `skill-ln`)**:
   - `put-component --all-created` and `--all-dirty` sort targets via `sort_components_by_dependency_order` in strict dependency order: `label -> domain -> table -> library/function -> message/question/additional/businessobject -> report -> session -> menu`.

---

## 3. Verification & Consequences

- **Verification**:
  - Pure-Rust unit and regression tests cover 10-char keywords, UTF-8 Thai character lengths, `<context>3</context>` enum generation, Layer 2/3 `.lbl`/`.dmn` validation, `--fix` non-fabrication, `[LOCAL-ONLY / UNPUSHED]` blocking errors (and clearing after `after_put()`), and `sort_components_by_dependency_order`.
  - `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `python scripts/run_checks.py --sync-skill` enforce zero warnings, markdown line/word limits, hygiene, and MCP parity.
- **Positive Consequences**: Eliminates silent offline label/domain corruption, prevents double-`tx` UI instructions, and guarantees `put-component --all-created` creates server Data Dictionary dependencies in valid order.
- **Trade-offs**: Offline-only workflows can no longer fabricate `.lbl` placeholders via `validate --fix`; users must either refresh OAuth2 or create labels/domains in LN Studio UI first.
