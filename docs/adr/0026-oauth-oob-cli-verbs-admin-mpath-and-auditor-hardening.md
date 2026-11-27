# ADR 0026: Two-Step OOB OAuth2, CheckedOut Put/Compile Verbs, Native `.admin` `m_path`, and 4GL Auditor Parity

- **Status**: Accepted
- **Date**: 2026-11-27
- **Target Skills**: `ln_studio_skill` & `erp-ln-progguide` (Python toolchain + Native Rust `skill-ln`)
- **Specification**: [`.scratch/post-rdt-cr025-skill-hardening/spec.md`](../../.scratch/post-rdt-cr025-skill-hardening/spec.md)
- **Prior ADRs**:
  - [`docs/adr/0009-infor-cloudsuite-oauth2-login-and-oob-protocol-resolution.md`](0009-infor-cloudsuite-oauth2-login-and-oob-protocol-resolution.md) *(Extended: Two-step non-blocking OOB capture & native Rust `--capture-oob`)*
  - [`docs/adr/0010-pre-fetch-server-authentication-guardrail-and-user-alert.md`](0010-pre-fetch-server-authentication-guardrail-and-user-alert.md) *(Extended: Pending OOB auto-exchange in `get_valid_token` & `login --status`)*
  - [`docs/adr/0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md`](0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md) *(Extended: Native `<activityFolder>/<relPath>` `.admin` `m_path` & `nativeDatatype=12`)*
  - [`docs/adr/0017-runtime-error-prevention-audit-guardrails-and-skill-hardening.md`](0017-runtime-error-prevention-audit-guardrails-and-skill-hardening.md) *(Amended on Decision 1: `tcdate` is UTC Date/Time (`12`/`14`), not Julian Day (`9`))*
  - [`docs/adr/0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md`](0023-label-xml-parity-cloud-scm-and-vrc-sync-hardening.md) *(Extended: `isCreated` local-only validation & `--online` domain probing)*
  - [`docs/adr/0024-post-dv2600496-4gl-auditor-dd-import-and-studio-hardening.md`](0024-post-dv2600496-4gl-auditor-dd-import-and-studio-hardening.md) *(Extended: `CAV005` `extern`-by-`ref`, `DMN001` uncached DD warning, Python/Rust Layer 4 parity)*
  - [`docs/adr/0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md`](0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md) *(Preserved: `<= 80L` `SKILL.md`, `<= 45w` `description`, positive-first framing)*

---

## 1. Context & Problem Statement

Live delivery and server compilation of a 4GL session + library customization surfaced six systematic friction points across `ln_studio_skill` and `erp-ln-progguide`:

1. **Desktop OAuth2 SSO (`dt=11`, `oob://`) in Non-TTY Agent Shells**:
   - PingFederate rejects ROPC password grants for `dt=11` Desktop `.ionapi` profiles.
   - Rust `skill-ln login` lacked interactive/async OOB capture, `--code` / `--exchange-pending` flags, and full Windows `oob://` registry command wiring (`"URL Protocol"` + `shell\open\command`), exiting with code 1.
   - Python `capture_oob.py` wrote `.pending_code_global.txt`, while `ln_auth_helper.py` deleted `.pending_code_<env>.txt` and ignored `.pending_code_global.txt`; `acquire_interactive_token` raised unhandled `EOFError` on closed stdin.
   - `OAuth2TokenManager` lacked `get_valid_token`, `--workspace` was missing on 18 Rust subcommands, and `LN_STUDIO_HOME` auto-detection missed non-`C:` drives.
2. **`.admin` `m_path` Format Divergence**:
   - Real Eclipse `.admin` files store the `HashMap` key as `<relPath>` and `AdministrationComponent.m_path` as `<activityFolder>/<relPath>`. Both `AdminSyncHelper.java` and Rust `AdminFile` state transitions (`after_get`, `after_create`, `after_checkout`, `after_put`, `after_checkin`) stripped `m_path` to bare `<relPath>`.
3. **Missing CheckedOut-Preserving Put/Compile Verbs**:
   - Users and agents had `checkin-component` and `deploy-test` (which both check in), forcing ad-hoc scripts to run `put_component` (`DR_Create -> CheckOut -> Put`) and `compile_component` while keeping items `CheckedOut` for Eclipse review. `ln_scm_engine.py` also lacked `get_component`.
4. **Offline Validation Blind Spots & Rust `diagnose` Path Bug**:
   - Newly generated local components (`isCreated=true`, `!isEverCheckedIn`) passed `validate --strict` cleanly even when never pushed to the server via `DR_Create`/`Put`.
   - `VALID_DATATYPES` omitted Ecore `nativeDatatype=12` (`UTC Date/Time`, used by `tcdate` in `.tbl` XMLs).
   - Rust `diagnose` looked for `<activity>/.markers` instead of `<workspace>/.metadata/.plugins/org.eclipse.core.resources/.projects/<activity>/.markers` and falsely reported `"Workspace clean"` when missing.
5. **4GL Auditor False Positives & Missed Compiler Checks**:
   - `ADR 0017` and `DMN002` erroneously classified `tcdate` as a Julian Day (`Date 4`) domain instead of `UTC Date/Time` (`12`/`14`), blocking valid `utc.num()` assignments.
   - Static auditing missed Compiler Warning Code 9 (`extern` variable passed to a `ref` parameter) and silently skipped `DMN001` whenever `.ln_dd_cache.json` was absent.

---

## 2. Decisions

### Decision 1: Two-Step Non-Blocking `oob://` OAuth2, `get_valid_token`, Global `--workspace` & Generic `LN_STUDIO_HOME`
- Standardize `~/.ln_studio/tokens/.pending_auth_<env>.json` and JSON-formatted `.pending_code_global.txt` / `.pending_code_<env>.txt` (`{"code", "state", "captured_at"}`, backward-compatible with raw code text).
- Upgrade both Rust `skill-ln login` and Python `ln_auth_helper.py` / `capture_oob.py`:
  - Non-TTY `login` prints the real Authorization URL (never a placeholder) and exits cleanly with two-step instructions unless `--wait [secs]` is passed.
  - `login --status`, `login --exchange-pending`, and `OAuth2TokenManager.get_valid_token(env, config)` automatically exchange matching pending OOB codes into `<env>.json`.
  - Support `--code`, `--redirect-url`, `--no-browser`, and native Rust `skill-ln login --capture-oob <uri>` (wired by `--register-protocol` alongside `"URL Protocol"`).
- Promote `--workspace` to a global option on Rust `Cli`, pass it to all remote/activity subcommands, and resolve `LN_STUDIO_HOME` dynamically across env vars, `repos.local.md`, `.ln_studio_config.json`, and generic multi-drive studio scans.

### Decision 2: Native Eclipse `<activityFolder>/<relPath>` `.admin` `m_path` Parity
- Preserve `<relPath>` as the `.admin` `HashMap` key while writing `<activityFolder>/<relPath>` in `AdministrationComponent.m_path` across `AdminSyncHelper.java`, Python `admin_sync.py`, and Rust `AdminFile` (`load_from_path`, `save_to_path`, and all state transitions).

### Decision 3: First-Class `put-component` (`put`), `compile-component` (`compile`), `--no-checkin` & MCP Parity
- Expose `put-component` (alias `put`, MCP `ln_put_component`) and `compile-component` (alias `compile`, MCP `ln_compile_component`) across Rust CLI, Python CLI, and both Stdio MCP servers (bringing MCP parity to 28 tools).
- Add `--no-checkin` (`no_checkin` in MCP) to `deploy-test`, and re-export `get_component` in `ln_scm_engine.py`.

### Decision 4: Local-Only `isCreated` Validation, `nativeDatatype=12`, `--online` Domain Probe & `diagnose` Fix
- Layer 1 `validate` emits `[LOCAL-ONLY / NOT YET DR_Create ON SERVER]` `WARNING` for `isCreated=true && !isEverCheckedIn` components offline, and escalates to `ERROR` under `--online` if absent on the server.
- Add `12` (`UTC Date/Time`) to `VALID_DATATYPES` in Python and Rust (`validator.rs` and `datatypes.rs`).
- Extend `validate --online` to probe server domains alongside labels, and upgrade Python Layer 4 to include `.fnc` and `Auditor4GL`.
- Fix Rust `diagnose` to inspect `<workspace>/.metadata/.plugins/org.eclipse.core.resources/.projects/<activity>/.markers`, and emit an actionable hint to run `compile-component` / `validate --online` when `.markers` is not persisted on disk.

### Decision 5: Amend ADR 0017 (`tcdate` = UTC) & Add `CAV005` + `DMN001` Missing-DD Hint
- **Amends `ADR 0017` Decision 1**: `tcdate` (`Ecore 12`/`14`) is `UTC Date/Time`, not Julian Day (`Date 4`, `Ecore 9` such as `tfgld.date` / `cisli.date`). Track local `domain <dmn> <var>` declarations in `DMN002` so `tcdate`/`tcutc` targets allow `utc.num()` and `date.to.utc()`.
- Add `CAV005` (`WARNING`, strict-blocking) in Python `audit_4gl.py` and Rust `ln-linter` to flag `extern` variables passed to `ref` parameters (same-file and `#pragma used dll` cross-file).
- Emit one deduplicated `INFO` notice (`DMN001`) when a script uses `domain <x>` without a loaded `.ln_dd_cache.json` / `--dd-dir`.
