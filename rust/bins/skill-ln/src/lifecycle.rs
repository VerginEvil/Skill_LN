use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use ln_kb::{
    check_installed_skills_sync, default_global_kb_db, embedded_skills_sha256,
    extract_embedded_skills, read_kb_meta, resolve_kb_source_with, KbMeta, KbSource,
    SkillSyncReport,
};

use crate::commands::DynErr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentTarget {
    Antigravity,
    Claude,
    Cursor,
    Gemini,
    Standard,
}

impl AgentTarget {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "antigravity" | "agy" => Ok(Self::Antigravity),
            "claude" | "claude-code" => Ok(Self::Claude),
            "cursor" => Ok(Self::Cursor),
            "gemini" | "gemini-cli" => Ok(Self::Gemini),
            "standard" | "agents" => Ok(Self::Standard),
            other => Err(format!(
                "Unsupported agent '{other}'; expected one of: antigravity, claude, cursor, gemini, standard"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
            Self::Cursor => "cursor",
            Self::Gemini => "gemini",
            Self::Standard => "standard",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillInstallOutcome {
    pub agent: String,
    pub global: bool,
    pub target_dir: String,
    pub skills: Vec<String>,
    pub files_written: usize,
    pub files_unchanged: usize,
    pub legacy_migrated: bool,
    pub legacy_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KbSyncOutcome {
    pub source: String,
    pub out_path: String,
    pub sha256: String,
    pub sha256_verified: bool,
    pub bytes: u64,
    pub meta: KbMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpClientStatus {
    pub client: String,
    pub config_path: String,
    pub exists: bool,
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub binary_version: String,
    pub current_exe: String,
    pub on_path: bool,
    pub path_exe: Option<String>,
    pub kb_source: String,
    pub kb_path: Option<String>,
    pub kb_meta: Option<KbMeta>,
    pub kb_version_matches: Option<bool>,
    pub embedded_skills_sha256: String,
    pub mcp_clients: Vec<McpClientStatus>,
    pub skill_locations: Vec<SkillSyncReport>,
    pub warnings: Vec<String>,
}

fn resolve_home(home_override: Option<&Path>) -> Result<PathBuf, DynErr> {
    home_override
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .ok_or_else(|| "Unable to determine user home directory".into())
}

pub fn resolve_agent_skills_dir(
    agent: AgentTarget,
    global: bool,
    target_dir_override: Option<&Path>,
    home_override: Option<&Path>,
    cwd_override: Option<&Path>,
) -> Result<PathBuf, DynErr> {
    if let Some(p) = target_dir_override {
        return Ok(p.to_path_buf());
    }
    if global {
        let home = resolve_home(home_override)?;
        Ok(match agent {
            AgentTarget::Antigravity => home.join(".gemini").join("config").join("skills"),
            AgentTarget::Claude => home.join(".claude").join("skills"),
            AgentTarget::Cursor => home.join(".cursor").join("skills"),
            AgentTarget::Gemini => home.join(".gemini").join("skills"),
            AgentTarget::Standard => home.join(".agents").join("skills"),
        })
    } else {
        let cwd = match cwd_override {
            Some(p) => p.to_path_buf(),
            None => std::env::current_dir()?,
        };
        Ok(match agent {
            AgentTarget::Antigravity | AgentTarget::Standard => cwd.join(".agents").join("skills"),
            AgentTarget::Claude => cwd.join(".claude").join("skills"),
            AgentTarget::Cursor => cwd.join(".cursor").join("skills"),
            AgentTarget::Gemini => cwd.join(".gemini").join("skills"),
        })
    }
}

#[allow(clippy::only_used_in_recursion)]
fn clear_readonly_recursive(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    clear_readonly_recursive(&entry.path());
                }
            }
        }
    }
}

fn remove_dir_force(path: &Path) -> Result<(), DynErr> {
    clear_readonly_recursive(path);
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn install_skills(
    agent: AgentTarget,
    global: bool,
    target_dir_override: Option<&Path>,
    keep_legacy: bool,
    home_override: Option<&Path>,
    cwd_override: Option<&Path>,
) -> Result<SkillInstallOutcome, DynErr> {
    let dest = resolve_agent_skills_dir(
        agent,
        global,
        target_dir_override,
        home_override,
        cwd_override,
    )?;

    let report = extract_embedded_skills(&dest, None).map_err(std::io::Error::other)?;

    let legacy_dir = dest.join("ln_studio_skill");
    let mut legacy_migrated = false;
    let mut legacy_warning = None;
    if legacy_dir.exists() {
        if keep_legacy {
            legacy_warning = Some(format!(
                "Legacy skill directory '{}' still exists and may collide with 'ln-studio' triggers.",
                legacy_dir.display()
            ));
        } else {
            remove_dir_force(&legacy_dir)?;
            legacy_migrated = true;
        }
    }

    Ok(SkillInstallOutcome {
        agent: agent.as_str().to_string(),
        global,
        target_dir: report.target_dir,
        skills: report.skills,
        files_written: report.files_written,
        files_unchanged: report.files_unchanged,
        legacy_migrated,
        legacy_warning,
    })
}

pub fn compute_file_sha256(path: &Path) -> Result<String, DynErr> {
    let bytes = fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn parse_sha256_from_sums(sums_text: &str, target_filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let clean_name = file_part.trim_start_matches('*');
        let base_name = Path::new(clean_name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(clean_name);
        if base_name.eq_ignore_ascii_case(target_filename)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn verify_and_install_kb_file(
    staged_file: &Path,
    dest_file: &Path,
    expected_sha256: Option<&str>,
) -> Result<(String, bool, u64, KbMeta), DynErr> {
    let actual_sha = compute_file_sha256(staged_file)?;
    let sha256_verified = if let Some(exp) = expected_sha256 {
        let exp_norm = exp.trim().to_ascii_lowercase();
        if actual_sha != exp_norm {
            return Err(format!(
                "SHA256 checksum mismatch for KB bundle: expected {exp_norm}, got {actual_sha}"
            )
            .into());
        }
        true
    } else {
        false
    };

    let meta = read_kb_meta(staged_file).map_err(std::io::Error::other)?;
    if let Some(parent) = dest_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_dest = dest_file.with_extension("db.staging");
    fs::copy(staged_file, &tmp_dest)?;
    if dest_file.exists() {
        fs::remove_file(dest_file)?;
    }
    fs::rename(&tmp_dest, dest_file)?;
    let bytes = fs::metadata(dest_file)?.len();
    Ok((actual_sha, sha256_verified, bytes, meta))
}

pub async fn sync_kb(
    from_file: Option<&Path>,
    url: Option<&str>,
    expected_sha256: Option<&str>,
    version_tag: Option<&str>,
    out_override: Option<&Path>,
    home_override: Option<&Path>,
) -> Result<KbSyncOutcome, DynErr> {
    let dest = match out_override {
        Some(p) => p.to_path_buf(),
        None => default_global_kb_db(home_override)
            .ok_or_else(|| "Unable to determine ~/.ln_studio/kb/ln-kb.db path".to_string())?,
    };

    if let Some(src_file) = from_file {
        if !src_file.is_file() {
            return Err(format!("Source KB file not found: {}", src_file.display()).into());
        }
        let (sha256, sha256_verified, bytes, meta) =
            verify_and_install_kb_file(src_file, &dest, expected_sha256)?;
        return Ok(KbSyncOutcome {
            source: src_file.to_string_lossy().to_string(),
            out_path: dest.to_string_lossy().to_string(),
            sha256,
            sha256_verified,
            bytes,
            meta,
        });
    }

    let base_url = match (url, version_tag) {
        (Some(u), _) => u.to_string(),
        (None, Some(tag)) => {
            let norm = if tag.starts_with('v') {
                tag.to_string()
            } else {
                format!("v{tag}")
            };
            format!("https://github.com/VerginEvil/Skill_LN/releases/download/{norm}/ln-kb.db")
        }
        (None, None) => {
            "https://github.com/VerginEvil/Skill_LN/releases/latest/download/ln-kb.db".to_string()
        }
    };

    let client = reqwest::Client::builder()
        .user_agent(format!("skill-ln/{}", env!("CARGO_PKG_VERSION")))
        .build()?;

    // Resolve SHA256 from SHA256SUMS.txt beside the release asset unless --sha256 was explicitly provided
    let resolved_sha = if let Some(s) = expected_sha256 {
        Some(s.to_string())
    } else if let Some(pos) = base_url.rfind('/') {
        let sums_url = format!("{}/SHA256SUMS.txt", &base_url[..pos]);
        let sums_resp = client.get(&sums_url).send().await?;
        if !sums_resp.status().is_success() {
            return Err(format!(
                "Failed to fetch SHA256SUMS.txt from '{}' (HTTP {}); pass --sha256 or use --from-file for offline install.",
                sums_url,
                sums_resp.status()
            )
            .into());
        }
        let sums_text = sums_resp.text().await?;
        let filename = base_url.rsplit('/').next().unwrap_or("ln-kb.db");
        let parsed = parse_sha256_from_sums(&sums_text, filename).ok_or_else(|| {
            format!("Entry for '{filename}' not found in SHA256SUMS.txt at {sums_url}")
        })?;
        Some(parsed)
    } else {
        None
    };

    let resp = client.get(&base_url).send().await?;
    if !resp.status().is_success() {
        return Err(format!(
            "Failed to download KB bundle from '{}' (HTTP {}). For offline/air-gapped machines, download ln-kb.db manually and run `skill-ln kb-sync --from-file <path>`.",
            base_url,
            resp.status()
        )
        .into());
    }
    let payload = resp.bytes().await?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let staged = dest.with_extension("db.download");
    fs::write(&staged, &payload)?;

    let res = verify_and_install_kb_file(&staged, &dest, resolved_sha.as_deref());
    let _ = fs::remove_file(&staged);
    let (sha256, sha256_verified, bytes, meta) = res?;

    Ok(KbSyncOutcome {
        source: base_url,
        out_path: dest.to_string_lossy().to_string(),
        sha256,
        sha256_verified,
        bytes,
        meta,
    })
}

pub fn resolve_mcp_config_path(
    client: &str,
    global: bool,
    config_path_override: Option<&Path>,
    home_override: Option<&Path>,
    cwd_override: Option<&Path>,
) -> Result<PathBuf, DynErr> {
    if let Some(p) = config_path_override {
        return Ok(p.to_path_buf());
    }
    let home = resolve_home(home_override)?;
    let cwd = match cwd_override {
        Some(p) => p.to_path_buf(),
        None => std::env::current_dir()?,
    };
    Ok(match client.trim().to_ascii_lowercase().as_str() {
        "claude" => {
            if cfg!(target_os = "windows") {
                home.join("AppData")
                    .join("Roaming")
                    .join("Claude")
                    .join("claude_desktop_config.json")
            } else if cfg!(target_os = "macos") {
                home.join("Library")
                    .join("Application Support")
                    .join("Claude")
                    .join("claude_desktop_config.json")
            } else {
                home.join(".config")
                    .join("Claude")
                    .join("claude_desktop_config.json")
            }
        }
        "cursor" => {
            if global {
                home.join(".cursor").join("mcp.json")
            } else {
                cwd.join(".cursor").join("mcp.json")
            }
        }
        "antigravity" => home.join(".gemini").join("antigravity").join("mcp_config.json"),
        "gemini" => {
            if global {
                home.join(".gemini").join("settings.json")
            } else {
                cwd.join(".gemini").join("settings.json")
            }
        }
        _ => cwd.join("mcp_config.json"),
    })
}

pub fn merge_mcp_config_file(cfg_path: &Path, server_name: &str, entry: Value) -> Result<Value, DynErr> {
    let mut root_obj: Map<String, Value> = if cfg_path.is_file() {
        let raw = fs::read_to_string(cfg_path)?;
        if raw.trim().is_empty() {
            Map::new()
        } else {
            serde_json::from_str::<Value>(&raw)?
                .as_object()
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "Existing MCP config '{}' is not a JSON object",
                        cfg_path.display()
                    )
                })?
        }
    } else {
        Map::new()
    };

    let servers_val = root_obj
        .entry("mcpServers".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let servers_obj = servers_val.as_object_mut().ok_or_else(|| {
        format!(
            "Existing 'mcpServers' in '{}' is not a JSON object",
            cfg_path.display()
        )
    })?;
    servers_obj.insert(server_name.to_string(), entry);

    let merged = Value::Object(root_obj);
    if let Some(parent) = cfg_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(cfg_path, serde_json::to_string_pretty(&merged)? + "\n")?;
    Ok(merged)
}

fn find_on_path(bin_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin_name);
        if cand.is_file() {
            return Some(cand);
        }
        #[cfg(windows)]
        {
            let cand_exe = dir.join(format!("{bin_name}.exe"));
            if cand_exe.is_file() {
                return Some(cand_exe);
            }
        }
    }
    None
}

fn mcp_has_server(cfg_path: &Path, server_name: &str) -> bool {
    let Ok(raw) = fs::read_to_string(cfg_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    val.get("mcpServers")
        .and_then(|m| m.get(server_name))
        .is_some()
}

pub fn collect_doctor_report(
    cli_kb_path: Option<&Path>,
    home_override: Option<&Path>,
    cwd_override: Option<&Path>,
) -> DoctorReport {
    let binary_version = env!("CARGO_PKG_VERSION").to_string();
    let current_exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let path_exe = find_on_path("skill-ln").map(|p| p.to_string_lossy().to_string());
    let on_path = path_exe.is_some();

    let cwd_owned = cwd_override.map(PathBuf::from).or_else(|| std::env::current_dir().ok());
    let exe_owned = std::env::current_exe().ok();
    let env_kb = std::env::var("SKILL_LN_KB_PATH").ok();
    let kb_resolved = resolve_kb_source_with(
        cli_kb_path,
        env_kb.as_deref(),
        cwd_owned.as_deref(),
        exe_owned.as_deref(),
        home_override,
    );

    let mut warnings = Vec::new();
    if !on_path {
        warnings.push("skill-ln is not currently on PATH.".to_string());
    }

    let (kb_source, kb_path, kb_meta, kb_version_matches) = match kb_resolved {
        KbSource::Directory(dir) => (
            "directory".to_string(),
            Some(dir.to_string_lossy().to_string()),
            None,
            None,
        ),
        KbSource::Sqlite(db) => {
            let meta = read_kb_meta(&db).ok();
            let matches = meta.as_ref().map(|m| m.version == binary_version);
            if matches == Some(false) {
                if let Some(ref m) = meta {
                    warnings.push(format!(
                        "KB version '{}' differs from binary version '{}'; run `skill-ln kb-sync`.",
                        m.version, binary_version
                    ));
                }
            }
            (
                "sqlite".to_string(),
                Some(db.to_string_lossy().to_string()),
                meta,
                matches,
            )
        }
        KbSource::Missing => {
            warnings.push(
                "No KB found. Run `skill-ln kb-sync` (or `skill-ln kb-sync --from-file <path>`)."
                    .to_string(),
            );
            ("missing".to_string(), None, None, None)
        }
    };

    let mut mcp_clients = Vec::new();
    for (client, global) in [
        ("antigravity", true),
        ("claude", true),
        ("cursor", true),
        ("cursor", false),
        ("gemini", true),
    ] {
        if let Ok(p) = resolve_mcp_config_path(
            client,
            global,
            None,
            home_override,
            cwd_owned.as_deref(),
        ) {
            let label = if client == "cursor" && !global {
                "cursor (local)"
            } else {
                client
            };
            let exists = p.is_file();
            let configured = exists && mcp_has_server(&p, "infor-ln-studio");
            mcp_clients.push(McpClientStatus {
                client: label.to_string(),
                config_path: p.to_string_lossy().to_string(),
                exists,
                configured,
            });
        }
    }

    let mut skill_locations = Vec::new();
    let mut seen_dirs = std::collections::BTreeSet::new();
    for (agent, global) in [
        (AgentTarget::Antigravity, true),
        (AgentTarget::Claude, true),
        (AgentTarget::Cursor, true),
        (AgentTarget::Gemini, true),
        (AgentTarget::Standard, false),
    ] {
        if let Ok(dir) = resolve_agent_skills_dir(
            agent,
            global,
            None,
            home_override,
            cwd_owned.as_deref(),
        ) {
            let key = dir.to_string_lossy().to_string();
            if !seen_dirs.insert(key) {
                continue;
            }
            let report = check_installed_skills_sync(&dir);
            if report.has_legacy_ln_studio_skill {
                warnings.push(format!(
                    "Legacy 'ln_studio_skill' detected in '{}'; run `skill-ln skill-install --agent {} {}` to migrate.",
                    dir.display(),
                    agent.as_str(),
                    if global { "--global" } else { "" }
                ));
            } else if report.installed && !report.in_sync {
                warnings.push(format!(
                    "Skills in '{}' are out of sync with embedded binary (missing={}, drifted={}).",
                    dir.display(),
                    report.missing_files.len(),
                    report.drifted_files.len()
                ));
            }
            if report.installed || report.has_legacy_ln_studio_skill {
                skill_locations.push(report);
            }
        }
    }

    let _ = json!({});

    DoctorReport {
        binary_version,
        current_exe,
        on_path,
        path_exe,
        kb_source,
        kb_path,
        kb_meta,
        kb_version_matches,
        embedded_skills_sha256: embedded_skills_sha256(),
        mcp_clients,
        skill_locations,
        warnings,
    }
}
