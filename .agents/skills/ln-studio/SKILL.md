---
name: ln-studio
description: Infor LN Studio automation (`skill-ln` CLI/MCP) and LNUI Report Designer personalization (`.zip`/XML inspect, validate, pack). Use for workspaces, activities, JCA SCM, Single-Line TDE XML, save, validate, deploy-test, VRC sync, or `tx*` Extension packaging. Route 4GL/DAL rules and bshell APIs to `erp-ln-progguide`.
---

# Infor LN Studio Assistant Skill

Headless automation engine for Infor LN Studio (Eclipse RCP 10.8 Build 0640, Activity-Based Cloud SCM) via the native `skill-ln` CLI (with global `--workspace`) and Stdio MCP server (33 tools). Run `skill-ln --help` or `skill-ln <subcmd> --help` for options.

## Decision Tree

- **OAuth2 / OOB SSO auth**: Always run `skill-ln login --workspace <ws> --status` (or MCP `ln_login(check_only=true)`) first to auto-refresh and cache `<LN_STUDIO_HOME>` into `~/.ln_studio/studio_home.txt`. If unauthenticated, run `login --workspace <ws> --no-browser` (or `--wait`) for the real URL, then complete via `--redirect-url "<oob_url>"`, `--code <code>`, or `--exchange-pending`. If `.ionapi`/`cloudenv.prefs` is missing, instruct the user to set `LN_STUDIO_HOME=<path_to_InforLNStudio>` or pass `--ionapi <path>` / `skill-ln connect --workspace <ws> --ionapi <path>` — never emit `<authorization_url>` placeholders.
- **Standard component edit (`Ctrl+S` save-build keeping `CheckedOut`)**: `save-component` (`save`) `--type <t> --name <n> --activity <a> [--source-file <f>] [--auto-checkout] [--strict] [--force] [--vsc]` (Drift Check -> Inject -> Pre-Validate -> `Put` -> `Compile` -> sync `<editorSaveBatchNr>`, `.admin`, lock-safe `.markers`, `.rptdsrc`, `.fnc` dependents). Or chain `checkout-component` -> `validate --strict` -> `put-component` -> `compile-component`.
- **Multi-Activity Drift & `.reference/` Domains**: `inject` and `save-component` scan sibling workspace activities and block if another activity holds `isCheckedOut=true` or a newer `modificationDateTime` (`--force` to override). Pre-cache standard domains offline via `sync-reference --type domain --name tcprbt,tcalbt,whhust` or `--type table --name <table> --with-domains`.
- **Final check-in before handoff**: `checkin-component` or `deploy-test`.
- **New component(s)**: define `schema.yaml` -> `component --spec schema.yaml` -> `sync-admin` -> `validate --online` -> `put-component --all-created` (auto-ordered `label -> domain -> table -> ... -> session -> menu`).
- **`Server-Backed Label/Domain Gate` (Hard Stop)**: Before creating `.lbl`/`.dmn` or editing Domain/Enum `<description>`, verify `login --status` and push via `put-component`. If expired/offline, **STOP** — never fabricate offline `.lbl`/`.dmn` stubs or edit `.dmn` descriptions offline; instruct the user to refresh OAuth2 or create them in LN Studio UI first.
- **Extension `tx*` (`ess`/`est`/`esb`/`esm`/`esr`)**: `Guide-and-Paste` (author locally + `audit-4gl` + `extension-hooks`; keep Studio SCM files Read-Only).
- **LNUI Report Designer (`.zip`/XML personalization)**: `report-pers inspect` -> edit active `pers="yes"`/`"new"` XML (UTF-8 LF, no BOM) -> `report-pers validate [--rpt <file.rpt>]` -> `report-pers pack` (put/compile `.rpt` before LNUI Overwrite import).
- **Post-`End Activity` refresh**: run `sync-activity` to pull committed server VRCs without overwriting local `CheckedOut`/`Dirty` edits.

## Tiered Safety Gate

- **Tier 1 — Read-Only / Local** (`login --status`, `explorer`, `get-component`, `validate`, `diagnose`, `audit-4gl`, `revisions`, `diff-component`, `import-dd-txt`, `compile-component`, `compile-source`): Execute directly. Emit `Pre-Fetch-Auth-Gate` banner (Object, Workspace/Env, Project/Activity, Mode) before remote calls; surface the real OAuth2 URL on auth failure.
- **Tier 2 — Dev/Test Mutating** (`checkout-component`, `save-component`, `put-component`, `build`, `checkin-component`, `deploy-test --mode compile-only`, `new-activity`, `component`, `inject`, `sync-admin`, `sync-activity`, `prepare-end-activity`): Announce target workspace, activity, and component beforehand; verify no sibling activity checkout drift (`isCheckedOut` / `modificationDateTime`). Uphold `Read-Only-SCM-Guardrail` on untouched, `.reference/`, and `tx*` files.
- **Tier 3 — High-Risk / Destructive / `PRD` (Stop & Confirm)**: `deploy-test --mode schema-crdd`, `uncheckout-component`, `clean-activity`, `clean-components`, `move-components`, `sync-admin --prune`, or **any write operation on a `PRD` environment** -> halt and obtain explicit user confirmation before executing.
- **Hard-Blocked (`Pre-Commit-Boundary`)**: `end-activity` (`CloseTask` / `FinalizeActivity`) is unconditionally blocked so human engineers approve final delivery in LN Studio UI.

## Core XML Invariants & Workflow Completion Gates

- **`Single-Line TDE XML`**: Begin all 12 TDE component XMLs with `<?xml version="1.0" encoding="UTF-8" standalone="no"?>` with zero inter-tag newlines outside `<![CDATA[...]]>`, `<expression>`, `<content>`, and `<documentation>`.
- **`Label Context & Prefix Matrix`**: Inspect sibling columns/enums first. `<LabelVariant>` uses `<context>` `1` (field), `2` (session/table/index/menu), `3` (enum constant), `10` (FormCommand), `keyword` `<= 10` uppercase chars, and `length >= char_count(description)`. Distinguish XML vs. LN Studio UI: `.tbl` XML `<Column><descriptionReference>` uses `txtxcmg011.rmkc` while **LN Studio UI input** takes `txcmg011.rmkc`; `.ses` `<FormField><fieldLabel>` strips one package prefix (`txcmg011.rmkc`); inherited `tc` labels, `<FormCommand><descriptionReference>`, and `.dmn` enums (`txcmg.rmkc005`) keep full codes.
- **Completion Gates**:
  1. *Auth & Inspection*: `login --status` valid and target objects fetched into workspace or `.reference/`.
  2. *Generate / Edit / Save*: `save-component` (`save`) or `put-component` / `compile-component` (or `deploy-test --no-checkin`) succeeds; `.admin` preserves `<activityFolder>/<relPath>` in `m_path`.
  3. *Validate & Test*: `validate <act> [--filter <glob>] [--files <paths>] --strict [--fix] [--online]` reports **0** Layer 1–4 errors (`--fix` compacts XML and syncs `.admin` without fabricating offline `.lbl` stubs; referenced unpushed `.lbl`/`.dmn` block handoff) and server compilation succeeds.
  4. *Handoff & VRC Sync*: `prepare-end-activity` reports ready -> human completes `End Activity` in UI -> `sync-activity` refreshes committed VRCs with 0 errors.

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
