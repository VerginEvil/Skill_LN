use ln_kb::embedded_skills::{
    check_installed_skills_sync, embedded_skills_sha256, extract_embedded_skills,
    list_embedded_files,
};
use tempfile::tempdir;

#[test]
fn test_embedded_skills_extract_and_sync_check() {
    let files = list_embedded_files();
    assert!(
        files.iter().any(|f| f == "erp-ln-progguide/SKILL.md"),
        "Embedded assets must include erp-ln-progguide/SKILL.md"
    );
    assert!(
        files.iter().any(|f| f == "ln-studio/SKILL.md"),
        "Embedded assets must include ln-studio/SKILL.md"
    );
    assert!(
        files.len() <= 40,
        "Embedded skills must stay lean (<=40 files, got {})",
        files.len()
    );
    assert_eq!(embedded_skills_sha256().len(), 64);

    let td = tempdir().unwrap();
    let dest = td.path().join("skills");
    let report = extract_embedded_skills(&dest, None).unwrap();
    assert_eq!(report.files_written, files.len());
    assert_eq!(report.files_unchanged, 0);
    assert!(report.total_bytes < 300 * 1024);

    // Re-extract is idempotent
    let report2 = extract_embedded_skills(&dest, None).unwrap();
    assert_eq!(report2.files_written, 0);
    assert_eq!(report2.files_unchanged, files.len());

    // Sync report is clean
    let sync = check_installed_skills_sync(&dest);
    assert!(sync.installed);
    assert!(sync.in_sync);
    assert!(sync.missing_files.is_empty());
    assert!(sync.drifted_files.is_empty());

    // Mutate one file -> detected as drifted
    std::fs::write(dest.join("ln-studio").join("SKILL.md"), "drifted").unwrap();
    let sync2 = check_installed_skills_sync(&dest);
    assert!(!sync2.in_sync);
    assert!(sync2.drifted_files.contains(&"ln-studio/SKILL.md".to_string()));
}
