# ADR 0033: Post-DV2600547 Auditor, CLI, Validator & Cookbook Hardening

- **Status**: Implemented (`v3.0.0`)
- **Date**: 2026-12-11
- **Extends**: ADR 0017 (Runtime Error Prevention & Audit Guardrails), ADR 0020 (Extension Modeler Non-Context Boundary), ADR 0028 (Rust SSOT), ADR 0031 (SQLite KB & Distribution), ADR 0032 (Ctrl+S Save-Build Parity)

## Context

Post-mortem analysis of ticket `DV2600547` surfaced six compounding documentation defects, static-audit escapes, and CLI/validator workflow gaps:
1. **Forbidden UI Globals Under `<bic_dal2>`**: `#include <bic_dal2>` redefines UI predefined globals (`prog.name$`, `attr.*`, `marked`, etc.) into undeclared sentinel tokens (`in.dal.it.is.not.allowed.to.use.*`), failing compilation in Table Extensions while `audit-4gl --mode dal2` exited `0`.
2. **`table.super()` Expression-Context Failure**: `table.super()` expands to a statement macro (`if ...`) in `<bic_tableext>`. Assigning (`ret = table.super()`) or evaluating it causes a compile error, while `EXT004` only checked `get.long.arg()` ordering.
3. **Hallucinated `dal.reset.object()` & Standalone DAL2 Snippets**: Cookbooks `06b` and `06d` published non-existent `dal.reset.object("tdsls400")` and called `dal.change.object()`/`dal.save.object()` outside `select ... for update ... selectdo`, while `audit-4gl` ignored unknown calls inside reserved bshell namespaces (`dal.*`, `db.*`, `seq.*`, `utc.*`, `stpapi.*`).
4. **Read-Only CDF `dal.save.object()` Block, Rigid `DAL004`, and `DBG001` Error-Reporting Gap**: Returning `true` from `<cdf>.is.readonly()` blocks programmatic `dal.save.object()` updates too; rigid `DAL004` lacked an auditable suppression path for ADR-backed `db.update()`, and `06d` lacked an approved Cloud-safe error reporting pattern for Type 4 / print sessions under `DBG001`.
5. **CLI / Resolver / Validator L3 & Multi-Activity Drift**: `extension-hooks --hook <name>` ignored `--hook`; `doc-read` cargo fallback stopped two levels above `CARGO_MANIFEST_DIR` instead of resolving `./knowledge`; offline `validate` flagged standard inherited labels (`gen.*`, `whgen.*`) and TIV `>= 1306` `sel.use.<main_table>` fields; and editing across sibling activities risked silent checkout/timestamp drift.
6. **`DMN003` `etol()` Bypass & Offline DD Gap**: `etol(<enum>) = <integer/macro>` bypassed enum domain checks, and `sync-reference` lacked multi-name CSV and `--with-domains` table-domain caching.

## Decisions

1. **Cookbook & Skill Hardening (P0)**:
   - Remove `dal.reset.object()` from `06b` and `06d`, fix `02_dal` (`dal.update` 1-arg untrusted call -> compliant `dal.change.object` / `dal.save.object`), align `DAL007` `@` usage across `01_ext`, `02_dal`, and `SKILL.md`, and wrap DAL2 update examples in `select ... for update ... selectdo`.
   - Document `<bic_dal2>` UI-global poisoning (`DAL008`), `table.super()` void statement-macro semantics (`EXT004`), `<cdf>.is.readonly()` blocking `dal.save.object()`, Type 4 / print error reporting (`mess()`, report error layout, `$BSE/tmp` log), and `|#audit-ignore`.
2. **Static Auditor Hardening (`ln-linter` — 38 Rules, P1)**:
   - **`DAL008 [Error]`**: Reject `<bic_dal2>`-poisoned UI globals (`prog.name$`, `form.curr`, `attr.*`, `fattr.*`, `marked`, `actual.occ`, `filled.occ`, `curr.key`) in `dal2` / Table Extensions (exempting table columns such as `<table>.marked` and declarations).
   - **`EXT004 [Error]` Extension**: Reject `table.super()` inside assignments, conditionals, `return(...)`, or any expression context.
   - **`API001 [Error]`**: Reject unrecognized function calls in reserved namespaces (`dal.*`, `db.*`, `seq.*`, `utc.*`, `stpapi.*`): validate the first four against the 2,266-function KB (supporting `$` suffixes like `utc.to.inputstr$`) and `stpapi.*` against the 27-function AFS catalog allowlist, exempting locally defined functions and `#define` macros.
   - **`DMN003 [Warning]` Extension**: Flag `etol(<expr>)` compared against integer literals or `#define`/uppercase macro constants.
   - **Auditable Inline Suppression (`|#audit-ignore <RULE>: <reason>`)**: Allowlist strictly `DAL004`, `DBG001`, `DMN003`, and `SQL011` with mandatory non-empty `: <reason>` (trailing or immediately preceding comment-only line); hard compile/cloud/extension rules remain non-suppressible.
3. **CLI, KB Resolver, Validator L3 & Multi-Activity Drift Guard (P2)**:
   - **`extension-hooks --hook <name> [--copy]`**: Extract stripped hook body via `get_hook()` / `clean_code()` with optional clipboard copy, and return an error listing available hooks when missing.
   - **`doc-read` KB Resolver**: Scan `CARGO_MANIFEST_DIR` ancestors (`take(5)`) in `ln-kb::resolver` so `./knowledge` resolves regardless of CWD.
   - **Validator Layer 3**: Exempt standard inherited `<fieldLabel>` prefixes (`gen.*`, `whgen.*`, and standard Infor packages differing from the activity's owner package) during offline runs, and recognize built-in `sel.use.<table_code>` fields when `selectionGroup="true"` or matching the controller table.
   - **Multi-Activity Drift Guard (`inject` & `save-component`)**: Scan sibling activities in the workspace and block if another activity holds `isCheckedOut=true` or a newer `modificationDateTime` / mtime (overridable via `--force` / MCP `force: true`).
   - **`sync-reference` Enhancements**: Support comma-separated `--name` lists and `--with-domains` (MCP `with_domains: true`) on tables to pull column domains into `.reference/domain/` and `.ln_dd_cache.json`.

## Consequences

- Compile-time traps (`prog.name$` in DAL2, `ret = table.super()`, fabricated `dal.*`/`db.*`/`seq.*`/`utc.*`/`stpapi.*` calls) fail deterministically in `skill-ln audit-4gl` before touching LN Studio.
- Legitimate ADR-backed exceptions (such as `db.update` on read-only CDFs) use an auditable `|#audit-ignore DAL004: <ADR>` directive rather than fragile workarounds.
- Multi-activity drift, offline `validate` false positives, `doc-read` external CWD lookups, and `extension-hooks --hook` extraction work reliably out of the box.
