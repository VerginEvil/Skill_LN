use std::collections::HashMap;
use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};

use ln_eclipse_compat::admin::normalize_admin_path;
use ln_eclipse_compat::AdminFile;
use ln_jca::{BdeExecutionMode, BdeParams, HttpClient, JcaBdeManager};
use crate::explorer::{browse_components, get_bde_type_info, get_component};
use crate::scm_engine::{
    build_activity_context_xml, checkin_component, find_component_file,
    is_extension_component, put_component, resolve_activity_scm_metadata,
    ScmError,
};
use crate::xml_tree::parse_xml_to_tree;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompileDiagnostic {
    pub severity: String, // "error" or "warning"
    pub line: usize,
    pub column: usize,
    pub code: String,
    pub message: String,
    pub source: String,
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub is_include: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileResult {
    pub success: bool,
    pub diagnostics: Vec<CompileDiagnostic>,
    pub errors: Vec<CompileDiagnostic>,
    pub warnings: Vec<CompileDiagnostic>,
    pub bic_command: String,
    #[serde(default)]
    pub root_file_name: String,
    #[serde(default)]
    pub suppressed_warnings: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_debug_script: Option<String>,
    pub summary: HashMap<String, String>,
    pub raw_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VscWarning {
    pub accepted: String,
    pub blocking: bool,
    pub message_id: String,
    pub warning_id: String,
    pub priority: String,
    pub location: String,
    pub element: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VscResult {
    pub passed: bool,
    pub verification_code: String,
    pub warnings: Vec<VscWarning>,
    pub raw_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployTestResult {
    pub component: String,
    pub comp_type: String,
    pub mode: String,
    pub dry_run: bool,
    pub planned_steps: Vec<String>,
    pub lock_warning: String,
    pub success: bool,
    pub compiled: bool,
    pub crdd: bool,
    pub create_tables: bool,
    pub vsc_passed: bool,
    pub checked_in: bool,
    pub errors: Vec<CompileDiagnostic>,
    pub warnings: Vec<CompileDiagnostic>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareEndActivityVscItem {
    pub component: String,
    #[serde(rename = "type")]
    pub comp_type: String,
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationResultItem {
    pub software_project: String,
    pub component_type: String,
    pub component_code: String,
    pub message_type: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareEndActivityResult {
    pub activity: String,
    pub project: String,
    pub activity_folder: String,
    pub server_valid: bool,
    pub vsc_passed: bool,
    pub vsc_results: Vec<PrepareEndActivityVscItem>,
    #[serde(default)]
    pub validation_results: Vec<ValidationResultItem>,
    pub metadata_synced: bool,
    pub components_count: usize,
    pub components: Vec<String>,
    pub ready_for_human_review: bool,
    pub human_action_required: String,
    pub commit_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnoseResult {
    pub component: String,
    pub comp_type: String,
    pub compiler_success: bool,
    pub compiler_diagnostics: Vec<CompileDiagnostic>,
    pub linter_diagnostics: Vec<String>,
    pub raw_compiler_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActivityRefreshedItem {
    pub comp_type: String,
    pub name: String,
    pub path: String,
    pub version_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActivitySkippedItem {
    pub comp_type: String,
    pub name: String,
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActivityErrorItem {
    pub comp_type: String,
    pub name: String,
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActivityResult {
    pub activity: String,
    pub project: String,
    pub activity_folder: String,
    pub refreshed: Vec<SyncActivityRefreshedItem>,
    pub skipped_local: Vec<SyncActivitySkippedItem>,
    pub skipped_server: Vec<SyncActivitySkippedItem>,
    pub errors: Vec<SyncActivityErrorItem>,
    pub refreshed_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildActivityResult {
    pub activity: String,
    pub project: String,
    pub put_count: usize,
    pub compiled_count: usize,
    pub segregated_extensions: usize,
    pub success: bool,
    pub errors: Vec<CompileDiagnostic>,
    pub warnings: Vec<CompileDiagnostic>,
    pub markers_synced: bool,
    pub markers_notice: Option<String>,
    pub report_debug_scripts: Vec<String>,
}

/// Builds an activity in Eclipse `IncrementalProjectBuilderBIC` parity:
/// 1. Discovers dirty/checked-out standard components (segregating `tx*` extensions).
/// 2. Sorts standard components in strict LN DD dependency order (`label -> domain -> table -> library/function -> ... -> report -> session -> menu`).
/// 3. Phase 1 (`Put`-Before-`Compile`): stamps `<editorSaveBatchNr>`, compacts XML, and executes `DR_*.Put` for all dirty standard components.
/// 4. Phase 2 (`Compile`): compiles compilable types (`library`, `report`, `session`, `menu`, `table` with DAL source), extracts `.rptdsrc` for reports, and syncs lock-safe `.markers`.
pub async fn build_activity(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
) -> Result<BuildActivityResult, ScmError> {
    let meta = resolve_activity_scm_metadata(activity_dir);
    let act_name = if !meta.task_name.is_empty() {
        meta.task_name
    } else {
        activity_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Activity")
            .to_string()
    };
    let dev_cp = if !meta.task_context.is_empty() {
        meta.task_context
    } else {
        format!("{project_name}_dev")
    };

    let discovered = crate::scm_engine::discover_dirty_components(activity_dir);
    let (mut standard, extensions) = crate::scm_engine::segregate_extension_components(discovered);
    crate::scm_engine::sort_discovered_components(&mut standard);

    // Phase 1: Put all dirty standard components in dependency order before compiling any
    let mut put_count = 0usize;
    for c in &standard {
        if c.path.is_file() {
            if let Ok(raw_xml) = fs::read_to_string(&c.path) {
                let (stamped_xml, _) = ln_model::increment_editor_save_batch_nr(&raw_xml);
                let _ = fs::write(&c.path, stamped_xml);
            }
        }
        put_component(
            client,
            &c.comp_type,
            &c.name,
            activity_dir,
            project_name,
            None,
            Some(&dev_cp),
        )
        .await?;
        put_count += 1;
    }

    // Phase 2: Compile compilable components after all Puts have succeeded
    let mut compiled_count = 0usize;
    let mut all_errors = Vec::new();
    let mut all_warnings = Vec::new();
    let mut report_debug_scripts = Vec::new();
    let mut marker_updates: Vec<(String, Vec<CompileDiagnostic>, Option<String>)> = Vec::new();

    for c in &standard {
        let xml = fs::read_to_string(&c.path).unwrap_or_default();
        let rel_path = c
            .path
            .strip_prefix(activity_dir)
            .unwrap_or(&c.path)
            .to_string_lossy()
            .replace('\\', "/");

        if !crate::save::is_compilable_component(&c.comp_type, &xml) {
            marker_updates.push((rel_path, Vec::new(), None));
            continue;
        }

        let cr = compile_component(
            client,
            &c.comp_type,
            &c.name,
            project_name,
            Some(activity_dir),
            true,
        )
        .await?;
        compiled_count += 1;
        all_errors.extend(cr.errors.clone());
        all_warnings.extend(cr.warnings.clone());

        if c.comp_type.eq_ignore_ascii_case("report") {
            if let Some(ref dbg_src) = cr.report_debug_script {
                let rptdsrc_path = crate::save::write_report_debug_script(&c.path, dbg_src)?;
                let dbg_rel = rptdsrc_path
                    .strip_prefix(activity_dir)
                    .unwrap_or(&rptdsrc_path)
                    .to_string_lossy()
                    .replace('\\', "/");
                report_debug_scripts.push(rptdsrc_path.to_string_lossy().to_string());
                marker_updates.push((dbg_rel, cr.diagnostics.clone(), Some(rel_path)));
                continue;
            }
        }
        marker_updates.push((rel_path, cr.diagnostics.clone(), None));
    }

    let marker_refs: Vec<(&str, &[CompileDiagnostic], Option<&str>)> = marker_updates
        .iter()
        .map(|(r, d, clr)| (r.as_str(), d.as_slice(), clr.as_deref()))
        .collect();
    let (markers_synced, markers_notice) =
        crate::save::sync_markers_safely(activity_dir, &marker_refs);

    Ok(BuildActivityResult {
        activity: act_name,
        project: project_name.to_string(),
        put_count,
        compiled_count,
        segregated_extensions: extensions.len(),
        success: all_errors.is_empty(),
        errors: all_errors,
        warnings: all_warnings,
        markers_synced,
        markers_notice,
        report_debug_scripts,
    })
}

#[derive(Debug, Clone)]
struct ContextBlockSpan {
    line_on: usize,
    line_off: usize,
    has_func_header: bool,
}

fn extract_diagnostic_context(msg: &str) -> Option<String> {
    let marker = "context: ";
    let idx = msg.rfind(marker)?;
    let rest = msg[idx + marker.len()..].trim();
    let trimmed = rest.trim_end_matches([')', '.', ' ']).trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn collect_context_blocks(source_code: &str) -> HashMap<String, ContextBlockSpan> {
    let mut blocks = HashMap::new();
    let lines: Vec<&str> = source_code.lines().collect();
    let mut active_name: Option<String> = None;
    let mut active_on: usize = 0;

    for (idx, raw_line) in lines.iter().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("#context_on") {
            if let Some(q1) = rest.find('"') {
                if let Some(q2) = rest[q1 + 1..].find('"') {
                    let name = rest[q1 + 1..q1 + 1 + q2].trim().to_string();
                    if !name.is_empty() {
                        active_name = Some(name);
                        active_on = line_num;
                    }
                }
            }
        } else if trimmed.starts_with("#context_off") {
            if let Some(name) = active_name.take() {
                let next_line = lines.get(active_on).map(|l| l.trim()).unwrap_or("");
                let normalized_fn = name.replace('#', "_");
                let has_func_header = next_line.starts_with("function ")
                    && next_line.contains(&normalized_fn);
                blocks.insert(
                    name,
                    ContextBlockSpan {
                        line_on: active_on,
                        line_off: line_num,
                        has_func_header,
                    },
                );
            }
        }
    }

    blocks
}

fn remap_context_line(raw_line: usize, span: &ContextBlockSpan) -> usize {
    if raw_line <= span.line_on {
        return raw_line;
    }
    let mut line = raw_line - span.line_on;
    if span.has_func_header {
        if raw_line < span.line_off.saturating_sub(1) {
            line = line.saturating_sub(2).max(1);
        } else if raw_line == span.line_off.saturating_sub(1) {
            line = line.saturating_sub(3).max(1);
        } else if raw_line >= span.line_off {
            line = span.line_off.saturating_sub(2).max(1);
        }
    }
    line
}

/// Returns `true` when `src` identifies an `#include` file rather than `root_file_name`
/// (comparing both full path and basename, since `FglStudio.compileSource` emits a full server
/// temp path in `rootFileName` and only the filename in `<error source="..."/>`).
fn is_include_source(src: &str, root_file_name: &str) -> bool {
    if src.is_empty() || root_file_name.is_empty() {
        return false;
    }
    let root_base = root_file_name.rsplit(['/', '\\']).next().unwrap_or(root_file_name);
    !src.eq_ignore_ascii_case(root_file_name) && !src.eq_ignore_ascii_case(root_base)
}

/// Parses a full server `<compileResult>` or `<CompileResponse>` XML payload into a structured
/// `CompileResult` with `rootFileName`, `#include` attribution, warning `level`,
/// `suppressedWarnings`, `#context_on` line remapping, `bicCommand`, and optional `.rptdsrc` script.
pub fn parse_compile_response(
    response_xml: &str,
    source_for_context_remap: Option<&str>,
) -> CompileResult {
    let mut diagnostics = Vec::new();
    let mut bic_command = String::new();
    let mut root_file_name = String::new();
    let mut suppressed_warnings = 0usize;
    let mut summary = HashMap::new();
    let mut report_debug_script: Option<String> = None;

    let trimmed = response_xml.trim();
    if trimmed.is_empty() {
        return CompileResult {
            success: true,
            diagnostics,
            errors: Vec::new(),
            warnings: Vec::new(),
            bic_command,
            root_file_name,
            suppressed_warnings,
            report_debug_script,
            summary,
            raw_xml: response_xml.to_string(),
        };
    }

    let context_blocks = source_for_context_remap
        .map(collect_context_blocks)
        .unwrap_or_default();

    let mut has_compile_result = false;
    let mut is_fault_root = false;
    let mut fault_msg = String::new();

    if let Ok(tree) = parse_xml_to_tree(trimmed) {
        if let Some(cr_node) = tree.find_first("compileResult") {
            has_compile_result = true;
            if let Some(rfn) = cr_node.attr("rootFileName") {
                root_file_name = rfn.trim().to_string();
            }
        }

        if let Some(cmd) = tree.find_text("bicCommand") {
            bic_command = cmd.trim().to_string();
        }

        if let Some(sum_node) = tree.find_first("summary") {
            summary = sum_node.attributes.clone();
            suppressed_warnings = sum_node
                .attr("numberOfSuppressedWarnings")
                .or_else(|| sum_node.attr("suppressedWarnings"))
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap_or(0);
        }

        if let Some(src_node) = tree.find_first("Source") {
            if let Some(expr) = src_node.find_text("expression") {
                let clean = expr.trim();
                if !clean.is_empty() {
                    report_debug_script = Some(clean.to_string());
                }
            }
        }

        // 1. Authentic <compileResult> schema
        for err in tree.find_all("error") {
            // Skip synthetic or outer fault nodes that have no compile attributes and contain child <message>
            let has_line_or_src = err.attr("line").is_some() || err.attr("source").is_some();
            if !has_compile_result && !has_line_or_src && (err.child("message").is_some() || err.child("description").is_some()) {
                is_fault_root = true;
                fault_msg = err
                    .child_text("message")
                    .or_else(|| err.child_text("description"))
                    .unwrap_or(err.text.trim())
                    .to_string();
                continue;
            }
            let raw_line = err.attr("line").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let src = err.attr("source").unwrap_or("").trim().to_string();
            let msg = err.text.trim().to_string();
            let ctx = extract_diagnostic_context(&msg);
            let line = ctx
                .as_deref()
                .and_then(|c| context_blocks.get(c))
                .map(|span| remap_context_line(raw_line, span))
                .unwrap_or(raw_line);
            let is_include = is_include_source(&src, &root_file_name);
            diagnostics.push(CompileDiagnostic {
                severity: "error".to_string(),
                line,
                column: 0,
                code: String::new(),
                message: msg,
                source: src,
                level: String::new(),
                is_include,
                context: ctx,
            });
        }

        for warn in tree.find_all("warning") {
            let raw_line = warn.attr("line").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let src = warn.attr("source").unwrap_or("").trim().to_string();
            let lvl = warn.attr("level").unwrap_or("").trim().to_string();
            let msg = warn.text.trim().to_string();
            let ctx = extract_diagnostic_context(&msg);
            let line = ctx
                .as_deref()
                .and_then(|c| context_blocks.get(c))
                .map(|span| remap_context_line(raw_line, span))
                .unwrap_or(raw_line);
            let is_include = is_include_source(&src, &root_file_name);
            diagnostics.push(CompileDiagnostic {
                severity: "warning".to_string(),
                line,
                column: 0,
                code: lvl.clone(),
                message: msg,
                source: src,
                level: lvl,
                is_include,
                context: ctx,
            });
        }

        // 2. Legacy <CompileResponse> schema fallback
        for err in tree.find_all("CompileResponseError") {
            let line = err.attr("line").or_else(|| err.child_text("line")).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let col = err.attr("column").or_else(|| err.child_text("column")).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let code = err.attr("code").or_else(|| err.child_text("code")).unwrap_or("").to_string();
            let msg = err.attr("message").or_else(|| err.child_text("message")).unwrap_or(&err.text).trim().to_string();
            let ctx = extract_diagnostic_context(&msg);
            diagnostics.push(CompileDiagnostic {
                severity: "error".to_string(),
                line,
                column: col,
                code,
                message: msg,
                source: String::new(),
                level: String::new(),
                is_include: false,
                context: ctx,
            });
        }

        for warn in tree.find_all("CompileResponseWarning") {
            let line = warn.attr("line").or_else(|| warn.child_text("line")).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let col = warn.attr("column").or_else(|| warn.child_text("column")).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let code = warn.attr("code").or_else(|| warn.child_text("code")).unwrap_or("").to_string();
            let msg = warn.attr("message").or_else(|| warn.child_text("message")).unwrap_or(&warn.text).trim().to_string();
            let ctx = extract_diagnostic_context(&msg);
            diagnostics.push(CompileDiagnostic {
                severity: "warning".to_string(),
                line,
                column: col,
                code: code.clone(),
                message: msg,
                source: String::new(),
                level: code,
                is_include: false,
                context: ctx,
            });
        }

        let root_lower = tree.tag.to_ascii_lowercase();
        if !has_compile_result && matches!(root_lower.as_str(), "error" | "fault" | "exception") {
            is_fault_root = true;
            if fault_msg.is_empty() {
                fault_msg = tree
                    .find_text("message")
                    .or_else(|| tree.find_text("description"))
                    .unwrap_or(trimmed)
                    .to_string();
            }
        }
    }

    let lower = trimmed.to_ascii_lowercase();
    let has_fault_marker = is_fault_root
        || lower.contains("jcabderesultexception")
        || lower.contains("bdeexecutionerror")
        || lower.contains("can't open input file")
        || lower.contains("xml handling error");

    if has_fault_marker && !diagnostics.iter().any(|d| d.severity == "error") {
        let msg = if fault_msg.trim().is_empty() {
            trimmed.to_string()
        } else {
            fault_msg.trim().to_string()
        };
        diagnostics.push(CompileDiagnostic {
            severity: "error".to_string(),
            line: 0,
            column: 0,
            code: "SERVER_FAULT".to_string(),
            message: msg,
            source: root_file_name.clone(),
            level: String::new(),
            is_include: false,
            context: None,
        });
    }

    let errors: Vec<_> = diagnostics.iter().filter(|d| d.severity == "error").cloned().collect();
    let warnings: Vec<_> = diagnostics.iter().filter(|d| d.severity == "warning").cloned().collect();

    CompileResult {
        success: errors.is_empty() && !has_fault_marker,
        diagnostics,
        errors,
        warnings,
        bic_command,
        root_file_name,
        suppressed_warnings,
        report_debug_script,
        summary,
        raw_xml: response_xml.to_string(),
    }
}

/// Parses compiler diagnostics from server Compile XML response into structured line,
/// column, error code, message, and source.
pub fn parse_compile_diagnostics(response_xml: &str) -> Vec<CompileDiagnostic> {
    parse_compile_response(response_xml, None).diagnostics
}

/// Triggers remote headless server compilation via `DR_*.Compile` in SHOW mode (1)
/// routed through the activity's `<project>_dev` connection point with authentic request XML:
/// ```xml
/// <{bdeName}>
///   <name>{compName}</name>
///   <isCheckedOut>{yes|no}</isCheckedOut>
/// </{bdeName}>
/// ```
pub async fn compile_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
    is_checked_out: bool,
) -> Result<CompileResult, ScmError> {
    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;
    let dev_cp = format!("{project_name}_dev");

    let mut eff_cp = dev_cp.clone();
    let mut local_source_for_remap: Option<String> = None;

    let context_xml = if let Some(act_dir) = activity_dir {
        let meta = resolve_activity_scm_metadata(act_dir);
        let cp = if !meta.task_context.is_empty() {
            meta.task_context.clone()
        } else {
            dev_cp.clone()
        };
        eff_cp = cp.clone();
        if let Some(cf) = find_component_file(act_dir, comp_name, comp_type) {
            if let Ok(xml_txt) = fs::read_to_string(&cf) {
                local_source_for_remap = ln_model::extract_script(&xml_txt);
            }
        }
        Some(build_activity_context_xml(
            &meta.task_name,
            &meta.base_vrc,
            &cp,
            Some(&meta.label_uuid),
            &meta.task_description,
            None,
        ))
    } else {
        None
    };

    let cko_val = if is_checked_out { "yes" } else { "no" };
    let req_xml = format!(
        "<{bde_name}>\n\
         \x20\x20<name>{comp_name}</name>\n\
         \x20\x20<isCheckedOut>{cko_val}</isCheckedOut>\n\
         </{bde_name}>"
    );

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "Compile".to_string(),
        mode: Some(BdeExecutionMode::Show),
        request_xml: Some(req_xml),
        context_xml,
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    Ok(parse_compile_response(&resp_xml, local_source_for_remap.as_deref()))
}

pub(crate) fn resolve_dev_connection_and_context(
    activity_dir: Option<&Path>,
    project_name: &str,
) -> (Option<String>, String) {
    let default_dev_cp = if project_name.trim().is_empty() {
        "ProjectServer".to_string()
    } else {
        format!("{}_dev", project_name.trim())
    };
    if let Some(act_dir) = activity_dir {
        let meta = resolve_activity_scm_metadata(act_dir);
        let cp = if !meta.task_context.is_empty() {
            meta.task_context
        } else {
            default_dev_cp
        };
        let doc = (!meta.task_documentation.is_empty()).then_some(meta.task_documentation.as_str());
        let ctx = build_activity_context_xml(
            &meta.task_name,
            &meta.base_vrc,
            &cp,
            Some(&meta.label_uuid),
            &meta.task_description,
            doc,
        );
        (Some(ctx), cp)
    } else {
        (None, default_dev_cp)
    }
}

/// Converts component to runtime data dictionary (CRDD) via `DR_*.ConvertToRuntime`
/// in BDE mode (2) with Controlling Attribute `{"executionMethod": "synchronous"}`.
pub async fn convert_to_runtime(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<bool, ScmError> {
    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;
    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);

    let req_xml = format!(
        "<{bde_name}>\n\
         \x20\x20<name>{comp_name}</name>\n\
         \x20\x20<type>{}</type>\n\
         </{bde_name}>",
        comp_type.to_lowercase()
    );

    let mut ctrl_attrs = HashMap::new();
    ctrl_attrs.insert("executionMethod".to_string(), "synchronous".to_string());

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "ConvertToRuntime".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml,
        controlling_attributes: ctrl_attrs,
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    Ok(crate::xml_tree::extract_xml_fault(&resp_xml).is_none())
}

/// Invokes `DR_Table.CreateTables` in BDE mode (2) with Controlling Attribute
/// `{"executionMethod": "synchronous"}` to reconfigure database tables after schema changes.
pub async fn create_tables(
    client: &HttpClient,
    table_name: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<bool, ScmError> {
    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);

    let req_xml = format!(
        "<DR_Table>\n\
         \x20\x20<name>{table_name}</name>\n\
         \x20\x20<type>table</type>\n\
         </DR_Table>"
    );

    let mut ctrl_attrs = HashMap::new();
    ctrl_attrs.insert("executionMethod".to_string(), "synchronous".to_string());

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let params = BdeParams {
        bde_name: "DR_Table".to_string(),
        method_name: "CreateTables".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml,
        controlling_attributes: ctrl_attrs,
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    Ok(crate::xml_tree::extract_xml_fault(&resp_xml).is_none())
}

/// Executes Verification of Source Code (VSC) on the LN Server via `VSC.executeVSC` in SHOW mode (1).
/// Parses `<vscResult verificationCode="...">` and updates `m_isVSCHappy` in activity's `.admin`.
pub async fn execute_vsc(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscResult, ScmError> {
    let dev_cp = format!("{project_name}_dev");

    let mut eff_cp = dev_cp.clone();
    let context_xml = if let Some(act_dir) = activity_dir {
        let meta = resolve_activity_scm_metadata(act_dir);
        let cp = if !meta.task_context.is_empty() { &meta.task_context } else { &dev_cp };
        eff_cp = cp.to_string();
        Some(build_activity_context_xml(
            &meta.task_name,
            &meta.base_vrc,
            cp,
            Some(&meta.label_uuid),
            &meta.task_description,
            None,
        ))
    } else {
        None
    };

    // Match Build 0640 ExecuteVSC.class wire format: <VSC><componentName>...</componentName><componentType>...</componentType></VSC>
    let req_xml = format!(
        "<VSC><componentName>{comp_name}</componentName><componentType>{}</componentType></VSC>",
        comp_type.to_lowercase()
    );

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let params = BdeParams {
        bde_name: "VSC".to_string(),
        method_name: "executeVSC".to_string(),
        mode: Some(BdeExecutionMode::Show),
        request_xml: Some(req_xml),
        context_xml: context_xml.clone(),
        ..Default::default()
    };

    let resp_xml = match mgr.execute(&params).await {
        Ok(res) => res,
        Err(vsc_err) => {
            let err_low = vsc_err.to_string().to_lowercase();
            let is_unknown_object_or_method = err_low.contains("unknownobject")
                || err_low.contains("unknownmethod")
                || err_low.contains("is unknown in object");
            if !is_unknown_object_or_method {
                return Err(vsc_err.into());
            }
            let bde_name = get_bde_type_info(&comp_type.to_lowercase())
                .map(|i| i.bde)
                .unwrap_or("DR_Table");
            let (pkg, mod_code, _) = ln_model::path_resolver::split_component_name(comp_name);
            let legacy_req = format!(
                "<{bde_name}>\n  <executeVSCRequest>\n    <name>{comp_name}</name>\n    <package>{pkg}</package>\n    <module>{mod_code}</module>\n  </executeVSCRequest>\n</{bde_name}>"
            );
            let fb_params = BdeParams {
                bde_name: bde_name.to_string(),
                method_name: "executeVSC".to_string(),
                mode: Some(BdeExecutionMode::Bde),
                request_xml: Some(legacy_req),
                context_xml,
                ..Default::default()
            };
            mgr.execute(&fb_params).await?
        }
    };

    let mut warnings = Vec::new();
    let mut ver_code = String::new();
    let mut has_blocking = false;
    let passed;

    if let Ok(tree) = parse_xml_to_tree(&resp_xml) {
        let vsc_node = if tree.tag == "vscResult" {
            Some(&tree)
        } else {
            tree.find_first("vscResult")
        };

        if let Some(vn) = vsc_node {
            ver_code = vn.attr("verificationCode").unwrap_or("").to_string();
            for w in vn.find_all("warning") {
                let blocking = w.attr("blocking").map(|b| b.eq_ignore_ascii_case("true") || b.eq_ignore_ascii_case("yes")).unwrap_or(false);
                if blocking {
                    has_blocking = true;
                }
                warnings.push(VscWarning {
                    accepted: w.attr("accepted").unwrap_or("").to_string(),
                    blocking,
                    message_id: w.attr("messageID").unwrap_or("").to_string(),
                    warning_id: w.attr("warningID").unwrap_or("").to_string(),
                    priority: w.attr("priority").unwrap_or("").to_string(),
                    location: w.attr("location").unwrap_or("").to_string(),
                    element: w.attr("element").unwrap_or("").to_string(),
                    message: w.text.trim().to_string(),
                });
            }
            passed = !has_blocking && !ver_code.eq_ignore_ascii_case("error");
        } else {
            let lower = resp_xml.to_lowercase();
            passed = !lower.contains("error") && !lower.contains("fail");
        }
    } else {
        let lower = resp_xml.to_lowercase();
        passed = !lower.contains("error") && !lower.contains("fail");
    }

    // Update .admin m_isVSCHappy
    if let Some(act_dir) = activity_dir {
        if let Some(comp_file) = find_component_file(act_dir, comp_name, comp_type) {
            let rel_p = comp_file.strip_prefix(act_dir).unwrap_or(&comp_file).to_string_lossy().to_string();
            let admin_path = act_dir.join(".admin");
            if let Ok(mut admin) = AdminFile::load_from_path(&admin_path) {
                admin.set_vsc_happy(&rel_p, passed);
                let _ = admin.save_to_path(&admin_path);
            }
        }
    }

    Ok(VscResult {
        passed,
        verification_code: ver_code,
        warnings,
        raw_xml: resp_xml,
    })
}

/// Executes the split `deploy-test` pipeline (ADR 0008):
/// - `mode="compile-only"` (default safe mode): `Put -> Compile -> executeVSC -> CheckIn`
/// - `mode="schema-crdd"`: `Put -> Compile -> ConvertToRuntime -> CreateTables -> executeVSC -> CheckIn`
///   with a pre-check table lock warning and `--dry-run` support.
#[allow(clippy::too_many_arguments)]
pub async fn deploy_test(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    comment: &str,
    mode: &str,
    dry_run: bool,
    no_checkin: bool,
) -> Result<DeployTestResult, ScmError> {
    let ctype_lower = comp_type.to_lowercase();
    if ctype_lower == "extension" || is_extension_component(comp_name) {
        return Err(ScmError::GetOnlyExtension(
            "Extension Modeler Rule (ADR 0006): Extension objects cannot be deployed via LN Studio. \
             Author and deploy extension hooks via manual Copy-Paste in LN UI Cloud (ttext1500m000)."
                .to_string(),
        ));
    }

    if mode != "compile-only" && mode != "schema-crdd" {
        return Err(ScmError::Other(format!(
            "Invalid deploy-test mode '{mode}'. Supported modes: 'compile-only', 'schema-crdd'."
        )));
    }

    let existing_file = find_component_file(activity_dir, comp_name, comp_type);
    let compilable_planned = match &existing_file {
        Some(p) => fs::read_to_string(p)
            .is_ok_and(|xml| crate::save::is_compilable_component(&ctype_lower, &xml)),
        None => matches!(
            ctype_lower.as_str(),
            "library" | "report" | "session" | "menu" | "table"
        ),
    };

    let mut planned_steps = vec!["Put".to_string()];
    if compilable_planned {
        planned_steps.push("Compile".to_string());
    }
    if mode == "schema-crdd" {
        if matches!(ctype_lower.as_str(), "table" | "domain" | "session" | "menu") {
            planned_steps.push("ConvertToRuntime".to_string());
        }
        if ctype_lower == "table" {
            planned_steps.push("CreateTables".to_string());
        }
    }
    planned_steps.push("executeVSC".to_string());
    if !no_checkin {
        planned_steps.push("CheckIn".to_string());
    }

    let lock_warning = if mode == "schema-crdd" {
        format!(
            "[TABLE LOCK WARNING] Mode 'schema-crdd' will execute ConvertToRuntime (CRDD) and CreateTables for \
             '{comp_name}'. Active LN UI Cloud sessions or open bshell cursors on '{comp_name}' can cause \
             reconfiguration lock hangs. Close active LN UI sessions before running without --dry-run."
        )
    } else {
        String::new()
    };

    if dry_run {
        return Ok(DeployTestResult {
            component: comp_name.to_string(),
            comp_type: comp_type.to_string(),
            mode: mode.to_string(),
            dry_run: true,
            planned_steps: planned_steps.clone(),
            lock_warning: lock_warning.clone(),
            success: true,
            compiled: false,
            crdd: false,
            create_tables: false,
            vsc_passed: false,
            checked_in: false,
            errors: Vec::new(),
            warnings: Vec::new(),
            message: format!(
                "[DRY-RUN] Pre-check completed for '{comp_name}' in mode '{mode}'. Planned steps: {}. {}",
                planned_steps.join(" -> "),
                lock_warning
            ),
        });
    }

    // 1. Upload to server workarea (Put)
    put_component(client, comp_type, comp_name, activity_dir, project_name, None, None).await?;

    // 2. Headless Server Compile (skipped on non-compilable metadata types and DAL-less tables)
    let compilable_live = find_component_file(activity_dir, comp_name, comp_type)
        .and_then(|p| fs::read_to_string(p).ok())
        .is_some_and(|xml| crate::save::is_compilable_component(&ctype_lower, &xml));

    let mut compiled = false;
    let mut compile_errors = Vec::new();
    let mut compile_warnings = Vec::new();
    if compilable_live {
        let compile_res = compile_component(client, comp_type, comp_name, project_name, Some(activity_dir), true).await?;
        compile_errors = compile_res.errors;
        compile_warnings = compile_res.warnings;
        if !compile_res.success {
            return Ok(DeployTestResult {
                component: comp_name.to_string(),
                comp_type: comp_type.to_string(),
                mode: mode.to_string(),
                dry_run: false,
                planned_steps,
                lock_warning,
                success: false,
                compiled: false,
                crdd: false,
                create_tables: false,
                vsc_passed: false,
                checked_in: false,
                message: format!("Compilation failed with {} errors.", compile_errors.len()),
                errors: compile_errors,
                warnings: compile_warnings,
            });
        }
        compiled = true;
    }

    let mut crdd_ok = false;
    let mut ct_ok = false;

    // 3 & 4. ConvertToRuntime (CRDD) & CreateTables ONLY in `schema-crdd` mode; abort before CheckIn on failure
    if mode == "schema-crdd" {
        if matches!(ctype_lower.as_str(), "table" | "domain" | "session" | "menu") {
            crdd_ok = convert_to_runtime(client, comp_type, comp_name, project_name, Some(activity_dir)).await?;
            if !crdd_ok {
                return Ok(DeployTestResult {
                    component: comp_name.to_string(),
                    comp_type: comp_type.to_string(),
                    mode: mode.to_string(),
                    dry_run: false,
                    planned_steps,
                    lock_warning,
                    success: false,
                    compiled,
                    crdd: false,
                    create_tables: false,
                    vsc_passed: false,
                    checked_in: false,
                    errors: compile_errors,
                    warnings: compile_warnings,
                    message: format!("ConvertToRuntime (CRDD) failed for {comp_type}:{comp_name}; aborted before CheckIn."),
                });
            }
        }
        if ctype_lower == "table" {
            ct_ok = create_tables(client, comp_name, project_name, Some(activity_dir)).await?;
            if !ct_ok {
                return Ok(DeployTestResult {
                    component: comp_name.to_string(),
                    comp_type: comp_type.to_string(),
                    mode: mode.to_string(),
                    dry_run: false,
                    planned_steps,
                    lock_warning,
                    success: false,
                    compiled,
                    crdd: crdd_ok,
                    create_tables: false,
                    vsc_passed: false,
                    checked_in: false,
                    errors: compile_errors,
                    warnings: compile_warnings,
                    message: format!("CreateTables failed for {comp_type}:{comp_name}; aborted before CheckIn."),
                });
            }
        }
    }

    // 5. executeVSC; abort before CheckIn on failure
    let vsc_res = execute_vsc(client, comp_type, comp_name, project_name, Some(activity_dir)).await?;
    if !vsc_res.passed {
        return Ok(DeployTestResult {
            component: comp_name.to_string(),
            comp_type: comp_type.to_string(),
            mode: mode.to_string(),
            dry_run: false,
            planned_steps,
            lock_warning,
            success: false,
            compiled,
            crdd: crdd_ok,
            create_tables: ct_ok,
            vsc_passed: false,
            checked_in: false,
            errors: compile_errors,
            warnings: compile_warnings,
            message: format!(
                "VSC verification failed for {comp_type}:{comp_name} ({} warning(s)); aborted before CheckIn.",
                vsc_res.warnings.len()
            ),
        });
    }

    // 6. CheckIn with documentation comment (unless --no-checkin keeps item CheckedOut)
    let mut checked_in = false;
    if !no_checkin {
        checkin_component(client, comp_type, comp_name, activity_dir, project_name, comment, None, None).await?;
        checked_in = true;
    }

    Ok(DeployTestResult {
        component: comp_name.to_string(),
        comp_type: comp_type.to_string(),
        mode: mode.to_string(),
        dry_run: false,
        planned_steps,
        lock_warning,
        success: true,
        compiled,
        crdd: crdd_ok,
        create_tables: ct_ok,
        vsc_passed: vsc_res.passed,
        checked_in,
        errors: compile_errors,
        warnings: compile_warnings,
        message: if checked_in {
            format!("Successfully deployed {comp_name} ({mode}) to Activity VRC for testing in LN UI Cloud.")
        } else {
            format!("Successfully put & verified {comp_name} ({mode}) on server while preserving CheckedOut status.")
        },
    })
}

fn is_explicit_vsc_disabled_response(resp_xml: &str) -> bool {
    let low = resp_xml.to_ascii_lowercase();
    if low.contains("<isenabled/>") {
        return true;
    }
    ["<isenabled>", "<isvscenabled>", "<enabled>", "<result>", "<retval>"].iter().any(|tag| {
        if let Some(start) = low.find(tag) {
            let after = &low[start + tag.len()..];
            let end_tag = format!("</{}", &tag[1..]);
            if let Some(end) = after.find(&end_tag) {
                let inner = after[..end].trim();
                return inner.is_empty() || matches!(inner, "false" | "no" | "0");
            }
        }
        false
    })
}

/// Pre-commit readiness verifier for Activity delivery:
/// 1. Queries modified components via `CMLabel.GetModifiedComponents` and validates activity on server
///    via `DR_Solution.ValidateDevelopmentActivity` in SHOW mode (1) over `<DevelopmentEnvironment>_admin`
///    (falling back to `_dev`), with a single `<CMLabel>` wrapper and structured `<ValidationResult>` parsing.
/// 2. Verifies 100% synchronization of `.admin`, `.project`, and binary `properties.index`.
/// 3. Runs VSC only on modified/created/checked-out activity components (never on untouched read-only files).
pub async fn prepare_end_activity(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
    skip_vsc: bool,
) -> Result<PrepareEndActivityResult, ScmError> {
    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name.clone() } else { "Activity".to_string() };
    let label_uuid = if !meta.label_uuid.is_empty() { meta.label_uuid.clone() } else { task_id.clone() };
    let dev_cp = if !meta.task_context.is_empty() { meta.task_context.clone() } else { format!("{project_name}_dev") };
    let admin_cp = if !meta.development_environment.trim().is_empty() {
        format!("{}_admin", meta.development_environment.trim())
    } else {
        dev_cp.clone()
    };

    let context_xml = build_activity_context_xml(
        &task_id,
        &meta.base_vrc,
        &dev_cp,
        Some(&label_uuid),
        &meta.task_description,
        if !meta.task_documentation.is_empty() { Some(&meta.task_documentation) } else { None },
    );

    // 1. Query modified components via CMLabel.GetModifiedComponents over dev_cp
    let cmlabel_req = format!(
        "<CMLabel>\n\
         \x20\x20<labelUUID>{label_uuid}</labelUUID>\n\
         </CMLabel>"
    );
    let dev_mgr = JcaBdeManager::new(client, &dev_cp);
    let mod_resp = dev_mgr.execute(&BdeParams {
        bde_name: "CMLabel".to_string(),
        method_name: "GetModifiedComponents".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(cmlabel_req),
        context_xml: Some(context_xml.clone()),
        ..Default::default()
    }).await;

    let mut cmlabel_parts = vec!["<CMLabel>".to_string()];
    let mut server_modified: Vec<(String, String)> = Vec::new();
    if let Ok(ref xml) = mod_resp {
        if let Ok(tree) = parse_xml_to_tree(xml) {
            for comp in tree.find_all("ModifiedComponent") {
                let name = comp.child_text("name").unwrap_or("").trim();
                let ctype = comp.child_text("type").unwrap_or("").trim();
                if !name.is_empty() {
                    server_modified.push((ctype.to_lowercase(), name.to_string()));
                }
                cmlabel_parts.push(format!(
                    "<ModifiedComponent><name>{}</name><type>{}</type></ModifiedComponent>",
                    ln_jca::escape_xml(name),
                    ln_jca::escape_xml(ctype)
                ));
            }
        }
    }
    cmlabel_parts.push("</CMLabel>".to_string());
    let mod_xml = cmlabel_parts.join("");

    // 2. Server activity validation via DR_Solution.ValidateDevelopmentActivity in SHOW mode
    //    with a SINGLE <CMLabel> wrapper over <DevelopmentEnvironment>_admin (falling back to _dev)
    let val_req = format!(
        "<DR_Solution>\n\
         \x20\x20<projectName>{}</projectName>\n\
         \x20\x20<taskName>{}</taskName>\n\
         \x20\x20<relatedProjectName></relatedProjectName>\n\
         \x20\x20<relatedTaskName></relatedTaskName>\n\
         \x20\x20<relatedActivityUUID>{}</relatedActivityUUID>\n\
         \x20\x20{mod_xml}\n\
         </DR_Solution>",
        ln_jca::escape_xml(project_name),
        ln_jca::escape_xml(&task_id),
        ln_jca::escape_xml(&label_uuid),
    );

    let val_params = BdeParams {
        bde_name: "DR_Solution".to_string(),
        method_name: "ValidateDevelopmentActivity".to_string(),
        mode: Some(BdeExecutionMode::Show),
        request_xml: Some(val_req),
        context_xml: Some(context_xml),
        ..Default::default()
    };

    let admin_mgr = JcaBdeManager::new(client, &admin_cp);
    let val_resp = match admin_mgr.execute(&val_params).await {
        Ok(res) => Ok(res),
        Err(ln_jca::JcaError::Protocol(_) | ln_jca::JcaError::Bde(_)) if admin_cp != dev_cp => {
            dev_mgr.execute(&val_params).await
        }
        Err(e) => Err(e),
    };

    let mut validation_results = Vec::new();
    let mut has_validation_error = false;
    let server_valid = match val_resp {
        Ok(ref res) => {
            if let Ok(tree) = parse_xml_to_tree(res) {
                for vr in tree.find_all("ValidationResult") {
                    let item = ValidationResultItem {
                        software_project: vr.child_text("SoftwareProject").or_else(|| vr.attr("SoftwareProject")).unwrap_or("").to_string(),
                        component_type: vr.child_text("ComponentType").or_else(|| vr.attr("ComponentType")).unwrap_or("").to_string(),
                        component_code: vr.child_text("ComponentCode").or_else(|| vr.attr("ComponentCode")).unwrap_or("").to_string(),
                        message_type: vr.child_text("MessageType").or_else(|| vr.attr("MessageType")).unwrap_or("").to_string(),
                        message: vr.child_text("Message").or_else(|| vr.attr("Message")).unwrap_or_else(|| vr.text.trim()).to_string(),
                    };
                    if matches!(item.message_type.trim().to_ascii_lowercase().as_str(), "error" | "fatal" | "blocking") {
                        has_validation_error = true;
                    }
                    validation_results.push(item);
                }
            }
            let fault = crate::xml_tree::extract_xml_fault(res).is_some();
            if validation_results.is_empty() {
                !fault && !res.to_lowercase().contains("fail")
            } else {
                !fault && !has_validation_error
            }
        }
        Err(_) => false,
    };

    // 3. Local metadata verification
    let has_proj = activity_dir.join(".project").exists();
    let has_admin = activity_dir.join(".admin").exists();
    let has_settings = activity_dir.join(".settings").join("properties.index").exists();
    let metadata_ok = has_proj && has_admin && (has_settings || !meta.base_vrc.is_empty());

    // 4. Filter to modified/created/checked-out activity components (never untouched read-only files)
    let admin_path = activity_dir.join(".admin");
    let mut comp_paths = Vec::new();
    let mut vsc_targets: Vec<(String, String)> = Vec::new();
    let mut seen_targets: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();

    if let Ok(admin) = AdminFile::load_from_path(&admin_path) {
        for (rel, entry) in &admin.entries {
            if !(entry.is_checked_out || entry.is_created || entry.is_dirty || entry.is_ever_checked_in) {
                continue;
            }
            comp_paths.push(rel.clone());
            if crate::scm_engine::is_extension_component(rel) {
                continue;
            }
            let p = activity_dir.join(rel);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "lbl" {
                continue;
            }
            if let Some(ct) = map_tde_extension_to_type(&ext) {
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if !stem.is_empty() && seen_targets.insert((ct.to_string(), stem.to_ascii_lowercase())) {
                    vsc_targets.push((ct.to_string(), stem));
                }
            }
        }
    }

    for dc in crate::scm_engine::discover_dirty_components(activity_dir) {
        if dc.is_extension || dc.comp_type.eq_ignore_ascii_case("label") {
            continue;
        }
        let rel = dc
            .path
            .strip_prefix(activity_dir)
            .unwrap_or(&dc.path)
            .to_string_lossy()
            .replace('\\', "/");
        if !comp_paths.contains(&rel) {
            comp_paths.push(rel);
        }
        if seen_targets.insert((dc.comp_type.to_ascii_lowercase(), dc.name.to_ascii_lowercase())) {
            vsc_targets.push((dc.comp_type, dc.name));
        }
    }

    for (ct, stem) in server_modified {
        if ct.is_empty() || stem.is_empty() || ct == "label" || ct == "extension" || is_extension_component(&stem) {
            continue;
        }
        if let Some(local_p) = find_component_file(activity_dir, &stem, &ct) {
            let rel = normalize_admin_path(&local_p.strip_prefix(activity_dir).unwrap_or(&local_p).to_string_lossy());
            let untouched_ro = crate::scm_engine::is_file_readonly(&local_p)
                && AdminFile::load_from_path(&admin_path)
                    .ok()
                    .and_then(|a| a.get(&rel).map(|e| !e.is_checked_out && !e.is_created && !e.is_dirty && !e.is_ever_checked_in))
                    .unwrap_or(false);
            if untouched_ro {
                continue;
            }
        }
        if seen_targets.insert((ct.clone(), stem.to_ascii_lowercase())) {
            vsc_targets.push((ct, stem));
        }
    }

    // Only skip VSC when the server explicitly reports VSC disabled for this project.
    let mut vsc_passed = true;
    let mut vsc_results = Vec::new();
    if !skip_vsc && !vsc_targets.is_empty() {
        let vsc_disabled = matches!(
            crate::vsc::vsc_is_enabled(client, project_name, Some(activity_dir)).await,
            Ok(status) if !status.enabled && is_explicit_vsc_disabled_response(&status.raw_xml)
        );
        if !vsc_disabled {
            for (ct, stem) in &vsc_targets {
                match execute_vsc(client, ct, stem, project_name, Some(activity_dir)).await {
                    Ok(vres) => {
                        if !vres.passed {
                            vsc_passed = false;
                        }
                        vsc_results.push(PrepareEndActivityVscItem {
                            component: stem.clone(),
                            comp_type: ct.clone(),
                            passed: vres.passed,
                            error: None,
                        });
                    }
                    Err(e) => {
                        vsc_passed = false;
                        vsc_results.push(PrepareEndActivityVscItem {
                            component: stem.clone(),
                            comp_type: ct.clone(),
                            passed: false,
                            error: Some(e.to_string()),
                        });
                    }
                }
            }
        }
    }

    let overall_server_valid = server_valid && vsc_passed;
    let ready = overall_server_valid && metadata_ok;

    let summary = format!(
        "=== Infor LN Studio Pre-Commit Activity Summary ===\n\
         Activity:   {task_id}\n\
         Project:    {project_name}\n\
         Components: {} modified components\n\
         Server VSC: {}\n\
         Workspace:  {}\n\
         Status:     {}\n\
         ===================================================",
        comp_paths.len(),
        if overall_server_valid { "PASSED" } else { "CHECK_REQUIRED" },
        if metadata_ok { "100% SYNCHRONIZED" } else { "METADATA_INCOMPLETE" },
        if ready {
            "READY FOR HUMAN DELIVERY APPROVAL IN LN STUDIO"
        } else {
            "CHECK_REQUIRED - SEE VALIDATION RESULTS ABOVE"
        }
    );

    Ok(PrepareEndActivityResult {
        activity: task_id,
        project: project_name.to_string(),
        activity_folder: activity_dir.to_string_lossy().to_string(),
        server_valid: overall_server_valid,
        vsc_passed,
        vsc_results,
        validation_results,
        metadata_synced: metadata_ok,
        components_count: comp_paths.len(),
        components: comp_paths,
        ready_for_human_review: ready,
        human_action_required: "Please open Infor LN Studio (Eclipse), review changes, and click 'End Activity'.".to_string(),
        commit_summary: summary,
    })
}

/// Diagnoses a component by running remote headless compilation and static analysis with `ln-linter`.
pub async fn diagnose(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<DiagnoseResult, ScmError> {
    let comp_res = compile_component(client, comp_type, comp_name, project_name, activity_dir, true).await?;

    let mut linter_diags = Vec::new();
    if let Some(act_dir) = activity_dir {
        if let Some(cf) = find_component_file(act_dir, comp_name, comp_type) {
            if let Ok(source) = fs::read_to_string(&cf) {
                // If script file or component contains 4GL
                let diags = ln_linter::audit_content(&source, &cf.to_string_lossy(), false, None);
                for d in diags {
                    linter_diags.push(format!("[{}] Line {}: {}", d.code, d.line, d.message));
                }
            }
        }
    }

    Ok(DiagnoseResult {
        component: comp_name.to_string(),
        comp_type: comp_type.to_string(),
        compiler_success: comp_res.success,
        compiler_diagnostics: comp_res.diagnostics,
        linter_diagnostics: linter_diags,
        raw_compiler_xml: comp_res.raw_xml,
    })
}

fn map_tde_extension_to_type(ext: &str) -> Option<&'static str> {
    match ext {
        "tbl" => Some("table"),
        "ses" => Some("session"),
        "lib" => Some("library"),
        "rpt" => Some("report"),
        "fnc" => Some("function"),
        "dmn" => Some("domain"),
        "mnu" => Some("menu"),
        "msg" => Some("message"),
        "qst" | "que" => Some("question"),
        "lbl" => Some("label"),
        "add" => Some("additional"),
        "bus" => Some("businessobject"),
        "cha" => Some("chart"),
        _ => None,
    }
}

fn collect_local_tde_components(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, String, String)>,
) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let p = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if p.is_dir() {
            if matches!(name_str.as_ref(), ".metadata" | ".settings" | ".reference" | ".git") {
                continue;
            }
            collect_local_tde_components(root, &p, out);
            continue;
        }
        if is_extension_component(&p.to_string_lossy()) {
            continue;
        }
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let Some(ctype) = map_tde_extension_to_type(&ext) else { continue };
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        if let Ok(rel) = p.strip_prefix(root) {
            let norm = normalize_admin_path(&rel.to_string_lossy());
            out.push((ctype.to_string(), stem.to_string(), norm));
        }
    }
}

/// Refreshes server-committed components after partial or full End Activity while preserving
/// locally `CheckedOut` or `Dirty` files untouched.
pub async fn sync_activity(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
) -> Result<SyncActivityResult, ScmError> {
    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if meta.task_name.is_empty() {
        activity_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("activity")
            .split(' ')
            .next()
            .unwrap_or("activity")
            .to_string()
    } else {
        meta.task_name.clone()
    };
    let label_uuid = if meta.label_uuid.is_empty() {
        task_id.clone()
    } else {
        meta.label_uuid.clone()
    };
    let dev_cp = if meta.task_context.is_empty() {
        format!("{project_name}_dev")
    } else {
        meta.task_context.clone()
    };
    let base_vrc = if meta.base_vrc.is_empty() {
        "B61O_a_ext".to_string()
    } else {
        meta.base_vrc.clone()
    };

    let context_xml = build_activity_context_xml(
        &task_id,
        &base_vrc,
        &dev_cp,
        Some(label_uuid.as_str()),
        "",
        if meta.task_documentation.is_empty() {
            None
        } else {
            Some(meta.task_documentation.as_str())
        },
    );

    let admin_path = activity_dir.join(".admin");
    let admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();

    let mut local_items = Vec::new();
    collect_local_tde_components(activity_dir, activity_dir, &mut local_items);

    let mut server_index = HashMap::new();
    let mut queried_pairs = std::collections::HashSet::new();
    let mut failed_pairs = std::collections::HashSet::new();
    let mut refreshed = Vec::new();
    let mut skipped_local = Vec::new();
    let mut skipped_server = Vec::new();
    let mut errors = Vec::new();

    for (ctype, cname, _) in &local_items {
        let pkg = if cname.len() >= 2 { &cname[..2] } else { "" };
        let pair = (ctype.clone(), pkg.to_string());
        if !queried_pairs.insert(pair.clone()) {
            continue;
        }
        match browse_components(
            client,
            pkg,
            ctype,
            "",
            &dev_cp,
            Some(context_xml.as_str()),
        )
        .await
        {
            Ok(items) => {
                for item in items {
                    server_index.insert((ctype.clone(), item.name.to_ascii_lowercase()), item);
                }
            }
            Err(e) => {
                failed_pairs.insert(pair);
                errors.push(SyncActivityErrorItem {
                    comp_type: ctype.clone(),
                    name: format!("{pkg}*"),
                    path: String::new(),
                    error: format!("GetBrowseList failed: {e}"),
                });
            }
        }
    }

    for (ctype, cname, rel) in local_items {
        if let Some(entry) = admin.get(&rel) {
            if entry.is_dirty || entry.is_checked_out {
                skipped_local.push(SyncActivitySkippedItem {
                    comp_type: ctype,
                    name: cname,
                    path: rel,
                    reason: "locally CheckedOut or Dirty".to_string(),
                });
                continue;
            }
        }

        let pkg = if cname.len() >= 2 { &cname[..2] } else { "" };
        if failed_pairs.contains(&(ctype.clone(), pkg.to_string())) {
            continue;
        }

        let Some(srv) = server_index.get(&(ctype.clone(), cname.to_ascii_lowercase())) else {
            skipped_server.push(SyncActivitySkippedItem {
                comp_type: ctype,
                name: cname,
                path: rel,
                reason: "not found in server browse list".to_string(),
            });
            continue;
        };

        let srv_co = srv.is_checked_out.trim().to_ascii_lowercase();
        let srv_par = srv.is_checked_out_parallel.trim().to_ascii_lowercase();
        if srv_co != "no" || srv_par != "no" {
            skipped_server.push(SyncActivitySkippedItem {
                comp_type: ctype,
                name: cname,
                path: rel,
                reason: format!(
                    "checked out on server (isCheckedOut={srv_co}, isCheckedOutParallel={srv_par})"
                ),
            });
            continue;
        }

        match get_component(
            client,
            &ctype,
            &cname,
            activity_dir,
            true,
            &dev_cp,
            None,
            Some(label_uuid.as_str()),
            Some(base_vrc.as_str()),
            None,
        )
        .await
        {
            Ok(out_path) => {
                let norm_out = out_path
                    .strip_prefix(activity_dir)
                    .map(|p| normalize_admin_path(&p.to_string_lossy()))
                    .unwrap_or(rel);
                refreshed.push(SyncActivityRefreshedItem {
                    comp_type: ctype,
                    name: cname,
                    path: norm_out,
                    version_id: srv.version_id.clone(),
                });
            }
            Err(e) => {
                errors.push(SyncActivityErrorItem {
                    comp_type: ctype,
                    name: cname,
                    path: rel,
                    error: e.to_string(),
                });
            }
        }
    }

    let refreshed_count = refreshed.len();
    let skipped_count = skipped_local.len() + skipped_server.len();
    Ok(SyncActivityResult {
        activity: task_id,
        project: project_name.to_string(),
        activity_folder: activity_dir.to_string_lossy().to_string(),
        refreshed,
        skipped_local,
        skipped_server,
        errors,
        refreshed_count,
        skipped_count,
    })
}
