# Infor LN Studio CLI Reference (`skill-ln`)

Comprehensive catalog of subcommands provided by the native Rust `skill-ln` binary (`skill-ln.exe`), organized by development lifecycle stage, along with high-frequency command recipes.

---

## 1. Subcommands by Lifecycle Stage

### 1.1 Environment, Authentication & Daemon Transport
Global options across all subcommands: `--workspace <ws_name_or_path>`, `--kb-path <ln-kb.db|knowledge>`, `--fallback-mode <strict|off>`, and `--no-daemon` (opt out of auto-managed `ln-daemon` routing and force Direct HTTP; or set `LN_NO_DAEMON=1`).

| Command | Options / Arguments | Description |
|---|---|---|
| `environments` | `[--workspace-root <path>]` | List configured cloud environments and connection endpoints |
| `login` | `[--ionapi <path>] [--env-name\|--env <name>] [--status\|--check-only] [--no-browser] [--wait [secs]] [--exchange-pending] [--code <c>\|--redirect-url <uri>] [--access-token <jwt>] [--refresh-token <t>] [--expires-in <secs>] [--token-stdin] [--json] [--register-protocol]` | 3-channel OAuth2 auth: (1) cached/refresh/`saak`+`sask`, (2) state-isolated `oob://` SSO, (3) direct JWT handoff (`--access-token`, `--token-stdin`, or `LN_ACCESS_TOKEN`) with JWT `exp` decoding and daemon hot-swap |
| `connect` | `--ionapi <path> [--manual-auth]` | Import `.ionapi` credentials (persisting `saak`/`sask`/`ru` locally), sync `cloudenv.prefs` & lock-safe `connectivity.prefs`, and verify JCA `ping` when credentials exist |
| `daemon` | `[--start] [--foreground] [--status\|--stop\|--restart] [--token <t>] [--idle-timeout <secs>]` | Manage persistent background Single-Leader JCA daemon (auto-spawned on CLI remote calls unless `--no-daemon` / `LN_NO_DAEMON=1`) |

### 1.2 Project & Activity Management
| Command | Options / Arguments | Description |
|---|---|---|
| `workspace` | `[--list] [--activities]` | List workspaces and discover activity folders |
| `project` | `[--app <code>] [--project <p>]` | Browse remote applications and software projects |
| `project-info` | `--project <p>` | Inspect software project metadata and VRC configuration |
| `activity` | `--project <p> [--activity <a>]` | Browse activities under a software project |
| `new-activity` | `--project <p> --task <t> [--desc <d>] [--user <u>]` | Create new activity on LN server and bootstrap local workspace |
| `open-activity` | `--project <p> --task <t> [--no-sync-modified]` | Open and bootstrap an existing activity locally (marking writable modified items `isCheckedOut=true` in `.admin`) |
| `clean-activity` | `--project <p> --task <act>` | Clean stuck workarea lock on LN server |
| `move-components` | `--source-activity <a> --target-task <ta> --components <t:n,...>` | Move components between development activities |
| `clean-components` | `--activity <a> --components <t:n,...>` | Release locks and remove components from activity |

### 1.3 Explorer, Remote Fetch & SCM
| Command | Options / Arguments | Description |
|---|---|---|
| `explorer` | `--type <t> [--filter <pattern>] [--project <p>]` | Browse components across all 12 types (plus `chart`) with wildcard filters |
| `sync-reference` | `--type <t> --name <pattern_or_csv> [--workspace-dir <p>] [--dd-cache <p>] [--with-domains]` | Sync read-only reference components (`--name` accepts CSV e.g. `tcprbt,tcalbt,whhust`; `--with-domains` auto-syncs table column domains) into `.reference/` and batch-index `.ln_dd_cache.json` |
| `get-component` | `--type <t> --name <n> [--inspect] [--with-cdf] [--with-ext] [--export-script <path>] [--activity <a>] [--project <p>] [--json]` | Fetch component from server (`--inspect` emits structured metadata across all 12 types; `--with-cdf` calls `FglStudio.GetCDFFields` on tables; `--with-ext` calls `GetExtFormFields` + `GetExtCustomFormCommands` on sessions) |
| `clone-component` | `--source-type <t> --source-name <sn> --target-name <tn> --activity <a> [--target-desc <d>]` | Clone standard or custom component into renamed custom activity component |
| `checkout-component` | `--type <t> --name <n> --activity <a> [--project <p>] [--comment <c>]` | Check out component on server via `<project>_dev` and download editable Single-XML (rejects `tx*`) |
| `uncheckout-component` | `--type <t> --name <n> --activity <a> [--project <p>]` | Revert component check-out on server and restore read-only copy |
| `put-component` (`put`) | `[--type <t> --name <n>] [--all-created] [--all-dirty] [--activity <a>] [--project <p>] [--comment <c>] [--json]` | Upload modified component(s) via `<project>_dev` preserving `CheckedOut` state; auto-runs `DR_Create -> CheckOut -> Put` for `isCreated` / server-missing items, syncs `<cmSaveBatchNr>` on `.ses`/`.tbl`, and orders `--all-created`/`--all-dirty` (`label -> domain -> table -> ... -> session -> menu`) |
| `compile-component` (`compile`) | `--type <t> --name <n> [--activity <a>] [--project <p>] [--is-checked-out <bool>] [--json]` | Trigger server compile for a single component without checking in |
| `save-component` (`save`) | `--type <t> --name <n> [--activity <a>] [--project <p>] [--source-file <f>] [--auto-checkout] [--strict] [--vsc] [--audit] [--online-precheck] [--no-cache] [--check-tiv] [--check-permissions] [--no-dependents] [--force] [--json]` | Eclipse `Ctrl+S` save-build parity: Multi-Activity Drift Check -> Inject -> Pre-Validate (allows layout-only `.rpt` with warning) -> `<editorSaveBatchNr>` -> `Put` (`<cmSaveBatchNr>` on `.ses`/`.tbl`) -> `Compile` (5 compilable types) -> `.rptdsrc`/`.fnc` dependents -> lock-safe `.markers` -> Optional `VSC` |
| `checkin-component` | `--type <t> --name <n> --activity <a> [--project <p>] [--comment <c>] [--check-vsc]` | Verify writable/checked-out precondition (+ optional `--check-vsc` gate), attach `<Version><documentation>`, call `DR_*.CheckIn`, write server `<DR_*>` XML back to disk Read-Only, and update `.admin` |
| `checkout-activity` | `--activity <a> [--project <p>]` | Batch check-out all components in an activity ordered by DD dependency |
| `checkin-activity` | `--activity <a> [--project <p>] [--comment <c>] [--check-vsc]` | Batch check-in all modified components in an activity in DD dependency order (+ optional `--check-vsc` gate) |

### 1.4 Code Intelligence, Revision History & Diff
| Command | Options / Arguments | Description |
|---|---|---|
| `compile-source` | `--package <pkg> [--source-file <f>\|--code <code>] [--flags <f>] [--activity <a>] [--project <p>] [--json]` | Ad-hoc server compilation via `FglStudio.compileSource` (`Bde` mode, default `-w`; resolves `-pacc` from base packages — use `save` for custom `tx` Activity VRC components) |
| `search-server` | `--pattern <regex> [--package <pkg>]` | Global server regex search across packages via `FglStudio` |
| `call-hierarchy` | `--source-file <f> --function <fn> [--mode callers\|callees]` | Call hierarchy and where-used analysis |
| `open-declaration` | `--comp <c> --type <t> --function <fn>` | Jump to symbol declaration on server |
| `related-components` | `--package <pkg> [--source-file <f>\|--code <code>]` | Discover script-referenced components (tables, libraries, domains) |
| `revisions` | `--type <t> --name <n> [--version <v>]` | Query server revision history and commit logs |
| `diff-component` | `--type <t> --name <n> --activity <a> [--revision <r>] [--json]` | 4GL script + nested XML structural diff against server revisions (fails explicitly on remote fetch error) |
| `generate-report-server` | `--code <r> --table <tbl> [--paper-width 80\|132] [--report-type 1\|2\|3] [--activity <a>]` | Generate report structure on server via `DR_Report` wizard |

### 1.5 Component Generation & Pipeline
All generation commands support `--push` to validate and push created component(s) in DD dependency order (`DR_Create -> CheckOut -> Put`).

| Command | Options / Arguments | Description |
|---|---|---|
| `table` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate Table, Label & Domain XML from schema |
| `domain` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate Domain XML independently |
| `session` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate Session XML (Maintain, Display, Process, Print, MMT Controller, Satellite) |
| `library` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate Library XML (Standard DLL) |
| `menu` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate Menu XML and Labels |
| `label` | `--code <c> [--description <d>] [--context <1\|2\|3\|10>] [--language <n>] [--height <n>] [--length <n>] [--keyword <k>] --activity <a> [--push]` | Generate Label (`.lbl`) XML with full `<LabelVariant>` facets |
| `message` | `--code <c> [--severity <s >] [--language <n>] [--text <t>] [--description <d>] --activity <a> [--push]` | Generate Message (`.msg`) XML (`<MessageTranslation><description>`) |
| `question` | `--code <c> [--domain <d>] [--severity <s >] [--default-answer <a>] [--language <n>] [--text <t>] [--description <d>] --activity <a> [--push]` | Generate Question (`.qst`/`.que`) XML (`<QuestionTranslation><description>`) |
| `function` | `--code <c> [--description <d>] [--script-file <f>] --activity <a> [--push]` | Generate Include Function (`.fnc`/`.fun`) XML |
| `additional` | `--code <c> [--description <d>] [--keyword1..3 <k>] [--content-file <f>] --activity <a> [--push]` | Generate Additional File (`.add`) XML (`<FileContent><FileString>`) |
| `report` | `--code <c> [--paper-width 80\|132] [--description <d>] [--script-file <f>] --activity <a> [--from-server --table <tbl> [--report-type 1\|2\|3] [--used-index <i>] [--input-fields <csv>]] [--push]` | Generate Report (`.rpt`) XML locally or via server `DR_Report.Generate` (`--from-server`) |
| `component` | `--spec <schema.yaml> [--output-dir <p>] [--dry-run] [--push]` | Generate all components declared in schema in one pass |
| `pipeline` | `--spec <schema.yaml> [--output-dir <p>] [--auto-fix] [--skip-build]` | Full autonomous pipeline (`Gen -> SyncAdmin -> Validate [--fix] -> Put --all-created -> Compile`) |

### 1.6 Extension Modeler Helpers (Guide-and-Paste)
| Command | Options / Arguments | Description |
|---|---|---|
| `new-extension` | `--type <table\|session> --target <comp> [--output <path>]` | Scaffold local extension `.4gl` script with `#context_on` blocks |
| `import-extension` | `--source <xml_or_4gl> [--output <path>]` | Import extension script from Studio 'Get' cache into local file |
| `extension-hooks` | `<ext_4gl> [--list] [--hook <name>] [--copy]` | List hooks or extract a clean stripped `--hook <name>` body (with optional `--copy` to clipboard) for pasting into LN UI |

### 1.7 Validation, VSC, Diagnostics, Build & Pre-Commit SCM
| Command | Options / Arguments | Description |
|---|---|---|
| `check-script` | `<script_or_xml_file> [--strict] [--json]` | Offline static 4GL syntax, block balance, and hook check |
| `validate` | `[<activity_path>] [--filter <glob>] [--files <p>] [--strict] [--fix] [--online] [--no-cache] [--check-tiv] [--check-permissions] [--json]` | 4-layer validation (`.admin`, `tde_schema_0640.json` all-12 structure, cross-ref & unpushed `.lbl`/`.dmn` blocks, `dal2` 4GL audit; `--online` uses batched `FglStudio.GetComponentDetails` + 5m TTL cache) |
| `vsc` | `check \| list [--type <t>] [--name <n>] \| help --message-id <id> \| accept --warning-id <id> --reason <r> --confirm \| decline --warning-id <id> [--reason <r>] --confirm` *(all accept `--activity`, `--project`, `--json`)* | Full Verification of Source Code (VSC) lifecycle (`isVSCEnabled`, `VSC.List`, `getVSCMessageHelp`, Tier-3 confirmation-gated `AcceptWarning` / `DeclineWarning`) |
| `sync-admin` | `--activity "<act>" [--prune]` | Non-destructive `.admin` merge + `.admin.bak` backup (deletes missing entries only with `--prune`) |
| `diagnose` | `--activity "<act>" [--errors-only]` | Decode Eclipse `.markers` (activity folder or workspace `.metadata/.projects/`), or guide if unbuilt |
| `build` | `--activity "<act>" [--ui-bridge]` | Upload dirty standard components (`DR_*.Put` in DD dependency order) then trigger `DR_*.Compile` (`tx*` segregated) |
| `deploy-test` | `--type <t> --name <n> --activity <a> [--mode compile-only\|schema-crdd] [--no-checkin] [--dry-run]` | Push local changes to server Activity VRC (skips `Compile` on metadata types; aborts before `CheckIn` on CRDD/CreateTables/VSC faults; `--no-checkin` preserves `CheckedOut`) |
| `prepare-end-activity` | `--activity <a> [--project <p>] [--skip-vsc] [--json]` | Pre-commit gate: `CMLabel.GetModifiedComponents` -> `DR_Solution.ValidateDevelopmentActivity` (`<DevelopmentEnvironment>_admin`, single `<CMLabel>`, `<ValidationResult>`) -> VSC on modified/created/checked-out components only |
| `sync-activity` | `[--activity <a>] [--project <p>] [--json]` | Post-End-Activity VRC sync: refreshes server-committed components (Read-Only + compact XML + `admin_after_get`) preserving local Dirty/CheckedOut files |
| `end-activity` | `--task <act> --project <p>` | Hard-blocked pre-commit delivery gate (raises error) |
| `inject` | `--source <f.dal> --target <f.tbl> [--force]` | Multi-activity drift check -> Inject 4GL script into Single-XML `<expression>` (`--force` bypasses drift block) |
| `extract` | `--source <f.tbl> --output <f.dal>` | Extract 4GL script from Single-XML `<expression>` |
| `mcp-stdio` | _(no arguments)_ | Run native JSON-RPC 2.0 Stdio MCP server (34 tools, in-process `JcaSessionPool`) |
| `mcp-setup` | `[--client claude\|cursor\|antigravity\|gemini\|generic] [--global] [--config-path <p>] [--apply]` | Safe JSON merge registering `infor-ln-studio` into client MCP config without overwriting other servers |
| `export-mcp-schema` | _(no arguments)_ | Export canonical JSON Schema (`schemars`) manifest for all 34 MCP tools (`{"tool_count": 34, "tools": [...]}`) |
| `verify-studio-build` | `--studio-home <path> [--json]` | Verify Studio Build 0640 plugin JARs vs pure-Rust crate coverage |
| `audit-4gl` | `<file> [--mode auto\|general\|dal2\|uedll] [--cloud] [--rule <id>] [--strict] [--dd-cache <p>] [--dd-dir <dir>] [--json]` | Run offline 4GL/DAL/Extension static code audit (`--strict` also blocks warnings) |
| `report-pers` | `inspect\|validate\|pack\|unpack <target> [--layout <id>] [--active-only] [--rpt <f.rpt>] [--out <p>] [--skip-validate] [--strict] [--json]` | Inspect, validate (`RPD001`–`RPD011`), pack (root-level `.zip`), and unpack LNUI Report Designer bundles |
| `import-dd-txt` | `<dir> [--out .ln_dd_cache.json] [--json]` | Parse `ttadv4420m000` `*.txt` & `*-cdf.txt` reports into `.ln_dd_cache.json` |
| `fn-search` | `<term> [--category <c>] [--cloud-only] [--limit N] [--json]` | Search 2,266 bshell API function index |
| `doc-search` | `<query> [--skill progguide\|studio\|all] [--dir <subpath>] [--group <name>] [--limit N] [--json]` | Full-text search across ERP LN (`erp-ln-progguide`) and LN Studio (`ln-studio`) documentation (`./knowledge` or `ln-kb.db`) |
| `doc-read` | `<path> [--start-line N] [--end-line N] [--json]` | Read a full documentation page or line range from `./knowledge` or `ln-kb.db` |
| `kb-build` | `[--source knowledge] [--out dist/ln-kb.db] [--json]` | Compile `knowledge/` Markdown corpus into a single SQLite FTS5 `ln-kb.db` bundle |
| `kb-sync` | `[--from-file <path>] [--url <url>] [--sha256 <hex>] [--version <tag>] [--out <path>] [--json]` | Download (with SHA256 verification) or offline-copy `ln-kb.db` into `~/.ln_studio/kb/ln-kb.db` |
| `skill-install` | `--agent <antigravity\|claude\|cursor\|gemini\|standard> [--global] [--target-dir <p>] [--keep-legacy] [--json]` | Extract embedded lightweight skills offline and migrate legacy `ln_studio_skill` directories |
| `doctor` | `[--json]` | Inspect `PATH`, binary vs `ln-kb.db` version sync, MCP client configs, and agent skill status |

---

## 2. High-Frequency Practical Recipes

### 2.1 3-Channel OAuth2 Auth & Direct Token Handoff
```bash
# 1. Check status & auto-refresh silently (refresh_token, saak/sask, or pending OOB)
skill-ln login --workspace <ENV_WORKSPACE> --status --json

# 2a. Interactive or two-step OOB SSO (state-isolated per workspace)
skill-ln login --workspace <ENV_WORKSPACE> --wait
skill-ln login --workspace <ENV_WORKSPACE> --no-browser
skill-ln login --workspace <ENV_WORKSPACE> --redirect-url "oob://localhost/lnstudio?code=...&state=..."

# 2b. Direct user JWT handoff (decodes JWT exp & hot-swaps active ln-daemon)
skill-ln login --workspace <ENV_WORKSPACE> --access-token "<jwt>"
# Or via stdin / env: echo "<jwt>" | skill-ln login --workspace <ENV_WORKSPACE> --token-stdin

# 3. Import .ionapi (preserves saak/sask/ru) and sync lock-safe preferences
skill-ln connect --workspace <ENV_WORKSPACE> --ionapi <path_to_file.ionapi>
```

### 2.2 Deep Server Inspection (12 Types + CDF & Extension Modeler)
```bash
# Table inspection with Customer Defined Fields (FglStudio.GetCDFFields)
skill-ln get-component --type table --name tcibd001 --inspect --with-cdf --json

# Session inspection with Extension Modeler fields & custom form commands
skill-ln get-component --type session --name whinh3120m000 --inspect --with-ext --json
```

### 2.3 Persistent JCA Daemon Control & Direct Opt-Out
```bash
skill-ln daemon --start
skill-ln daemon --status
skill-ln daemon --restart
skill-ln daemon --stop
# Opt out of daemon pooling for a single command:
skill-ln --no-daemon explorer --type table --filter tx*
```

### 2.4 Authoring, `--push`, `pipeline`, Online Validation & VSC
```bash
# Generate schema components and push in dependency order, or run full end-to-end pipeline
skill-ln component --spec schema.yaml --output-dir "<act_dir>" --push
skill-ln pipeline --spec schema.yaml --output-dir "<act_dir>" --auto-fix

# Server-wizard report creation + immediate push
skill-ln report --code txcmg04010100 --from-server --table txcmg011 --paper-width 132 --activity "<act_dir>" --push

# Targeted online validation (batched GetComponentDetails + 5m TTL cache, TIV & permission checks)
skill-ln validate "<act_dir>" --online --check-tiv --check-permissions --strict

# VSC lifecycle: Tier 1 inspect -> Tier 3 confirmation-gated AcceptWarning -> Check-In
skill-ln vsc check --activity "<act_dir>"
skill-ln vsc list --type session --name txcmg0110m100 --activity "<act_dir>"
skill-ln vsc help --message-id VSC0001 --activity "<act_dir>"
skill-ln vsc accept --warning-id W123 --reason "Intentional DAL2 override" --confirm --activity "<act_dir>"
```

### 2.5 LNUI Report Designer (`.zip`/XML) Inspect, Validate & Root-Pack
```bash
skill-ln report-pers inspect ./Reports/txrep040111001 --active-only
skill-ln report-pers validate ./Reports/txrep040111001 --rpt ./tx/report/rep/txrep040111001.rpt
skill-ln report-pers pack ./Reports/txrep040111001
```
