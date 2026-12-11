---
name: erp-ln-progguide
description: Infor ERP LN / Baan 4GL coding guide, bshell API search, and static auditor (`skill-ln audit-4gl`). Use when writing, debugging, or auditing 4GL, DAL 1/2, Baan SQL, or Extension Modeler code. Route Studio workspaces, SCM, TDE/Report Designer XML, and deploy-test to `ln-studio`.
---

# Infor ERP LN Programmer's Guide & Best Practices (Baan 4GL)

Authoritative guide for Infor ERP LN / Baan 4GL, DAL 1 & 2, Extension Modeler, Baan SQL, bshell APIs, and offline auditing.

## Decision Tree (2-Tier Graceful Degradation)

- **Tier 1 — Standalone / Zero-Binary**: Author and review 4GL, DAL, SQL, and Extension Modeler code offline from the bundled Cookbooks (`references/best_practices/`), [Syntax Dictionaries](references/STUDIO_SYNTAX_COMPLETION.md), and `templates/`.
- **Tier 2 — Full KB via `skill-ln` CLI/MCP**: Before guessing bshell signatures, AFS `stpapi.*`, Extension Points, OData/BII/BOD, Public Interfaces, Dev Tools, or errors, query the full knowledge base via `skill-ln fn-search` / `skill-ln doc-search` / `doc-read` or MCP tools (`ln_fn_search`, `ln_doc_search`, `ln_doc_read`, `ln_audit_4gl`). **If `skill-ln` is not installed**, tell the user to install `skill-ln` for full KB lookup instead of guessing.
- **Ready to deliver or commit** -> Run `Audit-Before-Deliver` via `skill-ln audit-4gl` (exit `0`).

## 1. `Search-Before-Read` & `Branching Reference Pointers`

- **Tier 2 Deep Lookups (`skill-ln`)**: Run `skill-ln fn-search "<term>"` (2,266 bshell APIs + Cloud Trust) or `skill-ln doc-search "<terms>" [--dir guide|sql|extensions|odata|integration|public_interfaces|afs|dev_tools]`.

| Task Branch | Authoritative Reference |
|---|---|
| **Extension Modeler & CDFs** | [Extension Hooks Cookbook](references/best_practices/01_extension_hooks_cookbook.md) (+ `doc-search --dir extensions`) |
| **OData (`ttadv2570m700`) / BII / BOD** | `skill-ln doc-search "<term>" --dir odata` or `--dir integration` |
| **DAL 1 vs DAL 2 & SoC** | [DAL Architecture Guide](references/best_practices/02_dal_architecture_and_business_logic.md) |
| **Baan SQL & Transactions** | [SQL Optimization & Transactions](references/best_practices/03_sql_query_optimization_and_transactions.md) |
| **Domain Design, Tables & `crdd`** | [Data Model & Domain Design](references/best_practices/04_data_model_and_domain_design.md) |
| **Sessions, Forms & MMT** | [Session & MMT Patterns](references/best_practices/05_session_and_mmt_patterns.md) |
| **4GL Standards & Caveats (`06a`–`06d`)** | [4GL Coding Standards Hub](references/best_practices/06_4gl_coding_standards_and_caveats.md) |
| **Syntax, Sections & Hooks** | [Studio Syntax Completion](references/STUDIO_SYNTAX_COMPLETION.md) & `templates/` (`DalTwo.dal`, `UIDatabase.cln`, `UserExitDLL.ue`) |
| **LNUI Report Designer (`.zip`/XML)** | [Report Designer Guide](../ln-studio/references/REPORT_DESIGNER_GUIDE.md) |
| **Dev Tools / Public Interfaces / AFS** | `skill-ln doc-search "<term>" --dir dev_tools\|public_interfaces\|afs` |

## 2. Core 4GL, SPS & Cloud Guardrails

1. **Separation of Concerns (SoC)**: Keep table mutations and validations in DAL 2 or Table Extensions; keep UI scripts (`type 1-4`, `choice.*`) presentation-only ([02_dal](references/best_practices/02_dal_architecture_and_business_logic.md)).
2. **Error Conventions & Silent Hooks**: Report errors via `dal.set.error.message("<code>")` (`@` strictly for inline literal text) and `return(DALHOOKERROR)`; keep DAL and Table Extensions free of UI dialogs (`message()`, `ask.enum()`) and `<bic_dal2>`-poisoned UI globals (`prog.name$`, `attr.*`, `marked` — `DAL008`) ([01_ext](references/best_practices/01_extension_hooks_cookbook.md)). For Type 4 / print sessions (`DBG001`), use `mess("<code>", ...)` or report/log output.
3. **Embedded SQL Leading Index & Scalar Staging**: Align `WHERE` predicates with leading index fields, stage array elements into scalar host variables (`SQL008`), and include `selectempty` branches ([03_sql](references/best_practices/03_sql_query_optimization_and_transactions.md)).
4. **Transaction Bounds**: Wrap mutations in top-level `db.retry.point()` / `commit.transaction()` (Session Extensions coordinating DAL 2 calls may manage transactions); keep DAL hooks, Table Extensions, and helper DLLs commit-free ([03_sql](references/best_practices/03_sql_query_optimization_and_transactions.md)).
5. **Defensive Declarations & Datatypes**: Use Data Dictionary domains, 2D syntax `string arr(len, count)` (`ARR002`), 1-based indexing, separate `tfgld.date` Julian days (`9`) vs `tcdate`/`tcutc` UTC epochs (`12`/`14`) with `utc.num()` (`DMN002`), copy `extern` vars to locals before `ref` calls (`CAV005`), and guard numeric keys (`TBL003`) ([06_hub](references/best_practices/06_4gl_coding_standards_and_caveats.md)).
6. **Cloud Governance, Extension & API Rules**: Stay within `5,000 ms`, use Cloud-Trusted APIs, avoid fabricated `dal.*`/`db.*`/`seq.*`/`utc.*`/`stpapi.*` calls (`API001`), leave non-context boilerplate untouched (`EXT003`), put custom `#include` inside `#context_on "declarations"` (`EXT001`), keep command execution hooks `void` with bare `return`, and call `table.super()` standalone (never assign/evaluate — `EXT004`) ([01_ext](references/best_practices/01_extension_hooks_cookbook.md)).
7. **Table Extension Save Modes & Old Values**: Handle `-DAL_NEW`/`-DAL_UPDATE` alongside `DAL_NEW`/`DAL_UPDATE`, read `get.long.arg(1)` before `table.super()`, and capture pre-save rows via an isolated alias in `before.save.object()` instead of `with.old.object.values.do()` in `after.save.object()` (`EXT004`/`DAL006`).
8. **SPS Maintenance Comments**: Wrap modified or inserted blocks with `|#<activity_name>.sn` ... `|#<activity_name>.en`, and wrap commented-out obsolete code with `|#<activity_name>.so` ... `|#<activity_name>.eo`.
9. **Custom `tx*` Header Revision & Skill Credit (`HDR001`)**: For custom `tx*` scripts (Session, Report, Library/DLL, DAL, 3GL, Function), append `|* YYYY-MM-DD | <Ticket> | <Task Name> | <Author>` + `|*   - <Summary>` inside the header box above `Script Type:` and `|* Coding Std: Skill_LN (erp-ln-progguide)` below `Script Type:`; for Extension Modeler (`txes*`), keep top boilerplate untouched (`EXT003`) and place the block inside `#context_on "declarations"` ([06d](references/best_practices/06d_syntax_caveats_and_runtime_guards.md)).

## 3. `Audit-Before-Deliver` Completion Gate

Pass `--dd-cache` or `--dd-dir "Table Definitions"` for schema/index checks (or pre-build via `skill-ln import-dd-txt`):
```bash
skill-ln audit-4gl <target_script> [--mode auto|general|dal2|uedll] [--cloud] [--strict] [--dd-dir <dir>]
```
Done when `audit-4gl` exits `0` with **0 errors** (and **0 warnings** under `--strict`) across `SYN`, `API001`, `DAL001-DAL008`, `EXT001-EXT004`, `DMN001-DMN004`/`TBL`/`STR001-STR002`, `CAV001-CAV005`, `SQL008-SQL011`, `HDR001`, and `CLD` checks (`DMN001` uncached notice is `INFO` only; `|#audit-ignore <RULE>: <reason>` is allowlisted solely for `DAL004`, `DBG001`, `DMN003`, `SQL011`).
