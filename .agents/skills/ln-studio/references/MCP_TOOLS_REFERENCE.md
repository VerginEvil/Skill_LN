# Infor LN Studio MCP Tools Reference (`skill-ln mcp-stdio`)

Reference catalog for the native Rust Stdio Model Context Protocol (MCP) server (`skill-ln mcp-stdio`, 34 total tools: 4 consolidated high-efficiency + 26 detailed backward-compatible + 4 offline KB & 4GL auditor tools). All 34 tool `inputSchema` definitions are generated directly from typed Rust `schemars` structs and verified bidirectionally against this catalog via `skill-ln export-mcp-schema`.

---

## 1. Consolidated High-Efficiency Suite (4 Tools)

Designed for low-context token consumption while providing full project, code intelligence, diff, and compile capabilities:

| Tool Name | Supported Actions / Parameters | Guardrail & Description |
|---|---|---|
| `ln_project_activity` | `action`: `project_info`, `list_activities`, `new_activity`, `open_activity`, `clean_activity`, `move_components`, `clean_components`<br>Parameters: `project`, `task`, `description`, `activity`, `components`, `workspace` | Remote project and activity lifecycle management with Single-XML TDE Layout bootstrapping. |
| `ln_code_intelligence`| `action`: `search_server`, `call_hierarchy`, `open_declaration`, `compile_source`, `related_components`, `generate_report_server`<br>Parameters: `pattern`, `package_code`, `source_file`, `function_name`, `comp_type`, `comp_code`, `report_name`, `table_name` | Remote code intelligence via `FglStudio` (search, callers/callees, jump to definition, report generation wizard). |
| `ln_version_diff` | `action`: `list_revisions`, `get_revision`, `diff_component`<br>Parameters: `comp_type`, `comp_name`, `version_id`, `rev_number`, `activity` | Server revision history and structural XML + 4GL script diff against committed server versions. |
| `ln_adhoc_compile` | Parameters: `package_code`, `source_code`, `flags`, `activity`, `project`, `workspace` | Ad-hoc server compilation via `FglStudio.compileSource` (`Bde` mode) without requiring check-out or commit. |

---

## 2. Detailed Backward-Compatible Suite (26 Tools)

Legacy granular tools supported across all MCP clients:

| Tool Name | Parameters | Safety Guardrail & Purpose |
|---|---|---|
| `ln_list_environments` | `workspace_root` (optional) | **Read-only**: Lists workspaces, cloud configurations, active dev/runtime endpoints. |
| `ln_login` | `workspace`, `ionapi_file`, `check_only`, `register_protocol_only`, `no_browser`, `wait_seconds`, `code`, `redirect_url`, `exchange_pending`, `access_token`, `refresh_token`, `expires_in`, `mock` | **Production**: Multi-channel SSO login, direct token handoff, two-step `oob://` capture/exchange, and HKCU protocol registration. |
| `ln_connect` | `ionapi_file`, `workspace`, `mock` | **Idempotent**: Imports `.ionapi` credentials, sets up `cloudenv.prefs` & `connectivity.prefs`. |
| `ln_explore_projects` | `application`, `workspace` | **Read-only**: Browses remote Applications and Software Projects via JCA. |
| `ln_explore_activities`| `project`, `workspace` | **Read-only**: Lists remote Activities under a Software Project. |
| `ln_explore_components`| `type`, `filter`, `project`, `activity`, `workspace` | **Read-only**: Browses server components across all 12 types with wildcard filters. |
| `ln_create_activity` | `project`, `activity_id`, `description`, `assigned_to`, `workspace`, `bootstrap_local` | **Production**: Creates remote Activity and bootstraps local `.project`, `.admin`, `.settings`. |
| `ln_clean_activity` | `project`, `activity_id`, `workspace` | **Recovery**: Recovers stuck workarea lock on LN Server. |
| `ln_get_component` | `type`, `name`, `activity`, `inspect_only`, `reference_only`, `project`, `workspace` | **Read-only**: Fetches component from server (in-memory, read-only download, or `.reference/`). |
| `ln_sync_reference` | `type`, `name`, `workspace_dir`, `dd_cache_path`, `project`, `workspace`, `with_domains` | **Read-only**: Syncs read-only reference components (supports comma-separated `name`; `with_domains` auto-syncs table column domains) into `.reference/` and indexes DD cache. |
| `ln_checkout_component`| `type`, `name`, `activity`, `project`, `workspace`, `comment` | **ADR 0006 Guardrail**: Checks out component on server. Strictly rejects `tx*` extensions. |
| `ln_uncheckout_component`| `type`, `name`, `activity`, `project`, `workspace` | **Safe Revert**: Reverts component check-out on server and restores read-only copy. |
| `ln_put_component` | `type`, `name`, `activity`, `project`, `workspace` | **Safe Upload**: Uploads modified XML to server workarea (`DR_*.Put`) preserving `CheckedOut` state. |
| `ln_compile_component` | `type`, `name`, `activity`, `project`, `workspace`, `is_checked_out` | **Safe Compile**: Compiles component on LN server without checking in. |
| `ln_save_component` | `type`, `name`, `activity`, `project`, `workspace`, `source_file`, `source_code`, `auto_checkout`, `strict`, `vsc`, `audit`, `online_precheck`, `no_dependents`, `force` | **Eclipse Ctrl+S Save-Build**: Multi-activity drift check -> Inject -> Pre-Validate -> `Put` -> `Compile` (5 compilable types) -> `<editorSaveBatchNr>`, `.admin`, lock-safe `.markers`, `.rptdsrc`, `.fnc` dependents -> Optional `VSC` (`force` overrides drift). Hard-blocks `tx*` extensions. |
| `ln_checkin_component` | `type`, `name`, `activity`, `project`, `workspace`, `comment` | **Safe Check-In**: Puts component to server and checks in for LN UI Cloud testing. |
| `ln_checkout_activity` | `activity`, `project`, `workspace` | **Bulk SCM**: Checks out all components within an activity. |
| `ln_checkin_activity` | `activity`, `project`, `workspace`, `comment` | **Bulk SCM**: Checks in all components within an activity. |
| `ln_create_component` | `type`, `code`, `description`, `activity`, `project`, `spec`, `dry_run` | **Generation**: Generates any of the 12 Single-XML TDE components (`table`..`businessobject`) and registers in `.admin`. |
| `ln_clone_component` | `source_type`, `source_name`, `target_name`, `activity`, `target_desc`, `project`, `workspace` | **Renaming**: Clones standard/custom component into renamed custom activity component. |
| `ln_validate_activity` | `activity`, `workspace`, `strict`, `fix`, `auto_fix`, `online`, `filter`, `files` | **Read-only / Safe Fix**: 4-layer activity validation (`.admin`, XML, cross-refs, 4GL; `--online` probes labels, domains & `isCreated` components). |
| `ln_deploy_test` | `type`, `name`, `activity`, `mode`, `dry_run`, `no_checkin`, `project`, `workspace`, `comment` | **Cloud Testing**: Composite pipeline: Put -> Compile -> CRDD -> CreateTables -> VSC -> CheckIn (skipped if `no_checkin`). |
| `ln_prepare_end_activity`| `activity`, `project`, `workspace`, `skip_vsc` | **ADR 0007 Human Gate**: Pre-commit verification gate (`ValidateDevelopmentActivity` + `VSC.executeVSC`) before handing delivery off to engineer. |
| `ln_sync_activity` | `activity`, `project`, `workspace` | **VRC Sync**: Refreshes server-committed components (Read-Only + compact XML + `.admin` transition) preserving local Dirty/CheckedOut edits. |
| `ln_end_activity` | `activity`, `project` | **Hard-blocked Pre-Commit Gate**: Raises `PreCommitBoundaryError` (human final delivery only). |
| `ln_vsc` | `action` (`check`, `list`, `help`, `accept`, `decline`), `type`, `name`, `message_id`, `warning_id`, `reason`, `confirm`, `activity`, `project`, `workspace` | **Tier 1 / Tier 3 VSC Lifecycle**: `check`/`list`/`help` (Tier 1 read-only) and `accept` (`<acceptionReason>`) / `decline` (Tier 3 gated by `confirm: true`). |

---

## 2b. Knowledge Base & Static Auditor Suite (4 Tools)

Offline tools serving `erp-ln-progguide` Tier 2 lookups and 4GL verification (resolving KB via `--kb-path`, `SKILL_LN_KB_PATH`, `./knowledge`, or `~/.ln_studio/kb/ln-kb.db`):

| Tool Name | Parameters | Purpose |
|---|---|---|
| `ln_fn_search` | `query`, `cloud_only`, `limit` | **Zero-Copy API Search**: Searches 2,266 Infor LN bshell functions with Cloud Trust flags. |
| `ln_doc_search` | `query`, `skill`, `dir`, `group`, `limit` | **Full KB Search**: Searches Programmer's Guide, Extensions, OData, BII/BOD, Public Interfaces, AFS, Dev Tools, and Studio manuals. |
| `ln_doc_read` | `path`, `start_line`, `end_line` | **KB Page Reader**: Reads a full documentation page or line range from `./knowledge` or `ln-kb.db`. |
| `ln_audit_4gl` | `path`, `mode`, `cloud`, `rule`, `strict`, `dd_cache`, `dd_dir` | **Static 4GL Linter**: Executes the 38-rule offline 4GL/DAL2/Extension/Cloud static auditor. |

---

## 3. Client Registration Guide (`mcp-setup`)

```bash
# Register in Claude Desktop configuration (~/AppData/Roaming/Claude/claude_desktop_config.json)
skill-ln mcp-setup --client claude --apply

# Register in Cursor configuration (.cursor/mcp.json)
skill-ln mcp-setup --client cursor --apply

# Register in Antigravity configuration
skill-ln mcp-setup --client antigravity --apply

# Output generic JSON configuration to stdout
skill-ln mcp-setup --client generic --dry-run
```

---

## 4. MCP Standard Envelope Contract

All MCP tool responses return a uniform dictionary structure:
```json
{
  "status": "success",
  "action": "checkout_component",
  "result": {
    "component": "whwmd4100m000",
    "type": "session",
    "activity": "dev_user_001 [EXT01]"
  },
  "message": "Component checked out successfully."
}
```
In case of error, `status` is `"error"` and `message` contains the human-readable diagnostic.
