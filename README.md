# Skill_LN: Modern Infor ERP LN Developer Platform & Toolchain

[![CI](https://github.com/VerginEvil/Skill_LN/actions/workflows/ci.yml/badge.svg)](https://github.com/VerginEvil/Skill_LN/actions/workflows/ci.yml)
[![Releases](https://img.shields.io/github/v/release/VerginEvil/Skill_LN?style=flat&logo=github)](https://github.com/VerginEvil/Skill_LN/releases)
[![Infor LN](https://img.shields.io/badge/Infor%20LN-10.8%20Build%200640-0052CC?style=flat)](https://www.infor.com)
[![MCP Server](https://img.shields.io/badge/MCP-34%20Tools-FF6F00?style=flat)](docs/skills/ln-studio.md#5-stage-lifecycle-matrix)
[![Rust Binary](https://img.shields.io/badge/CLI-skill--ln%20Rust-DEA584?style=flat)](#end-to-end-system-architecture)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat)](LICENSE)

> **Unshackle Infor ERP LN Development from the Heavy Eclipse GUI — Built for Terminal & AI Agents.**  
> A unified, pure-Rust Single Source of Truth binary (`skill-ln`) delivering bshell & Studio knowledge search, headless JCA 1.6 modeling, Single-Line TDE XML parity, pre-commit SCM automation, VRC sync, and 38-rule 4GL/DAL static verification for Infor ERP LN & CloudSuite (Studio 10.8 Build 0640, April 2026 tree).

---

### 📦 Pre-Packaged Release Bundles (v3.1.0)
Download standalone binaries, single-file SQLite KB (`ln-kb.db`), SHA256 checksums, or lightweight skill zips without cloning the full repository:  
[⚡ **skill-ln.exe (Windows x64)**](https://github.com/VerginEvil/Skill_LN/releases/latest/download/skill-ln.exe) • 
[🗄️ **SQLite FTS5 KB (`ln-kb.db`)**](https://github.com/VerginEvil/Skill_LN/releases/latest/download/ln-kb.db) • 
[🔐 **SHA256SUMS.txt**](https://github.com/VerginEvil/Skill_LN/releases/latest/download/SHA256SUMS.txt) • 
[📚 **Light Progguide Skill (ZIP)**](https://github.com/VerginEvil/Skill_LN/releases/download/v3.1.0/erp-ln-progguide-v3.1.0.zip) • 
[🛠 **Light Studio Skill (ZIP)**](https://github.com/VerginEvil/Skill_LN/releases/download/v3.1.0/ln-studio-v3.1.0.zip) • 
[🎨 **VS Code Grammar (ZIP)**](https://github.com/VerginEvil/Skill_LN/releases/download/v3.1.0/skill-ln-vscode-v3.1.0.zip) • 
[🏷️ **All Release Notes**](CHANGELOG.md)

---

### ⚡ Quick Navigation
[⚡ 60-Second Quick Start](#-60-second-quick-start) • 
[🛠 Pillar 1: Studio MCP Skill](docs/skills/ln-studio.md) • 
[📚 Pillar 2: 4GL Audit & Guide](docs/skills/erp-ln-progguide.md) • 
[🎨 Pillar 3: VS Code Assets](export/vscode/README.md) • 
[⚖️ Feature Matrix](#feature-matrix-eclipse-gui-vs-skill_ln-headless) • 
[📖 Architecture Docs & ADRs](docs/)

---

## Core Pillars of Skill_LN

Skill_LN solves the high complexity, friction, and fragility of developing on **Infor ERP LN** by establishing three interconnected, enterprise-hardened pillars:

| 🛠 [Pillar 1: Studio Automation & MCP](docs/skills/ln-studio.md) | 📚 [Pillar 2: Knowledge Base & Linter](docs/skills/erp-ln-progguide.md) | 🎨 [Pillar 3: VS Code Assets](export/vscode/README.md) |
|---|---|---|
| **Headless JCA & AI Agent Orchestration** | **5,118-Page SQLite KB & Static Linter** | **Production IDE Language Pack** |
| • Native Rust `skill-ln` CLI (Single Source of Truth) | • 5,118 Converted Markdown Pages (`ln-kb.db`) | • TextMate Syntax Grammar (`.tmLanguage.json`) |
| • `.ionapi` OAuth2 Cache, Silent Refresh & Prefs Sync | • 2,266 Bshell Functions with Cloud Trust | • 19 Official Baan 4GL & DAL2 Snippets |
| • Remote Server Explorers & `.reference/` DD Sync | • Static Linter (`skill-ln audit-4gl`) | • Language Configuration (Folding/Pairs) |
| • 12-Component Single-Line TDE XML Generators | • 38 AST, Semantic, Extension & Cloud Rules | • 2,491 Symbol Completions & Hovers |
| • Pre-Commit SCM, `deploy-test`, `VSC`, `sync-activity` | • 6 Architectural Cookbooks (DAL2, SoC) | • Ready to Package into VSIX / Language Server |
| • Schema-Driven Stdio MCP Server (34 `schemars` Tools) | • Multi-Skill Search (`fn-search` / `doc-search`) | • Full Preprocessor & Embedded SQL Support |

1. **[Infor LN Studio Automation Toolset & Native MCP Server](docs/skills/ln-studio.md)** (`.agents/skills/ln-studio/`, `knowledge/studio/` & `rust/`):  
   Native Rust CLI/MCP single binary (`skill-ln`, 34 `schemars`-validated Stdio MCP tools) with zero runtime Python or Java dependency ([ADR 0028](docs/adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md)). Automates workspace discovery, 3-channel OAuth2 auth & reactive `401` refresh, persistent `JcaSessionPool` / `ln-daemon` pooling, remote explorers & 12-type deep inspection (`--with-cdf`/`--with-ext`), 12-component Single-Line TDE XML generation & `--push` / `pipeline`, Cloud SCM `DR_Create -> CheckOut -> Put/CheckIn`, Eclipse `Ctrl+S` save-build (`save-component`), batched `GetComponentDetails` online validation, `VSC` lifecycle (`vsc` / `ln_vsc`), `deploy-test`, post-End-Activity `sync-activity`, and 4-layer static/online validation ([ADR 0006](docs/adr/0006-ln-studio-extension-readonly-and-lnui-workflow.md), [ADR 0007](docs/adr/0007-headless-jca-connectivity-scm-and-mcp-server.md), [ADR 0021](docs/adr/0021-native-rust-skill-ln-single-binary-architecture.md), [ADR 0023](docs/adr/0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md), [ADR 0032](docs/adr/0032-eclipse-ctrl-s-save-build-parity.md), [ADR 0033](docs/adr/0033-post-dv2600547-auditor-cli-and-cookbook-hardening.md), [ADR 0034](docs/adr/0034-autonomous-ln-studio-loop-and-build-0640-parity.md)).
2. **[Baan 4GL Programmer's Guide, Dev Tools & Standalone Audit Engine](docs/skills/erp-ln-progguide.md)** (`.agents/skills/erp-ln-progguide/` & `knowledge/progguide/`):  
   5,086 converted Markdown reference pages (5,118 total with Studio manuals in `ln-kb.db`) covering **2,266 authoritative bshell functions** from Studio Build 0640 with Cloud Multi-Tenant Trust ratings, **1,896 public interfaces / process extensions** (Cloud `102026` through `2027.01` + On-Premises ES 10.8 availability matrix), Release `2026.12` Extensions, OData REST APIs (`ttadv2570m700`), Studio Integration (`BII` / BOD / BDE), AFS `stpapi.*` primitives, 13 chapters of Infor LN Development Tools, a 6-part Best Practices Cookbook suite, official Studio script templates, and the native Rust **4GL & DAL Audit Engine** (`skill-ln audit-4gl` via `ln-linter`) enforcing 38 static rules ([ADR 0005](docs/adr/0005-progguide-studio-dictionaries-and-audit-engine.md), [ADR 0008](docs/adr/0008-semantic-ast-auditor-oauth-dd-cache-and-byoj-hardening.md), [ADR 0020](docs/adr/0020-extension-modeler-non-context-std-boundary-and-anti-tamper-guardrails.md), [ADR 0029](docs/adr/0029-kb-2026-12-update-and-toc-pdf-etl.md), [ADR 0033](docs/adr/0033-post-dv2600547-auditor-cli-and-cookbook-hardening.md)).
3. **[VS Code Extension Production-Ready Assets](export/vscode/README.md)** (`export/vscode/`):  
   Production-grade TextMate grammar (`tmLanguage.json`), 19 rich code snippets (`.code-snippets`), language configuration, and hover/completion catalog covering 2,491 symbols, ready for immediate packaging into VS Code extensions or language servers.

---

## End-to-End System Architecture

```mermaid
flowchart TD
    subgraph Clients["Entry Interfaces"]
        USER["Developer\n(Terminal / CLI)"]
        AGENT["AI Coding Agent\n(Claude Code / Cursor / Antigravity)"]
    end

    subgraph EntryLayers["Native Rust Single Binary (skill-ln)"]
        CLI["Master CLI Orchestrator\n(skill-ln <subcommand>)"]
        MCP["Native Stdio MCP Server\n(skill-ln mcp-stdio - 34 schemars Tools)"]
    end

    subgraph StudioToolchain["Rust Studio & SCM Crates (rust/crates/)"]
        ENV["ln-auth\n(OAuth2 Token Cache + cloudenv.prefs)"]
        EXPLORERS["ln-scm Explorers\n(Software Projects, Activities, 12-Type Components)"]
        GEN12["ln-model Generators\n(.tbl .ses .dmn .lib .mnu .lbl .rpt .msg .qst .fnc .add)"]
        SCM["ln-scm Engine & deploy-test\n(Get, CheckOut, Put, Compile, CRDD, CheckIn)"]
        GATE["Human Commit Gate\nHard-Blocks End Activity | prepare-end-activity"]
        VAL4["4-Layer Activity Validator\n(SCM, XML, Cross-References, 4GL Offline)"]
    end

    subgraph KnowledgeAuditor["Knowledge Base & Linter (knowledge/ / ln-kb.db + ln-kb / ln-linter)"]
        FINDEX["FUNCTION_INDEX.md / FTS5 Index\n2,266 Bshell Functions + 5,118 Docs"]
        FDB["functions_db.json\n2,266 Bshell Functions + Cloud Trust"]
        COOKBOOKS["6 Architectural Cookbooks\nDAL2, SoC, SQL, Domains, MMT, Caveats"]
        DEVTOOLS["13 Development Tools Chapters\nData Dictionaries, crdd, SCM, PMC"]
        AUDITOR["Native Rust 4GL Audit Engine\n(skill-ln audit-4gl - 38 Rules)"]
    end

    subgraph Transport["Native HTTPS BDE Transport (ln-jca & ln-daemon)"]
        JCA["ln-jca\n(Direct HTTPS / XML BDE - Zero JDK Required)"]
        OAUTH["OAuth2 Token Refresher\n(oob:// SSO & Service Accounts)"]
    end

    subgraph InforServer["Infor LN CloudSuite / Enterprise Server"]
        BDE_PROJ["Project & Activity BDEs"]
        BDE_COMP["Component Explorer BDEs"]
        BDE_BUILD["SCM, Build & Compile BDEs (DR_*)"]
    end

    USER --> CLI
    AGENT --> MCP

    CLI --> ENV
    CLI --> EXPLORERS
    CLI --> GEN12
    CLI --> SCM
    CLI --> GATE
    CLI --> VAL4

    MCP --> ENV
    MCP --> EXPLORERS
    MCP --> GEN12
    MCP --> SCM
    MCP --> GATE
    MCP --> VAL4
    MCP --> AUDITOR
    MCP -. "ln_fn_search / ln_doc_search / ln_doc_read" .-> FINDEX

    AGENT -. "Grep / doc-search" .-> FINDEX
    AGENT -. "Read Rules" .-> COOKBOOKS
    VAL4 -. "Invoke Rules" .-> AUDITOR
    USER -. "Offline Audit" .-> AUDITOR

    ENV --> JCA
    EXPLORERS --> JCA
    SCM --> JCA
    JCA --> OAUTH

    JCA -- "HTTPS / XML BDE" --> BDE_PROJ
    JCA -- "HTTPS / XML BDE" --> BDE_COMP
    JCA -- "HTTPS / XML BDE" --> BDE_BUILD

    classDef blue fill:#e3f2fd,stroke:#1e88e5,stroke-width:2px;
    classDef orange fill:#fff3e0,stroke:#fb8c00,stroke-width:2px;
    classDef purple fill:#f3e5f5,stroke:#8e24aa,stroke-width:2px;
    classDef green fill:#e8f5e9,stroke:#43a047,stroke-width:2px;
    classDef red fill:#ffebee,stroke:#e53935,stroke-width:2px;

    class Clients,EntryLayers blue;
    class StudioToolchain orange;
    class GATE red;
    class KnowledgeAuditor green;
    class Transport,InforServer purple;
```

---

## Feature Matrix: Eclipse GUI vs Skill_LN Headless

| Capability / Workflow | Traditional Infor LN Studio (Eclipse GUI) | Skill_LN Headless Ecosystem |
|---|---|---|
| **User Interface & Resource Overhead** | ❌ Heavy Eclipse RCP GUI (~1GB RAM, modal wizards) | ✅ Headless CLI & Native Stdio MCP Server (~150MB RAM total) |
| **Authentication Lifecycle** | ❌ Manual browser login prompt on every session | ✅ Automatic OAuth2 token caching & silent refresh (`.ionapi`) |
| **Component Creation** | ❌ Multi-step modal wizard clicking field-by-field | ✅ 1-line declarative YAML or MCP tool call for all 12 types |
| **Component Cloning** | ❌ Manual copy-paste, renaming XML, manual `.admin` edit | ✅ 1-line `clone-component` with automatic reference updates |
| **Compilation & Test Loop** | ❌ Manual `Put`, `Ctrl+B`, `crdd` wizard, `CheckIn` clicks | ✅ Single automated composite command: `deploy-test` |
| **Compiler Error Diagnosis** | ❌ Reading binary `.markers` file in Eclipse GUI | ✅ Line-accurate errors parsed directly from server XML response |
| **Safety & SCM Gate** | ❌ Accidental activity closure without verification | ✅ Hard-blocked `end-activity` with `prepare-end-activity` handoff |
| **Extension Modeler Boundary** | ❌ Confusing SCM error when checking out extensions | ✅ Authoritative guardrails ([ADR 0006](docs/adr/0006-ln-studio-extension-readonly-and-lnui-workflow.md)) & local hook extractor |
| **Code Validation** | ❌ Only compiler errors visible at server build time | ✅ 4-layer static/online activity validation & 38-rule 4GL linter |
| **Post-Commit VRC Sync** | ❌ Manual re-fetch risking overwrite of local edits | ✅ `sync-activity` refreshes committed files keeping `Dirty`/`CheckedOut` edits |
| **AI Agent Integration** | ❌ Not possible (no API or headless automation) | ✅ Native JSON-RPC 2.0 MCP server with 34 `schemars` tools (`skill-ln mcp-stdio`) |

---

## ⚡ 60-Second Quick Start

Experience Skill_LN immediately through a three-step progressive onboarding path:

### Step 1: Instant Static Audit (Zero Setup)
Lint any Baan 4GL, DAL2, or User Exit script offline:
```bash
skill-ln audit-4gl <script_path>.4gl --mode dal2 --cloud
```
*Detects syntax mismatches, direct database mutations in UI scripts (`DAL004`), float equality hazards (`CAV001`), runtime DAL bugs (`EXT004`/`DAL006`), and untrusted cloud functions.*

### Step 2: Headless Infor LN Connectivity (One-Liner)
Import your `.ionapi` credentials and verify OAuth2 tokens (`--workspace` can be inferred from `--activity` or CWD):
```bash
skill-ln connect --ionapi credentials/PRD_ENV.ionapi --workspace PRD_ENV
skill-ln login --workspace PRD_ENV --status
```
*Validates HTTPS BDE connectivity, refreshes OAuth2 tokens silently when possible, syncs Eclipse `cloudenv`/`connectivity.prefs`, and caches credentials at `~/.ln_studio/tokens/`.*

### Step 3: Launch Native AI Agent MCP Server
Connect your AI Coding Agent (Antigravity, Claude Desktop, Cursor, Gemini CLI) to Infor LN via 34 Stdio MCP tools:
```bash
skill-ln mcp-setup --client antigravity --apply
# or
skill-ln mcp-setup --client claude --apply
# or
skill-ln mcp-setup --client cursor --apply
# or
skill-ln mcp-setup --client gemini --apply
```
👉 *See the [AI Agent Configuration Matrix](docs/skills/ln-studio.md#ai-agent-configuration-matrix) for ready-to-copy JSON configuration blocks.*

---

## What's New in Recent Major Updates

- **Autonomous Build 0640 Loop, JCA Pooling & 3-Channel Auth (`v3.1.0`, [ADR 0034](docs/adr/0034-autonomous-ln-studio-loop-and-build-0640-parity.md))**: Wired in-process `JcaSessionPool` in `mcp-stdio` and auto-managed `ln-daemon` transport (`--no-daemon` opt-out); fixed binary `PropertyBucket` activity resolution, `<project>_dev` routing, `(comp_type, stem)` dirty discovery, and DD dependency ordering; brought all 12 TDE generators & Layer 2 validation into `tde_schema_0640.json` parity with `--push`, `report --from-server`, and real end-to-end `pipeline`; added batched `FglStudio.GetComponentDetails` (20/call + 5m TTL cache), 12-type deep inspection (`--with-cdf`/`--with-ext`), `CmGet`/`StudioComponent.Get` fetch parity, `CheckIn` server `<DR_*>` XML write-back, `<cmSaveBatchNr>` sync on `.ses`/`.tbl`, full `VSC` lifecycle (`vsc` / Tool #34 `ln_vsc`), reactive `401` refresh-and-retry, 3-channel `--access-token` JWT handoff, and lock-safe `connectivity.prefs`.
- **Post-`DV2600547` Auditor, CLI, Validator & Cookbook Hardening (`v3.1.0`, [ADR 0033](docs/adr/0033-post-dv2600547-auditor-cli-and-cookbook-hardening.md))**: Added `DAL008` (`<bic_dal2>` UI globals), `API001` (unknown calls in `dal.*`/`db.*`/`seq.*`/`utc.*`/`stpapi.*`), `EXT004` `table.super()` expression ban, `DMN003` `etol()` literal/macro checks, and allowlisted `|#audit-ignore <RULE>: <reason>` (38 rules total); repaired `extension-hooks --hook`, `doc-read` external CWD KB resolution, and offline `validate` L3 inherited labels / `sel.use.*`; enforced multi-activity checkout drift checks on `inject`/`save-component` (`--force` override); added comma-separated `--name` & `--with-domains` to `sync-reference`; and hardened cookbooks (`06b`, `06d`, `01_ext`, `02_dal`).
- **Eclipse `Ctrl+S` Save-Build Parity & Repaired `compile-source` (`v3.1.0`, [ADR 0032](docs/adr/0032-eclipse-ctrl-s-save-build-parity.md))**: Added unified `save-component` (`save`) CLI & Tool #33 `ln_save_component` (`Put -> Compile -> .rptdsrc/.fnc dependents -> lock-safe .markers sync -> optional VSC`), repaired `build` to `Put` dirty components in DD order first, and fixed `FglStudio.compileSource` (`Bde` mode + XML-escaped payloads + empty-result fault detection).
- **Zero-Clone Distribution, Single-File SQLite KB & 32 MCP Tools ([ADR 0031](docs/adr/0031-production-grade-skill-distribution-and-sqlite-kb.md))**: Split heavy `knowledge/` corpus from lightweight embedded skills (~205 KB, 32 files), normalized `ln-studio` naming, added `ln-kb.db` SQLite FTS5 bundling (`kb-build`, `kb-sync --from-file`, `doc-read`), offline `skill-install` + `doctor`, Safe JSON Merge `mcp-setup`, `install.ps1`/`install.sh` with SHA256 verification, `skills.sh.json` + `.claude-plugin/plugin.json`, and 4 new MCP KB/auditor tools (`ln_fn_search`, `ln_doc_search`, `ln_doc_read`, `ln_audit_4gl`).
- **100% Native Rust Single Source of Truth (`skill-ln`) ([ADR 0028](docs/adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md))**: Retired Python runtime parity under `.agents/skills/`, introduced `schemars`-driven MCP schema validation + `export-mcp-schema`, multi-skill `doc-search` (`progguide`/`studio`/`all`), Pure-Rust golden fixtures, and automated multi-OS release packaging.
- **Label Parity, Cloud SCM & VRC Sync Hardening ([ADR 0023](docs/adr/0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md))**: Single-Line TDE XML invariant, parameterized `<LabelVariant><context>` (`1`/`2`/`10`), session `<fieldLabel>` stripping, Activity-Based Cloud SCM detection, seamless `DR_Create -> CheckOut -> Put/CheckIn`, `VSC.executeVSC`, and post-End-Activity `sync-activity`.
- **Enterprise Safety Hardening**: Authoritative Extension Modeler read-only guardrails ([ADR 0006](docs/adr/0006-ln-studio-extension-readonly-and-lnui-workflow.md), [ADR 0020](docs/adr/0020-extension-modeler-non-context-std-boundary-and-anti-tamper-guardrails.md)) and hard-blocked human commit gates ([ADR 0007](docs/adr/0007-headless-jca-connectivity-scm-and-mcp-server.md)).

<details>
<summary><b>View Release Highlights (Batches 1 - 3)</b></summary>

### 🚀 Batch 3: Headless JCA Connectivity, Explorers, Generators & MCP Server
- **Headless JCA 1.6 Engine**: Direct BDE XML protocol over HTTPS via bundled Eclipse JARs (`JCAAdapter4ERPln-10.8.10.jar`) and JDK 11. No Eclipse GUI required!
- **`.ionapi` Environment Manager**: Multi-tenant credential management (`PRD_ENV`, `DEV_ENV`, `TRN_ENV`), OAuth2 token caching, and Service Account support (`saak`/`sask`).
- **Remote Explorers**: Query Software Projects, Activities, and Components across all 12 types over HTTPS.
- **Complete 12-Component Declarative Generators**: Full Ecore modeling for `.tbl`, `.ses`, `.dmn`, `.lib`, `.mnu`, `.lbl`, `.rpt`, `.msg`, `.qst`, `.fnc`, and `.add`, plus `clone-component`.
- **Pre-Commit SCM Engine & `deploy-test`**: Automated composite testing (`Put` -> `Compile` -> `CRDD` -> `CreateTables` -> `VSC` -> `CheckIn`) live on Activity VRC (`ext`).
- **Hard-Blocked Human Commit Gate**: Calling `end-activity` is hard-blocked to prevent AI agents from accidentally finalizing deliveries.
- **Native Stdio MCP Server**: 16 standard MCP tools exposing the entire toolset to AI agents.

### 🛡️ Batch 2: Extension Modeler Boundary & Local Hook Workflow
- **Extension SCM Interception**: Intercepts writes to Extension Modeler components (`tx*` in `ess`, `est`, `esb`, `esm`, `esr`) with authoritative `ReadOnlyComponentError`, protecting developers from corrupting Studio SCM.
- **Local Project Extension Workflow**: Scaffolding (`new-extension`), Studio "Get" ingestion (`import-extension`), and 1-click clipboard extraction (`extension-hooks`) for `#context_on` 4GL hooks.

### 📚 Batch 1: Studio Build 0640 Dictionaries, Cloud Governance & Standalone Auditor
- **Official Dictionaries**: Extracted 2,266 authoritative bshell functions, keywords, SQL operators, sections, and DAL hooks directly from Studio Build 0640 JARs.
- **Standalone 4GL & DAL Audit Engine**: Zero-dependency Python CLI tool enforcing static rules (block balance, section header typos, DAL contracts, SoC violation, cloud trust, float equality).
- **VS Code Extension Package**: TextMate grammar, 19 snippets, language configuration, and completions.

👉 *Read the full history in [`CHANGELOG.md`](CHANGELOG.md).*
</details>

---

## Pillar 1: Infor LN Studio Automation & MCP Skill (`ln-studio`)

Located in [`.agents/skills/ln-studio/`](docs/skills/ln-studio.md).

### Key Capabilities
- **Headless JCA 1.6 Connectivity**: Connects directly to Infor LN Enterprise Server / CloudSuite via native Rust HTTPS BDE XML (`ln-jca`, zero JDK required).
- **All 12 Component Types Supported**: High-fidelity Ecore XML generation matching official Build 0640 schemas.
- **Pre-Commit SCM Engine**: Automated Check-Out, Uncheckout, Put, Check-In, and `deploy-test` composite testing on Activity VRC.
- **Four-Layer Static Activity Verification**: Audits `.admin`, XML schema facets, `.lbl` cross-references, and 4GL script syntax with safe `--fix`.
- **Native Stdio MCP Server (34 Tools)**: Schema-driven Rust `skill-ln mcp-stdio` with in-process `JcaSessionPool` returning unified JSON tool envelopes.

<details>
<summary><b>View 34 Native MCP Tools & CLI Command Summary</b></summary>

### 34 Registered MCP Tools (4 Consolidated + 26 Studio/SCM + 4 Offline KB & Auditor)
| MCP Tool Name | Lifecycle Phase | Action Description |
|---|---|---|
| `ln_project_activity` | Consolidated | Project info, list/create/open/clean activities, move/clean components |
| `ln_code_intelligence` | Consolidated | Server search, call hierarchy, jump-to-declaration, compile source, report gen |
| `ln_version_diff` | Consolidated | Revision history lookup & structural XML + 4GL script diff |
| `ln_adhoc_compile` | Consolidated | Ad-hoc `FglStudio.compileSource` check without SCM checkout |
| `ln_list_environments` | 1. Environment & Auth | List configured workspaces and cloud environments |
| `ln_login` | 1. Environment & Auth | Verify token status, silent `refresh_token`, or trigger SSO URL |
| `ln_connect` | 1. Environment & Auth | Import `.ionapi` credentials and sync Eclipse preferences |
| `ln_explore_projects` | 2. Remote Exploration | Browse remote Applications and Software Projects |
| `ln_explore_activities` | 2. Remote Exploration | Query open activities and tasks under a project |
| `ln_explore_components` | 2. Remote Exploration | Browse server components across 12 types with `context_xml` & wildcards |
| `ln_create_activity` | 2. Remote Exploration | Create a remote Activity and bootstrap local workspace metadata |
| `ln_clean_activity` | 2. Remote Exploration | Recover stuck locks or workareas on server |
| `ln_create_component` | 3. Modeling & Cloning | Declaratively create any of the 12 Single-Line TDE XML components |
| `ln_clone_component` | 3. Modeling & Cloning | Clone server component into renamed custom activity component |
| `ln_get_component` | 3. Modeling & Cloning | Fetch component (inspect in memory, download Read-Only, export `.cln`) |
| `ln_sync_reference` | 3. Modeling & Cloning | Pull read-only server references & auto-index `.ln_dd_cache.json` |
| `ln_checkout_component` | 4. SCM & Cloud Testing | Check out component on server (hard-blocks Extension Modeler `tx*` objects) |
| `ln_uncheckout_component` | 4. SCM & Cloud Testing | Revert component lock on server and restore local Read-Only copy |
| `ln_put_component` | 4. SCM & Cloud Testing | Upload modified XML to server workarea (`DR_*.Put`) keeping `CheckedOut` |
| `ln_compile_component` | 4. SCM & Cloud Testing | Compile component on LN server without checking in |
| `ln_save_component` | 4. SCM & Cloud Testing | Eclipse `Ctrl+S` save-build (`Put` -> `Compile` -> `.markers`/`.rptdsrc`/`.fnc` dependents) |
| `ln_checkin_component` | 4. SCM & Cloud Testing | Put/CheckIn (auto `DR_Create -> CheckOut` for new objects) |
| `ln_checkout_activity`, `ln_checkin_activity` | 4. SCM & Cloud Testing | Bulk activity-wide CheckOut / CheckIn ordered by dependency |
| `ln_deploy_test` | 4. SCM & Cloud Testing | Composite deployment (`Put` -> `Compile` -> `CRDD` -> `Tables` -> `VSC` -> `CheckIn`) |
| `ln_validate_activity` | 5. Verification & Gate | Run 4-layer static/online activity validation with safe `--fix` |
| `ln_prepare_end_activity` | 5. Verification & Gate | Pre-commit verifier (`ValidateDevelopmentActivity` + `VSC.executeVSC`) |
| `ln_sync_activity` | 5. Verification & Gate | Post-End-Activity VRC sync keeping local `CheckedOut`/`Dirty` edits safe |
| `ln_vsc` | 5. Verification & Gate | VSC lifecycle suite: Tier-1 `check`/`list`/`help` and Tier-3 `accept`/`decline` |
| `ln_end_activity` | 5. Verification & Gate | Hard-blocked safety gate enforcing human review in LN Studio ([ADR 0007](docs/adr/0007-headless-jca-connectivity-scm-and-mcp-server.md)) |
| `ln_fn_search` | 6. Offline KB & Audit | Search 2,266 bshell functions (`--cloud-only`, category filter) |
| `ln_doc_search` | 6. Offline KB & Audit | Full-text search across `knowledge/` or `ln-kb.db` (`progguide`/`studio`/`all`) |
| `ln_doc_read` | 6. Offline KB & Audit | Read full Markdown pages or line ranges from `./knowledge` or `ln-kb.db` |
| `ln_audit_4gl` | 6. Offline KB & Audit | Offline 38-rule 4GL/DAL2/Extension static analysis (`--cloud`, `--strict`) |

### Quick CLI Examples (Sanitized)
```bash
# Explore environments & servers:
skill-ln environments
skill-ln connect --ionapi PRD_ENV.ionapi --workspace PRD_ENV
skill-ln explorer --type table --filter "tx*" --project PROJ_CUSTOM_01

# Declaratively generate components:
skill-ln table --spec schema.yaml
skill-ln clone-component --source-type report --source-name tdsls440101000 --target-name txsls440101000 --activity ACT_DEV_001

# Deploy & test on Cloud Activity VRC:
skill-ln deploy-test --type table --name txcmg011 --mode compile-only --activity ACT_DEV_001
skill-ln prepare-end-activity --activity ACT_DEV_001
```

👉 *See the full [ln-studio Guide](docs/skills/ln-studio.md) for detailed CLI commands, schema specifications, and MCP configuration.*
</details>

---

## Pillar 2: Programmer's Guide, Dev Tools & Audit Engine (`erp-ln-progguide`)

Located in [`.agents/skills/erp-ln-progguide/`](docs/skills/erp-ln-progguide.md) (backed by `knowledge/progguide/`).

### Key Capabilities
- **5,086 Reference Pages** (`5,118` total across `knowledge/` & `ln-kb.db`): Comprehensive Markdown reference covering bshell functions, SQL, Extension Modeler, public interfaces, and dev tools.
- **2,266 Authoritative Bshell Functions**: Complete Build 0640 runtime catalog with Cloud Multi-Tenant Trust ratings.
- **Standalone 4GL & DAL Audit Engine (`skill-ln audit-4gl`)**: Zero-dependency native Rust static analyzer enforcing 38 rules (`ln-linter`).
- **6 Actionable Architectural Cookbooks**: Prescriptive best practices for enterprise development.
- **Single-Line Grep Index**: `FUNCTION_INDEX.md` designed specifically for AI agent token efficiency.

<details>
<summary><b>View Key Static Audit Rules (38 Total) & Architectural Cookbooks</b></summary>

### Key Static Audit Engine Rules (38 Rules Enforced by `ln-linter`)
| Rule ID | Category | Severity | Description & Impact |
|---|---|---|---|
| `TBL001` | Semantic | `ERROR` [Exit 1] | Enforces `table t<tablename>` declaration in `declaration:` for all referenced tables |
| `TBL002` | Schema | `ERROR` [Exit 1] | Verifies `<table>.<field>` references against `.ln_dd_cache.json` (with server fallback) |
| `DMN001` | Schema | `ERROR` [Exit 1] | Verifies `domain <domain_name>` declarations against `.ln_dd_cache.json` |
| `DMN003` | Schema | `ERROR` / `WARN` | Flags raw integer literals, cross-domain enum comparisons, and `etol(<enum>) = <int/macro>` |
| `SYN001` | Syntax | `ERROR` [Exit 1] | Recursive-Descent AST block balance (`select/endselect`, `if/endif`, `#define`) |
| `SYN002` | Syntax | `WARNING` [Exit 0] | Misspelled 4GL section headers with official dictionary suggestions |
| `API001` | Semantic | `ERROR` [Exit 1] | Rejects unrecognized calls in reserved namespaces (`dal.*`, `db.*`, `seq.*`, `utc.*`, `stpapi.*`) |
| `DAL001` | Contract | `ERROR` [Exit 1] | Rejection of interactive dialogs (`message()`, `ask.enum()`) in DAL2 and Extensions |
| `DAL002` | Contract | `ERROR` [Exit 1] | Enforcement of DAL field hook signatures (`long i.mode`, `long has_changed`) |
| `DAL003` | Contract | `ERROR` [Exit 1] | Validation of hook return types |
| `DAL004` | Architecture | `ERROR` [Exit 1] | Prohibition of direct database mutations (`db.insert`, `db.update`) in UI scripts (supports allowlisted `|#audit-ignore DAL004: <reason>`) |
| `DAL008` | Contract | `ERROR` [Exit 1] | Forbids `<bic_dal2>`-poisoned UI globals (`prog.name$`, `attr.*`, `marked`) in DAL2 / Table Extensions |
| `EXT004` | Extension | `ERROR` [Exit 1] | Enforces `get.long.arg()` before `table.super()`, standalone `table.super()` calls, and `-DAL_NEW`/`-DAL_UPDATE` |
| `CLD001` | Governance | `ERROR` [Exit 1] | Rejection of untrusted bshell functions in Cloud Multi-Tenant mode (`--cloud`) |
| `CLD002` | Governance | `WARNING` [Exit 0] | Warnings on deprecated bshell functions |
| `INC001` | Semantic | `ERROR` [Exit 1] | Verification of required header includes (`#include <...>`) |
| `CAV001` | Caveat | `WARNING` [Exit 0] | Direct float equality comparisons (`== 0.0`); recommends `double.cmp()` |
| `CAV003` | Caveat | `ERROR` [Exit 1] | Intra-file Call Graph detection of direct and transitive nested transactions |
| `HDR001` | Header | `WARNING` [Exit 0] | Enforces Revision History & `Coding Std: Skill_LN` credit on custom `tx*` scripts |

### 6 Architectural Best Practices Cookbooks
1. [`01_extension_hooks_cookbook.md`](.agents/skills/erp-ln-progguide/references/best_practices/01_extension_hooks_cookbook.md): Table/Session hook lifecycles, CDF recipes, `DALHOOKERROR`, Cloud governance.
2. [`02_dal_architecture_and_business_logic.md`](.agents/skills/erp-ln-progguide/references/best_practices/02_dal_architecture_and_business_logic.md): Separation of Concerns (SoC), DAL 1 vs 2, business methods.
3. [`03_sql_query_optimization_and_transactions.md`](.agents/skills/erp-ln-progguide/references/best_practices/03_sql_query_optimization_and_transactions.md): Embedded Baan SQL, index alignment, array fetching, `db.retry.point()`.
4. [`04_data_model_and_domain_design.md`](.agents/skills/erp-ln-progguide/references/best_practices/04_data_model_and_domain_design.md): Domain modeling, referential integrity, safe 2-step `crdd` table reconfiguration.
5. [`05_session_and_mmt_patterns.md`](.agents/skills/erp-ln-progguide/references/best_practices/05_session_and_mmt_patterns.md): Session types 1-4, MMT Controller & Satellite synchronization.
6. [`06_4gl_coding_standards_and_caveats.md`](.agents/skills/erp-ln-progguide/references/best_practices/06_4gl_coding_standards_and_caveats.md): Domains vs primitives, buffer collision prevention, float equality caveats (`double.cmp`), 1-based arrays.

👉 *See the full [erp-ln-progguide Guide](docs/skills/erp-ln-progguide.md) for detailed reference documentation and audit engine usage.*
</details>

---

## Pillar 3: VS Code Extension Assets Package (`export/vscode`)

Located in [`export/vscode/`](export/vscode/README.md). Ready-to-use artifacts for authoring modern VS Code extensions:

- **TextMate Grammar** ([`syntaxes/baan4gl.tmLanguage.json`](export/vscode/syntaxes/baan4gl.tmLanguage.json)): Complete syntax highlighting covering 80 keywords, 92 SQL operators, section headers, DAL hooks, pipe comments, and bshell functions.
- **Code Snippets** ([`snippets/baan4gl.code-snippets`](export/vscode/snippets/baan4gl.code-snippets)): 19 rich code snippets for official Studio templates, modern DAL2 hooks, and retry-point transactions.
- **Language Configuration** ([`language-configuration.json`](export/vscode/language-configuration.json)): Comment rules (`|`), bracket pairs, quote auto-closing, and 4GL block folding.
- **Hover & Completion Dataset** ([`completions.json`](export/vscode/completions.json)): 2,491 structured completion proposals covering bshell functions, predefined variables, and DAL hooks.

---

## Zero-Clone Installation & Agent Setup

Install `skill-ln`, lightweight embedded skills (~205 KB), and the single-file SQLite knowledge base (`ln-kb.db`) without cloning the repository:

### 1. One-Liner Installers (with SHA256 Verification)
```powershell
# Windows PowerShell (installs binary to %LOCALAPPDATA%\skill-ln\bin, verifies SHA256, syncs ln-kb.db, runs doctor)
irm https://raw.githubusercontent.com/VerginEvil/Skill_LN/main/install.ps1 | iex

# If PowerShell ExecutionPolicy blocks local scripts, download and run with -ExecutionPolicy Bypass:
Invoke-WebRequest -Uri https://raw.githubusercontent.com/VerginEvil/Skill_LN/main/install.ps1 -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Agent antigravity
```

```sh
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/VerginEvil/Skill_LN/main/install.sh | sh
```

### 2. Install Lightweight Skills & Register MCP (Offline-Ready)
```bash
# Extract embedded lightweight skills (also auto-migrates legacy ln_studio_skill/)
skill-ln skill-install --agent antigravity --global   # or claude | cursor | gemini | standard

# Register MCP server safely (merges only 'infor-ln-studio' into existing config)
skill-ln mcp-setup --client antigravity --apply   # or claude | cursor | gemini
skill-ln doctor
```

### 3. Ecosystem Package Managers (`vercel-labs/skills` & Claude Code)
```bash
# Install lightweight skills via vercel-labs/skills (skills.sh.json)
npx skills add VerginEvil/Skill_LN

# Or add as a Claude Code plugin (.claude-plugin/plugin.json)
```

### 4. Manual ZIP & Air-Gapped / Firewall Fallback (Enterprise Windows)
If corporate firewall, proxy, or PowerShell policy blocks bootstrap scripts:
1. Download `skill-ln-v3.1.0-x86_64-pc-windows-msvc.zip`, `ln-kb.db`, and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/VerginEvil/Skill_LN/releases/latest).
2. Verify SHA256 in PowerShell: `Get-FileHash .\skill-ln-v3.1.0-x86_64-pc-windows-msvc.zip -Algorithm SHA256` and `Get-FileHash .\ln-kb.db -Algorithm SHA256`.
3. Extract `skill-ln.exe` to a folder on `PATH` (e.g. `%LOCALAPPDATA%\skill-ln\bin`), then run:
```powershell
skill-ln kb-sync --from-file .\ln-kb.db
skill-ln skill-install --agent antigravity --global
skill-ln mcp-setup --client antigravity --apply
skill-ln doctor
```

### 5. Updating Existing Installations (Windows)
- **Zero-Clone Machine (No Repo):**
  - Online: re-run `install.ps1`, then refresh skills with `skill-ln skill-install --agent antigravity --global` and verify via `skill-ln doctor`.
  - Offline: replace `skill-ln.exe`, then run `skill-ln kb-sync --from-file .\ln-kb.db`, `skill-ln skill-install --agent antigravity --global`, and `skill-ln doctor`.
- **Local `Skill_LN` Developer Repo:**
  ```powershell
  python scripts/run_checks.py --install-bin    # Builds release skill-ln.exe into ~/.cargo/bin/
  python scripts/run_checks.py --sync-skill     # Runs full suite & syncs ~/.gemini/config/skills/
  skill-ln kb-build --source knowledge --out "$env:USERPROFILE\.ln_studio\kb\ln-kb.db"
  skill-ln doctor
  ```

| Agent Platform | Reference & Audit Skill (`erp-ln-progguide`) | Studio Assistant Skill (`ln-studio`) |
|---|---|---|
| **Claude Code** | `~/.claude/skills/erp-ln-progguide/` | `~/.claude/skills/ln-studio/` |
| **OpenClaw** | `~/.openclaw/skills/erp-ln-progguide/` | `~/.openclaw/skills/ln-studio/` |
| **Cursor** | `.cursor/skills/erp-ln-progguide/` | `.cursor/skills/ln-studio/` |
| **Gemini CLI** | `~/.gemini/skills/erp-ln-progguide/` | `~/.gemini/skills/ln-studio/` |
| **Antigravity (Global Cache)** | `~/.gemini/config/skills/erp-ln-progguide/` | `~/.gemini/config/skills/ln-studio/` |
| **Antigravity (Home Repo Workspace)** | `.agents/skills/erp-ln-progguide/` | `.agents/skills/ln-studio/` |

---

## Automated Test Suite

The repository includes an automated verification gateway combining hermetic Rust workspace tests + `clippy`, `skill-ln` black-box checks, `schemars` 34-tool parity verification, manifest version sync, and Dev/CI Python tests (`scripts/tests/`):

```bash
# Run unified repository checks (syntax, layout, lint, hygiene, 34-tool parity, manifests, Clippy, Rust + Dev/CI Python tests) and sync skills:
python scripts/run_checks.py --sync-skill
```

```text
=== [1/4] Checking Python Syntax Compilation (Dev/CI scripts/) ===
[PASS] Python syntax clean across scripts/.

=== [2/4] Checking Single-XML TDE Layout Compliance ===
[PASS] Single-XML layout compliance clean.

=== [3/4] Checking Skill & Rule Markdown Lint Gate (SKILL <= 80L / 45w, rules <= 60L) ===
[PASS] Skill & rule markdown lint clean.

=== [3b/5] Checking Tracked Hygiene & Leak Guardrail ===
[PASS] Hygiene scan clean.

=== [3c/5] Checking Rust-to-Doc MCP Schema Parity ===
[PASS] Rust-to-Doc MCP schema parity verified (34 tools exported & documented).

=== [3d/5] Checking Ecosystem Manifests & Version Sync Gate ===
[PASS] Ecosystem manifests & version sync verified (v3.1.0, skills=['erp-ln-progguide', 'ln-studio']).

=== [4/4] Running Rust Core & Dev/CI Test Suites ===
[PASS] Full verification suite passed cleanly.

=======================================================
 [ALL CHECKS PASSED] Repository is ready for delivery! 
=======================================================
```

---

## Directory Layout

```text
Skill_LN/
├── README.md                         # Main repository documentation (Executive Developer Portal)
├── CHANGELOG.md                      # Release notes & version history (Keep a Changelog)
├── LICENSE                           # Open source MIT license
├── AGENTS.md                         # Home Repo steering & verification guidelines (<= 60L)
├── CLAUDE.md                         # Claude Code pointer (@AGENTS.md)
├── install.ps1                       # Windows Zero-Clone installer (with SHA256 verification)
├── install.sh                        # macOS/Linux Zero-Clone installer (with SHA256 verification)
├── skills.sh.json                    # Ecosystem skills manifest (vercel-labs/skills)
├── .claude-plugin/plugin.json        # Claude Code plugin & MCP manifest
│
├── rust/                             # Native Rust Single Source of Truth (`skill-ln`) & crates
│   ├── crates/                       # ln-auth, ln-daemon, ln-eclipse-compat, ln-jca, ln-kb, ln-linter, ln-model, ln-scm, ln-verify
│   └── bins/skill-ln/                # Native CLI, 34-tool schemars MCP server & schema exporter
│
├── .agents/                          # Antigravity-first workspace rules & lightweight skills
│   ├── rules/                        # Modular progressive-disclosure rules (always_on / model_decision)
│   └── skills/
│       ├── ln-studio/                # PILLAR 1: Lightweight Studio CLI/MCP Skill & Templates
│       │   ├── SKILL.md              # AI agent skill definition (<= 80 lines)
│       │   ├── references/           # CLI, MCP, Schema, XML & Report Designer quick guides
│       │   └── templates/            # Component YAML & XML authoring templates
│       └── erp-ln-progguide/         # PILLAR 2: Lightweight 4GL Cookbooks & Script Templates
│           ├── SKILL.md              # AI agent skill definition (<= 80 lines)
│           ├── references/           # 6 Cookbooks (01-06d) & Studio Syntax Completion
│           └── templates/            # Official Studio script templates
│
├── knowledge/                        # Full Infor LN Knowledge Base (5,118 MD pages & JSON DBs, compiled into ln-kb.db)
│   ├── progguide/                    # functions_db.json, guide, sql, extensions, odata, integration, public_interfaces, afs, dev_tools
│   └── studio/                       # Studio App/Admin (2026.12) & Report Designer full manuals
│
├── export/vscode/                    # PILLAR 3: VS Code Extension Production Assets
│   ├── README.md                     # VS Code package wiring guide
│   ├── syntaxes/                     # TextMate grammar (baan4gl.tmLanguage.json)
│   ├── snippets/                     # 19 official Baan 4GL code snippets
│   ├── language-configuration.json   # Bracket, comment, and folding rules
│   └── completions.json              # 2,491 hover and completion proposals
│
├── scripts/                          # CI/CD gates and offline developer tooling
│   ├── run_checks.py                 # 4-pillar checks gateway (--sync-skill, --install-bin, --pre-commit)
│   ├── package_release.py            # Automated packaging for GitHub Release ZIPs & skill-ln.exe
│   ├── developer/
│   │   ├── java_bridge/              # Developer/oracle Java helpers (not used at runtime)
│   │   └── kb_pipeline/              # Offline KB ETL converters (CHM/PDF/TXT -> Markdown/JSON)
│   └── tests/                        # Dev/CI & KB ETL Python unit tests
│
├── docs/                             # Architecture Decision Records (ADRs) & Knowledge
│   ├── glossary/GLOSSARY.md          # Infor LN terminology, domains, and concepts
│   ├── adr/                          # Architecture Decision Records (ADR 0001 - 0034)
│   ├── skills/                       # Detailed guides for erp-ln-progguide & ln-studio
│   ├── agents/                       # AI Agent domain & issue tracking guidelines
│   ├── plans/                        # Architecture & implementation plans
│   └── MAINTENANCE_GUIDE.md          # Long-term maintenance and release runbook
│
└── .github/workflows/                # GitHub Actions Workflows
    ├── ci.yml                        # Automated PR & main Rust+CI quality gate + Zero-Clone smoke test
    └── release.yml                   # Multi-OS release packaging (binaries, skill zips, ln-kb.db, SHA256SUMS.txt)
```

---

## Credits & Maintainer

**Created and Maintained by:**
- **Natthaphon Srikasem** — Lead Developer & Senior ERP Technical Consultant
- **Reinvention Co., Ltd.** — Enterprise Cloud & AI Engineering

Dedicated to advancing autonomous, high-velocity, and safe enterprise development on Infor ERP LN and Infor LN Studio.
