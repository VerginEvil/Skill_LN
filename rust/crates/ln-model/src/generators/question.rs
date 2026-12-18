use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default = "default_severity")]
    pub severity: String, // 1 = Info, 2 = Warning, 3 = Error
    #[serde(default = "default_domain")]
    pub domain: String,
    #[serde(default = "default_answer")]
    pub default_answer: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default = "default_language")]
    pub language: usize, // 2 = English
}

fn default_severity() -> String {
    "2".to_string()
}

fn default_domain() -> String {
    "tcyesno".to_string()
}

fn default_answer() -> String {
    "yes".to_string()
}

fn default_language() -> usize {
    2
}

/// Generates standard `<DR_Question>` XML matching Infor LN Studio 10.8.
pub fn generate_question_xml(
    spec: &QuestionSpec,
    application: &str,
    default_version_id: &str,
) -> String {
    let raw_desc = spec.description.as_deref().unwrap_or(&spec.code);
    let desc = escape_xml_text(raw_desc);
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let text = escape_xml_text(spec.text.as_deref().unwrap_or(raw_desc));
    let code = escape_xml_text(&spec.code);
    let severity = escape_xml_text(&spec.severity);
    let dom = escape_xml_text(&spec.domain);
    let def_ans = escape_xml_text(&spec.default_answer);
    let lang = spec.language;
    let version_xml = render_version_xml(None, "", "");

    format!(
        r#"{XML_DECL_STANDARD}<DR_Question><description>{desc}</description><versionID>{ver}</versionID><type>question</type><name>{code}</name>{version_xml}<severity>{severity}</severity><domain>{dom}</domain><defaultAnswer>{def_ans}</defaultAnswer><hasHelp>false</hasHelp><QuestionTranslation><language>{lang}</language><description>{text}</description></QuestionTranslation><application>{app}</application></DR_Question>"#
    )
}
