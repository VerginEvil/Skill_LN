pub mod doc_search;
pub mod embedded_skills;
pub mod functions;
pub mod resolver;
pub mod sqlite_kb;
pub mod syntax;
pub mod types;

pub use doc_search::{
    find_progguide_references_dir, find_studio_references_dir, read_doc_with_kb, search_docs,
    search_docs_in_roots, search_docs_scoped, search_docs_with_kb, DocSkillScope, MAX_OUTPUT_CHARS,
};
pub use embedded_skills::{
    check_installed_skills_sync, embedded_skills_sha256, extract_embedded_skills,
    get_embedded_file, list_embedded_files, ExtractReport, SkillSyncReport,
};
pub use functions::{all_functions, lookup_function, search_functions};
pub use resolver::{default_global_kb_db, resolve_kb_source, resolve_kb_source_with, KbSource};
pub use sqlite_kb::{
    build_kb_db, read_doc_from_db, read_doc_from_dir, read_kb_meta, search_kb_db, DocPage,
    KbBuildStats, KbMeta,
};
pub use syntax::{
    choice_sections, dal_field_hook_suffixes, dal_object_hooks, keywords, other_keywords,
    predefined_variables, program_sections, report_sections, sql_keywords, standard_defines,
    sub_sections, templates,
};
pub use types::{DalFieldHookSuffix, DocHit, DocSearchResult, FunctionEntry, SyntaxTemplate};
