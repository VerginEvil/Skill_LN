# ADR 0034: Autonomous End-to-End `ln-studio` Loop & Infor LN Studio 10.8 Build 0640 Parity

- **Status**: Implemented (`v3.0.0`)
- **Date**: 2026-12-18
- **Extends / Refines**: ADR 0006 (Extension Modeler Boundary), ADR 0007 (Headless JCA & Pre-Commit SCM Boundary), ADR 0008 (Split `deploy-test` & OAuth2 Lifecycle), ADR 0012 (Persistent JCA Daemon), ADR 0021 (Rust SSOT & `tde_schema_0640.json`), ADR 0028 (Schema-Driven MCP Registry), ADR 0030 (Dependency-Ordered Put), ADR 0032 (Eclipse `Ctrl+S` Save-Build Parity — refined `<cmSaveBatchNr>` scope)

## Context

Bytecode inspection (REA) of Infor LN Studio 10.8 Build 0640 (`fourglstudio_connectivity.jar`, `lnstudio_commoncore.jar`, and `com.infor.ln.studio.common.core.model.tde.*`) alongside end-to-end agent usage exposed six structural gaps preventing a fast, reliable, autonomous development loop (**Auth -> Explore/Inspect -> Author/Edit -> Save/Validate/Compile/VSC -> Check-In -> Prepare End Activity**):

1. **Cold JCA Sessions & Slow `%` Catalog Scans**: Each CLI invocation and MCP tool call opened and tore down a fresh JCA `connect()` + `share()` bshell session while `ln-daemon` sat unwired. Meanwhile, `validate --online` downloaded entire `tc` and package `label`/`domain` catalogs sequentially using `%` wildcards.
2. **Broken Context Routing & Dirty Discovery Collisions**: `resolve_activity_context` ignored Eclipse's binary `PropertyBucket` (`properties.index`), leaving `context_xml` empty and passing `""` connection points across 11 BDE call sites. `discover_dirty_components` keyed by `stem` alone, silently dropping same-named `(type, stem)` pairs (such as a table and its label) and running out of Data Dictionary dependency order.
3. **TDE Schema Divergence & Fragile `DR_Create`**: Several generators diverged from `tde_schema_0640.json` (`<FormCommand>` placed outside `<Form>`, missing `<subType>`, `<text>` instead of `<description>` on `DR_Message`/`DR_Question`, `<content>` instead of `<FileString>` on `DR_AdditionalFile`, missing `<Version>` blocks, synthetic `xmlns` attributes, missing XML escaping, hardcoded 80-col grids, and double package prefixes on table field labels). `put_component` missed HTTP 200 XML faults before `DR_Create -> CheckOut -> Put`, and `pipeline` stopped at YAML generation.
4. **Shallow Inspection & Missing Build 0640 BDEs**: Server inspection decoded structured metadata only for tables and domains and omitted Build 0640 CDF, Extension, TIV, permission, and runtime object BDEs.
5. **Save / VSC / Check-In / Deploy / Prepare Gaps**: Layout-only `.rpt` files were blocked on save/put; `deploy-test` attempted to compile metadata types and checked `"ok"` substrings instead of XML faults; `prepare-end-activity` double-wrapped `<CMLabel>`, skipped `<DevelopmentEnvironment>_admin` routing, ignored `<ValidationResult>` items, and ran VSC on untouched read-only files; `CheckIn` failed to write server `<DR_*>` XML back to disk; and `VSC` lacked list/help/accept/decline proxies.
6. **OAuth2 Friction & `connectivity.prefs` Collisions**: REA of `OAuth2CallbackImpl` confirmed Eclipse stores OAuth2 tokens strictly in JVM memory and revokes them on exit (no disk or secure-storage token sharing is possible). Meanwhile, `skill-ln` lacked reactive `401 Unauthorized` refresh-and-retry, dropped `saak`/`sask` on `connect`, lacked `AppScope` space-normalization and HTTP Basic Auth parity, shared OOB state across workspaces, lacked a direct `--access-token` handoff, and collided on `connectivity.prefs` slot suffixes (`1` vs `11`) without checking `.metadata/.lock`.

## Decisions

### 1. Activity Context, `<project>_dev` Routing & Unified DD Ordering (`ln-scm`, `ln-model`)
- Route `resolve_activity_context` through `resolve_activity_scm_metadata` so binary Eclipse `PropertyBucket` (`.indexes/properties.index`) is always consulted alongside `.settings/properties.index` and folder naming.
- Key `discover_dirty_components` by `(comp_type, stem)` (lowercased) and sort all SCM/build/push pipelines with `component_dependency_rank` (`label -> domain -> table -> library -> function -> message -> question -> additional -> businessobject -> chart -> report -> session -> menu -> extension`).
- Pass `<project>_dev` (`dev_cp`) across all BDE call sites, register `chart` (`.cha` -> `DR_Chart`), fix `ln_checkout_component` so `comment` is never passed as `base_vrc`, mark writable modified files `isCheckedOut=true` in `.admin` on `open-activity`, and replace substring `"ok"` checks with structured XML fault parsing (`extract_xml_fault`).

### 2. Persistent JCA Pooling & Auto-Managed `ln-daemon` Transport (`ln-jca`, `ln-daemon`, `skill-ln`)
- **MCP In-Process Pool (`JcaSessionPool`)**: Key an async mutex-guarded pool inside `mcp-stdio` by `(workspace_dir, endpoint_url)` so consecutive MCP calls reuse live `HttpClient` cookies and `conid`s, support live token hot-swap via `ln_login`, and execute `disconnect_all()` on EOF/shutdown.
- **Transparent CLI `ln-daemon` Wiring**: Expose `skill-ln daemon --start [--foreground|--status|--stop|--restart|--token|--idle-timeout]` and add `TransportMode` (`Direct` vs `ViaDaemon`) on `HttpClient` so CLI remote commands auto-spawn and route through the per-workspace `ln-daemon` (opt-out via `--no-daemon` or `LN_NO_DAEMON=1`) with automatic `Direct` fallback.

### 3. Schema-True 12-Type Authoring, Layer 2 Enforcement, `--push` & `pipeline` (`ln-model`, `ln-scm`, `skill-ln`)
- Align all 12 generators (plus `chart`) with `tde_schema_0640.json`: centralize 5-char XML escaping and canonical `<Version>` / `<sourceVersion>` emission, strip synthetic `xmlns` attributes, move `<FormCommand>` inside `<Form>` with `<subType>` on `DR_Controller`, use `<MessageTranslation><description>` / `<QuestionTranslation><description>`, `<FileContent><FileString>`, `<DR_Function>` `<Source>` metadata, and rich Core 5 authoring (`label` contexts/variants, `domain` facets/range/formatting, `table` keys/`combined`/`companyField`/`has_dal` + single-prefix labels, `session` groups/fields/reports/sync-children/commands, `report` 80/132-col grids + `DR_Report.Generate` via `--from-server`).
- Wire `inspect_unknown_nodes_with_log_path` into `ActivityValidator` Layer 2 for all 12 types, pass `Some("dal2")` when auditing `.tbl` DAL scripts, and include `server_domains` in report validation.
- Make `put_component` fault-aware across HTTP errors and HTTP 200 XML faults (proactively running `DR_Create -> CheckOut -> Put` for `isCreated` entries with receipt validation), add `--push` to creation commands (and `push`, `all_created`, `all_dirty` on MCP), and wire `skill-ln pipeline` end-to-end (`Generate -> SyncAdmin -> Validate [--fix] -> Put --all-created -> Compile`).

### 4. REA-Extracted Build 0640 BDEs, Fast Online Validation & 12-Type Inspection (`ln-scm`)
- Integrate Build 0640 BDEs with `<ActivityID>` CM context over `<project>_dev`:
  - `FglStudio.GetComponentDetails` (`BDE`, chunked at 20 items/request) + targeted prefix fallback + 5-minute TTL workspace cache (`.ln_online_cache.json`, `--no-cache` bypass) replacing `%` catalog dumps.
  - `FglStudio.GetCDFFields` (`--with-cdf` on tables), `FglStudio.GetExtFormFields` & `FglStudio.GetExtCustomFormCommands` (`--with-ext` on sessions).
  - `FglStudio.getMaxTiv` / `getMaxReportTiv` (`SHOW`, `--check-tiv`), `FglStudio.isCheckboxDomain` (`BDE`, `<RetVal>1</RetVal>`), `FglStudio.hasPermission` / `hasPermissionForComponent` (`BDE`, `--check-permissions`, `"yes"`), `FglStudio.GetObjectList` (`BDE`), and `DR_Module.GetActivitySource` / `GetProjectSource` (`BDE`).
- Expand `ComponentInspection` across all 12 types, batch `.ln_dd_cache.json` writes once per `sync-reference` run with real timestamps and dynamic `application_release`, and upgrade `diff-component` for nested XML structural comparison and explicit remote errors.

### 5. Save, VSC Lifecycle Suite, Check-In Write-Back & `deploy-test` / `prepare-end-activity` Parity
- Allow layout-only `.rpt` files in `save` and `pre_put_merge_and_guard`; merge standalone script files only when strictly newer (`is_newer`) than TDE XML.
- **Refinement to ADR 0032 (`<cmSaveBatchNr>`)**: Bytecode inspection of Build 0640 `CMStudio.copyToCMStore` confirms `<cmSaveBatchNr>` IS synchronized from `<editorSaveBatchNr>` after `Put` strictly for `session` (`DR_Controller`) and `table` (`DR_Table`), while remaining unemitted for the other 10 component types (`sync_cm_save_batch_nr`).
- On `CheckIn`: verify writable/checked-out precondition, attach `<Version><documentation>`, extract the server-returned `<DR_*>` element from `<DataArea>`, compact to Single-Line TDE XML, write back to disk with OS Read-Only set, and transition `.admin` (`after_checkin`).
- Expose the full `VSC Lifecycle Suite` (`skill-ln vsc` and Tool #34 `ln_vsc`): Tier-1 `check` (`VSC.isVSCEnabled`), `list` (`VSC.List`), and `help` (`VSC.getVSCMessageHelp`), plus Tier-3 confirmation-gated (`--confirm` / `confirm=true`) `accept` (`VSC.AcceptWarning` emitting `<acceptionReason>`) and `decline` (`VSC.DeclineWarning`).
- Update `deploy-test` to skip `Compile` on metadata-only types and abort before `CheckIn` on CRDD/CreateTables/VSC faults; update `prepare-end-activity` to call `DR_Solution.ValidateDevelopmentActivity` (`SHOW`, `<DevelopmentEnvironment>_admin` with `_dev` fallback, single `<CMLabel>`, `<ValidationResult>` parsing) and run VSC solely on activity-modified/created/checked-out components.

### 6. 3-Channel OAuth2 Auth, Reactive `401` Retry & Lock-Safe Preferences (`ln-auth`, `ln-jca`)
- Attach an async token-refresh callback to `HttpClient` so HTTP `401 Unauthorized` in `connect`, `share`, or `bde_call` invalidates the stale token, refreshes via `refresh_token` or `saak`/`sask`, updates the cache + `ln-daemon` / `JcaSessionPool`, and retries once.
- Validate mandatory `.ionapi` fields (`ti`, `ci`, `iu`, `pu`) and non-empty `saak`/`sask`; persist imported `.ionapi` credentials (preserving `saak`/`sask`/`ru`) locally on `connect`; send HTTP Basic Auth alongside form params with space-delimited `AppScope` matching `OAuth2CallbackImpl`.
- Isolate OOB sessions per workspace using cryptographic random `state`; add direct JWT handoff (`--access-token`, `--refresh-token`, `--expires-in`, `--token-stdin`, `LN_ACCESS_TOKEN`, and `ln_login`) with JWT `exp` decoding and daemon/pool hot-swap.
- Fix `read_connectivity_prefs` suffix matching (`1` vs `11`), enforce `.metadata/.lock` before writing workspace `connectivity.prefs`, allocate named slots dynamically without clobbering slots `6`/`7`, and escape `\` / `=`.

## Consequences

- Agents and developers can execute the full LN Studio 10.8 Build 0640 pre-commit loop (`Auth -> Explore/Inspect -> Create/Edit -> Save/Validate/Compile/VSC -> Check-In -> Prepare End Activity`) headlessly with 5x–20x lower latency via pooled JCA sessions and batched DD validation.
- All 34 MCP tools (`skill-ln export-mcp-schema`), `SKILL.md` (`<= 80L` / `<= 45w`), reference docs, `GLOSSARY.md`, and the global `~/.gemini/config/skills/` cache remain synchronized under the 4-Pillar Rust-Core Quality Gate (`scripts/run_checks.py`).
- All existing safety boundaries remain unchanged: `End Activity` is permanently hard-blocked (ADR 0007), Extension Modeler (`tx*`) components remain Read-Only Get + `Guide-and-Paste` (ADR 0006), and Tier-3 operations (`vsc accept|decline`, `schema-crdd`, `uncheckout`, `clean-*`, `move-components`, `sync-admin --prune`, and any `PRD` write) require explicit user confirmation.
