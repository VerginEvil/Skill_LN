use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use regex::Regex;
use crate::types::{DocHit, DocSearchResult};

pub const MAX_OUTPUT_CHARS: usize = 12000;

/// Target skill documentation corpus for `doc-search`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocSkillScope {
    Progguide,
    Studio,
    All,
}

impl DocSkillScope {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "progguide" | "erp-ln-progguide" => Ok(Self::Progguide),
            "studio" | "ln-studio" | "ln_studio_skill" => Ok(Self::Studio),
            "all" => Ok(Self::All),
            other => Err(format!(
                "Invalid doc-search skill scope '{other}'; expected 'progguide', 'studio', or 'all'"
            )),
        }
    }
}

impl std::str::FromStr for DocSkillScope {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_str(s)
    }
}

fn kb_subdir_for_skill(skill_name: &str) -> &'static str {
    match skill_name {
        "ln-studio" | "ln_studio_skill" => "studio",
        _ => "progguide",
    }
}

pub fn find_skill_references_dir_strict(
    skill_name: &str,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    let kb_sub = kb_subdir_for_skill(skill_name);
    let mut rel_candidates = vec![
        format!("knowledge/{kb_sub}/references"),
        format!(".agents/skills/{skill_name}/references"),
        format!("{skill_name}/references"),
    ];
    if skill_name == "ln-studio" {
        rel_candidates.push(".agents/skills/ln_studio_skill/references".to_string());
        rel_candidates.push("ln_studio_skill/references".to_string());
    }

    for base in [cwd, exe.and_then(|p| p.parent())].into_iter().flatten() {
        for ancestor in base.ancestors().take(5) {
            for rel in &rel_candidates {
                let p = ancestor.join(rel);
                if p.exists() {
                    return p.canonicalize().ok().or(Some(p));
                }
            }
        }
    }

    let resolved_home = home_override.map(PathBuf::from).or_else(|| {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
    });
    if let Some(home) = resolved_home {
        let mut home_candidates = vec![
            format!(".ln_studio/kb/{kb_sub}/references"),
            format!(".gemini/config/skills/{skill_name}/references"),
            format!(".agents/skills/{skill_name}/references"),
        ];
        if skill_name == "ln-studio" {
            home_candidates.push(".gemini/config/skills/ln_studio_skill/references".to_string());
            home_candidates.push(".agents/skills/ln_studio_skill/references".to_string());
        }
        for rel in &home_candidates {
            let p = home.join(rel);
            if p.exists() {
                return p.canonicalize().ok().or(Some(p));
            }
        }
    }

    None
}

pub fn find_skill_references_dir_with_home(
    skill_name: &str,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(found) = find_skill_references_dir_strict(skill_name, cwd, exe, home_override) {
        return Some(found);
    }

    if home_override.is_none() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(repo_root) = manifest_dir.parent().and_then(|p| p.parent()) {
            let kb_sub = kb_subdir_for_skill(skill_name);
            let kb_refs = repo_root.join("knowledge").join(kb_sub).join("references");
            if kb_refs.exists() {
                return kb_refs.canonicalize().ok().or(Some(kb_refs));
            }
            let p = repo_root
                .join(".agents")
                .join("skills")
                .join(skill_name)
                .join("references");
            if p.exists() {
                return p.canonicalize().ok().or(Some(p));
            }
        }
    }

    None
}

pub fn find_progguide_references_dir_strict(
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    find_skill_references_dir_strict("erp-ln-progguide", cwd, exe, home_override)
}

pub fn find_progguide_references_dir_with_home(
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    find_skill_references_dir_with_home("erp-ln-progguide", cwd, exe, home_override)
}

pub fn find_progguide_references_dir_from(
    cwd: Option<&Path>,
    exe: Option<&Path>,
) -> Option<PathBuf> {
    find_progguide_references_dir_with_home(cwd, exe, None)
}

pub fn find_progguide_references_dir() -> Option<PathBuf> {
    if let Ok(kb_root) = std::env::var("SKILL_LN_KB_PATH") {
        let kb_p = PathBuf::from(&kb_root).join("progguide").join("references");
        if kb_p.exists() {
            return Some(kb_p);
        }
        let direct_p = PathBuf::from(&kb_root).join("references");
        if direct_p.exists() {
            return Some(direct_p);
        }
    }
    if let Ok(env_val) = std::env::var("ERP_LN_PROGGUIDE_DIR") {
        let p = PathBuf::from(env_val).join("references");
        if p.exists() {
            return Some(p);
        }
    }

    find_progguide_references_dir_from(
        std::env::current_dir().ok().as_deref(),
        std::env::current_exe().ok().as_deref(),
    )
}

pub fn find_studio_references_dir_strict(
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    find_skill_references_dir_strict("ln-studio", cwd, exe, home_override)
}

pub fn find_studio_references_dir_with_home(
    cwd: Option<&Path>,
    exe: Option<&Path>,
    home_override: Option<&Path>,
) -> Option<PathBuf> {
    find_skill_references_dir_with_home("ln-studio", cwd, exe, home_override)
}

pub fn find_studio_references_dir_from(
    cwd: Option<&Path>,
    exe: Option<&Path>,
) -> Option<PathBuf> {
    find_studio_references_dir_with_home(cwd, exe, None)
}

pub fn find_studio_references_dir() -> Option<PathBuf> {
    if let Ok(kb_root) = std::env::var("SKILL_LN_KB_PATH") {
        let kb_p = PathBuf::from(&kb_root).join("studio").join("references");
        if kb_p.exists() {
            return Some(kb_p);
        }
    }
    if let Ok(env_val) = std::env::var("LN_STUDIO_SKILL_DIR") {
        let p = PathBuf::from(env_val).join("references");
        if p.exists() {
            return Some(p);
        }
    }

    find_studio_references_dir_from(
        std::env::current_dir().ok().as_deref(),
        std::env::current_exe().ok().as_deref(),
    )
}

/// Helper scoring lines for both filesystem and SQLite FTS5 backends.
pub(crate) fn score_doc_lines<'a, I>(
    rel_path: &str,
    title: &str,
    lines: I,
    terms: &[String],
    q_low: &str,
    re_opt: Option<&Regex>,
) -> Option<DocSearchResult>
where
    I: Iterator<Item = &'a str>,
{
    let mut term_seen = vec![false; terms.len()];
    let rel_low = rel_path.to_lowercase();
    for (idx, t) in terms.iter().enumerate() {
        if rel_low.contains(t) {
            term_seen[idx] = true;
        }
    }

    let mut ranked_hits: Vec<(usize, DocHit)> = Vec::new();
    let mut score: usize = 0;

    for (i, line) in lines.enumerate() {
        let line_num = i + 1;
        if let Some(re) = re_opt {
            if re.is_match(line) {
                score += 2;
                ranked_hits.push((
                    2,
                    DocHit {
                        line_number: line_num,
                        snippet: line.trim().to_string(),
                    },
                ));
                term_seen.fill(true);
            }
        } else {
            let line_low = line.to_lowercase();
            let mut line_match_count = 0usize;
            for (idx, t) in terms.iter().enumerate() {
                if line_low.contains(t) {
                    term_seen[idx] = true;
                    line_match_count += 1;
                }
            }
            if line_match_count > 0 {
                let is_phrase = line_low.contains(q_low);
                let weight = if is_phrase {
                    10
                } else if line_match_count == terms.len() {
                    3
                } else {
                    1
                };
                score += weight;
                ranked_hits.push((
                    weight,
                    DocHit {
                        line_number: line_num,
                        snippet: line.trim().to_string(),
                    },
                ));
            }
        }
    }

    if term_seen.iter().all(|&seen| seen) && !ranked_hits.is_empty() {
        let title_low = title.to_lowercase();
        if terms.iter().all(|t| title_low.contains(t) || rel_low.contains(t)) {
            score += 5;
        }
        ranked_hits.sort_by(|a, b| {
            b.0.cmp(&a.0).then_with(|| a.1.line_number.cmp(&b.1.line_number))
        });
        let hits: Vec<DocHit> = ranked_hits.into_iter().map(|(_, h)| h).collect();
        Some(DocSearchResult {
            rel_path: rel_path.to_string(),
            title: title.to_string(),
            score,
            hits,
        })
    } else {
        None
    }
}

/// Shared output formatter for both filesystem and SQLite FTS5 backends.
pub(crate) fn format_doc_search_results(scored: &[DocSearchResult], max_results: usize) -> String {
    let mut out_lines = Vec::new();
    let mut total_chars = 0;
    let mut shown = 0;

    for item in scored {
        if shown >= max_results || total_chars > MAX_OUTPUT_CHARS {
            break;
        }
        shown += 1;

        let head = if !item.title.is_empty() {
            format!("{} | {}", item.rel_path, item.title)
        } else {
            item.rel_path.clone()
        };
        total_chars += head.len() + 1;
        out_lines.push(head);

        for hit in item.hits.iter().take(6) {
            let snippet = if hit.snippet.chars().count() > 160 {
                let truncated: String = hit.snippet.chars().take(157).collect();
                format!("{truncated}...")
            } else {
                hit.snippet.clone()
            };
            let line_str = format!("  {}: {}", hit.line_number, snippet);
            total_chars += line_str.len() + 1;
            out_lines.push(line_str);
        }

        if item.hits.len() > 6 {
            let more_str = format!("  ... +{} more lines", item.hits.len() - 6);
            total_chars += more_str.len() + 1;
            out_lines.push(more_str);
        }
    }

    if scored.len() > shown {
        out_lines.push(format!(
            "({} more files matched; refine terms or raise --max)",
            scored.len() - shown
        ));
    }

    out_lines.join("\n")
}

/// Searches documentation corpus using Deterministic KB Resolution (CLI -> ENV -> ./knowledge -> ~/.ln_studio/kb/ln-kb.db).
pub fn search_docs_with_kb(
    cli_kb_path: Option<&Path>,
    query: &str,
    skill_scope: DocSkillScope,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> (Vec<DocSearchResult>, String) {
    let q = query.trim();
    if q.is_empty() {
        return (Vec::new(), String::new());
    }

    match crate::resolver::resolve_kb_source(cli_kb_path) {
        crate::resolver::KbSource::Sqlite(db_path) => {
            match crate::sqlite_kb::search_kb_db(
                &db_path,
                q,
                skill_scope,
                dir_scope,
                group_filter,
                max_results,
            ) {
                Ok(res) => res,
                Err(err) => (Vec::new(), format!("[WARN] SQLite KB search failed: {err}")),
            }
        }
        crate::resolver::KbSource::Directory(kb_dir) => {
            let mut roots: Vec<(&'static str, PathBuf)> = Vec::new();
            let prog_refs = kb_dir.join("progguide").join("references");
            let studio_refs = kb_dir.join("studio").join("references");
            let direct_refs = kb_dir.join("references");
            match skill_scope {
                DocSkillScope::Progguide => {
                    if prog_refs.is_dir() {
                        roots.push(("erp-ln-progguide", prog_refs));
                    } else if direct_refs.is_dir() {
                        roots.push(("erp-ln-progguide", direct_refs));
                    } else if let Some(d) = find_progguide_references_dir() {
                        roots.push(("erp-ln-progguide", d));
                    }
                }
                DocSkillScope::Studio => {
                    if studio_refs.is_dir() {
                        roots.push(("ln-studio", studio_refs));
                    } else if direct_refs.is_dir() {
                        roots.push(("ln-studio", direct_refs));
                    } else if let Some(d) = find_studio_references_dir() {
                        roots.push(("ln-studio", d));
                    }
                }
                DocSkillScope::All => {
                    if prog_refs.is_dir() {
                        roots.push(("erp-ln-progguide", prog_refs));
                    } else if let Some(d) = find_progguide_references_dir() {
                        roots.push(("erp-ln-progguide", d));
                    }
                    if studio_refs.is_dir() {
                        roots.push(("ln-studio", studio_refs));
                    } else if let Some(d) = find_studio_references_dir() {
                        roots.push(("ln-studio", d));
                    }
                }
            }
            if roots.is_empty() {
                return (
                    Vec::new(),
                    format!(
                        "[WARN] Knowledge references not found under '{}'; run `skill-ln kb-sync` or pass `--kb-path`",
                        kb_dir.display()
                    ),
                );
            }
            search_docs_in_roots(
                &roots,
                skill_scope == DocSkillScope::All,
                q,
                dir_scope,
                group_filter,
                max_results,
            )
        }
        crate::resolver::KbSource::Missing => search_docs_legacy_dirs(
            q,
            skill_scope,
            dir_scope,
            group_filter,
            max_results,
        ),
    }
}

/// Reads a single documentation page (or line range) from the resolved KB source (`ln-kb.db` or `./knowledge`).
pub fn read_doc_with_kb(
    cli_kb_path: Option<&Path>,
    rel_path: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<crate::sqlite_kb::DocPage, String> {
    match crate::resolver::resolve_kb_source(cli_kb_path) {
        crate::resolver::KbSource::Sqlite(db_path) => {
            crate::sqlite_kb::read_doc_from_db(&db_path, rel_path, start_line, end_line)
        }
        crate::resolver::KbSource::Directory(kb_dir) => {
            crate::sqlite_kb::read_doc_from_dir(&kb_dir, rel_path, start_line, end_line)
        }
        crate::resolver::KbSource::Missing => Err(
            "Knowledge base not found. Run `skill-ln kb-sync` (or pass `--kb-path <ln-kb.db|knowledge>`)."
                .to_string(),
        ),
    }
}

/// Searches documentation markdown corpus across one or both skills with multi-term AND matching and phrase-boost ranking.
pub fn search_docs_scoped(
    query: &str,
    skill_scope: DocSkillScope,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> (Vec<DocSearchResult>, String) {
    search_docs_with_kb(None, query, skill_scope, dir_scope, group_filter, max_results)
}

fn search_docs_legacy_dirs(
    q: &str,
    skill_scope: DocSkillScope,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> (Vec<DocSearchResult>, String) {
    let mut roots: Vec<(&'static str, PathBuf)> = Vec::new();
    match skill_scope {
        DocSkillScope::Progguide => {
            if let Some(d) = find_progguide_references_dir() {
                roots.push(("erp-ln-progguide", d));
            } else {
                return (
                    Vec::new(),
                    "[WARN] Knowledge base not found (checked --kb-path, SKILL_LN_KB_PATH, ./knowledge, ~/.ln_studio/kb/ln-kb.db); run `skill-ln kb-sync`".to_string(),
                );
            }
        }
        DocSkillScope::Studio => {
            if let Some(d) = find_studio_references_dir() {
                roots.push(("ln-studio", d));
            } else {
                return (
                    Vec::new(),
                    "[WARN] Knowledge base not found (checked --kb-path, SKILL_LN_KB_PATH, ./knowledge, ~/.ln_studio/kb/ln-kb.db); run `skill-ln kb-sync`".to_string(),
                );
            }
        }
        DocSkillScope::All => {
            if let Some(d) = find_progguide_references_dir() {
                roots.push(("erp-ln-progguide", d));
            }
            if let Some(d) = find_studio_references_dir() {
                roots.push(("ln-studio", d));
            }
            if roots.is_empty() {
                return (
                    Vec::new(),
                    "[WARN] Knowledge base not found (checked --kb-path, SKILL_LN_KB_PATH, ./knowledge, ~/.ln_studio/kb/ln-kb.db); run `skill-ln kb-sync`".to_string(),
                );
            }
        }
    }

    search_docs_in_roots(
        &roots,
        skill_scope == DocSkillScope::All,
        q,
        dir_scope,
        group_filter,
        max_results,
    )
}

/// Searches explicit `(skill_name, references_dir)` roots for matching Markdown hits and formatted excerpts.
pub fn search_docs_in_roots(
    roots: &[(&str, PathBuf)],
    prefix_skill: bool,
    query: &str,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> (Vec<DocSearchResult>, String) {
    let q = query.trim();
    if q.is_empty() || roots.is_empty() {
        return (Vec::new(), String::new());
    }

    let q_low = q.to_lowercase();
    let raw_terms: Vec<String> = q_low.split_whitespace().map(|s| s.to_string()).collect();
    let mut terms: Vec<String> = Vec::new();
    for t in &raw_terms {
        if t == "bic_utf8" {
            terms.push("utf8".to_string());
        } else {
            terms.push(t.clone());
        }
    }
    let has_regex_meta = raw_terms.len() == 1
        && q.chars().any(|c| matches!(c, '*' | '?' | '[' | ']' | '(' | ')' | '|' | '^' | '$'));
    let re_opt = if has_regex_meta {
        Regex::new(&format!("(?i){}", q)).ok()
    } else {
        None
    };

    let mut scored: Vec<DocSearchResult> = Vec::new();

    for (skill_name, base_dir) in roots {
        let target_dir = match dir_scope.unwrap_or("all") {
            "all" | "" => base_dir.clone(),
            other => base_dir.join(other),
        };

        let mut files_to_scan = Vec::new();
        collect_md_files(&target_dir, &mut files_to_scan);
        files_to_scan.sort();

        for file_path in files_to_scan {
            let rel_inner = file_path
                .strip_prefix(base_dir.parent().unwrap_or(base_dir))
                .unwrap_or(&file_path)
                .to_string_lossy()
                .replace('\\', "/");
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

            let file = match File::open(&file_path) {
                Ok(f) => f,
                Err(_) => continue,
            };

            let mut content = String::new();
            let mut title = String::new();
            let reader = BufReader::new(file);
            for (i, line_res) in reader.lines().enumerate() {
                let Ok(line) = line_res else { continue };
                if i == 0 && line.starts_with('#') {
                    title = line.trim_start_matches('#').trim().to_string();
                }
                content.push_str(&line);
                content.push('\n');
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

    // Sort by (-score, len(rp))
    scored.sort_by(|a, b| {
        b.score.cmp(&a.score).then_with(|| a.rel_path.len().cmp(&b.rel_path.len()))
    });

    let formatted_output = format_doc_search_results(&scored, max_results);
    (scored, formatted_output)
}

/// Searches Programmer's Guide documentation markdown corpus (backward-compatible wrapper).
pub fn search_docs(
    query: &str,
    dir_scope: Option<&str>,
    group_filter: Option<&str>,
    max_results: usize,
) -> (Vec<DocSearchResult>, String) {
    search_docs_scoped(query, DocSkillScope::Progguide, dir_scope, group_filter, max_results)
}

fn collect_md_files(dir: &Path, acc: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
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
