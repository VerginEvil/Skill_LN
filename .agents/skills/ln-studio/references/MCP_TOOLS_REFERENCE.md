# Infor LN Studio MCP Tools Reference (`skill-ln mcp-stdio`)

Reference catalog for the native Rust Stdio Model Context Protocol (MCP) server (`skill-ln mcp-stdio`, 34 total tools: 4 consolidated high-efficiency + 26 detailed backward-compatible + 4 offline KB & 4GL auditor tools). `mcp-stdio` maintains an in-process `JcaSessionPool` keyed by `(workspace_dir, endpoint_url)` with reactive `401` refresh, token hot-swap on `ln_login`, and graceful `disconnect_all()` on EOF. All 34 tool `inputSchema` definitions are generated directly from typed Rust `schemars` structs and verified bidirectionally via `skill-ln export-mcp-schema`.

---

## 1. Consolidated High-Efficiency Suite (4 Tools)

| Tool Name | Supported Actions / Parameters | Guardrail & Description |
|---|---|---|
| `ln_project_activity` | `action`: `project_info`, `list_activities`, `new_activity`, `open_activity`, `clean_activity`, `move_components`, `clean_components`<br>Parameters: `project`, `task`, `description`, `assigned_to`, `no_open`, `sync_modified`, `components`, `source_activity`, `target_activity`, `activity`, `workspace`, `mock` | Remote project and activity lifecycle management via `<project>_dev` with `PropertyBucket` and Single-XML TDE Layout bootstrapping. |
| `ln_code_intelligence` | `action`: `search_server`, `call_hierarchy`, `open_declaration`, `compile_source`, `related_components`, `generate_report_server`<br>Parameters: `pattern`, `package_code`, `source_code`, `flags`, `source_file`, `function_name`, `call_mode`, `comp_code`, `comp_type`, `context`, `report_name`, `table_name`, `version_id`, `report_size`, `report_type`, `used_index`, `input_fields`, `activity`, `project`, `workspace`, `mock` | Remote code intelligence via `FglStudio` and server report wizard (`DR_Report.Generate`) over `<project>_dev`. |
| `ln_version_diff` | `action`: `list_revisions`, `get_revision`, `diff_component`<br>Parameters: `comp_type`, `comp_name`, `version_id`, `rev_number`, `activity`, `project`, `workspace`, `mock` | Server revision history and 4GL script + nested XML structural diff against committed server versions (fails explicitly on remote fetch error). |
| `ln_adhoc_compile` | Parameters: `package_code`, `source_code`, `flags`, `activity`, `project`, `workspace`, `mock` | Ad-hoc server compilation via `FglStudio.compileSource` (`Bde` mode) without modifying workspace files or SCM state. |

---

## 2. Detailed Backward-Compatible Suite (26 Tools)

| Tool Name | Parameters (`schemars` 1:1) | Safety Guardrail & Purpose |
|---|---|---|
| `ln_list_environments` | `workspace_root` | **Tier 1 (Read-Only)**: Lists configured workspaces, cloud configurations, and token states. |
| `ln_login` | `workspace`, `ionapi_file`, `register_protocol_only`, `check_only`, `no_browser`, `wait_seconds`, `code`, `redirect_url`, `exchange_pending`, `access_token`, `refresh_token`, `expires_in`, `mock` | **3-Channel Auth**: Silent refresh / `saak`+`sask`, state-isolated `oob://` capture/exchange, or direct JWT `access_token` handoff with JWT `exp` decoding and live `JcaSessionPool` + daemon hot-swap. |
| `ln_connect` | `ionapi_file`, `workspace`, `mock` | **Idempotent**: Imports `.ionapi` (preserving `saak`/`sask`/`ru`), syncs `cloudenv.prefs` & lock-safe `connectivity.prefs`, and verifies JCA `connect`. |
| `ln_explore_projects` | `application`, `workspace`, `mock` | **Tier 1 (Read-Only)**: Browses remote Applications and Software Projects via JCA. |
| `ln_explore_activities` | `project`, `workspace`, `mock` | **Tier 1 (Read-Only)**: Lists remote Activities under a Software Project. |
| `ln_explore_components` | `type`, `filter`, `project`, `activity`, `workspace`, `mock` | **Tier 1 (Read-Only)**: Browses server components across all 12 types (plus `chart`) with wildcard filters. |
| `ln_create_activity` | `project`, `activity_id`, `description`, `assigned_to`, `workspace`, `bootstrap_local`, `mock` | **Tier 2**: Creates remote Activity and bootstraps local `.project`, `.admin`, `.settings`. |
| `ln_clean_activity` | `project`, `activity_id`, `workspace`, `mock` | **Tier 3**: Recovers stuck workarea lock on LN Server. |
| `ln_get_component` | `type`, `name`, `activity`, `inspect_only`, `with_cdf`, `with_ext`, `reference_only`, `project`, `workspace`, `mock` | **Tier 1 (Read-Only)**: Fetches component (`inspect_only` decodes all 12 types; `with_cdf` queries `FglStudio.GetCDFFields` on tables; `with_ext` queries `GetExtFormFields` + `GetExtCustomFormCommands` on sessions; `reference_only` saves to `.reference/`). |
| `ln_sync_reference` | `type` (`table`, `domain`, `session`, `extension`, `library`, `report`, `menu`), `name`, `workspace_dir`, `dd_cache_path`, `project`, `workspace`, `with_domains`, `mock` | **Tier 1 (Read-Only)**: Syncs reference components (supports CSV `name`; `with_domains` syncs table column domains) into `.reference/` with single-batch `.ln_dd_cache.json` writes. |
| `ln_checkout_component` | `type`, `name`, `activity`, `project`, `workspace`, `comment`, `mock` | **Tier 2 / ADR 0006**: Checks out component via `<project>_dev`. Hard-blocks `tx*` extensions. |
| `ln_uncheckout_component` | `type`, `name`, `activity`, `project`, `workspace`, `mock` | **Tier 3**: Reverts component check-out on server and restores local read-only copy. |
| `ln_put_component` | `type`, `name`, `activity`, `project`, `workspace`, `all_created`, `all_dirty`, `mock` | **Tier 2**: Uploads modified XML (`DR_*.Put` preserving `CheckedOut`, fault-aware `DR_Create -> CheckOut -> Put`, `<cmSaveBatchNr>` sync on `.ses`/`.tbl`). `all_created`/`all_dirty` batch-puts in DD dependency order. |
| `ln_compile_component` | `type`, `name`, `activity`, `project`, `workspace`, `is_checked_out`, `mock` | **Tier 1**: Compiles a single component on the LN server without checking in. |
| `ln_save_component` | `type`, `name`, `activity`, `project`, `workspace`, `source_file`, `source_code`, `auto_checkout`, `strict`, `vsc`, `audit`, `online_precheck`, `no_cache`, `check_tiv`, `check_permissions`, `no_dependents`, `force`, `mock` | **Tier 2 (`Ctrl+S` Parity)**: Drift check -> Inject -> Pre-Validate (allows layout-only `.rpt`) -> `<editorSaveBatchNr>` -> `Put` (`<cmSaveBatchNr>` on `.ses`/`.tbl`) -> `Compile` -> `.rptdsrc`/`.fnc` dependents -> lock-safe `.markers` -> Optional `VSC`. Hard-blocks `tx*`. |
| `ln_checkin_component` | `type`, `name`, `activity`, `project`, `workspace`, `comment`, `check_vsc`, `mock` | **Tier 2**: Verifies writable/checked-out state (+ optional `check_vsc` gate aborting on failures or unaccepted warnings), attaches `<Version><documentation>`, calls `DR_*.CheckIn`, writes server `<DR_*>` XML back to disk Read-Only, and updates `.admin`. |
| `ln_checkout_activity` | `activity`, `project`, `workspace`, `mock` | **Tier 2**: Batch check-out in DD dependency order; halts on first failure. |
| `ln_checkin_activity` | `activity`, `project`, `workspace`, `comment`, `check_vsc`, `mock` | **Tier 2**: Batch check-in in DD dependency order (segregating `tx*` extensions per ADR 0006; optional `check_vsc` gate). |
| `ln_create_component` | `type`, `code`, `description`, `activity`, `project`, `spec`, `dry_run`, `push` | **Tier 2**: Generates any of the 12 Single-XML TDE components (`tde_schema_0640.json` compliant) and registers in `.admin`; `push: true` validates and executes `DR_Create -> CheckOut -> Put`. |
| `ln_clone_component` | `source_type`, `source_name`, `target_name`, `activity`, `target_desc`, `project`, `workspace`, `mock` | **Tier 2**: Clones standard/custom component into renamed custom activity component. |
| `ln_validate_activity` | `activity`, `workspace`, `strict`, `fix`, `auto_fix`, `online`, `no_cache`, `check_tiv`, `check_permissions`, `filter`, `files` | **Tier 1 / Safe Fix**: 4-layer validation (`.admin`, `tde_schema_0640.json` all-12 structure, cross-refs, `dal2` 4GL audit; `online=true` uses batched `FglStudio.GetComponentDetails` + 5m TTL cache, optional TIV/permission checks). |
| `ln_deploy_test` | `type`, `name`, `activity`, `mode` (`compile-only`, `schema-crdd`), `dry_run`, `no_checkin`, `project`, `workspace`, `comment`, `mock` | **Tier 2 (`compile-only`) / Tier 3 (`schema-crdd`)**: Put -> Compile (skipped on metadata types) -> CRDD & CreateTables -> VSC -> CheckIn (skipped if `no_checkin`; aborts before CheckIn on CRDD/CreateTables/VSC failure). |
| `ln_prepare_end_activity` | `activity`, `project`, `workspace`, `skip_vsc`, `mock` | **Tier 2 / ADR 0007**: Runs `CMLabel.GetModifiedComponents`, `DR_Solution.ValidateDevelopmentActivity` (`<DevelopmentEnvironment>_admin`, single `<CMLabel>`, `<ValidationResult>`), and VSC on modified/created/checked-out items only. |
| `ln_sync_activity` | `activity`, `project`, `workspace`, `mock` | **Tier 2**: Refreshes server-committed components (Read-Only + compact XML + `.admin` transition) preserving local Dirty/CheckedOut edits. |
| `ln_end_activity` | `activity`, `project` | **Hard-Blocked (`PreCommitBoundaryError`)**: Human final delivery in LN Studio UI only. |
| `ln_vsc` | `action` (`check`, `list`, `help`, `accept`, `decline`), `name`, `type`, `message_id`, `warning_id`, `reason`, `confirm`, `activity`, `project`, `workspace`, `mock` | **Tier 1 / Tier 3 VSC Lifecycle**: `check` (`isVSCEnabled`), `list` (`VSC.List`), and `help` (`getVSCMessageHelp`) are Tier 1; `accept` (`<acceptionReason>`) and `decline` are Tier 3 gated by `confirm: true`. |

---

## 2b. Knowledge Base & Static Auditor Suite (4 Tools)

| Tool Name | Parameters (`schemars` 1:1) | Purpose |
|---|---|---|
| `ln_fn_search` | `query`, `cloud_only`, `limit` | **Zero-Copy API Search**: Searches 2,266 Infor LN bshell functions with Cloud Trust flags. |
| `ln_doc_search` | `query`, `skill` (`progguide`, `studio`, `all`), `dir`, `group`, `limit` | **Full KB Search**: Searches Programmer's Guide, Extensions, OData, BII/BOD, Public Interfaces, AFS, Dev Tools, and Studio manuals. |
| `ln_doc_read` | `path`, `start_line`, `end_line` | **KB Page Reader**: Reads a full documentation page or line range from `./knowledge` or `~/.ln_studio/kb/ln-kb.db`. |
| `ln_audit_4gl` | `path`, `mode` (`auto`, `general`, `dal2`, `uedll`), `cloud`, `rule`, `strict`, `dd_cache`, `dd_dir` | **Static 4GL Linter**: Executes the 38-rule offline 4GL/DAL2/Extension/Cloud static auditor. |

---

## 3. Client Registration (`mcp-setup`) & Envelope Contract

```bash
skill-ln mcp-setup --client claude --apply       # or cursor | antigravity | gemini | generic
```

All MCP responses return a uniform JSON envelope (`status`: `"success"` | `"error"`, `action`, `result`, `message`).
