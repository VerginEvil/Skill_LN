use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};

use ln_eclipse_compat::admin::AdminFile;
use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
use ln_jca::client::HttpClient;
use ln_jca::error::JcaError;
use ln_jca::escape_xml;
use ln_model::current_iso_timestamp;
use ln_model::path_resolver::split_component_name;

use crate::activity::resolve_activity_context;
use crate::explorer::browse_components;
use crate::scm_engine::{get_component_type_from_extension, resolve_activity_scm_metadata, ScmError};
use crate::xml_tree::{extract_xml_fault, parse_xml_to_tree, SimpleXmlNode};

pub const COMPONENT_DETAILS_BATCH_SIZE: usize = 20;
pub const ONLINE_CACHE_TTL_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentDetailRequest {
    pub comp_type: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentDetail {
    pub comp_type: String,
    pub name: String,
    pub version_id: String,
    pub description: String,
    pub package: String,
    pub module: String,
    pub exists: bool,
    pub is_expired: String,
    pub is_checked_out: String,
    pub is_checked_out_parallel: String,
    pub raw_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CdfField {
    pub name: String,
    pub domain: String,
    pub datatype: String,
    pub max_length: String,
    pub mandatory: bool,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtFormField {
    pub name: String,
    pub label: String,
    pub domain: String,
    pub datatype: String,
    pub group_id: String,
    pub sequence: String,
    pub is_extension: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtCustomFormCommand {
    pub name: String,
    pub description: String,
    pub label: String,
    pub command_type: String,
    pub activation_type: String,
    pub activation_name: String,
    pub show_as_button: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TivLevelInfo {
    pub package: String,
    pub comp_type: String,
    pub tiv_level: String,
    pub numeric_level: Option<u32>,
    pub raw_response: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeObjectEntry {
    pub name: String,
    pub comp_type: String,
    pub object_type: String,
    pub version_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Default)]
pub struct OnlineValidationOptions {
    pub cache_dir: Option<PathBuf>,
    pub no_cache: bool,
    pub check_tiv: bool,
    pub check_permissions: bool,
    pub filter_patterns: Vec<String>,
    pub target_files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OnlineValidationResolution {
    pub labels: HashSet<String>,
    pub domains: HashSet<String>,
    pub components: HashSet<(String, String)>,
    pub diagnostics: Vec<String>,
    pub tiv_levels: HashMap<String, String>,
    pub cache_hits: usize,
    pub server_queries: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OnlineCacheEntry {
    exists: bool,
    #[serde(default)]
    version_id: String,
    cached_at: u64,
    #[serde(default)]
    updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct OnlineCacheFile {
    version: String,
    entries: HashMap<String, OnlineCacheEntry>,
}

fn eff_connection_point(connection_point: &str) -> &str {
    let trimmed = connection_point.trim();
    if trimmed.is_empty() {
        "ProjectServer"
    } else {
        trimmed
    }
}

/// Resolves `<project>_dev` connection point and `<ActivityID>` CM context from optional
/// explicit values, activity workspace metadata, or project name.
pub fn resolve_dev_cp_and_context(
    connection_point: &str,
    project_name: Option<&str>,
    activity_dir: Option<&Path>,
    explicit_context_xml: Option<&str>,
) -> (Option<String>, String) {
    let mut ctx = explicit_context_xml
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let mut act_cp = String::new();

    if let Some(dir) = activity_dir {
        let (resolved_ctx, resolved_cp) = resolve_activity_context(dir);
        if ctx.is_none() {
            ctx = resolved_ctx;
        }
        act_cp = resolved_cp;
    }

    let cp = if !connection_point.trim().is_empty() && connection_point.trim() != "ProjectServer" {
        connection_point.trim().to_string()
    } else if !act_cp.is_empty() && act_cp != "ProjectServer" {
        act_cp
    } else if let Some(proj) = project_name.map(str::trim).filter(|s| !s.is_empty()) {
        format!("{proj}_dev")
    } else {
        "ProjectServer".to_string()
    };

    (ctx, cp)
}

fn check_bde_fault(resp_xml: &str) -> Result<(), JcaError> {
    if let Some(fault) = extract_xml_fault(resp_xml) {
        return Err(JcaError::Protocol(fault));
    }
    Ok(())
}

/// Batch-fetches component existence and metadata via `FglStudio.GetComponentDetails` (`BDE`),
/// chunked at 20 components per request over `<project>_dev` with `<ActivityID>` context.
pub async fn get_component_details(
    client: &HttpClient,
    items: &[ComponentDetailRequest],
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<ComponentDetail>, JcaError> {
    let (details, _) =
        get_component_details_with_meta(client, items, connection_point, context_xml).await?;
    Ok(details)
}

async fn get_component_details_with_meta(
    client: &HttpClient,
    items: &[ComponentDetailRequest],
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<(Vec<ComponentDetail>, bool), JcaError> {
    if items.is_empty() {
        return Ok((Vec::new(), true));
    }

    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let mut results = Vec::new();
    let mut saw_structured_envelope = false;

    for chunk in items.chunks(COMPONENT_DETAILS_BATCH_SIZE) {
        let mut comp_nodes = String::new();
        for item in chunk {
            comp_nodes.push_str(&format!(
                "<Component><type>{}</type><name>{}</name></Component>",
                escape_xml(item.comp_type.trim()),
                escape_xml(item.name.trim())
            ));
        }
        let req_xml = format!(
            "<FglStudio><ComponentList><Components>{comp_nodes}</Components></ComponentList></FglStudio>"
        );

        let params = BdeParams {
            bde_name: "FglStudio".to_string(),
            method_name: "GetComponentDetails".to_string(),
            mode: Some(BdeExecutionMode::Bde),
            request_xml: Some(req_xml),
            context_xml: context_xml.map(ToString::to_string),
            ..Default::default()
        };

        let resp_xml = mgr.execute(&params).await?;
        check_bde_fault(&resp_xml)?;

        if resp_xml.contains("<ComponentList") || resp_xml.contains("<Components") || resp_xml.contains("<Component") {
            saw_structured_envelope = true;
        }

        let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;
        for node in tree.find_all("Component") {
            let name = node
                .child_text("name")
                .or_else(|| node.child_text("Name"))
                .or_else(|| node.attr("name"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let ctype = node
                .child_text("type")
                .or_else(|| node.child_text("Type"))
                .or_else(|| node.attr("type"))
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let (pkg_guess, mod_guess, _) = split_component_name(&name);
            let pkg = node
                .child_text("package")
                .or_else(|| node.attr("package"))
                .filter(|s| !s.is_empty())
                .unwrap_or(&pkg_guess)
                .to_string();
            let mod_code = node
                .child_text("module")
                .or_else(|| node.attr("module"))
                .filter(|s| !s.is_empty())
                .unwrap_or(&mod_guess)
                .to_string();
            let version_id = node
                .child_text("versionID")
                .or_else(|| node.attr("versionID"))
                .unwrap_or_default()
                .to_string();
            let description = node
                .child_text("description")
                .or_else(|| node.attr("description"))
                .unwrap_or_default()
                .to_string();
            let exists_flag = node
                .child_text("exists")
                .or_else(|| node.child_text("found"))
                .or_else(|| node.attr("exists"))
                .or_else(|| node.attr("found"));
            let status_flag = node
                .child_text("status")
                .or_else(|| node.attr("status"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            let exists = match exists_flag {
                Some(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "no" | "0"),
                None => !matches!(status_flag.as_str(), "missing" | "not_found" | "notfound"),
            };
            let is_expired = node
                .find_text("isExpired")
                .or_else(|| node.attr("isExpired"))
                .unwrap_or("no")
                .to_string();
            let is_checked_out = node
                .find_text("isCheckedOut")
                .or_else(|| node.attr("isCheckedOut"))
                .unwrap_or("no")
                .to_string();
            let is_checked_out_parallel = node
                .find_text("isCheckedOutParallel")
                .or_else(|| node.attr("isCheckedOutParallel"))
                .unwrap_or("no")
                .to_string();

            results.push(ComponentDetail {
                comp_type: ctype,
                name,
                version_id,
                description,
                package: pkg,
                module: mod_code,
                exists,
                is_expired,
                is_checked_out,
                is_checked_out_parallel,
                raw_xml: serialize_node_compact(node),
            });
        }
    }

    Ok((results, saw_structured_envelope))
}

fn serialize_node_compact(node: &SimpleXmlNode) -> String {
    let mut out = format!("<{}", node.tag);
    let mut attrs: Vec<(&String, &String)> = node.attributes.iter().collect();
    attrs.sort_by_key(|(k, _)| *k);
    for (k, v) in attrs {
        out.push_str(&format!(" {}=\"{}\"", k, escape_xml(v)));
    }
    if node.children.is_empty() && node.text.trim().is_empty() {
        out.push_str("/>");
        return out;
    }
    out.push('>');
    if !node.text.trim().is_empty() {
        out.push_str(&escape_xml(node.text.trim()));
    }
    for c in &node.children {
        out.push_str(&serialize_node_compact(c));
    }
    out.push_str(&format!("</{}>", node.tag));
    out
}

/// Fetches Customer Defined Fields (CDF) for a table via `FglStudio.GetCDFFields` (`BDE`).
pub async fn get_cdf_fields(
    client: &HttpClient,
    table_id: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<CdfField>, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!("<FglStudio><tableID>{}</tableID></FglStudio>", escape_xml(table_id.trim()));
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "GetCDFFields".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;

    let mut fields = Vec::new();
    for col in tree.find_all("Column") {
        if let Some(parsed) = parse_column_to_cdf(col) {
            fields.push(parsed);
        }
    }
    if fields.is_empty() {
        for fld in tree.find_all("Field") {
            if let Some(parsed) = parse_column_to_cdf(fld) {
                fields.push(parsed);
            }
        }
    }
    Ok(fields)
}

fn parse_column_to_cdf(col: &SimpleXmlNode) -> Option<CdfField> {
    let name = col
        .attr("name")
        .or_else(|| col.child_text("name"))
        .or_else(|| col.child_text("fieldName"))
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if name.is_empty() {
        return None;
    }

    let mut domain = String::new();
    let mut datatype = String::new();
    let mut max_length = String::new();

    if let Some(dt) = col.find_first("datatype") {
        domain = dt
            .child_text("name")
            .or_else(|| dt.attr("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        datatype = dt
            .child_text("nativeDatatype")
            .or_else(|| dt.attr("nativeDatatype"))
            .unwrap_or_default()
            .trim()
            .to_string();
        for facet in dt.find_all("Facet") {
            let ft = facet.child_text("type").unwrap_or_default().trim();
            if ft == "maxLength" || (ft == "totalDigits" && max_length.is_empty()) {
                max_length = facet.child_text("value").unwrap_or_default().trim().to_string();
            }
        }
    }
    if domain.is_empty() {
        domain = col
            .attr("domain")
            .or_else(|| col.child_text("domain"))
            .unwrap_or_default()
            .trim()
            .to_string();
    }
    if datatype.is_empty() {
        datatype = col
            .child_text("nativeDatatype")
            .or_else(|| col.attr("type"))
            .unwrap_or_default()
            .trim()
            .to_string();
    }
    let description = col
        .child_text("description")
        .or_else(|| col.attr("description"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let label = col
        .child_text("descriptionReference")
        .or_else(|| col.child_text("fieldLabel"))
        .or_else(|| col.attr("label"))
        .or_else(|| col.child_text("label"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let mandatory = col
        .child_text("isMandatory")
        .or_else(|| col.attr("isMandatory"))
        .or_else(|| col.attr("mandatory"))
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "yes" | "1"));

    Some(CdfField {
        name,
        domain,
        datatype,
        max_length,
        mandatory,
        label,
        description,
    })
}

fn split_session_parts(session_name: &str) -> (String, String, String) {
    let clean = session_name.trim();
    let (pkg, mod_code, ses) = split_component_name(clean);
    let eff_ses = if ses.is_empty() {
        clean.to_string()
    } else {
        ses
    };
    (pkg, mod_code, eff_ses)
}

/// Fetches Extension Modeler / CDF form fields for a session via `FglStudio.GetExtFormFields` (`BDE`).
pub async fn get_ext_form_fields(
    client: &HttpClient,
    session_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<ExtFormField>, JcaError> {
    let (pkg, mod_code, ses) = split_session_parts(session_name);
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><packageCode>{}</packageCode><moduleCode>{}</moduleCode><sessionCode>{}</sessionCode></FglStudio>",
        escape_xml(&pkg),
        escape_xml(&mod_code),
        escape_xml(&ses)
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "GetExtFormFields".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;

    let mut nodes = tree.find_all("FormField");
    if nodes.is_empty() {
        nodes = tree.find_all("Field");
    }
    let mut out = Vec::new();
    for node in nodes {
        let name = node
            .child_text("fieldName")
            .or_else(|| node.child_text("name"))
            .or_else(|| node.attr("fieldName"))
            .or_else(|| node.attr("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        out.push(ExtFormField {
            name,
            label: node
                .child_text("fieldLabel")
                .or_else(|| node.child_text("descriptionReference"))
                .or_else(|| node.child_text("label"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            domain: node
                .child_text("domain")
                .or_else(|| node.attr("domain"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            datatype: node
                .child_text("nativeDatatype")
                .or_else(|| node.child_text("datatype"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            group_id: node
                .child_text("groupID")
                .or_else(|| node.child_text("groupNumber"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            sequence: node
                .child_text("sequence")
                .or_else(|| node.attr("sequence"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            is_extension: true,
        });
    }
    Ok(out)
}

/// Fetches Extension Modeler custom form commands for a session via `FglStudio.GetExtCustomFormCommands` (`BDE`).
pub async fn get_ext_custom_form_commands(
    client: &HttpClient,
    session_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<ExtCustomFormCommand>, JcaError> {
    let (pkg, mod_code, ses) = split_session_parts(session_name);
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><packageCode>{}</packageCode><moduleCode>{}</moduleCode><sessionCode>{}</sessionCode></FglStudio>",
        escape_xml(&pkg),
        escape_xml(&mod_code),
        escape_xml(&ses)
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "GetExtCustomFormCommands".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;

    let mut nodes = tree.find_all("FormCommand");
    if nodes.is_empty() {
        nodes = tree.find_all("Command");
    }
    let mut out = Vec::new();
    for node in nodes {
        let name = node
            .child_text("name")
            .or_else(|| node.attr("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        out.push(ExtCustomFormCommand {
            name,
            description: node
                .child_text("description")
                .or_else(|| node.attr("description"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            label: node
                .child_text("descriptionReference")
                .or_else(|| node.child_text("label"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            command_type: node.child_text("type").unwrap_or_default().trim().to_string(),
            activation_type: node
                .child_text("activationType")
                .unwrap_or_default()
                .trim()
                .to_string(),
            activation_name: node
                .child_text("activationName")
                .unwrap_or_default()
                .trim()
                .to_string(),
            show_as_button: node
                .child_text("showAsButton")
                .unwrap_or_default()
                .trim()
                .to_string(),
        });
    }
    Ok(out)
}

async fn query_tiv_level(
    client: &HttpClient,
    method_name: &str,
    package: &str,
    comp_type: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<TivLevelInfo, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><packageCode>{}</packageCode><type>{}</type></FglStudio>",
        escape_xml(package.trim()),
        escape_xml(comp_type.trim())
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: method_name.to_string(),
        mode: Some(BdeExecutionMode::Show),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;
    let tiv_level = tree
        .find_text("tivLevel")
        .unwrap_or_default()
        .trim()
        .to_string();
    let numeric_level = tiv_level.parse::<u32>().ok();

    Ok(TivLevelInfo {
        package: package.trim().to_string(),
        comp_type: comp_type.trim().to_string(),
        tiv_level,
        numeric_level,
        raw_response: resp_xml,
    })
}

/// Queries maximum TIV level via `FglStudio.getMaxTiv` (`SHOW`).
pub async fn get_max_tiv(
    client: &HttpClient,
    package: &str,
    comp_type: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<TivLevelInfo, JcaError> {
    query_tiv_level(client, "getMaxTiv", package, comp_type, connection_point, context_xml).await
}

/// Queries maximum report TIV level via `FglStudio.getMaxReportTiv` (`SHOW`).
pub async fn get_max_report_tiv(
    client: &HttpClient,
    package: &str,
    comp_type: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<TivLevelInfo, JcaError> {
    query_tiv_level(
        client,
        "getMaxReportTiv",
        package,
        comp_type,
        connection_point,
        context_xml,
    )
    .await
}

/// Checks if a domain is a checkbox domain via `FglStudio.isCheckboxDomain` (`BDE`, `<RetVal>1</RetVal>` = true).
pub async fn is_checkbox_domain(
    client: &HttpClient,
    domain_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<bool, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><compCode>{}</compCode></FglStudio>",
        escape_xml(domain_name.trim())
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "isCheckboxDomain".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;
    let ret = tree
        .find_text("RetVal")
        .or_else(|| tree.find_text("result"))
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    Ok(matches!(ret.as_str(), "1" | "true" | "yes"))
}

/// Checks package/type edit permission via `FglStudio.hasPermission` (`BDE`, body contains `"yes"`).
pub async fn has_permission(
    client: &HttpClient,
    package: &str,
    comp_type: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<bool, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><packageCode>{}</packageCode><type>{}</type></FglStudio>",
        escape_xml(package.trim()),
        escape_xml(comp_type.trim())
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "hasPermission".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    Ok(resp_xml.to_ascii_lowercase().contains("yes"))
}

/// Checks component edit permission via `FglStudio.hasPermissionForComponent` (`BDE`, body contains `"yes"`).
pub async fn has_permission_for_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<bool, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><compType>{}</compType><compCode>{}</compCode></FglStudio>",
        escape_xml(comp_type.trim()),
        escape_xml(comp_name.trim())
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "hasPermissionForComponent".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    Ok(resp_xml.to_ascii_lowercase().contains("yes"))
}

/// Queries compiled runtime objects via `FglStudio.GetObjectList` (`BDE`).
pub async fn get_object_list(
    client: &HttpClient,
    package: &str,
    comp_type: &str,
    comp_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<RuntimeObjectEntry>, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let req_xml = format!(
        "<FglStudio><packageCode>{}</packageCode><type>{}</type><compCode>{}</compCode></FglStudio>",
        escape_xml(package.trim()),
        escape_xml(comp_type.trim()),
        escape_xml(comp_name.trim())
    );
    let params = BdeParams {
        bde_name: "FglStudio".to_string(),
        method_name: "GetObjectList".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp_xml = mgr.execute(&params).await?;
    check_bde_fault(&resp_xml)?;
    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;

    let mut nodes = tree.find_all("Object");
    if nodes.is_empty() {
        nodes = tree.find_all("Component");
    }
    if nodes.is_empty() {
        nodes = tree.find_all("item");
    }

    let mut out = Vec::new();
    for node in nodes {
        let name = node
            .child_text("name")
            .or_else(|| node.attr("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        out.push(RuntimeObjectEntry {
            name,
            comp_type: node
                .child_text("type")
                .or_else(|| node.attr("type"))
                .unwrap_or(comp_type)
                .trim()
                .to_string(),
            object_type: node
                .child_text("objectType")
                .or_else(|| node.attr("objectType"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            version_id: node
                .child_text("versionID")
                .or_else(|| node.attr("versionID"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            status: node
                .child_text("status")
                .or_else(|| node.attr("status"))
                .unwrap_or_default()
                .trim()
                .to_string(),
        });
    }
    Ok(out)
}

/// Fetches module source via `DR_Module.GetActivitySource` (when `context_xml` is `Some`)
/// or `DR_Module.GetProjectSource` (when `None`) over `<project>_dev`.
pub async fn get_module_source(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    version_id: Option<&str>,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<String, JcaError> {
    let mgr = JcaBdeManager::new(client, eff_connection_point(connection_point));
    let method = if context_xml.is_some() {
        "GetActivitySource"
    } else {
        "GetProjectSource"
    };
    let ver_xml = version_id
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| format!("<versionID>{}</versionID>", escape_xml(v)))
        .unwrap_or_default();
    let req_xml = format!(
        "<DR_Module><type>{}</type><name>{}</name>{ver_xml}</DR_Module>",
        escape_xml(comp_type.trim()),
        escape_xml(comp_name.trim())
    );
    let params = BdeParams {
        bde_name: "DR_Module".to_string(),
        method_name: method.to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(req_xml),
        context_xml: context_xml.map(ToString::to_string),
        ..Default::default()
    };

    let resp = mgr.execute(&params).await?;
    check_bde_fault(&resp)?;
    Ok(resp)
}

pub async fn get_module_activity_source(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    version_id: Option<&str>,
    connection_point: &str,
    context_xml: &str,
) -> Result<String, JcaError> {
    get_module_source(
        client,
        comp_type,
        comp_name,
        version_id,
        connection_point,
        Some(context_xml),
    )
    .await
}

pub async fn get_module_project_source(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    version_id: Option<&str>,
    connection_point: &str,
) -> Result<String, JcaError> {
    get_module_source(
        client,
        comp_type,
        comp_name,
        version_id,
        connection_point,
        None,
    )
    .await
}

// =========================================================================
// Targeted Online Reference Extraction + 5-Minute TTL Workspace Cache
// =========================================================================

fn resolve_online_cache_path(activity_dir: &Path, cache_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = cache_dir {
        return dir.join(".ln_online_cache.json");
    }
    if let Some(parent) = activity_dir.parent() {
        if parent.join(".metadata").is_dir() {
            return parent.join(".ln_online_cache.json");
        }
    }
    activity_dir.join(".ln_online_cache.json")
}

fn epoch_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn collect_scoped_component_files(
    activity_dir: &Path,
    filter_patterns: &[String],
    target_files: &[PathBuf],
) -> Vec<(String, String, PathBuf)> {
    let mut out = Vec::new();
    let mut stack = vec![activity_dir.to_path_buf()];
    let abs_targets: Vec<PathBuf> = target_files
        .iter()
        .map(|tf| {
            let p = if tf.is_absolute() {
                tf.clone()
            } else {
                activity_dir.join(tf)
            };
            fs::canonicalize(&p).unwrap_or(p)
        })
        .collect();
    let has_scope = !filter_patterns.is_empty() || !target_files.is_empty();

    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                    if !n.starts_with('.') {
                        stack.push(p);
                    }
                }
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else { continue };
            let dot_ext = format!(".{}", ext.to_ascii_lowercase());
            let Some(ctype) = get_component_type_from_extension(&dot_ext) else { continue };
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };

            if has_scope {
                let abs_p = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                let file_match = abs_targets.iter().any(|tf| tf == &abs_p || tf == &p);
                let stem_low = stem.to_ascii_lowercase();
                let fname_low = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let filter_match = filter_patterns.iter().any(|pat| {
                    let needle = pat.trim().trim_matches('*').to_ascii_lowercase();
                    !needle.is_empty() && (stem_low.contains(&needle) || fname_low.contains(&needle))
                });
                if !file_match && !filter_match {
                    continue;
                }
            }
            out.push((ctype, stem.to_string(), p));
        }
    }
    out
}

struct ExtractedReferences {
    labels: HashSet<String>,
    domains: HashSet<String>,
    components: HashSet<(String, String)>,
    local_labels: HashSet<String>,
    local_domains: HashSet<String>,
    scoped_items: Vec<(String, String, PathBuf)>,
}

fn extract_references_from_activity(
    activity_dir: &Path,
    filter_patterns: &[String],
    target_files: &[PathBuf],
) -> ExtractedReferences {
    let all_files = collect_scoped_component_files(activity_dir, &[], &[]);
    let mut local_labels = HashSet::new();
    let mut local_domains = HashSet::new();
    for (ct, stem, _) in &all_files {
        if ct == "label" {
            local_labels.insert(stem.to_ascii_lowercase());
        } else if ct == "domain" {
            local_domains.insert(stem.to_ascii_lowercase());
        }
    }
    if let Some(ws_dir) = activity_dir.parent() {
        let ref_lbl = ws_dir.join(".reference").join("label");
        if let Ok(rd) = fs::read_dir(&ref_lbl) {
            for e in rd.flatten() {
                if let Some(st) = e.path().file_stem().and_then(|s| s.to_str()) {
                    local_labels.insert(st.to_ascii_lowercase());
                }
            }
        }
    }

    let scoped_items = collect_scoped_component_files(activity_dir, filter_patterns, target_files);

    let mut labels = HashSet::new();
    let mut domains = HashSet::new();
    let mut components: HashSet<(String, String)> = HashSet::new();

    let dref_attr_re = Regex::new(r#"descriptionReference="([^"]+)""#).unwrap();
    let dref_elem_re = Regex::new(r"<descriptionReference>([^<]+)</descriptionReference>").unwrap();
    let flbl_re = Regex::new(r"<fieldLabel>([^<]+)</fieldLabel>").unwrap();
    let script_tbl_re = Regex::new(r"(?im)^\s*table\s+t([a-z0-9_]+)").unwrap();
    let script_inc_re = Regex::new(r#"(?im)^\s*#include\s+[<"]([^>"]+)[>"]"#).unwrap();
    let script_dom_re = Regex::new(r"(?im)\bdomain\s+([a-z0-9_.]+)").unwrap();

    for (ct, stem, path) in &scoped_items {
        let Ok(xml) = fs::read_to_string(path) else { continue };
        let pkg_prefix = path
            .strip_prefix(activity_dir)
            .ok()
            .and_then(|r| r.components().next())
            .and_then(|c| c.as_os_str().to_str())
            .map(str::to_ascii_lowercase)
            .filter(|s| s.len() == 2)
            .unwrap_or_else(|| stem.chars().take(2).collect::<String>().to_ascii_lowercase());

        for cap in dref_attr_re.captures_iter(&xml) {
            let l = cap[1].trim().to_ascii_lowercase();
            if !l.is_empty() && !local_labels.contains(&l) {
                labels.insert(l);
            }
        }
        for cap in dref_elem_re.captures_iter(&xml) {
            let l = cap[1].trim().to_ascii_lowercase();
            if !l.is_empty() && !local_labels.contains(&l) {
                labels.insert(l);
            }
        }
        for cap in flbl_re.captures_iter(&xml) {
            let raw = cap[1].trim().to_ascii_lowercase();
            if !raw.is_empty() {
                if !local_labels.contains(&raw) {
                    labels.insert(raw.clone());
                }
                if !pkg_prefix.is_empty()
                    && !raw.starts_with(&pkg_prefix)
                    && !raw.starts_with("gen.")
                    && !raw.starts_with("whgen.")
                {
                    let prefixed = format!("{pkg_prefix}{raw}");
                    if !local_labels.contains(&prefixed) {
                        labels.insert(prefixed);
                    }
                }
            }
        }

        if let Ok(tree) = parse_xml_to_tree(&xml) {
            // Domains from <Column><datatype><name>...</name></datatype></Column>
            for col in tree.find_all("Column") {
                if let Some(dt) = col.find_first("datatype") {
                    if let Some(dname) = dt.child_text("name").or_else(|| dt.attr("name")) {
                        let d = dname.trim().to_ascii_lowercase();
                        if !d.is_empty() && !local_domains.contains(&d) {
                            domains.insert(d);
                        }
                    }
                }
                if let Some(dname) = col.attr("domain").or_else(|| col.child_text("domain")) {
                    let d = dname.trim().to_ascii_lowercase();
                    if !d.is_empty() && !local_domains.contains(&d) {
                        domains.insert(d);
                    }
                }
            }
            // Domains & labels from Reports
            for inp in tree.find_all("InputField") {
                if let Some(dom) = inp.child_text("domain") {
                    let d = dom.trim().to_ascii_lowercase();
                    if !d.is_empty() && !local_domains.contains(&d) {
                        domains.insert(d);
                    }
                }
                if let Some(lbl) = inp.child_text("label") {
                    let l = lbl.trim().to_ascii_lowercase();
                    if !l.is_empty() && !local_labels.contains(&l) {
                        labels.insert(l);
                    }
                }
            }
            for of in tree.find_all("ReportOutputField") {
                if let Some(dom) = of.child_text("domain") {
                    let d = dom.trim().to_ascii_lowercase();
                    if !d.is_empty() && !local_domains.contains(&d) {
                        domains.insert(d);
                    }
                }
            }
            for sp in tree.find_all("ReportSpecial") {
                if let Some(lbl) = sp.child_text("label") {
                    let l = lbl.trim().to_ascii_lowercase();
                    if !l.is_empty() && !local_labels.contains(&l) {
                        labels.insert(l);
                    }
                }
            }
            if ct == "question" {
                if let Some(dom) = tree.child_text("domain") {
                    let d = dom.trim().to_ascii_lowercase();
                    if !d.is_empty() && !local_domains.contains(&d) {
                        domains.insert(d);
                    }
                }
            }
            if ct == "report" {
                if let Some(tbl) = tree.child_text("table").or_else(|| tree.attr("table")) {
                    let t = tbl.trim().to_ascii_lowercase();
                    if !t.is_empty() {
                        components.insert(("table".to_string(), t));
                    }
                }
            }
            for tr in tree.find_all("TableRelationship") {
                if let Some(to_tbl) = tr.child_text("toTable") {
                    let t = to_tbl.trim().to_ascii_lowercase();
                    if !t.is_empty() {
                        components.insert(("table".to_string(), t));
                    }
                }
            }
            if ct == "session" {
                for to_tbl in tree.find_all("toTable") {
                    let t = to_tbl.text.trim().to_ascii_lowercase();
                    if !t.is_empty() {
                        components.insert(("table".to_string(), t));
                    }
                }
                for rel in tree.find_all("ControllerReportRelationship") {
                    if let Some(r) = rel.child_text("report").or_else(|| rel.child_text("toReport")) {
                        let r_low = r.trim().to_ascii_lowercase();
                        if !r_low.is_empty() {
                            components.insert(("report".to_string(), r_low));
                        }
                    }
                }
                for rel in tree.find_all("ControllerSynchronizedChildRelationship") {
                    if let Some(s) = rel.child_text("toSession").or_else(|| rel.child_text("session")) {
                        let s_low = s.trim().to_ascii_lowercase();
                        if !s_low.is_empty() {
                            components.insert(("session".to_string(), s_low));
                        }
                    }
                }
            }
            for mc in tree.find_all("MenuChoice") {
                let mtype = mc.child_text("menuFieldType").unwrap_or("").trim();
                let tgt = mc
                    .child_text("menuFieldName")
                    .or_else(|| mc.child_text("menuField"))
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if !tgt.is_empty() {
                    let target_ct = match mtype {
                        "1" => Some("session"),
                        "2" => Some("menu"),
                        _ => None,
                    };
                    if let Some(tc) = target_ct {
                        components.insert((tc.to_string(), tgt));
                    }
                }
            }
        }

        if let Some(script) = ln_model::extract_script(&xml) {
            for cap in script_tbl_re.captures_iter(&script) {
                let t = cap[1].trim().to_ascii_lowercase();
                if !t.is_empty() {
                    components.insert(("table".to_string(), t));
                }
            }
            for cap in script_inc_re.captures_iter(&script) {
                let inc = cap[1]
                    .trim()
                    .trim_end_matches(".fnc")
                    .trim_end_matches(".h")
                    .to_ascii_lowercase();
                if !inc.is_empty() {
                    components.insert(("function".to_string(), inc));
                }
            }
            for cap in script_dom_re.captures_iter(&script) {
                let d = cap[1].trim().to_ascii_lowercase();
                if !d.is_empty() && d.len() >= 4 && !local_domains.contains(&d) {
                    domains.insert(d);
                }
            }
        }
    }

    // Include isCreated && !isEverCheckedIn components from .admin for server existence check
    if let Ok(admin) = AdminFile::load_from_path(&activity_dir.join(".admin")) {
        for (rel, entry) in &admin.entries {
            if entry.is_created && !entry.is_ever_checked_in {
                let norm = rel.replace('\\', "/");
                let p = Path::new(&norm);
                if let (Some(ext), Some(stem)) = (
                    p.extension().and_then(|e| e.to_str()),
                    p.file_stem().and_then(|s| s.to_str()),
                ) {
                    let dot_ext = format!(".{}", ext.to_ascii_lowercase());
                    if let Some(ct) = get_component_type_from_extension(&dot_ext) {
                        components.insert((ct, stem.to_ascii_lowercase()));
                    }
                }
            }
        }
    }

    ExtractedReferences {
        labels,
        domains,
        components,
        local_labels,
        local_domains,
        scoped_items,
    }
}

/// Resolves only the labels, domains, and components actually referenced by target activity files
/// using batched `FglStudio.GetComponentDetails` (20/call) + targeted prefix fallback + 5-minute TTL workspace cache,
/// eliminating full `tc` `%` catalog scans.
pub async fn resolve_online_references(
    client: &HttpClient,
    activity_dir: &Path,
    opts: &OnlineValidationOptions,
) -> Result<OnlineValidationResolution, ScmError> {
    let extracted =
        extract_references_from_activity(activity_dir, &opts.filter_patterns, &opts.target_files);
    let mut res = OnlineValidationResolution {
        labels: extracted.local_labels.clone(),
        domains: extracted.local_domains.clone(),
        ..Default::default()
    };

    let (act_ctx, act_cp) = resolve_activity_context(activity_dir);
    let meta = resolve_activity_scm_metadata(activity_dir);
    let dev_cp = if act_cp != "ProjectServer" {
        act_cp
    } else if !meta.task_context.is_empty() {
        meta.task_context
    } else {
        "ProjectServer".to_string()
    };

    let cache_path = resolve_online_cache_path(activity_dir, opts.cache_dir.as_deref());
    let now_secs = epoch_secs_now();
    let mut cache_file: OnlineCacheFile = if cache_path.is_file() {
        fs::read_to_string(&cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| OnlineCacheFile {
                version: "1.0".to_string(),
                entries: HashMap::new(),
            })
    } else {
        OnlineCacheFile {
            version: "1.0".to_string(),
            entries: HashMap::new(),
        }
    };
    if cache_file.version.is_empty() {
        cache_file.version = "1.0".to_string();
    }

    let mut all_queries: Vec<(String, String)> = Vec::new();
    for l in &extracted.labels {
        all_queries.push(("label".to_string(), l.clone()));
    }
    for d in &extracted.domains {
        all_queries.push(("domain".to_string(), d.clone()));
    }
    for (ct, cn) in &extracted.components {
        all_queries.push((ct.clone(), cn.clone()));
    }
    all_queries.sort();
    all_queries.dedup();

    let mut uncached: Vec<ComponentDetailRequest> = Vec::new();
    for (ct, cn) in &all_queries {
        let key = format!("{ct}:{cn}");
        if !opts.no_cache {
            if let Some(entry) = cache_file.entries.get(&key) {
                if now_secs.saturating_sub(entry.cached_at) < ONLINE_CACHE_TTL_SECS {
                    res.cache_hits += 1;
                    if entry.exists {
                        record_resolved_item(&mut res, ct, cn);
                    }
                    continue;
                }
            }
        }
        uncached.push(ComponentDetailRequest {
            comp_type: ct.clone(),
            name: cn.clone(),
        });
    }

    let mut cache_dirty = false;
    if !uncached.is_empty() {
        let iso_now = current_iso_timestamp();
        res.server_queries += uncached.len().div_ceil(COMPONENT_DETAILS_BATCH_SIZE);

        match get_component_details_with_meta(client, &uncached, &dev_cp, act_ctx.as_deref()).await
        {
            Ok((details, saw_structured)) if saw_structured => {
                let mut returned_map: HashMap<(String, String), bool> = HashMap::new();
                for d in details {
                    let k = (d.comp_type.to_ascii_lowercase(), d.name.to_ascii_lowercase());
                    returned_map.insert(k, d.exists);
                }
                for req in &uncached {
                    let ct_low = req.comp_type.to_ascii_lowercase();
                    let cn_low = req.name.to_ascii_lowercase();
                    let exists = returned_map
                        .get(&(ct_low.clone(), cn_low.clone()))
                        .copied()
                        .unwrap_or(false);
                    if exists {
                        record_resolved_item(&mut res, &ct_low, &cn_low);
                    }
                    cache_file.entries.insert(
                        format!("{ct_low}:{cn_low}"),
                        OnlineCacheEntry {
                            exists,
                            version_id: String::new(),
                            cached_at: now_secs,
                            updated_at: iso_now.clone(),
                        },
                    );
                    cache_dirty = true;
                }
            }
            _ => {
                // Targeted prefix fallback (never bare '%' catalog dump)
                let mut grouped: HashMap<(String, String, String), Vec<(String, String)>> =
                    HashMap::new();
                for req in &uncached {
                    let ct_low = req.comp_type.to_ascii_lowercase();
                    let cn_low = req.name.to_ascii_lowercase();
                    let pkg = if cn_low.len() >= 2 {
                        cn_low[..2].to_string()
                    } else {
                        String::new()
                    };
                    let prefix_len = cn_low.len().min(5);
                    let prefix = if prefix_len >= 4 {
                        format!("{}*", &cn_low[..prefix_len])
                    } else {
                        format!("{cn_low}*")
                    };
                    grouped
                        .entry((pkg, ct_low.clone(), prefix))
                        .or_default()
                        .push((ct_low, cn_low));
                }

                for ((pkg, ct_low, prefix), targets) in grouped {
                    let filter_str = if targets.len() == 1 {
                        targets[0].1.clone()
                    } else {
                        prefix
                    };
                    res.server_queries += 1;
                    let found_names: HashSet<String> = match browse_components(
                        client,
                        &pkg,
                        &ct_low,
                        &filter_str,
                        &dev_cp,
                        act_ctx.as_deref(),
                    )
                    .await
                    {
                        Ok(rows) => rows
                            .into_iter()
                            .map(|r| r.name.to_ascii_lowercase())
                            .collect(),
                        Err(_) => HashSet::new(),
                    };

                    for (t_ct, t_cn) in targets {
                        let exists = found_names.contains(&t_cn);
                        if exists {
                            record_resolved_item(&mut res, &t_ct, &t_cn);
                        }
                        cache_file.entries.insert(
                            format!("{t_ct}:{t_cn}"),
                            OnlineCacheEntry {
                                exists,
                                version_id: String::new(),
                                cached_at: now_secs,
                                updated_at: iso_now.clone(),
                            },
                        );
                        cache_dirty = true;
                    }
                }
            }
        }
    }

    if cache_dirty {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json_str) = serde_json::to_string_pretty(&cache_file) {
            let _ = fs::write(&cache_path, json_str);
        }
    }

    // Optional edit permission checks
    if opts.check_permissions {
        for (ct, cname, _) in &extracted.scoped_items {
            if matches!(
                has_permission_for_component(client, ct, cname, &dev_cp, act_ctx.as_deref()).await,
                Ok(false)
            ) {
                res.diagnostics.push(format!(
                    "[PERMISSION] Edit permission denied for {ct}:{cname} on '{dev_cp}'."
                ));
            }
        }
    }

    // Optional TIV level checks
    if opts.check_tiv {
        let mut pkg_types: HashSet<(String, String)> = HashSet::new();
        for (ct, cname, _) in &extracted.scoped_items {
            let (pkg, _, _) = split_component_name(cname);
            if !pkg.is_empty() {
                pkg_types.insert((pkg, ct.clone()));
            }
        }
        for (pkg, ct) in pkg_types {
            let tiv_res = if ct == "report" {
                get_max_report_tiv(client, &pkg, &ct, &dev_cp, act_ctx.as_deref()).await
            } else {
                get_max_tiv(client, &pkg, &ct, &dev_cp, act_ctx.as_deref()).await
            };
            if let Ok(info) = tiv_res {
                if !info.tiv_level.is_empty() {
                    res.tiv_levels.insert(format!("{pkg}:{ct}"), info.tiv_level);
                }
            }
        }
    }

    Ok(res)
}

fn record_resolved_item(res: &mut OnlineValidationResolution, comp_type: &str, name: &str) {
    match comp_type {
        "label" => {
            res.labels.insert(name.to_string());
        }
        "domain" => {
            res.domains.insert(name.to_string());
        }
        other => {
            res.components.insert((other.to_string(), name.to_string()));
        }
    }
}
