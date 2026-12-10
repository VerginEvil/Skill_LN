#!/usr/bin/env python3
"""
scripts/package_release.py
Automated packaging script for Skill_LN release assets.
Generates hermetic ZIP archives for:
  1. erp-ln-progguide (Knowledge base & standalone 4GL audit engine)
  2. ln-studio (Headless JCA automation, generators, SCM & MCP server)
  3. skill-ln-vscode (TextMate grammar, completions, snippets)

Usage:
  python scripts/package_release.py [--version v1.0.0] [--output-dir dist]
"""

import os
import sys
import shutil
import tarfile
import hashlib
import zipfile
import argparse
import platform
import subprocess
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


def package_ln_studio(version_str: str, dist_dir: Path) -> Path:
    skill_dir = REPO_ROOT / SKILLS_ROOT_REL / "ln-studio"
    target_zip = dist_dir / f"ln-studio-{version_str}.zip"
    print(f"Packaging {target_zip.name} ...")
    with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        count = zip_directory(skill_dir, zf, "ln-studio")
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


def _detect_target_triple() -> str:
    sys_name = platform.system().lower()
    mach = platform.machine().lower()
    if sys_name == "windows":
        return "x86_64-pc-windows-msvc"
    if sys_name == "linux":
        return "x86_64-unknown-linux-gnu"
    if sys_name == "darwin":
        return "aarch64-apple-darwin" if mach in ("arm64", "aarch64") else "x86_64-apple-darwin"
    return f"{mach}-{sys_name}"


def _locate_release_binary() -> Optional[Path]:
    bin_name = "skill-ln.exe" if os.name == "nt" else "skill-ln"
    candidates: List[Path] = []
    env_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if env_target:
        candidates.append(Path(env_target) / "release" / bin_name)
    candidates.append(REPO_ROOT / "rust" / "target" / "release" / bin_name)
    candidates.append(REPO_ROOT / "rust" / "target" / "debug" / bin_name)
    return next((p for p in candidates if p.is_file()), None)


def package_skill_ln_binary(
    version_str: str,
    dist_dir: Path,
    require_binary: bool = False,
    target_triple: Optional[str] = None,
) -> List[Path]:
    target_bin = _locate_release_binary()
    if target_bin is None:
        if require_binary:
            raise FileNotFoundError(
                "Release binary skill-ln not found (--require-binary). Build via `cargo build --release --bin skill-ln`."
            )
        return []

    triple = target_triple or _detect_target_triple()
    assets: List[Path] = []
    if triple.endswith("windows-msvc") or target_bin.name.endswith(".exe"):
        target_zip = dist_dir / f"skill-ln-{version_str}-{triple}.zip"
        print(f"Packaging {target_zip.name} ...")
        with zipfile.ZipFile(target_zip, "w", zipfile.ZIP_DEFLATED) as zf:
            zf.write(target_bin, "skill-ln.exe")
        print(f"  -> Added skill-ln.exe to {target_zip.name} ({target_zip.stat().st_size:,} bytes)")
        standalone_exe = dist_dir / "skill-ln.exe"
        shutil.copy2(target_bin, standalone_exe)
        print(f"  -> Copied standalone {standalone_exe.name} ({standalone_exe.stat().st_size:,} bytes)")
        assets.extend([target_zip, standalone_exe])
    else:
        target_tgz = dist_dir / f"skill-ln-{version_str}-{triple}.tar.gz"
        print(f"Packaging {target_tgz.name} ...")
        with tarfile.open(target_tgz, "w:gz") as tf:
            tf.add(target_bin, arcname="skill-ln")
        print(f"  -> Added skill-ln to {target_tgz.name} ({target_tgz.stat().st_size:,} bytes)")
        assets.append(target_tgz)
    return assets


def package_kb_db(dist_dir: Path, require_binary: bool = False) -> Optional[Path]:
    knowledge_dir = REPO_ROOT / "knowledge"
    if not knowledge_dir.is_dir():
        return None
    bin_path = _locate_release_binary()
    if bin_path is None:
        if require_binary:
            raise FileNotFoundError("Cannot build ln-kb.db without compiled skill-ln binary.")
        return None
    out_db = dist_dir / "ln-kb.db"
    print(f"Building {out_db.name} from {knowledge_dir} ...")
    proc = subprocess.run(
        [str(bin_path), "kb-build", "--source", str(knowledge_dir), "--out", str(out_db)],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"skill-ln kb-build failed (rc={proc.returncode}): {proc.stderr}\n{proc.stdout}")
    print(f"  -> Built {out_db.name} ({out_db.stat().st_size:,} bytes)")
    return out_db


def write_sha256sums(assets: List[Path], dist_dir: Path) -> Path:
    sums_path = dist_dir / "SHA256SUMS.txt"
    lines: List[str] = []
    for asset in sorted(assets, key=lambda p: p.name):
        if not asset.is_file() or asset.name == "SHA256SUMS.txt":
            continue
        h = hashlib.sha256()
        with asset.open("rb") as fh:
            for chunk in iter(lambda: fh.read(65536), b""):
                h.update(chunk)
        lines.append(f"{h.hexdigest()}  {asset.name}")
    sums_path.write_text("\n".join(lines) + ("\n" if lines else ""), encoding="utf-8")
    print(f"  -> Generated {sums_path.name} ({len(lines)} entries)")
    return sums_path


def main():
    parser = argparse.ArgumentParser(description="Package Skill_LN release assets")
    parser.add_argument("--version", default="v3.0.0", help="Release version tag (e.g. v3.0.0)")
    parser.add_argument("--output-dir", default="dist", help="Output directory for archives")
    parser.add_argument("--target", default=None, help="Optional target triple override")
    parser.add_argument("--skip-kb", action="store_true", help="Skip building ln-kb.db")
    parser.add_argument(
        "--require-binary",
        action="store_true",
        help="Fail if release skill-ln binary cannot be found",
    )
    args = parser.parse_args()

    version_str = args.version.strip()
    if not version_str.startswith("v"):
        version_str = f"v{version_str}"

    dist_dir = REPO_ROOT / args.output_dir if not Path(args.output_dir).is_absolute() else Path(args.output_dir)
    dist_dir.mkdir(parents=True, exist_ok=True)

    print("==================================================")
    print(f"Building Skill_LN Release Packages for: {version_str}")
    print(f"Output Directory: {dist_dir}")
    print("==================================================")

    p1 = package_erp_ln_progguide(version_str, dist_dir)
    p2 = package_ln_studio(version_str, dist_dir)
    p3 = package_vscode_assets(version_str, dist_dir)
    p4_list = package_skill_ln_binary(
        version_str,
        dist_dir,
        require_binary=args.require_binary,
        target_triple=args.target,
    )
    p_kb = None if args.skip_kb else package_kb_db(dist_dir, require_binary=args.require_binary)

    packages = [p for p in (p1, p2, p3, p_kb, *p4_list) if p is not None]
    sums_file = write_sha256sums(packages, dist_dir)
    packages.append(sums_file)

    print(f"\n[SUCCESS] Successfully packaged {len(packages)} release assets in {dist_dir}:")
    for p in packages:
        print(f"  * {p.name} ({p.stat().st_size / (1024 * 1024):.2f} MB)")


if __name__ == "__main__":
    main()
