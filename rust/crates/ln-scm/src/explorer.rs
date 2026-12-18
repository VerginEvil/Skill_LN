use std::collections::HashMap;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use ln_eclipse_compat::AdminFile;
use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
use ln_jca::client::HttpClient;
use ln_jca::error::JcaError;
use ln_jca::filter::{BdeFilter, BdeSelection};
use crate::xml_tree::parse_xml_to_tree;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BdeTypeInfo {
    pub bde: &'static str,
    pub ext: &'static str,
    pub subfolder: &'static str,
    pub type_attr: Option<&'static str>,
    pub readonly_only: bool,
}

pub fn get_bde_type_info(comp_type: &str) -> Option<BdeTypeInfo> {
    match comp_type.trim().to_lowercase().as_str() {
        "table" => Some(BdeTypeInfo { bde: "DR_Table", ext: ".tbl", subfolder: "tables", type_attr: None, readonly_only: false }),
        "session" => Some(BdeTypeInfo { bde: "DR_Controller", ext: ".ses", subfolder: "sessions", type_attr: None, readonly_only: false }),
        "library" => Some(BdeTypeInfo { bde: "DR_Module", ext: ".lib", subfolder: "libraries", type_attr: Some("library"), readonly_only: false }),
        "extension" => Some(BdeTypeInfo { bde: "DR_Module", ext: ".lib", subfolder: "extensions", type_attr: Some("extension"), readonly_only: true }),
        "function" => Some(BdeTypeInfo { bde: "DR_Module", ext: ".fnc", subfolder: "functions", type_attr: Some("function"), readonly_only: false }),
        "domain" => Some(BdeTypeInfo { bde: "DR_Domain", ext: ".dmn", subfolder: "domains", type_attr: None, readonly_only: false }),
        "label" => Some(BdeTypeInfo { bde: "DR_Label", ext: ".lbl", subfolder: "labels", type_attr: None, readonly_only: false }),
        "report" => Some(BdeTypeInfo { bde: "DR_Report", ext: ".rpt", subfolder: "reports", type_attr: None, readonly_only: false }),
        "message" => Some(BdeTypeInfo { bde: "DR_Message", ext: ".msg", subfolder: "messages", type_attr: None, readonly_only: false }),
        "question" => Some(BdeTypeInfo { bde: "DR_Question", ext: ".qst", subfolder: "questions", type_attr: None, readonly_only: false }),
        "menu" => Some(BdeTypeInfo { bde: "DR_Menu", ext: ".mnu", subfolder: "menus", type_attr: None, readonly_only: false }),
        "additional" => Some(BdeTypeInfo { bde: "DR_AdditionalFile", ext: ".add", subfolder: "additional_files", type_attr: None, readonly_only: false }),
        "businessobject" | "bus" | "bod" => Some(BdeTypeInfo { bde: "DR_BusinessObject", ext: ".bus", subfolder: "businessobjects", type_attr: None, readonly_only: false }),
        "chart" | "cha" => Some(BdeTypeInfo { bde: "DR_Chart", ext: ".cha", subfolder: "charts", type_attr: None, readonly_only: false }),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionResolution {
    pub library_name: String,
    pub ext_type: String,
    pub target_code: String,
    pub component_type: String,
    pub is_extension: bool,
}

/// Deterministically resolves standard table/session codes to Extension Modeler library names
/// and vice-versa (ADR 0006, 0014).
pub fn resolve_extension_component_name(comp_name: &str, comp_type: &str) -> ExtensionResolution {
    let clean = comp_name.trim().to_lowercase();
    let ctype = comp_type.trim().to_lowercase();

    if let Some(rest) = clean.strip_prefix("txest") {
        return ExtensionResolution {
            library_name: clean.clone(),
            ext_type: "est".to_string(),
            target_code: rest.to_string(),
            component_type: "table".to_string(),
            is_extension: true,
        };
    }
    if let Some(rest) = clean.strip_prefix("txess") {
        let mod_code = rest.to_string();
        return ExtensionResolution {
            library_name: clean,
            ext_type: "ess".to_string(),
            target_code: mod_code,
            component_type: "session".to_string(),
            is_extension: true,
        };
    }
    if clean.starts_with("txesb") || clean.starts_with("txesm") || clean.starts_with("txesr") {
        let ext_type = if clean.len() >= 5 { clean[2..5].to_string() } else { "ess".to_string() };
        return ExtensionResolution {
            library_name: clean.clone(),
            ext_type,
            target_code: clean,
            component_type: "extension".to_string(),
            is_extension: true,
        };
    }

    let is_table_code = (clean.len() == 8 && clean[5..].chars().all(|c| c.is_ascii_digit())) || ctype == "table";
    let is_session_code = (clean.len() >= 12 && (clean.contains('m') || clean.contains('s'))) || ctype == "session";

    if (ctype == "extension" || ctype.is_empty()) && is_table_code && !is_session_code {
        ExtensionResolution {
            library_name: format!("txest{clean}"),
            ext_type: "est".to_string(),
            target_code: clean,
            component_type: "table".to_string(),
            is_extension: true,
        }
    } else if (ctype == "extension" || ctype.is_empty()) && is_session_code {
        let session_body = if clean.len() > 2 { &clean[2..] } else { clean.as_str() };
        let lib_name = if session_body.len() >= 3 {
            let mod_part = &session_body[..3];
            let code_part = &session_body[3..];
            let pos = code_part.find('m').or_else(|| code_part.find('s'));
            if let Some(p) = pos {
                let end = (p + 2).min(code_part.len());
                format!("txess{mod_part}{}", &code_part[..end])
            } else {
                format!("txess{session_body}")
            }
        } else {
            format!("txess{session_body}")
        };
        ExtensionResolution {
            library_name: lib_name,
            ext_type: "ess".to_string(),
            target_code: clean,
            component_type: "session".to_string(),
            is_extension: true,
        }
    } else if ctype == "extension" {
        ExtensionResolution {
            library_name: clean.clone(),
            ext_type: "ess".to_string(),
            target_code: clean,
            component_type: "extension".to_string(),
            is_extension: true,
        }
    } else {
        ExtensionResolution {
            library_name: clean.clone(),
            ext_type: String::new(),
            target_code: clean,
            component_type: ctype,
            is_extension: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowsedComponent {
    pub name: String,
    pub comp_type: String,
    pub package: String,
    pub module: String,
    pub description: String,
    pub version_id: String,
    pub is_checked_out: String,
    pub is_checked_out_parallel: String,
    pub is_expired: String,
}

/// Browses server components using `StudioComponent.GetBrowseList` BDE in `BROWSELIST` mode
/// with Controlling Attributes, selection fields, and filter expression.
pub async fn browse_components(
    client: &HttpClient,
    package: &str,
    comp_type: &str,
    name_filter: &str,
    connection_point: &str,
    context_xml: Option<&str>,
) -> Result<Vec<BrowsedComponent>, JcaError> {
    let ctype = if comp_type.is_empty() { "table" } else { comp_type }.to_lowercase();
    let bde_name = get_bde_type_info(&ctype).map(|i| i.bde).unwrap_or("DR_Table");

    let mut ctrl_attrs = HashMap::new();
    ctrl_attrs.insert("GetBrowseList;package;in;false".to_string(), package.to_string());
    ctrl_attrs.insert("GetBrowseList;type;in;false".to_string(), ctype.clone());
    ctrl_attrs.insert("GetBrowseList;includeExpired;in;false".to_string(), "no".to_string());
    ctrl_attrs.insert("GetBrowseList;includeProjectLock;in;false".to_string(), "yes".to_string());

    let mut selection = BdeSelection::new();
    selection.add(&format!("{bde_name}.name"));
    selection.add(&format!("{bde_name}.description"));
    selection.add(&format!("{bde_name}.additionalInfo"));
    selection.add(&format!("{bde_name}.type"));
    selection.add(&format!("{bde_name}.versionID"));
    selection.add(&format!("{bde_name}.Version.isExpired"));
    selection.add(&format!("{bde_name}.Version.isCheckedOut"));
    selection.add(&format!("{bde_name}.Version.isCheckedOutParallel"));

    let sql_filter = name_filter.replace('*', "%");
    let filter = if !sql_filter.is_empty() {
        Some(BdeFilter::from_raw(&format!("{bde_name}.name LIKE '{sql_filter}'")))
    } else {
        None
    };

    let cp = if connection_point.is_empty() { "ProjectServer" } else { connection_point };
    let mgr = JcaBdeManager::new(client, cp);

    let params = BdeParams {
        bde_name: "StudioComponent".to_string(),
        method_name: "GetBrowseList".to_string(),
        mode: Some(BdeExecutionMode::BrowseList),
        request_xml: None,
        selection: Some(selection),
        filter,
        context_xml: context_xml.map(|s| s.to_string()),
        controlling_attributes: ctrl_attrs,
        ..Default::default()
    };

    let resp_xml = match mgr.execute(&params).await {
        Ok(res) => res,
        Err(_) => {
            // Fallback XML request
            let mut req_parts = String::from("<StudioComponent><GetBrowseListRequest>");
            if !package.is_empty() {
                req_parts.push_str(&format!("<package>{package}</package>"));
            }
            if !comp_type.is_empty() {
                req_parts.push_str(&format!("<type>{comp_type}</type>"));
            }
            if !sql_filter.is_empty() {
                req_parts.push_str(&format!("<filter>{sql_filter}</filter>"));
            }
            req_parts.push_str("</GetBrowseListRequest></StudioComponent>");

            let fb_params = BdeParams {
                bde_name: "StudioComponent".to_string(),
                method_name: "GetBrowseList".to_string(),
                mode: Some(BdeExecutionMode::Bde),
                request_xml: Some(req_parts),
                context_xml: context_xml.map(|s| s.to_string()),
                ..Default::default()
            };
            mgr.execute(&fb_params).await?
        }
    };

    let tree = parse_xml_to_tree(&resp_xml).map_err(JcaError::Protocol)?;
    let mut components = Vec::new();

    let candidates = if let Some(da) = tree.find_first("DataArea") {
        da.children.iter().collect::<Vec<_>>()
    } else {
        let comps = tree.find_all("Component");
        if !comps.is_empty() {
            comps
        } else {
            tree.children.iter().filter(|c| c.tag != "ControlArea" && c.tag != "Header").collect::<Vec<_>>()
        }
    };

    for elem in candidates {
        let name = elem.child_text("name")
            .or_else(|| elem.child_text("Name"))
            .or_else(|| elem.attr("name"))
            .unwrap_or_default()
            .to_string();
        let item_type = elem.child_text("type")
            .or_else(|| elem.child_text("Type"))
            .or_else(|| elem.attr("type"))
            .unwrap_or(&ctype)
            .to_string();
        let pkg = elem.child_text("package")
            .or_else(|| elem.child_text("Package"))
            .or_else(|| elem.attr("package"))
            .unwrap_or_else(|| if name.len() >= 2 { &name[..2] } else { "" })
            .to_string();
        let mod_code = elem.child_text("module")
            .or_else(|| elem.child_text("Module"))
            .or_else(|| elem.attr("module"))
            .unwrap_or_else(|| if name.len() >= 5 { &name[2..5] } else { "" })
            .to_string();
        let desc = elem.child_text("description")
            .or_else(|| elem.child_text("Description"))
            .or_else(|| elem.attr("description"))
            .unwrap_or_default()
            .to_string();
        let ver_id = elem.child_text("versionID")
            .or_else(|| elem.attr("versionID"))
            .unwrap_or_default()
            .to_string();
        let is_co = elem.find_text("isCheckedOut")
            .or_else(|| elem.attr("isCheckedOut"))
            .unwrap_or("no")
            .to_string();
        let is_co_parallel = elem.find_text("isCheckedOutParallel")
            .or_else(|| elem.attr("isCheckedOutParallel"))
            .unwrap_or("no")
            .to_string();
        let is_exp = elem.find_text("isExpired")
            .or_else(|| elem.attr("isExpired"))
            .unwrap_or("no")
            .to_string();

        if !name.is_empty() {
            components.push(BrowsedComponent {
                name,
                comp_type: item_type,
                package: pkg,
                module: mod_code,
                description: desc,
                version_id: ver_id,
                is_checked_out: is_co,
                is_checked_out_parallel: is_co_parallel,
                is_expired: is_exp,
            });
        }
    }

    Ok(components)
}

fn is_usable_component_response(resp: &str) -> bool {
    let trimmed = resp.trim();
    if trimmed.is_empty() || crate::xml_tree::extract_xml_fault(trimmed).is_some() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("<dr_") || lower.contains("<procedure")
}

/// Fetches component source XML using Build 0640 `CmGet` (`{bde_name}.Get`) for TDE components
/// and `StudioComponent.GetActivitySource` / `GetProjectSource` for Extensions (with fallback).
pub async fn fetch_component_xml(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    connection_point: &str,
    context_xml: Option<&str>,
    base_vrc: Option<&str>,
) -> Result<String, JcaError> {
    let ctype_lower = comp_type.to_lowercase();
    let info = get_bde_type_info(&ctype_lower)
        .ok_or_else(|| JcaError::Protocol(format!("Unsupported component type '{comp_type}'")))?;

    let bde_name = info.bde;
    let eff_vrc = base_vrc.map(str::trim).filter(|s| !s.is_empty());
    let cp = if connection_point.is_empty() { "ProjectServer" } else { connection_point };
    let mgr = JcaBdeManager::new(client, cp);

    let is_extension = ctype_lower == "extension" || comp_name.to_lowercase().starts_with("txes");
    let source_method = if context_xml.is_some() { "GetActivitySource" } else { "GetProjectSource" };
    let eff_type = if is_extension { "library" } else { ctype_lower.as_str() };
    let escaped_name = ln_jca::escape_xml(comp_name);
    let ver_line = eff_vrc
        .map(|v| format!("\n  <versionID>{}</versionID>", ln_jca::escape_xml(v)))
        .unwrap_or_default();

    let studio_source_req = format!(
        "<StudioComponent>\n\
        \x20 <type>{}</type>\n\
        \x20 <name>{escaped_name}</name>{ver_line}\n\
        </StudioComponent>",
        ln_jca::escape_xml(eff_type)
    );
    let studio_source_params = BdeParams {
        bde_name: "StudioComponent".to_string(),
        method_name: source_method.to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(studio_source_req),
        context_xml: context_xml.map(|s| s.to_string()),
        ..Default::default()
    };

    // Build 0640 BaanSCMConnector.get -> CmGet.java wire contract:
    // Primary on 10.8 (supportsStudioComponentGet): StudioComponent.Get; fallback: {bde_name}.Get
    let cm_get_type = if is_extension { "library" } else { ctype_lower.as_str() };
    let optional_content = if cm_get_type == "additional" { "yes" } else { "no" };
    let studio_get_req = format!(
        "<StudioComponent>\n\
        \x20 <name>{escaped_name}</name>\n\
        \x20 <type>{}</type>{ver_line}\n\
        \x20 <optionalContent>{optional_content}</optionalContent>\n\
        </StudioComponent>",
        ln_jca::escape_xml(cm_get_type)
    );
    let studio_get_params = BdeParams {
        bde_name: "StudioComponent".to_string(),
        method_name: "Get".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(studio_get_req),
        context_xml: context_xml.map(|s| s.to_string()),
        ..Default::default()
    };

    let cm_req = format!(
        "<{bde_name}>\n\
        \x20 <name>{escaped_name}</name>\n\
        \x20 <type>{}</type>{ver_line}\n\
        \x20 <optionalContent>{optional_content}</optionalContent>\n\
        </{bde_name}>",
        ln_jca::escape_xml(cm_get_type)
    );
    let cm_params = BdeParams {
        bde_name: bde_name.to_string(),
        method_name: "Get".to_string(),
        mode: Some(BdeExecutionMode::Bde),
        request_xml: Some(cm_req),
        context_xml: context_xml.map(|s| s.to_string()),
        ..Default::default()
    };

    if is_extension {
        if let Ok(resp) = mgr.execute(&studio_source_params).await {
            if is_usable_component_response(&resp) {
                return Ok(resp);
            }
        }
        return mgr.execute(&cm_params).await;
    }

    let studio_get_res = mgr.execute(&studio_get_params).await;
    if let Ok(resp) = &studio_get_res {
        if is_usable_component_response(resp) {
            return Ok(resp.clone());
        }
    }

    let cm_res = mgr.execute(&cm_params).await;
    if let Ok(resp) = &cm_res {
        if is_usable_component_response(resp) {
            return Ok(resp.clone());
        }
    }

    if let Ok(resp) = mgr.execute(&studio_source_params).await {
        if is_usable_component_response(&resp) {
            return Ok(resp);
        }
    }

    studio_get_res.or(cm_res)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdField {
    pub name: String,
    pub domain: String,
    pub datatype: String,
    pub max_length: String,
    pub mandatory: bool,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdEnum {
    pub position: String,
    pub description: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdTableEntry {
    pub name: String,
    pub description: String,
    pub fields: HashMap<String, DdField>,
    pub indices: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdDomainEntry {
    pub name: String,
    pub description: String,
    pub datatype: String,
    pub facets: HashMap<String, String>,
    pub enums: HashMap<String, DdEnum>,
    pub enum_values: Vec<String>,
}

pub enum ParsedDdResult {
    Table(DdTableEntry, HashMap<String, serde_json::Value>),
    Domain(DdDomainEntry),
}

/// Parses `.tbl` (`<DR_Table>`) or `.dmn` (`<DR_Domain>`) XML document into a structured Data Dictionary cache entry.
pub fn parse_dd_xml_to_entry(xml_content: &str, hint_name: &str) -> Option<ParsedDdResult> {
    let tree = parse_xml_to_tree(xml_content).ok()?;
    let root_tag = tree.tag.to_lowercase();

    if root_tag == "dr_table" {
        let tbl_name = tree.attr("name")
            .or_else(|| tree.child_text("name"))
            .unwrap_or(hint_name)
            .trim()
            .to_lowercase();

        if tbl_name.is_empty() {
            return None;
        }

        let desc = tree.child_text("description").or_else(|| tree.attr("description")).unwrap_or_default().to_string();
        let mut fields = HashMap::new();
        let mut inferred_domains = HashMap::new();

        // 1. Real Ecore <Column> elements
        for col in tree.find_all("Column") {
            let c_name = col.attr("name").or_else(|| col.child_text("name")).unwrap_or_default().trim().to_lowercase();
            if c_name.is_empty() {
                continue;
            }
            let mut dmn_name = String::new();
            let mut native_dt = String::new();
            let mut max_len = String::new();

            if let Some(dt) = col.find_first("datatype") {
                dmn_name = dt.child_text("name").or_else(|| dt.attr("name")).unwrap_or_default().trim().to_string();
                native_dt = dt.child_text("nativeDatatype").or_else(|| dt.attr("nativeDatatype")).unwrap_or_default().trim().to_string();
                for facet in dt.find_all("Facet") {
                    if facet.child_text("type").unwrap_or_default() == "maxLength" {
                        max_len = facet.child_text("value").unwrap_or_default().trim().to_string();
                    }
                }
            }
            if dmn_name.is_empty() {
                dmn_name = col.attr("domain").or_else(|| col.child_text("domain")).unwrap_or_default().trim().to_string();
            }
            let c_desc = col.child_text("description").or_else(|| col.attr("description")).unwrap_or_default().trim().to_string();
            let c_lbl = col.child_text("descriptionReference")
                .or_else(|| col.child_text("fieldLabel"))
                .or_else(|| col.attr("label"))
                .or_else(|| col.child_text("label"))
                .unwrap_or_default()
                .trim()
                .to_string();
            let is_mand = col.child_text("isMandatory")
                .or_else(|| col.attr("mandatory"))
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false);

            fields.insert(c_name.clone(), DdField {
                name: c_name,
                domain: dmn_name.clone(),
                datatype: native_dt.clone(),
                max_length: max_len,
                mandatory: is_mand,
                label: c_lbl,
                description: c_desc,
            });

            if !dmn_name.is_empty() {
                inferred_domains.insert(
                    dmn_name.to_lowercase(),
                    serde_json::json!({
                        "name": dmn_name.to_lowercase(),
                        "datatype": native_dt,
                        "inferred_from_table": tbl_name,
                    }),
                );
            }
        }

        // 2. Legacy/mock <Field> elements
        for fld in tree.find_all("Field") {
            let f_name = fld.attr("name").or_else(|| fld.child_text("name")).unwrap_or_default().trim().to_lowercase();
            if f_name.is_empty() || fields.contains_key(&f_name) {
                continue;
            }
            let dmn_name = fld.attr("domain").or_else(|| fld.child_text("domain")).unwrap_or_default().trim().to_string();
            let native_dt = fld.attr("type").or_else(|| fld.child_text("type")).unwrap_or_default().trim().to_string();
            let c_lbl = fld.attr("label").or_else(|| fld.child_text("label")).unwrap_or_default().trim().to_string();
            let is_mand = fld.attr("mandatory").map(|v| v.eq_ignore_ascii_case("true")).unwrap_or(false);
            let c_desc = fld.attr("description").or_else(|| fld.child_text("description")).unwrap_or_default().trim().to_string();

            fields.insert(f_name.clone(), DdField {
                name: f_name,
                domain: dmn_name.clone(),
                datatype: native_dt.clone(),
                max_length: String::new(),
                mandatory: is_mand,
                label: c_lbl,
                description: c_desc,
            });

            if !dmn_name.is_empty() {
                inferred_domains.insert(
                    dmn_name.to_lowercase(),
                    serde_json::json!({
                        "name": dmn_name.to_lowercase(),
                        "datatype": native_dt,
                        "inferred_from_table": tbl_name,
                    }),
                );
            }
        }

        let mut indices = HashMap::new();
        for (idx_pos, idx) in tree.find_all("Index").iter().enumerate() {
            let idx_name = idx.attr("name")
                .or_else(|| idx.attr("number"))
                .or_else(|| idx.child_text("name"))
                .unwrap_or(&format!("{}", idx_pos + 1))
                .trim()
                .to_string();

            let mut cols = Vec::new();
            for ic in idx.find_all("IndexColumn") {
                let col_ref = ic.child_text("column")
                    .or_else(|| ic.child_text("name"))
                    .or_else(|| ic.attr("column"))
                    .or_else(|| ic.attr("name"))
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                if !col_ref.is_empty() && !cols.contains(&col_ref) {
                    cols.push(col_ref);
                }
            }
            for mf in idx.find_all("Field") {
                let col_ref = mf.attr("name").or_else(|| mf.child_text("name")).unwrap_or_default().trim().to_lowercase();
                if !col_ref.is_empty() && !cols.contains(&col_ref) {
                    cols.push(col_ref);
                }
            }
            indices.insert(idx_name, cols);
        }

        Some(ParsedDdResult::Table(
            DdTableEntry {
                name: tbl_name,
                description: desc,
                fields,
                indices,
            },
            inferred_domains,
        ))
    } else if root_tag == "dr_domain" {
        let dmn_name = tree.attr("name")
            .or_else(|| tree.child_text("name"))
            .unwrap_or(hint_name)
            .trim()
            .to_lowercase();

        if dmn_name.is_empty() {
            return None;
        }

        let desc = tree.child_text("description").or_else(|| tree.attr("description")).unwrap_or_default().to_string();
        let mut native_dt = String::new();
        let mut facets = HashMap::new();

        if let Some(dt) = tree.find_first("datatype") {
            native_dt = dt.child_text("nativeDatatype").or_else(|| dt.attr("nativeDatatype")).unwrap_or_default().trim().to_string();
            for facet in dt.find_all("Facet") {
                let ftype = facet.child_text("type").unwrap_or_default().trim().to_string();
                let fval = facet.child_text("value").unwrap_or_default().trim().to_string();
                if !ftype.is_empty() {
                    facets.insert(ftype, fval);
                }
            }
        }
        if native_dt.is_empty() {
            native_dt = tree.child_text("nativeDatatype")
                .or_else(|| tree.attr("nativeDatatype"))
                .or_else(|| tree.attr("type"))
                .or_else(|| tree.child_text("type"))
                .unwrap_or_default()
                .trim()
                .to_string();
        }

        let mut enums = HashMap::new();
        for en in tree.find_all("Enumeration") {
            let e_name = en.attr("name")
                .or_else(|| en.child_text("name"))
                .or_else(|| en.child_text("constant"))
                .or_else(|| en.attr("constant"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if !e_name.is_empty() {
                enums.insert(e_name, DdEnum {
                    position: en.child_text("position").or_else(|| en.attr("position")).unwrap_or_default().trim().to_string(),
                    description: en.child_text("description").or_else(|| en.attr("description")).unwrap_or_default().trim().to_string(),
                    label: en.child_text("descriptionReference").unwrap_or_default().trim().to_string(),
                });
            }
        }
        for ev in tree.find_all("EnumValue") {
            let e_name = ev.attr("name").or_else(|| ev.attr("const")).or_else(|| ev.child_text("name")).unwrap_or_default().trim().to_string();
            if !e_name.is_empty() && !enums.contains_key(&e_name) {
                enums.insert(e_name, DdEnum {
                    position: ev.attr("value").unwrap_or_default().trim().to_string(),
                    description: ev.attr("description").unwrap_or_default().trim().to_string(),
                    label: String::new(),
                });
            }
        }

        let enum_values = enums.keys().cloned().collect();

        Some(ParsedDdResult::Domain(DdDomainEntry {
            name: dmn_name,
            description: desc,
            datatype: native_dt,
            facets,
            enums,
            enum_values,
        }))
    } else {
        None
    }
}

fn load_dd_cache_json(dd_cache_path: &Path) -> serde_json::Value {
    let mut cache: serde_json::Value = if dd_cache_path.exists() {
        std::fs::read_to_string(dd_cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::json!({ "version": "1.0", "tables": {}, "domains": {} }))
    } else {
        serde_json::json!({ "version": "1.0", "tables": {}, "domains": {} })
    };

    if !cache.is_object() {
        cache = serde_json::json!({ "version": "1.0", "tables": {}, "domains": {} });
    }
    let obj = cache.as_object_mut().unwrap();
    let tables_obj = obj.entry("tables").or_insert_with(|| serde_json::json!({}));
    if !tables_obj.is_object() {
        *tables_obj = serde_json::json!({});
    }
    let domains_obj = obj.entry("domains").or_insert_with(|| serde_json::json!({}));
    if !domains_obj.is_object() {
        *domains_obj = serde_json::json!({});
    }
    cache
}

fn apply_dd_entry_to_json(
    cache: &mut serde_json::Value,
    xml_content: &str,
    hint_name: &str,
) -> Option<String> {
    let parsed = parse_dd_xml_to_entry(xml_content, hint_name)?;
    let indexed_name = match parsed {
        ParsedDdResult::Table(tbl, inferred) => {
            let name = tbl.name.clone();
            let tbl_json = serde_json::to_value(&tbl).unwrap_or_default();
            cache["tables"][&name] = tbl_json;
            for (d_name, d_val) in inferred {
                if cache["domains"].get(&d_name).is_none() {
                    cache["domains"][&d_name] = d_val;
                }
            }
            name
        }
        ParsedDdResult::Domain(dmn) => {
            let name = dmn.name.clone();
            let dmn_json = serde_json::to_value(&dmn).unwrap_or_default();
            cache["domains"][&name] = dmn_json;
            name
        }
    };
    Some(indexed_name)
}

fn save_dd_cache_json(
    dd_cache_path: &Path,
    cache: &mut serde_json::Value,
    application_release: Option<&str>,
) {
    cache["updated_at"] = serde_json::json!(ln_model::current_iso_timestamp());
    if let Some(rel) = application_release.map(str::trim).filter(|s| !s.is_empty()) {
        cache["application_release"] = serde_json::json!(rel);
    }
    if let Some(parent) = dd_cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(formatted) = serde_json::to_string_pretty(cache) {
        let _ = std::fs::write(dd_cache_path, formatted);
    }
}

/// Parses `.tbl` or `.dmn` XML content and atomically updates `.ln_dd_cache.json`.
pub fn update_dd_cache_from_xml(
    xml_content: &str,
    dd_cache_path: &Path,
    hint_name: &str,
) -> Option<String> {
    let mut cache = load_dd_cache_json(dd_cache_path);
    let indexed_name = apply_dd_entry_to_json(&mut cache, xml_content, hint_name)?;
    save_dd_cache_json(dd_cache_path, &mut cache, None);
    Some(indexed_name)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InspectOptions {
    pub with_cdf: bool,
    pub with_ext: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedIndex {
    pub name: String,
    pub columns: Vec<String>,
    pub is_primary_key: bool,
    pub is_unique: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedTableRelationship {
    pub name: String,
    pub to_table: String,
    pub delete_rule: String,
    pub update_rule: String,
    pub multiplicity: String,
    pub company_field: String,
    pub column_mappings: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedLabelVariant {
    pub context: String,
    pub language: String,
    pub height: String,
    pub length: String,
    pub keyword: String,
    pub description: String,
    pub is_active: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedFormGroup {
    pub group_id: String,
    pub group_header: String,
    pub parent_group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedFormField {
    pub name: String,
    pub label: String,
    pub group_id: String,
    pub sequence: String,
    pub mandatory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedFormCommand {
    pub name: String,
    pub description: String,
    pub label: String,
    pub command_type: String,
    pub activation_type: String,
    pub activation_name: String,
    pub show_as_button: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedSession {
    pub window_type: String,
    pub sub_type: String,
    pub main_table: String,
    pub form_groups: Vec<InspectedFormGroup>,
    pub form_fields: Vec<InspectedFormField>,
    pub form_commands: Vec<InspectedFormCommand>,
    pub standard_commands: Vec<String>,
    pub reports: Vec<String>,
    pub satellites: Vec<String>,
    pub synchronized_children: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedReportInputField {
    pub name: String,
    pub domain: String,
    pub sort_sequence: String,
    pub sort_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedReportLayout {
    pub layout_type: String,
    pub sequence: String,
    pub rows: String,
    pub columns: String,
    pub input_field: String,
    pub output_expression: String,
    pub output_fields: Vec<String>,
    pub specials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedReport {
    pub table: String,
    pub paper_width: String,
    pub paper_height: String,
    pub ssrs_present: bool,
    pub input_fields: Vec<InspectedReportInputField>,
    pub layouts: Vec<InspectedReportLayout>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedMenuChoice {
    pub position: String,
    pub choice_type: String,
    pub target: String,
    pub description: String,
    pub filter_library: String,
    pub filter_function: String,
    pub is_active: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedTranslation {
    pub language: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedMessage {
    pub severity: String,
    pub has_help: bool,
    pub translations: Vec<InspectedTranslation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedQuestion {
    pub severity: String,
    pub domain: String,
    pub default_answer: String,
    pub has_help: bool,
    pub translations: Vec<InspectedTranslation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedModule {
    pub source_type: String,
    pub expression_language: String,
    pub keyword: String,
    pub additional_constraints: String,
    pub module_relationships: Vec<String>,
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedAdditionalFile {
    pub is_editable: bool,
    pub include_content: bool,
    pub keyword1: String,
    pub keyword2: String,
    pub keyword3: String,
    pub encoded_chunks: usize,
    pub decoded_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InspectedBusinessObject {
    pub business_object: String,
    pub type_of_business_object: String,
    pub schema_version: String,
    pub maintained_in_studio: bool,
    pub documentation: String,
    pub additional_properties: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentInspection {
    pub name: String,
    pub comp_type: String,
    pub package: String,
    pub module: String,
    pub description: String,
    #[serde(default)]
    pub version_id: String,
    #[serde(default)]
    pub application: String,
    #[serde(default)]
    pub description_reference: String,
    pub fields: Vec<serde_json::Value>,
    pub indices: HashMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub index_details: Vec<InspectedIndex>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub table_relationships: Vec<InspectedTableRelationship>,
    pub datatype: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub facets: HashMap<String, String>,
    pub enums: HashMap<String, DdEnum>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub label_variants: Vec<InspectedLabelVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_meta: Option<InspectedSession>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_meta: Option<InspectedReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu_choices: Vec<InspectedMenuChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_meta: Option<InspectedMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_meta: Option<InspectedQuestion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module_meta: Option<InspectedModule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_meta: Option<InspectedAdditionalFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_object_meta: Option<InspectedBusinessObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cdf_fields: Vec<crate::introspection::CdfField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ext_form_fields: Vec<crate::introspection::ExtFormField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ext_custom_form_commands: Vec<crate::introspection::ExtCustomFormCommand>,
    pub script: String,
    pub raw_xml: String,
}

fn parse_bool_flag(raw: Option<&str>, default: bool) -> bool {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("true" | "yes" | "1") => true,
        Some("false" | "no" | "0") => false,
        _ => default,
    }
}

fn parse_table_relations_and_indices(
    tree: &crate::xml_tree::SimpleXmlNode,
) -> (Vec<InspectedIndex>, Vec<InspectedTableRelationship>) {
    let mut index_details = Vec::new();
    for (idx_pos, idx) in tree.find_all("Index").iter().enumerate() {
        let name = idx
            .attr("name")
            .or_else(|| idx.child_text("name"))
            .unwrap_or(&format!("{}", idx_pos + 1))
            .trim()
            .to_string();
        let mut columns = Vec::new();
        for ic in idx.find_all("IndexColumn") {
            if let Some(c) = ic.child_text("column").or_else(|| ic.child_text("name")) {
                let t = c.trim().to_lowercase();
                if !t.is_empty() && !columns.contains(&t) {
                    columns.push(t);
                }
            }
        }
        for mf in idx.find_all("Field") {
            if let Some(c) = mf.attr("name").or_else(|| mf.child_text("name")) {
                let t = c.trim().to_lowercase();
                if !t.is_empty() && !columns.contains(&t) {
                    columns.push(t);
                }
            }
        }
        index_details.push(InspectedIndex {
            name,
            columns,
            is_primary_key: parse_bool_flag(idx.child_text("isPrimaryKey").or_else(|| idx.attr("isPrimaryKey")), false),
            is_unique: parse_bool_flag(idx.child_text("isUnique").or_else(|| idx.attr("isUnique")), false),
            is_active: parse_bool_flag(idx.child_text("isActive").or_else(|| idx.attr("isActive")), true),
        });
    }

    let mut rels = Vec::new();
    for tr in tree.find_all("TableRelationship") {
        let to_table = tr.child_text("toTable").unwrap_or_default().trim().to_string();
        let name = tr
            .child_text("name")
            .or_else(|| tr.attr("name"))
            .unwrap_or(&to_table)
            .trim()
            .to_string();
        let mut cols = Vec::new();
        for trc in tr.find_all("TableRelationshipColumn") {
            let from_c = trc.child_text("from").unwrap_or_default().trim().to_string();
            let to_c = trc.child_text("to").unwrap_or_default().trim().to_string();
            if !from_c.is_empty() || !to_c.is_empty() {
                cols.push((from_c, to_c));
            }
        }
        rels.push(InspectedTableRelationship {
            name,
            to_table,
            delete_rule: tr.child_text("deleteRule").unwrap_or_default().trim().to_string(),
            update_rule: tr.child_text("updateRule").unwrap_or_default().trim().to_string(),
            multiplicity: tr.child_text("multiplicity").unwrap_or_default().trim().to_string(),
            company_field: tr.child_text("companyField").unwrap_or_default().trim().to_string(),
            column_mappings: cols,
        });
    }
    (index_details, rels)
}

fn parse_session_inspection(tree: &crate::xml_tree::SimpleXmlNode) -> InspectedSession {
    let form_groups = tree
        .find_all("FormGroup")
        .into_iter()
        .map(|g| InspectedFormGroup {
            group_id: g
                .child_text("groupID")
                .or_else(|| g.child_text("groupNumber"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            group_header: g.child_text("groupHeader").unwrap_or_default().trim().to_string(),
            parent_group: g.child_text("parentGroup").unwrap_or_default().trim().to_string(),
        })
        .collect();

    let form_fields = tree
        .find_all("FormField")
        .into_iter()
        .map(|f| InspectedFormField {
            name: f
                .child_text("fieldName")
                .or_else(|| f.child_text("name"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            label: f
                .child_text("fieldLabel")
                .or_else(|| f.child_text("descriptionReference"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            group_id: f
                .child_text("groupID")
                .or_else(|| f.child_text("groupNumber"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            sequence: f.child_text("sequence").unwrap_or_default().trim().to_string(),
            mandatory: parse_bool_flag(f.child_text("mandatory"), false),
        })
        .collect();

    let form_commands = tree
        .find_all("FormCommand")
        .into_iter()
        .map(|c| InspectedFormCommand {
            name: c.child_text("name").unwrap_or_default().trim().to_string(),
            description: c.child_text("description").unwrap_or_default().trim().to_string(),
            label: c
                .child_text("descriptionReference")
                .or_else(|| c.attr("descriptionReference"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            command_type: c.child_text("type").unwrap_or_default().trim().to_string(),
            activation_type: c.child_text("activationType").unwrap_or_default().trim().to_string(),
            activation_name: c.child_text("activationName").unwrap_or_default().trim().to_string(),
            show_as_button: c.child_text("showAsButton").unwrap_or_default().trim().to_string(),
        })
        .collect();

    let standard_commands = tree
        .find_all("StandardCommand")
        .into_iter()
        .filter_map(|s| s.child_text("name").or_else(|| s.attr("name")).map(|v| v.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();

    let reports = tree
        .find_all("ControllerReportRelationship")
        .into_iter()
        .filter_map(|r| {
            r.child_text("report")
                .or_else(|| r.child_text("toReport"))
                .or_else(|| r.child_text("name"))
                .map(|v| v.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .collect();

    let satellites = tree
        .find_all("ControllerSatelliteRelationship")
        .into_iter()
        .filter_map(|s| {
            s.child_text("toSession")
                .or_else(|| s.child_text("name"))
                .map(|v| v.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .collect();

    let synchronized_children = tree
        .find_all("ControllerSynchronizedChildRelationship")
        .into_iter()
        .filter_map(|s| {
            s.child_text("toSession")
                .or_else(|| s.child_text("session"))
                .or_else(|| s.child_text("name"))
                .map(|v| v.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .collect();

    InspectedSession {
        window_type: tree.find_text("windowType").unwrap_or_default().trim().to_string(),
        sub_type: tree.find_text("subType").unwrap_or_default().trim().to_string(),
        main_table: tree.find_text("toTable").unwrap_or_default().trim().to_string(),
        form_groups,
        form_fields,
        form_commands,
        standard_commands,
        reports,
        satellites,
        synchronized_children,
    }
}

fn parse_report_inspection(tree: &crate::xml_tree::SimpleXmlNode) -> InspectedReport {
    let paper_width = tree
        .find_first("Paper")
        .and_then(|p| p.child_text("width"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let paper_height = tree
        .find_first("Paper")
        .and_then(|p| p.child_text("height"))
        .unwrap_or_default()
        .trim()
        .to_string();

    let input_fields = tree
        .find_all("InputField")
        .into_iter()
        .map(|f| InspectedReportInputField {
            name: f
                .child_text("fieldname")
                .or_else(|| f.child_text("name"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            domain: f.child_text("domain").unwrap_or_default().trim().to_string(),
            sort_sequence: f.child_text("sortSequence").unwrap_or_default().trim().to_string(),
            sort_mode: f.child_text("sortMode").unwrap_or_default().trim().to_string(),
        })
        .collect();

    let layouts = tree
        .find_all("Layout")
        .into_iter()
        .map(|l| {
            let output_fields = l
                .find_all("ReportOutputField")
                .into_iter()
                .filter_map(|of| of.child_text("printExpression").map(|v| v.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            let specials = l
                .find_all("ReportSpecial")
                .into_iter()
                .filter_map(|sp| sp.child_text("label").map(|v| v.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            InspectedReportLayout {
                layout_type: l.child_text("layoutType").unwrap_or_default().trim().to_string(),
                sequence: l.child_text("sequence").unwrap_or_default().trim().to_string(),
                rows: l.child_text("rows").unwrap_or_default().trim().to_string(),
                columns: l.child_text("columns").unwrap_or_default().trim().to_string(),
                input_field: l.child_text("inputField").unwrap_or_default().trim().to_string(),
                output_expression: l.child_text("outputExpression").unwrap_or_default().trim().to_string(),
                output_fields,
                specials,
            }
        })
        .collect();

    InspectedReport {
        table: tree
            .child_text("table")
            .or_else(|| tree.attr("table"))
            .unwrap_or_default()
            .trim()
            .to_string(),
        paper_width,
        paper_height,
        ssrs_present: parse_bool_flag(tree.child_text("SSRSDesignPresent"), false),
        input_fields,
        layouts,
    }
}

fn decode_base64_preview(b64: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut lut = [255u8; 256];
    for (i, &c) in TABLE.iter().enumerate() {
        lut[c as usize] = i as u8;
    }
    let clean: Vec<u8> = b64.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut bytes = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            break;
        }
        let a = lut[chunk[0] as usize];
        let b = lut[chunk[1] as usize];
        if a == 255 || b == 255 {
            break;
        }
        bytes.push((a << 2) | (b >> 4));
        if chunk.len() > 2 && chunk[2] != b'=' {
            let c = lut[chunk[2] as usize];
            if c == 255 {
                break;
            }
            bytes.push((b << 4) | (c >> 2));
            if chunk.len() > 3 && chunk[3] != b'=' {
                let d = lut[chunk[3] as usize];
                if d == 255 {
                    break;
                }
                bytes.push((c << 6) | d);
            }
        }
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    text.chars().take(256).collect()
}

/// Inspects component schema and embedded script in-memory across all 12 component types
/// without modifying the local Activity directory or `.ln_dd_cache.json` unless `dd_cache_path` is provided.
#[allow(clippy::too_many_arguments)]
pub async fn inspect_component_with_options(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    connection_point: &str,
    dd_cache_path: Option<&Path>,
    context_xml: Option<&str>,
    base_vrc: Option<&str>,
    opts: InspectOptions,
) -> Result<ComponentInspection, JcaError> {
    let ext_info = resolve_extension_component_name(comp_name, comp_type);
    let eff_name = if ext_info.is_extension { &ext_info.library_name } else { comp_name };
    let eff_type = if ext_info.is_extension { "library" } else { comp_type };
    let ctype_lower = comp_type.trim().to_ascii_lowercase();

    let (pkg, mod_code, _) = ln_model::path_resolver::split_component_name(eff_name);

    let resp_xml = fetch_component_xml(
        client,
        eff_type,
        eff_name,
        connection_point,
        context_xml,
        base_vrc,
    ).await?;

    if let Some(dd_path) = dd_cache_path {
        if ctype_lower == "table" || ctype_lower == "domain" {
            update_dd_cache_from_xml(&resp_xml, dd_path, comp_name);
        }
    }

    let parsed_dd = parse_dd_xml_to_entry(&resp_xml, comp_name);
    let mut fields_list = Vec::new();
    let mut indices_map = HashMap::new();
    let mut datatype = String::new();
    let mut facets = HashMap::new();
    let mut enums_map = HashMap::new();

    if let Some(ParsedDdResult::Table(tbl, _)) = &parsed_dd {
        for (f_name, f_meta) in &tbl.fields {
            fields_list.push(serde_json::json!({
                "name": f_name,
                "domain": f_meta.domain,
                "label": f_meta.label,
                "datatype": f_meta.datatype,
                "max_length": f_meta.max_length,
                "mandatory": f_meta.mandatory,
                "description": f_meta.description,
            }));
        }
        indices_map = tbl.indices.clone();
    } else if let Some(ParsedDdResult::Domain(dmn)) = &parsed_dd {
        datatype = dmn.datatype.clone();
        facets = dmn.facets.clone();
        enums_map = dmn.enums.clone();
    }

    let script = ln_model::dom_surgery::extract_script(&resp_xml).unwrap_or_default();

    let tree = parse_xml_to_tree(&resp_xml).ok();
    let desc = tree.as_ref()
        .and_then(|t| t.child_text("description").or_else(|| t.find_text("description")))
        .unwrap_or_default()
        .to_string();
    let version_id = tree.as_ref()
        .and_then(|t| t.child_text("versionID").or_else(|| t.attr("versionID")))
        .unwrap_or_default()
        .trim()
        .to_string();
    let application = tree.as_ref()
        .and_then(|t| t.child_text("application").or_else(|| t.attr("application")))
        .unwrap_or_default()
        .trim()
        .to_string();
    let description_reference = tree.as_ref()
        .and_then(|t| t.child_text("descriptionReference").or_else(|| t.attr("descriptionReference")))
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut index_details = Vec::new();
    let mut table_relationships = Vec::new();
    let mut label_variants = Vec::new();
    let mut session_meta = None;
    let mut report_meta = None;
    let mut menu_choices = Vec::new();
    let mut message_meta = None;
    let mut question_meta = None;
    let mut module_meta = None;
    let mut additional_meta = None;
    let mut business_object_meta = None;

    if let Some(ref t) = tree {
        let root_tag = t.tag.to_ascii_lowercase();
        if ctype_lower == "table" || root_tag == "dr_table" {
            let (idxs, rels) = parse_table_relations_and_indices(t);
            index_details = idxs;
            table_relationships = rels;
        } else if ctype_lower == "label" || root_tag == "dr_label" {
            for lv in t.find_all("LabelVariant") {
                label_variants.push(InspectedLabelVariant {
                    context: lv.child_text("context").unwrap_or_default().trim().to_string(),
                    language: lv.child_text("language").unwrap_or_default().trim().to_string(),
                    height: lv.child_text("height").unwrap_or_default().trim().to_string(),
                    length: lv.child_text("length").unwrap_or_default().trim().to_string(),
                    keyword: lv.child_text("keyword").unwrap_or_default().trim().to_string(),
                    description: lv.child_text("description").unwrap_or_default().trim().to_string(),
                    is_active: lv.child_text("isActive").unwrap_or_default().trim().to_string(),
                });
            }
        } else if ctype_lower == "session" || root_tag == "dr_controller" || root_tag == "dr_session" {
            session_meta = Some(parse_session_inspection(t));
        } else if ctype_lower == "report" || root_tag == "dr_report" {
            report_meta = Some(parse_report_inspection(t));
        } else if ctype_lower == "menu" || root_tag == "dr_menu" {
            for mc in t.find_all("MenuChoice") {
                menu_choices.push(InspectedMenuChoice {
                    position: mc.child_text("position").unwrap_or_default().trim().to_string(),
                    choice_type: mc.child_text("menuFieldType").unwrap_or_default().trim().to_string(),
                    target: mc
                        .child_text("menuFieldName")
                        .or_else(|| mc.child_text("menuField"))
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                    description: mc.child_text("description").unwrap_or_default().trim().to_string(),
                    filter_library: mc.child_text("filterLibrary").unwrap_or_default().trim().to_string(),
                    filter_function: mc.child_text("filterFunction").unwrap_or_default().trim().to_string(),
                    is_active: mc.child_text("isActive").unwrap_or_default().trim().to_string(),
                });
            }
        } else if ctype_lower == "message" || root_tag == "dr_message" {
            let translations = t
                .find_all("MessageTranslation")
                .into_iter()
                .map(|tr| InspectedTranslation {
                    language: tr.child_text("language").unwrap_or_default().trim().to_string(),
                    description: tr
                        .child_text("description")
                        .or_else(|| tr.child_text("text"))
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                })
                .collect();
            message_meta = Some(InspectedMessage {
                severity: t.child_text("severity").unwrap_or_default().trim().to_string(),
                has_help: parse_bool_flag(t.child_text("hasHelp"), false),
                translations,
            });
        } else if ctype_lower == "question" || root_tag == "dr_question" {
            let translations = t
                .find_all("QuestionTranslation")
                .into_iter()
                .map(|tr| InspectedTranslation {
                    language: tr.child_text("language").unwrap_or_default().trim().to_string(),
                    description: tr
                        .child_text("description")
                        .or_else(|| tr.child_text("text"))
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                })
                .collect();
            question_meta = Some(InspectedQuestion {
                severity: t.child_text("severity").unwrap_or_default().trim().to_string(),
                domain: t.child_text("domain").unwrap_or_default().trim().to_string(),
                default_answer: t.child_text("defaultAnswer").unwrap_or_default().trim().to_string(),
                has_help: parse_bool_flag(t.child_text("hasHelp"), false),
                translations,
            });
        } else if matches!(ctype_lower.as_str(), "library" | "function" | "extension") || root_tag == "dr_module" {
            let src = t.find_first("Source");
            let rels = t
                .find_all("ModuleRelationship")
                .into_iter()
                .filter_map(|r| r.child_text("moduleName").map(|v| v.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            let atts = t
                .find_all("Attachment")
                .into_iter()
                .filter_map(|a| {
                    let atype = a.child_text("type").unwrap_or("").trim();
                    let aname = a.child_text("name").unwrap_or("").trim();
                    if atype.is_empty() && aname.is_empty() {
                        None
                    } else {
                        Some(format!("{atype}:{aname}"))
                    }
                })
                .collect();
            module_meta = Some(InspectedModule {
                source_type: src.and_then(|s| s.child_text("sourceType")).unwrap_or_default().trim().to_string(),
                expression_language: src
                    .and_then(|s| s.child_text("expressionLanguageType"))
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
                keyword: t.child_text("keyword").unwrap_or_default().trim().to_string(),
                additional_constraints: t
                    .child_text("additionalConstraints")
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
                module_relationships: rels,
                attachments: atts,
            });
        } else if ctype_lower == "additional" || root_tag == "dr_additionalfile" {
            let chunks: Vec<&str> = t
                .find_all("FileString")
                .into_iter()
                .filter_map(|fs_node| fs_node.child_text("base64EncodedString"))
                .collect();
            let joined_b64 = chunks.join("");
            additional_meta = Some(InspectedAdditionalFile {
                is_editable: parse_bool_flag(t.child_text("isEditable"), false),
                include_content: parse_bool_flag(t.child_text("includeContent"), false),
                keyword1: t.child_text("keyword1").unwrap_or_default().trim().to_string(),
                keyword2: t.child_text("keyword2").unwrap_or_default().trim().to_string(),
                keyword3: t.child_text("keyword3").unwrap_or_default().trim().to_string(),
                encoded_chunks: chunks.len(),
                decoded_preview: decode_base64_preview(&joined_b64),
            });
        } else if matches!(ctype_lower.as_str(), "businessobject" | "bus" | "bod") || root_tag == "dr_businessobject" {
            business_object_meta = Some(InspectedBusinessObject {
                business_object: t.child_text("businessObject").unwrap_or(comp_name).trim().to_string(),
                type_of_business_object: t
                    .child_text("typeOfBusinessObject")
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
                schema_version: t.child_text("schemaVersion").unwrap_or_default().trim().to_string(),
                maintained_in_studio: parse_bool_flag(t.child_text("maintainedInStudio"), true),
                documentation: t.child_text("documentation").unwrap_or_default().trim().to_string(),
                additional_properties: t
                    .child_text("additionalProperties")
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
            });
        }
    }

    let mut cdf_fields = Vec::new();
    if opts.with_cdf && (ctype_lower == "table" || (ext_info.is_extension && ext_info.component_type == "table")) {
        let target_tbl = if ext_info.is_extension { &ext_info.target_code } else { comp_name };
        cdf_fields = crate::introspection::get_cdf_fields(
            client,
            target_tbl,
            connection_point,
            context_xml,
        )
        .await?;
    }

    let mut ext_form_fields = Vec::new();
    let mut ext_custom_form_commands = Vec::new();
    if opts.with_ext && (ctype_lower == "session" || (ext_info.is_extension && ext_info.component_type == "session")) {
        let target_ses = if ext_info.is_extension { &ext_info.target_code } else { comp_name };
        ext_form_fields = crate::introspection::get_ext_form_fields(
            client,
            target_ses,
            connection_point,
            context_xml,
        )
        .await?;
        ext_custom_form_commands = crate::introspection::get_ext_custom_form_commands(
            client,
            target_ses,
            connection_point,
            context_xml,
        )
        .await?;
    }

    Ok(ComponentInspection {
        name: comp_name.to_string(),
        comp_type: comp_type.to_string(),
        package: pkg,
        module: mod_code,
        description: desc,
        version_id,
        application,
        description_reference,
        fields: fields_list,
        indices: indices_map,
        index_details,
        table_relationships,
        datatype,
        facets,
        enums: enums_map,
        label_variants,
        session_meta,
        report_meta,
        menu_choices,
        message_meta,
        question_meta,
        module_meta,
        additional_meta,
        business_object_meta,
        cdf_fields,
        ext_form_fields,
        ext_custom_form_commands,
        script,
        raw_xml: resp_xml,
    })
}

/// Inspects component schema and embedded script in-memory without modifying the local Activity directory.
pub async fn inspect_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    connection_point: &str,
    dd_cache_path: Option<&Path>,
    context_xml: Option<&str>,
    base_vrc: Option<&str>,
) -> Result<ComponentInspection, JcaError> {
    inspect_component_with_options(
        client,
        comp_type,
        comp_name,
        connection_point,
        dd_cache_path,
        context_xml,
        base_vrc,
        InspectOptions::default(),
    )
    .await
}

/// Fetches component XML from server, writes it to activity directory in Native Single-XML TDE Layout,
/// enforces OS Read-Only flag when appropriate, registers it in `.admin` via `after_get`, and updates `.ln_dd_cache.json`.
#[allow(clippy::too_many_arguments)]
pub async fn get_component(
    client: &HttpClient,
    comp_type: &str,
    comp_name: &str,
    activity_dir: &Path,
    read_only: bool,
    connection_point: &str,
    dd_cache_path: Option<&Path>,
    activity_uuid: Option<&str>,
    base_vrc: Option<&str>,
    export_script: Option<&Path>,
) -> Result<PathBuf, JcaError> {
    let ctype_lower = comp_type.to_lowercase();
    let info = get_bde_type_info(&ctype_lower)
        .ok_or_else(|| JcaError::Protocol(format!("Unsupported component type '{comp_type}'")))?;

    let ext_info = resolve_extension_component_name(comp_name, comp_type);
    let is_ext = ext_info.is_extension;
    let eff_name = if is_ext { &ext_info.library_name } else { comp_name };
    let eff_type = if is_ext { "library" } else { &ctype_lower };
    let eff_info = get_bde_type_info(eff_type).unwrap_or(info);
    let ext = eff_info.ext;

    let eff_readonly = read_only || is_ext || ctype_lower == "extension" || eff_info.readonly_only;

    // Resolve context_xml and eff_cp from activity_dir if not explicitly provided
    let (act_ctx, act_cp) = crate::activity::resolve_activity_context(activity_dir);
    let context_xml = if act_ctx.is_some() {
        act_ctx
    } else {
        activity_uuid.map(|u| format!("<ActivityID><activityUUID>{u}</activityUUID></ActivityID>"))
    };
    let eff_cp = if connection_point.is_empty() || connection_point == "ProjectServer" {
        &act_cp
    } else {
        connection_point
    };

    let resp_xml = fetch_component_xml(
        client,
        eff_type,
        eff_name,
        eff_cp,
        context_xml.as_deref(),
        base_vrc,
    ).await?;

    let rel_path = if is_ext {
        PathBuf::from(format!("tx/library/{}/{eff_name}.lib", ext_info.ext_type))
    } else {
        ln_model::path_resolver::resolve_tde_relative_path(eff_type, eff_name, ext)
            .map_err(|e| JcaError::Protocol(format!("TDE path error: {e}")))?
    };

    let target_file = activity_dir.join(&rel_path);
    if let Some(parent) = target_file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if target_file.exists() {
        if let Ok(mut perms) = std::fs::metadata(&target_file).map(|m| m.permissions()) {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(&target_file, perms);
        }
    }

    let compacted_xml = ln_model::compact_tde_xml(&resp_xml);
    std::fs::write(&target_file, &compacted_xml)?;

    if eff_readonly {
        if let Ok(mut perms) = std::fs::metadata(&target_file).map(|m| m.permissions()) {
            perms.set_readonly(true);
            let _ = std::fs::set_permissions(&target_file, perms);
        }
    }

    if ctype_lower == "table" || ctype_lower == "domain" {
        let eff_dd = dd_cache_path
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| activity_dir.parent().unwrap_or(activity_dir).join(".ln_dd_cache.json"));
        update_dd_cache_from_xml(&resp_xml, &eff_dd, eff_name);
    }

    if let Some(exp_p) = export_script {
        let script_file = if exp_p.is_dir() || (!exp_p.extension().is_some() && !exp_p.exists()) {
            std::fs::create_dir_all(exp_p)?;
            let t_code = if !ext_info.target_code.is_empty() { &ext_info.target_code } else { eff_name };
            exp_p.join(format!("{t_code}.cln"))
        } else {
            if let Some(parent) = exp_p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            exp_p.to_path_buf()
        };

        if let Some(script_text) = ln_model::dom_surgery::extract_script(&resp_xml) {
            let normalized = script_text.replace("\r\n", "\n").trim_end().to_string() + "\n";
            std::fs::write(script_file, normalized)?;
        }
    }

    if !is_ext && ctype_lower != "extension" {
        let norm_rel = rel_path.to_string_lossy().replace('\\', "/");
        let admin_path = activity_dir.join(".admin");
        let mut admin_file = AdminFile::load_from_path(&admin_path).unwrap_or_default();
        admin_file.after_get(&norm_rel);
        let _ = admin_file.save_to_path(&admin_path);
    }

    Ok(target_file)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReferenceResult {
    pub comp_type: String,
    pub pattern: String,
    pub reference_dir: String,
    pub dd_cache_path: String,
    pub synced_count: usize,
    pub files: Vec<String>,
    pub dd_indexed: Vec<String>,
    pub read_only: bool,
}

fn extract_table_domain_names(table_xml: &str) -> Vec<String> {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_str(table_xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut cur_text = String::new();
    let mut seen = std::collections::HashSet::new();
    let mut domains = Vec::new();

    let mut push_dom = |d: &str| {
        let t = d.trim();
        if !t.is_empty() && seen.insert(t.to_ascii_lowercase()) {
            domains.push(t.to_string());
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                cur_text.clear();
                if (tag == "datatype" || tag == "DatatypeReference")
                    && stack.iter().any(|s| s == "Column")
                {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"name" {
                            if let Ok(val) = attr.unescape_value() {
                                push_dom(&val);
                            }
                        }
                    }
                }
                stack.push(tag);
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if (tag == "datatype" || tag == "DatatypeReference")
                    && stack.iter().any(|s| s == "Column")
                {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"name" {
                            if let Ok(val) = attr.unescape_value() {
                                push_dom(&val);
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if let Ok(t) = e.unescape() {
                    cur_text.push_str(&t);
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let parent = if stack.len() >= 2 {
                    Some(stack[stack.len() - 2].as_str())
                } else {
                    None
                };
                if tag == "name"
                    && matches!(parent, Some("datatype" | "DatatypeReference"))
                    && stack.iter().any(|s| s == "Column")
                {
                    push_dom(&cur_text);
                }
                cur_text.clear();
                stack.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    domains
}

/// Downloads requested components in Read-Only reference mode into `<workspace_dir>/.reference/<type>/`
/// without modifying any Activity `.admin` file. Automatically parses `.tbl` and `.dmn` and updates `.ln_dd_cache.json`.
pub async fn sync_reference(
    client: &HttpClient,
    comp_type: &str,
    name_pattern: &str,
    workspace_dir: &Path,
    dd_cache_path: Option<&Path>,
    connection_point: &str,
) -> Result<SyncReferenceResult, JcaError> {
    sync_reference_with_options(
        client,
        comp_type,
        name_pattern,
        workspace_dir,
        dd_cache_path,
        connection_point,
        false,
    )
    .await
}

async fn resolve_project_application_release(
    client: &HttpClient,
    workspace_dir: &Path,
    connection_point: &str,
    project_hint: Option<&str>,
) -> Option<String> {
    let proj_from_cp = connection_point
        .trim()
        .strip_suffix("_dev")
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let target_proj = project_hint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(proj_from_cp);

    if let Ok(entries) = std::fs::read_dir(workspace_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            if let Ok(meta) = crate::context::ActivityDotProject::from_activity_dir(&p) {
                if !meta.application_release.is_empty()
                    && target_proj.is_none_or(|tp| meta.project_name.eq_ignore_ascii_case(tp))
                {
                    return Some(meta.application_release);
                }
            }
        }
    }

    if let Some(proj) = target_proj {
        if let Ok(details) = crate::project::get_software_project_details(client, proj, None).await {
            let rel = if !details.application_release.trim().is_empty() {
                details.application_release.trim().to_string()
            } else {
                details.base_vrc.trim().to_string()
            };
            if !rel.is_empty() {
                return Some(rel);
            }
        }
    }
    None
}

struct SyncRefState<'a> {
    workspace_dir: &'a Path,
    eff_dd: &'a Path,
    connection_point: &'a str,
    app_release: Option<&'a str>,
    dd_cache: &'a mut serde_json::Value,
    dd_cache_dirty: &'a mut bool,
}

async fn sync_reference_into_cache(
    client: &HttpClient,
    comp_type: &str,
    name_pattern: &str,
    with_domains: bool,
    state: &mut SyncRefState<'_>,
) -> Result<SyncReferenceResult, JcaError> {
    let workspace_dir = state.workspace_dir;
    let eff_dd = state.eff_dd;
    let connection_point = state.connection_point;
    let app_release = state.app_release;
    let ctype_lower = comp_type.to_lowercase();
    let info = get_bde_type_info(&ctype_lower)
        .ok_or_else(|| JcaError::Protocol(format!("Unsupported component type '{comp_type}'")))?;

    let _cur_ext = info.ext;
    let ref_dir = workspace_dir.join(".reference").join(&ctype_lower);
    std::fs::create_dir_all(&ref_dir)?;

    let mut target_names = Vec::new();
    let mut seen_targets = std::collections::HashSet::new();
    for raw_part in name_pattern.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if part.contains('*') || part.contains('?') {
            let pkg_prefix = if part.len() >= 2 { &part[..2] } else { "" };
            let browsed = browse_components(
                client,
                pkg_prefix,
                if ctype_lower == "extension" { "library" } else { &ctype_lower },
                part,
                connection_point,
                None,
            ).await?;

            let pat_regex = format!(
                "^{}$",
                regex::escape(part)
                    .replace(r"\*", ".*")
                    .replace(r"\?", ".")
            );
            let glob_re = regex::Regex::new(&format!("(?i){pat_regex}")).ok();

            for b in browsed {
                if glob_re.as_ref().is_none_or(|re| re.is_match(&b.name))
                    && seen_targets.insert(b.name.to_ascii_lowercase())
                {
                    target_names.push(b.name);
                }
            }
        } else if seen_targets.insert(part.to_ascii_lowercase()) {
            target_names.push(part.to_string());
        }
    }

    let mut synced_files = Vec::new();
    let mut dd_indexed = Vec::new();
    let mut discovered_domains: Vec<String> = Vec::new();
    let mut seen_domains = std::collections::HashSet::new();

    for comp_name in target_names {
        let ext_info = resolve_extension_component_name(&comp_name, comp_type);
        let eff_name = if ext_info.is_extension { &ext_info.library_name } else { &comp_name };
        let eff_type = if ext_info.is_extension { "library" } else { &ctype_lower };
        let eff_info = get_bde_type_info(eff_type).unwrap_or(info);
        let this_ext = eff_info.ext;

        let resp_xml = match fetch_component_xml(
            client,
            eff_type,
            eff_name,
            connection_point,
            None,
            app_release,
        ).await {
            Ok(x) if !x.trim().is_empty() => x,
            _ => continue,
        };

        let out_file = ref_dir.join(format!("{eff_name}{this_ext}"));
        if out_file.exists() {
            if let Ok(mut perms) = std::fs::metadata(&out_file).map(|m| m.permissions()) {
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(&out_file, perms);
            }
        }

        std::fs::write(&out_file, &resp_xml)?;
        if let Ok(mut perms) = std::fs::metadata(&out_file).map(|m| m.permissions()) {
            perms.set_readonly(true);
            let _ = std::fs::set_permissions(&out_file, perms);
        }

        synced_files.push(out_file.to_string_lossy().to_string());

        if ctype_lower == "table" || ctype_lower == "domain" || resp_xml.contains("<DR_Table") || resp_xml.contains("<DR_Domain") {
            if let Some(idx_name) = apply_dd_entry_to_json(state.dd_cache, &resp_xml, eff_name) {
                dd_indexed.push(idx_name);
                *state.dd_cache_dirty = true;
            }
        }
        if with_domains && (ctype_lower == "table" || resp_xml.contains("<DR_Table")) {
            for dom in extract_table_domain_names(&resp_xml) {
                if seen_domains.insert(dom.to_ascii_lowercase()) {
                    discovered_domains.push(dom);
                }
            }
        }
    }

    if with_domains && !discovered_domains.is_empty() && ctype_lower != "domain" {
        let dom_pattern = discovered_domains.join(",");
        if let Ok(dom_res) = Box::pin(sync_reference_into_cache(
            client,
            "domain",
            &dom_pattern,
            false,
            state,
        ))
        .await
        {
            synced_files.extend(dom_res.files);
            dd_indexed.extend(dom_res.dd_indexed);
        }
    }

    Ok(SyncReferenceResult {
        comp_type: ctype_lower,
        pattern: name_pattern.to_string(),
        reference_dir: ref_dir.to_string_lossy().to_string(),
        dd_cache_path: eff_dd.to_string_lossy().to_string(),
        synced_count: synced_files.len(),
        files: synced_files,
        dd_indexed,
        read_only: true,
    })
}

/// Downloads requested components (supporting comma-separated `--name` lists and optional `--with-domains`
/// for tables) in Read-Only reference mode into `<workspace_dir>/.reference/<type>/`,
/// batching `.ln_dd_cache.json` persistence once per run with real ISO-8601 timestamps and resolved `application_release`.
pub async fn sync_reference_with_options(
    client: &HttpClient,
    comp_type: &str,
    name_pattern: &str,
    workspace_dir: &Path,
    dd_cache_path: Option<&Path>,
    connection_point: &str,
    with_domains: bool,
) -> Result<SyncReferenceResult, JcaError> {
    let eff_dd = dd_cache_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| workspace_dir.join(".ln_dd_cache.json"));

    let app_release = resolve_project_application_release(client, workspace_dir, connection_point, None).await;
    let mut dd_cache = load_dd_cache_json(&eff_dd);
    let mut dd_cache_dirty = false;

    let res = {
        let mut sync_state = SyncRefState {
            workspace_dir,
            eff_dd: &eff_dd,
            connection_point,
            app_release: app_release.as_deref(),
            dd_cache: &mut dd_cache,
            dd_cache_dirty: &mut dd_cache_dirty,
        };
        sync_reference_into_cache(
            client,
            comp_type,
            name_pattern,
            with_domains,
            &mut sync_state,
        )
        .await?
    };

    if dd_cache_dirty {
        save_dd_cache_json(&eff_dd, &mut dd_cache, app_release.as_deref());
    }

    Ok(res)
}

/// Clones an existing component to a target component, updating internal names and labels,
/// writing to activity in Single-XML TDE layout, registering in `.admin` via `after_create`,
/// and invoking `DR_Create` on the server sending raw `<DR_*>` root XML directly.
/// Strictly blocks Extension Modeler components per ADR 0006.
#[allow(clippy::too_many_arguments)]
pub async fn clone_component(
    client: &HttpClient,
    comp_type: &str,
    source_name: &str,
    target_name: &str,
    activity_dir: &Path,
    register_on_server: bool,
    connection_point: &str,
    activity_uuid: Option<&str>,
) -> Result<PathBuf, JcaError> {
    let ctype_lower = comp_type.to_lowercase();
    if ctype_lower == "extension"
        || source_name.to_lowercase().ends_with(".eso")
        || source_name.to_lowercase().ends_with(".eto")
        || source_name.to_lowercase().ends_with(".ere")
        || resolve_extension_component_name(source_name, comp_type).is_extension
    {
        return Err(JcaError::Protocol(
            "Extension Modeler Rule (ADR 0006): Extension objects cannot be cloned, checked out, \
            modified, or pushed to LN Studio. Use 'sync-reference --type extension' for read-only reference \
            and author extension hooks via manual Copy-Paste in LN UI Cloud (ttext1500m000).".to_string()
        ));
    }

    let info = get_bde_type_info(&ctype_lower)
        .ok_or_else(|| JcaError::Protocol(format!("Unsupported component type '{comp_type}'")))?;

    let bde_name = info.bde;
    let ext = info.ext;

    let (src_pkg, src_mod, _) = ln_model::path_resolver::split_component_name(source_name);
    let (tgt_pkg, tgt_mod, _) = ln_model::path_resolver::split_component_name(target_name);

    let (act_ctx, act_cp) = crate::activity::resolve_activity_context(activity_dir);
    let context_xml = if let Some(uuid) = activity_uuid {
        Some(format!("<ActivityID><activityUUID>{uuid}</activityUUID></ActivityID>"))
    } else {
        act_ctx
    };
    let eff_cp = if connection_point.is_empty() || connection_point == "ProjectServer" {
        &act_cp
    } else {
        connection_point
    };

    let resp_xml = fetch_component_xml(
        client,
        comp_type,
        source_name,
        eff_cp,
        context_xml.as_deref(),
        None,
    ).await?;

    let renamed_xml = ln_model::dom_surgery::clone_component_xml(
        &resp_xml,
        source_name,
        target_name,
        &src_pkg,
        &tgt_pkg,
        if src_mod.is_empty() { None } else { Some(&src_mod) },
        if tgt_mod.is_empty() { None } else { Some(&tgt_mod) },
    );

    let rel_path = ln_model::path_resolver::resolve_tde_relative_path(&ctype_lower, target_name, ext)
        .map_err(|e| JcaError::Protocol(format!("TDE path error: {e}")))?;

    let target_file = activity_dir.join(&rel_path);
    if let Some(parent) = target_file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if target_file.exists() {
        if let Ok(mut perms) = std::fs::metadata(&target_file).map(|m| m.permissions()) {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(&target_file, perms);
        }
    }

    let compacted_xml = ln_model::compact_tde_xml(&renamed_xml);
    std::fs::write(&target_file, &compacted_xml)?;

    // Register in .admin cache via after_create
    let norm_rel = rel_path.to_string_lossy().replace('\\', "/");
    let admin_path = activity_dir.join(".admin");
    let mut admin_file = AdminFile::load_from_path(&admin_path).unwrap_or_default();
    admin_file.after_create(&norm_rel);
    let _ = admin_file.save_to_path(&admin_path);

    // Register on server via DR_Create sending raw <DR_*> root XML directly
    if register_on_server {
        let mgr = JcaBdeManager::new(client, eff_cp);
        let params = BdeParams {
            bde_name: bde_name.to_string(),
            method_name: "DR_Create".to_string(),
            mode: Some(BdeExecutionMode::Bde),
            request_xml: Some(compacted_xml),
            context_xml,
            ..Default::default()
        };
        let _ = mgr.execute(&params).await?;
    }

    Ok(target_file)
}
