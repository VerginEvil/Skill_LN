#!/usr/bin/env python3
"""
scripts/run_checks.py
Unified checks gateway, skill markdown lint gate, and pre-commit guardrail for Skill_LN.
ADR 0014: Quality Hardening, CI Guardrails, and Layout Enforcement.
ADR 0017: Runtime Error Prevention, Audit Guardrails, and Skill Hardening.
ADR 0018: Lean Skill Architecture, Progressive Disclosure & Automated Skill Lint Gate.

Usage:
    python scripts/run_checks.py                  # Run all checks (syntax, layout, skill-lint, tests)
    python scripts/run_checks.py --syntax-only    # Run only syntax compilation check
    python scripts/run_checks.py --layout-only    # Run only layout validation
    python scripts/run_checks.py --skill-lint-only# Run only skill markdown lint gate (ADR 0018)
    python scripts/run_checks.py --install-hook   # Install .git/hooks/pre-commit
    python scripts/run_checks.py --sync-skill     # Synchronize verified skills to global config
"""

import os
import sys
import json
import stat
import re
import shutil
import tempfile
import argparse
import compileall
import subprocess
from pathlib import Path
from typing import Optional, List, Tuple

REPO_ROOT = Path(__file__).resolve().parent.parent
SCRIPTS_DIR = REPO_ROOT / "scripts"
DEV_TESTS_DIR = SCRIPTS_DIR / "tests"


def resolve_skill_dir(repo_root: Path, skill_name: str) -> Path:
    """Resolves canonical skill directory under .agents/skills/<name> (ADR 0022)."""
    return repo_root / ".agents" / "skills" / skill_name


STUDIO_DIR = resolve_skill_dir(REPO_ROOT, "ln-studio")
PROGGUIDE_DIR = resolve_skill_dir(REPO_ROOT, "erp-ln-progguide")

LEGACY_PLURAL_DIRS = {
    "reports",
    "tables",
    "sessions",
    "libraries",
    "domains",
    "menus",
    "messages",
    "questions",
    "functions",
    "additionals",
    "charts",
    "labels",
}

MANAGED_EXTENSIONS = {
    ".tbl",
    ".ses",
    ".lib",
    ".dmn",
    ".lbl",
    ".mnu",
    ".rpt",
    ".msg",
    ".qst",
    ".que",
    ".add",
    ".fnc",
    ".fun",
}

SKILL_CONFIGS = {
    "ln-studio": ["SKILL.md", "templates", "references"],
    "erp-ln-progguide": ["SKILL.md", "references", "templates"],
}
LEGACY_SKILL_NAMES = ("ln_studio_skill",)
RETIRED_SKILL_SUBDIRS = ("tools", "scripts", "tests")


def find_skill_ln_exe(
    repo_root: Optional[Path] = None,
    auto_build: bool = False,
) -> Optional[Path]:
    """Locate newest compiled skill-ln binary cross-platform, rebuilding debug if missing or stale when auto_build=True."""
    root = repo_root or REPO_ROOT
    rust_dir = root / "rust"
    bin_name = "skill-ln.exe" if os.name == "nt" else "skill-ln"
    candidates: List[Path] = []
    env_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if env_target:
        et = Path(env_target)
        candidates.extend([et / "release" / bin_name, et / "debug" / bin_name])
    candidates.extend([
        rust_dir / "target" / "release" / bin_name,
        rust_dir / "target" / "debug" / bin_name,
    ])
    existing = [p for p in candidates if p.is_file()]
    newest_exe = max(existing, key=lambda p: p.stat().st_mtime) if existing else None

    needs_build = newest_exe is None
    if not needs_build and auto_build and rust_dir.is_dir():
        newest_src = max(
            (p.stat().st_mtime for pat in ("*.rs", "Cargo.toml") for p in rust_dir.rglob(pat)),
            default=0.0,
        )
        if newest_src > newest_exe.stat().st_mtime:
            needs_build = True

    if not needs_build or not auto_build or not rust_dir.is_dir():
        return newest_exe

    cargo_name = "cargo.exe" if os.name == "nt" else "cargo"
    cargo_bin = Path.home() / ".cargo" / "bin" / cargo_name
    cargo_cmd = str(cargo_bin) if cargo_bin.exists() else "cargo"
    env_rust = os.environ.copy()
    if cargo_bin.parent.exists():
        env_rust["PATH"] = str(cargo_bin.parent) + os.pathsep + env_rust.get("PATH", "")
    proc = subprocess.run(
        [cargo_cmd, "build", "--bin", "skill-ln"],
        cwd=str(rust_dir),
        env=env_rust,
    )
    if proc.returncode != 0:
        return newest_exe
    existing = [p for p in candidates if p.is_file()]
    return max(existing, key=lambda p: p.stat().st_mtime) if existing else None


def validate_activity_layout(activity_dir: Path) -> List[str]:
    """Validate that an activity workspace follows Single-XML TDE layout (ADR 0012 & ADR 0014)."""
    errors: List[str] = []
    if not activity_dir.exists() or not activity_dir.is_dir():
        return errors

    for child in activity_dir.iterdir():
        if child.is_dir() and child.name.lower() in LEGACY_PLURAL_DIRS:
            for f in child.rglob("*"):
                if f.is_file() and f.suffix.lower() in MANAGED_EXTENSIONS:
                    rel = f.relative_to(activity_dir).as_posix()
                    errors.append(
                        f"Single-XML TDE layout violation: Component '{rel}' resides in legacy plural directory '{child.name}'. "
                        f"Components must follow canonical layout (e.g. {{pkg}}/{child.name.rstrip('s')}/...)."
                    )

    for f in activity_dir.rglob("*"):
        if f.is_file() and f.suffix.lower() in MANAGED_EXTENSIONS:
            rel = f.relative_to(activity_dir)
            parts = rel.parts
            if any(p.startswith(".") for p in parts[:-1]):
                continue
            if len(parts) < 3:
                errors.append(
                    f"Single-XML TDE layout violation: Component '{rel.as_posix()}' is at invalid directory depth {len(parts)}. "
                    f"Expected canonical TDE path {{package}}/{{type}}/[{{module}}/]{{name}}{{ext}}."
                )

    return sorted(set(errors))


def check_syntax() -> bool:
    """Compiles all Dev/CI Python sources under scripts/."""
    print("=== [1/4] Checking Python Syntax Compilation (Dev/CI scripts/) ===")
    ok = compileall.compile_dir(str(SCRIPTS_DIR), quiet=1, force=False)
    if ok:
        print("[PASS] Python syntax clean across scripts/.")
        return True
    print("[FAIL] Python syntax errors detected under scripts/.")
    return False


def check_layout() -> bool:
    """Verifies that all activities on disk comply with Single-XML TDE layout (ADR 0012 & ADR 0014)."""
    print("\n=== [2/4] Checking Single-XML TDE Layout Compliance ===")
    errors: List[str] = []
    scanned = 0
    seen_dirs = set()
    for marker in (".project", ".admin"):
        for cand in REPO_ROOT.rglob(marker):
            act_dir = cand.parent.resolve()
            if ".git" in act_dir.parts or ".scratch" in act_dir.parts or act_dir in seen_dirs:
                continue
            seen_dirs.add(act_dir)
            scanned += 1
            errors.extend(validate_activity_layout(act_dir))

    if errors:
        for err in errors:
            print(f"  [ERROR] {err}")
        print(f"[FAIL] Single-XML layout compliance failed with {len(errors)} violation(s).")
        return False

    print(f"[PASS] Single-XML layout compliance clean ({scanned} activity workspace(s) scanned).")
    return True


def _resolve_and_validate_path(
    skill_file: Path,
    raw_path: str,
    path_prefixes: Optional[Tuple[str, ...]] = None,
) -> Optional[str]:
    """Validates that a relative path string points to an existing file/directory on disk."""
    clean = raw_path.partition("#")[0].strip()
    if not clean or any(c in clean for c in "<>|*?"):
        return None
    if path_prefixes and not any(clean.startswith(prefix) for prefix in path_prefixes):
        return None
    target_path = (skill_file.parent / clean).resolve()
    if not target_path.exists():
        return clean
    return None


def _extract_frontmatter_info(
    lines: List[str], label: str
) -> Tuple[Optional[str], List[str]]:
    """Validates YAML frontmatter and extracts the description string."""
    errors: List[str] = []
    if not lines or lines[0].strip() != "---":
        return None, [f"{label} missing opening YAML frontmatter '---'."]

    closing_idx = next(
        (idx for idx in range(1, len(lines)) if lines[idx].strip() == "---"),
        -1,
    )
    if closing_idx == -1:
        return None, [f"{label} missing closing YAML frontmatter '---'."]

    fm_lines = lines[1:closing_idx]
    fm_text = "\n".join(fm_lines)
    if not re.search(r"^name:\s*\S+", fm_text, re.MULTILINE):
        errors.append(f"{label} frontmatter missing non-empty 'name'.")

    desc_text: Optional[str] = None
    for idx, line in enumerate(fm_lines):
        m = re.match(r"^description:\s*(.*)$", line)
        if not m:
            continue
        raw_val = m.group(1).strip()
        if raw_val in ("|", ">", "|-", ">-"):
            block: List[str] = []
            for sub in fm_lines[idx + 1:]:
                if sub and (sub[0].isspace()):
                    block.append(sub.strip())
                elif not sub.strip():
                    continue
                else:
                    break
            desc_text = " ".join(block).strip()
        else:
            if len(raw_val) >= 2 and raw_val[0] == raw_val[-1] and raw_val[0] in ('"', "'"):
                raw_val = raw_val[1:-1].strip()
            desc_text = raw_val
        break

    if not desc_text:
        errors.append(f"{label} frontmatter missing non-empty 'description'.")
    return desc_text, errors


def _validate_markdown_links(
    md_file: Path, display_label: str, link_re: re.Pattern
) -> List[str]:
    """Checks all relative markdown links inside a markdown file."""
    try:
        md_text = md_file.read_text(encoding="utf-8")
    except OSError:
        return []
    errors: List[str] = []
    for m in link_re.finditer(md_text):
        raw = m.group(2).strip()
        if not raw or raw.startswith(("#", "http://", "https://", "mailto:")):
            continue
        broken = _resolve_and_validate_path(md_file, raw)
        if broken:
            errors.append(f"{display_label}: broken markdown link -> {broken}")
    return errors


def _find_orphaned_top_level_refs(
    skill_file: Path, refs_dir: Path, link_re: re.Pattern, inline_code_re: re.Pattern
) -> List[str]:
    """Finds top-level references/*.md files unreachable from SKILL.md."""
    if not refs_dir.is_dir():
        return []
    top_refs = {p.resolve(): p for p in sorted(refs_dir.glob("*.md"))}
    if not top_refs:
        return []

    visited: set = set()
    queue: List[Path] = [skill_file.resolve()]
    while queue:
        cur = queue.pop(0)
        if cur in visited or not cur.is_file():
            continue
        visited.add(cur)
        try:
            text = cur.read_text(encoding="utf-8")
        except OSError:
            continue
        candidates = [m.group(2).strip() for m in link_re.finditer(text)]
        if cur == skill_file.resolve():
            no_fences = re.sub(r"```[\s\S]*?```", "", text)
            for m in inline_code_re.finditer(no_fences):
                for tok in m.group(1).split():
                    t = tok.strip("()[]'\",;:")
                    if t.startswith("references/"):
                        candidates.append(t)
        for raw in candidates:
            if not raw or raw.startswith(("#", "http://", "https://", "mailto:")):
                continue
            clean = raw.partition("#")[0].strip()
            if not clean or any(c in clean for c in "<>|*?"):
                continue
            resolved = (cur.parent / clean).resolve()
            if resolved in top_refs and resolved not in visited:
                queue.append(resolved)

    return [
        f"{skill_file.parent.name}/references/{p.name}: orphaned top-level reference (not linked from SKILL.md)"
        for resolved, p in top_refs.items()
        if resolved not in visited
    ]


def check_skill_markdown(
    repo_root: Optional[Path] = None,
    max_lines: int = 80,
    max_desc_words: int = 45,
    max_steering_lines: int = 60,
) -> bool:
    """Verifies frontmatter, word/line budgets, link integrity, and reference orphans (ADR 0018 & ADR 0025)."""
    root = repo_root or REPO_ROOT
    print(
        f"\n=== [3/4] Checking Skill & Rule Markdown Lint Gate "
        f"(SKILL <= {max_lines}L, desc <= {max_desc_words}w, steering/rules <= {max_steering_lines}L) ==="
    )

    skill_names = ["ln-studio", "erp-ln-progguide"]
    errors: List[str] = []
    link_re = re.compile(r"\[([^\]]*)\]\(([^)]+)\)")
    inline_code_re = re.compile(r"(?<!`)`([^`\n]+)`(?!`)")
    path_prefixes = ("references/", "scripts/", "tools/", "templates/", "index/", "../")

    for sname in skill_names:
        skill_dir = resolve_skill_dir(root, sname)
        skill_file = skill_dir / "SKILL.md"
        if not skill_file.exists():
            errors.append(f"{sname}/SKILL.md does not exist.")
            continue

        try:
            content = skill_file.read_text(encoding="utf-8")
        except OSError as e:
            errors.append(f"{sname}/SKILL.md could not be read: {e}")
            continue

        lines = content.splitlines()
        line_count = len(lines)

        desc_text, fm_errors = _extract_frontmatter_info(lines, f"{sname}/SKILL.md")
        errors.extend(fm_errors)
        if desc_text:
            desc_words = len(desc_text.split())
            if desc_words > max_desc_words:
                errors.append(
                    f"{sname}/SKILL.md: description is {desc_words} words, exceeds budget of {max_desc_words} words."
                )

        if line_count > max_lines:
            errors.append(f"{sname}/SKILL.md: {line_count} lines exceeds maximum budget of {max_lines} lines.")

        targets = [skill_file]
        refs_dir = skill_dir / "references"
        if refs_dir.is_dir():
            targets.extend(sorted(refs_dir.rglob("*.md")))
        if sname == "ln-studio":
            errors.extend(_find_orphaned_top_level_refs(skill_file, refs_dir, link_re, inline_code_re))

        for md_file in targets:
            rel_label = f"{sname}/{md_file.relative_to(skill_dir).as_posix()}"
            errors.extend(_validate_markdown_links(md_file, rel_label, link_re))

        content_no_fences = re.sub(r"```[\s\S]*?```", "", content)
        for m in inline_code_re.finditer(content_no_fences):
            code_text = m.group(1).strip()
            for token in code_text.split():
                t = token.strip("()[]'\",;:")
                broken = _resolve_and_validate_path(skill_file, t, path_prefixes=path_prefixes)
                if broken:
                    errors.append(f"{sname}/SKILL.md: broken inline path pointer -> {broken}")

    # Steering & tracked rules line budgets + relative link validation (ADR 0025)
    steering_targets: List[Tuple[Path, str]] = []
    agents_md = root / "AGENTS.md"
    if agents_md.is_file():
        steering_targets.append((agents_md, "AGENTS.md"))
    rules_dir = root / ".agents" / "rules"
    if rules_dir.is_dir():
        for rule_file in sorted(rules_dir.glob("*.md")):
            if rule_file.name == "repos.local.md":
                continue
            steering_targets.append((rule_file, f".agents/rules/{rule_file.name}"))

    for md_path, label in steering_targets:
        try:
            md_lines = md_path.read_text(encoding="utf-8").splitlines()
        except OSError as e:
            errors.append(f"{label} could not be read: {e}")
            continue
        if len(md_lines) > max_steering_lines:
            errors.append(
                f"{label}: {len(md_lines)} lines exceeds maximum budget of {max_steering_lines} lines."
            )
        errors.extend(_validate_markdown_links(md_path, label, link_re))

    if errors:
        for err in errors:
            print(f"  [ERROR] {err}")
        print(f"[FAIL] Skill markdown lint failed with {len(errors)} violation(s).")
        return False

    print(
        f"[PASS] Skill & rule markdown lint clean "
        f"(skills <= {max_lines}L / {max_desc_words}w, steering/rules <= {max_steering_lines}L)."
    )
    return True


def check_hygiene(repo_root: Optional[Path] = None) -> bool:
    """Scans tracked code and skill/rule docs for local paths, internal URLs, and customer identifiers."""
    root = repo_root or REPO_ROOT
    print("\n=== [3b/5] Checking Tracked Hygiene & Leak Guardrail ===")

    proc = subprocess.run(
        ["git", "ls-files"],
        cwd=str(root),
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        print("[WARN] git ls-files unavailable; skipped hygiene scan.")
        return True

    # Collect private names dynamically from gitignored overlay if present (without hardcoding them in tracked files)
    private_tokens: List[str] = []
    local_overlay = root / ".agents" / "rules" / "repos.local.md"
    if local_overlay.is_file():
        overlay_text = local_overlay.read_text(encoding="utf-8", errors="ignore")
        for m in re.finditer(r"`([A-Za-z0-9][A-Za-z0-9_-]*(?:_TST|_TRN|_REIN|-Customization|_Custimuzation))`", overlay_text):
            tok = m.group(1)
            if tok not in ("PRD_ENV", "DEV_ENV", "TRN_ENV", "ENV_WORKSPACE") and tok not in private_tokens:
                private_tokens.append(tok)

    patterns = [
        ("workstation_path", re.compile(r"(?i)(?:[a-z]:[/\\]{1,2}users[/\\]{1,2}(?!<)[a-z0-9._-]+|d:[/\\]{1,2}ln studio|/home/(?!<)[a-z0-9._-]+/)")),
        ("internal_ip_url", re.compile(r"https?://(?:192\.168|10\.\d+)\.\d+\.\d+")),
    ]
    if private_tokens:
        escaped = "|".join(re.escape(t) for t in private_tokens)
        patterns.append(("private_overlay_token", re.compile(rf"\b(?:{escaped})\b")))

    def _in_scope(rel_path: str) -> bool:
        if rel_path in ("scripts/run_checks.py", ".agents/rules/repos.example.md"):
            return False
        if rel_path.endswith(".md") and (
            rel_path in ("README.md", "AGENTS.md")
            or rel_path.startswith((".agents/rules/", ".agents/skills/ln-studio/", ".agents/skills/erp-ln-progguide/"))
            and "/references/guide/" not in rel_path
            and "/references/public_interfaces/" not in rel_path
            and "/references/extensions/" not in rel_path
            and "/references/afs/" not in rel_path
            and "/references/best_practices/" not in rel_path
        ):
            return True
        if rel_path.startswith("scripts/") and rel_path.endswith(".py") and not rel_path.startswith("scripts/tests/"):
            return True
        if rel_path.startswith("rust/") and "/src/" in rel_path and rel_path.endswith(".rs"):
            return True
        return False

    violations: List[str] = []
    scanned = 0
    for rel in proc.stdout.splitlines():
        if not _in_scope(rel):
            continue
        fp = root / rel
        if not fp.is_file():
            continue
        scanned += 1
        txt = fp.read_text(encoding="utf-8", errors="ignore")
        for label, rx in patterns:
            m = rx.search(txt)
            if m:
                violations.append(f"{rel}: [{label}] matched {m.group(0)!r}")

    if violations:
        for v in violations:
            print(f"  [ERROR] {v}")
        print(f"[FAIL] Hygiene scan failed with {len(violations)} violation(s).")
        return False

    print(f"[PASS] Hygiene scan clean ({scanned} tracked file(s) scanned).")
    return True


def check_parity(
    repo_root: Optional[Path] = None,
    schema_data: Optional[dict] = None,
) -> bool:
    """Verifies Rust SSOT MCP schema export (28 tools) <-> MCP_TOOLS_REFERENCE.md parity."""
    root = repo_root or REPO_ROOT
    print("\n=== [3c/5] Checking Rust-to-Doc MCP Schema Parity ===")
    errors: List[str] = []

    if schema_data is None:
        exe = find_skill_ln_exe(root, auto_build=True)
        if exe is None:
            print("[FAIL] Could not locate or build skill-ln.exe for export-mcp-schema.")
            return False
        proc = subprocess.run(
            [str(exe), "export-mcp-schema"],
            cwd=str(root),
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            print(f"[FAIL] skill-ln export-mcp-schema failed (rc={proc.returncode}): {proc.stderr}")
            return False
        try:
            schema_data = json.loads(proc.stdout)
        except json.JSONDecodeError as e:
            print(f"[FAIL] export-mcp-schema did not emit valid JSON: {e}")
            return False

    tools_list = schema_data.get("tools", [])
    tool_count = schema_data.get("tool_count")
    if tool_count != 32 or len(tools_list) != 32:
        errors.append(
            f"Expected 32 exported MCP tools, got tool_count={tool_count!r}, len(tools)={len(tools_list)}."
        )

    rs_tools = set()
    for tool in tools_list:
        tname = tool.get("name", "")
        if not tname or not isinstance(tname, str):
            errors.append("Exported MCP tool entry missing non-empty 'name'.")
            continue
        rs_tools.add(tname)
        desc = tool.get("description", "")
        if not desc or not isinstance(desc, str):
            errors.append(f"Exported MCP tool '{tname}' missing non-empty 'description'.")
        schema = tool.get("inputSchema")
        if not isinstance(schema, dict) or schema.get("type") != "object" or "properties" not in schema:
            errors.append(
                f"Exported MCP tool '{tname}' has invalid inputSchema (must have type=='object' and 'properties')."
            )

    mcp_ref = root / ".agents" / "skills" / "ln-studio" / "references" / "MCP_TOOLS_REFERENCE.md"
    if not mcp_ref.is_file():
        errors.append(f"Missing MCP tools reference doc: {mcp_ref}")
    else:
        ref_text = mcp_ref.read_text(encoding="utf-8")
        ref_tools = set(re.findall(r"`(ln_[a-z0-9_]+)`", ref_text))
        missing_in_ref = sorted(rs_tools - ref_tools)
        extra_in_ref = sorted(ref_tools - rs_tools)
        if missing_in_ref:
            errors.append(f"MCP_TOOLS_REFERENCE.md missing exported tool(s): {missing_in_ref}")
        if extra_in_ref:
            errors.append(f"MCP_TOOLS_REFERENCE.md lists extra/stale tool(s) not exported by Rust: {extra_in_ref}")

    if errors:
        for err in errors:
            print(f"  [ERROR] {err}")
        print(f"[FAIL] Rust-to-Doc MCP parity check failed with {len(errors)} violation(s).")
        return False

    print(f"[PASS] Rust-to-Doc MCP schema parity verified ({len(rs_tools)} tools exported & documented).")
    return True


def _extract_skill_frontmatter_name(skill_md: Path) -> Optional[str]:
    try:
        lines = skill_md.read_text(encoding="utf-8").splitlines()
    except OSError:
        return None
    if not lines or lines[0].strip() != "---":
        return None
    for line in lines[1:]:
        if line.strip() == "---":
            break
        m = re.match(r"^name:\s*(.+)$", line.strip())
        if m:
            return m.group(1).strip().strip("\"'")
    return None


def check_manifests(repo_root: Optional[Path] = None) -> bool:
    """Verifies version, skill names, and paths across Cargo.toml, SKILL.md, skills.sh.json, and .claude-plugin/plugin.json."""
    root = repo_root or REPO_ROOT
    print("\n=== [3d/5] Checking Ecosystem Manifests & Version Sync Gate ===")
    errors: List[str] = []

    cargo_toml = root / "rust" / "Cargo.toml"
    cargo_version: Optional[str] = None
    if not cargo_toml.is_file():
        errors.append(f"Missing Cargo workspace manifest: {cargo_toml}")
    else:
        cargo_text = cargo_toml.read_text(encoding="utf-8")
        m_ver = re.search(r'(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"', cargo_text)
        if m_ver:
            cargo_version = m_ver.group(1).strip()
        else:
            errors.append("rust/Cargo.toml missing [workspace.package] version.")

    discovered_skills: dict = {}
    skills_root = root / ".agents" / "skills"
    if not skills_root.is_dir():
        errors.append(f"Missing canonical skills directory: {skills_root}")
    else:
        for child in sorted(skills_root.iterdir()):
            if child.is_dir() and (child / "SKILL.md").is_file():
                fm_name = _extract_skill_frontmatter_name(child / "SKILL.md")
                if fm_name != child.name:
                    errors.append(
                        f"Skill directory '{child.name}' frontmatter name '{fm_name}' does not match directory name."
                    )
                discovered_skills[child.name] = child

    skills_sh = root / "skills.sh.json"
    if not skills_sh.is_file():
        errors.append("Missing root manifest: skills.sh.json")
    else:
        try:
            sh_data = json.loads(skills_sh.read_text(encoding="utf-8"))
        except json.JSONDecodeError as e:
            errors.append(f"Invalid JSON in skills.sh.json: {e}")
            sh_data = {}
        sh_paths = sh_data.get("paths", [])
        if not isinstance(sh_paths, list) or not sh_paths:
            errors.append("skills.sh.json must define non-empty 'paths' list.")
        else:
            for rel_p in sh_paths:
                if not (root / rel_p).is_dir():
                    errors.append(f"skills.sh.json path does not exist: {rel_p}")
        for grp in sh_data.get("groupings", []):
            for sk in grp.get("skills", []):
                if sk not in discovered_skills:
                    errors.append(f"skills.sh.json references unknown skill '{sk}' (expected under .agents/skills/).")

    claude_plugin = root / ".claude-plugin" / "plugin.json"
    if not claude_plugin.is_file():
        errors.append("Missing Claude plugin manifest: .claude-plugin/plugin.json")
    else:
        try:
            cp_data = json.loads(claude_plugin.read_text(encoding="utf-8"))
        except json.JSONDecodeError as e:
            errors.append(f"Invalid JSON in .claude-plugin/plugin.json: {e}")
            cp_data = {}
        cp_version = cp_data.get("version")
        if cargo_version and cp_version != cargo_version:
            errors.append(
                f".claude-plugin/plugin.json version '{cp_version}' != rust/Cargo.toml version '{cargo_version}'."
            )
        cp_skills = cp_data.get("skills", [])
        if isinstance(cp_skills, str):
            cp_skills = [cp_skills]
        if not cp_skills:
            errors.append(".claude-plugin/plugin.json missing 'skills' path(s).")
        else:
            for rel_p in cp_skills:
                if not (root / rel_p).is_dir():
                    errors.append(f".claude-plugin/plugin.json skills path does not exist: {rel_p}")

    if errors:
        for err in errors:
            print(f"  [ERROR] {err}")
        print(f"[FAIL] Manifest & version sync check failed with {len(errors)} violation(s).")
        return False

    print(
        f"[PASS] Ecosystem manifests & version sync verified "
        f"(v{cargo_version}, skills={sorted(discovered_skills.keys())})."
    )
    return True


def detect_staged_scopes(repo_root: Optional[Path] = None) -> Tuple[bool, bool]:
    """Determines (run_dev_python, run_rust) test scopes from git staged files."""
    root = repo_root or REPO_ROOT
    proc = subprocess.run(
        ["git", "diff", "--cached", "--name-only"],
        cwd=str(root),
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return True, True

    staged = [line.strip().replace("\\", "/") for line in proc.stdout.splitlines() if line.strip()]
    if not staged:
        return False, False

    touches_checks = any(p == "scripts/run_checks.py" for p in staged)
    run_dev_python = any(p.startswith("scripts/") and p.endswith(".py") for p in staged)
    run_rust = touches_checks or any(p.startswith("rust/") for p in staged)
    return run_dev_python, run_rust


def run_unit_tests(
    run_dev_python: bool = True,
    run_rust: bool = True,
) -> bool:
    """Runs Dev/CI Python tests (scripts/tests) and Rust Core Gate (clippy, workspace tests, smoke checks)."""
    print("\n=== [4/4] Running Rust Core & Dev/CI Test Suites ===")

    # Suite 1 (Pillar 4): Dev/CI Python tests under scripts/tests/
    if not run_dev_python:
        print("--- [4a/4] Skipped Dev/CI Python Test Suite (no staged scripts/ Python changes) ---")
    elif DEV_TESTS_DIR.exists():
        print("--- [4a/4] Running Dev/CI Python Test Suite (scripts/tests) ---")
        cmd_dev = [
            sys.executable,
            "-m",
            "unittest",
            "discover",
            "-s",
            str(DEV_TESTS_DIR),
            "-p",
            "test_*.py",
        ]
        env_dev = os.environ.copy()
        env_dev["PYTHONPATH"] = str(SCRIPTS_DIR)
        proc_dev = subprocess.run(cmd_dev, env=env_dev)
        if proc_dev.returncode != 0:
            print(f"[FAIL] Dev/CI Python test suite failed with exit code {proc_dev.returncode}.")
            return False

    # Suite 2 (Pillar 1): Native Rust Core Gate (clippy + workspace tests + smoke checks)
    rust_dir = REPO_ROOT / "rust"
    if not run_rust:
        print("\n--- [4b/4] Skipped Rust Core Gate (no staged rust/ changes) ---")
    elif rust_dir.exists():
        cargo_name = "cargo.exe" if os.name == "nt" else "cargo"
        cargo_bin = Path.home() / ".cargo" / "bin" / cargo_name
        cargo_cmd = str(cargo_bin) if cargo_bin.exists() else "cargo"
        env_rust = os.environ.copy()
        if cargo_bin.parent.exists():
            env_rust["PATH"] = str(cargo_bin.parent) + os.pathsep + env_rust.get("PATH", "")

        print("\n--- [4b/4] Running Rust Clippy Gate (cargo clippy --workspace --all-targets -- -D warnings) ---")
        proc_clippy = subprocess.run(
            [cargo_cmd, "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
            cwd=str(rust_dir),
            env=env_rust,
        )
        if proc_clippy.returncode != 0:
            print(f"[FAIL] cargo clippy failed with exit code {proc_clippy.returncode}.")
            return False

        print("\n--- [4c/4] Running Native Rust Workspace Test Suite (cargo test --workspace) ---")
        proc_rust = subprocess.run(
            [cargo_cmd, "test", "--workspace"],
            cwd=str(rust_dir),
            env=env_rust,
        )
        if proc_rust.returncode != 0:
            print(f"[FAIL] Native Rust workspace test suite failed with exit code {proc_rust.returncode}.")
            return False

        # Suite 4d: Anti-stub static source guard + skill-ln.exe black-box smoke checks
        print("\n--- [4d/4] Running Rust Anti-Stub & CLI Binary Smoke Checks ---")
        forbidden_patterns = [
            "<DR_Message name=",
            "<DR_Question name=",
            "<DR_Function name=",
            "<DR_Additional name=",
            "<DR_Report name=",
            "http://localhost:8080/jca",
        ]
        for src_rel in ("rust/bins/skill-ln/src/commands.rs", "rust/bins/skill-ln/src/mcp/tools.rs"):
            src_path = REPO_ROOT / src_rel
            if src_path.exists():
                src_text = src_path.read_text(encoding="utf-8")
                for pat in forbidden_patterns:
                    if pat in src_text:
                        print(f"[FAIL] Forbidden stub pattern '{pat}' found in {src_rel}")
                        return False

        exe_path = find_skill_ln_exe(REPO_ROOT, auto_build=True)
        if exe_path is None:
            print("[FAIL] skill-ln.exe binary not found and auto-build failed.")
            return False

        with tempfile.TemporaryDirectory() as td:
            sample_cln = Path(td) / "smoke_valid.cln"
            sample_cln.write_text("declaration:\n\tlong\tg.ok\n", encoding="utf-8")
            smoke_cmds = [
                ["--version"],
                ["fn-search", "db.eq", "--limit", "3"],
                ["doc-search", "connectivity", "--skill", "studio", "--limit", "3"],
                ["audit-4gl", str(sample_cln)],
                ["doctor", "--json"],
            ]
            for args in smoke_cmds:
                p = subprocess.run([str(exe_path), *args], cwd=str(REPO_ROOT), capture_output=True, text=True)
                if p.returncode != 0:
                    print(f"[FAIL] {exe_path.name} {' '.join(args)} failed (rc={p.returncode}): {p.stderr}")
                    return False

            p_schema = subprocess.run(
                [str(exe_path), "export-mcp-schema"],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
            )
            if p_schema.returncode != 0:
                print(f"[FAIL] {exe_path.name} export-mcp-schema failed (rc={p_schema.returncode}): {p_schema.stderr}")
                return False
            try:
                parsed = json.loads(p_schema.stdout)
                if parsed.get("tool_count") != 32:
                    print(f"[FAIL] export-mcp-schema returned tool_count={parsed.get('tool_count')!r}, expected 32")
                    return False
            except json.JSONDecodeError as e:
                print(f"[FAIL] export-mcp-schema emitted invalid JSON: {e}")
                return False

        installed_bin = shutil.which("skill-ln")
        if installed_bin:
            installed_mtime = Path(installed_bin).stat().st_mtime
            newest_rs = max((p.stat().st_mtime for p in rust_dir.rglob("*.rs")), default=0.0)
            if newest_rs > installed_mtime:
                print(f"[WARN] Installed binary '{installed_bin}' is older than Rust source files.")
                print("       Run 'python scripts/run_checks.py --install-bin' (or copy target/release/skill-ln.exe) to refresh PATH.")

    print("[PASS] Full verification suite passed cleanly.")
    return True


def _get_target_pairs(
    target_dir: Optional[Path],
    repo_root: Optional[Path] = None,
) -> List[Tuple[str, Path, Path, bool]]:
    """Resolves (skill_name, src_dir, dest_dir, include_prefix) pairs for drift & sync."""
    root = repo_root or REPO_ROOT
    dest_base = target_dir or (Path.home() / ".gemini" / "config" / "skills")
    if target_dir and target_dir.name in SKILL_CONFIGS:
        return [(target_dir.name, resolve_skill_dir(root, target_dir.name), target_dir, False)]
    return [
        (sname, resolve_skill_dir(root, sname), dest_base / sname, True)
        for sname in SKILL_CONFIGS
    ]


def _files_differ(src: Path, dst: Path) -> bool:
    """Fast file comparison using size + mtime_ns before falling back to byte comparison."""
    if not dst.exists():
        return True
    s_stat = src.stat()
    d_stat = dst.stat()
    if s_stat.st_size != d_stat.st_size:
        return True
    if s_stat.st_mtime_ns == d_stat.st_mtime_ns:
        return False
    return src.read_bytes() != dst.read_bytes()


def check_skill_drift(
    target_dir: Optional[Path] = None,
    repo_root: Optional[Path] = None,
) -> List[str]:
    """Detects file drift between the repository skills and the global installed skills."""
    drifted: List[str] = []
    for sname, src, dest, include_prefix in _get_target_pairs(target_dir, repo_root=repo_root):
        if not dest.exists() or not src.exists():
            continue
        items_to_check = SKILL_CONFIGS.get(sname, ["SKILL.md", "references"])
        for item in items_to_check:
            s_base = src / item
            if not s_base.exists():
                continue
            if s_base.is_file():
                d_file = dest / item
                if _files_differ(s_base, d_file):
                    drifted.append(f"{sname}/{item}" if include_prefix else item)
            elif s_base.is_dir():
                for src_file in s_base.rglob("*"):
                    if not src_file.is_file() or "__pycache__" in src_file.parts or src_file.name.endswith(".pyc") or ".git" in src_file.parts:
                        continue
                    rel = src_file.relative_to(src).as_posix()
                    dest_file = dest / rel
                    if _files_differ(src_file, dest_file):
                        drifted.append(f"{sname}/{rel}" if include_prefix else rel)
        for retired in RETIRED_SKILL_SUBDIRS:
            if (dest / retired).exists():
                drifted.append(f"{sname}/{retired}" if include_prefix else retired)
    return drifted


def _force_remove_tree(path: Path) -> None:
    """Remove a directory tree even when Windows ReadOnly file/dir attributes are set."""
    def _clear_ro(func, p, _exc_info):
        os.chmod(p, stat.S_IWRITE)
        func(p)

    if sys.version_info >= (3, 12):
        shutil.rmtree(path, onexc=_clear_ro)
    else:
        shutil.rmtree(path, onerror=_clear_ro)


def sync_global_skill(
    target_dir: Optional[Path] = None,
    repo_root: Optional[Path] = None,
) -> bool:
    """Synchronizes verified repository skill files to global skills directory."""
    for sname, src, dest, _ in _get_target_pairs(target_dir, repo_root=repo_root):
        if not src.exists():
            print(f"[FAIL] Source skill directory not found: {src}")
            return False
        dest.mkdir(parents=True, exist_ok=True)
        items_to_sync = SKILL_CONFIGS.get(sname, ["SKILL.md"])
        for item in items_to_sync:
            s_item = src / item
            d_item = dest / item
            if not s_item.exists():
                continue
            if s_item.is_file():
                shutil.copy2(s_item, d_item)
            elif s_item.is_dir():
                if d_item.is_dir():
                    for existing in list(d_item.rglob("*")):
                        if existing.is_file() and "__pycache__" not in existing.parts and not existing.name.endswith(".pyc") and ".git" not in existing.parts:
                            rel_existing = existing.relative_to(d_item)
                            if not (s_item / rel_existing).is_file():
                                existing.unlink(missing_ok=True)
                shutil.copytree(
                    s_item,
                    d_item,
                    dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc", ".git*")
                )
        for retired in RETIRED_SKILL_SUBDIRS:
            retired_dest = dest / retired
            if retired_dest.is_dir():
                _force_remove_tree(retired_dest)
            elif retired_dest.exists():
                os.chmod(retired_dest, stat.S_IWRITE)
                retired_dest.unlink()
        print(f"[SUCCESS] Synchronized {sname} to: {dest}")

    if not (target_dir and target_dir.name in SKILL_CONFIGS):
        dest_base = target_dir or (Path.home() / ".gemini" / "config" / "skills")
        for legacy_name in LEGACY_SKILL_NAMES:
            legacy_dest = dest_base / legacy_name
            if legacy_dest.is_dir():
                _force_remove_tree(legacy_dest)
                print(f"[CLEANUP] Removed legacy skill directory: {legacy_dest}")
            elif legacy_dest.exists():
                os.chmod(legacy_dest, stat.S_IWRITE)
                legacy_dest.unlink()

    return True


def install_pre_commit_hook(git_dir: Optional[Path] = None) -> Path:
    """Installs .git/hooks/pre-commit pointing to scripts/run_checks.py --pre-commit."""
    gdir = git_dir or (REPO_ROOT / ".git")
    hooks_dir = gdir / "hooks"
    hooks_dir.mkdir(parents=True, exist_ok=True)
    hook_file = hooks_dir / "pre-commit"

    script_content = (
        "#!/bin/sh\n"
        "# Skill_LN pre-commit guardrail (ADR 0014, ADR 0017 & ADR 0018)\n"
        "python scripts/run_checks.py --pre-commit\n"
        "exit $?\n"
    )
    hook_file.write_text(script_content, encoding="utf-8")

    try:
        current_mode = os.stat(hook_file).st_mode
        os.chmod(hook_file, current_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    except Exception:
        pass

    print(f"[SUCCESS] Installed pre-commit hook at: {hook_file}")
    return hook_file


def main() -> int:
    parser = argparse.ArgumentParser(description="Skill_LN Unified Checks Gateway (ADR 0014, ADR 0017 & ADR 0018)")
    parser.add_argument("--install-hook", action="store_true", help="Install .git/hooks/pre-commit")
    parser.add_argument("--pre-commit", action="store_true", help="Fast pre-commit mode: always run static gates, run Python/Rust test suites only for staged scopes")
    parser.add_argument("--syntax-only", action="store_true", help="Run only syntax compilation")
    parser.add_argument("--layout-only", action="store_true", help="Run only layout validation")
    parser.add_argument("--skill-lint-only", action="store_true", help="Run only skill markdown lint gate (ADR 0018)")
    parser.add_argument("--skip-tests", action="store_true", help="Skip running unit tests")
    parser.add_argument("--sync-skill", action="store_true", help="Synchronize verified repository skill files to global skills directory")
    parser.add_argument("--install-bin", action="store_true", help="Build release skill-ln binary and install to ~/.cargo/bin/")
    args = parser.parse_args()

    if args.install_bin:
        rust_dir = REPO_ROOT / "rust"
        rc = subprocess.run(["cargo", "build", "--release", "--bin", "skill-ln"], cwd=str(rust_dir)).returncode
        if rc != 0:
            return rc
        bin_name = "skill-ln.exe" if os.name == "nt" else "skill-ln"
        env_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
        rel_exe = (Path(env_target) / "release" / bin_name) if env_target else (rust_dir / "target" / "release" / bin_name)
        if not rel_exe.exists():
            rel_exe = rust_dir / "target" / "release" / bin_name
        dest_dir = Path.home() / ".cargo" / "bin"
        dest_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy2(rel_exe, dest_dir / rel_exe.name)
        print(f"[SUCCESS] Installed {rel_exe.name} to: {dest_dir / rel_exe.name}")
        return 0

    if args.install_hook:
        install_pre_commit_hook()
        return 0

    if args.syntax_only:
        return 0 if check_syntax() else 1

    if args.layout_only:
        return 0 if check_layout() else 1

    if args.skill_lint_only:
        return 0 if check_skill_markdown() else 1

    # Full checks sequence (or staged-scope filtered tests under --pre-commit)
    syntax_ok = check_syntax()
    layout_ok = check_layout()
    markdown_ok = check_skill_markdown()
    hygiene_ok = check_hygiene()
    parity_ok = check_parity()
    manifests_ok = check_manifests()
    tests_ok = True
    if not args.skip_tests:
        if args.pre_commit:
            run_dev_py, run_rust = detect_staged_scopes()
            tests_ok = run_unit_tests(
                run_dev_python=run_dev_py,
                run_rust=run_rust,
            )
        else:
            tests_ok = run_unit_tests()

    if syntax_ok and layout_ok and markdown_ok and hygiene_ok and parity_ok and manifests_ok and tests_ok:
        if args.sync_skill:
            sync_global_skill()
        else:
            drifted = check_skill_drift()
            if drifted:
                print(f"\n[NOTE] Detected {len(drifted)} drifted skill file(s) relative to global skill installation.")
                print("       Pass --sync-skill to synchronize repository skill changes to global directory.")
        print("\n=======================================================")
        print(" [ALL CHECKS PASSED] Repository is ready for delivery! ")
        print("=======================================================")
        return 0
    else:
        print("\n=======================================================")
        print(" [CHECKS FAILED] Please resolve reported issues above! ")
        print("=======================================================")
        return 1


if __name__ == "__main__":
    sys.exit(main())
