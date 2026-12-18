use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use ln_eclipse_compat::{AdminError, AdminFile, PropertyBucket};
use ln_jca::{escape_xml, BdeExecutionMode, BdeParams, HttpClient, JcaBdeManager, JcaError};
use ln_model::dom_surgery::{pre_put_merge_and_guard, PrePutGuardError};
use ln_model::path_resolver::resolve_tde_relative_path;
use crate::explorer::get_bde_type_info;
use crate::xml_tree::parse_xml_to_tree;

/// Architectural Dependency Order for SCM and compilation operations.
pub const DEPENDENCY_ORDER: &[&str] = &[
    "label",
    "domain",
    "table",
    "library",
    "function",
    "message",
    "question",
    "additional",
    "businessobject",
    "chart",
    "report",
    "session",
    "menu",
    "extension",
];

#[derive(Debug, Error)]
pub enum ScmError {
    #[error("[GET_ONLY_EXTENSION]: Use session ttext1500m000 in LN UI to process extensions ({0})")]
    GetOnlyExtension(String),

    #[error("[READ_ONLY_COMPONENT]: Attempted to write to read-only component '{0}' without checking it out first")]
    ReadOnlyComponent(String),

    #[error("[HARD-BLOCKED] End Activity / Commit Activity is prohibited by ADR 0007 governance. Activity '{activity_id}' in project '{project_name}' has been verified and deployed for testing. Please open Infor LN Studio (Eclipse Workbench) to perform final human review and click 'End Activity'.")]
    PreCommitBoundary {
        project_name: String,
        activity_id: String,
    },

    #[error("[SCM_SERVER_ERROR] Infor LN Server rejected {operation} on '{component_name}': {message}")]
    ServerExecution {
        component_name: String,
        operation: String,
        message: String,
        raw_response: String,
    },

    #[error("Component file not found: {0}")]
    FileNotFound(String),

    #[error("PrePutGuard error: {0}")]
    PrePutGuard(#[from] PrePutGuardError),

    #[error("JCA error: {0}")]
    Jca(#[from] JcaError),

    #[error("Admin error: {0}")]
    Admin(#[from] AdminError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("XML parse error: {0}")]
    Xml(String),

    #[error("{0}")]
    Other(String),
}

/// Itemized Verification Receipt proving that an SCM operation succeeded on the LN Server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationReceipt {
    pub component_name: String,
    pub component_type: String,
    pub operation: String,
    pub status: String,
    pub server_timestamp: String,
    pub version_id: String,
    pub activity_name: String,
    pub activity_guid: String,
    pub receipt_token: String,
    pub raw_summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scm_mode: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CheckedOutComponent {
    pub path: PathBuf,
    pub receipt: VerificationReceipt,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscoveredComponent {
    pub name: String,
    pub comp_type: String,
    pub path: PathBuf,
    pub is_extension: bool,
    pub is_checked_out: bool,
    pub is_dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchScmResult {
    pub activity: String,
    pub processed_count: usize,
    pub receipts: Vec<VerificationReceipt>,
    pub segregated_extensions: Vec<DiscoveredComponent>,
    pub extension_guide_markdown: String,
    pub f5_refresh_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MultiActivityDrift {
    pub sibling_activity: String,
    pub sibling_file: PathBuf,
    pub sibling_checked_out: bool,
    pub target_checked_out: bool,
    pub sibling_modified: Option<String>,
    pub target_modified: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScmMetadata {
    pub label_uuid: String,
    pub base_vrc: String,
    pub task_name: String,
    pub task_description: String,
    pub task_documentation: String,
    pub task_context: String,
    pub development_time_repository_address: String,
    pub development_environment: String,
    pub scm_enabled: bool,
}

/// Generates current UTC ISO 8601 string: YYYY-MM-DDTHH:MM:SSZ
pub fn iso8601_now() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let sec = now % 60;
    let min = (now / 60) % 60;
    let hour = (now / 3600) % 24;

    // Approximate days calculation for UTC timestamp
    let mut days = (now / 86400) as i64;
    // Epoch is 1970-01-01 (Thursday)
    let mut year = 1970;
    loop {
        let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let year_days = if is_leap { 366 } else { 365 };
        if days < year_days {
            break;
        }
        days -= year_days;
        year += 1;
    }

    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let month_days = [
        31, if is_leap { 29 } else { 28 }, 31, 30, 31, 30,
        31, 31, 30, 31, 30, 31
    ];

    let mut month = 1;
    for &mdays in &month_days {
        if days < mdays {
            break;
        }
        days -= mdays;
        month += 1;
    }
    let day = days + 1;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Sets or clears the OS Read-Only attribute on a file.
pub fn set_file_readonly(path: &Path, readonly: bool) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_readonly(readonly);
    fs::set_permissions(path, perms)?;
    Ok(())
}

/// Checks whether a file exists and has the OS Read-Only flag set.
pub fn is_file_readonly(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    if let Ok(meta) = fs::metadata(path) {
        meta.permissions().readonly()
    } else {
        false
    }
}

/// Checks if a component path or identifier represents an Infor LN Extension Modeler component
/// (txess*, txest*, txesb*, txesm*, txesr*, .eso, .eto, .ere, or in library/es* subfolders).
pub fn is_extension_component(name_or_path: &str) -> bool {
    let lower = name_or_path.to_lowercase();
    let p = Path::new(&lower);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(&lower);
    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or(&lower);

    let ext_prefixes = ["txess", "txest", "txesb", "txesm", "txesr"];
    for prefix in &ext_prefixes {
        if fname.starts_with(prefix) || stem.starts_with(prefix) {
            return true;
        }
    }
    if fname.ends_with(".eso") || fname.ends_with(".eto") || fname.ends_with(".ere") {
        return true;
    }

    let posix = lower.replace('\\', "/");
    for ext_type in &["ess", "est", "esb", "esm", "esr"] {
        if posix.contains(&format!("/library/{}/", ext_type))
            || posix.ends_with(&format!("/library/{}", ext_type))
            || posix.contains(&format!("library/{}/", ext_type))
        {
            return true;
        }
    }

    for comp in p.components() {
        if let std::path::Component::Normal(c) = comp {
            if let Some(s) = c.to_str() {
                if matches!(s, "ess" | "est" | "esb" | "esm" | "esr") {
                    return true;
                }
            }
        }
    }

    false
}

/// Enforces the Extension Modeler SCM Boundary (`[GET_ONLY_EXTENSION]` — ADR 0006 & ADR 0020).
pub fn assert_not_extension_for_scm(comp_name: &str, comp_type: &str) -> Result<(), ScmError> {
    let ctype = comp_type.to_lowercase();
    if is_extension_component(comp_name)
        || ctype == "extension"
        || matches!(ctype.as_str(), "ess" | "est" | "esb" | "esm" | "esr")
    {
        return Err(ScmError::GetOnlyExtension(format!(
            "[GET_ONLY_EXTENSION]: Use session ttext1500m000 in LN UI to process extensions (component '{}').",
            comp_name
        )));
    }
    Ok(())
}

/// Resolves SCM metadata for an activity workspace folder.
pub fn resolve_activity_scm_metadata(activity_dir: &Path) -> ScmMetadata {
    resolve_activity_scm_metadata_with_source(activity_dir).0
}

fn apply_scm_property(
    meta: &mut ScmMetadata,
    prop_project_name: &mut String,
    raw_scm_no: &mut bool,
    key: &str,
    val: &str,
    overwrite: bool,
) {
    let set_if = |slot: &mut String, v: &str| {
        if overwrite || slot.is_empty() {
            *slot = v.to_string();
        }
    };
    match key {
        "Label" | "activityUUID" => set_if(&mut meta.label_uuid, val),
        "ApplicationRelease" | "baseVRC" => set_if(&mut meta.base_vrc, val),
        "TaskName" | "taskName" | "taskId" => set_if(&mut meta.task_name, val),
        "TaskDescription" => set_if(&mut meta.task_description, val),
        "TaskDocumentation" => set_if(&mut meta.task_documentation, val),
        "DevelopmentTimeRepositoryAddress" => {
            set_if(&mut meta.development_time_repository_address, val);
            if meta.task_context.is_empty() {
                meta.task_context = val.to_string();
            }
        }
        "TaskContext" | "connectionPoint" => {
            if overwrite || meta.task_context.is_empty() {
                meta.task_context = val.to_string();
            }
        }
        "DevelopmentEnvironment" => set_if(&mut meta.development_environment, val),
        "ProjectName" | "softwareProject" => set_if(prop_project_name, val),
        "ApplicationUsesSCM" | "ApplicationUseSCM" => {
            let v_low = val.trim().to_ascii_lowercase();
            if v_low == "no" || v_low == "false" || v_low == "0" {
                *raw_scm_no = true;
            }
        }
        _ => {}
    }
}

/// Resolves SCM metadata along with a flag indicating whether explicit activity metadata
/// (`PropertyBucket`, `.settings/properties.index`, `.project`, or `<task> [<project>]`) was found.
pub(crate) fn resolve_activity_scm_metadata_with_source(activity_dir: &Path) -> (ScmMetadata, bool) {
    let mut meta = ScmMetadata {
        scm_enabled: true,
        ..Default::default()
    };

    // 1. Try reading binary PropertyBucket from .metadata or workspace root
    let folder_name = activity_dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let mut raw_scm_no = false;
    let mut prop_project_name = String::new();
    let mut has_explicit_source = activity_dir.join(".project").is_file();

    let mut parent = activity_dir.parent();
    while let Some(p) = parent {
        let proj_dir = p
            .join(".metadata")
            .join(".plugins")
            .join("org.eclipse.core.resources")
            .join(".projects")
            .join(folder_name);
        let meta_idx_primary = proj_dir.join(".indexes").join("properties.index");
        let meta_idx_legacy = proj_dir.join("properties.index");
        let meta_idx = if meta_idx_primary.exists() {
            meta_idx_primary
        } else {
            meta_idx_legacy
        };
        if meta_idx.exists() {
            if let Ok(bucket) = PropertyBucket::load_from_path(&meta_idx) {
                has_explicit_source = true;
                for map in bucket.entries.values() {
                    for ((_qual, name), val) in map {
                        apply_scm_property(
                            &mut meta,
                            &mut prop_project_name,
                            &mut raw_scm_no,
                            name.as_str(),
                            val.trim(),
                            true,
                        );
                    }
                }
                break;
            }
        }
        parent = p.parent();
    }

    // 2. Fallback to reading binary or text properties.index in .settings/
    let settings_idx = activity_dir.join(".settings").join("properties.index");
    if settings_idx.exists() {
        has_explicit_source = true;
        if let Ok(bucket) = PropertyBucket::load_from_path(&settings_idx) {
            for map in bucket.entries.values() {
                for ((_qual, name), val) in map {
                    apply_scm_property(
                        &mut meta,
                        &mut prop_project_name,
                        &mut raw_scm_no,
                        name.as_str(),
                        val.trim(),
                        false,
                    );
                }
            }
        } else if let Ok(content) = fs::read_to_string(&settings_idx) {
            for line in content.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    apply_scm_property(
                        &mut meta,
                        &mut prop_project_name,
                        &mut raw_scm_no,
                        k.trim(),
                        v.trim(),
                        false,
                    );
                }
            }
        }
    }

    if meta.base_vrc.is_empty() {
        meta.base_vrc = "B61O_a_ext".to_string();
    }
    if meta.task_context.is_empty() && !prop_project_name.is_empty() {
        meta.task_context = format!("{prop_project_name}_dev");
    }

    if raw_scm_no {
        let has_cloud_scm = !meta.label_uuid.is_empty()
            && (!meta.task_name.is_empty() || meta.development_time_repository_address.ends_with("_dev"));
        meta.scm_enabled = has_cloud_scm;
    }

    // 3. Fallback to folder name parsing "<task> [<project>]"
    if meta.task_name.is_empty() {
        if let Some(space_idx) = folder_name.find(' ') {
            meta.task_name = folder_name[..space_idx].trim_matches(|c| c == '[' || c == ']').to_string();
        } else {
            meta.task_name = folder_name.trim_matches(|c| c == '[' || c == ']').to_string();
        }
    }
    if meta.label_uuid.is_empty() {
        meta.label_uuid = meta.task_name.clone();
    }
    if meta.task_context.is_empty() && folder_name.contains('[') && folder_name.contains(']') {
        let start = folder_name.find('[').unwrap();
        let end = folder_name.find(']').unwrap();
        let proj = folder_name[start + 1..end].trim();
        if !proj.is_empty() {
            meta.task_context = format!("{proj}_dev");
            has_explicit_source = true;
        }
    }
    if meta.development_time_repository_address.is_empty() {
        meta.development_time_repository_address = meta.task_context.clone();
    }

    (meta, has_explicit_source)
}

/// Checks if SCM is enabled for this activity.
pub fn is_project_scm_enabled(activity_dir: &Path) -> (bool, String) {
    let meta = resolve_activity_scm_metadata(activity_dir);
    if !meta.scm_enabled {
        (false, "ApplicationUsesSCM=no".to_string())
    } else {
        (true, "SCM enabled".to_string())
    }
}

/// Generates authentic `<ActivityID>` XML envelope:
pub fn build_activity_context_xml(
    activity_name: &str,
    base_vrc: &str,
    connection_point: &str,
    activity_guid: Option<&str>,
    description: &str,
    documentation: Option<&str>,
) -> String {
    let guid = activity_guid.unwrap_or(activity_name);
    let mut parts = format!(
        "<ActivityID>\
           <activityName>{activity_name}</activityName>\
           <activityDescription>{description}</activityDescription>\
           <activityUUID>{guid}</activityUUID>\
           <baseVRC>{base_vrc}</baseVRC>\
           <activityContext>{connection_point}</activityContext>"
    );
    if let Some(doc) = documentation {
        parts.push_str(&format!("<documentation>{doc}</documentation>"));
    }
    parts.push_str("</ActivityID>");
    parts
}

/// Generates authentic CheckOut request XML:
pub fn build_checkout_payload(
    bde_name: &str,
    comp_name: &str,
    comp_type: &str,
    base_vrc: &str,
    activity_name: &str,
    task_label: Option<&str>,
) -> String {
    let lbl = task_label.unwrap_or(activity_name);
    format!(
        "<{bde_name}>\n\
         \x20\x20<name>{comp_name}</name>\n\
         \x20\x20<type>{comp_type}</type>\n\
         \x20\x20<versionID>{base_vrc}</versionID>\n\
         \x20\x20<taskLabel>{lbl}</taskLabel>\n\
         \x20\x20<taskName>{activity_name}</taskName>\n\
         \x20\x20<optionalContent>yes</optionalContent>\n\
         </{bde_name}>"
    )
}

/// Generates authentic UndoCheckOut request XML:
pub fn build_uncheckout_payload(
    bde_name: &str,
    comp_name: &str,
    comp_type: &str,
) -> String {
    format!(
        "<{bde_name}>\n\
         \x20\x20<name>{comp_name}</name>\n\
         \x20\x20<type>{comp_type}</type>\n\
         \x20\x20<versionID>see Activity ID</versionID>\n\
         \x20\x20<optionalContent>yes</optionalContent>\n\
         </{bde_name}>"
    )
}

/// Generates authentic CheckIn request XML by injecting/updating
/// `<Version><documentation>{comment}</documentation></Version>`.
pub fn build_checkin_payload(raw_xml: &str, comment: &str) -> Result<String, ScmError> {
    let raw = raw_xml.trim();
    if raw.is_empty() {
        return Err(ScmError::Other("Cannot build CheckIn payload from empty component definition".to_string()));
    }

    let escaped_comment = escape_xml(comment);

    // If <Version> tag is already present in raw_xml
    if let Some(v_start) = raw.find("<Version>") {
        if let Some(v_end_rel) = raw[v_start..].find("</Version>") {
            let v_end = v_start + v_end_rel;
            let version_block = &raw[v_start..v_end];
            if version_block.contains("<documentation>") {
                // Replace existing documentation
                let re = Regex::new(r"(?s)<documentation>.*?</documentation>").unwrap();
                let new_v = re.replace(version_block, format!("<documentation>{}</documentation>", escaped_comment));
                let mut out = String::with_capacity(raw.len() + escaped_comment.len());
                out.push_str(&raw[..v_start]);
                out.push_str(&new_v);
                out.push_str(&raw[v_end..]);
                return Ok(out);
            } else if let Some(doc_empty) = Regex::new(r"<documentation\s*/>").unwrap().find(version_block) {
                let mut new_v = String::with_capacity(version_block.len() + escaped_comment.len() + 32);
                new_v.push_str(&version_block[..doc_empty.start()]);
                new_v.push_str(&format!("<documentation>{}</documentation>", escaped_comment));
                new_v.push_str(&version_block[doc_empty.end()..]);
                let mut out = String::with_capacity(raw.len() + escaped_comment.len());
                out.push_str(&raw[..v_start]);
                out.push_str(&new_v);
                out.push_str(&raw[v_end..]);
                return Ok(out);
            } else {
                // Insert <documentation> into existing <Version>
                let insert_pos = v_start + "<Version>".len();
                let mut out = String::with_capacity(raw.len() + escaped_comment.len() + 32);
                out.push_str(&raw[..insert_pos]);
                out.push_str(&format!("<documentation>{}</documentation>", escaped_comment));
                out.push_str(&raw[insert_pos..]);
                return Ok(out);
            }
        }
    } else if let Some(v_empty) = Regex::new(r"<Version\s*/>").unwrap().find(raw) {
        let mut out = String::with_capacity(raw.len() + escaped_comment.len() + 48);
        out.push_str(&raw[..v_empty.start()]);
        out.push_str(&format!("<Version><documentation>{}</documentation></Version>", escaped_comment));
        out.push_str(&raw[v_empty.end()..]);
        return Ok(out);
    }

    // Insert <Version><documentation>...</documentation></Version> before closing root tag
    if let Some(last_close) = raw.rfind("</") {
        let version_tag = format!("  <Version><documentation>{}</documentation></Version>\n", escaped_comment);
        let mut out = String::with_capacity(raw.len() + version_tag.len());
        out.push_str(&raw[..last_close]);
        out.push_str(&version_tag);
        out.push_str(&raw[last_close..]);
        Ok(out)
    } else {
        Ok(format!("{}\n<Version><documentation>{}</documentation></Version>", raw, escaped_comment))
    }
}

/// Verifies that an Infor LN server SCM response represents true success.
/// Raises ServerExecution error immediately if any error indicator is detected.
pub fn parse_scm_receipt(
    response_xml: &str,
    comp_name: &str,
    comp_type: &str,
    operation: &str,
    activity_name: &str,
    activity_guid: &str,
    base_vrc: &str,
) -> Result<VerificationReceipt, ScmError> {
    let raw = response_xml.trim();
    if raw.is_empty() {
        return Err(ScmError::ServerExecution {
            component_name: comp_name.to_string(),
            operation: operation.to_string(),
            message: format!("Server returned empty response for {operation} on '{comp_name}'"),
            raw_response: String::new(),
        });
    }

    // 1. Detect known server error keywords and exceptions
    let error_indicators = [
        "xml handling error",
        "jcabderesultexception",
        "lock conflict",
        "is not checked out",
        "action not allowed",
        "bdeexecutionerror",
    ];
    let raw_lower = raw.to_lowercase();
    for ind in error_indicators {
        if raw_lower.contains(ind) {
            return Err(ScmError::ServerExecution {
                component_name: comp_name.to_string(),
                operation: operation.to_string(),
                message: format!("[SCM_SERVER_ERROR] Infor LN Server rejected {operation} on '{comp_name}': {ind}"),
                raw_response: raw.to_string(),
            });
        }
    }

    // 1b. Check structured XML faults (e.g. HTTP 200 <InformationArea><Message type="error"> or nested <error>/<fault>)
    if let Some(fault) = crate::xml_tree::extract_xml_fault(raw) {
        return Err(ScmError::ServerExecution {
            component_name: comp_name.to_string(),
            operation: operation.to_string(),
            message: fault,
            raw_response: raw.to_string(),
        });
    }

    // 2. Parse XML and check root tag
    let tree = parse_xml_to_tree(raw).map_err(|e| ScmError::ServerExecution {
        component_name: comp_name.to_string(),
        operation: operation.to_string(),
        message: format!("Invalid XML returned by server for {operation} on '{comp_name}': {e}"),
        raw_response: raw.to_string(),
    })?;

    let root_tag = tree.tag.to_lowercase();
    if root_tag == "error" || root_tag == "fault" || root_tag == "exception" {
        let msg = tree.find_text("message")
            .or_else(|| tree.find_text("description"))
            .unwrap_or(raw);
        return Err(ScmError::ServerExecution {
            component_name: comp_name.to_string(),
            operation: operation.to_string(),
            message: format!("[SCM_SERVER_ERROR] Server returned error for {operation} on '{comp_name}': {msg}"),
            raw_response: raw.to_string(),
        });
    }

    // 3. Extract version ID
    let version_id = tree.find_text("versionID")
        .or_else(|| tree.find_text("revision"))
        .or_else(|| tree.attr("versionID"))
        .unwrap_or(base_vrc)
        .trim()
        .to_string();

    // 4. Extract server timestamp
    let server_ts = tree.find_text("dateTime")
        .or_else(|| tree.find_text("timestamp"))
        .or_else(|| tree.find_text("serverTimestamp"))
        .map(|s| s.to_string())
        .unwrap_or_else(iso8601_now);

    // 5. Generate receipt token: first 16 hex chars of SHA-256
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    let hash_result = hasher.finalize();
    let receipt_token = format!("{:x}", hash_result)[..16].to_string();

    let raw_summary = if raw.len() > 200 {
        raw[..200].replace('\n', " ").trim().to_string()
    } else {
        raw.replace('\n', " ").trim().to_string()
    };

    Ok(VerificationReceipt {
        component_name: comp_name.to_string(),
        component_type: comp_type.to_string(),
        operation: operation.to_string(),
        status: "SUCCESS".to_string(),
        server_timestamp: server_ts,
        version_id,
        activity_name: activity_name.to_string(),
        activity_guid: activity_guid.to_string(),
        receipt_token,
        raw_summary,
        scm_mode: None,
    })
}

// Re-export find_component_file from activity
pub use crate::activity::find_component_file;

/// Determines the target path for writing a component (defaults to Native Single-XML TDE layout).
pub fn get_target_component_path(activity_dir: &Path, comp_name: &str, comp_type: &str) -> PathBuf {
    if let Some(existing) = find_component_file(activity_dir, comp_name, comp_type) {
        return existing;
    }
    let info = get_bde_type_info(comp_type);
    let ext = info.map(|i| i.ext).unwrap_or(".xml");
    let rel = resolve_tde_relative_path(comp_type, comp_name, ext)
        .unwrap_or_else(|_| PathBuf::from(format!("{comp_name}{ext}")));
    let p = activity_dir.join(rel);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    p
}

/// Hard-blocks automated End Activity / Commit Activity per ADR 0007 governance.
pub fn end_activity_gate(project_name: &str, task_id: &str) -> Result<(), ScmError> {
    Err(ScmError::PreCommitBoundary {
        project_name: project_name.to_string(),
        activity_id: task_id.to_string(),
    })
}

fn resolve_dev_cp(dev_connection: Option<&str>, meta_context: &str, project_name: &str) -> String {
    if let Some(dc) = dev_connection.map(str::trim).filter(|s| !s.is_empty()) {
        return dc.to_string();
    }
    if !meta_context.trim().is_empty() {
        return meta_context.trim().to_string();
    }
    if !project_name.trim().is_empty() {
        return format!("{}_dev", project_name.trim());
    }
    "ProjectServer".to_string()
}

/// Checks out a component on the Infor LN Server via authentic BDE `DR_*.CheckOut`,
/// downloads authentic XML, clears OS Read-Only flag, updates `.admin`, and returns `VerificationReceipt`.
pub async fn checkout_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
) -> Result<CheckedOutComponent, ScmError> {
    // 1. ADR 0006 & ADR 0020 Guardrail: Extension Modeler components blocked from SCM checkout
    assert_not_extension_for_scm(comp_name, comp_type)?;

    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;

    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };
    let label_uuid = if !meta.label_uuid.is_empty() { meta.label_uuid } else { task_id.clone() };
    let eff_base_vrc = base_vrc.unwrap_or(if !meta.base_vrc.is_empty() { &meta.base_vrc } else { "B61O_a_ext" });
    let dev_cp_owned = resolve_dev_cp(dev_connection, &meta.task_context, project_name);
    let dev_cp = dev_cp_owned.as_str();

    let (scm_enabled, reason) = is_project_scm_enabled(activity_dir);
    let target_file = get_target_component_path(activity_dir, comp_name, comp_type);

    if !scm_enabled {
        let _ = set_file_readonly(&target_file, false);
        let rel_path = target_file.strip_prefix(activity_dir).unwrap_or(&target_file).to_string_lossy().to_string();
        let admin_path = activity_dir.join(".admin");
        let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
        admin.after_checkout(&rel_path);
        let _ = admin.save_to_path(&admin_path);

        let mut hasher = Sha256::new();
        hasher.update(format!("NON_SCM_CKO:{comp_name}:{task_id}").as_bytes());
        let token = format!("{:x}", hasher.finalize())[..16].to_string();

        let receipt = VerificationReceipt {
            component_name: comp_name.to_string(),
            component_type: comp_type.to_string(),
            operation: "CheckOut".to_string(),
            status: "SUCCESS".to_string(),
            server_timestamp: iso8601_now(),
            version_id: eff_base_vrc.to_string(),
            activity_name: task_id,
            activity_guid: label_uuid,
            receipt_token: token,
            raw_summary: format!("Non-SCM project ({reason}): SCM server lock skipped; component is writable locally."),
            scm_mode: Some("NON_SCM".to_string()),
        };

        return Ok(CheckedOutComponent {
            path: target_file,
            receipt,
        });
    }

    let req_xml = build_checkout_payload(
        bde_name,
        comp_name,
        comp_type,
        eff_base_vrc,
        &task_id,
        Some(&label_uuid),
    );
    let context_xml = build_activity_context_xml(
        &task_id,
        eff_base_vrc,
        dev_cp,
        Some(&label_uuid),
        &meta.task_description,
        None,
    );

    let mgr = JcaBdeManager::new(client, dev_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "CheckOut".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: Some(context_xml),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;

    // Parse and verify server receipt BEFORE modifying local file or .admin
    let receipt = parse_scm_receipt(
        &resp_xml,
        comp_name,
        comp_type,
        "CheckOut",
        &task_id,
        &label_uuid,
        eff_base_vrc,
    )?;

    // Write verified server content to target file and clear OS Read-Only attribute
    let _ = set_file_readonly(&target_file, false);
    let compacted_xml = ln_model::compact_tde_xml(&resp_xml);
    fs::write(&target_file, &compacted_xml)?;
    let _ = set_file_readonly(&target_file, false);

    // Update .admin SCM cache
    let rel_path = target_file.strip_prefix(activity_dir).unwrap_or(&target_file).to_string_lossy().to_string();
    let admin_path = activity_dir.join(".admin");
    let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
    admin.after_checkout(&rel_path);
    let _ = admin.save_to_path(&admin_path);

    Ok(CheckedOutComponent {
        path: target_file,
        receipt,
    })
}

/// Reverts a checked-out component via `DR_*.UndoCheckOut`, sets local file to Read-Only,
/// and updates `.admin` with `after_uncheckout`. Returns `VerificationReceipt`.
pub async fn uncheckout_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
) -> Result<VerificationReceipt, ScmError> {
    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;

    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };
    let label_uuid = if !meta.label_uuid.is_empty() { meta.label_uuid } else { task_id.clone() };
    let eff_base_vrc = base_vrc.unwrap_or(if !meta.base_vrc.is_empty() { &meta.base_vrc } else { "B61O_a_ext" });
    let dev_cp_owned = resolve_dev_cp(dev_connection, &meta.task_context, project_name);
    let dev_cp = dev_cp_owned.as_str();

    let (scm_enabled, reason) = is_project_scm_enabled(activity_dir);
    let target_file = find_component_file(activity_dir, comp_name, comp_type);

    if !scm_enabled {
        if let Some(ref tf) = target_file {
            let _ = set_file_readonly(tf, true);
            let rel_path = tf.strip_prefix(activity_dir).unwrap_or(tf).to_string_lossy().to_string();
            let admin_path = activity_dir.join(".admin");
            let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
            admin.after_uncheckout(&rel_path);
            let _ = admin.save_to_path(&admin_path);
        }

        let mut hasher = Sha256::new();
        hasher.update(format!("NON_SCM_UNCKO:{comp_name}:{task_id}").as_bytes());
        let token = format!("{:x}", hasher.finalize())[..16].to_string();

        return Ok(VerificationReceipt {
            component_name: comp_name.to_string(),
            component_type: comp_type.to_string(),
            operation: "UndoCheckOut".to_string(),
            status: "SUCCESS".to_string(),
            server_timestamp: iso8601_now(),
            version_id: eff_base_vrc.to_string(),
            activity_name: task_id,
            activity_guid: label_uuid,
            receipt_token: token,
            raw_summary: format!("Non-SCM project ({reason}): Reverted local checkout state in .admin."),
            scm_mode: Some("NON_SCM".to_string()),
        });
    }

    let req_xml = build_uncheckout_payload(bde_name, comp_name, comp_type);
    let context_xml = build_activity_context_xml(
        &task_id,
        eff_base_vrc,
        dev_cp,
        Some(&label_uuid),
        &meta.task_description,
        None,
    );

    let mgr = JcaBdeManager::new(client, dev_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "UndoCheckOut".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: Some(context_xml),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;

    let receipt = parse_scm_receipt(
        &resp_xml,
        comp_name,
        comp_type,
        "UndoCheckOut",
        &task_id,
        &label_uuid,
        eff_base_vrc,
    )?;

    if let Some(ref tf) = target_file {
        let _ = set_file_readonly(tf, true);
        let rel_path = tf.strip_prefix(activity_dir).unwrap_or(tf).to_string_lossy().to_string();
        let admin_path = activity_dir.join(".admin");
        let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
        admin.after_uncheckout(&rel_path);
        let _ = admin.save_to_path(&admin_path);
    }

    Ok(receipt)
}

fn is_missing_on_server_message(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    lower.contains("not found")
        || lower.contains("does not exist")
        || lower.contains("unknownobject")
        || lower.contains("unknown object")
        || lower.contains("has not been checked out")
        || lower.contains("not checked out")
        || lower.contains("not checked-out")
}

fn is_missing_on_server_error(err: &ScmError) -> bool {
    is_missing_on_server_message(&err.to_string())
}

fn is_safe_already_checked_out_message(msg: &str, task_id: &str) -> bool {
    let low = msg.to_lowercase();
    let not_conflict = !low.contains("another")
        && !low.contains("other")
        && !low.contains("conflict")
        && !low.contains("locked");
    let same_activity = !task_id.trim().is_empty()
        && low.contains("checked out")
        && low.contains(&format!("for activity {}", task_id.trim().to_lowercase()));
    not_conflict && (low.contains("already checked out") || same_activity)
}

#[allow(clippy::too_many_arguments)]
async fn ensure_dr_create_and_checkout(
    mgr: &JcaBdeManager<'_>,
    bde_name: &str,
    comp_type: &str,
    comp_name: &str,
    content_xml: &str,
    eff_base_vrc: &str,
    task_id: &str,
    label_uuid: &str,
    context_xml: &str,
) -> Result<(), ScmError> {
    let compacted = ln_model::compact_tde_xml(content_xml);
    let create_params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "DR_Create".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(compacted),
        context_xml: Some(context_xml.to_string()),
        ..Default::default()
    };
    match mgr.execute(&create_params).await {
        Ok(create_resp) => {
            if let Some(fault) = crate::xml_tree::extract_xml_fault(&create_resp) {
                if !fault.to_lowercase().contains("already exist") {
                    return Err(ScmError::ServerExecution {
                        component_name: comp_name.to_string(),
                        operation: "DR_Create".to_string(),
                        message: fault,
                        raw_response: create_resp,
                    });
                }
            } else {
                parse_scm_receipt(
                    &create_resp,
                    comp_name,
                    comp_type,
                    "DR_Create",
                    task_id,
                    label_uuid,
                    eff_base_vrc,
                )?;
            }
        }
        Err(e) => {
            if !e.to_string().to_lowercase().contains("already exist") {
                return Err(e.into());
            }
        }
    }

    let cko_payload = build_checkout_payload(
        bde_name,
        comp_name,
        comp_type,
        eff_base_vrc,
        task_id,
        Some(label_uuid),
    );
    let cko_params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "CheckOut".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(cko_payload),
        context_xml: Some(context_xml.to_string()),
        ..Default::default()
    };
    match mgr.execute(&cko_params).await {
        Ok(cko_resp) => {
            if let Some(fault) = crate::xml_tree::extract_xml_fault(&cko_resp) {
                if !is_safe_already_checked_out_message(&fault, task_id) {
                    return Err(ScmError::ServerExecution {
                        component_name: comp_name.to_string(),
                        operation: "CheckOut".to_string(),
                        message: fault,
                        raw_response: cko_resp,
                    });
                }
            } else {
                parse_scm_receipt(
                    &cko_resp,
                    comp_name,
                    comp_type,
                    "CheckOut",
                    task_id,
                    label_uuid,
                    eff_base_vrc,
                )?;
            }
        }
        Err(e) => {
            if !is_safe_already_checked_out_message(&e.to_string(), task_id) {
                return Err(e.into());
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn execute_with_create_fallback(
    mgr: &JcaBdeManager<'_>,
    params: &BdeParams,
    bde_name: &str,
    comp_type: &str,
    comp_name: &str,
    content_xml: &str,
    eff_base_vrc: &str,
    task_id: &str,
    label_uuid: &str,
    context_xml: &str,
    proactive_create: bool,
) -> Result<String, ScmError> {
    if proactive_create {
        ensure_dr_create_and_checkout(
            mgr,
            bde_name,
            comp_type,
            comp_name,
            content_xml,
            eff_base_vrc,
            task_id,
            label_uuid,
            context_xml,
        )
        .await?;
        return Ok(mgr.execute(params).await?);
    }

    match mgr.execute(params).await {
        Ok(resp) => {
            if let Some(fault) = crate::xml_tree::extract_xml_fault(&resp) {
                if is_missing_on_server_message(&fault) || is_missing_on_server_message(&resp) {
                    ensure_dr_create_and_checkout(
                        mgr,
                        bde_name,
                        comp_type,
                        comp_name,
                        content_xml,
                        eff_base_vrc,
                        task_id,
                        label_uuid,
                        context_xml,
                    )
                    .await?;
                    return Ok(mgr.execute(params).await?);
                }
            }
            Ok(resp)
        }
        Err(e) => {
            let scm_e: ScmError = e.into();
            if !is_missing_on_server_error(&scm_e) {
                return Err(scm_e);
            }
            ensure_dr_create_and_checkout(
                mgr,
                bde_name,
                comp_type,
                comp_name,
                content_xml,
                eff_base_vrc,
                task_id,
                label_uuid,
                context_xml,
            )
            .await?;
            Ok(mgr.execute(params).await?)
        }
    }
}

/// Uploads modified component XML to server Activity workarea via `DR_*.Put`
/// with Pre-Put Script Merge & Non-Empty Source Guardrail (`ln-model`), updating `.admin` via `after_put`.
/// For unregistered new components, transparently runs `DR_Create -> CheckOut -> Put`.
pub async fn put_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
) -> Result<VerificationReceipt, ScmError> {
    assert_not_extension_for_scm(comp_name, comp_type)?;

    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;

    let target_file = find_component_file(activity_dir, comp_name, comp_type)
        .ok_or_else(|| ScmError::FileNotFound(format!("Component file not found for '{comp_name}' in {:?}", activity_dir)))?;

    if is_file_readonly(&target_file) {
        return Err(ScmError::ReadOnlyComponent(comp_name.to_string()));
    }

    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };
    let label_uuid = if !meta.label_uuid.is_empty() { meta.label_uuid } else { task_id.clone() };
    let eff_base_vrc = base_vrc.unwrap_or(if !meta.base_vrc.is_empty() { &meta.base_vrc } else { "B61O_a_ext" });
    let dev_cp_owned = resolve_dev_cp(dev_connection, &meta.task_context, project_name);
    let dev_cp = dev_cp_owned.as_str();

    let rel_path = target_file.strip_prefix(activity_dir).unwrap_or(&target_file).to_string_lossy().to_string();
    let admin_path = activity_dir.join(".admin");
    let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
    let proactive_create = admin
        .get(&rel_path)
        .is_some_and(|e| e.is_created && !e.is_ever_checked_in);

    // Pre-Put Script Merge & Non-Empty Source Guardrail
    let content = ln_model::compact_tde_xml(&pre_put_merge_and_guard(&target_file, comp_name, comp_type, activity_dir)?);

    let context_xml = build_activity_context_xml(
        &task_id,
        eff_base_vrc,
        dev_cp,
        Some(&label_uuid),
        &meta.task_description,
        None,
    );

    let mgr = JcaBdeManager::new(client, dev_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "Put".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(content.clone()),
        context_xml: Some(context_xml.clone()),
        ..Default::default()
    };

    let resp_xml = execute_with_create_fallback(
        &mgr,
        &params,
        bde_name,
        comp_type,
        comp_name,
        &content,
        eff_base_vrc,
        &task_id,
        &label_uuid,
        &context_xml,
        proactive_create,
    )
    .await?;

    let receipt = parse_scm_receipt(
        &resp_xml,
        comp_name,
        comp_type,
        "Put",
        &task_id,
        &label_uuid,
        eff_base_vrc,
    )?;

    // Build 0640 CMStudio.copyToCMStore parity: synchronize <cmSaveBatchNr> from <editorSaveBatchNr>
    // after Put only for session (DR_Controller) and table (DR_Table).
    if let Some(synced_xml) = ln_model::sync_cm_save_batch_nr(&content, comp_type) {
        let _ = fs::write(&target_file, synced_xml);
    }

    // Update .admin after_put
    admin.after_put(&rel_path);
    let _ = admin.save_to_path(&admin_path);

    Ok(receipt)
}

fn find_xml_tag_end(s: &str, tag_start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = tag_start + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(i),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn find_balanced_xml_element(
    s: &str,
    mut match_open: impl FnMut(&str) -> bool,
) -> Option<(usize, usize, usize, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut target_tag: Option<String> = None;
    let mut outer_start = 0usize;
    let mut inner_start = 0usize;
    let mut depth = 0usize;

    while let Some(rel) = bytes[i..].iter().position(|&b| b == b'<') {
        i += rel;
        if s[i..].starts_with("<![CDATA[") {
            if let Some(end_rel) = s[i + 9..].find("]]>") {
                i += 9 + end_rel + 3;
                continue;
            } else {
                break;
            }
        }
        if s[i..].starts_with("<!--") {
            if let Some(end_rel) = s[i + 4..].find("-->") {
                i += 4 + end_rel + 3;
                continue;
            } else {
                break;
            }
        }
        if s[i..].starts_with("<?") {
            if let Some(end_rel) = s[i + 2..].find("?>") {
                i += 2 + end_rel + 2;
                continue;
            } else {
                break;
            }
        }

        let Some(tag_end) = find_xml_tag_end(s, i) else {
            break;
        };
        let tag_body = s[i + 1..tag_end].trim();
        if let Some(rest) = tag_body.strip_prefix('/') {
            let close_name = rest.split(|c: char| c.is_whitespace()).next().unwrap_or("");
            if let Some(ref tgt) = target_tag {
                if close_name == tgt {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some((outer_start, inner_start, i, tag_end + 1));
                    }
                }
            }
        } else if !tag_body.starts_with('!') {
            let is_self_closing = tag_body.ends_with('/');
            let name_part = tag_body.trim_end_matches('/').trim();
            let tag_name = name_part
                .split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or("");
            if target_tag.is_none() {
                if !tag_name.is_empty() && match_open(tag_name) {
                    if is_self_closing {
                        return Some((i, tag_end + 1, tag_end + 1, tag_end + 1));
                    }
                    target_tag = Some(tag_name.to_string());
                    outer_start = i;
                    inner_start = tag_end + 1;
                    depth = 1;
                }
            } else if let Some(ref tgt) = target_tag {
                if tag_name == tgt && !is_self_closing {
                    depth += 1;
                }
            }
        }
        i = tag_end + 1;
    }
    None
}

fn is_vsc_warning_accepted(accepted: &str) -> bool {
    matches!(
        accepted.trim().to_ascii_lowercase().as_str(),
        "true" | "yes" | "1"
    )
}

fn is_server_component_root_tag(tag: &str) -> bool {
    !tag.ends_with("Response")
        && (tag == "Procedure"
            || tag
                .strip_prefix("DR_")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')))
}

fn extract_server_component_xml(resp_xml: &str) -> Option<String> {
    let search_slice =
        if let Some((_, inner_start, inner_end, _)) = find_balanced_xml_element(resp_xml, |t| t == "DataArea") {
            &resp_xml[inner_start..inner_end]
        } else {
            resp_xml
        };

    let (outer_start, _, _, outer_end) =
        find_balanced_xml_element(search_slice, is_server_component_root_tag)?;
    Some(search_slice[outer_start..outer_end].to_string())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckinOptions {
    pub check_vsc: bool,
}

/// Checks in a component via `DR_*.CheckIn` with writable/checked-out precondition,
/// Pre-Put Script Merge & Non-Empty Source Guardrail (`ln-model`), server `<DR_*>` XML write-back
/// compacted to Single-Line TDE XML with OS Read-Only set, and `.admin` update via `after_checkin`.
#[allow(clippy::too_many_arguments)]
pub async fn checkin_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    comment: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
) -> Result<VerificationReceipt, ScmError> {
    checkin_component_with_options(
        client,
        comp_type,
        comp_name,
        activity_dir,
        project_name,
        comment,
        base_vrc,
        dev_connection,
        CheckinOptions::default(),
    )
    .await
}

/// Checks in a component with configurable options (e.g., `check_vsc`).
#[allow(clippy::too_many_arguments)]
pub async fn checkin_component_with_options(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    project_name: &str,
    comment: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
    options: CheckinOptions,
) -> Result<VerificationReceipt, ScmError> {
    assert_not_extension_for_scm(comp_name, comp_type)?;

    let info = get_bde_type_info(comp_type)
        .ok_or_else(|| ScmError::Other(format!("Unsupported component type '{comp_type}'")))?;
    let bde_name = info.bde;

    let target_file = find_component_file(activity_dir, comp_name, comp_type)
        .ok_or_else(|| ScmError::FileNotFound(format!("Component file not found for '{comp_name}' in {:?}", activity_dir)))?;

    // Writable / checked-out precondition before check-in
    if is_file_readonly(&target_file) {
        return Err(ScmError::ReadOnlyComponent(comp_name.to_string()));
    }
    let rel_path = target_file
        .strip_prefix(activity_dir)
        .unwrap_or(&target_file)
        .to_string_lossy()
        .to_string();
    let admin_path = activity_dir.join(".admin");
    let mut admin = AdminFile::load_from_path(&admin_path).unwrap_or_default();
    if let Some(entry) = admin.get(&rel_path) {
        if !entry.is_checked_out && !entry.is_created {
            return Err(ScmError::ReadOnlyComponent(comp_name.to_string()));
        }
    }

    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };
    let label_uuid = if !meta.label_uuid.is_empty() { meta.label_uuid } else { task_id.clone() };
    let eff_base_vrc = base_vrc.unwrap_or(if !meta.base_vrc.is_empty() { &meta.base_vrc } else { "B61O_a_ext" });
    let dev_cp_owned = resolve_dev_cp(dev_connection, &meta.task_context, project_name);
    let dev_cp = dev_cp_owned.as_str();

    // Pre-Put Script Merge & Non-Empty Source Guardrail
    let content = pre_put_merge_and_guard(&target_file, comp_name, comp_type, activity_dir)?;
    let payload_xml = if comment.trim().is_empty() {
        content.clone()
    } else {
        build_checkin_payload(&content, comment)?
    };
    let req_xml = ln_model::compact_tde_xml(&payload_xml);

    let (scm_enabled, reason) = is_project_scm_enabled(activity_dir);
    if !scm_enabled {
        fs::write(&target_file, &req_xml)?;
        let _ = set_file_readonly(&target_file, true);
        admin.after_checkin(&rel_path);
        let _ = admin.save_to_path(&admin_path);

        let mut hasher = Sha256::new();
        hasher.update(format!("NON_SCM_CKI:{comp_name}:{comment}").as_bytes());
        let token = format!("{:x}", hasher.finalize())[..16].to_string();

        return Ok(VerificationReceipt {
            component_name: comp_name.to_string(),
            component_type: comp_type.to_string(),
            operation: "CheckIn".to_string(),
            status: "SUCCESS".to_string(),
            server_timestamp: iso8601_now(),
            version_id: eff_base_vrc.to_string(),
            activity_name: task_id,
            activity_guid: label_uuid,
            receipt_token: token,
            raw_summary: format!("Non-SCM project ({reason}): Embedded check-in documentation into component definition."),
            scm_mode: Some("NON_SCM".to_string()),
        });
    }

    if options.check_vsc {
        let vsc_res = crate::build::execute_vsc(
            client,
            comp_type,
            comp_name,
            project_name,
            Some(activity_dir),
        )
        .await?;
        let unaccepted_count = vsc_res
            .warnings
            .iter()
            .filter(|w| !is_vsc_warning_accepted(&w.accepted))
            .count();
        if !vsc_res.passed || unaccepted_count > 0 {
            return Err(ScmError::Other(format!(
                "[VSC_CHECK_FAILED] VSC verification failed for {comp_type}:{comp_name} (verificationCode='{}', {} warning(s), {unaccepted_count} unaccepted); aborted before CheckIn.",
                vsc_res.verification_code,
                vsc_res.warnings.len(),
            )));
        }
        admin = AdminFile::load_from_path(&admin_path).unwrap_or(admin);
    }

    let doc_opt = (!comment.trim().is_empty()).then_some(comment);
    let context_xml = build_activity_context_xml(
        &task_id,
        eff_base_vrc,
        dev_cp,
        Some(&label_uuid),
        &meta.task_description,
        doc_opt,
    );

    let mgr = JcaBdeManager::new(client, dev_cp);
    let params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "CheckIn".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: Some(context_xml.clone()),
        ..Default::default()
    };

    let resp_xml = execute_with_create_fallback(
        &mgr,
        &params,
        bde_name,
        comp_type,
        comp_name,
        &content,
        eff_base_vrc,
        &task_id,
        &label_uuid,
        &context_xml,
        false,
    )
    .await?;

    let receipt = parse_scm_receipt(
        &resp_xml,
        comp_name,
        comp_type,
        "CheckIn",
        &task_id,
        &label_uuid,
        eff_base_vrc,
    )?;

    // Write server-returned <DR_*> element back to disk compacted to Single-Line TDE XML
    if let Some(dr_xml) = extract_server_component_xml(&resp_xml) {
        let compacted = ln_model::compact_tde_xml(&dr_xml);
        let _ = set_file_readonly(&target_file, false);
        fs::write(&target_file, &compacted)?;
    }

    // Set OS Read-Only upon verified server success
    let _ = set_file_readonly(&target_file, true);

    admin.after_checkin(&rel_path);
    let _ = admin.save_to_path(&admin_path);

    Ok(receipt)
}

/// Infers component type from file extension.
pub fn get_component_type_from_extension(ext: &str) -> Option<String> {
    let norm = ext.to_lowercase();
    for &ct in DEPENDENCY_ORDER {
        if let Some(info) = get_bde_type_info(ct) {
            if info.ext.to_lowercase() == norm {
                return Some(ct.to_string());
            }
        }
    }
    match norm.as_str() {
        ".tbl" => Some("table".to_string()),
        ".ses" => Some("session".to_string()),
        ".lib" => Some("library".to_string()),
        ".dmn" => Some("domain".to_string()),
        ".lbl" => Some("label".to_string()),
        ".mnu" => Some("menu".to_string()),
        ".rpt" => Some("report".to_string()),
        ".msg" => Some("message".to_string()),
        ".qst" | ".que" => Some("question".to_string()),
        ".fnc" | ".fun" => Some("function".to_string()),
        ".add" => Some("additional".to_string()),
        ".bus" => Some("businessobject".to_string()),
        ".cha" => Some("chart".to_string()),
        _ => None,
    }
}

/// Scans the activity workspace directory and returns modified / dirty components.
pub fn discover_dirty_components(activity_dir: &Path) -> Vec<DiscoveredComponent> {
    let mut map: HashMap<(String, String), DiscoveredComponent> = HashMap::new();

    // 1. Inspect .admin cache
    let admin_path = activity_dir.join(".admin");
    if let Ok(admin) = AdminFile::load_from_path(&admin_path) {
        for (rel_path, comp) in &admin.entries {
            if comp.is_checked_out || comp.is_dirty {
                let full = activity_dir.join(rel_path);
                let ext = full.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e)).unwrap_or_default();
                if let Some(c_type) = get_component_type_from_extension(&ext) {
                    let stem = full.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let is_ext = is_extension_component(&stem) || c_type == "extension";
                    let key = (c_type.to_ascii_lowercase(), stem.to_ascii_lowercase());
                    map.insert(key, DiscoveredComponent {
                        name: stem,
                        comp_type: c_type,
                        path: full,
                        is_extension: is_ext,
                        is_checked_out: comp.is_checked_out,
                        is_dirty: comp.is_dirty,
                    });
                }
            }
        }
    }

    // 2. Discover writable files on disk across managed extensions
    scan_writable_components(activity_dir, activity_dir, &mut map);

    let mut result: Vec<DiscoveredComponent> = map.into_values().collect();
    sort_discovered_components(&mut result);

    result
}

fn scan_writable_components(
    _root: &Path,
    current: &Path,
    map: &mut HashMap<(String, String), DiscoveredComponent>,
) {
    if let Ok(entries) = fs::read_dir(current) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if !name.starts_with('.') {
                        scan_writable_components(_root, &p, map);
                    }
                }
            } else if p.is_file() {
                let ext = p.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e)).unwrap_or_default();
                if let Some(c_type) = get_component_type_from_extension(&ext) {
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let key = (c_type.to_ascii_lowercase(), stem.to_ascii_lowercase());
                    if !is_file_readonly(&p) {
                        map.entry(key).or_insert_with(|| {
                            let is_ext = is_extension_component(&stem) || c_type == "extension";
                            DiscoveredComponent {
                                name: stem,
                                comp_type: c_type,
                                path: p,
                                is_extension: is_ext,
                                is_checked_out: true,
                                is_dirty: true,
                            }
                        });
                    }
                }
            }
        }
    }
}

/// Segregates components into standard SCM components vs Extension Modeler components (ADR 0006).
pub fn segregate_extension_components(
    components: Vec<DiscoveredComponent>,
) -> (Vec<DiscoveredComponent>, Vec<DiscoveredComponent>) {
    let mut standard = Vec::new();
    let mut extensions = Vec::new();

    for c in components {
        if c.is_extension || is_extension_component(&c.name) || c.comp_type.eq_ignore_ascii_case("extension") {
            extensions.push(c);
        } else {
            standard.push(c);
        }
    }

    (standard, extensions)
}

/// Generates Guide-and-Paste Markdown documentation for LN UI session `ttext1500m000` (ADR 0006).
pub fn format_extension_guide_markdown(segregated: &[DiscoveredComponent]) -> String {
    if segregated.is_empty() {
        return String::new();
    }

    let mut lines = Vec::new();
    lines.push("### Infor LN Extension Modeler Guide-and-Paste (ADR 0006)".to_string());
    lines.push("The following extension components are segregated from LN Studio BDE SCM.".to_string());
    lines.push("Please open Infor LN UI, navigate to session `ttext1500m000` (Extension Modeler), and paste the code:\n".to_string());

    for ext in segregated {
        let code = fs::read_to_string(&ext.path).unwrap_or_default();
        lines.push(format!("#### Extension Component: `{}`", ext.name));
        lines.push("- **Target Session**: `ttext1500m000`".to_string());
        lines.push(format!("- **File Location**: `{}`", ext.path.to_string_lossy()));
        lines.push("```4gl".to_string());
        lines.push(code.trim().to_string());
        lines.push("```\n".to_string());
    }

    lines.join("\n")
}

/// Batch Check-Out for all components in an activity.
/// Iterates in architectural dependency order and halts immediately on first failure.
pub async fn checkout_activity(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
    filter_components: Option<&[(String, String)]>,
) -> Result<BatchScmResult, ScmError> {
    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };

    let comps = if let Some(fc) = filter_components {
        let mut list = Vec::new();
        for (c_type, c_name) in fc {
            let target_file = get_target_component_path(activity_dir, c_name, c_type);
            let is_ext = is_extension_component(c_name) || c_type == "extension";
            list.push(DiscoveredComponent {
                name: c_name.clone(),
                comp_type: c_type.clone(),
                path: target_file,
                is_extension: is_ext,
                is_checked_out: false,
                is_dirty: false,
            });
        }
        sort_discovered_components(&mut list);
        list
    } else {
        let dirty = discover_dirty_components(activity_dir);
        if dirty.is_empty() {
            // Find all managed components on disk
            let mut all_map = HashMap::new();
            scan_all_managed_components(activity_dir, activity_dir, &mut all_map);
            let mut all: Vec<_> = all_map.into_values().collect();
            sort_discovered_components(&mut all);
            all
        } else {
            dirty
        }
    };

    let (standard, extensions) = segregate_extension_components(comps);
    let mut receipts = Vec::new();

    for comp in &standard {
        let res = checkout_component(
            client,
            &comp.comp_type,
            &comp.name,
            activity_dir,
            project_name,
            base_vrc,
            dev_connection,
        ).await?;
        receipts.push(res.receipt);
    }

    let guide_md = format_extension_guide_markdown(&extensions);

    Ok(BatchScmResult {
        activity: task_id,
        processed_count: receipts.len(),
        receipts,
        segregated_extensions: extensions,
        extension_guide_markdown: guide_md,
        f5_refresh_prompt: "Please press F5 (Refresh) in Infor LN Studio (Eclipse) to display updated server checkout status.".to_string(),
    })
}

/// Batch Check-In for all modified components in an activity with a single comment.
/// Automatically segregates Extension Modeler components (ADR 0006).
/// Iterates in architectural dependency order and halts immediately on first failure.
pub async fn checkin_activity(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
    comment: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
    filter_components: Option<&[(String, String)]>,
) -> Result<BatchScmResult, ScmError> {
    checkin_activity_with_options(
        client,
        activity_dir,
        project_name,
        comment,
        base_vrc,
        dev_connection,
        filter_components,
        CheckinOptions::default(),
    )
    .await
}

/// Batch Check-In with configurable `CheckinOptions` (such as `check_vsc`).
#[allow(clippy::too_many_arguments)]
pub async fn checkin_activity_with_options(
    client: &HttpClient,
    activity_dir: &Path,
    project_name: &str,
    comment: &str,
    base_vrc: Option<&str>,
    dev_connection: Option<&str>,
    filter_components: Option<&[(String, String)]>,
    options: CheckinOptions,
) -> Result<BatchScmResult, ScmError> {
    let meta = resolve_activity_scm_metadata(activity_dir);
    let task_id = if !meta.task_name.is_empty() { meta.task_name } else { "Activity".to_string() };

    let comps = if let Some(fc) = filter_components {
        let mut list = Vec::new();
        for (c_type, c_name) in fc {
            let target_file = get_target_component_path(activity_dir, c_name, c_type);
            let is_ext = is_extension_component(c_name) || c_type == "extension";
            list.push(DiscoveredComponent {
                name: c_name.clone(),
                comp_type: c_type.clone(),
                path: target_file,
                is_extension: is_ext,
                is_checked_out: true,
                is_dirty: true,
            });
        }
        sort_discovered_components(&mut list);
        list
    } else {
        discover_dirty_components(activity_dir)
    };

    let (standard, extensions) = segregate_extension_components(comps);
    let mut receipts = Vec::new();

    for comp in &standard {
        let r = checkin_component_with_options(
            client,
            &comp.comp_type,
            &comp.name,
            activity_dir,
            project_name,
            comment,
            base_vrc,
            dev_connection,
            options,
        ).await?;
        receipts.push(r);
    }

    let guide_md = format_extension_guide_markdown(&extensions);

    Ok(BatchScmResult {
        activity: task_id,
        processed_count: receipts.len(),
        receipts,
        segregated_extensions: extensions,
        extension_guide_markdown: guide_md,
        f5_refresh_prompt: "Please press F5 (Refresh) in Infor LN Studio (Eclipse) to display updated server checkin status.".to_string(),
    })
}

fn scan_all_managed_components(
    _root: &Path,
    current: &Path,
    map: &mut HashMap<(String, String), DiscoveredComponent>,
) {
    if let Ok(entries) = fs::read_dir(current) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if !name.starts_with('.') {
                        scan_all_managed_components(_root, &p, map);
                    }
                }
            } else if p.is_file() {
                let ext = p.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e)).unwrap_or_default();
                if let Some(c_type) = get_component_type_from_extension(&ext) {
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let key = (c_type.to_ascii_lowercase(), stem.to_ascii_lowercase());
                    map.entry(key).or_insert_with(|| {
                        let is_ext = is_extension_component(&stem) || c_type == "extension";
                        DiscoveredComponent {
                            name: stem,
                            comp_type: c_type,
                            path: p,
                            is_extension: is_ext,
                            is_checked_out: false,
                            is_dirty: false,
                        }
                    });
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncAdminResult {
    pub activity: String,
    pub total_disk_components: usize,
    pub total_registered: usize,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

/// Scans activity folder, enforces Single-XML TDE layout, preserves existing `.admin` flags and `m_path` prefixes,
/// fails fast on corrupt `.admin`, writes `.admin.bak`, registers untracked files non-destructively, and prunes only when `prune` is true.
pub fn sync_admin(activity_dir: &Path) -> Result<SyncAdminResult, ScmError> {
    sync_admin_with_options(activity_dir, false)
}

pub fn sync_admin_with_options(activity_dir: &Path, prune: bool) -> Result<SyncAdminResult, ScmError> {
    let mut disk_files: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    fn walk_sync(root: &Path, dir: &Path, disk_files: &mut std::collections::BTreeSet<String>) -> Result<(), ScmError> {
        let entries = fs::read_dir(dir)?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let dname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if dname.starts_with('.') {
                    continue;
                }
                if matches!(
                    dname.to_ascii_lowercase().as_str(),
                    "tables" | "sessions" | "domains" | "reports" | "labels" | "menus"
                    | "libraries" | "functions" | "messages" | "questions" | "additionals"
                    | "businessobjects" | "charts" | "additional_files"
                ) {
                    return Err(ScmError::Other(format!(
                        "Single-XML TDE layout violation in activity '{}': legacy plural directory '{}' detected",
                        root.display(),
                        dname
                    )));
                }
                walk_sync(root, &p, disk_files)?;
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                if ln_eclipse_compat::admin::is_managed_extension(&rel) {
                    let depth = rel.split('/').count();
                    let is_label = rel.ends_with(".lbl");
                    if depth < 3 && !(is_label && depth == 3) {
                        // Also allow <pkg>/label/<file>.lbl (depth 3); flag depth < 3
                        return Err(ScmError::Other(format!(
                            "Single-XML TDE layout violation in activity '{}': component '{}' is missing <pkg>/<type>/ folder nesting",
                            root.display(),
                            rel
                        )));
                    }
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    if is_extension_component(stem) || rel.contains("/library/ess/") || rel.contains("/library/est/") {
                        continue;
                    }
                    disk_files.insert(ln_eclipse_compat::admin::normalize_admin_path(&rel));
                }
            }
        }
        Ok(())
    }

    walk_sync(activity_dir, activity_dir, &mut disk_files)?;

    let admin_path = activity_dir.join(".admin");
    let mut admin = if admin_path.exists() {
        let parsed = AdminFile::load_from_path(&admin_path).map_err(|e| {
            ScmError::Other(format!(
                "Refusing to overwrite corrupt .admin at '{}': {}",
                admin_path.display(),
                e
            ))
        })?;
        let backup_path = activity_dir.join(".admin.bak");
        let _ = fs::copy(&admin_path, &backup_path);
        parsed
    } else {
        AdminFile::new()
    };
    if let Some(act_folder) = activity_dir.file_name().and_then(|s| s.to_str()) {
        admin.set_activity_folder(act_folder);
    }

    let act_prefix = admin.entries.iter().find_map(|(k, v)| {
        let norm_k = ln_eclipse_compat::admin::normalize_admin_path(k);
        if v.path.ends_with(&norm_k) && v.path.len() > norm_k.len() {
            Some(v.path[..v.path.len() - norm_k.len()].to_string())
        } else {
            None
        }
    });

    let existing_keys: std::collections::HashSet<String> = admin.entries.keys().cloned().collect();
    let mut added = Vec::new();
    for rel in &disk_files {
        if !existing_keys.contains(rel) {
            let is_ro = fs::metadata(activity_dir.join(rel))
                .is_ok_and(|m| m.permissions().readonly());
            if is_ro {
                admin.after_get(rel);
            } else {
                admin.after_create(rel);
            }
            if let Some(ref prefix) = act_prefix {
                if let Some(entry) = admin.get_mut(rel) {
                    entry.path = format!("{prefix}{rel}");
                }
            }
            added.push(rel.clone());
        }
    }

    let mut removed = Vec::new();
    if prune {
        for key in existing_keys {
            if ln_eclipse_compat::admin::is_managed_extension(&key) && !disk_files.contains(&key) {
                let fname = Path::new(&key).file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if !is_extension_component(fname) {
                    admin.remove(&key);
                    removed.push(key);
                }
            }
        }
    }

    admin.save_to_path(&admin_path)?;
    let act_name = activity_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("activity")
        .to_string();

    Ok(SyncAdminResult {
        activity: act_name,
        total_disk_components: disk_files.len(),
        total_registered: admin.entries.len(),
        added,
        removed,
    })
}

/// Returns dependency rank for pushing/creating components on the LN server
/// (`label` -> `domain` -> `table` -> `library/function` -> `message/question/additional/businessobject/chart` -> `report` -> `session` -> `menu` -> `extension`).
pub fn component_dependency_rank(comp_type: &str) -> u8 {
    match comp_type.to_ascii_lowercase().as_str() {
        "label" => 0,
        "domain" => 1,
        "table" => 2,
        "library" | "function" => 3,
        "message" | "question" | "additional" | "businessobject" | "chart" => 4,
        "report" => 5,
        "session" => 6,
        "menu" => 7,
        "extension" => 8,
        _ => 9,
    }
}

/// Sorts discovered components into strict LN Data Dictionary dependency order.
pub fn sort_discovered_components(items: &mut [DiscoveredComponent]) {
    items.sort_by(|a, b| {
        component_dependency_rank(&a.comp_type)
            .cmp(&component_dependency_rank(&b.comp_type))
            .then_with(|| a.comp_type.to_ascii_lowercase().cmp(&b.comp_type.to_ascii_lowercase()))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
}

/// Sorts `(comp_type, comp_name)` pairs into strict LN Data Dictionary dependency order.
pub fn sort_components_by_dependency_order(targets: &mut [(String, String)]) {
    targets.sort_by(|a, b| {
        component_dependency_rank(&a.0)
            .cmp(&component_dependency_rank(&b.0))
            .then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
            .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
    });
}

fn find_enclosing_activity_dir(file_path: &Path) -> Option<PathBuf> {
    let abs = fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    for anc in abs.ancestors().skip(1) {
        if anc.join(".admin").is_file() || anc.join(".project").is_file() {
            return Some(anc.to_path_buf());
        }
    }
    None
}

fn extract_component_modified_stamp(file_path: &Path) -> (Option<String>, Option<u128>) {
    let xml_stamp = fs::read_to_string(file_path).ok().and_then(|raw| {
        let re = Regex::new(r"<modificationDateTime>([^<]+)</modificationDateTime>").ok()?;
        re.captures(&raw).map(|c| c[1].trim().to_string())
    });
    let fs_mtime = fs::metadata(file_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let display = xml_stamp.clone().or_else(|| fs_mtime.map(|s| format!("epoch:{s}")));
    (display, fs_mtime.map(|s| s as u128))
}

fn read_admin_checked_out(activity_dir: &Path, norm_rel: &str) -> bool {
    let admin_path = activity_dir.join(".admin");
    if !admin_path.is_file() {
        return false;
    }
    AdminFile::load_from_path(&admin_path)
        .ok()
        .and_then(|af| af.get(norm_rel).map(|e| e.is_checked_out))
        .unwrap_or(false)
}

/// Scans sibling activities in the same workspace for checkout or timestamp drift on the same component.
pub fn check_multi_activity_drift(target_file: &Path) -> Result<Vec<MultiActivityDrift>, ScmError> {
    let Some(target_act) = find_enclosing_activity_dir(target_file) else {
        return Ok(Vec::new());
    };
    let Some(ws_root) = target_act.parent() else {
        return Ok(Vec::new());
    };
    let abs_target = fs::canonicalize(target_file).unwrap_or_else(|_| target_file.to_path_buf());
    let Ok(rel) = abs_target.strip_prefix(&target_act) else {
        return Ok(Vec::new());
    };
    let norm_rel = rel.to_string_lossy().replace('\\', "/");
    let target_checked_out = read_admin_checked_out(&target_act, &norm_rel);
    let (target_disp, target_mtime) = extract_component_modified_stamp(&abs_target);
    let target_xml_ts = target_disp.as_deref().filter(|s| !s.starts_with("epoch:"));

    let mut drifts = Vec::new();
    let Ok(entries) = fs::read_dir(ws_root) else {
        return Ok(drifts);
    };
    for entry in entries.flatten() {
        let sib_dir = entry.path();
        if !sib_dir.is_dir() || sib_dir == target_act {
            continue;
        }
        let sib_name = sib_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if sib_name.starts_with('.') {
            continue;
        }
        if !sib_dir.join(".admin").is_file() && !sib_dir.join(".project").is_file() {
            continue;
        }
        let sib_file = sib_dir.join(rel);
        if !sib_file.is_file() {
            continue;
        }

        let sib_checked_out = read_admin_checked_out(&sib_dir, &norm_rel);
        let (sib_disp, sib_mtime) = extract_component_modified_stamp(&sib_file);
        let sib_xml_ts = sib_disp.as_deref().filter(|s| !s.starts_with("epoch:"));

        let sib_is_newer = match (sib_xml_ts, target_xml_ts) {
            (Some(s), Some(t)) => s > t,
            _ => match (sib_mtime, target_mtime) {
                (Some(s), Some(t)) => s > t,
                _ => false,
            },
        };

        if sib_checked_out || sib_is_newer {
            let mut reasons = Vec::new();
            if sib_checked_out {
                reasons.push("sibling holds isCheckedOut=true");
            }
            if sib_is_newer {
                reasons.push("sibling has newer modificationDateTime");
            }
            drifts.push(MultiActivityDrift {
                sibling_activity: sib_name,
                sibling_file: sib_file,
                sibling_checked_out: sib_checked_out,
                target_checked_out,
                sibling_modified: sib_disp,
                target_modified: target_disp.clone(),
                reason: reasons.join(" & "),
            });
        }
    }

    Ok(drifts)
}

/// Blocks component mutation when sibling activities in the workspace exhibit checkout or timestamp drift.
pub fn assert_no_multi_activity_drift(target_file: &Path) -> Result<(), ScmError> {
    let drifts = check_multi_activity_drift(target_file)?;
    if drifts.is_empty() {
        return Ok(());
    }
    let details: Vec<String> = drifts
        .iter()
        .map(|d| {
            format!(
                "  - Sibling '{}' ({}): {} [sibling_checked_out={}, target_checked_out={}, sibling_mod={:?}, target_mod={:?}]",
                d.sibling_activity,
                d.sibling_file.display(),
                d.reason,
                d.sibling_checked_out,
                d.target_checked_out,
                d.sibling_modified,
                d.target_modified
            )
        })
        .collect();
    Err(ScmError::Other(format!(
        "[MULTI-ACTIVITY DRIFT] Refusing to mutate '{}' because {} sibling activity copy/copies conflict:\n{}\nVerify the active activity in LN Studio or pass --force to override.",
        target_file.display(),
        drifts.len(),
        details.join("\n")
    )))
}
