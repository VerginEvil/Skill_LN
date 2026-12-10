use std::fs;
use serde_json::json;
use tempfile::tempdir;

use ln_kb::sqlite_kb::build_kb_db;
use skill_ln::lifecycle::{
    collect_doctor_report, compute_file_sha256, install_skills, merge_mcp_config_file, sync_kb,
    AgentTarget,
};

#[test]
fn test_skill_install_and_legacy_migration() {
    let td = tempdir().unwrap();
    let home = td.path().join("home");
    let target = home.join(".gemini").join("config").join("skills");
    let legacy = target.join("ln_studio_skill");
    fs::create_dir_all(&legacy).unwrap();
    let legacy_file = legacy.join("SKILL.md");
    fs::write(&legacy_file, "old skill").unwrap();
    let mut perms = fs::metadata(&legacy_file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&legacy_file, perms).unwrap();

    // keep_legacy=true warns and preserves legacy dir
    let out_keep = install_skills(
        AgentTarget::Antigravity,
        true,
        None,
        true,
        Some(&home),
        None,
    )
    .unwrap();
    assert!(!out_keep.legacy_migrated);
    assert!(out_keep.legacy_warning.is_some());
    assert!(legacy.exists());
    assert!(target.join("ln-studio").join("SKILL.md").is_file());
    assert!(target.join("erp-ln-progguide").join("SKILL.md").is_file());

    // Default keep_legacy=false migrates and deletes legacy dir even if read-only
    let out_clean = install_skills(
        AgentTarget::Antigravity,
        true,
        None,
        false,
        Some(&home),
        None,
    )
    .unwrap();
    assert!(out_clean.legacy_migrated);
    assert!(out_clean.legacy_warning.is_none());
    assert!(!legacy.exists());
}

#[tokio::test]
async fn test_kb_sync_from_file_and_sha256_verification() {
    let td = tempdir().unwrap();
    let know = td.path().join("knowledge");
    let pg = know.join("progguide").join("references").join("guide");
    fs::create_dir_all(&pg).unwrap();
    fs::write(pg.join("sample.md"), "# Sample\nHello KB\n").unwrap();

    let src_db = td.path().join("ln-kb.db");
    build_kb_db(&know, &src_db, "3.0.0").unwrap();
    let sha = compute_file_sha256(&src_db).unwrap();

    let home = td.path().join("home");

    // Wrong SHA256 must fail
    let bad = sync_kb(
        Some(&src_db),
        None,
        Some("0000000000000000000000000000000000000000000000000000000000000000"),
        None,
        None,
        Some(&home),
    )
    .await;
    assert!(bad.is_err());

    // Valid SHA256 installs to ~/.ln_studio/kb/ln-kb.db
    let ok = sync_kb(
        Some(&src_db),
        None,
        Some(&sha),
        None,
        None,
        Some(&home),
    )
    .await
    .unwrap();
    assert!(ok.sha256_verified);
    assert_eq!(ok.meta.doc_count, 1);
    assert!(home.join(".ln_studio").join("kb").join("ln-kb.db").is_file());
}

#[test]
fn test_mcp_setup_safe_json_merge_preserves_existing_keys() {
    let td = tempdir().unwrap();
    let cfg_path = td.path().join("claude_desktop_config.json");
    fs::write(
        &cfg_path,
        serde_json::to_string_pretty(&json!({
            "theme": "dark",
            "mcpServers": {
                "other-server": {
                    "command": "npx",
                    "args": ["other"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let merged = merge_mcp_config_file(
        &cfg_path,
        "infor-ln-studio",
        json!({"command": "skill-ln", "args": ["mcp-stdio"]}),
    )
    .unwrap();

    assert_eq!(merged["theme"], "dark");
    assert_eq!(merged["mcpServers"]["other-server"]["command"], "npx");
    assert_eq!(merged["mcpServers"]["infor-ln-studio"]["command"], "skill-ln");
}

#[tokio::test]
async fn test_doctor_reports_kb_skills_and_mcp() {
    let td = tempdir().unwrap();
    let home = td.path().join("home");
    let cwd = td.path().join("empty_cwd");
    fs::create_dir_all(&cwd).unwrap();

    let know = td.path().join("knowledge");
    let pg = know.join("progguide").join("references").join("guide");
    fs::create_dir_all(&pg).unwrap();
    fs::write(pg.join("doc.md"), "# Doc\nBody\n").unwrap();
    let src_db = td.path().join("ln-kb.db");
    build_kb_db(&know, &src_db, env!("CARGO_PKG_VERSION")).unwrap();

    sync_kb(Some(&src_db), None, None, None, None, Some(&home))
        .await
        .unwrap();
    install_skills(AgentTarget::Antigravity, true, None, false, Some(&home), None).unwrap();

    let report = collect_doctor_report(Some(&src_db), Some(&home), Some(&cwd));
    assert_eq!(report.kb_source, "sqlite");
    assert_eq!(report.kb_version_matches, Some(true));
    assert_eq!(report.skill_locations.len(), 1);
    assert!(report.skill_locations[0].in_sync);
}
