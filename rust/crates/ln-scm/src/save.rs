use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use ln_eclipse_compat::admin::normalize_admin_path;
use ln_eclipse_compat::markers::{
    resolve_markers_file_path, MarkerSeverity, MarkersFile, ProblemMarker,
};
use ln_eclipse_compat::{is_workspace_locked, AdminFile};
use ln_jca::HttpClient;
use ln_model::validator::{ActivityValidator, ValidationSeverity};

use crate::build::{
    compile_component, execute_vsc, CompileDiagnostic, CompileResult, VscResult,
};
use crate::explorer::get_bde_type_info;
use crate::introspection::{resolve_online_references, OnlineValidationOptions};
use crate::scm_engine::{
    assert_not_extension_for_scm, build_activity_context_xml, checkout_component,
    component_dependency_rank, find_component_file, get_component_type_from_extension,
    is_extension_component, is_file_readonly, put_component, resolve_activity_scm_metadata,
    set_file_readonly, ScmError, VerificationReceipt,
};
use crate::xml_tree::parse_xml_to_tree;

#[derive(Debug, Clone, Default)]
pub struct SaveComponentOptions {
    pub comp_type: String,
    pub comp_name: String,
    pub source_code: Option<String>,
    pub auto_checkout: bool,
    pub strict: bool,
    pub vsc: bool,
    pub audit: bool,
    pub online_precheck: bool,
    pub no_cache: bool,
    pub check_tiv: bool,
    pub check_permissions: bool,
    pub no_dependents: bool,
    pub force: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependentCompileResult {
    pub component: String,
    pub comp_type: String,
    pub success: bool,
    pub root_file_name: String,
    pub bic_command: String,
    pub errors: Vec<CompileDiagnostic>,
    pub warnings: Vec<CompileDiagnostic>,
    pub suppressed_warnings: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveComponentResult {
    pub success: bool,
    pub component: String,
    pub comp_type: String,
    pub file_path: String,
    pub activity: String,
    pub project: String,
    pub checked_out: bool,
    pub auto_checked_out: bool,
    pub editor_save_batch_nr: u64,
    pub put_receipt: VerificationReceipt,
    pub compiled: bool,
    pub compilable: bool,
    pub compile_result: Option<CompileResult>,
    pub dependent_compiles: Vec<DependentCompileResult>,
    pub vsc_result: Option<VscResult>,
    pub audit_diagnostics: Vec<String>,
    pub pre_validate_warnings: Vec<String>,
    pub report_debug_script_path: Option<String>,
    pub markers_synced: bool,
    pub markers_notice: Option<String>,
    pub errors_count: usize,
    pub warnings_count: usize,
    pub message: String,
}

/// Returns `true` when the component type compiles via `DR_*.Compile` (`IncrementalProjectBuilderBIC`):
/// `library`, `report`, `session`, `menu`, and `table` (only when DAL source `<expression>` is non-empty).
pub fn is_compilable_component(comp_type: &str, xml_content: &str) -> bool {
    match comp_type.trim().to_ascii_lowercase().as_str() {
        "library" | "report" | "session" | "menu" => true,
        "table" => ln_model::extract_script(xml_content)
            .is_some_and(|s| !s.trim().is_empty()),
        _ => false,
    }
}

/// Writes Report Debug Script (`.rptdsrc`) in the activity folder with OS Read-Only set.
pub fn write_report_debug_script(
    report_file: &Path,
    debug_script: &str,
) -> Result<PathBuf, ScmError> {
    let rptdsrc_path = report_file.with_extension("rptdsrc");
    let _ = set_file_readonly(&rptdsrc_path, false);
    fs::write(&rptdsrc_path, debug_script)?;
    let _ = set_file_readonly(&rptdsrc_path, true);
    Ok(rptdsrc_path)
}

/// Synchronizes Eclipse `.markers` for a set of compiled `(rel_path, diagnostics, clear_base_rel)` entries
/// only when `<workspace>/.metadata/.lock` is not held.
pub fn sync_markers_safely(
    activity_dir: &Path,
    entries: &[(&str, &[CompileDiagnostic], Option<&str>)],
) -> (bool, Option<String>) {
    let (ws_opt, markers_path) = resolve_markers_file_path(activity_dir);
    if let Some(ref ws_dir) = ws_opt {
        if is_workspace_locked(ws_dir) {
            return (
                false,
                Some("Workspace .metadata/.lock is held by Eclipse; skipped .markers sync.".to_string()),
            );
        }
    }

    let act_folder = activity_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Activity");

    let mut mf = MarkersFile::load_from_path(&markers_path).unwrap_or_else(|_| MarkersFile::new());

    for (rel_path, diags, clear_base) in entries {
        if let Some(base_rel) = clear_base {
            let base_res = format!("/{act_folder}/{}", normalize_admin_path(base_rel));
            mf.clear_markers_for_resource(&base_res);
        }
        let res_path = format!("/{act_folder}/{}", normalize_admin_path(rel_path));
        let new_markers: Vec<ProblemMarker> = diags
            .iter()
            .map(|d| {
                let sev = if d.severity == "error" {
                    MarkerSeverity::Error
                } else {
                    MarkerSeverity::Warning
                };
                let (line_num, msg) = if d.is_include {
                    (1, format!("{}:{}: {}", d.source, d.line, d.message))
                } else {
                    (d.line as i32, d.message.clone())
                };
                ProblemMarker::new_ln_script_problem(
                    0,
                    &res_path,
                    &res_path,
                    line_num,
                    sev,
                    msg,
                    d.context.as_deref(),
                    None,
                )
            })
            .collect();
        mf.replace_markers_for_resource(&res_path, new_markers);
    }

    if let Err(e) = mf.save_to_path(&markers_path) {
        return (
            false,
            Some(format!("Failed to write .markers at '{}': {e}", markers_path.display())),
        );
    }

    (true, None)
}

fn fast_local_pre_validate(
    comp_type: &str,
    comp_name: &str,
    xml: &str,
) -> Result<Vec<String>, ScmError> {
    let mut warnings = Vec::new();
    let tree = parse_xml_to_tree(xml).map_err(|e| {
        ScmError::Xml(format!(
            "Local pre-validate failed for {comp_type}:{comp_name}: {e}"
        ))
    })?;

    let ctype_lower = comp_type.trim().to_ascii_lowercase();
    if matches!(
        ctype_lower.as_str(),
        "session" | "library" | "function"
    ) {
        let empty = ln_model::extract_script(xml)
            .is_none_or(|s| s.trim().is_empty());
        if empty {
            return Err(ScmError::Other(format!(
                "[PRE-VALIDATE] Aborted save for '{comp_name}' ({comp_type}): script <expression> is empty."
            )));
        }
    } else if ctype_lower == "report"
        && ln_model::extract_script(xml).is_none_or(|s| s.trim().is_empty())
    {
        warnings.push(format!(
            "[PRE-VALIDATE] Report '{comp_name}' has empty script <expression>; saving layout-only report."
        ));
    }

    if ctype_lower == "label" {
        for variant in tree.find_all("LabelVariant") {
            let ctx = variant.child_text("context").unwrap_or("").trim();
            if ctx.is_empty() {
                return Err(ScmError::Other(format!(
                    "[PRE-VALIDATE] Label '{comp_name}' has a <LabelVariant> missing <context>."
                )));
            }
            let kw = variant.child_text("keyword").unwrap_or("").trim();
            if !kw.is_empty()
                && (kw.chars().count() > 10 || kw.chars().any(|c| c.is_ascii_lowercase()))
            {
                return Err(ScmError::Other(format!(
                    "[PRE-VALIDATE] Label '{comp_name}' keyword '{kw}' must be uppercase and <= 10 chars."
                )));
            }
            if let Some(len_str) = variant.child_text("length") {
                let len_val = len_str.trim().parse::<usize>().map_err(|_| {
                    ScmError::Other(format!(
                        "[PRE-VALIDATE] Label '{comp_name}' has non-numeric <length> '{len_str}'."
                    ))
                })?;
                let desc_len = variant
                    .child_text("description")
                    .map(|d| d.chars().count())
                    .unwrap_or(0);
                if len_val < desc_len {
                    return Err(ScmError::Other(format!(
                        "[PRE-VALIDATE] Label '{comp_name}' <length> ({len_val}) is shorter than description length ({desc_len})."
                    )));
                }
            }
        }
    }

    if ctype_lower == "domain" {
        let mut is_enum_domain = false;
        if let Some(dt_str) = tree.find_text("nativeDataType") {
            let dt = dt_str.trim();
            if !dt.is_empty() {
                let parsed_dt = dt.parse::<i64>().ok();
                let valid = parsed_dt.is_some_and(|n| ln_model::VALID_DATATYPES.contains(&n));
                if !valid {
                    return Err(ScmError::Other(format!(
                        "[PRE-VALIDATE] Domain '{comp_name}' has invalid <nativeDataType> '{dt}'."
                    )));
                }
                is_enum_domain = parsed_dt == Some(7);
            }
        }
        let mut has_total_digits_facet = false;
        let mut has_max_length_facet = false;
        for facet in tree.find_all("Facet") {
            let ftype = facet.child_text("type").unwrap_or("").trim();
            if ftype.eq_ignore_ascii_case("totalDigits") {
                has_total_digits_facet = true;
                let val_t = facet.child_text("value").unwrap_or("").trim();
                if val_t.is_empty() || !val_t.parse::<usize>().is_ok_and(|n| n > 0) {
                    return Err(ScmError::Other(format!(
                        "[PRE-VALIDATE] Domain '{comp_name}' has invalid <Facet><type>totalDigits</type> value '{val_t}'."
                    )));
                }
            } else if ftype.eq_ignore_ascii_case("maxLength") {
                has_max_length_facet = true;
            }
        }
        if is_enum_domain {
            if has_max_length_facet {
                return Err(ScmError::Other(format!(
                    "[PRE-VALIDATE] Enum domain '{comp_name}' (nativeDatatype=7) must use <Facet><type>totalDigits</type>, not maxLength."
                )));
            }
            if !has_total_digits_facet && tree.find_text("totalDigits").is_none() {
                return Err(ScmError::Other(format!(
                    "[PRE-VALIDATE] Enum domain '{comp_name}' (nativeDatatype=7) missing required <Facet><type>totalDigits</type>."
                )));
            }
        }
        if let Some(td) = tree.find_text("totalDigits") {
            let td_t = td.trim();
            if !td_t.is_empty() && td_t.parse::<usize>().is_err() {
                return Err(ScmError::Other(format!(
                    "[PRE-VALIDATE] Domain '{comp_name}' has invalid <totalDigits> '{td_t}'."
                )));
            }
        }
    }

    if ctype_lower == "table" && !is_compilable_component(&ctype_lower, xml) {
        warnings.push("Table has empty DAL source; validated metadata via Put only.".to_string());
    }

    Ok(warnings)
}

async fn run_online_precheck(
    client: &HttpClient,
    activity_dir: &Path,
    target_file: &Path,
    strict: bool,
    no_cache: bool,
    check_tiv: bool,
    check_permissions: bool,
) -> Result<Vec<String>, ScmError> {
    let resolved = resolve_online_references(
        client,
        activity_dir,
        &OnlineValidationOptions {
            no_cache,
            check_tiv,
            check_permissions,
            target_files: vec![target_file.to_path_buf()],
            ..Default::default()
        },
    )
    .await?;

    let mut validator = ActivityValidator::new(activity_dir.to_path_buf(), strict, false);
    validator.set_scope(Vec::new(), vec![target_file.to_path_buf()]);
    validator.set_online_labels(resolved.labels);
    validator.set_online_domains(resolved.domains);
    if !resolved.components.is_empty() {
        validator.set_online_components(resolved.components);
    }
    validator.run();

    let mut warns = Vec::new();
    let mut errs = Vec::new();
    for msg in resolved.diagnostics {
        if strict || msg.starts_with("[PERMISSION]") {
            errs.push(msg);
        } else {
            warns.push(msg);
        }
    }
    for d in &validator.report.diagnostics {
        let line = format!("{}:{}: {}", d.file_path, d.line, d.message);
        match d.severity {
            ValidationSeverity::Error => errs.push(line),
            ValidationSeverity::Warning => {
                if strict {
                    errs.push(line);
                } else {
                    warns.push(line);
                }
            }
        }
    }

    if !errs.is_empty() {
        return Err(ScmError::Other(format!(
            "[ONLINE_PRECHECK] Aborted save due to {} validation issue(s):\n  {}",
            errs.len(),
            errs.join("\n  ")
        )));
    }
    Ok(warns)
}

fn script_references_function(script: &str, func_name: &str) -> bool {
    let target = func_name.trim().to_ascii_lowercase();
    let target_no_i = target.strip_prefix('i').unwrap_or(&target);
    let target_with_i = if target.starts_with('i') {
        target.clone()
    } else {
        format!("i{target}")
    };

    for raw_line in script.lines() {
        let trimmed = raw_line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("#include") {
            let token = rest
                .trim()
                .trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | ' ' | '\t'))
                .trim_end_matches(".fnc")
                .trim_end_matches(".h")
                .trim();
            if token == target || token == target_no_i || token == target_with_i {
                return true;
            }
        }
    }
    false
}

fn find_function_dependents(activity_dir: &Path, func_name: &str) -> Vec<(String, String, PathBuf)> {
    let mut deps = Vec::new();

    fn walk(dir: &Path, func_name: &str, out: &mut Vec<(String, String, PathBuf)>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if !name.starts_with('.') {
                        walk(&p, func_name, out);
                    }
                }
                continue;
            }
            if is_extension_component(&p.to_string_lossy()) {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{}", e.to_ascii_lowercase()))
                .unwrap_or_default();
            let Some(ctype) = get_component_type_from_extension(&ext) else {
                continue;
            };
            if !matches!(ctype.as_str(), "library" | "session" | "report" | "table" | "menu") {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(xml) = fs::read_to_string(&p) else {
                continue;
            };
            if !is_compilable_component(&ctype, &xml) {
                continue;
            }
            if let Some(script) = ln_model::extract_script(&xml) {
                if script_references_function(&script, func_name) {
                    out.push((ctype, stem.to_string(), p));
                }
            }
        }
    }

    walk(activity_dir, func_name, &mut deps);
    deps.sort_by(|a, b| {
        component_dependency_rank(&a.0)
            .cmp(&component_dependency_rank(&b.0))
            .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
    });
    deps
}

/// Executes full Eclipse `Ctrl+S` save-build parity on a single standard TDE component:
/// `ADR 0006 Check -> Read-Only Guardrail / Optional CheckOut -> Optional Inject ->`
/// `Fast Local Pre-Validate + <editorSaveBatchNr> -> DR_*.Put ->`
/// `DR_*.Compile (5 compilable types) + .rptdsrc / .fnc Dependents ->`
/// `Lock-Safe .markers Sync -> Optional VSC`.
pub async fn save_component(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
    opts: &SaveComponentOptions,
) -> Result<SaveComponentResult, ScmError> {
    let comp_type = opts.comp_type.trim().to_ascii_lowercase();
    let comp_name = opts.comp_name.trim().to_string();

    // 1. ADR 0006 Hard-Block before any disk or BDE action
    assert_not_extension_for_scm(&comp_name, &comp_type)?;

    if get_bde_type_info(&comp_type).is_none() {
        return Err(ScmError::Other(format!(
            "Unsupported component type '{comp_type}'"
        )));
    }

    let meta = resolve_activity_scm_metadata(activity_dir);
    let act_name = if !meta.task_name.is_empty() {
        meta.task_name.clone()
    } else {
        activity_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Activity")
            .to_string()
    };
    let dev_cp = if !meta.task_context.is_empty() {
        meta.task_context.clone()
    } else {
        format!("{project_name}_dev")
    };
    let _ctx_xml = build_activity_context_xml(
        &act_name,
        &meta.base_vrc,
        &dev_cp,
        Some(&meta.label_uuid),
        &meta.task_description,
        None,
    );

    // 2. Read-Only SCM Guardrail & opt-in --auto-checkout
    let mut target_opt = find_component_file(activity_dir, &comp_name, &comp_type);
    let admin_path = activity_dir.join(".admin");
    let admin_loaded = AdminFile::load_from_path(&admin_path).unwrap_or_default();
    let admin_says_ro = target_opt
        .as_ref()
        .and_then(|p| p.strip_prefix(activity_dir).ok())
        .map(|r| normalize_admin_path(&r.to_string_lossy()))
        .and_then(|rel| admin_loaded.get(&rel))
        .is_some_and(|entry| !entry.is_checked_out && !entry.is_created);
    let disk_ro = target_opt.as_ref().is_some_and(|p| is_file_readonly(p));

    let mut auto_checked_out = false;
    if target_opt.is_none() || disk_ro || admin_says_ro {
        if opts.auto_checkout {
            let co = checkout_component(
                client,
                &comp_type,
                &comp_name,
                activity_dir,
                project_name,
                None,
                Some(&dev_cp),
            )
            .await?;
            target_opt = Some(co.path);
            auto_checked_out = true;
        } else if target_opt.is_none() {
            return Err(ScmError::FileNotFound(format!(
                "Component file not found for '{comp_name}' ({comp_type}) in {:?}",
                activity_dir
            )));
        } else {
            return Err(ScmError::ReadOnlyComponent(comp_name));
        }
    }

    let target_file = target_opt.ok_or_else(|| {
        ScmError::FileNotFound(format!(
            "Component file not found for '{comp_name}' ({comp_type})"
        ))
    })?;

    if !opts.force {
        crate::scm_engine::assert_no_multi_activity_drift(&target_file)?;
    }

    // 3. Optional 4GL source injection
    if let Some(ref src_code) = opts.source_code {
        let existing = fs::read_to_string(&target_file)?;
        let injected = ln_model::inject_script(&existing, src_code)
            .map_err(|e| ScmError::Other(format!("Failed to inject source into '{comp_name}': {e}")))?;
        fs::write(&target_file, injected)?;
    }

    // 4. Fast local structural pre-validation + <editorSaveBatchNr> + Single-Line compacting
    let raw_xml = fs::read_to_string(&target_file)?;
    let mut pre_validate_warnings = fast_local_pre_validate(&comp_type, &comp_name, &raw_xml)?;
    let (stamped_xml, batch_nr) = ln_model::increment_editor_save_batch_nr(&raw_xml);
    fs::write(&target_file, &stamped_xml)?;

    // Optional --audit
    let mut audit_diagnostics = Vec::new();
    if opts.audit {
        let script_or_xml = ln_model::extract_script(&stamped_xml).unwrap_or_else(|| stamped_xml.clone());
        let diags = ln_linter::audit_content(
            &script_or_xml,
            &target_file.to_string_lossy(),
            false,
            None,
        );
        let mut blocking = Vec::new();
        for d in diags {
            let formatted = format!("[{:?}] Line {}: {} ({})", d.severity, d.line, d.message, d.code);
            audit_diagnostics.push(formatted.clone());
            let is_err = matches!(d.severity, ln_linter::Severity::Error);
            let is_warn = matches!(d.severity, ln_linter::Severity::Warning);
            if is_err || (opts.strict && is_warn) {
                blocking.push(formatted);
            }
        }
        if !blocking.is_empty() {
            return Err(ScmError::Other(format!(
                "[AUDIT_4GL] Aborted save for '{comp_name}' with {} blocking finding(s):\n  {}",
                blocking.len(),
                blocking.join("\n  ")
            )));
        }
    }

    // Optional --online-precheck
    if opts.online_precheck {
        let online_warns = run_online_precheck(
            client,
            activity_dir,
            &target_file,
            opts.strict,
            opts.no_cache,
            opts.check_tiv,
            opts.check_permissions,
        )
        .await?;
        pre_validate_warnings.extend(online_warns);
    }

    // 5. DR_*.Put to Activity VRC (preserving CheckedOut)
    let put_receipt = put_component(
        client,
        &comp_type,
        &comp_name,
        activity_dir,
        project_name,
        None,
        Some(&dev_cp),
    )
    .await?;

    // 6. Server DR_*.Compile for compilable types
    let compilable = is_compilable_component(&comp_type, &stamped_xml);
    let mut compile_result: Option<CompileResult> = None;
    let mut compiled = false;
    let mut report_debug_script_path: Option<String> = None;

    let rel_path = target_file
        .strip_prefix(activity_dir)
        .unwrap_or(&target_file)
        .to_string_lossy()
        .replace('\\', "/");

    let mut marker_updates: Vec<(String, Vec<CompileDiagnostic>, Option<String>)> = Vec::new();

    if compilable {
        let cr = compile_component(
            client,
            &comp_type,
            &comp_name,
            project_name,
            Some(activity_dir),
            true,
        )
        .await?;
        compiled = true;

        if comp_type == "report" {
            if let Some(ref dbg_src) = cr.report_debug_script {
                let rptdsrc_path = write_report_debug_script(&target_file, dbg_src)?;
                let dbg_rel = rptdsrc_path
                    .strip_prefix(activity_dir)
                    .unwrap_or(&rptdsrc_path)
                    .to_string_lossy()
                    .replace('\\', "/");
                report_debug_script_path = Some(rptdsrc_path.to_string_lossy().to_string());
                marker_updates.push((dbg_rel, cr.diagnostics.clone(), Some(rel_path.clone())));
            } else {
                marker_updates.push((rel_path.clone(), cr.diagnostics.clone(), None));
            }
        } else {
            marker_updates.push((rel_path.clone(), cr.diagnostics.clone(), None));
        }

        compile_result = Some(cr);
    } else {
        // Metadata-only save clears any stale markers on this resource
        marker_updates.push((rel_path.clone(), Vec::new(), None));
    }

    // 7. Dependent rebuilds when saving a .fnc include function
    let mut dependent_compiles = Vec::new();
    if comp_type == "function" && !opts.no_dependents {
        let dependents = find_function_dependents(activity_dir, &comp_name);
        for (dep_type, dep_name, dep_path) in dependents {
            let dep_cr = compile_component(
                client,
                &dep_type,
                &dep_name,
                project_name,
                Some(activity_dir),
                true,
            )
            .await?;
            let dep_rel = dep_path
                .strip_prefix(activity_dir)
                .unwrap_or(&dep_path)
                .to_string_lossy()
                .replace('\\', "/");
            marker_updates.push((dep_rel, dep_cr.diagnostics.clone(), None));
            dependent_compiles.push(DependentCompileResult {
                component: dep_name,
                comp_type: dep_type,
                success: dep_cr.success,
                root_file_name: dep_cr.root_file_name,
                bic_command: dep_cr.bic_command,
                errors: dep_cr.errors,
                warnings: dep_cr.warnings,
                suppressed_warnings: dep_cr.suppressed_warnings,
            });
        }
    }

    // 8. Lock-safe .markers synchronization
    let marker_refs: Vec<(&str, &[CompileDiagnostic], Option<&str>)> = marker_updates
        .iter()
        .map(|(r, d, clr)| (r.as_str(), d.as_slice(), clr.as_deref()))
        .collect();
    let (markers_synced, markers_notice) = sync_markers_safely(activity_dir, &marker_refs);

    // 9. Aggregate error & warning counts
    let primary_errors = compile_result.as_ref().map(|c| c.errors.len()).unwrap_or(0);
    let primary_warnings = compile_result.as_ref().map(|c| c.warnings.len()).unwrap_or(0);
    let dep_errors: usize = dependent_compiles.iter().map(|d| d.errors.len()).sum();
    let dep_warnings: usize = dependent_compiles.iter().map(|d| d.warnings.len()).sum();
    let errors_count = primary_errors + dep_errors;
    let warnings_count = primary_warnings + dep_warnings;

    // 10. Opt-in VSC after 0-error compile
    let vsc_result = if opts.vsc && errors_count == 0 {
        Some(execute_vsc(client, &comp_type, &comp_name, project_name, Some(activity_dir)).await?)
    } else {
        None
    };

    let vsc_ok = vsc_result.as_ref().is_none_or(|v| v.passed);
    let success = errors_count == 0 && vsc_ok && (!opts.strict || warnings_count == 0);

    let message = if success {
        if compiled {
            format!(
                "Saved & compiled {comp_type}:{comp_name} on Activity VRC (CheckedOut preserved; errors=0, warnings={warnings_count})."
            )
        } else {
            format!(
                "Saved & validated metadata {comp_type}:{comp_name} on Activity VRC via Put (CheckedOut preserved)."
            )
        }
    } else if errors_count > 0 {
        format!(
            "Saved {comp_type}:{comp_name} on disk & Activity VRC, but compilation failed with {errors_count} error(s) and {warnings_count} warning(s)."
        )
    } else if !vsc_ok {
        format!("Saved & compiled {comp_type}:{comp_name}, but VSC reported blocking violations.")
    } else {
        format!("Saved {comp_type}:{comp_name}, failed --strict due to {warnings_count} warning(s).")
    };

    Ok(SaveComponentResult {
        success,
        component: comp_name,
        comp_type,
        file_path: target_file.to_string_lossy().to_string(),
        activity: act_name,
        project: project_name.to_string(),
        checked_out: true,
        auto_checked_out,
        editor_save_batch_nr: batch_nr,
        put_receipt,
        compiled,
        compilable,
        compile_result,
        dependent_compiles,
        vsc_result,
        audit_diagnostics,
        pre_validate_warnings,
        report_debug_script_path,
        markers_synced,
        markers_notice,
        errors_count,
        warnings_count,
        message,
    })
}
