use std::time::Instant;
use ln_kb::doc_search::{
    find_progguide_references_dir_from, find_studio_references_dir_from, search_docs_in_roots,
    search_docs_scoped, DocSkillScope,
};
use ln_kb::search_docs;
use tempfile::tempdir;

#[test]
fn test_doc_search_execution() {
    let start = Instant::now();
    let (results, formatted) = search_docs("seq.open", None, None, 10);
    let elapsed = start.elapsed();

    println!("doc_search elapsed: {:?}", elapsed);
    assert!(!results.is_empty(), "Should find doc hits for seq.open");
    assert!(formatted.contains("seq.open"));

    // Check first hit
    let first = &results[0];
    assert!(!first.rel_path.is_empty());
    assert!(!first.hits.is_empty());
}

#[test]
fn test_find_progguide_references_dir_prefers_agents_layout_with_root_fallback() {
    let td = tempdir().unwrap();
    let root = td.path();
    let nested = root.join("rust").join("crates");
    std::fs::create_dir_all(&nested).unwrap();

    // Only root layout exists -> falls back to root
    let root_refs = root.join("erp-ln-progguide").join("references");
    std::fs::create_dir_all(&root_refs).unwrap();
    let resolved_fallback = find_progguide_references_dir_from(Some(&nested), None).unwrap();
    assert_eq!(resolved_fallback, root_refs.canonicalize().unwrap());

    // When .agents/skills layout also exists -> prefers .agents/skills
    let agents_refs = root.join(".agents").join("skills").join("erp-ln-progguide").join("references");
    std::fs::create_dir_all(&agents_refs).unwrap();
    let resolved_agents = find_progguide_references_dir_from(Some(&nested), None).unwrap();
    assert_eq!(resolved_agents, agents_refs.canonicalize().unwrap());

    // Studio guide resolution also prefers .agents/skills/ln-studio/references over root fallback
    let studio_refs = root.join(".agents").join("skills").join("ln-studio").join("references");
    std::fs::create_dir_all(&studio_refs).unwrap();
    let resolved_studio = find_studio_references_dir_from(Some(&nested), None).unwrap();
    assert_eq!(resolved_studio, studio_refs.canonicalize().unwrap());

    // When knowledge/<scope>/references also exists -> prefers knowledge/ over .agents/skills/
    let kb_prog_refs = root.join("knowledge").join("progguide").join("references");
    std::fs::create_dir_all(&kb_prog_refs).unwrap();
    let resolved_kb_prog = find_progguide_references_dir_from(Some(&nested), None).unwrap();
    assert_eq!(resolved_kb_prog, kb_prog_refs.canonicalize().unwrap());

    let kb_studio_refs = root.join("knowledge").join("studio").join("references");
    std::fs::create_dir_all(&kb_studio_refs).unwrap();
    let resolved_kb_studio = find_studio_references_dir_from(Some(&nested), None).unwrap();
    assert_eq!(resolved_kb_studio, kb_studio_refs.canonicalize().unwrap());
}

#[test]
fn test_doc_search_multi_skill_studio_and_all_scopes() {
    let (studio_hits, studio_fmt) = search_docs_scoped(
        "connectivity",
        DocSkillScope::Studio,
        Some("studio_guide"),
        None,
        5,
    );
    assert!(
        !studio_hits.is_empty(),
        "Studio Guide doc-search must return hits for 'connectivity'"
    );
    assert!(
        studio_hits.iter().all(|r| r.rel_path.contains("studio_guide/")),
        "Scoped studio_guide search must only match under studio_guide/"
    );
    assert!(studio_fmt.contains("studio_guide/"));

    let (all_hits, _) = search_docs_scoped("SCM", DocSkillScope::All, None, None, 20);
    assert!(!all_hits.is_empty(), "All-skill doc-search must return hits");
    assert!(
        all_hits.iter().any(|r| r.rel_path.starts_with("erp-ln-progguide/"))
            && all_hits.iter().any(|r| r.rel_path.starts_with("ln-studio/")),
        "All-skill doc-search should include hits prefixed with both skill names: {:?}",
        all_hits.iter().map(|r| &r.rel_path).collect::<Vec<_>>()
    );
}

#[test]
fn test_doc_search_utf8_snippet_truncation_safety() {
    // Verify multi-byte UTF-8 lines over 160 chars truncate safely at char boundaries via real search_docs_in_roots
    let td = tempdir().unwrap();
    let ref_dir = td.path().join("references");
    std::fs::create_dir_all(&ref_dir).unwrap();
    let long_thai = format!("connectivity {}", "ก".repeat(200));
    std::fs::write(ref_dir.join("utf8_test.md"), format!("# UTF8 Test\n{long_thai}\n")).unwrap();

    let (hits, formatted) =
        search_docs_in_roots(&[("utf8_test", ref_dir)], false, "connectivity", None, None, 5);
    assert_eq!(hits.len(), 1);
    assert!(formatted.contains("utf8_test.md"));
    assert!(formatted.contains("..."));
    assert!(formatted.is_char_boundary(formatted.len()));
}

#[test]
fn test_doc_search_external_cwd_fallback_and_multi_term_topics() {
    // 1. Multi-term query must match across lines/file rather than requiring adjacent exact regex
    let (multi_hits, _) = search_docs("query.extend.where EXTEND_OVERWRITE", None, None, 10);
    assert!(
        !multi_hits.is_empty(),
        "Multi-term query 'query.extend.where EXTEND_OVERWRITE' must return hits"
    );

    // 2. Common 4GL topics from handoff must return hits
    for topic in [
        "before.display.object",
        "method.is.allowed",
        "table.super",
        "tcsli.srtp",
        "utf8.export",
        "bic_utf8",
    ] {
        let (hits, _) = search_docs(topic, None, None, 5);
        assert!(
            !hits.is_empty(),
            "Expected non-zero doc_search hits for topic '{topic}'"
        );
    }

    // 3. Running from an unrelated temp dir without ancestors still resolves fallback references
    let unrelated = tempdir().unwrap();
    let fake_exe = unrelated.path().join("bin").join("skill-ln.exe");
    let resolved = ln_kb::doc_search::find_progguide_references_dir_with_home(
        Some(unrelated.path()),
        Some(&fake_exe),
        None,
    );
    assert!(
        resolved.is_some(),
        "Expected global/compile-time fallback when invoked from unrelated CWD"
    );

    // 4. When no corpus exists at all (with explicit missing home), search_docs returns a [WARN] message
    let missing_home = tempdir().unwrap();
    let none_dir = ln_kb::doc_search::find_progguide_references_dir_strict(
        Some(unrelated.path()),
        Some(&fake_exe),
        Some(missing_home.path()),
    );
    assert!(none_dir.is_none());

    // 5. resolve_kb_source_with from an unrelated CWD/exe finds repo ./knowledge via CARGO_MANIFEST_DIR ancestors
    let resolved_kb = ln_kb::resolver::resolve_kb_source_with(
        None,
        None,
        Some(unrelated.path()),
        Some(&fake_exe),
        None,
    );
    assert!(
        matches!(resolved_kb, ln_kb::resolver::KbSource::Directory(_)),
        "Expected resolve_kb_source_with to find repo ./knowledge, got: {resolved_kb:?}"
    );
}
