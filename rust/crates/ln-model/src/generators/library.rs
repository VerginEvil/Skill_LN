use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, render_source_version_xml, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModuleRelationshipSpec {
    #[serde(alias = "moduleName")]
    pub module_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub position: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibrarySpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(alias = "type", default = "default_lib_type")]
    pub library_type: String, // "dll", "table_extension", "session_extension"
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub additional_constraints: Option<String>,
    #[serde(default)]
    pub module_relationships: Vec<ModuleRelationshipSpec>,
    #[serde(default)]
    pub script: Option<String>,
}

impl Default for LibrarySpec {
    fn default() -> Self {
        Self {
            code: String::new(),
            description: None,
            library_type: default_lib_type(),
            target: None,
            version_id: None,
            application: None,
            source_type: None,
            keyword: None,
            additional_constraints: None,
            module_relationships: Vec::new(),
            script: None,
        }
    }
}

fn default_lib_type() -> String {
    "dll".to_string()
}

/// Generates standard `<DR_Module>` .lib XML for DLL, ess, or est.
pub fn generate_library_xml(
    spec: &LibrarySpec,
    application: &str,
    default_version_id: &str,
    created_time: Option<&str>,
) -> String {
    let now_iso = created_time.unwrap_or("1970-01-01T00:00:00Z");
    let raw_code = &spec.code;
    let desc = escape_xml_text(spec.description.as_deref().unwrap_or(raw_code));
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let code = escape_xml_text(raw_code);
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let l_type = spec.library_type.to_lowercase();
    let default_st = if l_type == "session_extension" { "8" } else { "6" };
    let source_type = escape_xml_text(spec.source_type.as_deref().unwrap_or(default_st));

    let script_code = if let Some(ref s) = spec.script {
        s.clone()
    } else {
        format!("| DLL: {raw_code}\nfunction extern long {raw_code}.init()\n{{\n\treturn(0)\n}}\n")
    };

    let escaped_script = escape_xml_text(&script_code);

    let mut attachments = format!("<Attachment><type>techdoc</type><name>{code}</name></Attachment>");
    if l_type != "session_extension" {
        attachments = format!("<Attachment><type>relnotes</type><name>{code}</name></Attachment>{attachments}");
    }

    let extra_constraints = if l_type != "session_extension" {
        let constraints = escape_xml_text(spec.additional_constraints.as_deref().unwrap_or("2610"));
        let kw = escape_xml_text(spec.keyword.as_deref().unwrap_or("||"));
        format!("<additionalConstraints>{constraints}</additionalConstraints><additionalInstructions/><keyword>{kw}</keyword>")
    } else {
        String::new()
    };

    let version_xml = render_version_xml(Some(now_iso), "agent", "agent");
    let source_ver_xml = render_source_version_xml(Some(now_iso), "agent", "agent");

    let mut mod_rels_xml = String::new();
    for (idx, rel) in spec.module_relationships.iter().enumerate() {
        let r_mod = escape_xml_text(&rel.module_name);
        let r_desc = escape_xml_text(rel.description.as_deref().unwrap_or(&rel.module_name));
        let r_pos = rel.position.unwrap_or(idx + 1);
        mod_rels_xml.push_str(&format!(
            "<ModuleRelationship><moduleName>{r_mod}</moduleName><position>{r_pos}</position><description>{r_desc}</description><documentation/><versionID>{ver}</versionID>{version_xml}</ModuleRelationship>"
        ));
    }

    format!(
        r#"{XML_DECL_STANDARD}<DR_Module><description>{desc}</description><versionID>{ver}</versionID><type>library</type><name>{code}</name>{version_xml}{mod_rels_xml}<Source>{source_ver_xml}<sourceVersionID>{ver}</sourceVersionID><sourceObjectID>1</sourceObjectID><expression>{escaped_script}</expression><expressionLanguageType>Baan4C</expressionLanguageType><sourceType>{source_type}</sourceType><sourceDescription>{desc}</sourceDescription><sourceName>{code}</sourceName></Source><documentation/>{attachments}{extra_constraints}<application>{app}</application></DR_Module>"#,
    )
}
