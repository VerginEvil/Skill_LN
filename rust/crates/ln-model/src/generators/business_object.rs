use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, opt_text_tag, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessObjectSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(alias = "typeOfBusinessObject", default = "default_bo_type")]
    pub type_of_business_object: String, // "document", "master"
    #[serde(alias = "schemaVersion", default = "default_schema_ver")]
    pub schema_version: String,
    #[serde(default)]
    pub documentation: Option<String>,
    #[serde(alias = "additionalProperties", default)]
    pub additional_properties: Option<String>,
    #[serde(alias = "maintainedInStudio", default)]
    pub maintained_in_studio: Option<bool>,
    #[serde(alias = "descriptionReference", default)]
    pub description_reference: Option<String>,
}

impl Default for BusinessObjectSpec {
    fn default() -> Self {
        Self {
            code: String::new(),
            description: None,
            version_id: None,
            application: None,
            type_of_business_object: default_bo_type(),
            schema_version: default_schema_ver(),
            documentation: None,
            additional_properties: None,
            maintained_in_studio: None,
            description_reference: None,
        }
    }
}

fn default_bo_type() -> String {
    "document".to_string()
}

fn default_schema_ver() -> String {
    "1.0".to_string()
}

/// Generates standard `<DR_BusinessObject>` .bus XML matching Infor LN Studio 10.8.
pub fn generate_business_object_xml(
    spec: &BusinessObjectSpec,
    application: &str,
    default_version_id: &str,
    created_time: Option<&str>,
) -> String {
    let now_iso = created_time.unwrap_or("1970-01-01T00:00:00Z");
    let desc = escape_xml_text(spec.description.as_deref().unwrap_or(&spec.code));
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let code = escape_xml_text(&spec.code);
    let dref = escape_xml_text(spec.description_reference.as_deref().unwrap_or(&spec.code));
    let lower_name = escape_xml_text(&spec.code.to_lowercase());
    let bo_type = escape_xml_text(&spec.type_of_business_object);
    let schema_ver = escape_xml_text(&spec.schema_version);
    let doc_tag = opt_text_tag("documentation", spec.documentation.as_deref());
    let maintained = if spec.maintained_in_studio.unwrap_or(true) { "true" } else { "false" };
    let add_props_tag = if let Some(ref ap) = spec.additional_properties {
        format!("<additionalProperties>{}</additionalProperties>", escape_xml_text(ap))
    } else {
        String::new()
    };
    let version_xml = render_version_xml(Some(now_iso), "agent", "agent");

    format!(
        r#"{XML_DECL_STANDARD}<DR_BusinessObject><description>{desc}</description><versionID>{ver}</versionID><type>businessobject</type><name>{code}</name>{version_xml}<descriptionReference>{dref}</descriptionReference>{doc_tag}<application>{app}</application><businessObject>{code}</businessObject><maintainedInStudio>{maintained}</maintainedInStudio><typeOfBusinessObject>{bo_type}</typeOfBusinessObject><lowerCaseBusinessObjectName>{lower_name}</lowerCaseBusinessObjectName><schemaVersion>{schema_ver}</schemaVersion>{add_props_tag}</DR_BusinessObject>"#,
    )
}
