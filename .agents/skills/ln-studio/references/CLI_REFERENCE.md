# Infor LN Studio CLI Reference (`skill-ln`)

Comprehensive catalog of subcommands provided by the native Rust `skill-ln` binary (`skill-ln.exe`), organized by development lifecycle stage, along with common high-frequency command recipes.

---

## 1. Subcommands by Lifecycle Stage

### 1.1 Environment & Authentication
Global options across all subcommands: `--workspace <ws_name_or_path>`, `--kb-path <ln-kb.db|knowledge>`, and `--fallback-mode <strict|off>` (accepted before or after subcommand).

| Command | Options / Arguments | Description |
|---|---|---|
| `environments` | `[--workspace-root <path>]` | List configured cloud environments and connection endpoints |
| `login` | `[--ionapi <path>] [--status\|--check-only] [--no-browser] [--wait [secs]] [--exchange-pending] [--code <c>\|--redirect-url <uri>] [--json] [--register-protocol]` | Multi-channel OAuth2 SSO login, pending OOB auto-exchange, and HKCU `oob://` registration |
| `connect` | `--ionapi <path> [--manual-auth]` | Import `.ionapi` credentials and synchronize Eclipse preferences |
| `daemon` | `[--status\|--stop\|--restart\|--token <t>]` | Manage persistent background JCA JVM daemon |

### 1.2 Project & Activity Management
| Command | Options / Arguments | Description |
|---|---|---|
| `workspace` | `--list \| --activities` | List workspaces and discover activity folders |
| `project` | `[--app <code>] [--project <p>]` | Browse remote applications and software projects |
| `project-info`| `--project <p>` | Inspect software project metadata and VRC configuration |
| `new-activity` | `--project <p> --task <t> [--desc <d>] [--user <u>]` | Create new activity on LN server and bootstrap local workspace |
| `open-activity`| `--project <p> --task <t> [--no-sync-modified]` | Open and bootstrap an existing activity locally |
| `clean-activity`| `--project <p> --task <act>` | Clean stuck workarea lock on LN server |
| `move-components`| `--source-activity <a> --target-task <ta> --components <t:n,...>` | Move components between development activities |
| `clean-components`| `--activity <a> --components <t:n,...>` | Release locks and remove components from activity |

### 1.3 Explorer, Remote Fetch & SCM
| Command | Options / Arguments | Description |
|---|---|---|
| `explorer` | `--type <t> [--filter <pattern>]` | Browse components across all 12 types with wildcard filters |
| `sync-reference`| `--type <table\|domain\|session\|extension> --name <pattern_or_csv> [--with-domains]` | Sync read-only reference components (supports comma-separated `--name`, e.g. `tcprbt,tcalbt,whhust`; `--with-domains` auto-syncs table column domains) into `.reference/` and update DD cache |
| `get-component`| `--type <t> --name <n> [--inspect] [--export-script <path>] [--activity <a>]` | Fetch component from server (inspect, read-only download, or script export) |
| `clone-component`| `--source-type <t> --source-name <sn> --target-name <tn> --activity <a>` | Clone standard or custom component into renamed custom activity component |
| `checkout-component`| `--type <t> --name <n> --activity <a>` | Check out component on server and download editable Single-XML (rejects `tx*`) |
| `uncheckout-component`| `--type <t> --name <n> --activity <a>` | Revert component check-out on server and restore read-only copy |
| `put-component` (`put`)| `[--type <t> --name <n>] [--all-created] [--all-dirty] [--activity <a>] [--json]` | Upload modified component(s) to server Activity workarea preserving `CheckedOut` state; `--all-created`/`--all-dirty` auto-orders `label -> domain -> table -> library/function -> ... -> report -> session -> menu` |
| `compile-component` (`compile`)| `--type <t> --name <n> [--activity <a>] [--is-checked-out] [--json]` | Trigger server compile for a single component without checking in |
| `save-component` (`save`)| `--type <t> --name <n> [--activity <a>] [--project <p>] [--source-file <f>] [--auto-checkout] [--strict] [--vsc] [--audit] [--online-precheck] [--no-dependents] [--force] [--json]` | Eclipse `Ctrl+S` save-build parity: Multi-Activity Drift Check -> Inject -> Pre-Validate -> `<editorSaveBatchNr>` -> `Put` -> `Compile` (5 compilable types) -> `.rptdsrc`/`.fnc` dependents -> lock-safe `.markers` -> Optional `VSC` |
| `checkin-component`| `--type <t> --name <n> --activity <a> [--comment <c>]` | Put component to server and check in for LN UI Cloud testing |

### 1.4 Code Intelligence, Revision History & Diff
| Command | Options / Arguments | Description |
|---|---|---|
| `compile-source`| `--package <pkg> [--source-file <f>\|--code <code>] [--flags <f>] [--activity <a>] [--project <p>] [--json]` | Ad-hoc server compilation via `FglStudio.compileSource` (`Bde` mode, default `--flags -w`; resolves `-pacc` from base packages e.g. `tc` — use `save` for custom `tx` Activity VRC components) |
| `search-server` | `--pattern <regex> [--package <pkg>]` | Global server regex search across packages via `FglStudio` |
| `call-hierarchy`| `--source-file <f> --function <fn> [--mode callers\|callees]` | Call hierarchy and where-used analysis |
| `open-declaration`| `--comp <c> --type <t> --function <fn>` | Jump to symbol declaration on server |
| `related-components`| `--package <pkg> [--source-file <f>\|--code <code>]` | Discover script-referenced components (tables, libraries, domains) |
| `revisions` | `--type <t> --name <n> [--version <v>]` | Query server revision history and commit logs |
| `diff-component`| `--type <t> --name <n> --activity <a> [--revision <r>]` | Script and structural XML diff against server revisions |
| `generate-report-server`| `--code <r> --table <tbl> [--paper-width 80\|132] [--report-type 1\|2\|3]` | Generate report structure on server via `DR_Report` wizard |

### 1.5 Component Generation & Pipeline
| Command | Options / Arguments | Description |
|---|---|---|
| `table` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate Table, Label & Domain XML from schema |
| `domain` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate Domain XML independently |
| `session` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate Session XML (Maintain, MMT Controller, Satellite) |
| `library` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate Library XML (Standard DLL) |
| `menu` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate Menu XML and Labels |
| `message` | `--code <c> [--severity 1-3] [--text <t>] --activity <a>` | Generate Message (`.msg`) XML |
| `question` | `--code <c> [--domain <d>] [--text <t>] --activity <a>` | Generate Question (`.qst`/`.que`) XML |
| `function` | `--code <c> [--script-file <f>] --activity <a>` | Generate Include Function (`.fnc`/`.fun`) XML |
| `additional` | `--code <c> [--content-file <f>] --activity <a>` | Generate Additional File (`.add`) XML |
| `report` | `--code <c> [--paper-width 80\|132] --activity <a>` | Generate Report (`.rpt`) XML |
| `component` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run]` | Generate all components declared in schema in one pass |
| `pipeline` | `--spec <schema.yaml> [--output-dir <p>] [--auto-fix] [--skip-build]` | Full autonomous pipeline (Gen -> Sync -> Validate -> Build) |

### 1.6 Extension Modeler Helpers (Guide-and-Paste)
| Command | Options / Arguments | Description |
|---|---|---|
| `new-extension` | `--type <table\|session> --target <comp> [--output <path>]` | Scaffold local extension `.4gl` script with `#context_on` blocks |
| `import-extension`| `--source <xml_or_4gl> [--output <path>]` | Import extension script from Studio 'Get' cache into local file |
| `extension-hooks` | `<ext_4gl> [--list] [--hook <name>] [--copy]` | List hooks or extract a clean stripped `--hook <name>` body (with optional `--copy` to clipboard) for pasting into LN UI |

### 1.7 Validation, Diagnostics, Build & Pre-Commit SCM
| Command | Options / Arguments | Description |
|---|---|---|
| `check-script` | `<script_or_xml_file> [--strict] [--json]` | Offline static 4GL syntax, block balance, and hook check |
| `validate` | `[<activity_path>] [--filter <glob>] [--files <p>] [--strict] [--fix] [--online] [--json]` | 4-layer activity validation (`.admin`, XML single-line, `<LabelVariant>`/`totalDigits`, cross-ref & unpushed `.lbl`/`.dmn` blocks, `.ses` UI/parity, 4GL; `--fix` compacts XML & syncs `.admin` without fabricating offline `.lbl` stubs) |
| `sync-admin` | `--activity "<act>" [--prune]` | Non-destructive `.admin` merge + `.admin.bak` backup (deletes missing entries only with `--prune`) |
| `diagnose` | `--activity "<act>" [--errors-only]` | Decode Eclipse `.markers` (activity folder or workspace `.metadata/.projects/`), or guide if unbuilt |
| `build` | `--activity "<act>" [--ui-bridge]` | Upload dirty standard components (`DR_*.Put` in dependency order) then trigger `DR_*.Compile` (`tx*` segregated) + `prepare-end-activity` |
| `deploy-test` | `--type <t> --name <n> --activity <a> [--mode compile-only\|schema-crdd] [--no-checkin] [--dry-run]` | Push local component changes to server Activity VRC (`--no-checkin` preserves `CheckedOut`) |
| `prepare-end-activity`| `--activity <a> [--project <p>] [--skip-vsc] [--json]` | Pre-commit verification gate (`ValidateDevelopmentActivity` + `VSC.executeVSC`) before human handoff |
| `sync-activity` | `[--activity <a>] [--project <p>] [--workspace <w>] [--json]` | Post-End-Activity VRC sync: refreshes server-committed components (Read-Only + compact XML + `admin_after_get`) preserving local Dirty/CheckedOut files |
| `end-activity` | `--task <act> --project <p>` | Hard-blocked pre-commit delivery gate (raises error) |
| `inject` | `--source <f.dal> --target <f.tbl> [--force]` | Multi-activity drift check -> Inject 4GL script into Single-XML `<expression>` (`--force` bypasses drift block) |
| `extract` | `--source <f.tbl> --output <f.dal>` | Extract 4GL script from Single-XML `<expression>` |
| `mcp-stdio` | _(no arguments)_ | Run native JSON-RPC 2.0 Stdio MCP server (33 tools) |
| `mcp-setup` | `[--client claude\|cursor\|antigravity\|gemini\|generic] [--global] [--config-path <p>] [--apply]` | Safe JSON merge registering `infor-ln-studio` into client MCP config without overwriting other servers |
| `export-mcp-schema` | _(no arguments)_ | Export canonical JSON Schema (`schemars`) manifest for all 33 MCP tools (`{"tool_count": 33, "tools": [...]}`) |
| `verify-studio-build` | `--studio-home <path>` | Verify Studio Build 0640 plugin JARs vs pure-Rust crate coverage |
| `audit-4gl` | `<file> [--mode auto\|general\|dal2\|uedll] [--cloud] [--strict] [--dd-cache <p>] [--dd-dir <dir>] [--json]` | Run offline 4GL/DAL/Extension static code audit (`--strict` also blocks warnings) |
| `report-pers` | `inspect\|validate\|pack\|unpack <target> [--layout <id>] [--active-only] [--rpt <f.rpt>] [--out <p>] [--skip-validate] [--strict] [--json]` | Inspect, validate (`RPD001`–`RPD011`), pack (root-level `.zip`), and unpack LNUI Report Designer bundles |
| `import-dd-txt` | `<dir> [--out .ln_dd_cache.json] [--json]` | Parse `ttadv4420m000` `*.txt` & `*-cdf.txt` reports into `.ln_dd_cache.json` |
| `fn-search` | `<term> [--cloud-only] [--limit N] [--json]` | Search bshell API function index |
| `doc-search` | `<query> [--skill progguide\|studio\|all] [--dir <subpath>] [--group <name>] [--limit N] [--json]` | Full-text search across ERP LN (`erp-ln-progguide`) and LN Studio (`ln-studio`) documentation (`./knowledge` or `ln-kb.db`) |
| `doc-read` | `<path> [--start-line N] [--end-line N] [--json]` | Read a full documentation page or line range from `./knowledge` or `ln-kb.db` |
| `kb-build` | `[--source knowledge] [--out dist/ln-kb.db] [--json]` | Compile `knowledge/` Markdown corpus into a single SQLite FTS5 `ln-kb.db` bundle |
| `kb-sync` | `[--from-file <path>] [--url <url>] [--sha256 <hex>] [--version <tag>] [--out <path>] [--json]` | Download (with SHA256 verification) or offline-copy `ln-kb.db` into `~/.ln_studio/kb/ln-kb.db` |
| `skill-install` | `--agent <antigravity\|claude\|cursor\|gemini\|standard> [--global] [--target-dir <p>] [--keep-legacy] [--json]` | Extract embedded lightweight skills offline and migrate legacy `ln_studio_skill` directories |
| `doctor` | `[--json]` | Inspect `PATH`, binary vs `ln-kb.db` version sync, MCP client configs, and agent skill status |

---

## 2. High-Frequency Practical Recipes

### 2.1 OAuth2 SSO Login, Silent Refresh & Credential Discovery
```bash
# 1. Check token status & auto-refresh silently (also caches LN_STUDIO_HOME in ~/.ln_studio/studio_home.txt)
skill-ln login --workspace <ENV_WORKSPACE> --status
skill-ln login --workspace <ENV_WORKSPACE> --status --json

# 2a. Interactive SSO login (opens browser & waits up to 180s for oob:// callback)
skill-ln login --workspace <ENV_WORKSPACE> --wait

# 2b. Two-step headless/agent SSO login (surface real auth URL -> exchange redirect URL/code)
skill-ln login --workspace <ENV_WORKSPACE> --no-browser
skill-ln login --workspace <ENV_WORKSPACE> --redirect-url "oob://localhost/lnstudio?code=..."
# Or: skill-ln login --workspace <ENV_WORKSPACE> --code "<auth_code>"
# Or: skill-ln login --workspace <ENV_WORKSPACE> --exchange-pending

# 3. If .ionapi / cloudenv.prefs cannot be found outside the repo, pass --ionapi once or run connect:
skill-ln connect --workspace <ENV_WORKSPACE> --ionapi <path_to_file.ionapi>
```

### 2.2 Fetch Extension Component & Export 4GL Script
```bash
# By session code (maps to txesssli2620m0.lib and exports scripts/cisli2620m000.cln)
skill-ln get-component --type extension --name cisli2620m000 --export-script ./scripts

# By table code (maps to txestcisli220.lib and exports scripts/cisli220.cln)
skill-ln get-component --type extension --name cisli220 --export-script ./scripts
```

### 2.3 Persistent JCA Daemon Control
```bash
skill-ln daemon --status
skill-ln daemon --restart
skill-ln daemon --stop
```

### 2.4 Activity Validation & Post-End-Activity VRC Sync
```bash
# Validates .admin, Single-Line TDE XML, LabelVariant/Domain facets, cross-refs, and 4GL; --fix compacts XML & syncs .admin (does not fabricate offline .lbl stubs)
skill-ln validate "C:\workspace\<ENV_WORKSPACE>\dev_act [EXT01]" --fix

# Refresh server-committed components after partial/full End Activity without overwriting local Dirty/CheckedOut edits
skill-ln sync-activity --activity "C:\workspace\<ENV_WORKSPACE>\dev_act [EXT01]"
```

### 2.5 LNUI Report Designer (`.zip`/XML) Inspect, Validate & Root-Pack
```bash
# Inspect active layouts and sort fields, validate with DR_Report sort parity, then pack root-level .zip
skill-ln report-pers inspect ./Reports/txrep040111001 --active-only
skill-ln report-pers validate ./Reports/txrep040111001 --rpt ./tx/report/rep/txrep040111001.rpt
skill-ln report-pers pack ./Reports/txrep040111001
```
