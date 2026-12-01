# ADR 0028: 100% Native Rust Single Source of Truth (`skill-ln`) & Python Parity Retirement

- **Status**: Accepted
- **Date**: 2026-12-01
- **Target Skills**: `erp-ln-progguide` & `ln_studio_skill`
- **Companion Plan**: [`docs/plans/rust-100-percent-upgrade-plan.md`](../plans/rust-100-percent-upgrade-plan.md)
- **Local Spec**: [`.scratch/rust-100-percent-ssot/spec.md`](../../.scratch/rust-100-percent-ssot/spec.md)
- **Prior ADRs**:
  - [`docs/adr/0007-headless-jca-connectivity-scm-and-mcp-server.md`](0007-headless-jca-connectivity-scm-and-mcp-server.md) *(Preserved: Pre-Commit SCM Boundary — hard-blocking `end-activity` / `CloseTask` / `Deliver`)*
  - [`docs/adr/0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md`](0012-rea-100-percent-ln-studio-parity-and-daemon-architecture.md) *(Superseded on runtime Python/Java bridge: `LNStudioJcaBridge.java` and `AdminSyncHelper.java` relocated to Dev/Oracle reference under `scripts/developer/java_bridge/`)*
  - [`docs/adr/0014-quality-hardening-ci-guardrails-and-mcp-execution-parity.md`](0014-quality-hardening-ci-guardrails-and-mcp-execution-parity.md) *(Superseded on Python↔Rust MCP parity check: replaced by Rust `schemars` Single Source of Truth + Rust-to-Doc MCP Parity Gate; Unified Checks Gateway preserved and modernized)*
  - [`docs/adr/0015-repository-reorganization-and-github-release-automation.md`](0015-repository-reorganization-and-github-release-automation.md) *(Extended: `release.yml` builds and attaches `skill-ln.exe` alongside Python-free skill bundles)*
  - [`docs/adr/0021-native-rust-skill-ln-single-binary-architecture.md`](0021-native-rust-skill-ln-single-binary-architecture.md) *(Completed & Hardened: retires legacy Python shadow oracle, 5 Python-dependent differential tests, and `LN_FALLBACK_MODE=auto`)*
  - [`docs/adr/0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md`](0025-skill-prompt-consolidation-safety-tiers-and-lint-hardening.md) *(Preserved: Single-Source Skill Authority, `SKILL.md <= 80L`, `AGENTS.md <= 60L`)*

---

## 1. Context & Problem Statement

Following ADR 0021, the native Rust workspace (`skill-ln` / `skill-ln.exe`) achieved functional coverage across CLI subcommands, the 28-tool Stdio MCP server, the 25-rule static 4GL auditor (`ln-linter`), zero-copy Knowledge Base search (`ln-kb`), and LNUI Report Designer personalization (`report-pers`). However, retaining the legacy Python runtime alongside Rust created four compounding maintenance and reliability costs:

1. **Dual-Language Parity Overhead**: Every CLI change, XML facet update, or MCP tool edit required mirroring logic across ~35 Python modules and 26+ Python unit test files, plus keeping 5 Rust integration tests tethered to `python` subprocesses.
2. **Manual MCP Schema Drift Risk**: The 28 Stdio MCP tools in `rust/bins/skill-ln/src/mcp/tools.rs` still defined `inputSchema` objects with hand-written `serde_json::json!` macros separate from handler argument extraction, while CI parity (`check_parity`) imported Python's `ln_studio_mcp.py`.
3. **CI Quality Gate Brittleness**: Recent GitHub Actions `CI Quality Gate` runs suffered friction across mixed Python syntax compilation, Python-imported layout checks, and cross-runtime test coupling. Reducing the core runtime engine to Rust alone simplifies and stabilizes the quality gate.
4. **Incomplete Single-Binary Distribution & Remaining Runtime Gaps**:
   - `.github/workflows/release.yml` packaged skill ZIPs without building `skill-ln.exe` on CI, and skill bundles still shipped ~35 unused runtime `.py` scripts and `.class` files.
   - `skill-ln doc-search` searched only `erp-ln-progguide/references`, leaving `ln_studio_skill/scripts/search.py` as the sole search utility for `studio_guide`.
   - `ln-verify/src/fallback.rs` retained `FallbackMode::Auto`, attempting to invoke `python ln_component_builder.py` on failure.

---

## 2. Decisions

### Decision 1: Hard Cut of Python Runtime Tools & Rust Single Source of Truth (`Rust SSOT`)
- Establish `skill-ln` (`skill-ln.exe`) as the sole runtime implementation across both `erp-ln-progguide` and `ln_studio_skill`.
- Execute a **Hard Cut** (via Expand–Contract sequencing) removing all ~35 runtime Python modules and 26+ Python runtime parity tests from `.agents/skills/ln_studio_skill/tools/`, `.agents/skills/ln_studio_skill/scripts/`, and `.agents/skills/erp-ln-progguide/scripts/`. Git tags/history serve as the immutable archive.
- Keep Python strictly for outer Dev/CI automation (`scripts/run_checks.py`, `scripts/package_release.py`, `scripts/tests/`) and offline KB ingestion (`scripts/developer/`).

### Decision 2: Zero-JAR / Zero-JDK Runtime Preservation & Dev/Oracle Java Bridge Relocation
- Preserve `skill-ln.exe`'s 100% Zero-JAR / Zero-JDK runtime architecture (`ln-jca` HTTP/1.1 XML protocol + `ln-eclipse-compat` pure-Rust `.admin` `0xACED0005`, `properties.index`, and `.markers` codecs).
- Relocate `LNStudioJcaBridge.java` and `AdminSyncHelper.java` from `.agents/skills/ln_studio_skill/tools/lib/` to `scripts/developer/java_bridge/` strictly as an optional **Dev/Oracle Reference** (for protocol debugging or special on-prem `JCAAdapter4ERPln` JAR comparisons), and remove compiled `.class` artifacts from `.agents/skills/`.

### Decision 3: Relocate Offline KB ETL Scripts out of `.agents/skills/`
- Move the 8 offline documentation/KB ingestion scripts (`convert_chm.py`, `convert_pdf_interfaces.py`, `convert_txt_dev_tools.py`, `convert_txt_studio_guide.py`, `extract_studio_dictionaries.py`, `generate_indices.py`, `update_pipeline.py`, `validate_skill.py`) to `scripts/developer/kb_pipeline/`, and move their 5 unit test modules plus `test_run_checks.py` and `test_doc_links.py` to `scripts/tests/`.
- Runtime skill directories under `.agents/skills/` contain zero runtime `.py` scripts.

### Decision 4: Schema-Driven MCP Registry (`schemars`) & 28-Tool Scope Freeze
- Adopt `schemars` (`#[derive(Deserialize, JsonSchema)]`) for all 28 existing Stdio MCP tool input structs in `rust/bins/skill-ln/src/mcp/`, guaranteeing a single typed source of truth for argument validation, deserialization, and `tools/list` JSON Schema emission.
- Add `skill-ln export-mcp-schema` to emit the authoritative JSON schema manifest from `schemars`, allowing CI to validate Rust-to-Doc parity directly against `.agents/skills/ln_studio_skill/references/MCP_TOOLS_REFERENCE.md`.
- Preserve the existing 28 MCP tools unchanged (`audit-4gl`, `fn-search`, `doc-search`, `import-dd-txt`, `report-pers` remain ultra-fast CLI subcommands to avoid tool-schema token bloat).

### Decision 5: Close Remaining Rust Gaps (`doc-search` Multi-Skill Scope & `ln-verify` Crash-Only Fallback)
- Extend `skill-ln doc-search` (`ln-kb`) with `--skill progguide|studio|all` (and `--dir studio_guide`) so a single native command covers both Programmer's Guide and LN Studio Guide references.
- Remove `invoke_python_fallback` and `FallbackMode::Auto` from `ln-verify/src/fallback.rs`, preserving **Sanitized Crash Fixture** recording (`strict` / `off`) without spawning external Python processes.

### Decision 6: Pure-Rust Golden Fixture Suite
- Convert the 5 Python-dependent Rust integration test suites (`test_differential_python.rs`, `test_differential_generators.rs` + `generate_python_xml.py`, `test_differential_validator.rs`, `test_markers.rs`, `test_properties_index.rs`) and Java-dependent tests (`test_admin.rs`) into hermetic **Pure-Rust Golden Fixture** tests so `cargo test --workspace` runs with zero `python` or `java` subprocess dependencies.

### Decision 7: 4-Pillar Rust-Core Quality Gate, Cache Pruning & Single-Binary Windows Release
- Refactor `scripts/run_checks.py` and `.github/workflows/ci.yml` into 4 deterministic pillars:
  1. **Rust Core Gate**: `cargo clippy --workspace --all-targets -- -D warnings`, pure-Rust `cargo test --workspace`, anti-stub check, `skill-ln.exe` smoke checks (`--version`, `fn-search`, `doc-search`, `audit-4gl`, `export-mcp-schema`), accelerated in CI with `Swatinem/rust-cache@v2`.
  2. **Rust-to-Doc MCP Parity Gate**: compare `skill-ln export-mcp-schema` against `MCP_TOOLS_REFERENCE.md`.
  3. **Self-Contained Layout, Skill Lint & Hygiene Gate**: validate Single-XML TDE layout directly in `run_checks.py` (without importing `admin_sync.py`), enforce `SKILL.md <= 80L` / `AGENTS.md <= 60L` / `description <= 45w` / link integrity, and scan tracked hygiene.
  4. **Dev/CI Python Gate**: run `compileall` and `unittest` strictly under `scripts/` and `scripts/tests/`.
- Update `SKILL_CONFIGS` and `--sync-skill` to prune retired `tools/`, `scripts/`, and `tests/` directories from `~/.gemini/config/skills/`.
- Upgrade `.github/workflows/release.yml` and `scripts/package_release.py` to build and publish `skill-ln.exe` (`x86_64-pc-windows-msvc`) alongside lean Python-free skill archives.

---

## 3. Architecture Comparison

| Dimension | Legacy Dual Python + Rust (ADR 0014 / ADR 0021 Transition) | Rust 100% SSOT (ADR 0028) |
|---|---|---|
| **Runtime Engine** | `skill-ln.exe` + ~35 `.py` tools + `.class` bridge | **`skill-ln.exe` only (Zero Python, Zero JDK, Zero JARs)** |
| **MCP Tool Schemas** | Manual `serde_json::json!` + Python `TOOLS_REGISTRY` parity | **Typed `schemars` structs + `export-mcp-schema` doc parity** |
| **Doc Search** | `skill-ln doc-search` (progguide) + `search.py` (studio) | **Unified `skill-ln doc-search --skill progguide\|studio\|all`** |
| **Crash Fallback** | `LN_FALLBACK_MODE=auto` invoking `ln_component_builder.py` | **Sanitized Crash Fixture only (`strict` / `off`)** |
| **Rust Test Suite** | 5 tests spawning `python` + 1 test spawning `java` | **100% Hermetic Pure-Rust Golden Fixtures** |
| **Java Bridge & KB ETL** | Embedded inside `.agents/skills/ln_studio_skill/tools/` | **Relocated to `scripts/developer/{java_bridge,kb_pipeline}/`** |
| **CI & Release** | Uncached builds, Python parity gate, release lacks `skill-ln.exe` | **Cached 4-pillar Rust-Core CI + `skill-ln.exe` release asset** |

---

## 4. Consequences & Verification

- **Positive**: Eliminates dual-language drift, removes Python/JDK runtime requirements for end users, guarantees typed MCP schema integrity, stabilizes GitHub Actions CI, and reduces skill bundle size by removing runtime `.py` and `.class` files.
- **Trade-off**: Removing `FallbackMode::Auto` means unexpected server BDE mismatches fail loudly with a sanitized crash fixture rather than silently falling back to Python; this is mitigated by comprehensive Pure-Rust Golden Fixtures and the preserved Dev/Oracle Java Bridge under `scripts/developer/java_bridge/`.
- **Verification**: Proven across 3 seams — (1) Black-box `skill-ln.exe` CLI & `mcp-stdio` JSON-RPC boundary, (2) Hermetic `cargo clippy --workspace --all-targets -- -D warnings` & `cargo test --workspace`, and (3) `python scripts/run_checks.py --sync-skill` & `python scripts/package_release.py`.
