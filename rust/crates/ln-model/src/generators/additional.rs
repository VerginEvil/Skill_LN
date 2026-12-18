use serde::{Deserialize, Serialize};

use super::common::{base64_encode, escape_xml_text, opt_text_tag, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdditionalFileSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub keyword1: Option<String>,
    #[serde(default)]
    pub keyword2: Option<String>,
    #[serde(default)]
    pub keyword3: Option<String>,
}

/// Generates standard `<DR_AdditionalFile>` .add XML.
pub fn generate_additional_xml(
    spec: &AdditionalFileSpec,
    application: &str,
    default_version_id: &str,
) -> String {
    let desc = escape_xml_text(spec.description.as_deref().unwrap_or(&spec.code));
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let code = escape_xml_text(&spec.code);
    let content = spec.content.as_deref().unwrap_or("");
    let b64_content = base64_encode(content.as_bytes());
    let kw1 = opt_text_tag("keyword1", spec.keyword1.as_deref());
    let kw2 = opt_text_tag("keyword2", spec.keyword2.as_deref());
    let kw3 = opt_text_tag("keyword3", spec.keyword3.as_deref());
    let version_xml = render_version_xml(None, "", "");

    format!(
        r#"{XML_DECL_STANDARD}<DR_AdditionalFile><description>{desc}</description><versionID>{ver}</versionID><type>additional</type><name>{code}</name>{version_xml}<isEditable>true</isEditable>{kw1}{kw2}{kw3}<includeContent>true</includeContent><FileContent><FileString><position>1</position><base64EncodedString>{b64_content}</base64EncodedString></FileString></FileContent><application>{app}</application></DR_AdditionalFile>"#
    )
}
