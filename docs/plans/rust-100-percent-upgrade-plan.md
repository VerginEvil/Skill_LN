# Phased Upgrade Plan: 100% Native Rust Single Source of Truth (`skill-ln`)

- **Governing ADR**: [`docs/adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md`](../adr/0028-rust-single-source-of-truth-and-python-parity-retirement.md)
- **Specification**: [`.scratch/rust-100-percent-ssot/spec.md`](../../.scratch/rust-100-percent-ssot/spec.md)
- **Migration Strategy**: **Expand–Contract** (keep CI green at every step before Hard Cut deletion)

---

## Target End-State Directory Layout

```text
Skill_LN/
├── .agents/skills/
│   ├── erp-ln-progguide/        # SKILL.md, references/, index/, templates/ (NO scripts/, NO tests/)
│   └── ln_studio_skill/         # SKILL.md, references/, templates/ (NO tools/, NO scripts/)
├── .github/workflows/
│   ├── ci.yml                   # Cached 4-pillar Rust-Core Quality Gate
│   └── release.yml              # Builds skill-ln.exe (Windows x64) + packages lean skill zips
├── rust/                        # 100% Single Source of Truth (CLI, 28 schemars MCP tools, linter, kb, jca, model, scm, verify)
└── scripts/
    ├── run_checks.py            # 4-pillar Unified Checks Gateway + --sync-skill pruning
    ├── package_release.py       # Packages lean skills + vscode + skill-ln.exe
    ├── tests/                   # Dev/CI & KB ETL Python tests only
    └── developer/
        ├── java_bridge/         # Relocated Dev/Oracle reference (LNStudioJcaBridge.java, AdminSyncHelper.java)
        └── kb_pipeline/         # Relocated offline KB ETL converters & indexers (8 scripts)
```

---

## Phase-by-Phase Execution Roadmap (7 Tracer-Bullet Slices)

### Phase 1 — Close Remaining Rust Runtime Gaps (`doc-search` Multi-Skill & Crash-Only `ln-verify`)
- **Scope**:
  - Extend `rust/crates/ln-kb/src/doc_search.rs` and `rust/bins/skill-ln/src/{cli.rs, commands.rs}` so `skill-ln doc-search` accepts `--skill progguide|studio|all` (and `--dir studio_guide|all`), discovering `.agents/skills/ln_studio_skill/references` (and `~/.gemini/config/skills/ln_studio_skill/references`) alongside `erp-ln-progguide/references`.
  - Remove `invoke_python_fallback`, `find_python_builder_script*`, and `FallbackMode::Auto` from `rust/crates/ln-verify/src/fallback.rs` (retaining `Strict` and `Off` Sanitized Crash Fixture recording) and update `rust/crates/ln-verify/tests/test_fallback.rs` and `rust/bins/skill-ln/src/{cli.rs, main.rs}`.
- **Verify**: `Push-Location rust; cargo test -p ln-kb -p ln-verify --bin skill-ln; Pop-Location`

### Phase 2 — Schema-Driven MCP Registry (`schemars`) & `export-mcp-schema`
- **Scope**:
  - Add `schemars = "0.8"` to `rust/Cargo.toml` and `rust/bins/skill-ln/Cargo.toml`.
  - Define `#[derive(Deserialize, JsonSchema)]` input structs for all 28 existing tools in `rust/bins/skill-ln/src/mcp/tools.rs`, generating `inputSchema` from `schemars::schema_for!` and deserializing `arguments` directly via `serde_json::from_value`.
  - Add `skill-ln export-mcp-schema` CLI subcommand in `rust/bins/skill-ln/src/{cli.rs, commands.rs}` emitting deterministic JSON for all 28 registered tools.
  - Add black-box CLI/MCP tests covering `export-mcp-schema`, `tools/list`, strict typed validation errors, and `tools/call` envelopes.
- **Verify**: `Push-Location rust; cargo test --bin skill-ln; Pop-Location`

### Phase 3 — Convert Python/Java Differential Tests to Pure-Rust Golden Fixtures
- **Scope**:
  - Replace `python` subprocess calls in:
    - `rust/crates/ln-linter/tests/test_differential_python.rs` (embed golden diagnostic expectations for all 25 rules)
    - `rust/crates/ln-model/tests/test_differential_generators.rs` (embed golden Single-Line TDE XML outputs; delete `rust/crates/ln-model/tests/generate_python_xml.py`)
    - `rust/crates/ln-model/tests/test_differential_validator.rs` (embed golden 4-layer validator diagnostics)
    - `rust/crates/ln-eclipse-compat/tests/test_markers.rs` and `test_properties_index.rs` (pure-Rust golden binary byte vectors + roundtrip codecs)
    - `rust/crates/ln-eclipse-compat/tests/test_admin.rs` (pure-Rust golden `0xACED0005` byte fixtures; remove dependency on `AdminSyncHelper.class`)
- **Verify**: Run `cargo test --workspace` with Python and Java excluded from `PATH` to prove 100% hermetic execution.

### Phase 4 — Relocate Offline KB ETL, Dev/Oracle Java Bridge & Dev/CI Python Tests
- **Scope**:
  - Move `LNStudioJcaBridge.java` and `AdminSyncHelper.java` from `.agents/skills/ln_studio_skill/tools/lib/` to `scripts/developer/java_bridge/` (do not carry compiled `.class` files in `.agents/skills/`).
  - Move the 8 offline KB ETL scripts (`convert_chm.py`, `convert_pdf_interfaces.py`, `convert_txt_dev_tools.py`, `convert_txt_studio_guide.py`, `extract_studio_dictionaries.py`, `generate_indices.py`, `update_pipeline.py`, `validate_skill.py`) from `.agents/skills/ln_studio_skill/tools/` to `scripts/developer/kb_pipeline/`, updating their internal repo-root/path resolution.
  - Move `test_run_checks.py`, `test_doc_links.py`, `test_convert_chm.py`, `test_convert_pdf.py`, `test_generate_indices.py`, `test_update_pipeline.py`, `test_validate_skill.py` (and required fixtures) into `scripts/tests/`.
- **Verify**: `python -m unittest discover -s scripts/tests -p "test_*.py"` and `python scripts/run_checks.py`

### Phase 5 — Switch `scripts/run_checks.py` & `.github/workflows/ci.yml` to 4-Pillar Rust-Core Gate
- **Scope**:
  - Refactor `scripts/run_checks.py`:
    1. Implement self-contained Single-XML TDE layout scanning in `check_layout()` without importing `admin_sync.py`.
    2. Replace `check_parity()` Python `ln_studio_mcp` import with Rust-to-Doc MCP Parity checking `skill-ln export-mcp-schema` output against `.agents/skills/ln_studio_skill/references/MCP_TOOLS_REFERENCE.md` (auto-building or locating `skill-ln.exe`).
    3. Scope `check_syntax()` and `unittest` strictly to `scripts/` and `scripts/tests/`.
    4. Add `cargo clippy --workspace --all-targets -- -D warnings` and expanded `skill-ln.exe` smoke checks (`--version`, `fn-search`, `doc-search`, `audit-4gl`, `export-mcp-schema`) inside `run_unit_tests()`.
  - Update `.github/workflows/ci.yml` with `Swatinem/rust-cache@v2` and full execution of `python scripts/run_checks.py`.
- **Verify**: `python scripts/run_checks.py`

### Phase 6 — Hard-Cut Runtime Python Skill Tools, Prune `--sync-skill` & Automate `skill-ln.exe` Release
- **Scope**:
  - Delete all remaining runtime Python modules and runtime parity tests from `.agents/skills/ln_studio_skill/{tools,scripts}/` and `.agents/skills/erp-ln-progguide/{scripts,tests}/`.
  - Update `SKILL_CONFIGS` in `scripts/run_checks.py` (`ln_studio_skill`: `["SKILL.md", "templates", "references"]`; `erp-ln-progguide`: `["SKILL.md", "references", "index", "templates"]`) and enhance `sync_global_skill()` to remove retired subdirectories (`tools`, `scripts`, `tests`) from `~/.gemini/config/skills/<skill>/`.
  - Update `scripts/package_release.py` and `.github/workflows/release.yml` to set up Rust (`dtolnay/rust-toolchain@stable` + `Swatinem/rust-cache@v2`), run `cargo build --release --bin skill-ln`, run `python scripts/run_checks.py`, and publish `skill-ln.exe` (both standalone/zip) alongside lean Python-free skill zips.
- **Verify**: `python scripts/run_checks.py --sync-skill` and `python scripts/package_release.py --version v0.0.0-test --output-dir .scratch/dist-test` (inspect zip contents for zero `.py`/`.jar`/`.class` inside skill zips and presence of `skill-ln.exe`, then clean `.scratch/dist-test`).

### Phase 7 — Final Documentation Cutover & 3-Seam Verification
- **Scope**:
  - Update `AGENTS.md` (preserving `<= 60` lines), root `README.md`, `.agents/skills/erp-ln-progguide/README.md`, `.agents/skills/ln_studio_skill/README.md`, and skill reference guides (`CLI_REFERENCE.md`, `MCP_TOOLS_REFERENCE.md`, etc.) to eliminate stale Python runtime references and document `skill-ln.exe` SSOT + `scripts/developer/{java_bridge,kb_pipeline}/`.
  - Run full end-to-end verification across all 3 Testing Seams (`skill-ln.exe` CLI/MCP, hermetic `cargo clippy` + `cargo test --workspace`, and `python scripts/run_checks.py --sync-skill`).

---

## Rollback & Safety Notes
- Create a lightweight Git tag (e.g., `pre-rust-ssot-cutover`) prior to executing Phase 6 Hard Cut so any retired Python script remains immediately retrievable from Git history.
- Keep `scripts/developer/java_bridge/LNStudioJcaBridge.java` functional against JDK 11 + `JCAAdapter4ERPln` as an independent protocol oracle if a future LN Server patch changes JCA/BDE wire behavior.
