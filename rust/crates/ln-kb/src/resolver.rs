use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KbSource {
    Directory(PathBuf),
    Sqlite(PathBuf),
    Missing,
}

pub fn default_global_kb_db(home_override: Option<&Path>) -> Option<PathBuf> {
    let home = home_override.map(PathBuf::from).or_else(dirs::home_dir)?;
    Some(home.join(".ln_studio").join("kb").join("ln-kb.db"))
}

fn is_valid_knowledge_dir(dir: &Path) -> bool {
    dir.is_dir() && (dir.join("progguide").is_dir() || dir.join("studio").is_dir())
}

fn classify_explicit_path(p: &Path) -> Option<KbSource> {
    if p.is_file() {
        Some(KbSource::Sqlite(p.to_path_buf()))
    } else if p.is_dir() {
        Some(KbSource::Directory(p.to_path_buf()))
    } else {
        None
    }
}

pub fn resolve_kb_source_with(
    cli_kb_path: Option<&Path>,
    env_kb_path: Option<&str>,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> KbSource {
    // 1. CLI flag --kb-path
    if let Some(p) = cli_kb_path {
        if let Some(src) = classify_explicit_path(p) {
            return src;
        }
    }

    // 2. Environment variable SKILL_LN_KB_PATH
    if let Some(env_val) = env_kb_path.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(src) = classify_explicit_path(Path::new(env_val)) {
            return src;
        }
    }

    // 3. Local repo ./knowledge (Dev mode ancestor scan)
    for base in [cwd, exe.and_then(|p| p.parent())].into_iter().flatten() {
        for ancestor in base.ancestors().take(5) {
            let candidate = ancestor.join("knowledge");
            if is_valid_knowledge_dir(&candidate) {
                return KbSource::Directory(candidate.canonicalize().unwrap_or(candidate));
            }
        }
    }

    // Compile-time cargo workspace fallback when running cargo test/dev binary without explicit home override
    if home_override.is_none() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(repo_root) = manifest_dir.parent().and_then(|p| p.parent()) {
            let candidate = repo_root.join("knowledge");
            if is_valid_knowledge_dir(&candidate) {
                return KbSource::Directory(candidate.canonicalize().unwrap_or(candidate));
            }
        }
    }

    // 4. Global cache ~/.ln_studio/kb/ln-kb.db (Installed mode)
    if let Some(db_path) = default_global_kb_db(home_override) {
        if db_path.is_file() {
            return KbSource::Sqlite(db_path);
        }
    }

    KbSource::Missing
}

pub fn resolve_kb_source(cli_kb_path: Option<&Path>) -> KbSource {
    let env_val = std::env::var("SKILL_LN_KB_PATH").ok();
    resolve_kb_source_with(
        cli_kb_path,
        env_val.as_deref(),
        std::env::current_dir().ok().as_deref(),
        std::env::current_exe().ok().as_deref(),
        None,
    )
}
