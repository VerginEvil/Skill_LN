[⬅️ Back to Skill_LN Main Repository](../../README.md)

---

# Baan 4GL Programmer's Guide, Dev Tools & Standalone Audit Engine (`erp-ln-progguide`)

[![Infor LN](https://img.shields.io/badge/Infor%20LN-10.8%20%7C%20Baan%204GL-0052CC?style=flat)](https://www.infor.com)
[![Docs](https://img.shields.io/badge/Docs-5%2C086%20Pages-4CAF50?style=flat)](#knowledge-base-contents)
[![Bshell API](https://img.shields.io/badge/Bshell%20API-2%2C266%20Functions-FF9800?style=flat)](#1-authoritative-bshell-functions-database-functions_dbjson)
[![Static Auditor](https://img.shields.io/badge/Auditor-Rust%20CLI-9C27B0?style=flat)](#standalone-4gl--dal-audit-engine-skill-ln-audit-4gl)

> **Comprehensive developer reference, runtime API dictionary, architectural cookbook suite, and native Rust static verification engine for Infor ERP LN, Baan 4GL/3GL, DAL 2, Extension Modeler, and Infor Cloud Multi-Tenant governance.**

---

## Table of Contents

- [Overview & Key Metrics](#overview--key-metrics)
- [Workflow Architecture](#workflow-architecture)
- [Standalone 4GL & DAL Audit Engine (`skill-ln audit-4gl`)](#standalone-4gl--dal-audit-engine-skill-ln-audit-4gl)
  - [Industry-Standard Linter Rule Matrix (38 Rules)](#industry-standard-linter-rule-matrix)
  - [CI/CD Exit Code Behavior](#cicd-exit-code-behavior)
  - [Before & After 4GL Code Showcase](#before--after-4gl-code-showcase)
  - [CLI Syntax & Examples](#cli-syntax--examples)
- [Problem-Driven Architectural Cookbooks Selection Guide](#problem-driven-architectural-cookbooks-selection-guide)
- [Why Single-Line Index? (AI Context Token Optimization)](#why-single-line-index-ai-context-token-optimization)
- [Knowledge Base Contents](#knowledge-base-contents)
- [Coding Standards & Architectural Guardrails](#coding-standards--architectural-guardrails)
- [Fast Search CLI Tools (`skill-ln fn-search`, `doc-search` & `doc-read`)](#fast-search-cli-tools-skill-ln-fn-search-doc-search--doc-read)
- [Automated Test Suite](#automated-test-suite)
- [Directory Layout](#directory-layout)

---

## Overview & Key Metrics

The `erp-ln-progguide` skill converts official Infor documentation, Studio Build 0640 runtime reflection, and decades of enterprise development expertise into structured, grep-ready, token-efficient Markdown:

| Metric | Quantity | Scope / Description |
|---|---|---|
| **Documentation Pages** | **5,086** | UTF-8 Markdown converted from official Infor manuals & references (`5,118` total with `ln-studio` in `ln-kb.db`) |
| **Authoritative Bshell Functions** | **2,266** | Complete Build 0640 catalog with Cloud Multi-Tenant Trust ratings |
| **Public Interfaces & Extensions** | **1,896** | Cloud public interfaces (`102026` through `2027.01`), On-Premises ES 10.8 matrix, and DLL APIs (`tdext*`, `whext*`, `ttext*`) |
| **AFS Primitives** | **All `stpapi.*`** | Automated Function Server APIs with signatures and parameters |
| **Development Tools Chapters** | **13** | Software components, Data Dictionaries, `crdd` table reconfiguration, SCM, PMC |
| **Architectural Cookbooks** | **6** | Prescriptive guides covering DAL2, SoC, transactions, domains, MMT, caveats |
| **Official Script Templates** | **9** | Studio templates (`DalTwo.dal`, `UIDatabase.cln`, `UserExitDLL.ue`, etc.) |
| **Audit Engine Rules** | **38** | Zero-dependency native Rust static analyzer (`skill-ln audit-4gl`) checking syntax, reserved APIs, DAL contracts, extensions, SQL, headers & cloud trust |

---

## Workflow Architecture

```mermaid
flowchart TD
    subgraph Input["Input Source Code / Query"]
        SRC["Baan 4GL / DAL2 / UEDLL Script"]
        Q["Developer / AI Agent Query"]
    end

    subgraph Intelligence["Skill Intelligence & Reference"]
        FINDEX["FUNCTION_INDEX.md\nSingle-line Grep-ready Catalog"]
        FDB["functions_db.json\n2,266 Bshell Functions + Cloud Trust"]
        COOKBOOKS["6 Best Practice Cookbooks\nDAL2, SQL, Domains, MMT, Caveats"]
        DEVTOOLS["13 Development Tools Chapters\nData Dictionaries, crdd, SCM, PMC"]
        SEARCH["skill-ln fn-search / doc-search / doc-read\nSQLite FTS5 (ln-kb.db) & Directory Search"]
    end

    subgraph AuditEngine["Native Rust Audit Engine (skill-ln audit-4gl)"]
        SYN["SYN001-002: Syntax & Block Balance"]
        DAL["DAL001-008: DAL Contracts, Old Values & UI Globals"]
        EXT["EXT001-004: Extension Modeler & table.super()"]
        CLD["CLD001-002 / API001: Cloud Trust & Reserved APIs"]
        SQL["SQL008-011 / CAV001-005: SQL & Precision"]
    end

    subgraph Output["Verified Enterprise Code"]
        REPORT["Audit Report\nText or JSON (0 errors)"]
        DEPLOY["Production Ready for LN Studio / Cloud VRC"]
    end

    Q --> FINDEX
    Q --> SEARCH
    SEARCH --> COOKBOOKS
    SEARCH --> DEVTOOLS
    FINDEX --> FDB

    SRC --> AuditEngine
    SYN --> REPORT
    DAL --> REPORT
    EXT --> REPORT
    CLD --> REPORT
    SQL --> REPORT
    REPORT --> DEPLOY

    classDef blue fill:#e3f2fd,stroke:#1e88e5,stroke-width:2px;
    classDef green fill:#e8f5e9,stroke:#43a047,stroke-width:2px;
    classDef purple fill:#f3e5f5,stroke:#8e24aa,stroke-width:2px;
    class Input,Output green;
    class Intelligence blue;
    class AuditEngine purple;
```

---

## Standalone 4GL & DAL Audit Engine (`skill-ln audit-4gl`)

A high-performance, **zero-dependency** native Rust static analyzer powered by [`ln-linter`](../../rust/crates/ln-linter/) and invoked via `skill-ln audit-4gl`. Runs in milliseconds offline (no Python, Eclipse GUI, or Java required).

### Industry-Standard Linter Rule Matrix

Modeled after modern static analyzers (Ruff, ESLint, Semgrep), `skill-ln audit-4gl` enforces **38 rules** with clear severities, cloud impacts, and remediation actions (`--strict` promotes warnings to exit code 1; allowlisted rules `DAL004`, `DBG001`, `DMN003`, `SQL011` support `|#audit-ignore <RULE>: <reason>`):

| Rule ID | Category | Severity & Exit Code | Cloud Multi-Tenant Impact | Description & Recommended Action |
|---|---|---|---|---|
| `SYN001` | Syntax / AST | `ERROR` [Exit 1] | **Critical** (Compile Failure) | AST recursive-descent block balance check (`select/endselect`, `if/endif`, `for/endfor`, `case/endcase`, `{}`). |
| `SYN002` | Syntax | `WARNING` [Exit 0] | Minor | Misspelled 4GL section headers. Compares against official dictionary and suggests nearest valid header. |
| `API001` | Semantic | `ERROR` [Exit 1] | **Critical** (Unresolved Ref) | Flags unrecognized calls in reserved bshell namespaces (`dal.*`, `db.*`, `seq.*`, `utc.*`, `stpapi.*`) absent from the 2,266-function KB and AFS catalog. |
| `TBL001` | Semantic | `ERROR` [Exit 1] | **High** (Runtime Fault) | Referenced table (`<pkg><mod><num>.<field>`) missing `table t<table>` declaration in `declaration:` section. |
| `TBL002` | Schema | `ERROR` [Exit 1] | **High** (Schema Mismatch) | Referenced `<table>.<field>` does not exist in `.ln_dd_cache.json`. (Supports `--dd-cache` and `--dd-dir` Data Dictionary dumps via `import-dd-txt`). |
| `DMN001` | Schema | `ERROR` [Exit 1] | **High** (Schema Mismatch) | Declared `domain <domain_name>` does not exist in `.ln_dd_cache.json`. |
| `DMN003` | Schema | `ERROR` / `WARNING` | **High** (Logic Inversion) | Flags raw integer literals, cross-domain enum comparisons, and `etol(<enum>) = <int/macro>`. |
| `DAL001` | Contract | `ERROR` [Exit 1] | **Prohibited** (Server Crash) | Interactive dialog calls (`message()`, `ask.enum()`, `box()`) inside DAL2 or Table Extensions. Use `dal.set.error.message()`. |
| `DAL002` | Contract | `ERROR` [Exit 1] | **Critical** (Hook Failure) | Invalid parameter signature in DAL field hooks (e.g. missing `long i.mode` on `.update`, `long has_changed` on `.check`). |
| `DAL003` | Contract | `ERROR` [Exit 1] | **Critical** (Hook Failure) | Invalid hook return type (e.g. `void` when hook must return `long` or returning expression in `void`). |
| `DAL004` | Architecture | `ERROR` [Exit 1] | **Prohibited** (SoC Breach) | Direct database mutation statements (`db.insert`, `db.update`, `db.delete`) in UI scripts. Business logic must reside in DAL2 unless ADR-suppressed via `|#audit-ignore DAL004: <reason>`. |
| `DAL008` | Contract | `ERROR` [Exit 1] | **Critical** (Compile Failure) | Forbids `<bic_dal2>`-poisoned UI globals (`prog.name$`, `form.curr`, `attr.*`, `fattr.*`, `marked`, `actual.occ`, `filled.occ`, `curr.key`) in DAL2 and Table Extensions. |
| `EXT004` | Extension | `ERROR` [Exit 1] | **Critical** (Compile / Hook Skip) | Enforces `get.long.arg()` before `table.super()`, standalone `table.super()` (no assignment/expression), and `-DAL_NEW`/`-DAL_UPDATE` handling. |
| `CLD001` | Governance | `ERROR` [Exit 1] | **Prohibited** (Cloud Blocked) | Calling untrusted bshell functions (`run.prog()`, `hostname$()`, `shell()`) in Cloud Multi-Tenant mode (`--cloud`). |
| `CLD002` | Governance | `WARNING` [Exit 0] | Deprecation | Using deprecated bshell functions. Recommends modern replacement functions. |
| `INC001` | Semantic | `ERROR` [Exit 1] | **Critical** (Compile Failure) | Calling runtime functions without their required `#include` header (e.g. `Json.*` without `<bic_json>`). |
| `CAV001` | Caveat | `WARNING` [Exit 0] | **High Risk** (Rounding Bug) | Direct float equality comparisons (`== 0.0` or `!= 100.0`). Recommends `double.cmp(a, b, epsilon) == 0`. |
| `CAV003` | Caveat | `ERROR` [Exit 1] | **Critical** (Deadlock Hazard) | Intra-file Call Graph detection of direct or transitive nested transaction boundaries (`db.retry.point()`, `commit.transaction()`). |
| `HDR001` | Header / Hygiene | `WARNING` [Exit 0] | Traceability | Custom `tx*` script missing Revision History (`|* YYYY-MM-DD | <Ticket> | <Task Name> | <Author>`) or `|* Coding Std: Skill_LN (erp-ln-progguide)` (inside `#context_on "declarations"` for `txes*` extensions). |

### CI/CD Exit Code Behavior
- **Exit Code 0 (Success)**: Clean audit or only warnings emitted (under default non-strict mode).
- **Exit Code 1 (Failure)**: One or more `ERROR` rules triggered, or `--strict` flag enabled with active warnings. **Blocks pull requests and CI pipelines**.

---

### Before & After 4GL Code Showcase

#### 1. Separation of Concerns Violation (`DAL004`)
*Bad: Direct database mutation inside UI session script.*
```diff
 choice.modify.set:
 on.choice:
-    | VIOLATION: DAL004 - Direct db.update in UI Script
-    select txcmg011.*
-    from   txcmg011 for update
-    where  txcmg011.btno = :txcmg011.btno
-    selectdo
-        txcmg011.stat = txcmg.stat.processed
-        db.update(ttxcmg011, db.retry)
-        commit.transaction()
-    endselect

+    | COMPLIANT: Trigger DAL business method from UI Script
+    dal.start.business.method("txcmg011", "process.billing.batch", l.ret)
```

#### 2. Floating-Point Equality Hazard (`CAV001`)
*Bad: Direct equality on IEEE 754 floating-point amounts.*
```diff
 function extern long txcmg011.tamt.is.valid()
 {
-    | VIOLATION: CAV001 - Direct float equality comparison
-    if txcmg011.tamt == 0.0 then
-        dal.set.error.message("@txcmg:zero_amount_not_allowed")
-        return(DALHOOKERROR)
-    endif

+    | COMPLIANT: Epsilon-based comparison via double.cmp()
+    if double.cmp(txcmg011.tamt, 0.0, 0.0001) == 0 then
+        dal.set.error.message("@txcmg:zero_amount_not_allowed")
+        return(DALHOOKERROR)
+    endif
     return(0)
 }
```

#### 3. Extension Modeler `#include` Scope Boundary (`EXT001`)
*Bad: Placing `#include` outside `#context_on "declarations"` in extension source.*
```diff
-| VIOLATION: EXT001 - Direct include outside context block is ignored by LN UI generator
-#include <bic_json>

 #context_on "declarations"
+    | COMPLIANT: Header includes must reside inside declarations context
+    #include <bic_json>
     table ttxcmg011
 #context_off
```

---

### CLI Syntax & Examples

```bash
# 1. Audit a single DAL2 script
skill-ln audit-4gl path/to/txcmg011.dal --mode dal2

# 2. Audit in strict Cloud Multi-Tenant governance mode with Data Dictionary folder
skill-ln audit-4gl path/to/txcmg0110m100.cln --cloud --strict --dd-dir "Table Definitions"

# 3. Audit and output machine-readable JSON for CI/CD
skill-ln audit-4gl path/to/txcmg011.dal --json
```

---

## Problem-Driven Architectural Cookbooks Selection Guide

Instead of browsing arbitrary files, select the appropriate architectural cookbook based on your current engineering task:

| If You Are Developing... | Your Specific Challenge | Recommended Cookbook | Key Architectural Concepts Covered |
|---|---|---|---|
| **Last-Mile Customizations** | Writing Table (`est`) or Session (`ess`) extensions in Infor Cloud | [`01_extension_hooks_cookbook.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/01_extension_hooks_cookbook.md) | Hook lifecycles, CDF recipes, `DALHOOKERROR`, cloud governor limits (5,000ms, 5MB output) |
| **Core Entity Business Logic** | Building new tables, validation hooks, or default values | [`02_dal_architecture_and_business_logic.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/02_dal_architecture_and_business_logic.md) | Separation of Concerns (SoC), DAL2 property hooks (`.update`, `.check`), business methods |
| **High-Volume SQL Batch Jobs** | Eliminating slow queries, table scans, or lock deadlocks | [`03_sql_query_optimization_and_transactions.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/03_sql_query_optimization_and_transactions.md) | Index leading fields, array fetching (`as prepared set`), `db.retry.point()`, locking hierarchy |
| **Data Models & Database Tables** | Defining domains, foreign keys, or running table `crdd` | [`04_data_model_and_domain_design.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/04_data_model_and_domain_design.md) | Domain typing, referential integrity, safe 2-step `crdd` reconfiguration (runtime vs app) |
| **Multi-Table User Interfaces** | Designing parent/child forms with synced grid lines | [`05_session_and_mmt_patterns.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/05_session_and_mmt_patterns.md) | Session types 1-4, MMT Controller with Satellites, Form Commands, localized labels |
| **Subshell & 4GL Logic** | Avoiding precision bugs, buffer collisions, or array bounds | [`06_4gl_coding_standards_and_caveats.md`](../../.agents/skills/erp-ln-progguide/references/best_practices/06_4gl_coding_standards_and_caveats.md) | Domain vs primitive typing, buffer collision prevention, float equality (`double.cmp`), 1-based arrays |

---

## Why Single-Line Index? (AI Context Token Optimization)

In [`FUNCTION_INDEX.md`](../../knowledge/progguide/references/FUNCTION_INDEX.md), all **2,266 bshell functions** are deliberately constrained to a **single physical line** per function:

```markdown
- **Json.getString** | [Cloud: Trusted] [Scope: all] [Inc: <bic_json>] | `string Json.getString( ... )` -> `references/guide/progguide/functions_json/jsongetstring.md`
```

### Architectural Rationale for AI Coding Agents:
1. **Zero Context Bloat**: Multi-line function documentation consumes thousands of tokens when loaded into LLM prompts. A single physical line allows an AI agent to use `grep` or `ripgrep` to fetch the exact signature, include header, and cloud trust status in **under 50 tokens**.
2. **Sub-Second Lookup**: Agents do not need to parse large JSON files or perform deep AST queries. A simple regex (`grep -i "^- \*\*Json\."`) returns all matching signatures instantly.
3. **Deterministic Cloud Governance**: The `[Cloud: Trusted]` or `[Cloud: Untrusted]` flag is parsed at a glance by agents before generating code for Infor Cloud Multi-Tenant environments.

---

## Knowledge Base Contents

### 1. Authoritative Bshell Functions Database (`functions_db.json`)
Located in [`knowledge/progguide/index/functions_db.json`](../../knowledge/progguide/index/functions_db.json), indexing all 2,266 bshell functions from Infor LN Studio 10.8 Build 0640.

### 2. Development Tools (13 Complete Chapters)
Located in [`knowledge/progguide/references/DEV_TOOLS_INDEX.md`](../../knowledge/progguide/references/DEV_TOOLS_INDEX.md), covering the full *Infor LN Development Tools (2016)* manual:
- Data Dictionaries (Application vs Runtime Data Dictionary)
- Table Reconfiguration Procedures (`crdd`)
- Software Component Administration & PMC Packaging

### 3. Public Interfaces & Process Extensions (1,896 Interfaces)
Located in [`knowledge/progguide/references/PUBLIC_INTERFACES_INDEX.md`](../../knowledge/progguide/references/PUBLIC_INTERFACES_INDEX.md):
- Core DLL libraries: `tdext`, `whext`, `tiext`, `tcext`, `tfext`, `ttext`
- Standard business processes: `Address.Create`, `Item.GetData`, `SalesOrder.Create`, `Inventory.Adjust`, `MCP.ServiceCategoryMapping`
- Release `2026.12` OData REST APIs (`ttadv2570m700`, `ODATA_INDEX.md`) and Studio Integration BII/BOD guides (`INTEGRATION_INDEX.md`)

### 4. Application Function Server (AFS `stpapi.*`)
Located in [`knowledge/progguide/references/AFS_INDEX.md`](../../knowledge/progguide/references/AFS_INDEX.md):
- `stpapi.put.field()`, `stpapi.get.field()`, `stpapi.insert()`, `stpapi.update()`, `stpapi.delete()`, `stpapi.find()`, `stpapi.end.session()`

### 5. Official Studio Script Templates
Located in [`templates/`](../../.agents/skills/erp-ln-progguide/templates/):
- `DalTwo.dal`: Modern DAL2 business logic template
- `UIDatabase.cln`: Type 1-3 session script template
- `UserExitDLL.ue`: User exit DLL for intercepting standard transactions

---

## Coding Standards & Architectural Guardrails

### Cardinal Rule: Separation of Concerns (SoC)
- **UI Scripts (`type 1-4`, `main.table.io`, `choice.*`)**: Responsible **only** for form presentation, visual field states, dynamic zooms, and window titles. **Never execute database mutations or business rule validations in UI scripts.**
- **DAL 2 & Table Extensions**: Responsible for **all** validations, defaults, mandatory checks, referential integrity, and database operations.

### Mandatory Prohibited Anti-Patterns
1. ❌ **No Primitive Database Types**: Never use `long`, `string`, `double` for database columns. Always use Data Dictionary domains (e.g. `domain tcorno orno`).
2. ❌ **No Direct Float Equality**: Never compare float amounts using `==` or `!=`. Always use `double.cmp(a, b, epsilon) == 0`.
3. ❌ **No Nested Transactions in Hooks**: Never call `commit.transaction()` inside DAL hooks or reusable helper DLLs.
4. ❌ **No Interactive Dialogs in Headless Code**: Never call `message()`, `ask.enum()`, `box()` in DAL or Extension Modeler code.
5. ❌ **No Table Record Buffer Overwriting**: Never use `select table.*` in loops sharing active UI form buffers.
6. ❌ **No 0-Based Array Access**: 4GL arrays are strictly 1-based (`1..N`).
7. ❌ **No Unstructured Branching**: `goto` is strictly prohibited.

---

## Fast Search CLI Tools (`skill-ln fn-search`, `doc-search` & `doc-read`)

KB queries follow a deterministic 4-tier path resolution order (`--kb-path` -> `SKILL_LN_KB_PATH` -> `./knowledge` -> `~/.ln_studio/kb/ln-kb.db`) and are also exposed over MCP (`ln_fn_search`, `ln_doc_search`, `ln_doc_read`, `ln_audit_4gl`):

```bash
# Search by topic keywords across erp-ln-progguide best practices
skill-ln doc-search "before.save.object" --dir best_practices --limit 5

# Search bshell functions with optional cloud filter
skill-ln fn-search "Json." --cloud-only

# Search across both erp-ln-progguide and ln-studio documentation
skill-ln doc-search "extension" --skill all --limit 10

# Read a specific reference page or line slice from ./knowledge or ln-kb.db
skill-ln doc-read references/guide/progguide/functions_json/jsongetstring.md --start-line 1 --end-line 60
```

---

## Automated Test Suite

Run unit tests for the native Rust 4GL audit engine & knowledge base crates:

```bash
Push-Location rust; cargo test -p ln-linter -p ln-kb; Pop-Location
```

Validate repository checks, documentation links & global skill sync:

```bash
python scripts/run_checks.py
```

---

## Directory Layout

`erp-ln-progguide/` is a lightweight standalone skill backed by the shared `knowledge/progguide/` corpus and `skill-ln` under `rust/crates/ln-linter` & `rust/crates/ln-kb`:

```text
.agents/skills/erp-ln-progguide/
├── SKILL.md                          # AI agent skill definition & instructions (<= 80 lines)
├── references/
│   ├── STUDIO_SYNTAX_COMPLETION.md   # Studio Build 0640 syntax dictionaries & sections
│   └── best_practices/               # 6 Prescriptive architectural cookbooks (+ 06a-06d)
└── templates/                        # 9 Official LN Studio script templates

knowledge/progguide/
├── index/
│   ├── functions_db.json             # 2,266 bshell functions machine-readable database
│   └── INDEX.tsv                     # Full-text path-to-title mapping index
└── references/
    ├── FUNCTION_INDEX.md             # Grep-friendly single-line bshell function index
    ├── DEV_TOOLS_INDEX.md            # Master index for Infor LN Development Tools (13 ch)
    ├── EXTENSIONS_INDEX.md           # Extension Modeler reference index (Release 2026.12)
    ├── ODATA_INDEX.md                # OData REST API Development Guide (ttadv2570m700)
    ├── INTEGRATION_INDEX.md          # Studio Integration Guide (BII / 4GL Hooks / BOD / BDE)
    ├── PUBLIC_INTERFACES_INDEX.md    # 1,896 Public interfaces & process extensions index
    ├── AFS_INDEX.md                  # AFS stpapi.* primitives index
    ├── dev_tools/                    # Development Tools chapters (ch01 - ch13)
    ├── guide/progguide/              # Core Programmer's Guide (~130 function groups)
    ├── sql/progguide/                # Baan SQL reference & SQLSTATE error codes
    ├── extensions/                   # Extension Modeler documentation (Release 2026.12)
    ├── odata/                        # OData REST API & REST API Modeler chapters
    ├── integration/                  # Business Interface Implementation & BOD/BDE chapters
    ├── public_interfaces/            # Cloud Public Interfaces (102026) + On-Prem 10.8 matrix
    └── afs/                          # AFS Developer's Guide
```
