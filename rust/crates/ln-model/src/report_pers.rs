use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const OS_JUNK_NAMES: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini"];
const PRINTABLE_TAGS: &[&str] = &["field", "text", "label", "special"];

#[derive(Debug, Error)]
pub enum ReportPersError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    InvalidBundle(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportPersDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub location: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPersValidationReport {
    pub status: String,
    pub target: String,
    pub report_code: String,
    pub error_count: usize,
    pub warning_count: usize,
    pub diagnostics: Vec<ReportPersDiagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportLevelInfo {
    pub user: String,
    pub company: String,
    pub dem_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportConfigurationInfo {
    pub date: String,
    pub version: String,
    pub application_release: String,
    pub file: String,
    pub report_from: String,
    pub report_to: String,
    pub level: ExportLevelInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportImageInfo {
    pub guid: String,
    pub filename: String,
    pub cpac: String,
    pub cmod: String,
    pub crep: String,
    pub culv: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputFieldSummary {
    pub field: String,
    pub sort_mode: String,
    pub sort_sequence: String,
    pub domain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSummary {
    pub tag: String,
    pub column: i64,
    pub print_length: i64,
    pub alignment: String,
    pub label_or_expr: String,
    pub data_length: i64,
    pub print_condition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowSummary {
    pub id: String,
    pub elements: Vec<ElementSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSummary {
    pub id: String,
    pub pers: String,
    pub seq_pers: String,
    pub expr_pers: String,
    pub active: bool,
    pub row_count: usize,
    pub rows: Vec<RowSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPersInspection {
    pub target: String,
    pub source_kind: String,
    pub report_code: String,
    pub personalization_file: String,
    pub version: String,
    pub level: String,
    pub page_width: i64,
    pub export_configuration: Option<ExportConfigurationInfo>,
    pub images: Vec<ReportImageInfo>,
    pub inputfield_count: usize,
    pub sorted_inputfields: Vec<InputFieldSummary>,
    pub layouts: Vec<LayoutSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackResult {
    pub status: String,
    pub source_dir: String,
    pub output_zip: String,
    pub entry_count: usize,
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnpackResult {
    pub status: String,
    pub source_zip: String,
    pub output_dir: String,
    pub entry_count: usize,
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct XmlNode {
    tag: String,
    attrs: HashMap<String, String>,
    text: String,
    children: Vec<XmlNode>,
}

impl XmlNode {
    fn child(&self, tag: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.tag == tag)
    }

    fn children_named<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a XmlNode> {
        self.children.iter().filter(move |c| c.tag == tag)
    }

    fn child_text(&self, tag: &str) -> Option<&str> {
        self.child(tag).map(|c| c.text.as_str())
    }

    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).map(|s| s.as_str())
    }

    fn find_first(&self, tag: &str) -> Option<&XmlNode> {
        if self.tag == tag {
            return Some(self);
        }
        for ch in &self.children {
            if let Some(found) = ch.find_first(tag) {
                return Some(found);
            }
        }
        None
    }

    fn find_all<'a>(&'a self, tag: &str, out: &mut Vec<&'a XmlNode>) {
        if self.tag == tag {
            out.push(self);
        }
        for ch in &self.children {
            ch.find_all(tag, out);
        }
    }
}

fn parse_xml_strict(raw: &[u8]) -> Result<XmlNode, String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("Invalid UTF-8: {e}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                    let val = a
                        .unescape_value()
                        .map(|c| c.into_owned())
                        .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).to_string());
                    attrs.insert(key, val);
                }
                stack.push(XmlNode {
                    tag,
                    attrs,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            Ok(Event::End(e)) => {
                let end_tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                let node = stack
                    .pop()
                    .ok_or_else(|| format!("Unexpected closing tag </{end_tag}>"))?;
                if node.tag != end_tag {
                    return Err(format!(
                        "Mismatched XML tag: expected </{}>, found </{end_tag}>",
                        node.tag
                    ));
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    if root.is_some() {
                        return Err("Multiple root XML elements detected".to_string());
                    }
                    root = Some(node);
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                    let val = a
                        .unescape_value()
                        .map(|c| c.into_owned())
                        .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).to_string());
                    attrs.insert(key, val);
                }
                let node = XmlNode {
                    tag,
                    attrs,
                    text: String::new(),
                    children: Vec::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    if root.is_some() {
                        return Err("Multiple root XML elements detected".to_string());
                    }
                    root = Some(node);
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(current) = stack.last_mut() {
                    let unesc = t
                        .unescape()
                        .map_err(|e| format!("XML entity unescape error: {e}"))?;
                    current.text.push_str(&unesc);
                }
            }
            Ok(Event::CData(c)) => {
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&String::from_utf8_lossy(&c));
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {e}")),
            _ => {}
        }
    }

    if !stack.is_empty() {
        return Err("Unclosed XML element(s)".to_string());
    }

    root.ok_or_else(|| "Empty XML document".to_string())
}

fn props_map(node: &XmlNode) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(props) = node.child("properties") else {
        return out;
    };
    for prop in props.children_named("property") {
        if let Some(name) = prop.child_text("name") {
            let val = prop.child_text("value").unwrap_or("").to_string();
            out.insert(name.to_string(), val);
        }
    }
    out
}

pub fn is_layout_active(pers: &str, expr_pers: &str) -> bool {
    if pers == "no" {
        return false;
    }
    let ep = expr_pers.trim().to_ascii_lowercase();
    if ep == "0" || ep.starts_with("0 ") {
        return false;
    }
    pers == "yes" || pers == "new"
}

fn normalize_rel_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    replaced.trim_start_matches("./").to_string()
}

struct LoadedBundle {
    source_kind: String,
    files: BTreeMap<String, Vec<u8>>,
    raw_entries: Vec<String>,
}

fn collect_dir_files(base: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) -> Result<(), ReportPersError> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        let fname = entry.file_name().to_string_lossy().to_string();
        if OS_JUNK_NAMES.contains(&fname.as_str()) {
            continue;
        }
        if p.is_dir() {
            collect_dir_files(base, &p, files)?;
        } else if p.is_file() {
            let rel = p
                .strip_prefix(base)
                .map_err(|e| ReportPersError::InvalidBundle(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(rel, fs::read(&p)?);
        }
    }
    Ok(())
}

fn load_bundle(target: &Path) -> Result<LoadedBundle, ReportPersError> {
    if !target.exists() {
        return Err(ReportPersError::InvalidBundle(format!(
            "Target path does not exist: {}",
            target.display()
        )));
    }
    let mut files = BTreeMap::new();
    let mut raw_entries = Vec::new();

    if target.is_dir() {
        collect_dir_files(target, target, &mut files)?;
        return Ok(LoadedBundle {
            source_kind: "dir".to_string(),
            files,
            raw_entries,
        });
    }

    let is_zip = target
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("zip"))
        .unwrap_or(false);
    if target.is_file() && is_zip {
        let f = fs::File::open(target)?;
        let mut archive = ZipArchive::new(f)?;
        for idx in 0..archive.len() {
            let mut item = archive.by_index(idx)?;
            let name = item.name().to_string();
            raw_entries.push(name.clone());
            if item.is_dir() || name.ends_with('/') || name.ends_with('\\') {
                continue;
            }
            let norm = normalize_rel_path(&name);
            let base = Path::new(&norm)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if OS_JUNK_NAMES.contains(&base) {
                continue;
            }
            let mut buf = Vec::new();
            item.read_to_end(&mut buf)?;
            files.insert(norm, buf);
        }
        return Ok(LoadedBundle {
            source_kind: "zip".to_string(),
            files,
            raw_entries,
        });
    }

    Err(ReportPersError::InvalidBundle(format!(
        "Target must be a directory or .zip file: {}",
        target.display()
    )))
}

fn find_pers_files(files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    files
        .keys()
        .filter(|k| !k.contains('/') && k.starts_with("report_personalization_"))
        .cloned()
        .collect()
}

fn parse_export_config(raw: &[u8]) -> Result<ExportConfigurationInfo, String> {
    let root = parse_xml_strict(raw)?;
    if root.tag != "header" {
        return Err(format!("Expected <header> root in ExportConfiguration_h, got <{}>", root.tag));
    }
    let sel = root.child("selectionInfo");
    let file_info = sel.and_then(|s| s.child("FileInfo"));
    let rp = sel.and_then(|s| s.child("reportPersonalization"));
    let rng = rp.and_then(|r| r.child("range"));
    let lvl = rp.and_then(|r| r.child("level"));
    Ok(ExportConfigurationInfo {
        date: root.child_text("date").unwrap_or("").trim().to_string(),
        version: root.child_text("version").unwrap_or("").trim().to_string(),
        application_release: root
            .child_text("applicationRelease")
            .unwrap_or("")
            .trim()
            .to_string(),
        file: file_info.and_then(|f| f.attr("file")).unwrap_or("").to_string(),
        report_from: rng.and_then(|r| r.attr("reportFrom")).unwrap_or("").to_string(),
        report_to: rng.and_then(|r| r.attr("reportTo")).unwrap_or("").to_string(),
        level: ExportLevelInfo {
            user: lvl.and_then(|l| l.attr("user")).unwrap_or("0").to_string(),
            company: lvl.and_then(|l| l.attr("company")).unwrap_or("0").to_string(),
            dem_role: lvl.and_then(|l| l.attr("demRole")).unwrap_or("0").to_string(),
        },
    })
}

fn parse_images_manifest(raw: &[u8]) -> Result<Vec<ReportImageInfo>, String> {
    let root = parse_xml_strict(raw)?;
    if root.tag != "images" {
        return Err(format!("Expected <images> root in report_images.xml, got <{}>", root.tag));
    }
    let mut out = Vec::new();
    for img in root.children_named("image") {
        let guid = img.attr("guid").unwrap_or("").to_string();
        let pers = img.child("pers");
        out.push(ReportImageInfo {
            filename: guid.replace('/', "_"),
            guid,
            cpac: pers.and_then(|p| p.attr("cpac")).unwrap_or("").to_string(),
            cmod: pers.and_then(|p| p.attr("cmod")).unwrap_or("").to_string(),
            crep: pers.and_then(|p| p.attr("crep")).unwrap_or("").to_string(),
            culv: pers.and_then(|p| p.attr("culv")).unwrap_or("").to_string(),
        });
    }
    Ok(out)
}

fn extract_pers_context<'a>(pers_root: &'a XmlNode) -> Result<(String, Option<&'a XmlNode>), String> {
    if pers_root.tag != "reportPersonalizations" {
        return Err(format!(
            "Expected <reportPersonalizations> root, got <{}>",
            pers_root.tag
        ));
    }
    let cpac_el = pers_root.child("cpac");
    let cmod_el = cpac_el.and_then(|c| c.child("cmod"));
    let crep_el = cmod_el.and_then(|c| c.child("crep"));
    let cpac = cpac_el.and_then(|c| c.attr("cpackage")).unwrap_or("");
    let cmod = cmod_el.and_then(|c| c.attr("cmodule")).unwrap_or("");
    let crep = crep_el.and_then(|c| c.attr("creport")).unwrap_or("");
    let report_code = format!("{cpac}{cmod}{crep}");
    let rpt_el = pers_root.find_first("pxml").and_then(|p| p.child("report"));
    Ok((report_code, rpt_el))
}

fn extract_inputfields(rpt_el: &XmlNode) -> Vec<InputFieldSummary> {
    let mut out = Vec::new();
    let Some(inps) = rpt_el.child("inputfields") else {
        return out;
    };
    for inp in inps.children_named("inputfield") {
        let props = props_map(inp);
        out.push(InputFieldSummary {
            field: props.get("field").cloned().unwrap_or_default(),
            sort_mode: props.get("sortMode").cloned().unwrap_or_else(|| "none".to_string()),
            sort_sequence: props.get("sortSequence").cloned().unwrap_or_else(|| "99".to_string()),
            domain: props.get("domain").cloned().unwrap_or_default(),
        });
    }
    out
}

fn element_label(tag: &str, props: &HashMap<String, String>) -> String {
    match tag {
        "text" => props.get("text").cloned().unwrap_or_default(),
        "field" => props.get("printExpression").cloned().unwrap_or_default(),
        "label" => props
            .get("label")
            .cloned()
            .filter(|s| !s.is_empty())
            .or_else(|| props.get("code").cloned())
            .unwrap_or_default(),
        _ => props
            .get("type")
            .cloned()
            .filter(|s| !s.is_empty())
            .or_else(|| props.get("name").cloned())
            .unwrap_or_default(),
    }
}

pub fn inspect_report_pers(
    target: &Path,
    layout_filter: Option<&str>,
    active_only: bool,
) -> Result<ReportPersInspection, ReportPersError> {
    let loaded = load_bundle(target)?;

    let export_cfg = match loaded.files.get("ExportConfiguration_h") {
        Some(raw) => Some(parse_export_config(raw).map_err(ReportPersError::InvalidBundle)?),
        None => None,
    };

    let images = match loaded.files.get("report_images.xml") {
        Some(raw) => parse_images_manifest(raw).map_err(ReportPersError::InvalidBundle)?,
        None => Vec::new(),
    };

    let pers_files = find_pers_files(&loaded.files);
    let pers_name = pers_files
        .first()
        .cloned()
        .ok_or_else(|| ReportPersError::InvalidBundle("Missing report_personalization_* XML payload in bundle".to_string()))?;

    let pers_root = parse_xml_strict(&loaded.files[&pers_name]).map_err(ReportPersError::InvalidBundle)?;
    let (report_code, rpt_opt) = extract_pers_context(&pers_root).map_err(ReportPersError::InvalidBundle)?;
    let rpt_el = rpt_opt.ok_or_else(|| {
        ReportPersError::InvalidBundle(format!("Missing <pxml><report> node in {pers_name}"))
    })?;

    let rpt_props = props_map(rpt_el);
    let page_width = rpt_props
        .get("pageWidth")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(132);

    let inputfields = extract_inputfields(rpt_el);
    let sorted_inputfields: Vec<InputFieldSummary> = inputfields
        .iter()
        .filter(|f| f.sort_mode != "none" && f.sort_sequence != "99")
        .cloned()
        .collect();

    let mut layouts_out = Vec::new();
    if let Some(lays_el) = rpt_el.child("layouts") {
        for lay in lays_el.children_named("layout") {
            let lid = lay.child_text("id").unwrap_or("").to_string();
            if let Some(flt) = layout_filter {
                if !lid.contains(flt) {
                    continue;
                }
            }
            let pers = lay.attr("pers").unwrap_or("").to_string();
            let seq_pers = lay.attr("seqPers").unwrap_or("").to_string();
            let lprops = props_map(lay);
            let expr_pers = lprops.get("exprPers").cloned().unwrap_or_default();
            let active = is_layout_active(&pers, &expr_pers);
            if active_only && !active {
                continue;
            }

            let mut rows_out = Vec::new();
            for row in lay.children_named("row") {
                let rid = row.child_text("id").unwrap_or("").to_string();
                let mut elems_out = Vec::new();
                for ch in &row.children {
                    if !PRINTABLE_TAGS.contains(&ch.tag.as_str()) {
                        continue;
                    }
                    let props = props_map(ch);
                    let col = props
                        .get("column")
                        .and_then(|s| s.trim().parse::<i64>().ok())
                        .unwrap_or(0);
                    let plen = props
                        .get("printLength")
                        .and_then(|s| s.trim().parse::<i64>().ok())
                        .unwrap_or(0);
                    let dlen = props
                        .get("dataLength")
                        .and_then(|s| s.trim().parse::<i64>().ok())
                        .unwrap_or(0);
                    elems_out.push(ElementSummary {
                        tag: ch.tag.clone(),
                        column: col,
                        print_length: plen,
                        alignment: props.get("alignment").cloned().unwrap_or_default(),
                        label_or_expr: element_label(&ch.tag, &props),
                        data_length: dlen,
                        print_condition: props.get("printCondition").cloned().unwrap_or_default(),
                    });
                }
                rows_out.push(RowSummary {
                    id: rid,
                    elements: elems_out,
                });
            }

            layouts_out.push(LayoutSummary {
                id: lid,
                pers,
                seq_pers,
                expr_pers,
                active,
                row_count: rows_out.len(),
                rows: rows_out,
            });
        }
    }

    Ok(ReportPersInspection {
        target: target.to_string_lossy().to_string(),
        source_kind: loaded.source_kind,
        report_code,
        personalization_file: pers_name,
        version: pers_root.attr("version").unwrap_or("").to_string(),
        level: pers_root.attr("level").unwrap_or("").to_string(),
        page_width,
        export_configuration: export_cfg,
        images,
        inputfield_count: inputfields.len(),
        sorted_inputfields,
        layouts: layouts_out,
    })
}

fn add_diag(
    diags: &mut Vec<ReportPersDiagnostic>,
    code: &str,
    severity: DiagnosticSeverity,
    location: &str,
    message: String,
) {
    diags.push(ReportPersDiagnostic {
        code: code.to_string(),
        severity,
        location: location.to_string(),
        message,
    });
}

fn check_zip_structure(
    raw_entries: &[String],
    files: &BTreeMap<String, Vec<u8>>,
    diags: &mut Vec<ReportPersDiagnostic>,
) -> bool {
    let mut has_wrapper = false;
    for entry in raw_entries {
        if entry.contains('\\') {
            add_diag(
                diags,
                "RPD002",
                DiagnosticSeverity::Error,
                entry,
                "ZIP archive entry uses backslash '\\' instead of POSIX '/' separator.".to_string(),
            );
        }
        let norm = entry.replace('\\', "/");
        if norm.starts_with('/') || norm.split('/').any(|seg| seg == "..") {
            add_diag(
                diags,
                "RPD002",
                DiagnosticSeverity::Error,
                entry,
                "ZIP archive contains unsafe absolute or '..' path traversal segment.".to_string(),
            );
        }
    }

    if !files.contains_key("ExportConfiguration_h") {
        if let Some(nested) = files.keys().find(|k| k.ends_with("/ExportConfiguration_h")) {
            has_wrapper = true;
            add_diag(
                diags,
                "RPD002",
                DiagnosticSeverity::Error,
                nested,
                "Archive entries are nested inside a wrapper folder; LNUI requires ExportConfiguration_h and payloads at the ZIP root.".to_string(),
            );
        }
    }
    has_wrapper
}

fn check_rpt_parity(
    rpt_path: &Path,
    pers_inputfields: &[InputFieldSummary],
    diags: &mut Vec<ReportPersDiagnostic>,
) {
    let loc = rpt_path.to_string_lossy().to_string();
    if !rpt_path.is_file() {
        add_diag(
            diags,
            "RPD001",
            DiagnosticSeverity::Error,
            &loc,
            format!("Referenced .rpt file does not exist: {}", rpt_path.display()),
        );
        return;
    }
    let raw = match fs::read(rpt_path) {
        Ok(b) => b,
        Err(e) => {
            add_diag(
                diags,
                "RPD001",
                DiagnosticSeverity::Error,
                &loc,
                format!("Could not read .rpt file: {e}"),
            );
            return;
        }
    };
    let rpt_root = match parse_xml_strict(&raw) {
        Ok(n) => n,
        Err(e) => {
            add_diag(
                diags,
                "RPD001",
                DiagnosticSeverity::Error,
                &loc,
                format!("Malformed .rpt XML: {e}"),
            );
            return;
        }
    };
    if rpt_root.tag != "DR_Report" {
        add_diag(
            diags,
            "RPD001",
            DiagnosticSeverity::Error,
            &loc,
            format!("Expected <DR_Report> root in .rpt, got <{}>", rpt_root.tag),
        );
        return;
    }

    let mut inp_nodes = Vec::new();
    rpt_root.find_all("InputField", &mut inp_nodes);
    let mut rpt_sorted: Vec<(i64, String)> = Vec::new();
    for inf in inp_nodes {
        let fname = inf.child_text("fieldname").unwrap_or("").trim().to_string();
        let sseq_s = inf.child_text("sortSequence").unwrap_or("99").trim();
        let smode = inf.child_text("sortMode").unwrap_or("1").trim();
        if smode != "1" && sseq_s != "99" {
            let seq_val = sseq_s.parse::<i64>().unwrap_or(999);
            rpt_sorted.push((seq_val, fname));
        }
    }
    rpt_sorted.sort_by_key(|x| x.0);

    for (idx, (seq_val, fname)) in rpt_sorted.iter().enumerate() {
        if *seq_val != idx as i64 {
            add_diag(
                diags,
                "RPD007",
                DiagnosticSeverity::Error,
                &loc,
                format!(
                    "DR_Report InputField '{}' has sortSequence={}, expected 0-based {}.",
                    fname, seq_val, idx
                ),
            );
        }
    }

    let rpt_names: Vec<String> = rpt_sorted.into_iter().map(|x| x.1).collect();
    let pers_names: Vec<String> = pers_inputfields
        .iter()
        .filter(|f| f.sort_mode != "none" && f.sort_sequence != "99")
        .map(|f| f.field.clone())
        .collect();

    if rpt_names != pers_names {
        add_diag(
            diags,
            "RPD007",
            DiagnosticSeverity::Error,
            &loc,
            format!(
                "Dual-Layer Sort Parity mismatch: DR_Report sorted fields {:?} != reportPersonalizations {:?}.",
                rpt_names, pers_names
            ),
        );
    }

    let mut base_layouts = Vec::new();
    rpt_root.find_all("Layout", &mut base_layouts);
    if !base_layouts.is_empty()
        && base_layouts
            .iter()
            .all(|lay| lay.child_text("rows").unwrap_or("").trim() == "0")
    {
        add_diag(
            diags,
            "RPD011",
            DiagnosticSeverity::Warning,
            &loc,
            format!(
                "Zero-Row Base Layout Trap: all {} base <Layout> entries in .rpt have <rows>0</rows>. Mandatory sequence: close .rpt tab in LN Studio -> Put & Compile .rpt -> Import .zip (Overwrite) in LNUI.",
                base_layouts.len()
            ),
        );
    }
}

pub fn validate_report_pers(
    target: &Path,
    rpt_path: Option<&Path>,
    strict: bool,
) -> Result<ReportPersValidationReport, ReportPersError> {
    let loaded = load_bundle(target)?;
    let mut diags: Vec<ReportPersDiagnostic> = Vec::new();

    if loaded.source_kind == "zip" && check_zip_structure(&loaded.raw_entries, &loaded.files, &mut diags) {
        let error_count = diags.iter().filter(|d| d.severity == DiagnosticSeverity::Error).count();
        let warning_count = diags.iter().filter(|d| d.severity == DiagnosticSeverity::Warning).count();
        return Ok(ReportPersValidationReport {
            status: "FAIL".to_string(),
            target: target.to_string_lossy().to_string(),
            report_code: String::new(),
            error_count,
            warning_count,
            diagnostics: diags,
        });
    }

    // RPD001: Required files
    let export_cfg = match loaded.files.get("ExportConfiguration_h") {
        None => {
            add_diag(
                &mut diags,
                "RPD001",
                DiagnosticSeverity::Error,
                "ExportConfiguration_h",
                "Missing ExportConfiguration_h at bundle root.".to_string(),
            );
            None
        }
        Some(raw) => match parse_export_config(raw) {
            Ok(cfg) => Some(cfg),
            Err(e) => {
                add_diag(
                    &mut diags,
                    "RPD001",
                    DiagnosticSeverity::Error,
                    "ExportConfiguration_h",
                    format!("Invalid ExportConfiguration_h XML: {e}"),
                );
                None
            }
        },
    };

    let images_manifest = match loaded.files.get("report_images.xml") {
        None => {
            add_diag(
                &mut diags,
                "RPD001",
                DiagnosticSeverity::Error,
                "report_images.xml",
                "Missing report_images.xml at bundle root.".to_string(),
            );
            None
        }
        Some(raw) => match parse_images_manifest(raw) {
            Ok(imgs) => Some(imgs),
            Err(e) => {
                add_diag(
                    &mut diags,
                    "RPD001",
                    DiagnosticSeverity::Error,
                    "report_images.xml",
                    format!("Invalid report_images.xml: {e}"),
                );
                None
            }
        },
    };

    // RPD004: Image GUID parity
    if let Some(imgs) = &images_manifest {
        let expected: BTreeSet<String> = imgs
            .iter()
            .filter(|i| !i.filename.is_empty())
            .map(|i| format!("report_images/{}", i.filename))
            .collect();
        let actual: BTreeSet<String> = loaded
            .files
            .keys()
            .filter(|k| k.starts_with("report_images/"))
            .cloned()
            .collect();
        for missing in expected.difference(&actual) {
            add_diag(
                &mut diags,
                "RPD004",
                DiagnosticSeverity::Error,
                missing,
                format!("Image referenced in report_images.xml is missing: {missing}"),
            );
        }
        for extra in actual.difference(&expected) {
            add_diag(
                &mut diags,
                "RPD004",
                DiagnosticSeverity::Error,
                extra,
                format!("Unreferenced image file present under report_images/: {extra}"),
            );
        }
    }

    let pers_files = find_pers_files(&loaded.files);
    let mut report_code = String::new();
    let mut pers_inputfields: Vec<InputFieldSummary> = Vec::new();

    if pers_files.is_empty() {
        add_diag(
            &mut diags,
            "RPD001",
            DiagnosticSeverity::Error,
            "report_personalization_*",
            "Missing report_personalization_<level>_<nn> XML file at bundle root.".to_string(),
        );
    } else {
        for pfile in &pers_files {
            let raw = &loaded.files[pfile];
            if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
                add_diag(
                    &mut diags,
                    "RPD003",
                    DiagnosticSeverity::Error,
                    pfile,
                    "UTF-8 BOM (0xEFBBBF) detected; LNUI requires UTF-8 without BOM.".to_string(),
                );
            }
            if raw.windows(2).any(|w| w == b"\r\n") {
                add_diag(
                    &mut diags,
                    "RPD003",
                    DiagnosticSeverity::Error,
                    pfile,
                    "CRLF (\\r\\n) line endings detected; LNUI requires LF (\\n) line endings.".to_string(),
                );
            }

            let pers_root = match parse_xml_strict(raw) {
                Ok(n) => n,
                Err(e) => {
                    add_diag(
                        &mut diags,
                        "RPD001",
                        DiagnosticSeverity::Error,
                        pfile,
                        format!("Invalid reportPersonalizations XML: {e}"),
                    );
                    continue;
                }
            };

            let (code, rpt_opt) = match extract_pers_context(&pers_root) {
                Ok(v) => v,
                Err(e) => {
                    add_diag(
                        &mut diags,
                        "RPD001",
                        DiagnosticSeverity::Error,
                        pfile,
                        format!("Invalid reportPersonalizations XML: {e}"),
                    );
                    continue;
                }
            };
            if report_code.is_empty() {
                report_code = code;
            }
            let Some(rpt_el) = rpt_opt else {
                add_diag(
                    &mut diags,
                    "RPD001",
                    DiagnosticSeverity::Error,
                    pfile,
                    "Missing <pxml><report> element.".to_string(),
                );
                continue;
            };

            // RPD010: ExportConfiguration_h parity
            if let Some(cfg) = &export_cfg {
                if !report_code.is_empty() {
                    let fnorm = cfg.file.replace('\\', "/");
                    let fstem = Path::new(&fnorm)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let range_mismatch = !cfg.report_from.is_empty()
                        && cfg.report_from == cfg.report_to
                        && cfg.report_from != report_code;
                    let file_mismatch = !fstem.is_empty() && fstem != report_code;
                    if range_mismatch || file_mismatch {
                        add_diag(
                            &mut diags,
                            "RPD010",
                            DiagnosticSeverity::Warning,
                            "ExportConfiguration_h",
                            format!(
                                "Metadata mismatch: ExportConfiguration_h (range={}..{}, file={}) != report code {}.",
                                cfg.report_from, cfg.report_to, fstem, report_code
                            ),
                        );
                    }
                }
            }

            // RPD006: Inputfields
            let inps = extract_inputfields(rpt_el);
            if pers_inputfields.is_empty() {
                pers_inputfields = inps.clone();
            }
            let mut seen_names = HashSet::new();
            let mut sorted_ended = false;
            let mut expected_seq: usize = 1;
            for inp in &inps {
                if !seen_names.insert(inp.field.clone()) {
                    add_diag(
                        &mut diags,
                        "RPD006",
                        DiagnosticSeverity::Error,
                        pfile,
                        format!("Duplicate <inputfield> '{}'.", inp.field),
                    );
                }
                if inp.sort_mode != "none" {
                    if sorted_ended {
                        add_diag(
                            &mut diags,
                            "RPD006",
                            DiagnosticSeverity::Error,
                            pfile,
                            format!(
                                "Sorted <inputfield> '{}' (sortMode={}) appears after unsorted ('none') fields.",
                                inp.field, inp.sort_mode
                            ),
                        );
                    } else if inp.sort_sequence != expected_seq.to_string() {
                        add_diag(
                            &mut diags,
                            "RPD006",
                            DiagnosticSeverity::Error,
                            pfile,
                            format!(
                                "Sorted <inputfield> '{}' has sortSequence='{}', expected 1-based '{}'.",
                                inp.field, inp.sort_sequence, expected_seq
                            ),
                        );
                    }
                    expected_seq += 1;
                } else {
                    sorted_ended = true;
                    if inp.sort_sequence != "99" {
                        add_diag(
                            &mut diags,
                            "RPD006",
                            DiagnosticSeverity::Error,
                            pfile,
                            format!(
                                "Unsorted <inputfield> '{}' (sortMode='none') has sortSequence='{}', expected '99'.",
                                inp.field, inp.sort_sequence
                            ),
                        );
                    }
                }
            }

            // RPD005 / RPD008 / RPD009: Active layout geometry
            let rpt_props = props_map(rpt_el);
            let page_width = rpt_props
                .get("pageWidth")
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(132);

            if let Some(lays_el) = rpt_el.child("layouts") {
                for lay in lays_el.children_named("layout") {
                    let pers = lay.attr("pers").unwrap_or("");
                    let lprops = props_map(lay);
                    let expr_pers = lprops.get("exprPers").map(|s| s.as_str()).unwrap_or("");
                    if !is_layout_active(pers, expr_pers) {
                        continue;
                    }
                    let lid = lay.child_text("id").unwrap_or("<unknown>");
                    for row in lay.children_named("row") {
                        let rid = row.child_text("id").unwrap_or("<unknown>");
                        let loc = format!("{lid}/{rid}");
                        let mut prev_col: i64 = -1;
                        let mut order_flagged = false;
                        let mut intervals: Vec<(i64, i64, String, String, String)> = Vec::new();

                        for ch in &row.children {
                            if !PRINTABLE_TAGS.contains(&ch.tag.as_str()) {
                                continue;
                            }
                            let props = props_map(ch);
                            let Some(col) = props.get("column").and_then(|s| s.trim().parse::<i64>().ok()) else {
                                continue;
                            };
                            let Some(plen) = props.get("printLength").and_then(|s| s.trim().parse::<i64>().ok()) else {
                                continue;
                            };
                            if col <= 0 || plen <= 0 {
                                continue;
                            }

                            let label = element_label(&ch.tag, &props);
                            let cond = props.get("printCondition").map(|s| s.trim().to_string()).unwrap_or_default();

                            if col < prev_col && !order_flagged {
                                add_diag(
                                    &mut diags,
                                    "RPD009",
                                    DiagnosticSeverity::Warning,
                                    &loc,
                                    format!(
                                        "XML element order out of left-to-right column sequence ({} {:?} at col={} < prev={}).",
                                        ch.tag, label, col, prev_col
                                    ),
                                );
                                order_flagged = true;
                            }
                            if col > prev_col {
                                prev_col = col;
                            }

                            let end_col = col + plen - 1;
                            if end_col > page_width {
                                add_diag(
                                    &mut diags,
                                    "RPD005",
                                    DiagnosticSeverity::Error,
                                    &loc,
                                    format!(
                                        "{} {:?} spans [{}..{}] exceeding pageWidth={}.",
                                        ch.tag, label, col, end_col, page_width
                                    ),
                                );
                            }

                            if ch.tag == "text" {
                                if let Some(txt) = props.get("text") {
                                    let tlen = txt.chars().count() as i64;
                                    if !txt.is_empty() && tlen > plen {
                                        add_diag(
                                            &mut diags,
                                            "RPD008",
                                            DiagnosticSeverity::Warning,
                                            &loc,
                                            format!(
                                                "<text> {:?} length {} exceeds printLength={}.",
                                                txt, tlen, plen
                                            ),
                                        );
                                    }
                                }
                            } else if ch.tag == "field" {
                                let pe = props.get("printExpression").map(|s| s.trim()).unwrap_or("");
                                if pe.len() >= 2
                                    && pe.starts_with('"')
                                    && pe.ends_with('"')
                                    && !pe[1..pe.len() - 1].contains('"')
                                {
                                    let lit = &pe[1..pe.len() - 1];
                                    let lit_len = lit.chars().count() as i64;
                                    if lit_len > plen {
                                        add_diag(
                                            &mut diags,
                                            "RPD008",
                                            DiagnosticSeverity::Warning,
                                            &loc,
                                            format!(
                                                "String literal {:?} length {} exceeds printLength={}.",
                                                lit, lit_len, plen
                                            ),
                                        );
                                    }
                                } else if let Some(dlen) = props.get("dataLength").and_then(|s| s.trim().parse::<i64>().ok()) {
                                    if dlen > 0 && plen < dlen {
                                        let disp = if pe.is_empty() { label.as_str() } else { pe };
                                        add_diag(
                                            &mut diags,
                                            "RPD008",
                                            DiagnosticSeverity::Warning,
                                            &loc,
                                            format!(
                                                "Field {:?} has printLength={} < dataLength={}.",
                                                disp, plen, dlen
                                            ),
                                        );
                                    }
                                }
                            }

                            intervals.push((col, end_col, ch.tag.clone(), label, cond));
                        }

                        intervals.sort_by_key(|x| (x.0, x.1));
                        for i in 0..intervals.len() {
                            let a = &intervals[i];
                            for b in intervals.iter().skip(i + 1) {
                                if b.0 > a.1 {
                                    break;
                                }
                                if !(!a.4.is_empty() && !b.4.is_empty() && a.4 != b.4) {
                                    add_diag(
                                        &mut diags,
                                        "RPD005",
                                        DiagnosticSeverity::Error,
                                        &loc,
                                        format!(
                                            "Column overlap: {} {:?} [{}..{}] overlaps {} {:?} [{}..{}].",
                                            a.2, a.3, a.0, a.1, b.2, b.3, b.0, b.1
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(rpt) = rpt_path {
        if !pers_files.is_empty() {
            check_rpt_parity(rpt, &pers_inputfields, &mut diags);
        }
    }

    let error_count = diags.iter().filter(|d| d.severity == DiagnosticSeverity::Error).count();
    let warning_count = diags.iter().filter(|d| d.severity == DiagnosticSeverity::Warning).count();
    let failed = error_count > 0 || (strict && warning_count > 0);
    Ok(ReportPersValidationReport {
        status: if failed { "FAIL" } else { "PASS" }.to_string(),
        target: target.to_string_lossy().to_string(),
        report_code,
        error_count,
        warning_count,
        diagnostics: diags,
    })
}

pub fn pack_report_pers(
    src_dir: &Path,
    out_zip: Option<&Path>,
    skip_validate: bool,
    strict: bool,
) -> Result<PackResult, ReportPersError> {
    if !src_dir.is_dir() {
        return Err(ReportPersError::InvalidBundle(format!(
            "pack requires an unpacked directory: {}",
            src_dir.display()
        )));
    }

    if !skip_validate {
        let report = validate_report_pers(src_dir, None, strict)?;
        if report.status != "PASS" {
            return Err(ReportPersError::InvalidBundle(format!(
                "Validation failed for '{}' (errors={}, warnings={}, strict={}). Fix issues or pass --skip-validate.",
                src_dir.display(),
                report.error_count,
                report.warning_count,
                strict
            )));
        }
    }

    let dest: PathBuf = match out_zip {
        Some(p) => p.to_path_buf(),
        None => {
            let parent = src_dir.parent().unwrap_or_else(|| Path::new("."));
            let name = src_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("report_personalization");
            parent.join(format!("{name}.zip"))
        }
    };
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }

    let loaded = load_bundle(src_dir)?;
    let mut entries = Vec::new();
    {
        let out_file = fs::File::create(&dest)?;
        let mut writer = ZipWriter::new(out_file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, bytes) in &loaded.files {
            writer.start_file(rel, options)?;
            writer.write_all(bytes)?;
            entries.push(rel.clone());
        }
        writer.finish()?;
    }

    // Re-read zip to confirm root-level archive & byte-for-byte parity
    let check_file = fs::File::open(&dest)?;
    let mut archive = ZipArchive::new(check_file)?;
    for (rel, expected) in &loaded.files {
        let mut entry = archive.by_name(rel)?;
        let mut actual = Vec::new();
        entry.read_to_end(&mut actual)?;
        if &actual != expected {
            return Err(ReportPersError::InvalidBundle(format!(
                "Parity check failed: byte mismatch for '{}' in {}",
                rel,
                dest.display()
            )));
        }
    }

    Ok(PackResult {
        status: "success".to_string(),
        source_dir: src_dir.to_string_lossy().to_string(),
        output_zip: dest.to_string_lossy().to_string(),
        entry_count: entries.len(),
        entries,
    })
}

pub fn unpack_report_pers(
    zip_path: &Path,
    out_dir: Option<&Path>,
) -> Result<UnpackResult, ReportPersError> {
    if !zip_path.is_file() {
        return Err(ReportPersError::InvalidBundle(format!(
            "ZIP archive does not exist: {}",
            zip_path.display()
        )));
    }
    let loaded = load_bundle(zip_path)?;
    let mut diags = Vec::new();
    check_zip_structure(&loaded.raw_entries, &loaded.files, &mut diags);
    if diags.iter().any(|d| d.severity == DiagnosticSeverity::Error) {
        let msgs: Vec<String> = diags
            .iter()
            .map(|d| format!("[{}] {}", d.code, d.message))
            .collect();
        return Err(ReportPersError::InvalidBundle(format!(
            "Refusing to unpack invalid archive '{}': {}",
            zip_path.display(),
            msgs.join("; ")
        )));
    }

    let dest: PathBuf = match out_dir {
        Some(p) => p.to_path_buf(),
        None => {
            let parent = zip_path.parent().unwrap_or_else(|| Path::new("."));
            let stem = zip_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("report_personalization");
            parent.join(stem)
        }
    };
    fs::create_dir_all(&dest)?;
    let dest_canon = fs::canonicalize(&dest)?;

    let mut entries = Vec::new();
    for (rel, bytes) in &loaded.files {
        let mut target = dest_canon.clone();
        for seg in rel.split('/') {
            if seg.is_empty() || seg == "." || seg == ".." {
                return Err(ReportPersError::InvalidBundle(format!(
                    "Unsafe path segment in archive entry: {rel}"
                )));
            }
            target.push(seg);
        }
        if !target.starts_with(&dest_canon) {
            return Err(ReportPersError::InvalidBundle(format!(
                "Unsafe extraction target outside destination: {rel}"
            )));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, bytes)?;
        entries.push(rel.clone());
    }

    Ok(UnpackResult {
        status: "success".to_string(),
        source_zip: zip_path.to_string_lossy().to_string(),
        output_dir: dest.to_string_lossy().to_string(),
        entry_count: entries.len(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[derive(Default)]
    struct FixtureOpts {
        use_crlf: bool,
        use_bom: bool,
        create_images: bool,
        overlap_active: bool,
        overlap_inactive: bool,
        overlap_cond_diff: bool,
        overflow_width: bool,
        clip_text: bool,
        clip_literal: bool,
        unsorted_xml_order: bool,
        duplicate_inputfield: bool,
        bad_sort_seq: bool,
        cfg_report_from: Option<String>,
    }

    fn build_fixture(root: &Path, opts: FixtureOpts) -> PathBuf {
        let report_code = "txrep040111001";
        let bundle = root.join(report_code);
        fs::create_dir_all(&bundle).unwrap();
        let rfrom = opts.cfg_report_from.as_deref().unwrap_or(report_code);

        let export_cfg = format!(
            "<?xml version=\"1.0\"?>\n<header>\n\t<date>2026-11-30 12:00:00Z</date>\n\t<user>devuser</user>\n\t<version>1.0</version>\n\t<applicationRelease>25</applicationRelease>\n\t<selectionInfo>\n\t\t<FileInfo file=\"${{BSE}}\\tmp\\report_d\\{rfrom}.zip\"/>\n\t\t<reportPersonalization>\n\t\t\t<range reportFrom=\"{rfrom}\" reportTo=\"{rfrom}\"/>\n\t\t\t<level user=\"1\" company=\"0\" demRole=\"0\"/>\n\t\t</reportPersonalization>\n\t</selectionInfo>\n</header>\n"
        );
        fs::write(bundle.join("ExportConfiguration_h"), export_cfg).unwrap();

        let guid = "abc123/xyz";
        let img_xml = format!(
            "<?xml version=\"1.0\"?><images><image guid=\"{guid}\"><pers culv=\"1\" cpac=\"tx\" cmod=\"rep\" crep=\"040111001\" udrc=\"devuser\" vari=\"\"/></image></images>"
        );
        fs::write(bundle.join("report_images.xml"), img_xml).unwrap();
        if opts.create_images {
            let img_dir = bundle.join("report_images");
            fs::create_dir_all(&img_dir).unwrap();
            fs::write(img_dir.join("abc123_xyz"), b"PNGDATA").unwrap();
        }

        let seq2 = if opts.bad_sort_seq { "5" } else { "2" };
        let dup = if opts.duplicate_inputfield {
            "<inputfield><properties><property><name>field</name><value>tfgld018.docn</value></property><property><name>sortMode</name><value>ascending</value></property><property><name>sortSequence</name><value>3</value></property></properties></inputfield>"
        } else {
            ""
        };
        let inps = format!(
            "<inputfield><properties><property><name>field</name><value>tfgld018.docn</value></property><property><name>sortMode</name><value>ascending</value></property><property><name>sortSequence</name><value>1</value></property></properties></inputfield>\
             <inputfield><properties><property><name>field</name><value>r.dbcr</value></property><property><name>sortMode</name><value>ascending</value></property><property><name>sortSequence</name><value>{seq2}</value></property></properties></inputfield>\
             <inputfield><properties><property><name>field</name><value>r.leac</value></property><property><name>sortMode</name><value>none</value></property><property><name>sortSequence</name><value>99</value></property></properties></inputfield>{dup}"
        );

        let hdr_col2 = if opts.overlap_active { 15 } else { 20 };
        let hdr_len1 = if opts.clip_text { 5 } else { 16 };
        let lit_len = if opts.clip_literal { 5 } else { 15 };
        let overflow_col = if opts.overflow_width { 125 } else { 110 };

        let f_dept = format!(
            "<text><properties><property><name>text</name><value>Department</value></property><property><name>column</name><value>3</value></property><property><name>printLength</name><value>{hdr_len1}</value></property><property><name>alignment</name><value>centre</value></property></properties></text>"
        );
        let f_acct = format!(
            "<field><properties><property><name>printExpression</name><value>&quot;Account Code&quot;</value></property><property><name>column</name><value>{hdr_col2}</value></property><property><name>printLength</name><value>{lit_len}</value></property><property><name>alignment</name><value>centre</value></property></properties></field>"
        );
        let f_amt = format!(
            "<field><properties><property><name>printExpression</name><value>r.amnt</value></property><property><name>column</name><value>{overflow_col}</value></property><property><name>printLength</name><value>15</value></property><property><name>dataLength</name><value>15</value></property><property><name>alignment</name><value>right</value></property></properties></field>"
        );
        let row_elems = if opts.unsorted_xml_order {
            format!("{f_acct}{f_dept}{f_amt}")
        } else {
            format!("{f_dept}{f_acct}{f_amt}")
        };
        let cond_row = if opts.overlap_cond_diff {
            "<row><id>header.2.3</id><field><properties><property><name>printExpression</name><value>\"A\"</value></property><property><name>column</name><value>10</value></property><property><name>printLength</name><value>10</value></property><property><name>printCondition</name><value>m=1</value></property></properties></field><field><properties><property><name>printExpression</name><value>\"B\"</value></property><property><name>column</name><value>10</value></property><property><name>printLength</name><value>10</value></property><property><name>printCondition</name><value>m=2</value></property></properties></field></row>"
        } else {
            ""
        };
        let inactive_col2 = if opts.overlap_inactive { 5 } else { 20 };

        let mut pers_xml = format!(
            "<?xml version=\"1.0\"?>\n\
            <reportPersonalizations version=\"1.0\" level=\"1\">\n\
            <cpac cpackage=\"tx\"><cmod cmodule=\"rep\"><crep creport=\"040111001\">\n\
            <persFor personalizationFor=\"devuser\" variant=\"\" vari_clab=\"\" vari_desc=\"\">\n\
            <pxml><report>\n\
            <properties><property><name>pageWidth</name><value>132</value></property></properties>\n\
            <inputfields>{inps}</inputfields>\n\
            <layouts>\n\
            <layout pers=\"no\"><id>header.1</id><row><id>header.1.1</id></row></layout>\n\
            <layout pers=\"yes\"><id>header.2</id><row><id>header.2.2</id>{row_elems}</row>{cond_row}</layout>\n\
            <layout pers=\"new\"><id>header.2.1</id><properties><property><name>exprPers</name><value>0</value></property></properties><row><id>header.2.1.1</id><text><properties><property><name>text</name><value>X</value></property><property><name>column</name><value>1</value></property><property><name>printLength</name><value>10</value></property></properties></text><text><properties><property><name>text</name><value>Y</value></property><property><name>column</name><value>{inactive_col2}</value></property><property><name>printLength</name><value>10</value></property></properties></text></row></layout>\n\
            </layouts>\n\
            </report></pxml></persFor></crep></cmod></cpac></reportPersonalizations>\n"
        );
        if opts.use_crlf {
            pers_xml = pers_xml.replace('\n', "\r\n");
        }
        let mut raw = pers_xml.into_bytes();
        if opts.use_bom {
            let mut with_bom = vec![0xEF, 0xBB, 0xBF];
            with_bom.extend_from_slice(&raw);
            raw = with_bom;
        }
        fs::write(bundle.join("report_personalization_user_01"), raw).unwrap();
        bundle
    }

    #[test]
    fn test_clean_validate_pack_unpack_roundtrip() {
        let dir = tempdir().unwrap();
        let bundle = build_fixture(dir.path(), FixtureOpts { create_images: true, ..Default::default() });
        let res = validate_report_pers(&bundle, None, false).unwrap();
        assert_eq!(res.status, "PASS", "{:?}", res.diagnostics);
        assert_eq!(res.error_count, 0);
        assert_eq!(res.warning_count, 0);

        let pack_res = pack_report_pers(&bundle, None, false, false).unwrap();
        let zip_path = PathBuf::from(&pack_res.output_zip);
        assert!(zip_path.is_file());

        let zip_val = validate_report_pers(&zip_path, None, false).unwrap();
        assert_eq!(zip_val.status, "PASS");

        let out_dir = dir.path().join("unpacked");
        unpack_report_pers(&zip_path, Some(&out_dir)).unwrap();
        assert_eq!(
            fs::read(bundle.join("report_personalization_user_01")).unwrap(),
            fs::read(out_dir.join("report_personalization_user_01")).unwrap()
        );
        assert!(out_dir.join("report_images").join("abc123_xyz").is_file());
    }

    #[test]
    fn test_rpd001_to_rpd006_errors() {
        let dir = tempdir().unwrap();

        // RPD003 CRLF + BOM
        let b_crlf = build_fixture(
            &dir.path().join("c3"),
            FixtureOpts { create_images: true, use_crlf: true, use_bom: true, ..Default::default() },
        );
        let r3 = validate_report_pers(&b_crlf, None, false).unwrap();
        assert_eq!(r3.status, "FAIL");
        assert_eq!(r3.diagnostics.iter().filter(|d| d.code == "RPD003").count(), 2);

        // RPD004 missing image
        let b_img = build_fixture(
            &dir.path().join("c4"),
            FixtureOpts { create_images: false, ..Default::default() },
        );
        let r4 = validate_report_pers(&b_img, None, false).unwrap();
        assert!(r4.diagnostics.iter().any(|d| d.code == "RPD004"));

        // RPD005 overlap & overflow
        let b_ov = build_fixture(
            &dir.path().join("c5"),
            FixtureOpts { create_images: true, overlap_active: true, overflow_width: true, ..Default::default() },
        );
        let r5 = validate_report_pers(&b_ov, None, false).unwrap();
        assert_eq!(r5.diagnostics.iter().filter(|d| d.code == "RPD005").count(), 2);

        // RPD005 ignores inactive exprPers="0" & distinct printCondition
        let b_ok = build_fixture(
            &dir.path().join("c5ok"),
            FixtureOpts { create_images: true, overlap_inactive: true, overlap_cond_diff: true, ..Default::default() },
        );
        let r5ok = validate_report_pers(&b_ok, None, false).unwrap();
        assert_eq!(r5ok.status, "PASS", "{:?}", r5ok.diagnostics);

        // RPD006 dup & sort sequence
        let b_dup = build_fixture(
            &dir.path().join("c6"),
            FixtureOpts { create_images: true, duplicate_inputfield: true, bad_sort_seq: true, ..Default::default() },
        );
        let r6 = validate_report_pers(&b_dup, None, false).unwrap();
        assert!(r6.diagnostics.iter().filter(|d| d.code == "RPD006").count() >= 2);
    }

    #[test]
    fn test_rpd002_nested_wrapper_zip() {
        let dir = tempdir().unwrap();
        let bundle = build_fixture(dir.path(), FixtureOpts { create_images: true, ..Default::default() });
        let bad_zip = dir.path().join("wrapped.zip");
        {
            let f = fs::File::create(&bad_zip).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("txrep040111001/ExportConfiguration_h", opts).unwrap();
            zw.write_all(&fs::read(bundle.join("ExportConfiguration_h")).unwrap()).unwrap();
            zw.finish().unwrap();
        }
        let res = validate_report_pers(&bad_zip, None, false).unwrap();
        assert_eq!(res.status, "FAIL");
        assert!(res.diagnostics.iter().any(|d| d.code == "RPD002"));
    }

    #[test]
    fn test_rpd007_rpd008_rpd009_rpd010_rpd011() {
        let dir = tempdir().unwrap();
        let bundle = build_fixture(
            dir.path(),
            FixtureOpts {
                create_images: true,
                clip_text: true,
                clip_literal: true,
                unsorted_xml_order: true,
                cfg_report_from: Some("txrep999999999".to_string()),
                ..Default::default()
            },
        );
        let rpt_ok = dir.path().join("ok.rpt");
        fs::write(
            &rpt_ok,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Report>\
            <InputFields><InputField><fieldname>tfgld018.docn</fieldname><sortSequence>0</sortSequence><sortMode>2</sortMode></InputField>\
            <InputField><fieldname>r.dbcr</fieldname><sortSequence>1</sortSequence><sortMode>2</sortMode></InputField>\
            <InputField><fieldname>r.leac</fieldname><sortSequence>99</sortSequence><sortMode>1</sortMode></InputField></InputFields>\
            <Layouts><Layout><layoutName>header.2</layoutName><rows>0</rows></Layout></Layouts></DR_Report>",
        ).unwrap();

        let res = validate_report_pers(&bundle, Some(&rpt_ok), false).unwrap();
        assert_eq!(res.status, "PASS");
        let codes: HashSet<_> = res.diagnostics.iter().map(|d| d.code.as_str()).collect();
        assert!(codes.contains("RPD008"));
        assert!(codes.contains("RPD009"));
        assert!(codes.contains("RPD010"));
        assert!(codes.contains("RPD011"));

        let res_strict = validate_report_pers(&bundle, Some(&rpt_ok), true).unwrap();
        assert_eq!(res_strict.status, "FAIL");

        let rpt_bad = dir.path().join("bad.rpt");
        fs::write(
            &rpt_bad,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Report>\
            <InputFields><InputField><fieldname>tfgld018.docn</fieldname><sortSequence>0</sortSequence><sortMode>2</sortMode></InputField>\
            <InputField><fieldname>r.leac</fieldname><sortSequence>1</sortSequence><sortMode>2</sortMode></InputField></InputFields>\
            <Layouts><Layout><layoutName>header.2</layoutName><rows>2</rows></Layout></Layouts></DR_Report>",
        ).unwrap();
        let res_bad = validate_report_pers(&bundle, Some(&rpt_bad), false).unwrap();
        assert_eq!(res_bad.status, "FAIL");
        assert!(res_bad.diagnostics.iter().any(|d| d.code == "RPD007"));

        let insp = inspect_report_pers(&bundle, None, true).unwrap();
        assert_eq!(insp.report_code, "txrep040111001");
        assert_eq!(insp.layouts.len(), 1);
    }
}
