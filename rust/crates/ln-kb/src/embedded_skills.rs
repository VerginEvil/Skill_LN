use std::fs;
use std::path::Path;

use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(RustEmbed)]
#[folder = "../../../.agents/skills"]
struct EmbeddedSkillsAssets;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtractReport {
    pub target_dir: String,
    pub skills: Vec<String>,
    pub files_written: usize,
    pub files_unchanged: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillSyncReport {
    pub target_dir: String,
    pub installed: bool,
    pub in_sync: bool,
    pub missing_files: Vec<String>,
    pub drifted_files: Vec<String>,
    pub has_legacy_ln_studio_skill: bool,
}

pub fn list_embedded_files() -> Vec<String> {
    let mut paths: Vec<String> = EmbeddedSkillsAssets::iter()
        .map(|p| p.replace('\\', "/"))
        .collect();
    paths.sort();
    paths
}

pub fn get_embedded_file(path: &str) -> Option<Vec<u8>> {
    let norm = path.replace('\\', "/");
    EmbeddedSkillsAssets::get(&norm).map(|f| f.data.into_owned())
}

pub fn embedded_skills_sha256() -> String {
    let mut hasher = Sha256::new();
    for rel in list_embedded_files() {
        if let Some(bytes) = get_embedded_file(&rel) {
            hasher.update(rel.as_bytes());
            hasher.update(b"\0");
            hasher.update(&bytes);
            hasher.update(b"\n");
        }
    }
    format!("{:x}", hasher.finalize())
}

pub fn extract_embedded_skills(
    target_dir: &Path,
    skills_filter: Option<&[&str]>,
) -> Result<ExtractReport, String> {
    fs::create_dir_all(target_dir)
        .map_err(|e| format!("Failed to create target directory {}: {e}", target_dir.display()))?;

    let mut files_written = 0usize;
    let mut files_unchanged = 0usize;
    let mut total_bytes = 0u64;
    let mut seen_skills = std::collections::BTreeSet::new();

    for rel in list_embedded_files() {
        let Some(skill_name) = rel.split('/').next() else {
            continue;
        };
        if let Some(filter) = skills_filter {
            if !filter.contains(&skill_name) {
                continue;
            }
        }
        seen_skills.insert(skill_name.to_string());

        let Some(bytes) = get_embedded_file(&rel) else {
            continue;
        };
        total_bytes += bytes.len() as u64;

        let dest_path = target_dir.join(&rel);
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir {}: {e}", parent.display()))?;
        }

        let needs_write = match fs::read(&dest_path) {
            Ok(existing) => existing != bytes,
            Err(_) => true,
        };

        if needs_write {
            fs::write(&dest_path, &bytes)
                .map_err(|e| format!("Failed to write {}: {e}", dest_path.display()))?;
            files_written += 1;
        } else {
            files_unchanged += 1;
        }
    }

    Ok(ExtractReport {
        target_dir: target_dir.to_string_lossy().to_string(),
        skills: seen_skills.into_iter().collect(),
        files_written,
        files_unchanged,
        total_bytes,
    })
}

pub fn check_installed_skills_sync(target_dir: &Path) -> SkillSyncReport {
    let has_legacy = target_dir.join("ln_studio_skill").exists();
    if !target_dir.exists() {
        return SkillSyncReport {
            target_dir: target_dir.to_string_lossy().to_string(),
            installed: false,
            in_sync: false,
            missing_files: Vec::new(),
            drifted_files: Vec::new(),
            has_legacy_ln_studio_skill: has_legacy,
        };
    }

    let mut missing_files = Vec::new();
    let mut drifted_files = Vec::new();
    let mut any_skill_dir_exists = false;

    for rel in list_embedded_files() {
        if let Some(sk) = rel.split('/').next() {
            if target_dir.join(sk).is_dir() {
                any_skill_dir_exists = true;
            }
        }
        let dest_path = target_dir.join(&rel);
        match fs::read(&dest_path) {
            Ok(existing) => {
                if let Some(expected) = get_embedded_file(&rel) {
                    if existing != expected {
                        drifted_files.push(rel);
                    }
                }
            }
            Err(_) => missing_files.push(rel),
        }
    }

    let installed = any_skill_dir_exists;
    let in_sync = installed && missing_files.is_empty() && drifted_files.is_empty() && !has_legacy;

    SkillSyncReport {
        target_dir: target_dir.to_string_lossy().to_string(),
        installed,
        in_sync,
        missing_files,
        drifted_files,
        has_legacy_ln_studio_skill: has_legacy,
    }
}
