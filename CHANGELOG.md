# Changelog

All notable changes to the **Skill_LN** repository will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [3.1.0] - 2026-12-18

### Added
- **Autonomous End-to-End `ln-studio` Loop & Build 0640 Parity (ADR 0034)**:
  - **Persistent JCA Session Pooling & Auto-Managed `ln-daemon`**: Added in-process `JcaSessionPool` in `skill-ln mcp-stdio` keyed by `(workspace_dir, endpoint_url)` with live token hot-swap and graceful `disconnect_all()` on EOF, plus `skill-ln daemon --start [--foreground|--status|--stop|--restart|--token|--idle-timeout]` and automatic `ViaDaemon` CLI routing (`--no-daemon` / `LN_NO_DAEMON=1` opt-out with `Direct` fallback).
  - **REA-Extracted Build 0640 BDEs & Fast Online Validation (`ln-scm`)**: Integrated `FglStudio.GetComponentDetails` (batched 20 items/call) with 5-minute TTL cache (`.ln_online_cache.json`, `--no-cache` bypass) replacing slow `%` catalog dumps; added `FglStudio.GetCDFFields` (`--with-cdf`), `FglStudio.GetExtFormFields` & `FglStudio.GetExtCustomFormCommands` (`--with-ext`), `getMaxTiv` / `getMaxReportTiv` (`--check-tiv`), `isCheckboxDomain`, `hasPermission` / `hasPermissionForComponent` (`--check-permissions`), `GetObjectList`, and `DR_Module.GetActivitySource` / `GetProjectSource`.
  - **12-Type Deep Inspection, `pipeline` & `--push`**: Expanded `ComponentInspection` across all 12 component types, added `--push` to component creation CLI/MCP (`push`, `all_created`, `all_dirty`), wired `skill-ln pipeline` end-to-end (`Generate -> SyncAdmin -> Validate [--fix] -> Put --all-created -> Compile`), added `report --from-server` (`DR_Report.Generate`), and upgraded `diff-component` for nested XML structural comparison.
  - **Full VSC Lifecycle Suite (Tool #34 `ln_vsc` & `skill-ln vsc`)**: Exposed Tier-1 `check` (`VSC.isVSCEnabled`), `list` (`VSC.List`), and `help` (`VSC.getVSCMessageHelp`), plus Tier-3 confirmation-gated (`--confirm` / `confirm=true`) `accept` (`VSC.AcceptWarning`) and `decline` (`VSC.DeclineWarning`).
  - **3-Channel OAuth2 Auth & Direct JWT Handoff (`ln-auth`, `ln-jca`)**: Added reactive HTTP `401 Unauthorized` refresh-and-retry across `connect`/`share`/`bde_call`, workspace-isolated cryptographic OOB `state`, and direct JWT handoff (`login --access-token` / `--token-stdin` / `LN_ACCESS_TOKEN` / `ln_login`) with daemon/pool hot-swap.
- **Eclipse `Ctrl+S` Save-Build Parity (ADR 0032)**:
  - Added unified `skill-ln save-component` (`save`) CLI & Tool #33 `ln_save_component` (`ADR 0006 Check -> Drift Guard -> Inject -> Pre-Validate & <editorSaveBatchNr> -> DR_*.Put -> DR_*.Compile -> .rptdsrc/.fnc dependents -> lock-safe .markers sync -> optional --vsc`).
- **Post-`DV2600547` 4GL Auditor, CLI & Cookbook Hardening (ADR 0033 — 38 Total Audit Rules)**:
  - Added `DAL008` (`<bic_dal2>`-poisoned UI globals in DAL2/Extensions), `API001` (unknown calls in `dal.*`/`db.*`/`seq.*`/`utc.*`/`stpapi.*`), `EXT004` `table.super()` expression-context ban, `DMN003` `etol(<enum>) = <int/macro>` checks, and auditable `|#audit-ignore <RULE>: <reason>` (allowlisted for `DAL004`, `DBG001`, `DMN003`, `SQL011`).
  - Added multi-activity checkout drift checks on `inject`/`save-component` (`--force` override), `--with-domains` & comma-separated `--name` on `sync-reference`, and `extension-hooks --hook <name> [--copy]`.

### Changed
- **Schema-True 12-Type TDE Authoring & Unified DD Dependency Ordering (`ln-model`, `ln-scm`)**:
  - Aligned all 12 generators (plus `chart`) with `tde_schema_0640.json` (centralized XML escaping, canonical `<Version>`/`<sourceVersion>`, stripped synthetic `xmlns`, `<FormCommand>` inside `<Form>` with `<subType>`, `<MessageTranslation>`/`<QuestionTranslation>` `<description>`, `<FileContent><FileString>`, single-prefix table labels, 80/132-col report grids) and enforced `inspect_unknown_nodes` in Layer 2 validation.
  - Keyed `discover_dirty_components` by `(comp_type, stem)` and standardized dependency ordering (`label -> domain -> table -> library -> function -> ... -> session -> menu -> extension`) across SCM/build/push pipelines.
- **Check-In Write-Back, `deploy-test` & `prepare-end-activity` Parity**:
  - Synced `<cmSaveBatchNr>` from `<editorSaveBatchNr>` after `Put` on `session` (`DR_Controller`) and `table` (`DR_Table`), wrote server-returned `<DR_*>` XML back to disk Read-Only on `CheckIn`, skipped `Compile` for metadata-only types in `deploy-test`, and updated `prepare-end-activity` to call `DR_Solution.ValidateDevelopmentActivity` (`_admin` with `_dev` fallback) and run VSC only on modified/created/checked-out components.
- **Cookbooks & Manifests**: Hardened cookbooks `01`, `02`, `06b`, and `06d` (removed `dal.reset.object()`, documented `<cdf>.is.readonly()` and Type 4 error reporting), and bumped workspace/manifest versions to `3.1.0` (`38` audit rules, `34` MCP tools).

### Fixed
- **Live LN 10.8 Build 0640 Wire Protocol & Context Fixes**:
  - Fixed `resolve_activity_context` to consult Eclipse binary `PropertyBucket` (`.indexes/properties.index`), routed BDE calls through `<project>_dev`, used `CmGet` (`{bde}.Get`) / `StudioComponent.Get` per `supportsStudioComponentGet`, aligned `DR_Create`/domain/session/VSC/XML fault parsing with live LN 10.8 responses, and repaired `compile-source` (`Bde` mode + XML escaping).
  - Fixed `ln-auth` to persist `saak`/`sask`/`ru` on `connect`, normalize `AppScope` spaces with HTTP Basic Auth, cache `LN_STUDIO_HOME` into `~/.ln_studio/studio_home.txt` with clearer `.ionapi` errors, enforce `.metadata/.lock` and collision-free slot parsing in `connectivity.prefs`, repair `doc-read` KB path resolution, and exempt standard inherited labels & `sel.use.*` in offline Validator L3.

---

## [3.0.0] - 2026-12-10

### Added
- **Single-File SQLite FTS5 Knowledge Base (`ln-kb.db`) & Embedded Light Skills (ADR 0031)**:
  - Split heavy Markdown/JSON/index knowledge corpus (`knowledge/progguide/`, `knowledge/studio/`) from lightweight embedded `.agents/skills/` (`32` files, `~205 KB`) via `rust-embed`.
  - Added `skill-ln kb-build` (SQLite + FTS5 via `rusqlite` `bundled`), `skill-ln doc-read`, global `--kb-path`, and 4-tier Deterministic KB Resolution (`--kb-path` -> `SKILL_LN_KB_PATH` -> `./knowledge` -> `~/.ln_studio/kb/ln-kb.db`).
  - Expanded Stdio MCP server from `28` to **`32` tools** by adding `ln_fn_search`, `ln_doc_search`, `ln_doc_read`, and `ln_audit_4gl`.
- **Zero-Clone Lifecycle CLI & SHA256-Verified Bootstrap Installers**:
  - Added `skill-ln skill-install --agent <antigravity|claude|cursor|gemini|standard> [--global]` (offline extraction + automatic legacy `ln_studio_skill` migration), `skill-ln kb-sync [--from-file]` (with SHA256 verification), and `skill-ln doctor`.
  - Upgraded `skill-ln mcp-setup --apply` to Safe JSON Merge preserving existing `mcpServers` and unrelated settings across Windows/macOS/Linux.
  - Added `install.ps1` and `install.sh` zero-clone bootstrappers with mandatory `SHA256SUMS.txt` verification and manual air-gapped fallback documentation.
- **Ecosystem Manifests & Multi-OS Release Automation**:
  - Added `skills.sh.json` (`vercel-labs/skills`), `.claude-plugin/plugin.json`, Manifest & Version Sync Gate (`check_manifests` in `scripts/run_checks.py`), cross-platform CI (`windows-latest`, `ubuntu-latest`), and multi-OS release matrix (`windows-x64`, `linux-x64`, `macos-arm64`) emitting `ln-kb.db` + `SHA256SUMS.txt`.

### Changed
- Renamed `.agents/skills/ln_studio_skill/` -> `.agents/skills/ln-studio/` (`name: ln-studio`) and updated `erp-ln-progguide/SKILL.md` for 2-Tier Graceful Degradation.
- Moved verbose skill `README.md` docs to `docs/skills/{erp-ln-progguide,ln-studio}.md`.
- Removed hardcoded `C:/Temp/skill_ln_target` from `rust/.cargo/config.toml` for portable builds and bumped workspace version to `3.0.0`.

---

## [2.0.0] - 2026-12-02

### Added
- **Infor LN Release 2026.12 Knowledge Base Expansion & Reusable TOC-Driven PDF ETL (ADR 0029)**:
  - **Public Interfaces & Process Extensions (`102026`)**: Upgraded Cloud Public Interfaces from `25082026` (`1,833`) to **`1,896` interfaces** (through release `2027.01`, including `MCP.ServiceCategoryMapping` and `ttext.web0001.get.mcp.*`), plus a deduplicated On-Premises Enterprise Server 10.8 Availability Matrix (`zz_onprem_108_availability.md`, 27 entries).
  - **Extensions (`2026.12`) & Standalone OData REST API Guide (`23-11-2026`)**: Updated Extension Modeler documentation (`Validate Query Extensions` `ttext1400m100`) and added dedicated OData REST API modeling docs (`ODATA_INDEX.md`, `ttadv2570m700`, REST API Modeler, `Expose to AI`, pre-commit testing).
  - **Studio Integration (`2026.12`), Report Designer (`2026.12`), Studio App Dev (`2026.12`) & Studio Admin (`2026.12`)**: Added `INTEGRATION_INDEX.md` (BII, 4GL integration hooks, BDE events/web services, OAGIS BODs), official Report Designer chapters under `REPORT_DESIGNER_GUIDE.md`, refreshed `studio_guide/` (`ch01`–`ch13`), and added `studio_admin/` under `STUDIO_INDEX.md`.
  - **Reusable TOC-Driven PDF ETL (`scripts/developer/kb_pipeline/convert_pdf_manual.py`)**: Added reusable TOC-based PDF-to-Markdown converter with hermetic `unittest` coverage (`scripts/tests/test_convert_pdf_manual.py`) and 6/8-digit edition detection in `update_pipeline.py`.
- **100% Native Rust Single Source of Truth (`skill-ln` `v2.0.0`, ADR 0021 & ADR 0028)**:
  - Single standalone Windows x64 binary (`skill-ln.exe`) with Zero-JAR / Zero-JDK runtime (`ln-jca`, `ln-eclipse-compat`), 28 `schemars`-typed Stdio MCP tools (`export-mcp-schema` Rust-to-Doc parity), unified `doc-search --skill progguide|studio|all`, Pure-Rust Golden Fixture test suite, and 4-pillar Rust-Core CI quality gate.
- **Home Repo `.agents/` Layout, Hardening & LNUI Report Designer Personalization (ADR 0022–0027)**:
  - Canonical `.agents/skills/` & `.agents/rules/` layout, Single-Line TDE XML & `<LabelVariant>` context parity, post-End-Activity `sync-activity`, 3-Tier Safety Gate, Two-Step OOB OAuth2, local `import-dd-txt` importer, `CAV005` extern-by-ref audit rule, and `skill-ln report-pers` (`inspect`/`validate`/`pack`/`unpack`, `RPD001`–`RPD011`).

### Changed
- Synchronized Rust workspace (`rust/Cargo.toml`), CLI `--version`, and MCP `serverInfo.version` to `2.0.0` via `CARGO_PKG_VERSION`.
- Updated `01_extension_hooks_cookbook.md`, `docs/glossary/GLOSSARY.md` (`Pinned Build Identity` -> Release 2026.12), `EXTENSIONS_INDEX.md`, `REPORT_DESIGNER_GUIDE.md`, `STUDIO_INDEX.md`, and repository READMEs.

### Removed
- Retired legacy runtime Python tools under `.agents/skills/` in favor of `skill-ln.exe` (ADR 0028).
- Retired obsolete `extensions/odata_rest_api_extension_point.md` in favor of `ODATA_INDEX.md` (`ttadv2570m700`, ADR 0029).

## [1.0.3] - 2026-11-11

### Added
- **Extension Modeler Non-Context Standard Code Boundary & Anti-Tamper Guardrails (ADR 0020)**:
  - Strict Non-Context Immutability: Mandates all code outside `#context_on "<hook>"` ... `#context_off` as strictly Read-Only / Immutable in `.antigravity/rules/infor_ln.md` Section 5.5.
  - Automatic Extension Detection: Automatically recognizes any 4GL script containing `#context_on` or `#context_off` as an Extension Modeler script.
  - Refined Rule `EXT001`: Recognizes standard generated `#include` headers (`<bic_dal2>`, `<bic_tableext>`, `<bic_sessionext>`, `<bic_text>`, `<bic_interface>`, `<bic_dam>`) under `| Additional generated declarations` as valid boilerplate, avoiding false-positive diagnostics, while custom includes outside `#context_on "declarations"` remain strictly prohibited.
  - New Anti-Tamper Rule `EXT003` (Severity: ERROR) in both `erp-ln-progguide/scripts/audit_4gl.py` and `ln_studio_skill/tools/check_4gl_script.py`: Enforces standard framework function immutability (`get.extension.point.version`, `ext.get.*`), detects improper wrapping of framework functions inside context, detects custom functions or declarations outside context, and enforces balanced `#context_on`/`#context_off` pairs.
  - 8 new unit tests across `ln_studio_skill/tools/tests/test_extension_workflow.py` and `erp-ln-progguide/tests/test_audit_4gl.py` verifying `EXT001` refinement and `EXT003` anti-tamper enforcement (37 tests in `erp-ln-progguide`, 304 in `ln_studio_skill`).

### Changed
- Updated `docs/glossary/GLOSSARY.md` with definitions for `EXT001` refinement and `EXT003`.
- Updated `erp-ln-progguide/references/best_practices/01_extension_hooks_cookbook.md` with Section 8 documenting the non-context code boundary, anti-tamper rules, and dual-mode delivery workflow.
- Updated `ln_studio_skill/SKILL.md` and `erp-ln-progguide/SKILL.md` references while respecting the `<= 80` line budget.

## [1.0.2] - 2026-11-09

### Added
- **4GL String Array & Embedded SQL Host Variable Guardrails (ADR 0019)**:
  - Static audit rule SQL008 (Severity: ERROR) in rp-ln-progguide/scripts/audit_4gl.py: Prohibits array subscripts and parentheses in SQL host variables (:var(...)), preventing SQLState 42I03: Unknown column 'i' (error 302) from the Baan SQL precompiler.
  - Static audit rule ARR002 (Severity: WARNING) in rp-ln-progguide/scripts/audit_4gl.py: Detects 1D domain string array declarations (domain <str_dmn> var(count)) where bshell treats (count) as overriding string length rather than allocating an array of strings.
  - 5 new unit tests in rp-ln-progguide/tests/test_audit_4gl.py covering SQL008 and ARR002 verification (33 total unit tests in rp-ln-progguide, 300 in ln_studio_skill).

### Fixed
- **Baan 4GL Dimensioned Array Documentation**:
  - Corrected Section 6.2 in 
eferences/best_practices/06_4gl_coding_standards_and_caveats.md to remove the misleading domain tcorno recent_orders(10) example and clarify 1D numeric/date/enum arrays (domain <dmn> arr(count) -> rr(i)) vs mandatory 2D string arrays (string arr(len, count) -> rr(1, idx)).
  - Added Section 5.7 to 
eferences/best_practices/06_4gl_coding_standards_and_caveats.md and Section 1.3 to 
eferences/best_practices/03_sql_query_optimization_and_transactions.md establishing the mandatory **Scalar Local Staging Pattern** before embedded SQL execution.
  - Synchronized rp-ln-progguide/SKILL.md Core Guardrails 3 and 5 while maintaining compliance with the strict <= 80 line budget.

## [1.0.1] - 2026-11-09

### Added
- **Lean Skill Architecture & Automated Markdown Lint Gate (ADR 0018)**:
  - Mechanical gate in `scripts/run_checks.py` checking YAML frontmatter validity (`name`, `description`), enforcing a strict `<= 80`-line ceiling, and verifying 100% relative path link integrity across all skills.
  - Dual-skill synchronization and drift detection (`--sync-skill`) for both `ln_studio_skill` and `erp-ln-progguide` to `~/.gemini/config/skills/`.
  - Dedicated Branching Reference Files in `ln_studio_skill/references/`: `CLI_REFERENCE.md` (50+ subcommands), `MCP_TOOLS_REFERENCE.md` (4 consolidated + 17 detailed tools), and `AUTHORING_SCHEMA_GUIDE.md` (multi-component YAML specs).
- **Runtime Error Prevention & 4GL Audit Guardrails (ADR 0017)**:
  - Five new static audit rules in `erp-ln-progguide/scripts/audit_4gl.py`:
    - `DMN002`: Combined date/time field storage caveat (`utc.num()` vs legacy Julian date + time integers).
    - `TBL003`: Leading index alignment and `as set with 1 rows` query performance optimization.
    - `DMN003`: Enum domain zero-value and empty initialization safeguard (`.empty`).
    - `STR001`: Trailing space stripping in string comparisons (`strip$()` / `trim$()`).
    - `DBG001`: Residual debug statements detection (`suspend()`, `message()`, `inputstr()`).
  - Auto-injection of sequence fields (`tset`) for primary keys lacking trailing sequence numbers in `ln_studio_skill/tools/generate_ln_table.py`.
  - Comprehensive unit test suite in `erp-ln-progguide/tests/test_audit_4gl.py` (28 tests).

### Changed
- **Lean Procedural Architecture for `erp-ln-progguide/SKILL.md`**: Refactored from 170 lines down to 48 lines with natural Context Pointer, explicit negative boundary (`Do NOT use for...`), 4-step workflow (`Search-Before-Read` -> `Branching Reference Pointers` -> `Core 4GL & Cloud Guardrails` -> `Audit-Before-Deliver`), and direct cookbook routing.
- **Lean Procedural Architecture for `ln_studio_skill/SKILL.md`**: Refactored from 430 lines down to 51 lines with natural Context Pointer, negative boundary, non-negotiable guardrails (`Pre-Fetch-Auth-Gate`, `Read-Only-SCM-Guardrail`, `Pre-Commit-Boundary`, `Guide-and-Paste`), and 4 core procedural workflows.
- **Implementation Sediment Removal**: Purged TCP socket internals, binary property bucket headers, clipboard/registry implementation details, and internal Python module lists from active `SKILL.md` contexts.
- **Unified Test Discovery**: Extended `scripts/run_checks.py` to automatically discover and run all tests across both `erp-ln-progguide/tests` and `ln_studio_skill/tools/tests` (300 total tests passing).

---

## [1.0.0] - 2026-11-05

### Added

#### Core Pillar 1: Infor LN Studio Automation & Stdio MCP Skill (`ln_studio_skill`)
- **Native Stdio MCP Server (`ln_studio_mcp.py`)**: 16 JSON-RPC tools with unified tool envelope, input schemas, and error taxonomy for AI agents (Antigravity, Cursor, Claude Code).
- **Headless JCA 1.6 Bridge**: Pure Python and Bring-Your-Own-Jar (BYOJ) bridge communicating with Infor LN Enterprise Server via Business Data Entity (BDE) XML protocol without running Eclipse GUI.
- **Component Generators**: Automated generation for 12 Infor LN Studio component archetypes (Tables, Sessions, Scripts, Menus, Domains, Labels, Messages, Questions, Functions, Additional Files, Reports, MMT Controllers).
- **Single-XML TDE Layout Guardrail**: Automatic enforcement and repair preventing XML fragment split corruptions.
- **Pre-Commit SCM Engine**: Authentic check-in/check-out lifecycle with read-only OS file locks, pre-put script merge protection, and change conflict prevention.
- **Authentication**: CloudSuite OAuth2 (`.ionapi`) with out-of-band (OOB) browser login and local encrypted token cache.

#### Core Pillar 2: Programmer's Guide, Dev Tools & Audit Engine (`erp-ln-progguide`)
- **Knowledge Base**: 5,700+ pages of Infor LN 10.8 (Build 0640) technical reference documentation converted to grep-friendly Markdown.
- **Function Index**: 2,266 bshell and 4GL functions indexed with cloud trust ratings and documentation links.
- **Standalone 4GL Audit Engine (`audit_4gl.py`)**: Zero-dependency static analyzer enforcing 20+ lint rules, cloud governance checks, DAL/UI separation of concerns, and Extension Modeler standards (`EXT001`, `EXT002`).
- **Architecture Cookbooks**: 6 best-practice guides covering DAL 2, Extension Modeler, Baan SQL optimization, and CloudSuite extensibility.

#### Core Pillar 3: VS Code Extension Assets (`export/vscode`)
- **4GL Syntax Grammar**: TextMate grammar (`baan4gl.tmLanguage.json`) supporting Infor LN 4GL keywords, preprocessor directives, and embedded SQL.
- **Code Snippets & Completions**: 19 official 4GL templates, DAL hooks, and function signature auto-completions.

#### Repository & CI/CD Toolchain
- **GitHub Actions Workflows**: Automated syntax, layout, and hermetic unit testing pipeline (`.github/workflows/ci.yml`).
- **Release Automation (`.github/workflows/release.yml`)**: Automated build and distribution of ZIP packages (`erp-ln-progguide.zip`, `ln_studio_skill.zip`, `skill-ln-vscode.zip`) on tag push.
- **Packaging Utility (`scripts/package_release.py`)**: Standalone cross-platform distribution bundler.
- **Domain Documentation**: Reorganized architecture layout with `docs/glossary/GLOSSARY.md`, `docs/plans/`, and ADR history (`0001` - `0015`).
- **Hardened Security**: `.gitignore` audit preventing leak of Infor credentials, token caches, and proprietary offline manuals.
