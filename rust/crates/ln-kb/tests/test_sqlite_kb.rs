use std::fs;
use std::path::Path;
use ln_kb::doc_search::DocSkillScope;
use ln_kb::resolver::{resolve_kb_source_with, KbSource};
use ln_kb::sqlite_kb::{build_kb_db, read_doc_from_db, read_kb_meta, search_kb_db};
use tempfile::tempdir;

fn make_mock_knowledge(root: &Path) {
    let pg = root.join("progguide").join("references").join("guide").join("progguide");
    fs::create_dir_all(pg.join("functions_seq")).unwrap();
    fs::write(
        pg.join("functions_seq").join("seqopen.md"),
        "# seq.open()\n\n`long seq.open(string file_name, string open_mode)`\n\nOpens a sequential file.\nLine 5 detail.\n",
    )
    .unwrap();

    let bp = root.join("progguide").join("references").join("sql");
    fs::create_dir_all(&bp).unwrap();
    fs::write(
        bp.join("query_extend.md"),
        "# Query Extensions\n\nUse `query.extend.where` with EXTEND_OVERWRITE carefully.\n",
    )
    .unwrap();

    let st = root.join("studio").join("references").join("studio_guide");
    fs::create_dir_all(&st).unwrap();
    fs::write(
        st.join("ch01_studio_overview.md"),
        "# Studio Overview\n\nHeadless connectivity and activity SCM overview.\n",
    )
    .unwrap();
}

#[test]
fn test_sqlite_kb_build_search_and_read() {
    let td = tempdir().unwrap();
    let know = td.path().join("knowledge");
    make_mock_knowledge(&know);
    let db_path = td.path().join("out").join("ln-kb.db");

    let stats = build_kb_db(&know, &db_path, "3.0.0").unwrap();
    assert_eq!(stats.doc_count, 3);
    assert_eq!(stats.progguide_count, 2);
    assert_eq!(stats.studio_count, 1);
    assert!(db_path.is_file());

    let meta = read_kb_meta(&db_path).unwrap();
    assert_eq!(meta.version, "3.0.0");
    assert_eq!(meta.schema_version, "1");
    assert_eq!(meta.doc_count, 3);
    assert_eq!(meta.content_sha256, stats.content_sha256);

    // Dotted identifier search in FTS5
    let (hits_seq, fmt_seq) =
        search_kb_db(&db_path, "seq.open", DocSkillScope::Progguide, None, None, 10).unwrap();
    assert_eq!(hits_seq.len(), 1);
    assert!(fmt_seq.contains("seq.open"));

    // Multi-term AND query
    let (hits_q, _) = search_kb_db(
        &db_path,
        "query.extend.where EXTEND_OVERWRITE",
        DocSkillScope::Progguide,
        Some("sql"),
        None,
        10,
    )
    .unwrap();
    assert_eq!(hits_q.len(), 1);

    // Studio scope filter
    let (hits_st, _) =
        search_kb_db(&db_path, "connectivity", DocSkillScope::Studio, None, None, 10).unwrap();
    assert_eq!(hits_st.len(), 1);
    assert_eq!(hits_st[0].title, "Studio Overview");

    // All scope prefixes skill name
    let (hits_all, _) =
        search_kb_db(&db_path, "overview", DocSkillScope::All, None, None, 10).unwrap();
    assert_eq!(hits_all.len(), 1);
    assert!(hits_all[0].rel_path.starts_with("ln-studio/"));

    // doc-read with line range
    let page = read_doc_from_db(
        &db_path,
        "erp-ln-progguide/references/guide/progguide/functions_seq/seqopen.md",
        Some(1),
        Some(3),
    )
    .unwrap();
    assert_eq!(page.title, "seq.open()");
    assert_eq!(page.start_line, 1);
    assert_eq!(page.end_line, 3);
    assert!(page.content.contains("seq.open"));

    // Short path lookup
    let short_page = read_doc_from_db(&db_path, "studio_guide/ch01_studio_overview.md", None, None).unwrap();
    assert_eq!(short_page.skill, "ln-studio");
}

#[test]
fn test_deterministic_kb_resolution_order() {
    let td = tempdir().unwrap();
    let fake_home = td.path().join("home");
    let global_db = fake_home.join(".ln_studio").join("kb").join("ln-kb.db");
    fs::create_dir_all(global_db.parent().unwrap()).unwrap();
    fs::write(&global_db, b"SQLite format 3\0").unwrap();

    let repo_dir = td.path().join("repo");
    let local_know = repo_dir.join("knowledge");
    fs::create_dir_all(local_know.join("progguide")).unwrap();

    let env_db = td.path().join("env.db");
    fs::write(&env_db, b"SQLite format 3\0").unwrap();

    let cli_db = td.path().join("cli.db");
    fs::write(&cli_db, b"SQLite format 3\0").unwrap();

    // 1. CLI wins over everything
    assert_eq!(
        resolve_kb_source_with(
            Some(&cli_db),
            Some(env_db.to_str().unwrap()),
            Some(&repo_dir),
            None,
            Some(&fake_home),
        ),
        KbSource::Sqlite(cli_db.clone())
    );

    // 2. ENV wins over ./knowledge and ~/.ln_studio/kb/ln-kb.db
    assert_eq!(
        resolve_kb_source_with(
            None,
            Some(env_db.to_str().unwrap()),
            Some(&repo_dir),
            None,
            Some(&fake_home),
        ),
        KbSource::Sqlite(env_db.clone())
    );

    // 3. ./knowledge wins over ~/.ln_studio/kb/ln-kb.db
    assert_eq!(
        resolve_kb_source_with(None, None, Some(&repo_dir), None, Some(&fake_home)),
        KbSource::Directory(local_know.canonicalize().unwrap())
    );

    // 4. Global cache wins when outside repo
    let outside = td.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    assert_eq!(
        resolve_kb_source_with(None, None, Some(&outside), None, Some(&fake_home)),
        KbSource::Sqlite(global_db)
    );

    // 5. Missing when none exist
    let empty_home = td.path().join("empty_home");
    assert_eq!(
        resolve_kb_source_with(None, None, Some(&outside), None, Some(&empty_home)),
        KbSource::Missing
    );
}
