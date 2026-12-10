use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::doc_search::{format_doc_search_results, score_doc_lines, DocSkillScope};
use crate::types::DocSearchResult;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KbMeta {
    pub schema_version: String,
    pub version: String,
    pub built_at: String,
    pub doc_count: usize,
    pub progguide_count: usize,
    pub studio_count: usize,
    pub content_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KbBuildStats {
    pub out_path: PathBuf,
    pub doc_count: usize,
    pub progguide_count: usize,
    pub studio_count: usize,
    pub bytes: u64,
    pub content_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocPage {
    pub skill: String,
    pub rel_path: String,
    pub title: String,
    pub total_lines: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub content: String,
}

struct RawKbDoc {
    skill: &'static str,
    rel_path: String,
    title: String,
    content: String,
}

fn extract_title(content: &str, fallback_path: &Path) -> String {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            let t = trimmed.trim_start_matches('#').trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
        if !trimmed.is_empty() {
            break;
        }
    }
    fallback_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn collect_md_files(dir: &Path, acc: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_md_files(&p, acc);
        } else if p.extension().map(|e| e == "md").unwrap_or(false) {
            acc.push(p);
        }
    }
}

pub fn build_kb_db(
    knowledge_dir: &Path,
    out_db: &Path,
    version: &str,
) -> Result<KbBuildStats, String> {
    if !knowledge_dir.is_dir() {
        return Err(format!(
            "Knowledge directory does not exist: {}",
            knowledge_dir.display()
        ));
    }

    let scopes = [
        ("progguide", "erp-ln-progguide"),
        ("studio", "ln-studio"),
    ];

    let mut docs: Vec<RawKbDoc> = Vec::new();
    let mut progguide_count = 0usize;
    let mut studio_count = 0usize;

    for (subdir, skill_name) in scopes {
        let scope_root = knowledge_dir.join(subdir);
        let refs_dir = scope_root.join("references");
        if !refs_dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_md_files(&refs_dir, &mut files);
        files.sort();

        for file_path in files {
            let content = fs::read_to_string(&file_path)
                .map_err(|e| format!("Failed to read {}: {e}", file_path.display()))?;
            let rel = file_path
                .strip_prefix(&scope_root)
                .unwrap_or(&file_path)
                .to_string_lossy()
                .replace('\\', "/");
            let title = extract_title(&content, &file_path);
            if skill_name == "erp-ln-progguide" {
                progguide_count += 1;
            } else {
                studio_count += 1;
            }
            docs.push(RawKbDoc {
                skill: skill_name,
                rel_path: rel,
                title,
                content,
            });
        }
    }

    if docs.is_empty() {
        return Err(format!(
            "No Markdown files found under {}/{{progguide,studio}}/references",
            knowledge_dir.display()
        ));
    }

    docs.sort_by(|a, b| a.skill.cmp(b.skill).then_with(|| a.rel_path.cmp(&b.rel_path)));

    let mut hasher = Sha256::new();
    for d in &docs {
        hasher.update(d.skill.as_bytes());
        hasher.update(b"\0");
        hasher.update(d.rel_path.as_bytes());
        hasher.update(b"\0");
        hasher.update(d.content.as_bytes());
        hasher.update(b"\n");
    }
    let content_sha256 = format!("{:x}", hasher.finalize());

    if let Some(parent) = out_db.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output dir {}: {e}", parent.display()))?;
        }
    }

    let tmp_db = out_db.with_extension("db.tmp");
    if tmp_db.exists() {
        let _ = fs::remove_file(&tmp_db);
    }

    {
        let mut conn = Connection::open(&tmp_db)
            .map_err(|e| format!("Failed to open temp SQLite DB {}: {e}", tmp_db.display()))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = OFF;
            PRAGMA synchronous = OFF;
            CREATE TABLE kb_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE docs (
                id INTEGER PRIMARY KEY,
                skill TEXT NOT NULL,
                rel_path TEXT NOT NULL,
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                UNIQUE(skill, rel_path)
            );
            CREATE VIRTUAL TABLE docs_fts USING fts5(
                rel_path,
                title,
                content,
                content='docs',
                content_rowid='id',
                tokenize='unicode61 remove_diacritics 2'
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))?;

        let tx = conn
            .transaction()
            .map_err(|e| format!("Failed to start transaction: {e}"))?;
        {
            let mut stmt_doc = tx
                .prepare("INSERT INTO docs (skill, rel_path, title, content) VALUES (?1, ?2, ?3, ?4)")
                .map_err(|e| format!("Failed to prepare docs insert: {e}"))?;
            let mut stmt_fts = tx
                .prepare("INSERT INTO docs_fts (rowid, rel_path, title, content) VALUES (?1, ?2, ?3, ?4)")
                .map_err(|e| format!("Failed to prepare FTS insert: {e}"))?;

            for d in &docs {
                stmt_doc
                    .execute(params![d.skill, d.rel_path, d.title, d.content])
                    .map_err(|e| format!("Insert doc {} failed: {e}", d.rel_path))?;
                let rowid = tx.last_insert_rowid();
                stmt_fts
                    .execute(params![rowid, d.rel_path, d.title, d.content])
                    .map_err(|e| format!("Insert FTS {} failed: {e}", d.rel_path))?;
            }
        }

        let built_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string());

        let meta_pairs = [
            ("schema_version", "1".to_string()),
            ("version", version.to_string()),
            ("built_at", built_at),
            ("doc_count", docs.len().to_string()),
            ("progguide_count", progguide_count.to_string()),
            ("studio_count", studio_count.to_string()),
            ("content_sha256", content_sha256.clone()),
        ];
        for (k, v) in meta_pairs {
            tx.execute(
                "INSERT INTO kb_meta (key, value) VALUES (?1, ?2)",
                params![k, v],
            )
            .map_err(|e| format!("Insert kb_meta '{k}' failed: {e}"))?;
        }

        tx.execute("INSERT INTO docs_fts(docs_fts) VALUES('optimize')", [])
            .map_err(|e| format!("FTS5 optimize failed: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit SQLite KB failed: {e}"))?;
    }

    if out_db.exists() {
        fs::remove_file(out_db)
            .map_err(|e| format!("Failed to replace {}: {e}", out_db.display()))?;
    }
    fs::rename(&tmp_db, out_db)
        .map_err(|e| format!("Failed to finalize {}: {e}", out_db.display()))?;

    let bytes = fs::metadata(out_db).map(|m| m.len()).unwrap_or(0);
    Ok(KbBuildStats {
        out_path: out_db.to_path_buf(),
        doc_count: docs.len(),
        progguide_count,
        studio_count,
        bytes,
        content_sha256,
    })
}

pub fn read_kb_meta(db_path: &Path) -> Result<KbMeta, String> {
    if !db_path.is_file() {
        return Err(format!("SQLite KB not found: {}", db_path.display()));
    }
    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("Failed to open SQLite KB {}: {e}", db_path.display()))?;

    let mut stmt = conn
        .prepare("SELECT key, value FROM kb_meta")
        .map_err(|e| format!("Invalid SQLite KB metadata table: {e}"))?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| format!("Failed to query kb_meta: {e}"))?;

    let mut map = std::collections::HashMap::new();
    for r in rows {
        let (k, v) = r.map_err(|e| format!("Failed reading kb_meta row: {e}"))?;
        map.insert(k, v);
    }

    Ok(KbMeta {
        schema_version: map.remove("schema_version").unwrap_or_else(|| "1".to_string()),
        version: map.remove("version").unwrap_or_else(|| "unknown".to_string()),
        built_at: map.remove("built_at").unwrap_or_default(),
        doc_count: map
            .get("doc_count")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        progguide_count: map
            .get("progguide_count")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        studio_count: map
            .get("studio_count")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        content_sha256: map.remove("content_sha256").unwrap_or_default(),
    })
}

fn build_fts_query(terms: &[String]) -> String {
    terms
        .iter()
        .filter(|t| !t.trim().is_empty())
        .map(|t| {
            let escaped = t.replace('"', "\"\"");
            format!("\"{escaped}\"")
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn skill_filter_values(scope: DocSkillScope) -> &'static [&'static str] {
    match scope {
        DocSkillScope::Progguide => &["erp-ln-progguide"],
        DocSkillScope::Studio => &["ln-studio"],
        DocSkillScope::All => &["erp-ln-progguide", "ln-studio"],
    }
}

fn map_doc_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, String, String, String)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}

pub fn search_kb_db(
    db_path: &Path,
    query: &str,
    scope: DocSkillScope,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> Result<(Vec<DocSearchResult>, String), String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok((Vec::new(), String::new()));
    }

    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("Failed to open SQLite KB {}: {e}", db_path.display()))?;

    let q_low = q.to_lowercase();
    let raw_terms: Vec<String> = q_low.split_whitespace().map(|s| s.to_string()).collect();
    let terms: Vec<String> = raw_terms
        .iter()
        .map(|t| {
            if t == "bic_utf8" {
                "utf8".to_string()
            } else {
                t.clone()
            }
        })
        .collect();

    let has_regex_meta = raw_terms.len() == 1
        && q.chars()
            .any(|c| matches!(c, '*' | '?' | '[' | ']' | '(' | ')' | '|' | '^' | '$'));
    let re_opt = if has_regex_meta {
        Regex::new(&format!("(?i){q}")).ok()
    } else {
        None
    };

    let prefix_skill = scope == DocSkillScope::All;
    let skills = skill_filter_values(scope);
    let dir_prefix = match dir_scope.unwrap_or("all").trim() {
        "" | "all" => "references/%".to_string(),
        other => format!("references/{}/%", other.trim_matches('/')),
    };

    let mut scored: Vec<DocSearchResult> = Vec::new();
    let mut used_fts = false;

    if re_opt.is_none() {
        let fts_query = build_fts_query(&terms);
        if !fts_query.is_empty() {
            let candidate_limit = (max_results.max(1) * 12).min(400) as i64;
            let mut sql = String::from(
                "SELECT d.skill, d.rel_path, d.title, d.content \
                 FROM docs_fts f JOIN docs d ON d.id = f.rowid \
                 WHERE docs_fts MATCH ?1 AND d.rel_path LIKE ?2 ",
            );
            if skills.len() == 1 {
                sql.push_str("AND d.skill = ?3 ");
            }
            sql.push_str("ORDER BY bm25(docs_fts, 2.0, 5.0, 1.0) LIMIT ");
            sql.push_str(&candidate_limit.to_string());

            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("FTS query prepare failed: {e}"))?;

            let rows_res = if skills.len() == 1 {
                stmt.query_map(params![fts_query, dir_prefix, skills[0]], map_doc_row)
            } else {
                stmt.query_map(params![fts_query, dir_prefix], map_doc_row)
            };

            if let Ok(rows) = rows_res {
                for r in rows.flatten() {
                    used_fts = true;
                    let (skill_name, rel_inner, title, content) = r;
                    let rel_path = if prefix_skill {
                        format!("{skill_name}/{rel_inner}")
                    } else {
                        rel_inner
                    };
                    if let Some(group) = group_filter {
                        if !rel_path.to_lowercase().contains(&group.to_lowercase()) {
                            continue;
                        }
                    }
                    if let Some(res) = score_doc_lines(
                        &rel_path,
                        &title,
                        content.lines(),
                        &terms,
                        &q_low,
                        None,
                    ) {
                        scored.push(res);
                    }
                }
            }
        }
    }

    // Fallback full scan for regex queries or partial substring symbols (e.g., dotted tokens not matched by unicode61)
    if scored.is_empty() && (!used_fts || has_regex_meta || q_low.contains('.')) {
        let mut sql = String::from("SELECT skill, rel_path, title, content FROM docs WHERE rel_path LIKE ?1 ");
        if skills.len() == 1 {
            sql.push_str("AND skill = ?2 ");
        }
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("Fallback doc query failed: {e}"))?;

        let rows_iter = if skills.len() == 1 {
            stmt.query_map(params![dir_prefix, skills[0]], map_doc_row)
        } else {
            stmt.query_map(params![dir_prefix], map_doc_row)
        }
        .map_err(|e| format!("Fallback doc query exec failed: {e}"))?;

        for r in rows_iter.flatten() {
            let (skill_name, rel_inner, title, content) = r;
            let rel_path = if prefix_skill {
                format!("{skill_name}/{rel_inner}")
            } else {
                rel_inner
            };
            if let Some(group) = group_filter {
                if !rel_path.to_lowercase().contains(&group.to_lowercase()) {
                    continue;
                }
            }
            if let Some(res) = score_doc_lines(
                &rel_path,
                &title,
                content.lines(),
                &terms,
                &q_low,
                re_opt.as_ref(),
            ) {
                scored.push(res);
            }
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.rel_path.len().cmp(&b.rel_path.len()))
    });

    let formatted = format_doc_search_results(&scored, max_results);
    Ok((scored, formatted))
}

pub fn slice_doc_page(
    skill: String,
    rel_path: String,
    title: String,
    raw_content: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> DocPage {
    let lines: Vec<&str> = raw_content.lines().collect();
    let total_lines = lines.len();
    if total_lines == 0 {
        return DocPage {
            skill,
            rel_path,
            title,
            total_lines: 0,
            start_line: 0,
            end_line: 0,
            content: String::new(),
        };
    }

    let start = start_line.unwrap_or(1).max(1).min(total_lines);
    let default_end = start.saturating_add(199).min(total_lines);
    let end = end_line.unwrap_or(default_end).max(start).min(total_lines);
    let sliced = lines[start - 1..end].join("\n");

    DocPage {
        skill,
        rel_path,
        title,
        total_lines,
        start_line: start,
        end_line: end,
        content: sliced,
    }
}

fn normalize_doc_lookup(raw: &str) -> (Option<&'static str>, String) {
    let cleaned = raw
        .trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string();

    if let Some(rest) = cleaned.strip_prefix("erp-ln-progguide/") {
        return (Some("erp-ln-progguide"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("progguide/") {
        return (Some("erp-ln-progguide"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("knowledge/progguide/") {
        return (Some("erp-ln-progguide"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("ln-studio/") {
        return (Some("ln-studio"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("ln_studio_skill/") {
        return (Some("ln-studio"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("studio/") {
        return (Some("ln-studio"), rest.to_string());
    }
    if let Some(rest) = cleaned.strip_prefix("knowledge/studio/") {
        return (Some("ln-studio"), rest.to_string());
    }
    (None, cleaned)
}

pub fn read_doc_from_db(
    db_path: &Path,
    rel_path: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<DocPage, String> {
    let (skill_opt, inner) = normalize_doc_lookup(rel_path);
    if inner.is_empty() {
        return Err("Document path cannot be empty".to_string());
    }

    let mut candidates = vec![inner.clone()];
    if !inner.starts_with("references/") {
        candidates.push(format!("references/{inner}"));
    }

    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("Failed to open SQLite KB {}: {e}", db_path.display()))?;

    for cand in &candidates {
        let row = if let Some(skill) = skill_opt {
            conn.query_row(
                "SELECT skill, rel_path, title, content FROM docs WHERE skill = ?1 AND rel_path = ?2",
                params![skill, cand],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)),
            )
        } else {
            conn.query_row(
                "SELECT skill, rel_path, title, content FROM docs WHERE rel_path = ?1 LIMIT 1",
                params![cand],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)),
            )
        };
        if let Ok((skill, rp, title, content)) = row {
            return Ok(slice_doc_page(skill, rp, title, &content, start_line, end_line));
        }
    }

    // Suffix fallback for short path lookups (e.g., "seqopen.md")
    let suffix_pattern = format!("%/{inner}");
    let mut stmt = if skill_opt.is_some() {
        conn.prepare("SELECT skill, rel_path, title, content FROM docs WHERE skill = ?1 AND rel_path LIKE ?2 LIMIT 5")
    } else {
        conn.prepare("SELECT skill, rel_path, title, content FROM docs WHERE rel_path LIKE ?1 LIMIT 5")
    }
    .map_err(|e| format!("Suffix query prepare failed: {e}"))?;

    let matches: Vec<(String, String, String, String)> = if let Some(skill) = skill_opt {
        stmt.query_map(params![skill, suffix_pattern], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(|e| format!("Suffix query failed: {e}"))?
        .flatten()
        .collect()
    } else {
        stmt.query_map(params![suffix_pattern], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(|e| format!("Suffix query failed: {e}"))?
        .flatten()
        .collect()
    };

    match matches.len() {
        0 => Err(format!("Document '{rel_path}' not found in {}", db_path.display())),
        1 => {
            let (skill, rp, title, content) = matches.into_iter().next().unwrap();
            Ok(slice_doc_page(skill, rp, title, &content, start_line, end_line))
        }
        _ => {
            let paths: Vec<String> = matches.into_iter().map(|m| format!("{}/{}", m.0, m.1)).collect();
            Err(format!(
                "Ambiguous document path '{rel_path}'; matches: {}",
                paths.join(", ")
            ))
        }
    }
}

pub fn read_doc_from_dir(
    knowledge_dir: &Path,
    rel_path: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<DocPage, String> {
    let (skill_opt, inner) = normalize_doc_lookup(rel_path);
    if inner.is_empty() {
        return Err("Document path cannot be empty".to_string());
    }

    let scopes: &[(&str, &str)] = match skill_opt {
        Some("erp-ln-progguide") => &[("progguide", "erp-ln-progguide")],
        Some("ln-studio") => &[("studio", "ln-studio")],
        _ => &[
            ("progguide", "erp-ln-progguide"),
            ("studio", "ln-studio"),
        ],
    };

    let mut rel_candidates = vec![inner.clone()];
    if !inner.starts_with("references/") {
        rel_candidates.push(format!("references/{inner}"));
    }

    for (subdir, skill_name) in scopes {
        let scope_root = knowledge_dir.join(subdir);
        for cand in &rel_candidates {
            let candidate_path = scope_root.join(cand);
            if candidate_path.is_file() {
                let content = fs::read_to_string(&candidate_path)
                    .map_err(|e| format!("Failed to read {}: {e}", candidate_path.display()))?;
                let title = extract_title(&content, &candidate_path);
                let norm = candidate_path
                    .strip_prefix(&scope_root)
                    .unwrap_or(&candidate_path)
                    .to_string_lossy()
                    .replace('\\', "/");
                return Ok(slice_doc_page(
                    (*skill_name).to_string(),
                    norm,
                    title,
                    &content,
                    start_line,
                    end_line,
                ));
            }
        }
    }

    Err(format!(
        "Document '{rel_path}' not found under {}",
        knowledge_dir.display()
    ))
}
