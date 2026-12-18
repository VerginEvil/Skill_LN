# ADR 0032: Eclipse Ctrl+S Save-Build Parity & Server Validation

- **Status**: Implemented (`v3.0.0`)
- **Date**: 2026-12-10
- **Supersedes / Extends**: ADR 0006 (Extension Modeler Boundary), ADR 0007 (Headless JCA & Pre-Commit SCM Boundary), ADR 0021 (Rust SSOT), ADR 0028 (Schema-Driven MCP Registry)

## Context

In Eclipse Infor LN Studio (10.8 Build 0640), pressing `Ctrl+S` on a checked-out standard component executes an immediate, isolated save-and-compile feedback loop (`IncrementalProjectBuilderBIC` + `AppsBseRuntime` + `BuildResult` + `TDEProperties`):
1. Local structural validation runs before upload, and `<editorSaveBatchNr>` is stamped/incremented in the Single-Line TDE XML (`DR_Module.setCMSaveBatchNr` is a no-op and `<cmSaveBatchNr>` is never emitted — *forward note: see [ADR 0034](0034-autonomous-ln-studio-loop-and-build-0640-parity.md) for the Build 0640 refinement where `DR_Controller` and `DR_Table` sync `<cmSaveBatchNr>` from `<editorSaveBatchNr>` after `Put`*).
2. `DR_*.Put` uploads the edited TDE XML to the user's Activity workarea (e.g., Activity VRC `0016`) via the `<project>_dev` connection point while preserving `CheckedOut` status so the committed Project VRC (`ext`) and other developers remain untouched until manual `End Activity`.
3. Compilable types (`library`, `report`, `session`, `menu`, and `table` with non-empty DAL source) invoke `DR_*.Compile` in `SHOW` mode (`1`) over `<project>_dev`; metadata-only types (`domain`, `label`, `message`, `question`, `function`, `additional`, `businessobject`, and DAL-less `table`) validate via `DR_*.Put`.
4. Compiling a `report` (`.rpt`) extracts `<Source><expression>` into a read-only Report Debug Script (`.rptdsrc`) and clears stale markers on the base `.rpt`; saving a `function` (`.fnc`) recompiles dependent compilable components in the activity.
5. `<compileResult>` diagnostics retain `rootFileName`, `#include` source attribution (`source != rootFileName`), warning `level`, `numberOfSuppressedWarnings`, `#context_on` / `#context_off` line remapping, and `bicCommand`, syncing Eclipse `SCM Cache (.admin)` and lock-safe `Problem Markers (.markers)`.

Previously, `skill-ln` lacked a unified `save` command, `skill-ln build` compiled stale server copies without calling `DR_*.Put` first, `compile-component` routed through an empty connection target instead of `<project>_dev`, and `FglStudio.compileSource` (`compile-source` / `ln_adhoc_compile`) used `SHOW` mode with unescaped CDATA and empty `<flags>` (or `-u` before temp filename, which caused `bic6.2` usage exit / empty `<compileResult/>`).

## Decisions

1. **Unified `save-component` (`save`) CLI & `ln_save_component` MCP Tool (Tool #33)**:
   - Implement `save_component` in `ln-scm` (`save.rs`) and expose `save-component` (alias `save`) in `skill-ln` CLI and `ln_save_component` in the `schemars` MCP registry (expanding total registered MCP tools from 32 to 33).
   - Execute `ADR 0006 Check -> Read-Only Guardrail / Optional --auto-checkout -> Optional --source-file / source_code Inject -> Fast (< 50 ms) Local Pre-Validate + <editorSaveBatchNr> -> Optional --audit / --online-precheck -> DR_*.Put -> DR_*.Compile (5 compilable types) + .rptdsrc / .fnc Dependents -> Lock-Safe .markers Sync -> Optional --vsc`.
   - Preserve edited content on disk and in the Activity VRC even when `bic` returns errors, exiting non-zero (`success: false`) on compile errors (or warnings under `--strict`).

2. **Strict Activity VRC Isolation & ADR 0006 / ADR 0007 Boundaries**:
   - Hard-block Extension Modeler (`extension`, `txess*`, `txest*`, `txesb*`, `txesm*`, `txesr*`) targets before any disk or network I/O, directing users to LN UI `ttext1500m000` (`Agent Guide-and-Paste Protocol`).
   - Enforce `Read-Only SCM Guardrail` by default unless `--auto-checkout` (`auto_checkout: true`) is passed.
   - Never invoke `CheckIn`, `ConvertToRuntime`, `CreateTables`, or `End Activity` inside `save`.

3. **Eclipse Workbench Coexistence (`<editorSaveBatchNr>`, `.admin`, Lock-Safe `.markers`)**:
   - Maintain `<editorSaveBatchNr>` in Single-Line TDE XML via `increment_editor_save_batch_nr` without emitting `<cmSaveBatchNr>` (*refined in [ADR 0034](0034-autonomous-ln-studio-loop-and-build-0640-parity.md): after `Put`, `DR_Controller` and `DR_Table` sync `<cmSaveBatchNr>` from `<editorSaveBatchNr>` per Build 0640 `CMStudio.copyToCMStore`, while the remaining 10 types keep it omitted*).
   - Update `.admin` via `after_put` (`isDirty=false`, `isCheckedOut=true`), and `m_isVSCHappy` when `--vsc` runs.
   - Probe `<workspace>/.metadata/.lock` via `is_workspace_locked` before mutating `.markers`: replace `com.infor.ln.studio.common.core.problem` markers when unlocked, or skip cleanly with `markers_synced: false` when Eclipse holds the lock.

4. **Diagnostic Parity & Repaired `build` / `FglStudio.compileSource`**:
   - Route `DR_*.Compile` and `FglStudio.compileSource` through `<project>_dev` and parse full `<compileResult>` fidelity (`rootFileName`, `is_include`, `level`, `suppressedWarnings`, `#context_on` line remapping, `bicCommand`, and server fault detection).
   - Repair `skill-ln build` (`build_activity`) to `Put` dirty standard components in LN DD dependency order before compiling them.
   - Repair `compile-source` / `ln_adhoc_compile` (`FglStudio.compileSource`) to execute in `Bde` mode (`2`) with `<ActivityID>` context, XML-escaped payloads, empty `<compileResult/>` fault detection (`COMPILE_SOURCE_EMPTY_RESULT`), and default `"-w"` compile flags (noting `FglStudio.compileSource` resolves `-pacc` from base application packages such as `tc`, while custom `tx` Activity VRC components use `skill-ln save` / `DR_*.Compile`).

## Consequences

- Agents and developers gain single-command `Ctrl+S` server DD and `bic` verification in isolated Activity VRCs with zero impact on committed Project VRCs.
- Eclipse LN Studio can remain open concurrently without `.markers` lock corruption, and `skill-ln diagnose` reads markers produced by headless `save` and `build` runs.
