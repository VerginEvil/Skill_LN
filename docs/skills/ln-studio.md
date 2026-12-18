[⬅️ Back to Skill_LN Main Repository](../../README.md)

---

# Infor LN Studio Automation Toolset & Assistant Skill (`ln-studio`)

[![Infor LN](https://img.shields.io/badge/Infor%20LN-10.8%20Build%200640-0052CC?style=flat)](https://www.infor.com)
[![MCP Server](https://img.shields.io/badge/MCP-34%20Tools-FF6F00?style=flat)](#5-stage-lifecycle-matrix)
[![Rust Binary](https://img.shields.io/badge/CLI-skill--ln%20Rust-DEA584?style=flat)](#overview--modern-architecture)
[![Generators](https://img.shields.io/badge/Generators-12%20Components-9C27B0?style=flat)](#12-component-archetype-matrix)

> **Self-contained, production-grade intelligence, headless HTTPS/JCA connectivity, declarative 12-component modeling, Single-Line TDE XML & label parity, pre-commit SCM automation, and native Model Context Protocol (MCP) server (`skill-ln mcp-stdio`) powered by Rust Single Source of Truth ([ADR 0028](../adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md), [ADR 0031](../adr/0031-production-grade-skill-distribution-and-sqlite-kb.md)) for Infor LN Studio 10.8 (Build 0640, April 2026 tree, Eclipse RCP).**

---

## Table of Contents

- [Overview & Modern Architecture](#overview--modern-architecture)
- [Headless JCA Architecture](#headless-jca-architecture)
- [AI Agent Configuration Matrix (Claude Desktop, Cursor, Antigravity)](#ai-agent-configuration-matrix)
- [5-Stage Lifecycle Matrix (34 MCP Tools & 60+ CLI Subcommands)](#5-stage-lifecycle-matrix)
- [12-Component Archetype Matrix & Declarative Modeling](#12-component-archetype-matrix)
- [Enterprise Safety Guardrails & Callouts](#enterprise-safety-guardrails)
  - [Extension Modeler Cloud UI Boundary (ADR 0006)](#extension-modeler-boundary)
  - [Strict Human-in-the-Loop Commit Gate (ADR 0007)](#human-commit-gate)
- [Master CLI Reference (Categorized)](#master-cli-reference)
- [Automated Test Suite](#automated-test-suite)
- [Directory Layout](#directory-layout)

---

## Overview & Modern Architecture

Historically, developing applications and extensions in Infor LN Studio required repetitive manual clicks across heavy Eclipse RCP wizards, modal dialogs, and fragile UI keystrokes. 

`ln-studio` is a lightweight AI skill backed by the pure-Rust Single Source of Truth binary (`skill-ln`) under `rust/` ([ADR 0021](../adr/0021-native-rust-skill-ln-single-binary-architecture.md), [ADR 0028](../adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md)):

1. **Pure-Rust Single Binary (`skill-ln`) & Headless JCA Transport (`ln-jca`)**: Direct BDE XML communication over HTTPS via native Rust (`ln-jca` / `ln-scm` / `ln-model`, zero runtime Python or Java required). Supports workspace auto-inference from `--activity` or CWD with fast fail when ambiguous. Oracle diffing against Eclipse Studio JARs is available offline via `skill-ln verify-studio-build` and `scripts/developer/java_bridge/LNStudioJcaBridge.java`.
2. **3-Tier Automated OAuth2 Token Lifecycle (`ln-auth`)**: Persistent per-workspace token cache at `~/.ln_studio/tokens/<workspace>.json` with a 5-minute safety buffer, silent `refresh_token` renewal in `login --status` / `ln_login`, `cloudenv.prefs` fallback, `connectivity.prefs` sync, Service Account (`saak`/`sask`), and interactive browser / `oob://` capture fallback.
3. **Remote Server Explorers & Workspace Reference Sync (`ln-scm`)**: Browse remote Applications, Software Projects, Activities, and Components across all 12 types with activity `context_xml` and `*` -> `%` filters, inspect components in-memory, or pull Read-Only copies into `.reference/<type>/` (`sync-reference`) indexing `.tbl`/`.dmn` into `.ln_dd_cache.json`.
4. **Complete 12-Component Single-Line TDE XML Modeling & Label Parity ([ADR 0023](../adr/0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md))**: Declarative generation for `.tbl`, `.ses`, `.dmn`, `.lib`, `.mnu`, `.lbl`, `.rpt`, `.msg`, `.qst`/`.que`, `.fnc`/`.fun`, `.add`, and `.bus` with `standalone="no"` Single-Line TDE XML, CDATA-safe compaction, `<LabelVariant><context>` (`1`/`2`/`10`), session `<fieldLabel>` prefix stripping, and cross-package label probing.
5. **Pre-Commit SCM Engine, `deploy-test`, `prepare-end-activity` & `sync-activity`**: Recognizes Activity-Based Cloud SCM (`.indexes/properties.index`), automatically runs `DR_Create -> CheckOut -> Put/CheckIn` for new components, executes `VSC.executeVSC` (`<packageCombination>` + `ValidateDevelopmentActivity`), supports `--mode compile-only|schema-crdd`, and refreshes server-committed VRC components post-commit via `sync-activity` without overwriting local `CheckedOut`/`Dirty` edits.
6. **Strict Human-in-the-Loop Commit Gate ([ADR 0007](../adr/0007-headless-jca-connectivity-scm-and-mcp-server.md))**: Hard-blocks `End Activity` / `CloseTask` / `FinalizeActivity` in CLI and MCP layers.
7. **34-Tool Schema-Driven Stdio MCP Server (`skill-ln mcp-stdio`)**: Generates JSON Schema (`schemars`) for all 34 tools (4 consolidated high-efficiency + 26 granular Studio/SCM + 4 offline KB & 4GL auditor tools) with in-process `JcaSessionPool` over JSON-RPC 2.0 stdio, verifiable via `skill-ln export-mcp-schema`.

---

## Headless JCA Architecture

```mermaid
flowchart TD
    subgraph Clients["Dual Entry Points"]
        AGENT["AI Agent\n(Claude Code / Cursor / Antigravity)"]
        DEV["Developer Terminal\n(CLI Commands)"]
    end

    subgraph EntryLayers["Native Rust Single Binary (skill-ln)"]
        MCP["Native Stdio MCP Server\n(skill-ln mcp-stdio - 34 schemars Tools)"]
        CLI["Master Orchestrator CLI\n(skill-ln <subcommand>)"]
    end

    subgraph CoreEngines["Rust Workspace Crates (rust/crates/)"]
        ENV["ln-auth\n(Token Cache, cloudenv.prefs, connectivity.prefs)"]
        JCA["ln-jca & ln-daemon\n(HTTPS BDE Client & Session Daemon)"]
        GEN["ln-model\n(12-Component Single-Line TDE XML Generators & Validator)"]
        SCM["ln-scm\n(Explorers, Get, CheckOut, Put, CheckIn, VRC Sync)"]
        GATE["Human Commit Gate\nHard-Blocks End Activity | prepare-end-activity"]
        LINT["ln-linter & ln-kb\n(38-Rule 4GL Auditor, SQLite FTS5 KB & Embedded Skills)"]
    end

    subgraph Server["Infor LN Server / CloudSuite (HTTPS / XML BDE)"]
        BDE_PROJ["Project & Activity BDEs\n(Application, SoftwareProject_V2, FglStudio)"]
        BDE_EXP["Component Explorer BDEs\n(Group, StudioComponent.GetBrowseList)"]
        BDE_SCM["SCM & Build BDEs\n(DR_*, Compile, ConvertToRuntime, executeVSC)"]
    end

    AGENT --> MCP
    DEV --> CLI

    MCP --> ENV
    MCP --> JCA
    MCP --> GEN
    MCP --> SCM
    MCP --> GATE
    MCP --> LINT

    CLI --> ENV
    CLI --> JCA
    CLI --> GEN
    CLI --> SCM
    CLI --> GATE
    CLI --> LINT

    ENV --> JCA
    SCM --> JCA

    JCA -- "HTTPS / XML BDE" --> BDE_PROJ
    JCA -- "HTTPS / XML BDE" --> BDE_EXP
    JCA -- "HTTPS / XML BDE" --> BDE_SCM

    classDef blue fill:#e3f2fd,stroke:#1e88e5,stroke-width:2px;
    classDef orange fill:#fff3e0,stroke:#fb8c00,stroke-width:2px;
    classDef purple fill:#f3e5f5,stroke:#8e24aa,stroke-width:2px;
    classDef red fill:#ffebee,stroke:#e53935,stroke-width:2px;
    class Clients,EntryLayers blue;
    class CoreEngines orange;
    class GATE red;
    class Server purple;
```

---

## AI Agent Configuration Matrix

Connect your AI Coding Agent directly to Infor LN Studio via the native Rust Stdio MCP server:

### 1. Automated Client Registration (Recommended)
```bash
skill-ln mcp-setup --client claude --apply   # or cursor | antigravity | gemini | generic
```

### 2. Claude Desktop / Cursor Manual Snippet (`claude_desktop_config.json` / `.cursor/mcp.json`)
```json
{
  "mcpServers": {
    "infor-ln-studio": {
      "command": "skill-ln",
      "args": ["mcp-stdio"]
    }
  }
}
```

---

## 5-Stage Lifecycle Matrix

All **34 MCP tools** (4 consolidated + 26 granular Studio/SCM + 4 offline KB & 4GL auditor tools; see [MCP Tools Reference](../../.agents/skills/ln-studio/references/MCP_TOOLS_REFERENCE.md)) and native `skill-ln` CLI subcommands (see [CLI Reference](../../.agents/skills/ln-studio/references/CLI_REFERENCE.md)) map across 5 lifecycle phases:

| Stage / Lifecycle | MCP Tool Name | CLI Subcommand (`skill-ln`) | Description & Safety Guardrail |
|---|---|---|---|
| **1. Environment & Auth** | `ln_list_environments` | `environments`, `workspace` | List workspaces, tenant IDs, and gateway connectivity |
| | `ln_login` | `login --status` | Verify OAuth2 token, trigger silent refresh, or launch SSO |
| | `ln_connect` | `connect --ionapi <file>` | Import `.ionapi`, authenticate OAuth2, sync `cloudenv`/`connectivity.prefs` |
| **2. Remote Exploration** | `ln_explore_projects`, `ln_project_activity` | `project`, `project-info`, `activity`, `new-activity`, `open-activity` | Browse projects, create/open activities, clean locks |
| | `ln_explore_components` | `explorer --type <type>` | Query server components across 12 types with `context_xml` & wildcards |
| **3. Modeling & Cloning** | `ln_create_component` | `table`, `session`, `component`, ... | Generate Single-Line TDE XML for all 12 component archetypes |
| | `ln_clone_component` | `clone-component` | Clone server component into renamed custom activity component |
| | `ln_get_component`, `ln_sync_reference` | `get-component`, `sync-reference [--with-domains]` | Fetch components Read-Only, export scripts, or sync `.reference/` (comma-separated names & table domains) + DD cache |
| **4. SCM & Cloud Testing** | `ln_checkout_component`, `ln_uncheckout_component` | `checkout-component`, `uncheckout-component` | Check out/revert on server (**Hard-blocks `tx*` extensions**) |
| | `ln_save_component` | `save-component` (`save`) `[--force]` | Multi-activity drift check + Eclipse `Ctrl+S` save-build (`Put` -> `Compile` -> `.markers`/`.rptdsrc`/`.fnc` dependents) |
| | `ln_checkin_component`, `ln_deploy_test` | `checkin-component`, `deploy-test` | Auto `DR_Create -> CheckOut` for new objects; `Put -> Compile -> VSC -> CheckIn` |
| | `ln_version_diff`, `ln_code_intelligence`, `ln_adhoc_compile` | `revisions`, `diff-component`, `compile-source`, `search-server` | Server revision diffs, call hierarchy, ad-hoc bic6.2 compilation |
| **5. Verification & Gate** | `ln_validate_activity` | `validate [--strict] [--fix] [--online]` | 4-layer validation (`.admin`, Single-Line XML, labels/`.reference/`, 4GL) |
| | `ln_prepare_end_activity`, `ln_sync_activity`, `ln_vsc` | `prepare-end-activity [--skip-vsc]`, `sync-activity`, `vsc` | Server `ValidateDevelopmentActivity` (`_admin`) + `VSC` lifecycle (`check`/`list`/`help`/`accept`/`decline`) + post-End-Activity VRC refresh |
| | `ln_end_activity` | `end-activity` | **Hard-Blocked Safety Gate**: Enforces human review in LN Studio UI |
| **6. Offline KB, Audit & Lifecycle** | `ln_fn_search`, `ln_doc_search`, `ln_doc_read`, `ln_audit_4gl` | `fn-search`, `doc-search`, `doc-read`, `audit-4gl`, `kb-build`, `kb-sync`, `skill-install`, `doctor` | Offline SQLite FTS5 / directory KB lookup, 38-rule 4GL linter, embedded skill install & diagnostics |

---

## 12-Component Archetype Matrix

`ln-studio` supports high-fidelity declarative XML generation matching official Infor LN Studio Build 0640 schemas across all 12 component archetypes:

| Component Type | Extension | Ecore Datatype ID | CLI Generator Flag | CLI Command Example |
|---|---|---|---|---|
| **Table** | `.tbl` | Ecore Model 1-14 | `table` | `skill-ln table --spec schema.yaml` |
| **Session** | `.ses` | Type 1-4, MMT | `session` | `skill-ln session --spec schema.yaml` |
| **Domain** | `.dmn` | Byte, Long, String, Enum | `domain` | `skill-ln domain --spec schema.yaml` |
| **Library** | `.lib` | DLL / Extension | `library` | `skill-ln library --spec schema.yaml` |
| **Menu** | `.mnu` | Menu Hierarchy | `menu` | `skill-ln menu --spec schema.yaml` |
| **Label** | `.lbl` | Multi-language | `label` | `skill-ln component --spec schema.yaml` |
| **Report** | `.rpt` | Layout & Data Source | `report` / `clone-component` | `skill-ln clone-component --source-type report ...` |
| **Message** | `.msg` | Severity Levels | `message` | `skill-ln message --code txcmg0001 --text "Invalid" --activity ACT_DEV_001` |
| **Question** | `.qst` | Yes/No/Cancel | `question` | `skill-ln question --code txcmg0002 --text "Proceed?" --activity ACT_DEV_001` |
| **Function** | `.fnc` | Reusable Include | `function` | `skill-ln function --code txcmgfnc01 --activity ACT_DEV_001` |
| **Additional File** | `.add` | Text / Binary Asset | `additional` | `skill-ln additional --code txcmgcfg --activity ACT_DEV_001` |
| **MMT Controller** | `.ses` | Type 2 MMT | `session` | `skill-ln session --spec mmt_spec.yaml` |

### Consolidated Declarative YAML Specification (`schema.yaml`)

```yaml
version_id: B61O_a_ext
application: PROJ_CUSTOM_01

tables:
  - code: txcmg011
    description: Billing Batch Header
    package: tx
    module: cmg
    fields:
      - name: btno
        domain: tcmcs.long
        type: long
        mandatory: true
      - name: bild
        domain: tfgld.date
        type: date
      - name: tamt
        domain: tcamnt
        type: amount
      - name: stat
        domain: txcmg.stat
        type: enum
    indices:
      - id: 1
        columns: [btno]
        primary_key: true

sessions:
  - code: txcmg0110m100
    description: Billing Batch Maintenance
    type: mmt_controller
    table: txcmg011
    satellites: [txcmg0510m000]
    form_commands:
      - name: exec.user.0
        function: generate.billing
        label_code: txcmg0110m100.cmd1
        description: Generate Billing
```

<details>
<summary><b>View Specialized MMT Controller & Satellite Schema Details</b></summary>

```yaml
# MMT Satellite Session Definition
sessions:
  - code: txcmg0510m000
    description: Billing Batch Lines
    type: standard_maintenance
    table: txcmg051
    satellite_relationship:
      controller_session: txcmg0110m100
      foreign_keys:
        - parent_column: btno
          child_column: btno
```
</details>

---

## Enterprise Safety Guardrails

> [!IMPORTANT]
> <a id="extension-modeler-boundary"></a>
> ### Extension Modeler Boundary (Cloud UI Workflow)
> In Infor LN CloudSuite, **Extension Modeler objects** (`ttext1500m000`, components named `tx*` in `ess`, `est`, `esb`, `esm`, `esr`) **cannot be checked out or checked in via Eclipse Studio SCM**. Attempting to do so corrupts server-side repository locks.  
> 
> `ln-studio` enforces the **Agent Guide-and-Paste Protocol**:
> 1. Writes to Extension Modeler components are intercepted with `ReadOnlyComponentError`.
> 2. Use `new-extension` to scaffold cohesive 4GL extension scripts locally.
> 3. Use `import-extension` to pull standard extension hooks read-only.
> 4. Use `extension-hooks --copy-to-clipboard` to extract `#context_on` blocks into your clipboard.
> 5. **Paste and compile the code directly into the Infor LN UI Web client (`ttext1500m000`)**.

> [!WARNING]
> <a id="human-commit-gate"></a>
> ### Strict Human-in-the-Loop Commit Gate ([ADR 0007](../adr/0007-headless-jca-connectivity-scm-and-mcp-server.md))
> To protect enterprise environments against accidental or automated delivery closures:
> - Calling `end-activity` in CLI, MCP, or Java bridge raises `PreCommitBoundaryError` and is **hard-blocked**.
> - Automated agents must run `prepare-end-activity` to verify activity readiness, synchronize `.project` and `.admin`, and generate a structured commit handoff report.
> - **A human developer must perform the final review inside Infor LN Studio and click "End Activity"**.

---

## Master CLI Reference

```bash
# -------------------------------------------------------------
# 1. Environment & Workspace Management
# -------------------------------------------------------------
skill-ln environments
skill-ln connect --ionapi credentials/PRD_ENV.ionapi --workspace PRD_ENV
skill-ln workspace --list

# -------------------------------------------------------------
# 2. Remote Server Explorers
# -------------------------------------------------------------
skill-ln project
skill-ln project-info --project PROJ_CUSTOM_01
skill-ln new-activity --project PROJ_CUSTOM_01 --task ACT_DEV_001 --desc "New Feature"
skill-ln clean-activity --project PROJ_CUSTOM_01 --task ACT_DEV_001
skill-ln explorer --type table --filter "tx*" --project PROJ_CUSTOM_01

# -------------------------------------------------------------
# 3. Declarative Component Modeling & Cloning
# -------------------------------------------------------------
skill-ln table --spec schema.yaml --output-dir .
skill-ln session --spec schema.yaml --output-dir .
skill-ln clone-component --source-type report --source-name tdsls440101000 --target-name txsls440101000 --activity ACT_DEV_001

# -------------------------------------------------------------
# 4. SCM, Reference Sync & Automated deploy-test Pipeline
# -------------------------------------------------------------
skill-ln sync-reference --type table --name "tdsls40*" --workspace PRD_ENV
skill-ln checkout-component --type table --name txcmg011 --activity ACT_DEV_001
skill-ln checkin-component --type table --name txcmg011 --activity ACT_DEV_001 --comment "Updated"

# Safe Script-Only Deploy & Test (Default: Put -> Compile -> VSC -> CheckIn):
skill-ln deploy-test --type table --name txcmg011 --activity ACT_DEV_001 --mode compile-only

# Full Schema Reconfiguration (Put -> Compile -> CRDD -> CreateTables -> VSC -> CheckIn):
skill-ln deploy-test --type table --name txcmg011 --activity ACT_DEV_001 --mode schema-crdd --dry-run
skill-ln deploy-test --type table --name txcmg011 --activity ACT_DEV_001 --mode schema-crdd

# -------------------------------------------------------------
# 5. Verification, Pre-Commit Gates & Post-Commit VRC Sync
# -------------------------------------------------------------
skill-ln validate ACT_DEV_001 --strict --fix --online
skill-ln prepare-end-activity --activity ACT_DEV_001
skill-ln sync-activity --activity ACT_DEV_001

# -------------------------------------------------------------
# 6. Offline Knowledge Base, Embedded Skills & Diagnostics
# -------------------------------------------------------------
skill-ln fn-search "Json." --cloud-only
skill-ln doc-search "before.save.object" --skill all --limit 10
skill-ln doc-read references/guide/progguide/functions_json/jsongetstring.md --start-line 1 --end-line 60
skill-ln kb-build --source knowledge --out dist/ln-kb.db
skill-ln kb-sync --from-file dist/ln-kb.db
skill-ln skill-install --agent antigravity --global
skill-ln doctor
```

---

## Automated Test Suite

Run the unified repository checks (syntax, layout, markdown/hygiene lint, 34-tool `export-mcp-schema` parity, manifest sync, Clippy `-D warnings`, full Rust workspace tests, Dev/CI Python tests, and `skill-ln` smoke checks):

```bash
python scripts/run_checks.py --sync-skill
```

Or run native Rust workspace tests directly (hermetic, zero Python/Java dependency):

```bash
Push-Location rust; cargo test --workspace; Pop-Location
```

---

## Directory Layout

`ln-studio/` is a lightweight skill consumed by `skill-ln` (Rust runtime lives in `rust/` and full manuals live in `knowledge/studio/`):

```text
.agents/skills/ln-studio/
├── SKILL.md                          # AI agent skill definition (<= 80 lines)
├── references/                       # CLI, MCP, Authoring Schema, Component XML & Report Designer quick guides
└── templates/                        # Component YAML & XML authoring templates

knowledge/studio/
├── index/INDEX.tsv                   # Studio manual path-to-title mapping index
└── references/                       # Studio App/Admin (2026.12) & Report Designer full manuals
```
