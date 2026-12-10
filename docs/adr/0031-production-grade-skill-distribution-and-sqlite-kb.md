# ADR 0031: Production-Grade Skill Distribution, Light Skills & Single-File SQLite KB

- **Status**: Implemented (`v3.0.0`)
- **Date**: 2026-12-10
- **Supersedes / Extends**: ADR 0015 (Skill Asset Bundles), ADR 0018 (Lean Skill Architecture), ADR 0022 (Home Repo Layout), ADR 0028 (Rust SSOT)

## Context

Previously, `.agents/skills/` stored **5,156 files (14.39 MB)** because `erp-ln-progguide` and `ln_studio_skill` bundled all converted CHM/PDF manuals (`references/guide/`, `public_interfaces/`, `studio_guide/`, etc.) and large index files directly inside the skill directories. This created three operational bottlenecks on enterprise Windows workstations:
1. Installing or syncing skills triggered 5,000+ small-file writes, causing slow Windows I/O and Antivirus real-time scanning delays.
2. The non-kebab-case directory name `ln_studio_skill` diverged from the Agent Skills ecosystem convention (`ln-studio`).
3. Distributing skills across machines required cloning the repository or downloading multi-megabyte skill ZIPs rather than installing from a single zero-clone binary (`skill-ln`) with offline-capable KB packaging.

## Decisions

1. **Kebab-Case Skill Normalization (`ln_studio_skill` -> `ln-studio`)**:
   - Rename `.agents/skills/ln_studio_skill` to `.agents/skills/ln-studio` (`name: ln-studio` in `SKILL.md`), keeping `erp-ln-progguide` unchanged.
   - Sync tooling (`run_checks.py --sync-skill` and future `skill-ln skill-install`) prunes legacy `ln_studio_skill/` directories in target agent caches to avoid trigger collisions.

2. **Split Heavy KB (`knowledge/`) from Light Embedded Skills (`.agents/skills/`)**:
   - Move heavy manuals, large generated indices (`FUNCTION_INDEX.md`, `PUBLIC_INTERFACES_INDEX.md`, `STUDIO_INDEX.md`), `functions_db.json`, `studio_syntax_completion.json`, and `INDEX.tsv` into top-level `knowledge/progguide/` and `knowledge/studio/`.
   - Move heavyweight skill `README.md` guides to `docs/skills/{erp-ln-progguide,ln-studio}.md`.
   - Keep `.agents/skills/` strictly under **~210 KB (~32 files)**: `SKILL.md` (`<= 80` lines, frontmatter `<= 45` words), `references/best_practices/`, `STUDIO_SYNTAX_COMPLETION.md`, Studio CLI/MCP/XML/Schema/Report guides, and `templates/`.

3. **2-Tier Graceful Degradation in `erp-ln-progguide/SKILL.md`**:
   - **Tier 1 (Standalone / Zero-Binary)**: Author and review 4GL/DAL/Extension code offline using bundled Cookbooks and Templates.
   - **Tier 2 (Full KB via MCP/CLI)**: Delegate deep bshell signature, AFS, Extension Point, OData/BII/BOD, Public Interface, and Dev Tools lookups to `skill-ln` (`fn-search`, `doc-search`, or MCP tools); instruct the user to install `skill-ln` rather than guessing when unavailable.

4. **Rust SSOT Single-File SQLite KB (`ln-kb.db`) & Embedded Light Skills (Phase 2)**:
   - Compile `knowledge/` into a single SQLite + FTS5 asset (`ln-kb.db`) via `skill-ln kb-build` (using `rusqlite` with `bundled` feature — zero external DLLs).
   - Resolve KB deterministically in order: `--kb-path` -> `SKILL_LN_KB_PATH` -> `./knowledge` (Dev mode) -> `~/.ln_studio/kb/ln-kb.db` (Installed mode).
   - Embed the lightweight `.agents/skills/` tree directly into `skill-ln` (`rust-embed`) and expose 4 new MCP tools (`ln_fn_search`, `ln_doc_search`, `ln_doc_read`, `ln_audit_4gl`, expanding the server from 28 to 32 tools) plus CLI `doc-read`.

5. **Zero-Clone CLI Lifecycle, Installers & Multi-OS Release Matrix (Phase 3–4)**:
   - Add `skill-install`, `kb-sync [--from-file]`, `doctor`, and Safe JSON Merge in `mcp-setup --apply`.
   - Provide SHA256-verified `install.ps1` / `install.sh` bootstrappers, cross-platform builds (`windows-x64`, `linux-x64`, `macos-arm64`), `skills.sh.json`, `.claude-plugin/plugin.json`, and CI Broken Link + Manifest Sync gates under target version `3.0.0`.
   - Historical ADRs (`0001`–`0030`), plans, and VS Code assets (`export/vscode/`) remain untouched.

## Consequences

- `.agents/skills/` drops from **5,156 files (14.39 MB)** to **32 files (~206 KB)** (98.6% smaller), enabling instant embedding and offline extraction.
- `knowledge/` preserves clean Git diffs for Markdown documentation while `ln-kb.db` eliminates 5,000+ file copy overhead on Windows endpoints.
- `ln-kb/build.rs` continues reading `knowledge/progguide/index/functions_db.json` and `knowledge/progguide/references/studio_syntax_completion.json` at compile time, preserving 100% offline `fn-search` and `audit-4gl` support.
