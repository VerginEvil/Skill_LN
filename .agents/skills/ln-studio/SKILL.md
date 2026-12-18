---
name: ln-studio
description: Infor LN Studio automation (`skill-ln` CLI/MCP) and LNUI Report Designer personalization (`.zip`/XML inspect, validate, pack). Use for workspaces, activities, JCA SCM, Single-Line TDE XML, save, validate, VSC, deploy-test, VRC sync, or `tx*` Extension packaging. Route 4GL/DAL rules and bshell APIs to `erp-ln-progguide`.
---

# Infor LN Studio Assistant Skill

Headless automation engine for Infor LN Studio (Eclipse RCP 10.8 Build 0640, Activity-Based Cloud SCM) via the native `skill-ln` CLI (global `--workspace`, `--no-daemon`) and Stdio MCP server (34 tools). Both `mcp-stdio` (in-process `JcaSessionPool`) and CLI (`ln-daemon` auto-spawn, opt-out `--no-daemon` / `LN_NO_DAEMON=1`) pool live JCA sessions per workspace with reactive `401` token refresh.

## Decision Tree

- **3-Channel OAuth2 Auth**: Run `skill-ln login --workspace <ws> --status` (or `ln_login(check_only=true)`) first; silently refreshes via `refresh_token`, Service Account (`saak`/`sask` persisted on `connect`), or pending OOB code. If unauthenticated: (1) OOB SSO (`login --wait` or `--no-browser` -> `--redirect-url` / `--code` / `--exchange-pending`), or (2) direct token handoff (`login --access-token <jwt> [--refresh-token <t>] [--expires-in <s>]` or `--token-stdin` / `LN_ACCESS_TOKEN`), hot-swapping active daemon/MCP sessions. If `.ionapi` is missing, prompt for `LN_STUDIO_HOME` or `connect --ionapi <path>`.
- **Explore & Deep Inspect (12 types)**: `explorer --type <t> --filter <pat>` and `get-component --type <t> --name <n> --inspect [--with-cdf] [--with-ext]` (`FglStudio.GetCDFFields` for tables, `GetExtFormFields` + `GetExtCustomFormCommands` for sessions). Cache references via `sync-reference --type <table> --name <n> --with-domains`.
- **Edit & Save (`Ctrl+S` keeping `CheckedOut`)**: `save-component` (`save`) `--type <t> --name <n> --activity <a> [--source-file <f>] [--auto-checkout] [--strict] [--audit] [--online-precheck [--no-cache] [--check-tiv] [--check-permissions]] [--vsc] [--force]`. Syncs `<editorSaveBatchNr>`, `<cmSaveBatchNr>` on `.ses`/`.tbl`, `.rptdsrc`, `.fnc` dependents, and lock-safe `.markers`; allows layout-only `.rpt` saves with a warning.
- **New Component(s), `--push` & `pipeline`**: Run `component --spec schema.yaml` (or `table`/`domain`/`session`/`report --from-server`/`label`/...) with `--push` (or `ln_create_component(push=true)`) to validate and run dependency-ordered `DR_Create -> CheckOut -> Put`. Use `put-component --all-created|--all-dirty` for batch uploads, or `pipeline --spec schema.yaml [--auto-fix]` for end-to-end `Gen -> SyncAdmin -> Validate -> Put -> Compile`.
- **`Server-Backed Label/Domain Gate` (Hard Stop)**: Before creating `.lbl`/`.dmn` or editing Domain/Enum `<description>`, verify `login --status` and push via `--push` / `put-component`. If offline/expired, **STOP** — never fabricate offline `.lbl`/`.dmn` stubs.
- **VSC Lifecycle & Check-In**: Inspect warnings with `vsc check` / `vsc list` / `vsc help --message-id <id>`, resolve Tier-3 warnings only after explicit confirmation via `vsc accept --warning-id <id> --reason "<r>" --confirm` (or `vsc decline --confirm`), then `checkin-component` (writes server `<DR_*>` XML back to disk Read-Only) or `deploy-test [--no-checkin]`.
- **Extension `tx*` (`ess`/`est`/`esb`/`esm`/`esr`)**: `Guide-and-Paste` (local `.4gl` + `audit-4gl` + `extension-hooks`; keep Studio SCM files Read-Only).
- **LNUI Report Designer (`.zip`/XML)**: `report-pers inspect` -> edit active `pers="yes"`/`"new"` XML (UTF-8 LF) -> `report-pers validate [--rpt <f.rpt>]` -> `report-pers pack` (put/compile `.rpt` before LNUI Overwrite import).
- **Post-`End Activity` refresh**: `sync-activity` refreshes committed server VRCs while preserving local `CheckedOut`/`Dirty` edits.

## Tiered Safety Gate

- **Tier 1 — Read-Only / Local** (`login --status`, `daemon --status`, `explorer`, `get-component`, `validate`, `diagnose`, `audit-4gl`, `revisions`, `diff-component`, `import-dd-txt`, `compile-component`, `compile-source`, `vsc check|list|help`): Execute directly. Emit `Pre-Fetch-Auth-Gate` banner before remote calls; surface real OAuth2 URL or direct `--access-token` prompt on auth failure.
- **Tier 2 — Dev/Test Mutating** (`checkout-component`, `save-component`, `put-component`, `build`, `pipeline`, `checkin-component`, `deploy-test --mode compile-only`, `new-activity`, `component`, `inject`, `sync-admin`, `sync-activity`, `prepare-end-activity`): Announce target workspace, activity, and component beforehand; honor multi-activity drift checks (`--force` overrides) and `Read-Only-SCM-Guardrail` on untouched, `.reference/`, and `tx*` files.
- **Tier 3 — High-Risk / Destructive / `PRD` (Stop & Confirm)**: `vsc accept|decline --confirm`, `deploy-test --mode schema-crdd`, `uncheckout-component`, `clean-activity`, `clean-components`, `move-components`, `sync-admin --prune`, or **any write on `PRD`** -> halt and obtain explicit user confirmation before executing.
- **Hard-Blocked (`Pre-Commit-Boundary`)**: `end-activity` (`CloseTask` / `FinalizeActivity`) is unconditionally blocked so human engineers approve final delivery in LN Studio UI.

## Core XML Invariants & Workflow Completion Gates

- **`Single-Line TDE XML`**: All 12 TDE component XMLs begin with `<?xml version="1.0" encoding="UTF-8" standalone="no"?>` with bare `<DR_*>` roots (no synthetic `xmlns`) and zero inter-tag newlines outside `<![CDATA[...]]>`, `<expression>`, `<content>`, and `<documentation>`.
- **`Label Context & Prefix Matrix`**: `<LabelVariant>` uses `<context>` `1` (field), `2` (session/table/index/menu), `3` (enum constant), `10` (FormCommand), `keyword <= 10` uppercase chars, and `length >= char_count(description)`. `.tbl` XML `<Column><descriptionReference>` uses `txtxcmg011.rmkc` (**LN Studio UI input: `txcmg011.rmkc`**); `.ses` `<FormField><fieldLabel>` strips one package prefix (`txcmg011.rmkc`); `tc*` inherited labels, `<FormCommand>`, and `.dmn` enums (`txcmg.rmkc005`) keep full codes.
- **Completion Gates**:
  1. *Auth & Inspection*: `login --status` valid and target objects inspected/synced.
  2. *Generate / Edit / Save*: `save-component`, `put-component --all-created`, or `pipeline` succeeds; `.admin` preserves `<activityFolder>/<relPath>`.
  3. *Validate & VSC*: `validate <act> [--filter <glob>] [--files <paths>] --strict [--fix] [--online [--no-cache] [--check-tiv] [--check-permissions]]` reports **0** Layer 1–4 errors (using batched `FglStudio.GetComponentDetails` + 5m TTL cache) and server compile + `vsc list` pass.
  4. *Handoff & VRC Sync*: `prepare-end-activity` (`<DevelopmentEnvironment>_admin` validation + modified-only VSC) reports ready -> human completes `End Activity` in UI -> `sync-activity` refreshes VRCs.

## Branching Reference Pointers

| Workflow Branch | Authoritative Reference |
|---|---|
| **CLI Options & Recipes** | [CLI Reference Guide](references/CLI_REFERENCE.md) |
| **Stdio MCP Tools** | [MCP Tools Reference](references/MCP_TOOLS_REFERENCE.md) |
| **Multi-Component `schema.yaml` Spec** | [Authoring Schema Guide](references/AUTHORING_SCHEMA_GUIDE.md) |
| **Single-XML TDE Facets (12 types)** | [Component XML Schema](references/COMPONENT_XML_SCHEMA.md) |
| **LNUI Report Designer (`.zip`/XML)** | [Report Designer Guide](references/REPORT_DESIGNER_GUIDE.md) |
| **LN Studio Workbench UI & Views** | `skill-ln doc-search "<topic>" --skill studio` (`studio_guide` / `studio_admin`) |
| **4GL, DAL 2, UI & Bshell APIs** | [Programmer's Guide Skill](../erp-ln-progguide/SKILL.md) |
