#!/usr/bin/env python3
"""
Unit tests for CI and Unified Checks Gateway (scripts/run_checks.py).
ADR 0014, ADR 0015 & ADR 0017: Quality Hardening, CI Guardrails, and Skill Markdown Lint Gate.
"""

import sys
import unittest
import tempfile
import subprocess
from pathlib import Path

def _find_repo_root() -> Path:
    here = Path(__file__).resolve()
    for parent in here.parents:
        if (parent / "scripts" / "run_checks.py").exists():
            return parent
    return here.parents[3]


REPO_ROOT = _find_repo_root()
CHECKS_SCRIPT = REPO_ROOT / "scripts" / "run_checks.py"
GITHUB_CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"
GITLAB_CI_FILE = REPO_ROOT / ".gitlab-ci.yml"


class TestUnifiedChecksAndCi(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.scripts_dir = str(REPO_ROOT / "scripts")
        if cls.scripts_dir not in sys.path:
            sys.path.insert(0, cls.scripts_dir)

    @classmethod
    def tearDownClass(cls):
        if hasattr(cls, "scripts_dir") and cls.scripts_dir in sys.path:
            sys.path.remove(cls.scripts_dir)

    def test_checks_script_exists(self):
        """Asserts scripts/run_checks.py exists."""
        self.assertTrue(CHECKS_SCRIPT.exists(), "scripts/run_checks.py must exist")

    def test_ci_pipeline_exists(self):
        """Asserts CI pipeline exists and invokes scripts/run_checks.py."""
        ci_file = GITHUB_CI_FILE if GITHUB_CI_FILE.exists() else GITLAB_CI_FILE
        self.assertTrue(ci_file.exists(), "CI configuration must exist (.github/workflows/ci.yml or .gitlab-ci.yml)")
        ci_text = ci_file.read_text(encoding="utf-8")
        self.assertIn("python scripts/run_checks.py", ci_text)

    def test_install_hook(self):
        """Asserts --install-hook creates an executable pre-commit hook using --pre-commit."""
        from run_checks import install_pre_commit_hook
        with tempfile.TemporaryDirectory() as td:
            fake_git = Path(td) / ".git"
            fake_git.mkdir(parents=True)
            hook_path = install_pre_commit_hook(git_dir=fake_git)
            self.assertTrue(hook_path.exists())
            hook_content = hook_path.read_text(encoding="utf-8")
            self.assertIn("run_checks.py --pre-commit", hook_content)

    def _create_sync_fixture(self, root: Path) -> None:
        s_studio = self._create_mock_skill(root, "ln_studio_skill", "---\nname: ln_studio_skill\ndescription: s\n---\n")
        (s_studio / "templates").mkdir(parents=True)
        (s_studio / "templates" / "table.xml").write_text("<xml/>\n", encoding="utf-8")
        (s_studio / "references").mkdir(parents=True)
        (s_studio / "references" / "REF.md").write_text("# Ref\n", encoding="utf-8")

        s_prog = self._create_mock_skill(root, "erp-ln-progguide", "---\nname: erp-ln-progguide\ndescription: p\n---\n")
        (s_prog / "references").mkdir(parents=True)
        (s_prog / "references" / "GUIDE.md").write_text("abcd", encoding="utf-8")
        (s_prog / "templates").mkdir(parents=True)
        (s_prog / "templates" / "DalTwo.dal").write_text("| tpl\n", encoding="utf-8")

    def test_sync_global_skill(self):
        """Asserts --sync-skill synchronizes repository skill to destination and prunes retired Python subdirs."""
        from run_checks import sync_global_skill
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td) / "repo"
            self._create_sync_fixture(fake_root)
            target = Path(td) / "dest" / "ln_studio_skill"
            retired_tools = target / "tools"
            retired_tools.mkdir(parents=True)
            (retired_tools / "legacy.py").write_text("old\n", encoding="utf-8")

            ok = sync_global_skill(target_dir=target, repo_root=fake_root)
            self.assertTrue(ok)
            self.assertTrue(target.exists())
            self.assertTrue((target / "SKILL.md").exists())
            self.assertTrue((target / "templates" / "table.xml").exists())
            self.assertFalse(retired_tools.exists(), "Retired tools/ subdir must be pruned during sync")

    def test_dual_skill_sync_and_drift(self):
        """Asserts dual-skill synchronization, retired subdir pruning, and drift detection for both skills."""
        from run_checks import sync_global_skill, check_skill_drift
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td) / "repo"
            self._create_sync_fixture(fake_root)
            skills_root = Path(td) / "dest"
            stale_file = skills_root / "ln_studio_skill" / "references" / "STALE.md"
            stale_file.parent.mkdir(parents=True, exist_ok=True)
            stale_file.write_text("old", encoding="utf-8")
            retired_scripts = skills_root / "erp-ln-progguide" / "scripts"
            retired_scripts.mkdir(parents=True, exist_ok=True)
            (retired_scripts / "audit_4gl.py").write_text("old", encoding="utf-8")
            retired_tests = skills_root / "erp-ln-progguide" / "tests"
            retired_tests.mkdir(parents=True, exist_ok=True)
            (retired_tests / "test_old.py").write_text("old", encoding="utf-8")

            ok = sync_global_skill(target_dir=skills_root, repo_root=fake_root)
            self.assertTrue(ok)
            self.assertFalse(stale_file.exists())
            self.assertFalse(retired_scripts.exists())
            self.assertFalse(retired_tests.exists())
            self.assertTrue((skills_root / "ln_studio_skill" / "SKILL.md").exists())
            self.assertTrue((skills_root / "erp-ln-progguide" / "SKILL.md").exists())

            # Drift check should be 0 immediately after sync
            drifted = check_skill_drift(target_dir=skills_root, repo_root=fake_root)
            self.assertEqual(len(drifted), 0, f"Expected 0 drifted files, got: {drifted}")

            # Re-introducing a retired subdir must show up in drift check
            (skills_root / "ln_studio_skill" / "tools").mkdir()
            self.assertIn("ln_studio_skill/tools", check_skill_drift(target_dir=skills_root, repo_root=fake_root))
            (skills_root / "ln_studio_skill" / "tools").rmdir()

            # Mutate a file in erp-ln-progguide (both different size and same-size content change)
            progguide_skill = skills_root / "erp-ln-progguide" / "SKILL.md"
            progguide_skill.write_text("drifted content", encoding="utf-8")
            progguide_guide = skills_root / "erp-ln-progguide" / "references" / "GUIDE.md"
            progguide_guide.write_text("wxyz", encoding="utf-8")
            import os
            st = progguide_guide.stat()
            os.utime(progguide_guide, ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000_000))

            drifted_after = check_skill_drift(target_dir=skills_root, repo_root=fake_root)
            self.assertIn("erp-ln-progguide/SKILL.md", drifted_after)
            self.assertIn("erp-ln-progguide/references/GUIDE.md", drifted_after)

    def _create_mock_skill(self, root: Path, sname: str, content: str) -> Path:
        sdir = root / ".agents" / "skills" / sname
        sdir.mkdir(parents=True, exist_ok=True)
        (sdir / "SKILL.md").write_text(content, encoding="utf-8")
        return sdir

    def test_check_skill_markdown_compliant(self):
        """Asserts check_skill_markdown passes on compliant skill files."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            for sname in ("ln_studio_skill", "erp-ln-progguide"):
                sdir = fake_root / ".agents" / "skills" / sname
                (sdir / "references").mkdir(parents=True)
                ref_file = sdir / "references" / "REF.md"
                ref_file.write_text("# Reference\n", encoding="utf-8")
                content = (
                    "---\n"
                    f"name: {sname}\n"
                    "description: Valid description for testing.\n"
                    "---\n\n"
                    f"# {sname}\n\n"
                    "Check [ref](references/REF.md) and `references/REF.md`.\n"
                )
                (sdir / "SKILL.md").write_text(content, encoding="utf-8")

            ok = check_skill_markdown(repo_root=fake_root, max_lines=80)
            self.assertTrue(ok)

    def test_check_skill_markdown_line_budget_violation(self):
        """Asserts check_skill_markdown fails when SKILL.md exceeds max_lines."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            lines = ["---", "name: ln_studio_skill", "description: Valid.", "---"]
            lines.extend([f"Line {i}" for i in range(85)])
            self._create_mock_skill(fake_root, "ln_studio_skill", "\n".join(lines))
            self._create_mock_skill(fake_root, "erp-ln-progguide", "---\nname: erp-ln-progguide\ndescription: Valid.\n---\n# Title\n")

            ok = check_skill_markdown(repo_root=fake_root, max_lines=80)
            self.assertFalse(ok)

    def test_check_skill_markdown_missing_frontmatter(self):
        """Asserts check_skill_markdown fails when frontmatter is missing or missing name/description."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            self._create_mock_skill(fake_root, "ln_studio_skill", "# Title Without Frontmatter\n")
            self._create_mock_skill(fake_root, "erp-ln-progguide", "---\nname: erp-ln-progguide\ndescription: Valid.\n---\n# Title\n")

            ok = check_skill_markdown(repo_root=fake_root, max_lines=80)
            self.assertFalse(ok)

    def test_check_skill_markdown_broken_link(self):
        """Asserts check_skill_markdown fails when a markdown link or inline code path target is missing."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            content = (
                "---\n"
                "name: ln_studio_skill\n"
                "description: Valid.\n"
                "---\n\n"
                "# Title\n\n"
                "See [missing](references/NOT_FOUND.md).\n"
            )
            self._create_mock_skill(fake_root, "ln_studio_skill", content)
            self._create_mock_skill(fake_root, "erp-ln-progguide", "---\nname: erp-ln-progguide\ndescription: Valid.\n---\n# Title\n")

            ok = check_skill_markdown(repo_root=fake_root, max_lines=80)
            self.assertFalse(ok)

    def test_skill_lint_only_cli_flag(self):
        """Asserts --skill-lint-only flag is supported by scripts/run_checks.py."""
        proc = subprocess.run(
            [sys.executable, str(CHECKS_SCRIPT), "--help"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("--skill-lint-only", proc.stdout)

    def test_resolve_skill_dir_canonical_agents_layout(self):
        """Asserts resolve_skill_dir resolves canonical .agents/skills/<name> layout."""
        from run_checks import resolve_skill_dir
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            self.assertEqual(
                resolve_skill_dir(fake_root, "ln_studio_skill"),
                fake_root / ".agents" / "skills" / "ln_studio_skill",
            )

    def test_check_skill_markdown_agents_layout(self):
        """Asserts check_skill_markdown passes when skills live under .agents/skills/."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            for sname in ("ln_studio_skill", "erp-ln-progguide"):
                sdir = fake_root / ".agents" / "skills" / sname
                (sdir / "references").mkdir(parents=True)
                (sdir / "references" / "REF.md").write_text("# Reference\n", encoding="utf-8")
                content = (
                    "---\n"
                    f"name: {sname}\n"
                    "description: Valid description for testing.\n"
                    "---\n\n"
                    f"# {sname}\n\n"
                    "Check [ref](references/REF.md).\n"
                )
                (sdir / "SKILL.md").write_text(content, encoding="utf-8")

            self.assertTrue(check_skill_markdown(repo_root=fake_root, max_lines=80))

    def test_check_skill_markdown_description_word_budget_violation(self):
        """Asserts check_skill_markdown fails when YAML description exceeds 45 words."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            long_desc = " ".join(f"word{i}" for i in range(46))
            self._create_mock_skill(
                fake_root,
                "ln_studio_skill",
                f"---\nname: ln_studio_skill\ndescription: {long_desc}\n---\n# Title\n",
            )
            self._create_mock_skill(
                fake_root,
                "erp-ln-progguide",
                "---\nname: erp-ln-progguide\ndescription: Valid.\n---\n# Title\n",
            )
            self.assertFalse(check_skill_markdown(repo_root=fake_root))

    def test_check_skill_markdown_agents_and_rule_line_budget_violation(self):
        """Asserts check_skill_markdown fails when AGENTS.md or tracked rules exceed 60 lines."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            for sname in ("ln_studio_skill", "erp-ln-progguide"):
                self._create_mock_skill(
                    fake_root, sname, f"---\nname: {sname}\ndescription: Valid.\n---\n# Title\n"
                )
            (fake_root / "AGENTS.md").write_text("\n".join(f"Line {i}" for i in range(61)), encoding="utf-8")
            self.assertFalse(check_skill_markdown(repo_root=fake_root))

            (fake_root / "AGENTS.md").write_text("# Compliant AGENTS\n", encoding="utf-8")
            rules_dir = fake_root / ".agents" / "rules"
            rules_dir.mkdir(parents=True)
            (rules_dir / "oversized.md").write_text("\n".join(f"Rule {i}" for i in range(61)), encoding="utf-8")
            self.assertFalse(check_skill_markdown(repo_root=fake_root))

    def test_check_skill_markdown_orphaned_top_level_reference(self):
        """Asserts check_skill_markdown fails when a top-level ln_studio_skill/references/*.md is unlinked."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            sdir = self._create_mock_skill(
                fake_root,
                "ln_studio_skill",
                "---\nname: ln_studio_skill\ndescription: Valid.\n---\n# Title\n",
            )
            (sdir / "references").mkdir(parents=True)
            (sdir / "references" / "ORPHAN.md").write_text("# Orphan\n", encoding="utf-8")
            self._create_mock_skill(
                fake_root,
                "erp-ln-progguide",
                "---\nname: erp-ln-progguide\ndescription: Valid.\n---\n# Title\n",
            )
            self.assertFalse(check_skill_markdown(repo_root=fake_root))

    def test_check_skill_markdown_full_compliant_fixture_with_steering_and_local_overlay(self):
        """Asserts compliant steering, rules, local overlay exemption, and linked references pass."""
        from run_checks import check_skill_markdown
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            s_studio = self._create_mock_skill(
                fake_root,
                "ln_studio_skill",
                "---\nname: ln_studio_skill\ndescription: Valid studio pointer.\n---\nSee [Ref](references/REF.md).\n",
            )
            (s_studio / "references").mkdir(parents=True)
            (s_studio / "references" / "REF.md").write_text("See [Other](OTHER.md).\n", encoding="utf-8")
            (s_studio / "references" / "OTHER.md").write_text("# Other\n", encoding="utf-8")

            s_prog = self._create_mock_skill(
                fake_root,
                "erp-ln-progguide",
                "---\nname: erp-ln-progguide\ndescription: Valid progguide pointer.\n---\nSee [Hub](references/best_practices/06_hub.md).\n",
            )
            bp_dir = s_prog / "references" / "best_practices"
            bp_dir.mkdir(parents=True)
            (bp_dir / "06_hub.md").write_text("See [Pillar](06a_pillar.md).\n", encoding="utf-8")
            (bp_dir / "06a_pillar.md").write_text("# Pillar\n", encoding="utf-8")

            (fake_root / "AGENTS.md").write_text("See [Studio](.agents/skills/ln_studio_skill/SKILL.md).\n", encoding="utf-8")
            rules_dir = fake_root / ".agents" / "rules"
            rules_dir.mkdir(parents=True)
            (rules_dir / "repos.example.md").write_text("# Example rule\n", encoding="utf-8")
            # Gitignored repos.local.md is exempt from the 60-line tracked rule ceiling
            (rules_dir / "repos.local.md").write_text("\n".join(f"Local {i}" for i in range(90)), encoding="utf-8")

            self.assertTrue(check_skill_markdown(repo_root=fake_root))

    def test_package_release_dual_path_and_arcname(self):
        """Asserts package_release resolves .agents/skills/ while keeping top-level ZIP arcnames."""
        import zipfile
        import package_release
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            for sname in ("erp-ln-progguide", "ln_studio_skill"):
                sdir = fake_root / ".agents" / "skills" / sname
                sdir.mkdir(parents=True)
                (sdir / "SKILL.md").write_text(f"---\nname: {sname}\ndescription: test\n---\n", encoding="utf-8")
            dist_dir = fake_root / "dist"
            dist_dir.mkdir()
            orig_root = package_release.REPO_ROOT
            try:
                package_release.REPO_ROOT = fake_root
                z1 = package_release.package_erp_ln_progguide("v9.9.9", dist_dir)
                z2 = package_release.package_ln_studio_skill("v9.9.9", dist_dir)
            finally:
                package_release.REPO_ROOT = orig_root
            with zipfile.ZipFile(z1) as zf:
                self.assertIn("erp-ln-progguide/SKILL.md", zf.namelist())
            with zipfile.ZipFile(z2) as zf:
                self.assertIn("ln_studio_skill/SKILL.md", zf.namelist())

    def test_package_release_excludes_python_and_emits_binary_assets(self):
        """Asserts skill zips exclude .py/.class/.jar and binary packaging handles --require-binary."""
        import zipfile
        from unittest.mock import patch
        import package_release
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            for sname in ("erp-ln-progguide", "ln_studio_skill"):
                sdir = fake_root / ".agents" / "skills" / sname
                sdir.mkdir(parents=True)
                (sdir / "SKILL.md").write_text(f"---\nname: {sname}\ndescription: test\n---\n", encoding="utf-8")
                (sdir / "bad.py").write_text("print(1)\n", encoding="utf-8")
                (sdir / "bad.class").write_bytes(b"\xca\xfe\xba\xbe")
                (sdir / "bad.jar").write_bytes(b"PK")
            dist_dir = fake_root / "dist"
            dist_dir.mkdir()
            orig_root = package_release.REPO_ROOT
            try:
                package_release.REPO_ROOT = fake_root
                z1 = package_release.package_erp_ln_progguide("v9.9.9", dist_dir)
                z2 = package_release.package_ln_studio_skill("v9.9.9", dist_dir)
                for zp in (z1, z2):
                    with zipfile.ZipFile(zp) as zf:
                        names = zf.namelist()
                        self.assertFalse(any(n.endswith((".py", ".class", ".jar")) for n in names), names)

                # Missing binary raises when require_binary=True
                orig_path = package_release.Path
                with patch.object(package_release, "Path", side_effect=lambda *a: fake_root / "missing" if str(a[0]).startswith("C:/Temp") else orig_path(*a)):
                    with self.assertRaises(FileNotFoundError):
                        package_release.package_skill_ln_binary("v9.9.9", dist_dir, require_binary=True)

                # Present release binary produces both zip and standalone skill-ln.exe
                rel_bin = fake_root / "rust" / "target" / "release" / "skill-ln.exe"
                rel_bin.parent.mkdir(parents=True)
                rel_bin.write_bytes(b"MZ-TEST")
                with patch.object(package_release, "Path", side_effect=lambda *a: fake_root / "missing" if str(a[0]).startswith("C:/Temp") else orig_path(*a)):
                    assets = package_release.package_skill_ln_binary("v9.9.9", dist_dir, require_binary=True)
                self.assertEqual(len(assets), 2)
                self.assertTrue((dist_dir / "skill-ln-v9.9.9-x86_64-pc-windows-msvc.zip").is_file())
                self.assertTrue((dist_dir / "skill-ln.exe").is_file())
            finally:
                package_release.REPO_ROOT = orig_root

    def test_pre_commit_cli_flag_and_staged_scope_detection(self):
        """Asserts --pre-commit flag is supported and staged scopes select only affected test suites."""
        from unittest.mock import patch
        from run_checks import detect_staged_scopes

        proc = subprocess.run(
            [sys.executable, str(CHECKS_SCRIPT), "--help"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("--pre-commit", proc.stdout)

        def _fake_git_output(stdout_text: str, rc: int = 0):
            return subprocess.CompletedProcess(args=[], returncode=rc, stdout=stdout_text, stderr="")

        with patch("run_checks.subprocess.run", return_value=_fake_git_output("README.md\ndocs/adr/0025.md\n")):
            self.assertEqual(detect_staged_scopes(), (False, False))

        with patch("run_checks.subprocess.run", return_value=_fake_git_output("scripts/developer/kb_pipeline/update_pipeline.py\n")):
            self.assertEqual(detect_staged_scopes(), (True, False))

        with patch("run_checks.subprocess.run", return_value=_fake_git_output("rust/bins/skill-ln/src/main.rs\n")):
            self.assertEqual(detect_staged_scopes(), (False, True))

        with patch("run_checks.subprocess.run", return_value=_fake_git_output("scripts/run_checks.py\n")):
            self.assertEqual(detect_staged_scopes(), (True, True))

        with patch("run_checks.subprocess.run", return_value=_fake_git_output("", rc=1)):
            self.assertEqual(detect_staged_scopes(), (True, True))

    def test_validate_activity_layout_rules(self):
        """Asserts validate_activity_layout accepts nested TDE paths and rejects plural dirs and shallow paths."""
        from run_checks import validate_activity_layout
        with tempfile.TemporaryDirectory() as td:
            act = Path(td)
            # Clean nested path
            good = act / "tx" / "table" / "cmg" / "txcmg011.tbl"
            good.parent.mkdir(parents=True)
            good.write_text("<xml/>", encoding="utf-8")
            # Hidden .reference / .settings paths should be ignored
            hidden = act / ".reference" / "tdsls400.tbl"
            hidden.parent.mkdir(parents=True)
            hidden.write_text("<xml/>", encoding="utf-8")
            self.assertEqual(validate_activity_layout(act), [])

            # Legacy plural dir violation
            bad_plural = act / "tables" / "txcmg012.tbl"
            bad_plural.parent.mkdir(parents=True)
            bad_plural.write_text("<xml/>", encoding="utf-8")
            errs_plural = validate_activity_layout(act)
            self.assertGreaterEqual(len(errs_plural), 1)
            self.assertTrue(any("legacy plural directory" in e for e in errs_plural))
            bad_plural.unlink()
            bad_plural.parent.rmdir()

            # Shallow (<3 parts) path violation
            bad_shallow = act / "tx" / "txcmg013.tbl"
            bad_shallow.write_text("<xml/>", encoding="utf-8")
            errs_shallow = validate_activity_layout(act)
            self.assertEqual(len(errs_shallow), 1)
            self.assertIn("invalid directory depth", errs_shallow[0])

    def test_check_parity_injected_schema_and_bidirectional_drift(self):
        """Asserts check_parity validates 28-tool schemars payload bidirectionally against MCP_TOOLS_REFERENCE.md."""
        from run_checks import check_parity

        def _make_schema(names):
            return {
                "tool_count": len(names),
                "tools": [
                    {
                        "name": n,
                        "description": f"Tool {n}",
                        "inputSchema": {"type": "object", "properties": {}},
                    }
                    for n in names
                ],
            }

        tool_names = [f"ln_tool_{i:02d}" for i in range(28)]
        with tempfile.TemporaryDirectory() as td:
            fake_root = Path(td)
            mcp_ref = fake_root / ".agents" / "skills" / "ln_studio_skill" / "references" / "MCP_TOOLS_REFERENCE.md"
            mcp_ref.parent.mkdir(parents=True)
            mcp_ref.write_text("\n".join(f"| `{n}` | ok |" for n in tool_names), encoding="utf-8")

            # Valid 28-tool match
            self.assertTrue(check_parity(repo_root=fake_root, schema_data=_make_schema(tool_names)))

            # Invalid inputSchema (missing properties)
            bad_schema = _make_schema(tool_names)
            bad_schema["tools"][0]["inputSchema"] = {"type": "object"}
            self.assertFalse(check_parity(repo_root=fake_root, schema_data=bad_schema))

            # Missing tool from doc
            mcp_ref.write_text("\n".join(f"| `{n}` | ok |" for n in tool_names[:-1]), encoding="utf-8")
            self.assertFalse(check_parity(repo_root=fake_root, schema_data=_make_schema(tool_names)))

            # Extra/stale tool in doc
            mcp_ref.write_text(
                "\n".join(f"| `{n}` | ok |" for n in (tool_names + ["ln_stale_extra_tool"])),
                encoding="utf-8",
            )
            self.assertFalse(check_parity(repo_root=fake_root, schema_data=_make_schema(tool_names)))


if __name__ == "__main__":
    unittest.main()
