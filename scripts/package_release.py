#!/usr/bin/env python3
"""
scripts/package_release.py
Automated packaging script for Skill_LN release assets.
Generates hermetic ZIP archives for:
  1. erp-ln-progguide (Knowledge base & standalone 4GL audit engine)
  2. ln_studio_skill (Headless JCA automation, generators, SCM & MCP server)
  3. skill-ln-vscode (TextMate grammar, completions, snippets)

Usage:
  python scripts/package_release.py [--version v1.0.0] [--output-dir dist]
"""

import os
import sys
import shutil
import zipfile
import argparse
from pathlib import Path
from typing import List, Optional, Set

REPO_ROOT = Path(__file__).resolve().parent.parent
SKILLS_ROOT_REL = Path(".agents") / "skills"

EXCLUDE_NAMES: Set[str] = {
    "__pycache__",
    ".DS_Store",
    "Thumbs.db",
    ".git",
    ".gitignore",
    ".pytest_cache",
}

EXCLUDE_EXTS: Set[str] = {
    ".py",
    ".pyc",
    ".pyo",
    ".pyd",
    ".class",
    ".jar",
    ".swp",
    ".swo",
}

FORBIDDEN_SKILL_EXTS = (".py", ".class", ".jar")


def _assert_clean_skill_zip(zip_path: Path) -> None:
    """Fails packaging if any retired runtime/bytecode file (.py/.class/.jar) entered a skill zip."""
    with zipfile.ZipFile(zip_path, "r") as zf:
        bad = [n for n in zf.namelist() if n.lower().endswith(FORBIDDEN_SKILL_EXTS)]
    if bad:
        raise RuntimeError(f"{zip_path.name} contains forbidden files: {bad}")


def should_exclude(path: Path) -> bool:
    """Returns True if the file or directory should be excluded from release zips."""
    for part in path.parts:
        if part in EXCLUDE_NAMES:
            return True
    if path.suffix.lower() in EXCLUDE_EXTS:
        return True
    # Exclude authentic jar binaries from distribution (BYOJ policy)
    if path.suffix.lower() == ".jar":
        return True
    return False


def zip_directory(src_dir: Path, zip_file: zipfile.ZipFile, arcname_prefix: str) -> int:
    """Recursively adds files from src_dir to zip_file under arcname_prefix."""
    file_count = 0
    for root, dirs, files in os.walk(src_dir):
        # Filter directories in-place
        dirs[:] = [d for d in dirs if d not in EXCLUDE_NAMES and not d.endswith(".egg-info")]
        root_path = Path(root)

        for f in files:
            file_path = root_path / f
            if should_exclude(file_path):
                continue
            rel_path = file_path.relative_to(src_dir)
            arcname = (Path(arcname_prefix) / rel_path).as_posix()
            zip_file.write(file_path, arcname)
            file_count += 1
    return file_count


def package_erp_ln_progguide(version_str: str, dist_dir: Path) -> Path:
    skill_dir = REPO_ROOT / SKILLS_ROOT_REL / "erp-ln-progguide"
    target_zip = dist_dir / f"erp-ln-progguide-{version_str}.zip"
    print(f"Packaging {target_zip.name} ...")
    with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        count = zip_directory(skill_dir, zf, "erp-ln-progguide")
    _assert_clean_skill_zip(target_zip)
    print(f"  -> Added {count} files to {target_zip.name} ({target_zip.stat().st_size:,} bytes)")
    return target_zip


def package_ln_studio_skill(version_str: str, dist_dir: Path) -> Path:
    skill_dir = REPO_ROOT / SKILLS_ROOT_REL / "ln_studio_skill"
    target_zip = dist_dir / f"ln_studio_skill-{version_str}.zip"
    print(f"Packaging {target_zip.name} ...")
    with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        count = zip_directory(skill_dir, zf, "ln_studio_skill")
    _assert_clean_skill_zip(target_zip)
    print(f"  -> Added {count} files to {target_zip.name} ({target_zip.stat().st_size:,} bytes)")
    return target_zip


def package_vscode_assets(version_str: str, dist_dir: Path) -> Path:
    vscode_dir = REPO_ROOT / "export" / "vscode"
    target_zip = dist_dir / f"skill-ln-vscode-{version_str}.zip"
    print(f"Packaging {target_zip.name} ...")
    with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        count = zip_directory(vscode_dir, zf, "skill-ln-vscode")
    print(f"  -> Added {count} files to {target_zip.name} ({target_zip.stat().st_size:,} bytes)")
    return target_zip


def package_skill_ln_binary(
    version_str: str,
    dist_dir: Path,
    require_binary: bool = False,
) -> List[Path]:
    candidates = [
        Path("C:/Temp/skill_ln_target/release/skill-ln.exe"),
        REPO_ROOT / "rust" / "target" / "release" / "skill-ln.exe",
    ]
    target_bin = next((p for p in candidates if p.is_file()), None)
    if target_bin is None:
        if require_binary:
            checked = ", ".join(str(c) for c in candidates)
            raise FileNotFoundError(f"Release binary skill-ln.exe not found (--require-binary). Checked: {checked}")
        return []
    target_zip = dist_dir / f"skill-ln-{version_str}-x86_64-pc-windows-msvc.zip"
    print(f"Packaging {target_zip.name} ...")
    with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.write(target_bin, "skill-ln.exe")
    print(f"  -> Added skill-ln.exe to {target_zip.name} ({target_zip.stat().st_size:,} bytes)")
    standalone_exe = dist_dir / "skill-ln.exe"
    shutil.copy2(target_bin, standalone_exe)
    print(f"  -> Copied standalone {standalone_exe.name} ({standalone_exe.stat().st_size:,} bytes)")
    return [target_zip, standalone_exe]


def main():
    parser = argparse.ArgumentParser(description="Package Skill_LN release assets")
    parser.add_argument("--version", default="v2.0.0", help="Release version tag (e.g. v2.0.0)")
    parser.add_argument("--output-dir", default="dist", help="Output directory for archives")
    parser.add_argument(
        "--require-binary",
        action="store_true",
        help="Fail if release skill-ln.exe binary cannot be found",
    )
    args = parser.parse_args()

    version_str = args.version.strip()
    if not version_str.startswith("v"):
        version_str = f"v{version_str}"

    dist_dir = REPO_ROOT / args.output_dir
    dist_dir.mkdir(parents=True, exist_ok=True)

    print(f"==================================================")
    print(f"Building Skill_LN Release Packages for: {version_str}")
    print(f"Output Directory: {dist_dir}")
    print(f"==================================================")

    p1 = package_erp_ln_progguide(version_str, dist_dir)
    p2 = package_ln_studio_skill(version_str, dist_dir)
    p3 = package_vscode_assets(version_str, dist_dir)
    p4_list = package_skill_ln_binary(version_str, dist_dir, require_binary=args.require_binary)

    packages = [p for p in (p1, p2, p3, *p4_list) if p is not None]
    print(f"\n[SUCCESS] Successfully packaged {len(packages)} release assets in {dist_dir}:")
    for p in packages:
        print(f"  * {p.name} ({p.stat().st_size / (1024 * 1024):.2f} MB)")


if __name__ == "__main__":
    main()
