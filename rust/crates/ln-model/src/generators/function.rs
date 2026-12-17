use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, render_source_version_xml, render_version_xml, wrap_cdata};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub script: Option<String>,
}

/// Generates standard `<DR_Module>` .fnc XML for an Include Function.
pub fn generate_function_xml(
    spec: &FunctionSpec,
    application: &str,
    default_version_id: &str,
) -> String {
    let raw_code = &spec.code;
    let desc = escape_xml_text(spec.description.as_deref().unwrap_or(raw_code));
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let code = escape_xml_text(raw_code);
    let default_script = format!("| Function: {raw_code}\nfunction extern void {raw_code}_init()\n{{\n}}\n");
    let script = spec.script.as_deref().unwrap_or(&default_script);
    let cdata_script = wrap_cdata(script);
    let version_xml = render_version_xml(None, "agent", "agent");
    let source_ver_xml = render_source_version_xml(None, "agent", "agent");

    format!(
        r#"{XML_DECL_STANDARD}<DR_Module><description>{desc}</description><versionID>{ver}</versionID><type>function</type><name>{code}</name>{version_xml}<Source>{source_ver_xml}<sourceVersionID>{ver}</sourceVersionID><sourceObjectID>1</sourceObjectID><expression>{cdata_script}</expression><expressionLanguageType>Baan4C</expressionLanguageType><sourceType>6</sourceType><sourceDescription>{desc}</sourceDescription><sourceName>{code}</sourceName></Source><documentation/><Attachment><type>techdoc</type><name>{code}</name></Attachment><application>{app}</application></DR_Module>"#
    )
}
