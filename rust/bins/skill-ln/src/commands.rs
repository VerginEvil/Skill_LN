use std::path::{Path, PathBuf};
use std::time::Duration;
use serde_json::json;

use ln_model::generators::{
    additional::{generate_additional_xml, AdditionalFileSpec},
    business_object::{generate_business_object_xml, BusinessObjectSpec},
    domain::{generate_domain_xml, DomainSpec},
    function::{generate_function_xml, FunctionSpec},
    label::{generate_label_xml_from_spec, LabelSpec},
    library::{generate_library_xml, LibrarySpec},
    menu::{generate_menu_xml, MenuSpec},
    message::{generate_message_xml, MessageSpec},
    question::{generate_question_xml, QuestionSpec},
    report::{generate_report_xml, ReportSpec},
    session::{generate_session_xml, SessionSpec},
    table::{generate_table_xml, TableSpec},
};
use ln_model::NativeDatatype;
use ln_model::path_resolver::{resolve_tde_relative_path, split_component_name};
use ln_scm::activity::{
    bootstrap_local_activity, clean_activity_components, clean_remote_activity,
    create_remote_activity, get_remote_activity_details, list_remote_activities,
    move_activity_components, open_remote_activity, ComponentRef, CreateActivityOptions,
};
use ln_scm::build::{build_activity, compile_component, deploy_test, prepare_end_activity};
use ln_scm::save::{save_component, SaveComponentOptions};
use ln_scm::code_intel::{
    compile_source_adhoc, get_call_hierarchy, get_related_script_components, open_declaration,
    search_server_pattern,
};
use ln_scm::context::{ActivityDotProject, WorkspaceContext};
use ln_scm::explorer::{
    browse_components, clone_component, get_component, inspect_component_with_options,
    sync_reference_with_options, ComponentInspection, InspectOptions,
};
use ln_scm::introspection::{resolve_online_references, OnlineValidationOptions};
use ln_scm::project::{
    get_software_project_details, list_applications, list_software_projects, show_application,
};
use ln_scm::revision_diff::{
    diff_component, generate_report_on_server, list_component_revisions,
};
use ln_scm::scm_engine::{
    checkin_activity, checkin_component, checkout_activity, checkout_component,
    discover_dirty_components, find_component_file, is_extension_component, put_component,
    sort_components_by_dependency_order, sort_discovered_components, sync_admin_with_options,
    uncheckout_component, DiscoveredComponent, VerificationReceipt,
};
use ln_scm::vsc::{
    vsc_accept_warning, vsc_decline_warning, vsc_get_message_help, vsc_is_enabled, vsc_list,
};

use crate::cli::{
    AuthCommands, BuildCommands, CodeIntelCommands, Commands, GenCommands, ProjectCommands,
    ReportPersAction, ToolsCommands, VscAction,
};

pub(crate) type DynErr = Box<dyn std::error::Error + Send + Sync>;

pub(crate) fn infer_app_and_version(act_dir: &Path) -> (String, String) {
    if let Ok(meta) = ActivityDotProject::from_activity_dir(act_dir) {
        let app = if meta.project_name.is_empty() {
            "EXTce01108".to_string()
        } else {
            meta.project_name
        };
        let ver = if meta.application_release.is_empty() {
            "B61O_a_ext".to_string()
        } else {
            meta.application_release
        };
        return (app, ver);
    }
    ("EXTce01108".to_string(), "B61O_a_ext".to_string())
}

pub(crate) fn write_generated_tde_file(
    act_dir: &Path,
    comp_type: &str,
    code: &str,
    ext: &str,
    xml: &str,
) -> Result<PathBuf, DynErr> {
    let rel = resolve_tde_relative_path(comp_type, code, ext)?;
    let full = act_dir.join(&rel);
    if let Some(p) = full.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(&full, xml)?;

    let admin_path = act_dir.join(".admin");
    if admin_path.exists() {
        let mut admin = ln_eclipse_compat::admin::AdminFile::load_from_path(&admin_path)?;
        let norm = rel.to_string_lossy().replace('\\', "/");
        admin.after_create(&norm);
        admin.save_to_path(&admin_path)?;
    }
    Ok(full)
}

fn merge_spec_defaults(
    code: &str,
    desc: &str,
    spec_val: Option<&serde_json::Value>,
) -> serde_json::Value {
    let mut map = match spec_val {
        Some(serde_json::Value::Object(m)) => m.clone(),
        _ => serde_json::Map::new(),
    };
    map.entry("code".to_string())
        .or_insert_with(|| serde_json::Value::String(code.to_string()));
    map.entry("name".to_string())
        .or_insert_with(|| serde_json::Value::String(code.to_string()));
    map.entry("description".to_string())
        .or_insert_with(|| serde_json::Value::String(desc.to_string()));
    serde_json::Value::Object(map)
}

fn normalize_u32_enum_str(val: &serde_json::Value, map: &[(&str, u32)]) -> Option<serde_json::Value> {
    if val.is_u64() {
        return Some(val.clone());
    }
    let s = val.as_str()?.trim().to_ascii_lowercase();
    if let Ok(n) = s.parse::<u32>() {
        return Some(serde_json::json!(n));
    }
    map.iter()
        .find(|(k, _)| *k == s)
        .map(|(_, v)| serde_json::json!(v))
}

fn normalize_component_spec(norm_type: &str, mut merged: serde_json::Value) -> (serde_json::Value, Option<String>) {
    let mut extra_script: Option<String> = None;
    let Some(obj) = merged.as_object_mut() else {
        return (merged, extra_script);
    };
    match norm_type {
        "label" => {
            if let Some(c) = obj.remove("code") {
                obj.entry("name").or_insert(c);
            }
            let inherited: Vec<(&str, serde_json::Value)> = ["context", "language", "height", "keyword", "length"]
                .iter()
                .filter_map(|&k| obj.get(k).cloned().map(|v| (k, v)))
                .collect();
            if let Some(vars) = obj.get_mut("variants").and_then(|v| v.as_array_mut()) {
                for var in vars {
                    if let Some(vm) = var.as_object_mut() {
                        for (k, v) in &inherited {
                            vm.entry(*k).or_insert_with(|| v.clone());
                        }
                    }
                }
            }
        }
        "domain" => {
            if !obj.contains_key("native_datatype") {
                if let Some(dt_val) = obj.get("datatype").or_else(|| obj.get("type")).cloned() {
                    if let Some(n) = dt_val.as_u64() {
                        obj.insert("native_datatype".into(), serde_json::json!(n));
                    } else if let Some(s) = dt_val.as_str() {
                        obj.insert(
                            "native_datatype".into(),
                            serde_json::json!(NativeDatatype::from_str_hint(s).as_u32()),
                        );
                    }
                }
            }
            if !obj.contains_key("enums") {
                if let Some(consts) = obj.remove("constants") {
                    if let Some(arr) = consts.as_array() {
                        let enums: Vec<serde_json::Value> = arr
                            .iter()
                            .enumerate()
                            .map(|(i, item)| {
                                let pos = (i + 1) * 10;
                                if let Some(s) = item.as_str() {
                                    serde_json::json!({
                                        "name": s,
                                        "description": s.replace('.', " "),
                                        "position": pos
                                    })
                                } else {
                                    item.clone()
                                }
                            })
                            .collect();
                        obj.insert("enums".into(), serde_json::Value::Array(enums));
                    }
                }
            }
            if let Some(v) = obj.get("alignment").cloned().and_then(|v| {
                normalize_u32_enum_str(&v, &[("left", 1), ("right", 2), ("center", 3), ("proportional", 4), ("none", 5)])
            }) {
                obj.insert("alignment".into(), v);
            }
            if let Some(v) = obj.get("conversion").cloned().and_then(|v| {
                normalize_u32_enum_str(&v, &[("uppercase", 1), ("lowercase", 2), ("capitalize", 3), ("none", 4)])
            }) {
                obj.insert("conversion".into(), v);
            }
            if let Some(v) = obj.get("roundingMethod").cloned().and_then(|v| {
                normalize_u32_enum_str(&v, &[("down", 1), ("truncate", 1), ("up", 2), ("nearest", 3), ("normal", 4)])
            }) {
                obj.insert("roundingMethod".into(), v);
            }
            if let Some(v) = obj.get("divideFactor").cloned().and_then(|v| normalize_u32_enum_str(&v, &[])) {
                obj.insert("divideFactor".into(), v);
            }
        }
        "table" => {
            extra_script = obj
                .get("dal_code")
                .or_else(|| obj.get("script"))
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if let Some(fields) = obj.get_mut("fields").and_then(|v| v.as_array_mut()) {
                for fval in fields {
                    if let Some(fobj) = fval.as_object_mut() {
                        if let Some(len) = fobj.get("length").cloned() {
                            fobj.entry("display_length").or_insert(len);
                        }
                        if !fobj.contains_key("native_datatype") {
                            if let Some(dt_s) = fobj.get("datatype").and_then(|v| v.as_str()) {
                                fobj.insert(
                                    "native_datatype".into(),
                                    serde_json::json!(NativeDatatype::from_str_hint(dt_s).as_u32()),
                                );
                            }
                        }
                        if let Some(comb) = fobj.get_mut("combined").and_then(|v| v.as_array_mut()) {
                            for (idx, c) in comb.iter_mut().enumerate() {
                                if let Some(s) = c.as_str() {
                                    *c = serde_json::json!({ "column": s, "position": idx + 1 });
                                }
                            }
                        }
                    }
                }
            }
            if let Some(indices) = obj.get_mut("indices").and_then(|v| v.as_array_mut()) {
                for (idx, ival) in indices.iter_mut().enumerate() {
                    if let Some(iobj) = ival.as_object_mut() {
                        if !iobj.contains_key("id") {
                            let id_val = iobj
                                .get("number")
                                .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
                                .unwrap_or_else(|| (idx + 1).to_string());
                            iobj.insert("id".into(), serde_json::json!(id_val));
                        }
                        if let Some(v) = iobj.get("is_primary_key").cloned() {
                            iobj.entry("primary_key").or_insert(v);
                        }
                        if let Some(v) = iobj.get("is_unique").cloned() {
                            iobj.entry("unique").or_insert(v);
                        }
                        if let Some(cols) = iobj.get_mut("columns").and_then(|v| v.as_array_mut()) {
                            for c in cols {
                                if let Some(s) = c.as_str() {
                                    *c = serde_json::json!({ "column": s });
                                }
                            }
                        }
                    }
                }
            }
        }
        "session" => {
            if !obj.contains_key("table") {
                if let Some(mt) = obj.get("main_table").cloned() {
                    obj.insert("table".into(), mt);
                }
            }
            if let Some(stype) = obj.get("type").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()) {
                let (wt, st) = match stype.as_str() {
                    "maintain_details" | "satellite" => (1, 1),
                    "mmt_controller" => (3, 1),
                    "display" => (1, 2),
                    "process" => (1, 3),
                    "print" => (1, 4),
                    _ => (2, 1),
                };
                obj.entry("window_type").or_insert_with(|| serde_json::json!(wt));
                obj.entry("sub_type").or_insert_with(|| serde_json::json!(st));
            }
            for key in ["satellites", "reports", "synchronized_children"] {
                if let Some(arr) = obj.get_mut(key).and_then(|v| v.as_array_mut()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            *item = serde_json::json!({ "code": s });
                        } else if let Some(m) = item.as_object_mut() {
                            if !m.contains_key("code") {
                                if let Some(alt) = m
                                    .get("report")
                                    .or_else(|| m.get("session"))
                                    .or_else(|| m.get("name"))
                                    .cloned()
                                {
                                    m.insert("code".into(), alt);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(arr) = obj.get_mut("form_groups").and_then(|v| v.as_array_mut()) {
                for (idx, g) in arr.iter_mut().enumerate() {
                    if let Some(m) = g.as_object_mut() {
                        if !m.contains_key("group_id") && !m.contains_key("groupID") && !m.contains_key("group_number") {
                            m.insert("group_id".into(), serde_json::json!(idx + 1));
                        }
                        if !m.contains_key("groupHeader") && !m.contains_key("group_header") {
                            if let Some(hdr) = m.get("description").or_else(|| m.get("header")).cloned() {
                                m.insert("groupHeader".into(), hdr);
                            }
                        }
                    }
                }
            }
            if let Some(arr) = obj.get_mut("form_commands").and_then(|v| v.as_array_mut()) {
                for c in arr {
                    if let Some(m) = c.as_object_mut() {
                        if !m.contains_key("function") {
                            if let Some(t) = m.get("target").cloned() {
                                m.insert("function".into(), t);
                            }
                        }
                        if !m.contains_key("label_code") {
                            if let Some(l) = m.get("label").cloned() {
                                m.insert("label_code".into(), l);
                            }
                        }
                        if let Some(ct) = m.get("command_type").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()) {
                            let code = match ct.as_str() {
                                "session" => "2",
                                "menu" => "3",
                                _ => "1",
                            };
                            m.entry("type").or_insert_with(|| serde_json::json!(code));
                        }
                    }
                }
            }
        }
        "report" => {
            if let Some(arr) = obj.get_mut("input_fields").and_then(|v| v.as_array_mut()) {
                for f in arr {
                    if let Some(m) = f.as_object_mut() {
                        if !m.contains_key("fieldname") {
                            if let Some(n) = m.get("name").cloned() {
                                m.insert("fieldname".into(), n);
                            }
                        }
                    }
                }
            }
            if let Some(arr) = obj.get_mut("layouts").and_then(|v| v.as_array_mut()) {
                for l in arr {
                    if let Some(m) = l.as_object_mut() {
                        if !m.contains_key("layout_type") {
                            if let Some(t) = m.get("type").cloned() {
                                m.insert("layout_type".into(), t);
                            }
                        }
                        if !m.contains_key("layout_text") && !m.contains_key("layoutText") {
                            if let Some(t) = m.get("text").cloned() {
                                m.insert("layout_text".into(), t);
                            }
                        }
                    }
                }
            }
        }
        "menu" => {
            if !obj.contains_key("choices") {
                if let Some(items) = obj.remove("items") {
                    obj.insert("choices".into(), items);
                }
            }
            let top_flib = obj.get("filter_library").cloned();
            let top_ffn = obj.get("filter_function").cloned();
            if let Some(arr) = obj.get_mut("choices").and_then(|v| v.as_array_mut()) {
                for c in arr {
                    if let Some(m) = c.as_object_mut() {
                        if !m.contains_key("position") {
                            if let Some(seq) = m.get("sequence").cloned() {
                                m.insert("position".into(), seq);
                            }
                        }
                        if let Some(ref fl) = top_flib {
                            if !m.contains_key("filter_library") && !m.contains_key("filterLibrary") {
                                m.insert("filter_library".into(), fl.clone());
                            }
                        }
                        if let Some(ref ff) = top_ffn {
                            if !m.contains_key("filter_function") && !m.contains_key("filterFunction") {
                                m.insert("filter_function".into(), ff.clone());
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    (merged, extra_script)
}

/// Generates a Single-XML TDE component for any of the 12 component types and optionally writes + registers `.admin`.
pub(crate) fn create_single_xml_component(
    act_dir: &Path,
    comp_type: &str,
    code: &str,
    desc: &str,
    spec_val: Option<&serde_json::Value>,
    dry_run: bool,
) -> Result<(PathBuf, String, String), DynErr> {
    let norm_type = match comp_type.trim().to_lowercase().as_str() {
        "bod" | "bus" => "businessobject",
        other => other,
    }
    .to_string();
    let (app, ver) = infer_app_and_version(act_dir);
    let raw_merged = merge_spec_defaults(code, desc, spec_val);
    let (merged, extra_script) = normalize_component_spec(&norm_type, raw_merged);

    let (ext, xml) = match norm_type.as_str() {
        "table" => {
            let spec: TableSpec = serde_json::from_value(merged)?;
            (".tbl", generate_table_xml(&spec, &app, &ver, extra_script.as_deref(), None))
        }
        "session" => {
            let spec: SessionSpec = serde_json::from_value(merged)?;
            (".ses", generate_session_xml(&spec, &app, &ver, None, None))
        }
        "domain" => {
            let spec: DomainSpec = serde_json::from_value(merged)?;
            (".dmn", generate_domain_xml(&spec, &ver, &app))
        }
        "library" => {
            let spec: LibrarySpec = serde_json::from_value(merged)?;
            (".lib", generate_library_xml(&spec, &app, &ver, None))
        }
        "menu" => {
            let spec: MenuSpec = serde_json::from_value(merged)?;
            (".mnu", generate_menu_xml(&spec, &app, &ver, None))
        }
        "label" => {
            let spec: LabelSpec = serde_json::from_value(merged)?;
            (".lbl", generate_label_xml_from_spec(&spec, &ver, &app, None))
        }
        "message" => {
            let spec: MessageSpec = serde_json::from_value(merged)?;
            (".msg", generate_message_xml(&spec, &app, &ver))
        }
        "question" => {
            let spec: QuestionSpec = serde_json::from_value(merged)?;
            (".qst", generate_question_xml(&spec, &app, &ver))
        }
        "function" => {
            let spec: FunctionSpec = serde_json::from_value(merged)?;
            (".fnc", generate_function_xml(&spec, &app, &ver))
        }
        "additional" => {
            let spec: AdditionalFileSpec = serde_json::from_value(merged)?;
            (".add", generate_additional_xml(&spec, &app, &ver))
        }
        "report" => {
            let spec: ReportSpec = serde_json::from_value(merged)?;
            (".rpt", generate_report_xml(&spec, &app, &ver, None))
        }
        "businessobject" => {
            let spec: BusinessObjectSpec = serde_json::from_value(merged)?;
            (".bus", generate_business_object_xml(&spec, &app, &ver, None))
        }
        other => {
            return Err(format!("Unsupported component type: '{}'", other).into());
        }
    };

    let rel = resolve_tde_relative_path(&norm_type, code, ext)?;
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    let full = if dry_run {
        act_dir.join(&rel)
    } else {
        write_generated_tde_file(act_dir, &norm_type, code, ext, &xml)?
    };
    Ok((full, rel_str, xml))
}

pub(crate) fn resolve_ws_override_path(workspace: Option<&str>) -> Option<PathBuf> {
    workspace.map(|w| WorkspaceContext::resolve_workspace_arg(w).unwrap_or_else(|| PathBuf::from(w)))
}

fn data_dir_for_home(home_override: Option<&Path>) -> PathBuf {
    match home_override {
        Some(h) => h.join(".ln_studio"),
        None => ln_auth::ln_studio_data_dir(),
    }
}

fn token_cache_dir_for_home(home_override: Option<&Path>) -> PathBuf {
    data_dir_for_home(home_override).join("tokens")
}

pub(crate) fn resolve_login_context_with_home(
    env_name: Option<&str>,
    workspace: Option<&str>,
    ionapi: Option<&str>,
    home_override: Option<&Path>,
) -> Result<(String, Option<WorkspaceContext>), DynErr> {
    let clean_env = env_name.map(str::trim).filter(|s| !s.is_empty());
    let clean_ws = workspace.map(str::trim).filter(|s| !s.is_empty());

    if let Some(env_k) = clean_env {
        let discovered_ctx = if let Some(ws_arg) = clean_ws {
            let ws_override = resolve_ws_override_path(Some(ws_arg));
            WorkspaceContext::discover(ws_override.as_deref(), None).ok()
        } else {
            let ws_override = resolve_ws_override_path(Some(env_k));
            WorkspaceContext::discover(ws_override.as_deref(), None)
                .ok()
                .filter(|c| {
                    c.env_name.eq_ignore_ascii_case(env_k)
                        || c.workspace_dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .is_some_and(|n| n.eq_ignore_ascii_case(env_k))
                })
        };
        return Ok((env_k.to_string(), discovered_ctx));
    }

    let ws_override = resolve_ws_override_path(clean_ws);
    let discovered_ctx = WorkspaceContext::discover(ws_override.as_deref(), None).ok();
    let key = resolve_login_token_key_with_home(clean_ws, ionapi, home_override)?;
    Ok((key, discovered_ctx))
}

pub fn resolve_login_token_key_with_home(
    workspace: Option<&str>,
    ionapi: Option<&str>,
    home_override: Option<&Path>,
) -> Result<String, DynErr> {
    let ws_override = resolve_ws_override_path(workspace);
    let discovered_ctx = WorkspaceContext::discover(ws_override.as_deref(), None).ok();
    let tok_dir = token_cache_dir_for_home(home_override);
    if let Some(ref ctx) = discovered_ctx {
        let tok_mgr = ln_auth::OAuth2TokenManager::new(Some(tok_dir));
        if matches!(tok_mgr.check_token_status(&ctx.env_name), ln_auth::TokenStatus::Missing) {
            if let Some(ws_folder) = ctx.workspace_dir.file_name().and_then(|s| s.to_str()) {
                if ws_folder != ctx.env_name
                    && !matches!(tok_mgr.check_token_status(ws_folder), ln_auth::TokenStatus::Missing)
                {
                    return Ok(ws_folder.to_string());
                }
            }
        }
        return Ok(ctx.env_name.clone());
    }
    if let Some(w) = workspace {
        let p = Path::new(w);
        if p.exists() || w.contains('\\') || w.contains('/') {
            if let Some(stem) = p.file_name().and_then(|s| s.to_str()).filter(|s| !s.is_empty()) {
                return Ok(stem.to_string());
            }
        }
        return Ok(w.to_string());
    }
    if let Some(ip) = ionapi {
        let stem = Path::new(ip)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("default");
        return Ok(stem.to_string());
    }
    let ctx = WorkspaceContext::discover(None, None)?;
    Ok(ctx.env_name)
}

pub fn resolve_login_token_key(workspace: Option<&str>, ionapi: Option<&str>) -> Result<String, DynErr> {
    resolve_login_token_key_with_home(workspace, ionapi, None)
}

async fn try_silent_refresh_token(
    ws: &str,
    tok_mgr: &ln_auth::OAuth2TokenManager,
    ionapi: &Option<String>,
    discovered_ctx: &Option<WorkspaceContext>,
    home_override: Option<&Path>,
) -> Option<ln_auth::TokenData> {
    let cached = tok_mgr.load_token(ws)?;
    let rt = cached.refresh_token?;
    let cfg = if let Some(ip) = ionapi {
        ln_auth::IonapiConfig::load_from_path(Path::new(ip)).ok()
    } else {
        None
    }
    .or_else(|| discovered_ctx.as_ref().and_then(|c| c.find_ionapi_config()))
    .or_else(|| WorkspaceContext::load_ionapi_from_cloudenv_with_home(ws, None, home_override))
    .or_else(|| {
        discovered_ctx
            .as_ref()
            .and_then(|c| WorkspaceContext::load_ionapi_from_cloudenv_with_home(&c.env_name, None, home_override))
    })?;

    let new_tok = tok_mgr.refresh_access_token(&cfg, &rt).await.ok()?;
    let _ = tok_mgr.save_token(ws, new_tok.clone());
    if let Some(ctx) = discovered_ctx {
        let prefs_path = ctx
            .workspace_dir
            .join(".metadata")
            .join(".plugins")
            .join("org.eclipse.core.runtime")
            .join(".settings")
            .join("com.infor.erpln.jca.connectivity.prefs");
        if prefs_path.exists() {
            let _ = ln_auth::sync_connectivity_prefs(&prefs_path, ws, &cfg, None);
        }
    }
    Some(new_tok)
}

/// Shared status & silent-refresh / pending-OOB-exchange resolution used by `environments` and `login --status`.
pub async fn check_and_refresh_env_auth(
    workspace: Option<&str>,
    ionapi: Option<&str>,
    home_override: Option<&Path>,
) -> Result<(String, Option<WorkspaceContext>, ln_auth::AuthStatusReport), DynErr> {
    check_and_refresh_env_auth_with_env(None, workspace, ionapi, home_override).await
}

pub async fn check_and_refresh_env_auth_with_env(
    env_name: Option<&str>,
    workspace: Option<&str>,
    ionapi: Option<&str>,
    home_override: Option<&Path>,
) -> Result<(String, Option<WorkspaceContext>, ln_auth::AuthStatusReport), DynErr> {
    let (ws_owned, discovered_ctx) =
        resolve_login_context_with_home(env_name, workspace, ionapi, home_override)?;
    let tok_dir = token_cache_dir_for_home(home_override);
    let tok_mgr = ln_auth::OAuth2TokenManager::new(Some(tok_dir.clone()));
    let mut rep = ln_auth::check_auth_status(&ws_owned, Some(tok_dir.clone()), None);
    let ionapi_opt = ionapi.map(ToString::to_string);
    let cfg = resolve_ionapi_for_login(&ws_owned, ionapi_opt.as_deref(), discovered_ctx.as_ref(), home_override);
    if ionapi.is_some() {
        if let Some(ref c) = cfg {
            persist_ionapi_to_home_cloudenv(&ws_owned, c, home_override);
        }
    }
    if matches!(rep.status.as_str(), "needs_refresh" | "expired" | "missing") {
        if let Ok(Some(_tok)) = tok_mgr.get_valid_token(&ws_owned, cfg.as_ref()).await {
            if let (Some(ctx), Some(c)) = (discovered_ctx.as_ref(), cfg.as_ref()) {
                sync_prefs_after_token(Some(ctx), &ws_owned, c);
            }
            rep = ln_auth::check_auth_status(&ws_owned, Some(tok_dir), None);
        } else if matches!(rep.status.as_str(), "needs_refresh" | "expired")
            && try_silent_refresh_token(&ws_owned, &tok_mgr, &ionapi_opt, &discovered_ctx, home_override)
                .await
                .is_some()
        {
            rep = ln_auth::check_auth_status(&ws_owned, Some(tok_dir), None);
        }
    }
    Ok((ws_owned, discovered_ctx, rep))
}

pub(crate) fn persist_ionapi_to_home_cloudenv(
    ws: &str,
    cfg: &ln_auth::IonapiConfig,
    home_override: Option<&Path>,
) {
    let data_dir = data_dir_for_home(home_override);
    let prefs_path = data_dir.join("com.infor.erpln.jca.connectivity.cloudenv.prefs");
    let _ = ln_auth::sync_cloudenv_prefs(&prefs_path, ws, cfg);
}

pub(crate) fn persist_ionapi_copy(
    ws: &str,
    src_path: &Path,
    home_override: Option<&Path>,
) -> Result<PathBuf, DynErr> {
    let raw = std::fs::read_to_string(src_path)?;
    let _ = ln_auth::IonapiConfig::from_str(&raw)?;
    let data_dir = data_dir_for_home(home_override);
    std::fs::create_dir_all(&data_dir)?;
    let safe_ws: String = ws
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let dest = data_dir.join(format!("{safe_ws}.ionapi"));
    std::fs::write(&dest, raw)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o600));
    }
    Ok(dest)
}

pub(crate) fn resolve_ionapi_for_login(
    ws: &str,
    ionapi_path: Option<&str>,
    discovered_ctx: Option<&WorkspaceContext>,
    home_override: Option<&Path>,
) -> Option<ln_auth::IonapiConfig> {
    ionapi_path
        .and_then(|ip| ln_auth::IonapiConfig::load_from_path(Path::new(ip)).ok())
        .or_else(|| discovered_ctx.and_then(|c| c.find_ionapi_config()))
        .or_else(|| WorkspaceContext::load_ionapi_from_cloudenv_with_home(ws, None, home_override))
        .or_else(|| {
            discovered_ctx
                .and_then(|c| WorkspaceContext::load_ionapi_from_cloudenv_with_home(&c.env_name, None, home_override))
        })
}

pub(crate) fn sync_prefs_after_token(
    discovered_ctx: Option<&WorkspaceContext>,
    ws: &str,
    cfg: &ln_auth::IonapiConfig,
) {
    if let Some(ctx) = discovered_ctx {
        let prefs_path = ctx
            .workspace_dir
            .join(".metadata")
            .join(".plugins")
            .join("org.eclipse.core.runtime")
            .join(".settings")
            .join("com.infor.erpln.jca.connectivity.prefs");
        if prefs_path.exists() {
            let _ = ln_auth::sync_connectivity_prefs(&prefs_path, ws, cfg, None);
        }
    }
}

pub(crate) fn register_oob_protocol_handler() -> bool {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "skill-ln.exe".to_string());
        let cmd = format!("\"{}\" login --capture-oob \"%1\"", exe);
        let icon = format!("\"{}\",0", exe);
        let run_reg = |args: &[&str]| -> bool {
            std::process::Command::new("reg")
                .args(args)
                .status()
                .is_ok_and(|s| s.success())
        };
        run_reg(&["add", r"HKCU\Software\Classes\oob", "/ve", "/d", "URL:oob Protocol", "/f"])
            && run_reg(&["add", r"HKCU\Software\Classes\oob", "/v", "URL Protocol", "/d", "", "/f"])
            && run_reg(&["add", r"HKCU\Software\Classes\oob\DefaultIcon", "/ve", "/d", &icon, "/f"])
            && run_reg(&["add", r"HKCU\Software\Classes\oob\shell\open\command", "/ve", "/d", &cmd, "/f"])
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

fn open_browser_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

pub(crate) fn comp_type_and_name_from_path(p: &Path) -> Option<(String, String)> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    let ctype = match ext.as_str() {
        "tbl" => "table",
        "ses" => "session",
        "lib" => "library",
        "dmn" => "domain",
        "lbl" => "label",
        "mnu" => "menu",
        "rpt" => "report",
        "msg" => "message",
        "qst" | "que" => "question",
        "add" => "additional",
        "fnc" | "fun" => "function",
        "bus" => "businessobject",
        "cha" => "chart",
        _ => return None,
    };
    let stem = p.file_stem()?.to_str()?.to_string();
    Some((ctype.to_string(), stem))
}

pub(crate) fn format_compile_diagnostic_line(d: &ln_scm::build::CompileDiagnostic) -> String {
    let tag = if d.severity == "error" { "[ERROR]" } else { "(WARN) " };
    let src = if d.source.is_empty() {
        "<source>".to_string()
    } else if d.is_include {
        format!("{} [include]", d.source)
    } else {
        d.source.clone()
    };
    let lvl_or_code = if !d.level.is_empty() {
        format!(" [level={}]", d.level)
    } else if !d.code.is_empty() {
        format!(" ({})", d.code)
    } else {
        String::new()
    };
    let ctx = d
        .context
        .as_deref()
        .map(|c| format!(" [context={c}]"))
        .unwrap_or_default();
    format!("{tag} {src}:{}:{}: {}{}{}", d.line, d.column, d.message, lvl_or_code, ctx)
}

pub(crate) async fn probe_online_catalog_with_options(
    client: &ln_jca::client::HttpClient,
    act_p: &Path,
    validator: &mut ln_model::validator::ActivityValidator,
    opts: OnlineValidationOptions,
) {
    match resolve_online_references(client, act_p, &opts).await {
        Ok(resolved) => {
            validator.set_online_labels(resolved.labels);
            validator.set_online_domains(resolved.domains);
            if !resolved.components.is_empty() {
                validator.set_online_components(resolved.components);
            }
            let act_str = act_p.to_string_lossy().to_string();
            for msg in resolved.diagnostics {
                let sev = if validator.strict || msg.starts_with("[PERMISSION]") {
                    ln_model::validator::ValidationSeverity::Error
                } else {
                    ln_model::validator::ValidationSeverity::Warning
                };
                validator.report.add(&act_str, 1, 1, sev, &msg, 3);
            }
        }
        Err(e) => {
            eprintln!("[WARNING] Targeted online probe failed: {e}");
        }
    }
}

#[allow(dead_code)]
pub(crate) async fn probe_online_catalog(
    client: &ln_jca::client::HttpClient,
    act_p: &Path,
    validator: &mut ln_model::validator::ActivityValidator,
) {
    probe_online_catalog_with_options(client, act_p, validator, OnlineValidationOptions::default())
        .await;
}

pub(crate) fn is_daemon_disabled(no_daemon_flag: bool) -> bool {
    no_daemon_flag
        || matches!(
            std::env::var("LN_NO_DAEMON").ok().as_deref().map(str::trim),
            Some("1") | Some("true") | Some("TRUE") | Some("yes") | Some("YES")
        )
}

pub(crate) fn resolve_daemon_workspace(ws_global_ref: Option<&Path>) -> Option<PathBuf> {
    if let Ok(ctx) = WorkspaceContext::discover(ws_global_ref, None) {
        return Some(ctx.workspace_dir);
    }
    if let Some(p) = ws_global_ref {
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
    }
    if let Ok(ws_env) = std::env::var("LN_WORKSPACE") {
        let p = PathBuf::from(ws_env.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

fn is_skill_ln_exe(exe: &Path) -> bool {
    exe.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("skill-ln"))
}

fn resolve_daemon_executable(allow_sibling_bin: bool) -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    if is_skill_ln_exe(&current) {
        return Some(current);
    }
    if allow_sibling_bin {
        let bin_name = if cfg!(windows) { "skill-ln.exe" } else { "skill-ln" };
        if let Some(sibling) = current.parent().and_then(|p| p.parent()).map(|p| p.join(bin_name)) {
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    None
}

async fn spawn_background_daemon(
    ws_dir: Option<&Path>,
    idle_timeout: Option<u64>,
    allow_sibling_bin: bool,
) -> Result<(), DynErr> {
    use std::process::{Command, Stdio};

    let exe = resolve_daemon_executable(allow_sibling_bin)
        .ok_or_else(|| "Daemon auto-start skipped: skill-ln binary not active".to_string())?;

    let lock_file = ln_daemon::get_daemon_lock_file(ws_dir);
    let reg_file = ln_daemon::get_daemon_reg_file(ws_dir);
    if let Ok(guard) = ln_eclipse_compat::try_acquire_file_lock(&lock_file) {
        if reg_file.exists() {
            let _ = std::fs::remove_file(&reg_file);
        }
        drop(guard);
    }

    let mut cmd = Command::new(exe);
    if let Some(ws) = ws_dir {
        cmd.arg("--workspace").arg(ws);
    }
    cmd.arg("daemon").arg("--start").arg("--foreground");
    if let Some(t) = idle_timeout {
        cmd.arg("--idle-timeout").arg(t.to_string());
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    let mut child = spawn_detached_no_inherit(&mut cmd)?;

    #[cfg(not(windows))]
    let mut child = cmd.spawn()?;

    let client = ln_daemon::DaemonClient::new(ws_dir);

    for _ in 0..100 {
        if client.ping().await.is_ok() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            if client.ping().await.is_ok() {
                return Ok(());
            }
            return Err(format!("Daemon process exited early with status {status}").into());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    Err("Timed out waiting for ln-daemon readiness".into())
}

#[cfg(windows)]
fn spawn_detached_no_inherit(
    cmd: &mut std::process::Command,
) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    use std::sync::Mutex;

    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const STD_ERROR_HANDLE: u32 = (-12i32) as u32;
    const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> *mut std::ffi::c_void;
        fn GetHandleInformation(hObject: *mut std::ffi::c_void, lpdwFlags: *mut u32) -> i32;
        fn SetHandleInformation(hObject: *mut std::ffi::c_void, dwMask: u32, dwFlags: u32) -> i32;
    }

    static SPAWN_LOCK: Mutex<()> = Mutex::new(());
    let _guard = SPAWN_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let mut saved: Vec<(*mut std::ffi::c_void, u32)> = Vec::new();
    for std_id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: Querying and temporarily clearing HANDLE_FLAG_INHERIT on standard handles
        // while holding SPAWN_LOCK prevents detached daemons from holding parent pipes open.
        unsafe {
            let h = GetStdHandle(std_id);
            if !h.is_null() && h as isize != -1 {
                let mut flags: u32 = 0;
                if GetHandleInformation(h, &mut flags) != 0 && (flags & HANDLE_FLAG_INHERIT) != 0 {
                    SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0);
                    saved.push((h, flags));
                }
            }
        }
    }

    cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    let res = cmd.spawn();

    for (h, flags) in saved {
        unsafe {
            SetHandleInformation(h, HANDLE_FLAG_INHERIT, flags & HANDLE_FLAG_INHERIT);
        }
    }

    res
}

async fn attach_or_auto_start_daemon(client: &ln_jca::client::HttpClient, ws_dir: &Path) {
    let daemon_client = ln_daemon::DaemonClient::new(Some(ws_dir));
    if daemon_client.ping().await.is_ok() {
        let transport = std::sync::Arc::new(ln_daemon::LnDaemonTransport::new(daemon_client));
        client.set_daemon_transport(transport);
        return;
    }

    if spawn_background_daemon(Some(ws_dir), None, false).await.is_ok() {
        let fresh_client = ln_daemon::DaemonClient::new(Some(ws_dir));
        let transport = std::sync::Arc::new(ln_daemon::LnDaemonTransport::new(fresh_client));
        client.set_daemon_transport(transport);
    }
}

async fn stop_daemon_and_wait(
    client: &ln_daemon::DaemonClient,
    reg_file: &Path,
    lock_file: &Path,
) {
    if client.get_info().is_ok() {
        let _ = client.shutdown().await;
        for _ in 0..40 {
            if !reg_file.exists() {
                if let Ok(guard) = ln_eclipse_compat::try_acquire_file_lock(lock_file) {
                    drop(guard);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
    if reg_file.exists() {
        if let Ok(guard) = ln_eclipse_compat::try_acquire_file_lock(lock_file) {
            let _ = std::fs::remove_file(reg_file);
            drop(guard);
        }
    }
}

async fn start_daemon_command(
    ws_dir: Option<&Path>,
    client: &ln_daemon::DaemonClient,
    foreground: bool,
    idle_timeout: Option<u64>,
    token: Option<&str>,
    verb: &str,
) -> Result<(), DynErr> {
    if foreground {
        let idle = idle_timeout
            .or_else(|| std::env::var("LN_DAEMON_IDLE_TIMEOUT").ok().and_then(|v| v.parse().ok()))
            .unwrap_or(1800);
        ln_daemon::DaemonServer::with_timeouts(ws_dir, 0, idle, 60)
            .run()
            .await?;
        return Ok(());
    }

    let label = if client.ping().await.is_ok() {
        "Already running"
    } else {
        spawn_background_daemon(ws_dir, idle_timeout, true).await?;
        verb
    };
    if let Some(tok) = token {
        let _ = client.update_token(tok).await;
    }
    if let Ok(info) = client.get_info() {
        println!(
            "[DAEMON] {label} Single-Leader daemon (PID={}, Port={}, Workspace={}).",
            info.pid, info.port, info.workspace
        );
    } else {
        println!("[DAEMON] {label} Single-Leader daemon.");
    }
    Ok(())
}

pub(crate) async fn resolve_ctx_and_client_with_options(
    no_daemon: bool,
    workspace: Option<&Path>,
    activity: Option<&Path>,
) -> Result<(WorkspaceContext, ln_jca::client::HttpClient), DynErr> {
    let ctx = WorkspaceContext::discover(workspace, activity)?;
    let client = ctx.build_authenticated_client().await?;
    if !is_daemon_disabled(no_daemon) {
        attach_or_auto_start_daemon(&client, &ctx.workspace_dir).await;
    }
    Ok((ctx, client))
}

pub(crate) fn resolve_activity_path(
    ctx: &WorkspaceContext,
    activity_arg: Option<&str>,
    project_arg: Option<&str>,
) -> (Option<PathBuf>, String, String) {
    let mut act_path: Option<PathBuf> = None;
    let mut meta: Option<ActivityDotProject> = None;

    if let Some(a) = activity_arg.filter(|s| !s.trim().is_empty()) {
        let direct = PathBuf::from(a);
        if direct.exists() && direct.is_dir() {
            meta = ActivityDotProject::from_activity_dir(&direct).ok();
            act_path = Some(direct);
        } else if let Ok((p, m)) = ctx.resolve_activity(Some(a)) {
            meta = Some(m);
            act_path = Some(p);
        }
    }

    if act_path.is_none() {
        if let Some(def) = &ctx.default_activity_dir {
            meta = ActivityDotProject::from_activity_dir(def).ok();
            act_path = Some(def.clone());
        }
    }

    let project_name = project_arg
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .or_else(|| meta.as_ref().map(|m| m.project_name.clone()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "EXTce01108".to_string());

    let dev_cp = meta
        .as_ref()
        .map(|m| m.dev_repo_address.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{project_name}_dev"));

    (act_path, project_name, dev_cp)
}

pub(crate) fn resolve_validate_activity_path(
    ws_global_ref: Option<&Path>,
    activity_path: Option<&str>,
) -> PathBuf {
    let act_trimmed = activity_path.map(str::trim).filter(|s| !s.is_empty());
    if let Some(a) = act_trimmed {
        let direct = PathBuf::from(a);
        if direct.is_dir() {
            return direct;
        }
    }

    if let Some(ws_ref) = ws_global_ref {
        let ws_dir = if ws_ref.is_dir() {
            Some(ws_ref.to_path_buf())
        } else {
            ws_ref.to_str().and_then(WorkspaceContext::resolve_workspace_arg)
        };
        if let Some(ws_d) = ws_dir {
            if let Some(spec) = act_trimmed {
                let in_ws = ws_d.join(spec);
                if in_ws.is_dir() {
                    return in_ws;
                }
                if let Ok(entries) = std::fs::read_dir(&ws_d) {
                    for entry in entries.filter_map(|e| e.ok()) {
                        let p = entry.path();
                        if !p.is_dir() {
                            continue;
                        }
                        if let Ok(meta) = ActivityDotProject::from_activity_dir(&p) {
                            if meta.task_name.eq_ignore_ascii_case(spec)
                                || p.file_name().and_then(|s| s.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(spec))
                            {
                                return p;
                            }
                        }
                    }
                }
            } else if let Ok(entries) = std::fs::read_dir(&ws_d) {
                let mut candidates: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.is_dir() && p.join(".project").exists())
                    .collect();
                candidates.sort();
                if let Some(first) = candidates.into_iter().next() {
                    return first;
                }
            }
        }
    }

    if let Ok(ctx) = WorkspaceContext::discover(ws_global_ref, None) {
        if let (Some(resolved), _, _) = resolve_activity_path(&ctx, activity_path, None) {
            return resolved;
        }
    }
    PathBuf::from(activity_path.unwrap_or("."))
}

fn parse_component_refs(raw: &str) -> Vec<ComponentRef> {
    raw.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|item| {
            if let Some((ct, name)) = item.split_once(':') {
                ComponentRef {
                    comp_type: ct.trim().to_lowercase(),
                    name: name.trim().to_string(),
                }
            } else {
                let comp_type = if item.contains("m0") {
                    "session"
                } else if item.contains("dll") {
                    "library"
                } else if item.contains('.') {
                    "domain"
                } else {
                    "table"
                };
                ComponentRef {
                    comp_type: comp_type.to_string(),
                    name: item.to_string(),
                }
            }
        })
        .collect()
}

#[inline(never)]
pub async fn execute_command(cmd: Commands) -> Result<(), DynErr> {
    execute_command_with_options(cmd, None, false).await
}

type BoxedCmdFuture<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), DynErr>> + 'a>>;

#[inline(never)]
fn box_auth_env<'a>(
    cmd: AuthCommands,
    ws_global_ref: Option<&'a Path>,
    global_workspace: Option<&'a str>,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_auth_env(cmd, ws_global_ref, global_workspace))
}

#[inline(never)]
fn box_project_activity<'a>(
    cmd: ProjectCommands,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_project_activity_cmds(cmd, ws_global_ref, no_daemon))
}

#[inline(never)]
fn box_explorer_get<'a>(
    cmd: Box<Commands>,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_explorer_get_cmds(*cmd, ws_global_ref, no_daemon))
}

#[inline(never)]
fn box_scm_ops<'a>(
    cmd: Box<Commands>,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_scm_ops_cmds(*cmd, ws_global_ref, no_daemon))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_save_component<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    comp_type: String,
    name: String,
    activity: Option<String>,
    project: Option<String>,
    source_file: Option<String>,
    auto_checkout: bool,
    strict: bool,
    vsc: bool,
    audit: bool,
    online_precheck: bool,
    no_cache: bool,
    check_tiv: bool,
    check_permissions: bool,
    no_dependents: bool,
    force: bool,
    is_json: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_save_component_cmd(
        ws_global_ref,
        no_daemon,
        comp_type,
        name,
        activity,
        project,
        source_file,
        auto_checkout,
        strict,
        vsc,
        audit,
        online_precheck,
        no_cache,
        check_tiv,
        check_permissions,
        no_dependents,
        force,
        is_json,
    ))
}

#[inline(never)]
fn box_checkin_component<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    comp_type: String,
    name: String,
    activity: String,
    project: Option<String>,
    comment: Option<String>,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_checkin_component_cmd(
        ws_global_ref,
        no_daemon,
        comp_type,
        name,
        activity,
        project,
        comment,
    ))
}

#[inline(never)]
fn box_prepare_end_activity<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    activity: String,
    project: Option<String>,
    skip_vsc: bool,
    json: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_prepare_end_activity_cmd(
        ws_global_ref,
        no_daemon,
        activity,
        project,
        skip_vsc,
        json,
    ))
}

#[inline(never)]
fn box_project_scm<'a>(
    cmd: Box<Commands>,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    match *cmd {
        Commands::Explorer { .. }
        | Commands::GetComponent { .. }
        | Commands::SyncReference { .. }
        | Commands::CloneComponent { .. } => box_explorer_get(cmd, ws_global_ref, no_daemon),

        Commands::SaveComponent {
            comp_type,
            name,
            activity,
            project,
            source_file,
            auto_checkout,
            strict,
            vsc,
            audit,
            online_precheck,
            no_cache,
            check_tiv,
            check_permissions,
            no_dependents,
            force,
            json,
        } => box_save_component(
            ws_global_ref,
            no_daemon,
            comp_type,
            name,
            activity,
            project,
            source_file,
            auto_checkout,
            strict,
            vsc,
            audit,
            online_precheck,
            no_cache,
            check_tiv,
            check_permissions,
            no_dependents,
            force,
            json,
        ),

        Commands::CheckinComponent {
            comp_type,
            name,
            activity,
            project,
            comment,
        } => box_checkin_component(ws_global_ref, no_daemon, comp_type, name, activity, project, comment),

        Commands::PrepareEndActivity {
            activity,
            project,
            skip_vsc,
            json,
        } => box_prepare_end_activity(ws_global_ref, no_daemon, activity, project, skip_vsc, json),

        _ => box_scm_ops(cmd, ws_global_ref, no_daemon),
    }
}

#[inline(never)]
fn box_code_intel<'a>(
    cmd: CodeIntelCommands,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_code_intel(cmd, ws_global_ref, no_daemon))
}

#[inline(never)]
fn box_yaml_generators<'a>(
    cmd: GenCommands,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_yaml_generators(cmd, ws_global_ref, no_daemon))
}

#[inline(never)]
fn box_leaf_generators<'a>(
    cmd: GenCommands,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    match cmd {
        GenCommands::Label { code, description, context, language, height, length, keyword, activity, push } => {
            box_label_cmd(ws_global_ref, no_daemon, code, description, context, language, height, length, keyword, activity, push)
        }
        GenCommands::Message { code, severity, language, text, description, activity, push } => {
            box_message_cmd(ws_global_ref, no_daemon, code, severity, language, text, description, activity, push)
        }
        GenCommands::Question { code, domain, severity, default_answer, language, text, description, activity, push } => {
            box_question_cmd(ws_global_ref, no_daemon, code, domain, severity, default_answer, language, text, description, activity, push)
        }
        GenCommands::Function { code, description, script_file, activity, push } => {
            box_function_cmd(ws_global_ref, no_daemon, code, description, script_file, activity, push)
        }
        GenCommands::Additional { code, description, keyword1, keyword2, keyword3, content_file, activity, push } => {
            box_additional_cmd(ws_global_ref, no_daemon, code, description, keyword1, keyword2, keyword3, content_file, activity, push)
        }
        GenCommands::Report { code, paper_width, description, script_file, activity, from_server, table, report_type, used_index, input_fields, push } => {
            box_report_cmd(ws_global_ref, no_daemon, code, paper_width, description, script_file, activity, from_server, table, report_type, used_index, input_fields, push)
        }
        _ => unreachable!(),
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_label_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    context: Option<u8>,
    language: Option<usize>,
    height: Option<usize>,
    length: Option<usize>,
    keyword: Option<String>,
    activity: String,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_label_cmd(ws_global_ref, no_daemon, code, description, context, language, height, length, keyword, activity, push))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_message_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    severity: String,
    language: usize,
    text: Option<String>,
    description: Option<String>,
    activity: String,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_message_cmd(ws_global_ref, no_daemon, code, severity, language, text, description, activity, push))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_question_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    domain: Option<String>,
    severity: String,
    default_answer: String,
    language: usize,
    text: Option<String>,
    description: Option<String>,
    activity: String,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_question_cmd(ws_global_ref, no_daemon, code, domain, severity, default_answer, language, text, description, activity, push))
}

#[inline(never)]
fn box_function_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    script_file: Option<String>,
    activity: String,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_function_cmd(ws_global_ref, no_daemon, code, description, script_file, activity, push))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_additional_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    keyword1: Option<String>,
    keyword2: Option<String>,
    keyword3: Option<String>,
    content_file: Option<String>,
    activity: String,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_additional_cmd(ws_global_ref, no_daemon, code, description, keyword1, keyword2, keyword3, content_file, activity, push))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_report_cmd<'a>(
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
    code: String,
    paper_width: String,
    description: Option<String>,
    script_file: Option<String>,
    activity: String,
    from_server: bool,
    table: Option<String>,
    report_type: String,
    used_index: String,
    input_fields: Vec<String>,
    push: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_report_command(ws_global_ref, no_daemon, code, paper_width, description, script_file, activity, from_server, table, report_type, used_index, input_fields, push))
}

#[inline(never)]
fn box_model_build<'a>(
    cmd: BuildCommands,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_model_build(cmd, ws_global_ref, no_daemon))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn box_deploy_test<'a>(
    comp_type: String,
    name: String,
    activity: String,
    mode: String,
    dry_run: bool,
    no_checkin: bool,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_deploy_test(
        comp_type,
        name,
        activity,
        mode,
        dry_run,
        no_checkin,
        ws_global_ref,
        no_daemon,
    ))
}

#[inline(never)]
fn box_vsc<'a>(
    action: VscAction,
    ws_global_ref: Option<&'a Path>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    Box::pin(exec_vsc(action, ws_global_ref, no_daemon))
}

#[inline(never)]
fn box_local_tools<'a>(cmd: ToolsCommands) -> BoxedCmdFuture<'a> {
    Box::pin(exec_local_tools(cmd))
}

#[inline(never)]
fn dispatch_command_boxed<'a>(
    cmd: Box<Commands>,
    ws_global_ref: Option<&'a Path>,
    global_workspace: Option<&'a str>,
    no_daemon: bool,
) -> BoxedCmdFuture<'a> {
    match *cmd {
        Commands::Auth(a) => box_auth_env(a, ws_global_ref, global_workspace),

        Commands::Proj(p) => box_project_activity(p, ws_global_ref, no_daemon),

        Commands::Explorer { .. }
        | Commands::GetComponent { .. }
        | Commands::SyncReference { .. }
        | Commands::CloneComponent { .. }
        | Commands::CheckoutComponent { .. }
        | Commands::UncheckoutComponent { .. }
        | Commands::PutComponent { .. }
        | Commands::CompileComponent { .. }
        | Commands::SaveComponent { .. }
        | Commands::CheckinComponent { .. }
        | Commands::CheckoutActivity { .. }
        | Commands::CheckinActivity { .. }
        | Commands::EndActivity { .. }
        | Commands::PrepareEndActivity { .. }
        | Commands::SyncActivity { .. } => box_project_scm(cmd, ws_global_ref, no_daemon),

        Commands::CodeIntel(c) => box_code_intel(c, ws_global_ref, no_daemon),

        Commands::Gen(g) => match g {
            GenCommands::Table { .. }
            | GenCommands::Domain { .. }
            | GenCommands::Session { .. }
            | GenCommands::Library { .. }
            | GenCommands::Menu { .. }
            | GenCommands::Component { .. }
            | GenCommands::Pipeline { .. } => box_yaml_generators(g, ws_global_ref, no_daemon),

            GenCommands::Label { .. }
            | GenCommands::Message { .. }
            | GenCommands::Question { .. }
            | GenCommands::Function { .. }
            | GenCommands::Additional { .. }
            | GenCommands::Report { .. } => box_leaf_generators(g, ws_global_ref, no_daemon),
        },

        Commands::BuildTools(b) => box_model_build(b, ws_global_ref, no_daemon),

        Commands::DeployTest {
            comp_type,
            name,
            activity,
            mode,
            dry_run,
            no_checkin,
        } => box_deploy_test(
            comp_type,
            name,
            activity,
            mode,
            dry_run,
            no_checkin,
            ws_global_ref,
            no_daemon,
        ),

        Commands::Tools(ToolsCommands::Vsc { action }) => box_vsc(action, ws_global_ref, no_daemon),

        Commands::Tools(tc) => box_local_tools(tc),
    }
}

pub async fn execute_command_with_workspace(
    cmd: Commands,
    global_workspace: Option<String>,
) -> Result<(), DynErr> {
    Box::pin(execute_command_with_options(cmd, global_workspace, false)).await
}

#[inline(never)]
pub async fn execute_command_with_options(
    cmd: Commands,
    global_workspace: Option<String>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    let ws_global_path = resolve_ws_override_path(global_workspace.as_deref());
    let ws_global_ref = ws_global_path.as_deref();
    dispatch_command_boxed(Box::new(cmd), ws_global_ref, global_workspace.as_deref(), no_daemon).await
}

#[inline(never)]
async fn exec_auth_env(
    cmd: AuthCommands,
    ws_global_ref: Option<&Path>,
    global_workspace: Option<&str>,
) -> Result<(), DynErr> {
    match cmd {
        AuthCommands::Workspace { list: _, activities } => {
            println!("=== Infor LN Customer Workspaces ===");
            let mut roots = Vec::new();
            if let Ok(ws_env) = std::env::var("LN_WORKSPACE") {
                let p = PathBuf::from(ws_env);
                if p.exists() {
                    roots.push(p);
                }
            }
            if let Some(docs) = dirs::document_dir() {
                let ws_base = docs.join("workspace_lnstudio");
                if ws_base.exists() {
                    if let Ok(entries) = std::fs::read_dir(&ws_base) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.is_dir() && p.join(".metadata").exists() && !roots.contains(&p) {
                                roots.push(p);
                            }
                        }
                    }
                }
            }
            if roots.is_empty() {
                if let Ok(ctx) = WorkspaceContext::discover(None, None) {
                    roots.push(ctx.workspace_dir);
                }
            }
            for ws in &roots {
                println!("  - Workspace: {} ({})", ws.file_name().unwrap_or_default().to_string_lossy(), ws.display());
                if activities {
                    if let Ok(entries) = std::fs::read_dir(ws) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.is_dir() && p.join(".project").exists() {
                                println!("      * Activity: {}", e.file_name().to_string_lossy());
                            }
                        }
                    }
                }
            }
            if roots.is_empty() {
                println!("  (no Eclipse LN Studio workspaces discovered; set LN_WORKSPACE)");
            }
        }

        AuthCommands::Environments { workspace_root } => {
            let ws_override = workspace_root.as_deref().map(Path::new).or(ws_global_ref);
            let ctx = WorkspaceContext::discover(ws_override, None)?;
            let settings_dir = ctx
                .workspace_dir
                .join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
            let conn_file = settings_dir.join("com.infor.erpln.jca.connectivity.prefs");
            let conns = ln_auth::read_connectivity_prefs(&conn_file).unwrap_or_default();
            let (_token_key, _ctx, auth_rep) =
                check_and_refresh_env_auth(Some(ctx.workspace_dir.to_string_lossy().as_ref()), None, None).await?;

            println!("=== Configured Environments ===");
            println!("  Environment: {}", ctx.env_name);
            println!("  Endpoint:    {}", ctx.endpoint_url);
            println!("  Company:     {}", ctx.company);
            println!("  TokenState:  {}", auth_rep.status);
            for (name, props) in conns {
                let st = props.get("State").map(|s| s.as_str()).unwrap_or("");
                println!("  - Connection: {} [{}]", name, st);
            }
        }

        AuthCommands::Login {
            ionapi,
            env_name,
            status,
            check_only,
            json: is_json,
            register_protocol,
            wait,
            exchange_pending,
            code,
            redirect_url,
            no_browser,
            access_token,
            refresh_token,
            expires_in,
            token_stdin,
            capture_oob,
        } => {
            let tok_dir = token_cache_dir_for_home(None);
            let tok_mgr = ln_auth::OAuth2TokenManager::new(Some(tok_dir.clone()));

            if let Some(uri) = capture_oob {
                if let Some((code_val, state_val)) = ln_auth::parse_oob_uri(&uri) {
                    let saved = tok_mgr.write_captured_oob_code(&code_val, state_val.as_deref())?;
                    if is_json {
                        println!("{}", json!({ "status": "captured", "path": saved.to_string_lossy() }));
                    } else {
                        println!("[SUCCESS] Captured OOB authorization code -> {:?}", saved);
                    }
                    return Ok(());
                }
                return Err("Could not extract authorization code from OOB URI.".into());
            }

            if register_protocol {
                let ok = register_oob_protocol_handler();
                if is_json {
                    println!("{}", json!({ "status": if ok { "success" } else { "error" }, "protocol_registered": ok }));
                } else if ok {
                    println!("[SUCCESS] Registered full oob:// protocol handler in HKCU.");
                } else {
                    eprintln!("[ERROR] Failed to register oob:// protocol handler");
                }
                return Ok(());
            }

            let (ws_owned, discovered_ctx) = resolve_login_context_with_home(
                env_name.as_deref(),
                global_workspace,
                ionapi.as_deref(),
                None,
            )?;
            let ws = ws_owned.as_str();
            let cfg_opt = resolve_ionapi_for_login(ws, ionapi.as_deref(), discovered_ctx.as_ref(), None);
            let daemon_ws_dir: Option<PathBuf> = discovered_ctx
                .as_ref()
                .map(|c| c.workspace_dir.clone())
                .or_else(|| ws_global_ref.filter(|p| p.is_dir()).map(Path::to_path_buf));

            if status || check_only {
                let (resolved_ws, _ctx, rep) = check_and_refresh_env_auth_with_env(
                    env_name.as_deref(),
                    global_workspace,
                    ionapi.as_deref(),
                    None,
                )
                .await?;
                let is_valid = rep.status == "valid";
                let exp = rep.expires_in.unwrap_or(0.0);
                let st_name = rep.status.as_str();
                let ionapi_resolved = cfg_opt.is_some();

                if is_json {
                    println!(
                        "{}",
                        json!({
                            "workspace": resolved_ws,
                            "status": st_name,
                            "valid": is_valid,
                            "expires_in": exp,
                            "ionapi_resolved": ionapi_resolved
                        })
                    );
                } else {
                    println!("Auth Status for '{}':", resolved_ws);
                    println!("  Valid: {}", is_valid);
                    println!("  Expires in: {}s", exp);
                    println!("  Status: {}", st_name);
                    if !is_valid && !ionapi_resolved {
                        println!("  Hint: {}", ln_auth::format_missing_ionapi_error(&resolved_ws, st_name));
                    } else if !is_valid {
                        println!(
                            "  Next: skill-ln login --workspace {} --wait (or --no-browser)",
                            resolved_ws
                        );
                    }
                }
                return Ok(());
            }

            // Channel 3: Direct user token handoff (--access-token, --token-stdin, or LN_ACCESS_TOKEN)
            let direct_token_input: Option<String> = if let Some(raw) = access_token.as_deref() {
                Some(raw.to_string())
            } else if token_stdin {
                use std::io::Read;
                let mut buf = String::new();
                std::io::stdin().read_to_string(&mut buf)?;
                let trimmed = buf.trim().to_string();
                if trimmed.is_empty() {
                    return Err("No access token provided on stdin for --token-stdin".into());
                }
                Some(trimmed)
            } else if code.is_none() && redirect_url.is_none() && !exchange_pending {
                std::env::var("LN_ACCESS_TOKEN")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            } else {
                None
            };

            if let Some(raw_tok) = direct_token_input {
                let tok = tok_mgr.ingest_direct_token(
                    ws,
                    &raw_tok,
                    refresh_token.as_deref(),
                    expires_in,
                    cfg_opt.as_ref(),
                )?;
                if let (Some(ip), Some(cfg)) = (ionapi.as_deref(), cfg_opt.as_ref()) {
                    persist_ionapi_to_home_cloudenv(ws, cfg, None);
                    let _ = persist_ionapi_copy(ws, Path::new(ip), None);
                }
                if let Some(ref cfg) = cfg_opt {
                    sync_prefs_after_token(discovered_ctx.as_ref(), ws, cfg);
                }
                if let Some(ref dws) = daemon_ws_dir {
                    let _ = ln_daemon::DaemonClient::new(Some(dws))
                        .update_token(&tok.access_token)
                        .await;
                }
                if is_json {
                    println!(
                        "{}",
                        json!({
                            "workspace": ws,
                            "status": "authenticated",
                            "source": "direct_token",
                            "expires_in": tok.expires_in,
                            "expires_at": tok.expires_at,
                        })
                    );
                } else {
                    println!(
                        "[SUCCESS] Cached direct access token for '{}' ({:.0}s remaining).",
                        ws,
                        tok.expires_in.unwrap_or(0.0)
                    );
                }
                return Ok(());
            }

            if code.is_some() || redirect_url.is_some() || exchange_pending {
                let raw_input = redirect_url.as_deref().or(code.as_deref());
                let auth_code = if let Some(raw) = raw_input {
                    ln_auth::extract_auth_code_from_input(raw)?
                } else {
                    tok_mgr
                        .read_pending_code_for_env(ws, None, 600.0)
                        .ok_or_else(|| format!("No pending captured OOB authorization code found for '{ws}'. Run `skill-ln login --workspace {ws}` first."))?
                };
                let cfg = cfg_opt.ok_or_else(|| {
                    ln_auth::format_missing_ionapi_error(ws, "code_exchange")
                })?;
                let tok = tok_mgr.exchange_authorization_code(&cfg, &auth_code, None).await?;
                tok_mgr.save_token(ws, tok.clone())?;
                tok_mgr.clear_pending_auth_files(ws);
                if let Some(ip) = ionapi.as_deref() {
                    persist_ionapi_to_home_cloudenv(ws, &cfg, None);
                    let _ = persist_ionapi_copy(ws, Path::new(ip), None);
                }
                sync_prefs_after_token(discovered_ctx.as_ref(), ws, &cfg);
                if let Some(ref dws) = daemon_ws_dir {
                    let _ = ln_daemon::DaemonClient::new(Some(dws))
                        .update_token(&tok.access_token)
                        .await;
                }
                if is_json {
                    println!("{}", json!({ "workspace": ws, "status": "authenticated", "expires_in": tok.expires_in }));
                } else {
                    println!("[SUCCESS] Exchanged authorization code and saved OAuth2 token for '{}'.", ws);
                }
                return Ok(());
            }

            match tok_mgr.get_valid_token(ws, cfg_opt.as_ref()).await {
                Ok(Some(tok)) => {
                    if let Some(ref cfg) = cfg_opt {
                        if let Some(ip) = ionapi.as_deref() {
                            persist_ionapi_to_home_cloudenv(ws, cfg, None);
                            let _ = persist_ionapi_copy(ws, Path::new(ip), None);
                        }
                        sync_prefs_after_token(discovered_ctx.as_ref(), ws, cfg);
                    }
                    if let Some(ref dws) = daemon_ws_dir {
                        let _ = ln_daemon::DaemonClient::new(Some(dws))
                            .update_token(&tok.access_token)
                            .await;
                    }
                    if is_json {
                        println!("{}", json!({ "workspace": ws, "status": "valid", "expires_in": tok.expires_in }));
                    } else {
                        println!("[AUTH] Workspace '{}' token valid ({:?}s remaining).", ws, tok.expires_in);
                    }
                    return Ok(());
                }
                Ok(None) => {}
                Err(e) => return Err(e.into()),
            }

            let cfg = match cfg_opt {
                Some(c) => c,
                None => {
                    let rep = ln_auth::check_auth_status(ws, Some(tok_dir), None);
                    let msg = ln_auth::format_missing_ionapi_error(ws, &rep.status);
                    if is_json {
                        println!(
                            "{}",
                            json!({
                                "workspace": ws,
                                "status": "ionapi_missing",
                                "token_status": rep.status,
                                "ionapi_resolved": false,
                                "error": msg,
                            })
                        );
                    }
                    return Err(msg.into());
                }
            };

            let state = ln_auth::generate_oauth_state();
            let auth_url = tok_mgr.build_authorization_url(&cfg, None, Some(&state));
            let _ = tok_mgr.save_pending_auth_session(ws, &state, ionapi.as_deref());
            if !no_browser {
                let _ = register_oob_protocol_handler();
                open_browser_url(&auth_url);
            }

            if let Some(wait_secs) = wait {
                let deadline = std::time::Instant::now() + Duration::from_secs_f64(wait_secs.max(1.0));
                while std::time::Instant::now() < deadline {
                    if let Some(captured) = tok_mgr.read_pending_code_for_env(ws, Some(&state), 600.0) {
                        let tok = tok_mgr.exchange_authorization_code(&cfg, &captured, None).await?;
                        tok_mgr.save_token(ws, tok.clone())?;
                        tok_mgr.clear_pending_auth_files(ws);
                        if let Some(ip) = ionapi.as_deref() {
                            persist_ionapi_to_home_cloudenv(ws, &cfg, None);
                            let _ = persist_ionapi_copy(ws, Path::new(ip), None);
                        }
                        sync_prefs_after_token(discovered_ctx.as_ref(), ws, &cfg);
                        if let Some(ref dws) = daemon_ws_dir {
                            let _ = ln_daemon::DaemonClient::new(Some(dws))
                                .update_token(&tok.access_token)
                                .await;
                        }
                        if is_json {
                            println!("{}", json!({ "workspace": ws, "status": "authenticated", "expires_in": tok.expires_in }));
                        } else {
                            println!("[SUCCESS] Captured OOB code and saved OAuth2 token for '{}'.", ws);
                        }
                        return Ok(());
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }

            if is_json {
                println!(
                    "{}",
                    json!({
                        "workspace": ws,
                        "status": "auth_required",
                        "auth_url": auth_url,
                        "state": state,
                        "next_commands": [
                            format!("skill-ln login --workspace {} --redirect-url \"<oob_url>\"", ws),
                            format!("skill-ln login --workspace {} --exchange-pending", ws)
                        ]
                    })
                );
                return Err(format!("Authentication required for '{}' (see auth_url in JSON output).", ws).into());
            }
            let mut banner = ln_auth::format_auth_alert_banner(ws, Some(&auth_url));
            banner.push_str(&format!(
                "\nNext step after browser sign-in:\n  skill-ln login --workspace {} --redirect-url \"<oob_url>\"\n  or: skill-ln login --workspace {} --exchange-pending\n",
                ws, ws
            ));
            return Err(banner.into());
        }

        AuthCommands::Connect { ionapi, manual_auth: _ } => {
            let discovered_ctx = WorkspaceContext::discover(ws_global_ref, None).ok();
            let ws = if let Some(ref ctx) = discovered_ctx {
                ctx.env_name.clone()
            } else if let Some(w) = global_workspace {
                let p = Path::new(w);
                if p.exists() || w.contains('\\') || w.contains('/') {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(w)
                        .to_string()
                } else {
                    w.to_string()
                }
            } else {
                WorkspaceContext::discover(None, None)?.env_name
            };
            let path = PathBuf::from(&ionapi);
            if !path.exists() {
                return Err(format!(".ionapi file not found at: {}", ionapi).into());
            }
            let cfg = ln_auth::IonapiConfig::load_from_path(&path)?;
            persist_ionapi_to_home_cloudenv(&ws, &cfg, None);
            let _ = persist_ionapi_copy(&ws, &path, None)?;

            if let Some(ref ctx) = discovered_ctx {
                let conn_prefs = ctx
                    .workspace_dir
                    .join(".metadata/.plugins/org.eclipse.core.runtime/.settings/com.infor.erpln.jca.connectivity.prefs");
                if conn_prefs.exists() {
                    ln_auth::sync_connectivity_prefs(&conn_prefs, &ws, &cfg, None)?;
                }
                let refreshed_ctx = WorkspaceContext::discover(Some(&ctx.workspace_dir), None)
                    .unwrap_or_else(|_| ctx.clone());
                let tok_dir = token_cache_dir_for_home(None);
                let has_env_tok = std::env::var("LN_ACCESS_TOKEN")
                    .ok()
                    .is_some_and(|s| !s.trim().is_empty());
                let auth_rep = ln_auth::check_auth_status(&ws, Some(tok_dir), None);
                let has_valid_or_sa = has_env_tok
                    || auth_rep.access_token.is_some()
                    || cfg.has_service_account();
                if has_valid_or_sa {
                    let started = std::time::Instant::now();
                    let client = refreshed_ctx.build_authenticated_client().await?;
                    let resp = client
                        .connect(&ln_jca::client::ConnectOptions {
                            company: Some(refreshed_ctx.company.clone()),
                            ..Default::default()
                        })
                        .await?;
                    let ping_res = client.ping().await;
                    let latency_ms = started.elapsed().as_millis();
                    let _ = client.disconnect_all().await;
                    ping_res?;
                    println!(
                        "[SUCCESS] Connected & verified JCA ping (conid={}, latency={}ms) for '{}'.",
                        resp.conid, latency_ms, ws
                    );
                    return Ok(());
                }
            }
            println!("[SUCCESS] Imported .ionapi and synchronized preferences for workspace '{}'.", ws);
        }

        AuthCommands::Daemon {
            start,
            foreground,
            status: _,
            stop,
            restart,
            token,
            idle_timeout,
        } => {
            let ws_dir = resolve_daemon_workspace(ws_global_ref);
            let client = ln_daemon::DaemonClient::new(ws_dir.as_deref());
            let reg_file = ln_daemon::get_daemon_reg_file(ws_dir.as_deref());
            let lock_file = ln_daemon::get_daemon_lock_file(ws_dir.as_deref());

            if stop {
                stop_daemon_and_wait(&client, &reg_file, &lock_file).await;
                println!("[DAEMON] Stopped Single-Leader daemon.");
            } else if restart {
                stop_daemon_and_wait(&client, &reg_file, &lock_file).await;
                if start || foreground {
                    start_daemon_command(
                        ws_dir.as_deref(),
                        &client,
                        foreground,
                        idle_timeout,
                        token.as_deref(),
                        "Restarted",
                    )
                    .await?;
                } else {
                    println!("[DAEMON] Single-Leader daemon reset; next RPC call starts a fresh leader.");
                }
            } else if start || foreground {
                start_daemon_command(
                    ws_dir.as_deref(),
                    &client,
                    foreground,
                    idle_timeout,
                    token.as_deref(),
                    "Started",
                )
                .await?;
            } else if let Some(tok) = token {
                let updated = client.update_token(&tok).await?;
                println!("[DAEMON] Token update status: updated={updated}");
            } else {
                match client.get_info() {
                    Ok(info) => {
                        let alive = client.ping().await.unwrap_or(false);
                        let st_json = if alive { client.status().await.ok() } else { None };
                        println!("=== Single-Leader Daemon Status ===");
                        println!("  Running:   {}", alive);
                        println!("  PID:       {}", info.pid);
                        println!("  Port:      {}", info.port);
                        println!("  Workspace: {}", info.workspace);
                        if let Some(st) = st_json {
                            if let Some(conns) = st.get("active_connections").and_then(|v| v.as_u64()) {
                                println!("  ActiveConns: {}", conns);
                            }
                            if let Some(idle) = st.get("idle_seconds").and_then(|v| v.as_u64()) {
                                println!("  IdleSecs:  {}", idle);
                            }
                        }
                    }
                    Err(e) => {
                        println!("[DAEMON] Inactive ({})", e);
                    }
                }
            }
        }
    }
    Ok(())
}

#[inline(never)]
async fn exec_project_activity_cmds(
    cmd: ProjectCommands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {
        ProjectCommands::Project { app, project } => {
            let (_ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let res: Result<(), DynErr> = async {
                if let Some(p) = project {
                    let det = get_software_project_details(&client, &p, None).await?;
                    println!("=== Software Project '{}' ===", det.project_name);
                    println!("  Description: {}", det.project_description);
                    println!("  VRC:         {}", det.project_version_id);
                    println!("  DevRepo:     {}", det.development_repository_address);
                } else if let Some(a) = app {
                    let det = show_application(&client, &a).await?;
                    println!("=== Application '{}' (release {}) ===", det.name, det.release);
                    println!("  Packages: {:?}", det.packages);
                } else {
                    let apps = list_applications(&client).await?;
                    println!("=== Infor LN Applications ===");
                    for a in &apps {
                        println!("  - {} ({}) - {}", a.name, a.release, a.description);
                    }
                    let projs = list_software_projects(&client).await?;
                    println!("=== Infor LN Software Projects ===");
                    for p in &projs {
                        println!("  - {} [{}] ({})", p.name, p.status, p.description);
                    }
                }
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        ProjectCommands::ProjectInfo { project } => {
            let (_ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let res: Result<(), DynErr> = async {
                let det = get_software_project_details(&client, &project, None).await?;
                println!("=== Software Project Details ===");
                println!("  Project:     {}", det.project_name);
                println!("  Description: {}", det.project_description);
                println!("  Base VRC:    {}", det.project_version_id);
                println!("  Dev Env:     {}", det.development_environment);
                println!("  Dev Repo:    {}", det.development_repository_address);
                println!("  RT Repo:     {}", det.runtime_repository_address);
                println!("  Packages:    {:?}", det.packages);
                println!("  Tasks:       {}", det.tasks.len());
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        ProjectCommands::Activity { project, activity } => {
            let (_ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let res: Result<(), DynErr> = async {
                if let Some(act) = activity {
                    if let Some(t) = get_remote_activity_details(&client, &project, &act).await? {
                        println!("=== Activity '{}' ({}) ===", t.task_name, t.task_status);
                        println!("  LabelUUID:   {}", t.label_uuid);
                        println!("  Description: {}", t.task_description);
                        println!("  AssignedTo:  {}", t.assigned_to);
                    } else {
                        return Err(format!("Activity '{}' not found in project '{}'", act, project).into());
                    }
                } else {
                    let list = list_remote_activities(&client, &project).await?;
                    println!("=== Activities under Project '{}' ===", project);
                    for t in list {
                        println!("  - {} [{}] ({}) label={}", t.task_name, t.task_status, t.assigned_to, t.label_uuid);
                    }
                }
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        ProjectCommands::NewActivity { project, task, desc, user } => {
            if let Ok((ctx, client)) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await {
                let opts = CreateActivityOptions {
                    description: desc.as_deref().unwrap_or(&task),
                    assigned_to: user.as_deref().unwrap_or(""),
                    auto_open: true,
                    workspace_path: Some(&ctx.workspace_dir),
                    ..Default::default()
                };
                let res = create_remote_activity(&client, &project, &task, opts).await;
                let _ = client.disconnect_all().await;
                let created = res?;
                println!(
                    "[SUCCESS] Created remote activity '{}' under '{}' (label={}, status={}) at: {:?}",
                    created.task_name, created.project_name, created.label_uuid, created.status, created.workspace_path
                );
            } else {
                let ws_path = ws_global_ref
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                let act_path = bootstrap_local_activity(
                    &ws_path,
                    &task,
                    &project,
                    "",
                    &format!("{project}_dev"),
                )?;
                println!("[SUCCESS] Bootstrapped local activity '{}' under project '{}' at: {:?}", task, project, act_path);
            }
        }

        ProjectCommands::OpenActivity { project, task, no_sync_modified } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let res = open_remote_activity(
                &client,
                &project,
                &task,
                Some(&ctx.workspace_dir),
                !no_sync_modified,
            )
            .await;
            let _ = client.disconnect_all().await;
            let opened = res?;
            println!(
                "[SUCCESS] Opened activity '{}' under '{}' (label={}, modified={}) at: {:?}",
                opened.task_name, opened.project_name, opened.label_uuid, opened.modified_components.len(), opened.workspace_path
            );
        }

        ProjectCommands::CleanActivity { project, task } => {
            let (_ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let res = clean_remote_activity(&client, &project, &task, None, false).await;
            let _ = client.disconnect_all().await;
            let ok = res?;
            println!("[SUCCESS] Cleaned activity '{}' under project '{}' (result={}).", task, project, ok);
        }

        ProjectCommands::MoveComponents { source_activity, target_task, components } => {
            let act_dir = PathBuf::from(&source_activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_dir)).await?;
            let (src_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&source_activity), None);
            let src_dir = src_opt.ok_or("Source activity directory could not be resolved")?;
            let meta = ActivityDotProject::from_activity_dir(&src_dir).ok();
            let base_vrc = meta
                .as_ref()
                .map(|m| m.application_release.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "B61O_a_ext".to_string());
            let refs = parse_component_refs(&components);
            let res: Result<(), DynErr> = async {
                let target_details = get_remote_activity_details(&client, &proj_name, &target_task)
                    .await?
                    .ok_or_else(|| format!("Target task '{}' not found in project '{}'", target_task, proj_name))?;
                let mv = move_activity_components(
                    &client,
                    &refs,
                    &src_dir,
                    &target_task,
                    &target_details.label_uuid,
                    &base_vrc,
                    &dev_cp,
                    None,
                )
                .await?;
                println!("[SUCCESS] Moved {} component(s) to '{}' (ok={}).", mv.moved_components, mv.target_task, mv.success);
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        ProjectCommands::CleanComponents { activity, components } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, _, _) = resolve_activity_path(&ctx, Some(&activity), None);
            let dir = act_opt.ok_or("Activity directory could not be resolved")?;
            let refs = parse_component_refs(&components);
            let res = clean_activity_components(&client, &refs, &dir).await;
            let _ = client.disconnect_all().await;
            let clean_res = res?;
            println!("[SUCCESS] Cleaned {} component(s) from '{}' (ok={}).", clean_res.cleaned_components, dir.display(), clean_res.success);
        }
    }
    Ok(())
}

#[inline(never)]
async fn exec_explorer_get_cmds(
    cmd: Commands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {
        Commands::Explorer { comp_type, filter, project } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, None, project.as_deref());
            let ctx_xml = act_opt
                .as_deref()
                .and_then(|d| ln_scm::activity::resolve_activity_context(d).0);
            let filt = filter.as_deref().unwrap_or("");
            let pkg: String = filt.chars().take(2).take_while(|c| c.is_ascii_alphabetic()).collect();
            let res = browse_components(&client, &pkg, &comp_type, filt, &dev_cp, ctx_xml.as_deref()).await;
            let _ = client.disconnect_all().await;
            let items = res?;
            println!("=== Component Explorer ({}) in '{}' [count={}] ===", comp_type, proj_name, items.len());
            for it in items {
                println!("  - {} [v={}] co={} {}", it.name, it.version_id, it.is_checked_out, it.description);
            }
        }

        Commands::GetComponent {
            comp_type,
            name,
            inspect,
            with_cdf,
            with_ext,
            export_script,
            activity,
            project,
            json: is_json,
        } => {
            let act_p = activity.as_deref().map(Path::new);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_p).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
            let dd_cache = ctx.workspace_dir.join(".ln_dd_cache.json");

            let res: Result<(), DynErr> = async {
                if inspect {
                    let (act_ctx, _) = act_opt
                        .as_deref()
                        .map(ln_scm::activity::resolve_activity_context)
                        .unwrap_or((None, dev_cp.clone()));
                    let mut base_vrc = act_opt
                        .as_deref()
                        .and_then(|d| ActivityDotProject::from_activity_dir(d).ok())
                        .map(|m| m.application_release)
                        .filter(|s| !s.is_empty());
                    if base_vrc.is_none() && !proj_name.is_empty() {
                        if let Ok(proj_details) = get_software_project_details(&client, &proj_name, None).await {
                            let rel = if !proj_details.application_release.trim().is_empty() {
                                proj_details.application_release
                            } else {
                                proj_details.base_vrc
                            };
                            if !rel.trim().is_empty() {
                                base_vrc = Some(rel);
                            }
                        }
                    }
                    let info = inspect_component_with_options(
                        &client,
                        &comp_type,
                        &name,
                        &dev_cp,
                        None,
                        act_ctx.as_deref(),
                        base_vrc.as_deref(),
                        InspectOptions { with_cdf, with_ext },
                    )
                    .await?;
                    if is_json {
                        println!("{}", serde_json::to_string_pretty(&info)?);
                    } else {
                        print_component_inspection(&info);
                    }
                    if let Some(out) = export_script {
                        let out_p = PathBuf::from(&out);
                        if let Some(p) = out_p.parent() {
                            std::fs::create_dir_all(p)?;
                        }
                        std::fs::write(&out_p, &info.script)?;
                    }
                } else {
                    let dir = act_opt.unwrap_or_else(|| ctx.workspace_dir.clone());
                    let exp_p = export_script.as_deref().map(Path::new);
                    let meta = ActivityDotProject::from_activity_dir(&dir).ok();
                    let label_uuid = meta.as_ref().map(|m| m.label.as_str()).filter(|s| !s.is_empty());
                    let base_vrc = meta.as_ref().map(|m| m.application_release.as_str()).filter(|s| !s.is_empty());
                    let saved = get_component(
                        &client,
                        &comp_type,
                        &name,
                        &dir,
                        true,
                        &dev_cp,
                        Some(&dd_cache),
                        label_uuid,
                        base_vrc,
                        exp_p,
                    )
                    .await?;
                    println!("[SUCCESS] Downloaded {}:{} (project={}) to: {:?}", comp_type, name, proj_name, saved);
                }
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        Commands::SyncReference { comp_type, name, workspace_dir, dd_cache, with_domains } => {
            let ws_p = workspace_dir.as_deref().map(Path::new).or(ws_global_ref);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_p, None).await?;
            let (_, _, dev_cp) = resolve_activity_path(&ctx, None, None);
            let dd_p = dd_cache.as_deref().map(Path::new);
            let res = Box::pin(sync_reference_with_options(&client, &comp_type, &name, &ctx.workspace_dir, dd_p, &dev_cp, with_domains)).await;
            let _ = client.disconnect_all().await;
            let sr = res?;
            println!("[SUCCESS] Synchronized {} {} reference(s) matching '{}' into '{}' (dd_indexed={:?}).", sr.synced_count, sr.comp_type, sr.pattern, sr.reference_dir, sr.dd_indexed);
        }

        Commands::CloneComponent { source_type, source_name, target_name, activity, target_desc: _ } => {
            let act_path = PathBuf::from(&activity);
            if source_type.eq_ignore_ascii_case("extension") || is_extension_component(&source_name) {
                return Err("Extension Modeler components cannot be cloned (ADR 0006).".into());
            }
            if let Ok((ctx, client)) = resolve_ctx_and_client_with_options(no_daemon,None, Some(&act_path)).await {
                let (_, _, dev_cp) = resolve_activity_path(&ctx, Some(&activity), None);
                let label_uuid = ActivityDotProject::from_activity_dir(&act_path)
                    .ok()
                    .map(|m| m.label)
                    .filter(|s| !s.is_empty());
                let res = clone_component(
                    &client,
                    &source_type,
                    &source_name,
                    &target_name,
                    &act_path,
                    true,
                    &dev_cp,
                    label_uuid.as_deref(),
                )
                .await;
                let _ = client.disconnect_all().await;
                let saved = res?;
                println!("[SUCCESS] Cloned {}:{} -> {}:{} at {:?}", source_type, source_name, source_type, target_name, saved);
            } else {
                let src_file = ln_scm::activity::find_component_file(&act_path, &source_name, &source_type)
                    .ok_or_else(|| format!("Local source component {}:{} not found in '{}' and no JCA endpoint configured", source_type, source_name, activity))?;
                let raw_xml = std::fs::read_to_string(&src_file)?;
                let (src_pkg, src_mod, _) = split_component_name(&source_name);
                let (dst_pkg, dst_mod, _) = split_component_name(&target_name);
                let cloned = ln_model::clone_component_xml(
                    &raw_xml,
                    &source_name,
                    &target_name,
                    &src_pkg,
                    &dst_pkg,
                    if src_mod.is_empty() { None } else { Some(src_mod.as_str()) },
                    if dst_mod.is_empty() { None } else { Some(dst_mod.as_str()) },
                );
                let ext = src_file.extension().and_then(|s| s.to_str()).map(|s| format!(".{s}")).unwrap_or_else(|| ".tbl".into());
                let out_path = write_generated_tde_file(&act_path, &source_type, &target_name, &ext, &cloned)?;
                println!("[SUCCESS] Cloned offline {}:{} -> {}:{} at {:?}", source_type, source_name, source_type, target_name, out_path);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[inline(never)]
async fn exec_scm_ops_cmds(
    cmd: Commands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {
        Commands::CheckoutComponent { comp_type, name, activity, project, comment: _ } => {
            if comp_type.eq_ignore_ascii_case("extension") || is_extension_component(&name) {
                return Err("ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Check-Out is blocked.".into());
            }
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
            let dir = act_opt.unwrap_or(act_path);
            let res = checkout_component(&client, &comp_type, &name, &dir, &proj_name, None, Some(&dev_cp)).await;
            let _ = client.disconnect_all().await;
            let co = res?;
            println!("[SUCCESS] Checked out {}:{} -> {:?} (status={}).", comp_type, name, co.path, co.receipt.status);
        }

        Commands::UncheckoutComponent { comp_type, name, activity, project } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
            let dir = act_opt.unwrap_or(act_path);
            let res = uncheckout_component(&client, &comp_type, &name, &dir, &proj_name, None, Some(&dev_cp)).await;
            let _ = client.disconnect_all().await;
            let receipt = res?;
            println!("[SUCCESS] Reverted check-out for {}:{} (status={}).", comp_type, name, receipt.status);
        }

        Commands::PutComponent { comp_type, name, activity, project, comment: _, all_created, all_dirty, json: is_json } => {
            let act_hint = activity.as_deref().map(PathBuf::from);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_hint.as_deref()).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
            let dir = act_opt.or(act_hint).ok_or_else(|| {
                "Could not infer activity directory; pass --activity <path_or_name>".to_string()
            })?;

            let targets = if all_created || all_dirty {
                collect_batch_put_targets(&dir, all_created, all_dirty)?
            } else {
                let ct = comp_type.ok_or("Missing --type (or pass --all-created / --all-dirty)")?;
                let cn = name.ok_or("Missing --name (or pass --all-created / --all-dirty)")?;
                vec![(ct, cn)]
            };

            let batch_res = execute_batch_put(&client, &dir, &proj_name, &dev_cp, &targets).await;
            let _ = client.disconnect_all().await;
            let (receipts, skipped_extensions) = batch_res?;
            if is_json {
                println!(
                    "{}",
                    json!({
                        "put_count": receipts.len(),
                        "receipts": receipts,
                        "skipped_extensions": skipped_extensions,
                    })
                );
            } else {
                println!(
                    "[SUCCESS] Put {} component(s) to '{}' (CheckedOut preserved; skipped_extensions={}).",
                    receipts.len(),
                    dir.display(),
                    skipped_extensions.len()
                );
                for r in &receipts {
                    println!("  - {}:{} (status={})", r.component_type, r.component_name, r.status);
                }
            }
        }

        Commands::CompileComponent { comp_type, name, activity, project, is_checked_out, json: is_json } => {
            let act_hint = activity.as_deref().map(PathBuf::from);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_hint.as_deref()).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
            let dir_opt = act_opt.or(act_hint);
            let checked_out = is_checked_out.unwrap_or_else(|| {
                if let Some(ref d) = dir_opt {
                    discover_dirty_components(d)
                        .iter()
                        .any(|c| c.comp_type.eq_ignore_ascii_case(&comp_type) && c.name.eq_ignore_ascii_case(&name))
                } else {
                    true
                }
            });
            let res = compile_component(&client, &comp_type, &name, &proj_name, dir_opt.as_deref(), checked_out).await;
            let _ = client.disconnect_all().await;
            let cr = res?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&cr)?);
            } else {
                println!(
                    "[{}] Compiled {}:{} (root='{}', errors={}, warnings={}, suppressed={}, bic='{}')",
                    if cr.success { "SUCCESS" } else { "FAILED" },
                    comp_type,
                    name,
                    cr.root_file_name,
                    cr.errors.len(),
                    cr.warnings.len(),
                    cr.suppressed_warnings,
                    cr.bic_command
                );
                for d in &cr.diagnostics {
                    println!("  {}", format_compile_diagnostic_line(d));
                }
            }
            if !cr.success {
                return Err(format!("Compile failed for {}:{} ({} errors)", comp_type, name, cr.errors.len()).into());
            }
        }

        Commands::CheckoutActivity { activity, project } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
            let dir = act_opt.unwrap_or(act_path);
            let res = checkout_activity(&client, &dir, &proj_name, None, Some(&dev_cp), None).await;
            let _ = client.disconnect_all().await;
            let batch = res?;
            println!("[SUCCESS] Checked out {} component(s) in '{}' (extensions segregated={}).", batch.processed_count, batch.activity, batch.segregated_extensions.len());
            if !batch.extension_guide_markdown.is_empty() {
                println!("{}", batch.extension_guide_markdown);
            }
        }

        Commands::CheckinActivity { activity, project, comment } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
            let dir = act_opt.unwrap_or(act_path);
            let cmt = comment.as_deref().unwrap_or("Batch check-in via skill-ln");
            let res = checkin_activity(&client, &dir, &proj_name, cmt, None, Some(&dev_cp), None).await;
            let _ = client.disconnect_all().await;
            let batch = res?;
            println!("[SUCCESS] Checked in {} component(s) in '{}' (extensions segregated={}).", batch.processed_count, batch.activity, batch.segregated_extensions.len());
            if !batch.extension_guide_markdown.is_empty() {
                println!("{}", batch.extension_guide_markdown);
            }
        }

        Commands::EndActivity { task, project } => {
            return Err(format!(
                "PreCommitBoundaryError: Direct end-activity for task '{}' under project '{}' is physically hard-blocked per ADR 0007. Delivery must be finalized in Infor LN Studio UI.",
                task, project
            ).into());
        }

        Commands::SyncActivity { activity, project, json } => {
            let act_hint = activity.as_deref().map(PathBuf::from);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_hint.as_deref()).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
            let dir = act_opt.or(act_hint).ok_or_else(|| {
                "Could not infer activity directory; pass --activity <path_or_name>".to_string()
            })?;
            let res = ln_scm::build::sync_activity(&client, &dir, &proj_name).await;
            let _ = client.disconnect_all().await;
            let s = res?;
            if json {
                println!("{}", serde_json::to_string_pretty(&s)?);
            } else {
                println!("=== Sync Activity '{}' ({}) ===", s.activity, s.project);
                println!("  Refreshed: {}, Skipped: {}, Errors: {}", s.refreshed_count, s.skipped_count, s.errors.len());
                for r in &s.refreshed {
                    println!("  [REFRESHED] {} {} -> {} ({})", r.comp_type, r.name, r.path, r.version_id);
                }
                for sk in s.skipped_local.iter().chain(s.skipped_server.iter()) {
                    println!("  [SKIPPED]   {} {}: {}", sk.comp_type, sk.name, sk.reason);
                }
                for e in &s.errors {
                    println!("  [ERROR]     {} {}: {}", e.comp_type, e.name, e.error);
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_save_component_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    comp_type: String,
    name: String,
    activity: Option<String>,
    project: Option<String>,
    source_file: Option<String>,
    auto_checkout: bool,
    strict: bool,
    vsc: bool,
    audit: bool,
    online_precheck: bool,
    no_cache: bool,
    check_tiv: bool,
    check_permissions: bool,
    no_dependents: bool,
    force: bool,
    is_json: bool,
) -> Result<(), DynErr> {
    if comp_type.eq_ignore_ascii_case("extension")
        || matches!(comp_type.to_ascii_lowercase().as_str(), "ess" | "est" | "esb" | "esm" | "esr")
        || is_extension_component(&name)
    {
        return Err(format!(
            "[GET_ONLY_EXTENSION] Extension Modeler Rule (ADR 0006): '{name}' cannot be saved or checked out via LN Studio SCM. Use LN UI session ttext1500m000 (Agent Guide-and-Paste Protocol)."
        ).into());
    }
    let source_code = if let Some(ref sf) = source_file {
        Some(std::fs::read_to_string(sf)?)
    } else {
        None
    };
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint).ok_or_else(|| {
        "Could not infer activity directory; pass --activity <path_or_name>".to_string()
    })?;
    let opts = SaveComponentOptions {
        comp_type: comp_type.clone(),
        comp_name: name.clone(),
        source_code,
        auto_checkout,
        strict,
        vsc,
        audit,
        online_precheck,
        no_cache,
        check_tiv,
        check_permissions,
        no_dependents,
        force,
    };
    let res = Box::pin(save_component(&client, &dir, &proj_name, &opts)).await;
    let _ = client.disconnect_all().await;
    let sr = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&sr)?);
    } else {
        println!(
            "[{}] Saved {}:{} (batchNr={}, compiled={}, errors={}, warnings={}, markers_synced={})",
            if sr.success { "SUCCESS" } else { "FAILED" },
            sr.comp_type,
            sr.component,
            sr.editor_save_batch_nr,
            sr.compiled,
            sr.errors_count,
            sr.warnings_count,
            sr.markers_synced
        );
        if let Some(ref notice) = sr.markers_notice {
            println!("  [NOTICE] {notice}");
        }
        if let Some(ref rptdbg) = sr.report_debug_script_path {
            println!("  [RPTDSRC] {rptdbg}");
        }
        if let Some(ref cr) = sr.compile_result {
            if !cr.root_file_name.is_empty() || !cr.bic_command.is_empty() {
                println!(
                    "  [BUILD] root='{}', suppressed={}, bic='{}'",
                    cr.root_file_name, cr.suppressed_warnings, cr.bic_command
                );
            }
            for d in &cr.diagnostics {
                println!("  {}", format_compile_diagnostic_line(d));
            }
        }
        for dep in &sr.dependent_compiles {
            println!(
                "  [DEPENDENT] {}:{} (success={}, errors={}, warnings={})",
                dep.comp_type,
                dep.component,
                dep.success,
                dep.errors.len(),
                dep.warnings.len()
            );
            for d in dep.errors.iter().chain(dep.warnings.iter()) {
                println!("    {}", format_compile_diagnostic_line(d));
            }
        }
        if let Some(ref vr) = sr.vsc_result {
            println!(
                "  [VSC] passed={} code='{}' warnings={}",
                vr.passed, vr.verification_code, vr.warnings.len()
            );
        }
    }
    if !sr.success {
        return Err(sr.message.into());
    }
    Ok(())
}

#[inline(never)]
async fn exec_checkin_component_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    comp_type: String,
    name: String,
    activity: String,
    project: Option<String>,
    comment: Option<String>,
) -> Result<(), DynErr> {
    if comp_type.eq_ignore_ascii_case("extension") || is_extension_component(&name) {
        return Err("ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Check-In is blocked.".into());
    }
    let act_path = PathBuf::from(&activity);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(&act_path)).await?;
    let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
    let dir = act_opt.unwrap_or(act_path);
    let cmt = comment.as_deref().unwrap_or("Checked in by skill-ln");
    let res = checkin_component(&client, &comp_type, &name, &dir, &proj_name, cmt, None, Some(&dev_cp)).await;
    let _ = client.disconnect_all().await;
    let receipt = res?;
    println!("[SUCCESS] Checked in {}:{} from '{}' (version={}).", comp_type, name, dir.display(), receipt.version_id);
    Ok(())
}

#[inline(never)]
async fn exec_prepare_end_activity_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    activity: String,
    project: Option<String>,
    skip_vsc: bool,
    json: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(&act_path)).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(&activity), project.as_deref());
    let dir = act_opt.unwrap_or(act_path);
    let res = prepare_end_activity(&client, &dir, &proj_name, skip_vsc).await;
    let _ = client.disconnect_all().await;
    let prep = res?;
    if json {
        println!("{}", serde_json::to_string_pretty(&prep)?);
    } else {
        println!("{}", prep.commit_summary);
        for vr in &prep.validation_results {
            println!(
                "  [{}] {}:{} ({}): {}",
                vr.message_type.to_uppercase(),
                vr.component_type,
                vr.component_code,
                vr.software_project,
                vr.message
            );
        }
    }
    Ok(())
}

#[inline(never)]
async fn exec_code_intel(
    cmd: CodeIntelCommands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {
        CodeIntelCommands::CompileSource { package, source_file, code, flags, activity, project, json: is_json } => {
            let src = if let Some(c) = code {
                c
            } else if let Some(sf) = source_file {
                std::fs::read_to_string(&sf)?
            } else {
                return Err("Either --code or --source-file must be provided".into());
            };
            let act_hint = activity.as_deref().map(PathBuf::from);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_hint.as_deref()).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
            let dir_opt = act_opt.or(act_hint);
            let res = compile_source_adhoc(&client, &package, &src, flags.as_deref().unwrap_or(""), &proj_name, dir_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let comp = res?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&comp)?);
            } else {
                println!(
                    "=== Ad-Hoc Server Compile ({}) success={} (bic='{}') ===",
                    comp.package_code, comp.success, comp.bic_command
                );
                println!("  Errors: {}, Warnings: {}, Suppressed: {}", comp.errors.len(), comp.warnings.len(), comp.suppressed_warnings);
                for d in &comp.diagnostics {
                    println!("  {}", format_compile_diagnostic_line(d));
                }
            }
            if !comp.success {
                return Err(format!("Ad-hoc compile failed for package '{}' ({} errors)", comp.package_code, comp.errors.len()).into());
            }
        }

        CodeIntelCommands::SearchServer { pattern, package } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, None, None);
            let res = search_server_pattern(&client, &pattern, package.as_deref().unwrap_or(""), &proj_name, act_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let sr = res?;
            println!("=== Server Search Results ('{}', {} matches) ===", sr.pattern, sr.total_matches);
            for m in &sr.matches {
                println!("  - {}:{} (line {}): {}", m.package, m.component, m.line, m.snippet);
            }
        }

        CodeIntelCommands::CallHierarchy { source_file, function, mode } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, None, None);
            let res = get_call_hierarchy(&client, &source_file, &function, &mode, &proj_name, act_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let ch = res?;
            println!("=== Call Hierarchy: {} ({}, valid={}) [{}] ===", ch.function_name, ch.call_mode, ch.is_valid, ch.total_nodes);
            for n in &ch.hierarchy {
                println!("  - {} ({}) {}:{}", n.function, n.comp_type, n.source_file, n.line);
            }
        }

        CodeIntelCommands::OpenDeclaration { comp, comp_type, function } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, None, None);
            let res = open_declaration(&client, &comp, &comp_type, &function, "script", &proj_name, act_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let decl = res?;
            println!("=== Symbol Declaration (found={}) ===", decl.found);
            println!("  Function: {} -> {}:{} line {}", decl.function, decl.component_type, decl.component_code, decl.line_number);
        }

        CodeIntelCommands::RelatedComponents { package, source_file, code } => {
            let src = if let Some(c) = code {
                c
            } else if let Some(sf) = source_file {
                std::fs::read_to_string(&sf)?
            } else {
                String::new()
            };
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, None, None);
            let res = get_related_script_components(&client, &package, &src, &proj_name, act_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let rel = res?;
            println!("=== Related Components for Package '{}' ({}) ===", rel.package_code, rel.total_components);
            for c in &rel.components {
                println!("  - {}:{} ({})", c.comp_type, c.name, c.version_id);
            }
        }

        CodeIntelCommands::Revisions { comp_type, name, version } => {
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, None).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, None, None);
            let ver = version.as_deref().unwrap_or("B61O_a_ext");
            let res = list_component_revisions(&client, &comp_type, &name, ver, &proj_name, act_opt.as_deref()).await;
            let _ = client.disconnect_all().await;
            let revs = res?;
            println!("=== Revision History for {}:{} ({} revisions) ===", revs.component_type, revs.component_name, revs.total_revisions);
            for r in &revs.revisions {
                println!("  Rev {}: {} {} {} - {}", r.number, r.date, r.time, r.author, r.comment);
            }
        }

        CodeIntelCommands::DiffComponent { comp_type, name, activity, revision, json: is_json } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(&activity), None);
            let dir = act_opt.unwrap_or(act_path);
            let rev_usize = revision.map(|r| r.max(0) as usize);
            let res = diff_component(&client, &comp_type, &name, &dir, None, rev_usize, &proj_name).await;
            let _ = client.disconnect_all().await;
            let d = res?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&d)?);
            } else {
                println!(
                    "=== Component Diff: {}:{} (rev={}, script_changed={}, structural_changed={}) ===",
                    d.component_type, d.component_name, d.target_revision, d.has_script_changes, d.has_structural_changes
                );
                if !d.script_diff.is_empty() {
                    println!("{}", d.script_diff);
                }
                for a in &d.structural_diff.added_elements {
                    println!("  + [{}] {}: {}", a.tag, a.name, a.text);
                }
                for r in &d.structural_diff.removed_elements {
                    println!("  - [{}] {}: {}", r.tag, r.name, r.text);
                }
                for m in &d.structural_diff.modified_elements {
                    println!("  ~ {}: '{}' -> '{}'", m.key, m.remote.text, m.local.text);
                }
            }
        }

        CodeIntelCommands::GenerateReportServer { code, table, paper_width, report_type, activity } => {
            let act_opt_p = activity.as_deref().map(Path::new);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, act_opt_p).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), None);
            let res = generate_report_on_server(
                &client,
                &code,
                &table,
                "B61O_a_ext",
                &code,
                &paper_width,
                &report_type,
                "1",
                None,
                true,
                &proj_name,
                act_opt.as_deref(),
            )
            .await;
            let _ = client.disconnect_all().await;
            let gen = res?;
            println!("[SUCCESS] Generated report '{}' at {:?} (ok={}).", gen.report_name, gen.output_file, gen.success);
        }
    }
    Ok(())
}

#[inline(never)]
async fn exec_yaml_generators(
    cmd: GenCommands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {
        GenCommands::Table { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Table component generation").await?;
        }

        GenCommands::Domain { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Domain component generation").await?;
        }

        GenCommands::Session { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Session component generation").await?;
        }

        GenCommands::Library { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Library component generation").await?;
        }

        GenCommands::Menu { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Menu component generation").await?;
        }

        GenCommands::Component { spec, output_dir, dry_run, push } => {
            run_yaml_generator_command(ws_global_ref, no_daemon, &spec, output_dir, dry_run, push, "Full schema component generation").await?;
        }

        GenCommands::Pipeline { spec, output_dir, auto_fix, skip_build } => {
            let yaml_content = std::fs::read_to_string(&spec)?;
            let out_path = PathBuf::from(output_dir.unwrap_or_else(|| ".".to_string()));

            // 1. Generate
            let gen_res = ln_model::compile_schema_to_tde(&yaml_content, &out_path, true, None)?;
            // 2. SyncAdmin
            let sync_res = sync_admin_with_options(&out_path, false)?;
            // 3. Validate [--fix]
            let mut targets = collect_batch_put_targets(&out_path, true, false)?;
            for gf in &gen_res.generated_files {
                if !targets.iter().any(|(ct, cn)| ct.eq_ignore_ascii_case(&gf.component_type) && cn.eq_ignore_ascii_case(&gf.name)) {
                    targets.push((gf.component_type.clone(), gf.name.clone()));
                }
            }
            sort_components_by_dependency_order(&mut targets);
            let val_report = run_pre_push_validation(&out_path, &[], &targets, auto_fix)?;

            if skip_build {
                println!(
                    "[SUCCESS] Pipeline completed offline (--skip-build) for '{}' (generated={}, synced_admin={}, repaired={}).",
                    spec,
                    gen_res.generated_files.len(),
                    sync_res.total_registered,
                    val_report.repaired_items.len()
                );
                return Ok(());
            }

            // 4. Put --all-created -> 5. Compile
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(&out_path)).await?;
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, out_path.to_str(), None);
            let dir = act_opt.unwrap_or_else(|| out_path.clone());

            let run_res: Result<(usize, usize), DynErr> = async {
                let (receipts, _skipped) = execute_batch_put(&client, &dir, &proj_name, &dev_cp, &targets).await?;
                let mut compiled_count = 0usize;
                for (ct, cn) in &targets {
                    if ct.eq_ignore_ascii_case("extension") || is_extension_component(cn) {
                        continue;
                    }
                    let xml = find_component_file(&dir, cn, ct)
                        .and_then(|p| std::fs::read_to_string(p).ok())
                        .unwrap_or_default();
                    if !ln_scm::save::is_compilable_component(ct, &xml) {
                        continue;
                    }
                    let cr = compile_component(&client, ct, cn, &proj_name, Some(&dir), true).await?;
                    compiled_count += 1;
                    if !cr.success || !cr.errors.is_empty() {
                        let first_err = cr
                            .errors
                            .first()
                            .map(format_compile_diagnostic_line)
                            .unwrap_or_else(|| "Compile failed".to_string());
                        return Err(format!("Pipeline compile failed on {}:{}: {}", ct, cn, first_err).into());
                    }
                    if ct.eq_ignore_ascii_case("report") {
                        if let (Some(dbg_src), Some(rpt_path)) =
                            (cr.report_debug_script.as_deref(), find_component_file(&dir, cn, ct))
                        {
                            let _ = ln_scm::save::write_report_debug_script(&rpt_path, dbg_src);
                        }
                    }
                }
                Ok((receipts.len(), compiled_count))
            }
            .await;
            let _ = client.disconnect_all().await;
            let (put_count, compiled_count) = run_res?;
            println!(
                "[SUCCESS] Pipeline completed for '{}' (generated={}, synced_admin={}, repaired={}, put={}, compiled={}).",
                spec,
                gen_res.generated_files.len(),
                sync_res.total_registered,
                val_report.repaired_items.len(),
                put_count,
                compiled_count
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[inline(never)]
async fn maybe_push_single_component(
    push: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    act_path: &Path,
    comp_type: &str,
    code: String,
    saved: PathBuf,
) -> Result<(), DynErr> {
    if push {
        let (receipts, _) = Box::pin(validate_and_push_components(
            ws_global_ref,
            no_daemon,
            None,
            act_path,
            vec![(comp_type.to_string(), code, saved)],
            false,
        ))
        .await?;
        println!("[SUCCESS] Pushed {} component(s).", receipts.len());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_report_from_server(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    paper_width: String,
    description: Option<String>,
    activity: String,
    table: Option<String>,
    report_type: String,
    used_index: String,
    input_fields: Vec<String>,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (_app, ver) = infer_app_and_version(&act_path);
    let tbl = table.ok_or("--table is required when using --from-server")?;
    let desc = description.unwrap_or_else(|| code.clone());
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(&act_path)).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(&activity), None);
    let dir = act_opt.unwrap_or_else(|| act_path.clone());
    let fields_opt = (!input_fields.is_empty()).then_some(input_fields.as_slice());
    let res = generate_report_on_server(
        &client,
        &code,
        &tbl,
        &ver,
        &desc,
        &paper_width,
        &report_type,
        &used_index,
        fields_opt,
        true,
        &proj_name,
        Some(&dir),
    )
    .await;
    let _ = client.disconnect_all().await;
    let gen = res?;
    if !gen.success {
        return Err(format!("DR_Report.Generate failed for '{}': {}", code, gen.raw_response).into());
    }
    println!("[SUCCESS] Generated report '{}' from server at {:?} (ok={}).", gen.report_name, gen.output_file, gen.success);
    if push {
        if let Some(out_p) = gen.output_file.map(PathBuf::from) {
            Box::pin(maybe_push_single_component(true, ws_global_ref, no_daemon, &dir, "report", code, out_p)).await?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_report_command(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    paper_width: String,
    description: Option<String>,
    script_file: Option<String>,
    activity: String,
    from_server: bool,
    table: Option<String>,
    report_type: String,
    used_index: String,
    input_fields: Vec<String>,
    push: bool,
) -> Result<(), DynErr> {
    if from_server {
        return Box::pin(exec_report_from_server(
            ws_global_ref,
            no_daemon,
            code,
            paper_width,
            description,
            activity,
            table,
            report_type,
            used_index,
            input_fields,
            push,
        ))
        .await;
    }
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let width = paper_width.parse::<usize>().unwrap_or(132);
    let script = match script_file {
        Some(p) => Some(std::fs::read_to_string(&p)?),
        None => None,
    };
    let spec = ReportSpec {
        code: code.clone(),
        description: description.or_else(|| Some(code.clone())),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
        paper_width: width,
        input_fields: Vec::new(),
        layouts: Vec::new(),
        script,
    };
    let xml = generate_report_xml(&spec, &app, &ver, None);
    let saved = write_generated_tde_file(&act_path, "report", &code, ".rpt", &xml)?;
    println!("[SUCCESS] Generated report Single-XML at: {:?}", saved);
    Box::pin(maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "report", code, saved)).await
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_label_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    context: Option<u8>,
    language: Option<usize>,
    height: Option<usize>,
    length: Option<usize>,
    keyword: Option<String>,
    activity: String,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let spec = LabelSpec {
        name: code.clone(),
        description: description.unwrap_or_else(|| code.clone()),
        length,
        context,
        language,
        height,
        keyword,
        variants: Vec::new(),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
    };
    let xml = generate_label_xml_from_spec(&spec, &ver, &app, None);
    let saved = write_generated_tde_file(&act_path, "label", &code, ".lbl", &xml)?;
    println!("[SUCCESS] Generated label Single-XML at: {:?}", saved);
    maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "label", code, saved).await
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_message_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    severity: String,
    language: usize,
    text: Option<String>,
    description: Option<String>,
    activity: String,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let spec = MessageSpec {
        code: code.clone(),
        description: description.or_else(|| text.clone()).or_else(|| Some(code.clone())),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
        severity,
        text,
        language,
    };
    let xml = generate_message_xml(&spec, &app, &ver);
    let saved = write_generated_tde_file(&act_path, "message", &code, ".msg", &xml)?;
    println!("[SUCCESS] Generated message Single-XML at: {:?}", saved);
    maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "message", code, saved).await
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_question_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    domain: Option<String>,
    severity: String,
    default_answer: String,
    language: usize,
    text: Option<String>,
    description: Option<String>,
    activity: String,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let spec = QuestionSpec {
        code: code.clone(),
        description: description.or_else(|| text.clone()).or_else(|| Some(code.clone())),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
        severity,
        domain: domain.unwrap_or_else(|| "tcyesno".to_string()),
        default_answer,
        text,
        language,
    };
    let xml = generate_question_xml(&spec, &app, &ver);
    let saved = write_generated_tde_file(&act_path, "question", &code, ".qst", &xml)?;
    println!("[SUCCESS] Generated question Single-XML at: {:?}", saved);
    maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "question", code, saved).await
}

#[inline(never)]
async fn exec_function_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    script_file: Option<String>,
    activity: String,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let script = match script_file {
        Some(p) => Some(std::fs::read_to_string(&p)?),
        None => None,
    };
    let spec = FunctionSpec {
        code: code.clone(),
        description: description.or_else(|| Some(code.clone())),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
        script,
    };
    let xml = generate_function_xml(&spec, &app, &ver);
    let saved = write_generated_tde_file(&act_path, "function", &code, ".fnc", &xml)?;
    println!("[SUCCESS] Generated include function Single-XML at: {:?}", saved);
    maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "function", code, saved).await
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_additional_cmd(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    code: String,
    description: Option<String>,
    keyword1: Option<String>,
    keyword2: Option<String>,
    keyword3: Option<String>,
    content_file: Option<String>,
    activity: String,
    push: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (app, ver) = infer_app_and_version(&act_path);
    let content = match content_file {
        Some(p) => Some(std::fs::read_to_string(&p)?),
        None => None,
    };
    let spec = AdditionalFileSpec {
        code: code.clone(),
        description: description.or_else(|| Some(code.clone())),
        version_id: Some(ver.clone()),
        application: Some(app.clone()),
        content,
        keyword1,
        keyword2,
        keyword3,
    };
    let xml = generate_additional_xml(&spec, &app, &ver);
    let saved = write_generated_tde_file(&act_path, "additional", &code, ".add", &xml)?;
    println!("[SUCCESS] Generated additional file Single-XML at: {:?}", saved);
    maybe_push_single_component(push, ws_global_ref, no_daemon, &act_path, "additional", code, saved).await
}

#[inline(never)]
async fn exec_model_build(
    cmd: BuildCommands,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match cmd {

        BuildCommands::Inject { source, target, force } => {
            handle_inject(&source, &target, force)?;
        }

        BuildCommands::Extract { source, output } => {
            let xml = std::fs::read_to_string(&source)?;
            let script = ln_model::extract_script(&xml)
                .ok_or("No <expression> script found in XML")?;
            std::fs::write(&output, script)?;
            println!("[SUCCESS] Extracted 4GL script from '{}' into '{}'.", source, output);
        }

        BuildCommands::CheckScript { file_path, strict: _, json: is_json } => {
            let p = PathBuf::from(&file_path);
            let diags = ln_linter::Auditor4GL::new().audit_path(&p, None)?;

            if is_json {
                println!("{}", serde_json::to_string_pretty(&diags)?);
            } else {
                println!("=== 4GL Audit Report: {} ===", file_path);
                println!("  Violations: {}", diags.len());
                for d in &diags {
                    println!("    [{:?}] {}:{}: {} ({})", d.severity, d.file, d.line, d.message, d.code);
                }
            }
        }

        BuildCommands::Validate {
            activity_path,
            strict,
            fix,
            online,
            no_cache,
            check_tiv,
            check_permissions,
            filter,
            files,
            json: is_json,
        } => {
            let act_p = resolve_validate_activity_path(ws_global_ref, activity_path.as_deref());
            let act_display = act_p.to_string_lossy().to_string();
            let mut validator = ln_model::validator::ActivityValidator::new(act_p.clone(), strict, fix);
            let scope_files: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
            if !filter.is_empty() || !scope_files.is_empty() {
                validator.set_scope(filter.clone(), scope_files.clone());
            }
            if online {
                match resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_p)).await {
                    Ok((ctx, client)) => {
                        probe_online_catalog_with_options(
                            &client,
                            &act_p,
                            &mut validator,
                            OnlineValidationOptions {
                                cache_dir: Some(ctx.workspace_dir.clone()),
                                no_cache,
                                check_tiv,
                                check_permissions,
                                filter_patterns: filter,
                                target_files: scope_files,
                            },
                        )
                        .await;
                        let _ = client.disconnect_all().await;
                    }
                    Err(e) => {
                        eprintln!("[WARNING] --online client initialization failed: {}", e);
                    }
                }
            }
            validator.run();
            let report = validator.report;
            let has_errors = report
                .diagnostics
                .iter()
                .any(|d| d.severity == ln_model::validator::ValidationSeverity::Error);
            let has_warnings = report
                .diagnostics
                .iter()
                .any(|d| d.severity == ln_model::validator::ValidationSeverity::Warning);
            if is_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("=== Activity Validation Report: {} ===", act_display);
                println!("  Status: {}", if has_errors || (strict && has_warnings) { "FAIL" } else { "PASS" });
                println!("  Files Scanned: {}", report.files_scanned);
                println!("  Diagnostics: {}", report.diagnostics.len());
                println!("  Repaired Items: {}", report.repaired_items.len());
                for d in &report.diagnostics {
                    println!("  [{:?}] {}:{}: {} (L{})", d.severity, d.file_path, d.line, d.message, d.layer);
                }
            }
            if has_errors || (strict && has_warnings) {
                return Err(format!("Validation failed (errors={}, warnings={}, strict={}).", has_errors, has_warnings, strict).into());
            }
        }

        BuildCommands::SyncAdmin { activity, prune } => {
            let act_path = PathBuf::from(&activity);
            let res = ln_scm::scm_engine::sync_admin_with_options(&act_path, prune)?;
            println!(
                "[SUCCESS] Synchronized .admin for '{}' (disk={}, registered={}, added={}, removed={}).",
                res.activity,
                res.total_disk_components,
                res.total_registered,
                res.added.len(),
                res.removed.len()
            );
        }

        BuildCommands::Diagnose { activity, errors_only } => {
            let act_path = PathBuf::from(&activity);
            let mut markers_path = act_path.join(".markers");
            if !markers_path.exists() {
                let ws_dir_opt = WorkspaceContext::discover(ws_global_ref, Some(&act_path))
                    .ok()
                    .map(|c| c.workspace_dir)
                    .or_else(|| act_path.parent().map(PathBuf::from));
                if let (Some(ws_dir), Some(folder_name)) = (ws_dir_opt, act_path.file_name()) {
                    let meta_markers = ws_dir
                        .join(".metadata")
                        .join(".plugins")
                        .join("org.eclipse.core.resources")
                        .join(".projects")
                        .join(folder_name)
                        .join(".markers");
                    if meta_markers.exists() {
                        markers_path = meta_markers;
                    }
                }
            }
            if markers_path.exists() {
                let mf = ln_eclipse_compat::markers::MarkersFile::load_from_path(&markers_path)?;
                println!("=== Problem Markers in '{}' ({}) ===", activity, markers_path.display());
                for m in &mf.markers {
                    let is_err = matches!(m.severity, ln_eclipse_compat::markers::MarkerSeverity::Error);
                    if !errors_only || is_err {
                        if m.line_number > 0 {
                            println!("  - [{:?}] {}:{} (line {}): {}", m.severity, m.resource_path, m.line_number, m.line_number, m.message);
                        } else {
                            println!("  - [{:?}] {}: {}", m.severity, m.resource_path, m.message);
                        }
                    }
                }
            } else {
                println!(
                    "[DIAGNOSE] No .markers file found in '{}' or Eclipse workspace metadata. Eclipse has not built/persisted markers yet — run 'skill-ln build' or 'skill-ln validate', or press F5 + Ctrl+B in LN Studio.",
                    activity
                );
            }
        }

        BuildCommands::Build { activity, ui_bridge: _ } => {
            let act_path = PathBuf::from(&activity);
            let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon,ws_global_ref, Some(&act_path)).await?;
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(&activity), None);
            let dir = act_opt.unwrap_or(act_path);

            let res: Result<(), DynErr> = async {
                let b_res = build_activity(&client, &dir, &proj_name).await?;
                if !b_res.success {
                    for d in b_res.errors.iter().chain(b_res.warnings.iter()) {
                        println!("  {}", format_compile_diagnostic_line(d));
                    }
                    return Err(format!(
                        "Build failed for '{}' after Put ({} errors across {} compiled component(s))",
                        b_res.activity,
                        b_res.errors.len(),
                        b_res.compiled_count
                    ).into());
                }
                let prep = prepare_end_activity(&client, &dir, &proj_name, false).await?;
                println!(
                    "[SUCCESS] JCA build completed for '{}' (put={}, compiled={}, segregated_extensions={}, markers_synced={}, server_vsc={}).",
                    prep.activity, b_res.put_count, b_res.compiled_count, b_res.segregated_extensions, b_res.markers_synced, prep.server_valid
                );
                Ok(())
            }
            .await;
            let _ = client.disconnect_all().await;
            res?;
        }

        BuildCommands::NewExtension { comp_type, target, output } => {
            let out_p = output.as_deref().map(Path::new);
            let saved = ln_scm::extension::new_extension(&comp_type, &target, out_p, "Skill_LN", None)?;
            println!("[SUCCESS] Scaffolded extension script at: {:?}", saved);
        }

        BuildCommands::ImportExtension { source, output } => {
            let src_p = Path::new(&source);
            let out_p = output.as_deref().map(Path::new);
            let saved = ln_scm::extension::import_extension(src_p, out_p, None, None)?;
            println!("[SUCCESS] Imported extension script to: {:?}", saved);
        }

        BuildCommands::ExtensionHooks { script_path, list: _, hook, copy } => {
            handle_extension_hooks(&script_path, hook.as_deref(), copy)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_deploy_test(
    comp_type: String,
    name: String,
    activity: String,
    mode: String,
    dry_run: bool,
    no_checkin: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    let act_path = PathBuf::from(&activity);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(&act_path)).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(&activity), None);
    let dir = act_opt.unwrap_or(act_path);
    let res = deploy_test(
        &client,
        &comp_type,
        &name,
        &dir,
        &proj_name,
        "Deploy test via skill-ln CLI",
        &mode,
        dry_run,
        no_checkin,
    )
    .await;
    let _ = client.disconnect_all().await;
    let dt = res?;
    let status_tag = if dt.success { "SUCCESS" } else { "FAILED" };
    println!("[{status_tag}] Test deployment pipeline for {}:{} (mode={}, dry_run={}, no_checkin={}): {}", comp_type, name, mode, dt.dry_run, no_checkin, dt.message);
    println!("  Compile:      {}", dt.compiled);
    println!("  CRDD:         {}", dt.crdd);
    println!("  CreateTables: {}", dt.create_tables);
    println!("  VSC:          {}", dt.vsc_passed);
    println!("  CheckIn:      {}", dt.checked_in);
    if !dt.success {
        return Err(dt.message.into());
    }
    Ok(())
}

#[inline(never)]
async fn exec_vsc(
    action: VscAction,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    match action {
        VscAction::Check { activity, project, json } => {
            Box::pin(exec_vsc_check(activity, project, json, ws_global_ref, no_daemon)).await
        }
        VscAction::List { comp_type, name, activity, project, json } => {
            Box::pin(exec_vsc_list(comp_type, name, activity, project, json, ws_global_ref, no_daemon)).await
        }
        VscAction::Help { message_id, activity, project, json } => {
            Box::pin(exec_vsc_help(message_id, activity, project, json, ws_global_ref, no_daemon)).await
        }
        VscAction::Accept { warning_id, reason, confirm, activity, project, json } => {
            Box::pin(exec_vsc_accept(warning_id, reason, confirm, activity, project, json, ws_global_ref, no_daemon)).await
        }
        VscAction::Decline { warning_id, reason, confirm, activity, project, json } => {
            Box::pin(exec_vsc_decline(warning_id, reason, confirm, activity, project, json, ws_global_ref, no_daemon)).await
        }
    }
}

#[inline(never)]
async fn exec_vsc_check(
    activity: Option<String>,
    project: Option<String>,
    is_json: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint);
    let res = vsc_is_enabled(&client, &proj_name, dir.as_deref()).await;
    let _ = client.disconnect_all().await;
    let st = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&st)?);
    } else {
        println!("VSC enabled ({proj_name}): {}", st.enabled);
    }
    Ok(())
}

#[inline(never)]
async fn exec_vsc_list(
    comp_type: Option<String>,
    name: Option<String>,
    activity: Option<String>,
    project: Option<String>,
    is_json: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint);
    let res = vsc_list(&client, comp_type.as_deref(), name.as_deref(), &proj_name, dir.as_deref()).await;
    let _ = client.disconnect_all().await;
    let items = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&items)?);
    } else {
        println!("=== VSC Warnings ({}) ===", items.len());
        for w in &items {
            println!(
                "  - [{}] {} ({}:{}) msg={} blocking={} accepted={} {}",
                w.warning_id, w.message_id, w.component_type, w.component_name, w.message, w.blocking, w.accepted, w.location
            );
        }
    }
    Ok(())
}

#[inline(never)]
async fn exec_vsc_help(
    message_id: String,
    activity: Option<String>,
    project: Option<String>,
    is_json: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint);
    let res = vsc_get_message_help(&client, &message_id, &proj_name, dir.as_deref()).await;
    let _ = client.disconnect_all().await;
    let help = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&help)?);
    } else {
        println!("=== VSC Help: {} ===\n{}", help.message_id, help.help_text);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_vsc_accept(
    warning_id: String,
    reason: String,
    confirm: bool,
    activity: Option<String>,
    project: Option<String>,
    is_json: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    if !confirm {
        return Err("[SAFETY_GATE_TIER3] `vsc accept` is a Tier 3 server mutation; pass --confirm to proceed.".into());
    }
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint);
    let res = vsc_accept_warning(&client, &warning_id, &reason, confirm, &proj_name, dir.as_deref()).await;
    let _ = client.disconnect_all().await;
    let outcome = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&outcome)?);
    } else {
        println!("[SUCCESS] Accepted VSC warning '{}' (reason='{}').", outcome.warning_id, reason);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn exec_vsc_decline(
    warning_id: String,
    reason: Option<String>,
    confirm: bool,
    activity: Option<String>,
    project: Option<String>,
    is_json: bool,
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
) -> Result<(), DynErr> {
    if !confirm {
        return Err("[SAFETY_GATE_TIER3] `vsc decline` is a Tier 3 server mutation; pass --confirm to proceed.".into());
    }
    let act_hint = activity.as_deref().map(PathBuf::from);
    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, act_hint.as_deref()).await?;
    let (act_opt, proj_name, _) = resolve_activity_path(&ctx, activity.as_deref(), project.as_deref());
    let dir = act_opt.or(act_hint);
    let res = vsc_decline_warning(&client, &warning_id, reason.as_deref(), confirm, &proj_name, dir.as_deref()).await;
    let _ = client.disconnect_all().await;
    let outcome = res?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&outcome)?);
    } else {
        println!("[SUCCESS] Declined VSC warning '{}'.", outcome.warning_id);
    }
    Ok(())
}

#[inline(never)]
async fn exec_local_tools(cmd: ToolsCommands) -> Result<(), DynErr> {
    match cmd {
        ToolsCommands::McpSetup { client, global, config_path, apply } => {
            handle_mcp_setup(&client, global, config_path.as_deref(), apply)?;
        }

        ToolsCommands::McpStdio => {
            Box::pin(crate::mcp::run_stdio_server()).await?;
        }

        ToolsCommands::ExportMcpSchema => {
            let tools = crate::mcp::list_registered_tools();
            let manifest = serde_json::json!({
                "tool_count": tools.len(),
                "tools": tools,
            });
            println!("{}", serde_json::to_string_pretty(&manifest)?);
        }

        ToolsCommands::Audit4gl { path, mode, cloud, rule, strict, json: is_json, dd_cache, dd_dir } => {
            let p = PathBuf::from(&path);
            let effective_mode = mode.as_deref().or_else(|| {
                rule.as_deref().filter(|r| matches!(r.to_ascii_lowercase().as_str(), "auto" | "general" | "dal2" | "uedll"))
            });
            let mut auditor = ln_linter::Auditor4GL::new().with_cloud_mode(cloud);
            if let Some(ref cache_p) = dd_cache {
                auditor = auditor.with_dd_cache(ln_linter::DataDictionaryCache::from_path(cache_p));
            }
            if let Some(ref dir_p) = dd_dir {
                auditor = auditor.with_dd_dir(dir_p);
            }
            let mut diags = auditor.audit_path(&p, effective_mode)?;
            if let Some(ref r) = rule {
                if !matches!(r.to_ascii_lowercase().as_str(), "auto" | "general" | "dal2" | "uedll") {
                    let r_up = r.to_ascii_uppercase();
                    diags.retain(|d| d.code == r_up);
                }
            }

            if is_json {
                println!("{}", serde_json::to_string_pretty(&diags)?);
            } else {
                println!("=== 4GL Audit Report: {} ===", path);
                println!("  Violations: {}", diags.len());
                for d in &diags {
                    println!("    [{:?}] {}:{}: {} ({})", d.severity, d.file, d.line, d.message, d.code);
                }
            }
            let blocking = diags.iter().any(|d| {
                (strict && matches!(d.severity, ln_linter::Severity::Error | ln_linter::Severity::Warning))
                    || (!is_json && matches!(d.severity, ln_linter::Severity::Error))
            });
            if blocking {
                return Err(format!("4GL audit found blocking violations (strict={strict}).").into());
            }
        }

        ToolsCommands::ImportDdTxt { dir, out, json: is_json } => {
            let dd_dir = PathBuf::from(&dir);
            let out_path = out
                .map(PathBuf::from)
                .unwrap_or_else(|| dd_dir.parent().unwrap_or(Path::new(".")).join(".ln_dd_cache.json"));
            let mut cache = ln_linter::DataDictionaryCache::from_path(&out_path);
            let imported = cache.ingest_dd_txt_dir(&dd_dir)?;
            cache.save_to_path(&out_path)?;
            if is_json {
                println!(
                    "{}",
                    json!({
                        "status": "success",
                        "imported_files": imported,
                        "tables": cache.tables.len(),
                        "domains": cache.domains.len(),
                        "out": out_path.to_string_lossy(),
                    })
                );
            } else {
                println!(
                    "[SUCCESS] Imported {} DD file(s) -> '{}' (tables={}, domains={}).",
                    imported,
                    out_path.display(),
                    cache.tables.len(),
                    cache.domains.len()
                );
            }
        }

        ToolsCommands::FnSearch { query, category: _, cloud_only, limit, json: is_json } => {
            handle_fn_search(&query, cloud_only, limit, is_json)?;
        }

        ToolsCommands::DocSearch { query, skill, dir, group, limit, json: is_json } => {
            handle_doc_search(&query, skill.as_deref(), dir.as_deref(), group.as_deref(), limit, is_json)?;
        }

        ToolsCommands::DocRead { path, start_line, end_line, json: is_json } => {
            handle_doc_read(&path, start_line, end_line, is_json)?;
        }

        ToolsCommands::KbBuild { source, out, json: is_json } => {
            handle_kb_build(&source, &out, is_json)?;
        }

        ToolsCommands::KbSync { from_file, url, sha256, version, out, json: is_json } => {
            Box::pin(handle_kb_sync(
                from_file,
                url,
                sha256,
                version,
                out,
                is_json,
            ))
            .await?;
        }

        ToolsCommands::SkillInstall { agent, global, target_dir, keep_legacy, json: is_json } => {
            handle_skill_install(&agent, global, target_dir.as_deref(), keep_legacy, is_json)?;
        }

        ToolsCommands::Doctor { json: is_json } => {
            handle_doctor(is_json)?;
        }

        ToolsCommands::VerifyStudioBuild { studio_home, json: is_json } => {
            let report = ln_verify::verify_studio_build(Path::new(&studio_home))?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("{}", report.summary_markdown);
            }
        }

        ToolsCommands::ReportPers { action } => handle_report_pers(action)?,
        ToolsCommands::Vsc { .. } => unreachable!(),
    }

    Ok(())
}

#[inline(never)]
fn handle_mcp_setup(
    client: &str,
    global: bool,
    config_path: Option<&str>,
    apply: bool,
) -> Result<(), DynErr> {
    let entry = json!({
        "command": "skill-ln",
        "args": ["mcp-stdio"]
    });
    let cfg = json!({
        "mcpServers": {
            "infor-ln-studio": entry
        }
    });

    if apply {
        let cfg_path = crate::lifecycle::resolve_mcp_config_path(
            client,
            global,
            config_path.map(Path::new),
            None,
            None,
        )?;
        crate::lifecycle::merge_mcp_config_file(&cfg_path, "infor-ln-studio", entry)?;
        println!(
            "[SUCCESS] Merged 'infor-ln-studio' into '{}' MCP config: {}",
            client,
            cfg_path.display()
        );
    } else {
        println!("{}", serde_json::to_string_pretty(&cfg)?);
    }
    Ok(())
}

#[inline(never)]
fn handle_fn_search(
    query: &str,
    cloud_only: bool,
    limit: usize,
    is_json: bool,
) -> Result<(), DynErr> {
    let mut results = ln_kb::search_functions(query);
    if cloud_only {
        results.retain(|r| r.is_cloud_trusted);
    }
    if is_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&results.into_iter().take(limit).collect::<Vec<_>>())?
        );
    } else {
        println!("=== Function Search: '{}' (found {}) ===", query, results.len());
        for r in results.into_iter().take(limit) {
            println!("  - {}: {} ({})", r.name, r.syntax, r.return_type);
        }
    }
    Ok(())
}

#[inline(never)]
fn handle_doc_search(
    query: &str,
    skill: Option<&str>,
    dir: Option<&str>,
    group: Option<&str>,
    limit: usize,
    is_json: bool,
) -> Result<(), DynErr> {
    let scope = match skill {
        Some(s) => ln_kb::DocSkillScope::from_str(s)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?,
        None if dir == Some("studio_guide") => ln_kb::DocSkillScope::Studio,
        None => ln_kb::DocSkillScope::Progguide,
    };
    let (results, body_or_warn) = ln_kb::search_docs_scoped(query, scope, dir, group, limit);
    if results.is_empty() && body_or_warn.starts_with("[WARN]") {
        eprintln!("{body_or_warn}");
    }
    if is_json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else {
        println!("=== Documentation Search: '{}' (found {}) ===", query, results.len());
        for r in results {
            let snippet = r.hits.first().map(|h| h.snippet.as_str()).unwrap_or("");
            println!("  - {}: {} ({})", r.rel_path, r.title, snippet);
        }
    }
    Ok(())
}

#[inline(never)]
fn handle_doc_read(
    path: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
    is_json: bool,
) -> Result<(), DynErr> {
    let page = ln_kb::read_doc_with_kb(None, path, start_line, end_line)
        .map_err(std::io::Error::other)?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&page)?);
    } else {
        println!(
            "=== {} ({}) [lines {}-{} of {}] ===",
            page.title, page.rel_path, page.start_line, page.end_line, page.total_lines
        );
        println!("{}", page.content);
    }
    Ok(())
}

#[inline(never)]
fn handle_kb_build(source: &str, out: &str, is_json: bool) -> Result<(), DynErr> {
    let stats = ln_kb::build_kb_db(Path::new(source), Path::new(out), env!("CARGO_PKG_VERSION"))
        .map_err(std::io::Error::other)?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&stats)?);
    } else {
        println!(
            "[SUCCESS] Built SQLite KB '{}' ({} docs: progguide={}, studio={}, {} bytes, sha256={})",
            stats.out_path.display(),
            stats.doc_count,
            stats.progguide_count,
            stats.studio_count,
            stats.bytes,
            stats.content_sha256
        );
    }
    Ok(())
}

#[inline(never)]
async fn handle_kb_sync(
    from_file: Option<String>,
    url: Option<String>,
    sha256: Option<String>,
    version: Option<String>,
    out: Option<String>,
    is_json: bool,
) -> Result<(), DynErr> {
    let outcome = crate::lifecycle::sync_kb(
        from_file.as_deref().map(Path::new),
        url.as_deref(),
        sha256.as_deref(),
        version.as_deref(),
        out.as_deref().map(Path::new),
        None,
    )
    .await?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&outcome)?);
    } else {
        println!(
            "[SUCCESS] Synced KB -> '{}' ({} docs, v{}, sha256={}, verified={})",
            outcome.out_path,
            outcome.meta.doc_count,
            outcome.meta.version,
            outcome.sha256,
            outcome.sha256_verified
        );
    }
    Ok(())
}

#[inline(never)]
fn handle_skill_install(
    agent: &str,
    global: bool,
    target_dir: Option<&str>,
    keep_legacy: bool,
    is_json: bool,
) -> Result<(), DynErr> {
    let target_agent = crate::lifecycle::AgentTarget::from_str(agent)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let outcome = crate::lifecycle::install_skills(
        target_agent,
        global,
        target_dir.map(Path::new),
        keep_legacy,
        None,
        None,
    )?;
    if is_json {
        println!("{}", serde_json::to_string_pretty(&outcome)?);
    } else {
        println!(
            "[SUCCESS] Installed {:?} into '{}' (written={}, unchanged={}, legacy_migrated={})",
            outcome.skills,
            outcome.target_dir,
            outcome.files_written,
            outcome.files_unchanged,
            outcome.legacy_migrated
        );
        if let Some(ref w) = outcome.legacy_warning {
            eprintln!("[WARN] {w}");
        }
    }
    Ok(())
}

#[inline(never)]
fn handle_doctor(is_json: bool) -> Result<(), DynErr> {
    let report = crate::lifecycle::collect_doctor_report(None, None, None);
    if is_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("=== skill-ln Doctor (v{}) ===", report.binary_version);
        println!("  Binary : {} (on_path={})", report.current_exe, report.on_path);
        println!(
            "  KB     : {} ({})",
            report.kb_source,
            report.kb_path.as_deref().unwrap_or("none")
        );
        if let Some(ref m) = report.kb_meta {
            println!(
                "  KB Meta: v{}, {} docs (progguide={}, studio={})",
                m.version, m.doc_count, m.progguide_count, m.studio_count
            );
        }
        println!("  MCP    :");
        for mc in &report.mcp_clients {
            println!(
                "    - {:15} configured={} ({})",
                mc.client, mc.configured, mc.config_path
            );
        }
        println!("  Skills :");
        if report.skill_locations.is_empty() {
            println!("    (none installed yet; run `skill-ln skill-install --agent <agent> --global`)");
        } else {
            for sl in &report.skill_locations {
                println!(
                    "    - {} (in_sync={}, legacy_collision={})",
                    sl.target_dir, sl.in_sync, sl.has_legacy_ln_studio_skill
                );
            }
        }
        for w in &report.warnings {
            println!("  [WARN] {w}");
        }
    }
    Ok(())
}

#[inline(never)]
fn handle_report_pers(action: ReportPersAction) -> Result<(), DynErr> {
    match action {
        ReportPersAction::Inspect { target, layout, active_only, json: is_json } => {
            let res = ln_model::report_pers::inspect_report_pers(
                Path::new(&target),
                layout.as_deref(),
                active_only,
            )?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("=== Report Personalization: {} ({}) ===", res.report_code, res.source_kind);
                println!(
                    "  File: {} (version={}, level={}, pageWidth={})",
                    res.personalization_file, res.version, res.level, res.page_width
                );
                println!(
                    "  Images: {}, Inputfields: {} (sorted={})",
                    res.images.len(),
                    res.inputfield_count,
                    res.sorted_inputfields.len()
                );
                for sf in &res.sorted_inputfields {
                    println!("    sort[{}]: {} ({})", sf.sort_sequence, sf.field, sf.sort_mode);
                }
                println!("  Layouts ({}):", res.layouts.len());
                for lay in &res.layouts {
                    let state = if lay.active { "ACTIVE" } else { "INACTIVE" };
                    println!(
                        "    - {} [pers={}, exprPers={:?}, {}, rows={}]",
                        lay.id, lay.pers, lay.expr_pers, state, lay.row_count
                    );
                    for row in &lay.rows {
                        let cols: Vec<String> = row
                            .elements
                            .iter()
                            .filter(|e| e.column > 0)
                            .map(|e| format!("{}@{}+{}:{:?}", e.tag, e.column, e.print_length, e.label_or_expr))
                            .collect();
                        if !cols.is_empty() {
                            println!("        {}: {}", row.id, cols.join(", "));
                        }
                    }
                }
            }
        }
        ReportPersAction::Validate { target, rpt, strict, json: is_json } => {
            let res = ln_model::report_pers::validate_report_pers(
                Path::new(&target),
                rpt.as_deref().map(Path::new),
                strict,
            )?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                let hdr = if res.report_code.is_empty() {
                    res.target.as_str()
                } else {
                    res.report_code.as_str()
                };
                println!("=== Report Personalization Validation: {} ===", hdr);
                println!(
                    "  Status: {} (errors={}, warnings={})",
                    res.status, res.error_count, res.warning_count
                );
                for d in &res.diagnostics {
                    println!("  [{:?}] {} ({}): {}", d.severity, d.code, d.location, d.message);
                }
            }
            if res.status != "PASS" {
                return Err(format!(
                    "Report personalization validation failed (errors={}, warnings={}, strict={}).",
                    res.error_count, res.warning_count, strict
                )
                .into());
            }
        }
        ReportPersAction::Pack { dir, out, skip_validate, strict, json: is_json } => {
            let res = ln_model::report_pers::pack_report_pers(
                Path::new(&dir),
                out.as_deref().map(Path::new),
                skip_validate,
                strict,
            )?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!(
                    "[SUCCESS] Packed {} root-level entries -> {}",
                    res.entry_count, res.output_zip
                );
            }
        }
        ReportPersAction::Unpack { zip_path, out, json: is_json } => {
            let res = ln_model::report_pers::unpack_report_pers(
                Path::new(&zip_path),
                out.as_deref().map(Path::new),
            )?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!(
                    "[SUCCESS] Unpacked {} entries -> {}",
                    res.entry_count, res.output_dir
                );
            }
        }
    }
    Ok(())
}

pub(crate) fn collect_batch_put_targets(
    dir: &Path,
    all_created: bool,
    all_dirty: bool,
) -> Result<Vec<(String, String)>, DynErr> {
    let mut targets: Vec<(String, String)> = Vec::new();
    if all_created {
        let admin_path = dir.join(".admin");
        if admin_path.exists() {
            let admin = ln_eclipse_compat::admin::AdminFile::load_from_path(&admin_path)?;
            for (rel, entry) in &admin.entries {
                if entry.is_created {
                    if let Some((ct, cn)) = comp_type_and_name_from_path(&dir.join(rel)) {
                        if !targets
                            .iter()
                            .any(|(ect, ecn)| ect.eq_ignore_ascii_case(&ct) && ecn.eq_ignore_ascii_case(&cn))
                        {
                            targets.push((ct, cn));
                        }
                    }
                }
            }
        }
    }
    if all_dirty {
        for dc in discover_dirty_components(dir) {
            if !targets
                .iter()
                .any(|(ct, cn)| ct.eq_ignore_ascii_case(&dc.comp_type) && cn.eq_ignore_ascii_case(&dc.name))
            {
                targets.push((dc.comp_type, dc.name));
            }
        }
    }
    sort_components_by_dependency_order(&mut targets);
    Ok(targets)
}

pub(crate) async fn execute_batch_put(
    client: &ln_jca::client::HttpClient,
    dir: &Path,
    proj_name: &str,
    dev_cp: &str,
    targets: &[(String, String)],
) -> Result<(Vec<VerificationReceipt>, Vec<serde_json::Value>), DynErr> {
    let mut receipts = Vec::new();
    let mut skipped_extensions = Vec::new();
    for (ct, cn) in targets {
        if ct.eq_ignore_ascii_case("extension") || is_extension_component(cn) {
            skipped_extensions.push(json!({ "type": ct, "name": cn }));
            continue;
        }
        let receipt = put_component(client, ct, cn, dir, proj_name, None, Some(dev_cp)).await?;
        receipts.push(receipt);
    }
    Ok((receipts, skipped_extensions))
}

pub(crate) fn run_pre_push_validation(
    act_dir: &Path,
    scope_files: &[PathBuf],
    push_targets: &[(String, String)],
    auto_fix: bool,
) -> Result<ln_model::validator::ValidationReport, DynErr> {
    let mut validator = ln_model::validator::ActivityValidator::new(act_dir.to_path_buf(), false, auto_fix);
    if !scope_files.is_empty() {
        validator.set_scope(Vec::new(), scope_files.to_vec());
    }
    validator.run();
    let report = validator.report;
    let blocking: Vec<&ln_model::validator::ValidationDiagnostic> = report
        .diagnostics
        .iter()
        .filter(|d| d.severity == ln_model::validator::ValidationSeverity::Error)
        .filter(|d| {
            // Suppress [LOCAL-ONLY / UNPUSHED] only when the referenced object is in the pending dependency-ordered push batch
            if d.message.contains("[LOCAL-ONLY / UNPUSHED]") {
                let low = d.message.to_ascii_lowercase();
                return !push_targets
                    .iter()
                    .any(|(_, name)| !name.is_empty() && low.contains(&name.to_ascii_lowercase()));
            }
            true
        })
        .collect();
    if !blocking.is_empty() {
        let details: Vec<String> = blocking
            .iter()
            .map(|d| format!("{}:{}: {} (L{})", d.file_path, d.line, d.message, d.layer))
            .collect();
        return Err(format!("Pre-push validation failed:\n  {}", details.join("\n  ")).into());
    }
    Ok(report)
}

pub(crate) async fn validate_and_push_components(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    client_and_project: Option<(&ln_jca::client::HttpClient, &str, &str)>,
    act_dir: &Path,
    items: Vec<(String, String, PathBuf)>,
    auto_fix: bool,
) -> Result<(Vec<VerificationReceipt>, Vec<serde_json::Value>), DynErr> {
    let mut discovered: Vec<DiscoveredComponent> = items
        .into_iter()
        .map(|(comp_type, name, path)| {
            let is_extension = comp_type.eq_ignore_ascii_case("extension") || is_extension_component(&name);
            DiscoveredComponent {
                name,
                comp_type,
                path,
                is_extension,
                is_checked_out: true,
                is_dirty: true,
            }
        })
        .collect();
    sort_discovered_components(&mut discovered);

    let scope_files: Vec<PathBuf> = discovered.iter().map(|d| d.path.clone()).collect();
    let targets: Vec<(String, String)> = discovered
        .iter()
        .map(|d| (d.comp_type.clone(), d.name.clone()))
        .collect();
    let _ = run_pre_push_validation(act_dir, &scope_files, &targets, auto_fix)?;

    if let Some((client, proj_name, dev_cp)) = client_and_project {
        return execute_batch_put(client, act_dir, proj_name, dev_cp, &targets).await;
    }

    let (ctx, client) = resolve_ctx_and_client_with_options(no_daemon, ws_global_ref, Some(act_dir)).await?;
    let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, act_dir.to_str(), None);
    let dir = act_opt.unwrap_or_else(|| act_dir.to_path_buf());
    let res = execute_batch_put(&client, &dir, &proj_name, &dev_cp, &targets).await;
    let _ = client.disconnect_all().await;
    res
}

async fn run_yaml_generator_command(
    ws_global_ref: Option<&Path>,
    no_daemon: bool,
    spec: &str,
    output_dir: Option<String>,
    dry_run: bool,
    push: bool,
    label: &str,
) -> Result<(), DynErr> {
    let yaml_content = std::fs::read_to_string(spec)?;
    let out_path = PathBuf::from(output_dir.unwrap_or_else(|| ".".to_string()));
    let res = ln_model::compile_schema_to_tde(&yaml_content, &out_path, !dry_run, None)?;
    println!("[SUCCESS] {} complete for: {} ({} file(s))", label, spec, res.generated_files.len());
    if push {
        if dry_run {
            println!("[DRY-RUN] Skipping --push because --dry-run is active.");
            return Ok(());
        }
        let items: Vec<(String, String, PathBuf)> = res
            .generated_files
            .into_iter()
            .map(|gf| (gf.component_type, gf.name, gf.absolute_path))
            .collect();
        let (receipts, skipped) = validate_and_push_components(ws_global_ref, no_daemon, None, &out_path, items, false).await?;
        println!(
            "[SUCCESS] Pushed {} generated component(s) in dependency order (skipped_extensions={}).",
            receipts.len(),
            skipped.len()
        );
    }
    Ok(())
}

#[inline(never)]
fn handle_inject(source: &str, target: &str, force: bool) -> Result<(), DynErr> {
    let target_p = Path::new(target);
    if target_p.exists() && std::fs::metadata(target_p)?.permissions().readonly() {
        return Err(format!(
            "ReadOnlyComponentError: Target component '{}' is Read-Only (check out in LN Studio SCM before injecting).",
            target
        ).into());
    }
    if !force {
        ln_scm::scm_engine::assert_no_multi_activity_drift(target_p)?;
    }
    let script = std::fs::read_to_string(source)?;
    let xml = std::fs::read_to_string(target_p)?;
    let updated = ln_model::inject_script(&xml, &script)?;
    std::fs::write(target_p, updated)?;
    println!("[SUCCESS] Injected 4GL script from '{}' into '{}'.", source, target);
    Ok(())
}

#[inline(never)]
fn handle_extension_hooks(script_path: &str, hook: Option<&str>, copy: bool) -> Result<(), DynErr> {
    let code = std::fs::read_to_string(script_path)?;
    if let Some(hook_name) = hook {
        let block = ln_scm::extension::get_hook(&code, hook_name).ok_or_else(|| {
            let available: Vec<String> = ln_scm::extension::list_hooks(&code)
                .into_iter()
                .map(|h| h.name)
                .collect();
            format!(
                "Hook '{}' not found in '{}'. Available hooks: [{}]",
                hook_name,
                script_path,
                available.join(", ")
            )
        })?;
        let clean = block.clean_code();
        print!("{clean}");
        if copy {
            if copy_text_to_clipboard(&clean) {
                eprintln!("[COPIED] Hook '{}' copied to clipboard ({} lines).", block.name, block.code_lines_count());
            } else {
                eprintln!("[WARN] Could not access system clipboard; printed hook '{}' to stdout.", block.name);
            }
        }
    } else {
        let hooks = ln_scm::extension::list_hooks(&code);
        println!("=== Extension Hooks in '{}' ===", script_path);
        for h in hooks {
            println!("  - Hook: {} (lines {}-{}, {} code lines)", h.name, h.start_line, h.end_line, h.code_lines);
        }
    }
    Ok(())
}

fn copy_text_to_clipboard(text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "windows") {
        &[("cmd", &["/C", "clip"])]
    } else if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };

    for (cmd, args) in candidates {
        if let Ok(mut child) = Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return true;
            }
        }
    }
    false
}

fn print_component_inspection(info: &ComponentInspection) {
    println!(
        "=== Inspected Component {}:{} ({}) ===",
        info.comp_type, info.name, info.description
    );
    println!(
        "  Package/Module: {}/{} | VersionID: {} | Application: {} | DescRef: {}",
        info.package, info.module, info.version_id, info.application, info.description_reference
    );
    if !info.fields.is_empty() {
        println!("  Table Columns ({}):", info.fields.len());
        for f in &info.fields {
            println!(
                "    - {} (domain={}, datatype={}, max_len={}, mandatory={}, label={})",
                f["name"].as_str().unwrap_or(""),
                f["domain"].as_str().unwrap_or(""),
                f["datatype"].as_str().unwrap_or(""),
                f["max_length"].as_str().unwrap_or(""),
                f["mandatory"].as_bool().unwrap_or(false),
                f["label"].as_str().unwrap_or(""),
            );
        }
    }
    if !info.index_details.is_empty() {
        println!("  Table Indices ({}):", info.index_details.len());
        for idx in &info.index_details {
            println!(
                "    - {} cols={:?} (pk={}, unique={}, active={})",
                idx.name, idx.columns, idx.is_primary_key, idx.is_unique, idx.is_active
            );
        }
    } else if !info.indices.is_empty() {
        println!("  Table Indices: {:?}", info.indices);
    }
    if !info.table_relationships.is_empty() {
        println!("  Table Relationships ({}):", info.table_relationships.len());
        for r in &info.table_relationships {
            println!(
                "    - {} -> {} (companyField={}, delete={}, update={}, cols={:?})",
                r.name, r.to_table, r.company_field, r.delete_rule, r.update_rule, r.column_mappings
            );
        }
    }
    if !info.cdf_fields.is_empty() {
        println!("  CDF Fields ({}):", info.cdf_fields.len());
        for c in &info.cdf_fields {
            println!(
                "    - {} (domain={}, datatype={}, max_len={}, mandatory={}, label={})",
                c.name, c.domain, c.datatype, c.max_length, c.mandatory, c.label
            );
        }
    }
    if !info.datatype.is_empty() || !info.facets.is_empty() || !info.enums.is_empty() {
        println!("  Domain Datatype: {} | Facets: {:?}", info.datatype, info.facets);
        for (k, v) in &info.enums {
            println!(
                "    - Enum {} (pos={}, label={}, desc={})",
                k, v.position, v.label, v.description
            );
        }
    }
    if !info.label_variants.is_empty() {
        println!("  Label Variants ({}):", info.label_variants.len());
        for lv in &info.label_variants {
            println!(
                "    - ctx={} lang={} len={} height={} kw={} active={} desc={}",
                lv.context, lv.language, lv.length, lv.height, lv.keyword, lv.is_active, lv.description
            );
        }
    }
    if let Some(ref sm) = info.session_meta {
        println!(
            "  Session: windowType={} subType={} mainTable={} groups={} fields={} commands={} reports={:?} syncChildren={:?}",
            sm.window_type,
            sm.sub_type,
            sm.main_table,
            sm.form_groups.len(),
            sm.form_fields.len(),
            sm.form_commands.len(),
            sm.reports,
            sm.synchronized_children
        );
        for ff in &sm.form_fields {
            println!("    - FormField {} (label={}, group={}, seq={}, mand={})", ff.name, ff.label, ff.group_id, ff.sequence, ff.mandatory);
        }
        for fc in &sm.form_commands {
            println!("    - FormCommand {} (type={}, actType={}, act={}, label={})", fc.name, fc.command_type, fc.activation_type, fc.activation_name, fc.label);
        }
    }
    if !info.ext_form_fields.is_empty() {
        println!("  Extension Form Fields ({}):", info.ext_form_fields.len());
        for ef in &info.ext_form_fields {
            println!("    - {} (domain={}, group={}, seq={})", ef.name, ef.domain, ef.group_id, ef.sequence);
        }
    }
    if !info.ext_custom_form_commands.is_empty() {
        println!("  Extension Custom Form Commands ({}):", info.ext_custom_form_commands.len());
        for ec in &info.ext_custom_form_commands {
            println!("    - {} (act={}, desc={})", ec.name, ec.activation_name, ec.description);
        }
    }
    if let Some(ref rm) = info.report_meta {
        println!(
            "  Report: table={} paper={}x{} ssrs={} inputFields={} layouts={}",
            rm.table, rm.paper_width, rm.paper_height, rm.ssrs_present, rm.input_fields.len(), rm.layouts.len()
        );
        for inf in &rm.input_fields {
            println!("    - InputField {} (domain={}, sort={}/{})", inf.name, inf.domain, inf.sort_sequence, inf.sort_mode);
        }
        for lay in &rm.layouts {
            println!("    - Layout type={} seq={} {}x{} outFields={:?} specials={:?}", lay.layout_type, lay.sequence, lay.rows, lay.columns, lay.output_fields, lay.specials);
        }
    }
    if !info.menu_choices.is_empty() {
        println!("  Menu Choices ({}):", info.menu_choices.len());
        for mc in &info.menu_choices {
            println!("    - pos={} type={} target={} active={} desc={}", mc.position, mc.choice_type, mc.target, mc.is_active, mc.description);
        }
    }
    if let Some(ref mm) = info.message_meta {
        println!("  Message: severity={} hasHelp={} translations={:?}", mm.severity, mm.has_help, mm.translations);
    }
    if let Some(ref qm) = info.question_meta {
        println!("  Question: severity={} domain={} default={} hasHelp={} translations={:?}", qm.severity, qm.domain, qm.default_answer, qm.has_help, qm.translations);
    }
    if let Some(ref modm) = info.module_meta {
        println!(
            "  Module: sourceType={} lang={} keyword={} constraints={} rels={:?} attachments={:?}",
            modm.source_type, modm.expression_language, modm.keyword, modm.additional_constraints, modm.module_relationships, modm.attachments
        );
    }
    if let Some(ref am) = info.additional_meta {
        println!(
            "  AdditionalFile: editable={} includeContent={} kw=({},{},{}) chunks={} preview={}",
            am.is_editable, am.include_content, am.keyword1, am.keyword2, am.keyword3, am.encoded_chunks, am.decoded_preview
        );
    }
    if let Some(ref bm) = info.business_object_meta {
        println!(
            "  BusinessObject: bo={} type={} schema={} studio={} docs={} extra={}",
            bm.business_object, bm.type_of_business_object, bm.schema_version, bm.maintained_in_studio, bm.documentation, bm.additional_properties
        );
    }
    if !info.script.trim().is_empty() {
        println!("  Script ({} bytes):\n{}", info.script.len(), info.script);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_resolve_validate_activity_path_with_workspace() {
        let ws = tempdir().unwrap();
        let act_dir = ws.path().join("dev_user_01 [EXT01]");
        std::fs::create_dir_all(&act_dir).unwrap();
        std::fs::write(
            act_dir.join(".project"),
            "<projectDescription><name>dev_user_01 [EXT01]</name></projectDescription>",
        )
        .unwrap();
        std::fs::write(act_dir.join(".admin"), b"").unwrap();

        let resolved = resolve_validate_activity_path(Some(ws.path()), Some("dev_user_01 [EXT01]"));
        assert_eq!(resolved, act_dir);
    }
}
