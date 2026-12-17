use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, opt_text_tag, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuChoiceSpec {
    #[serde(default = "default_choice_pos")]
    pub position: usize,
    #[serde(alias = "type", default = "default_choice_type")]
    pub choice_type: String, // "session" (1), "menu" (2), "query" (3), "shell" (4), "separator" (5), or numeric
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(alias = "descriptionReference", default)]
    pub description_reference: Option<String>,
    #[serde(alias = "filterLibrary", default)]
    pub filter_library: Option<String>,
    #[serde(alias = "filterFunction", default)]
    pub filter_function: Option<String>,
    #[serde(alias = "initialHidden", default)]
    pub initial_hidden: Option<bool>,
    #[serde(alias = "isActive", default)]
    pub is_active: Option<bool>,
    #[serde(alias = "processInfo", default)]
    pub process_info: Option<String>,
    #[serde(alias = "descriptionIsLinked", default)]
    pub description_is_linked: Option<bool>,
}

impl Default for MenuChoiceSpec {
    fn default() -> Self {
        Self {
            position: default_choice_pos(),
            choice_type: default_choice_type(),
            target: String::new(),
            description: None,
            description_reference: None,
            filter_library: None,
            filter_function: None,
            initial_hidden: None,
            is_active: None,
            process_info: None,
            description_is_linked: None,
        }
    }
}

fn default_choice_pos() -> usize {
    10
}

fn default_choice_type() -> String {
    "session".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MenuSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub choices: Vec<MenuChoiceSpec>,
}

fn map_menu_choice_type(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    match low.as_str() {
        "session" | "1" => "1".to_string(),
        "menu" | "submenu" | "2" => "2".to_string(),
        "query" | "easy_sql" | "3" => "3".to_string(),
        "shell" | "program" | "command" | "4" => "4".to_string(),
        "separator" | "5" => "5".to_string(),
        other if other.chars().all(|c| c.is_ascii_digit()) && !other.is_empty() => other.to_string(),
        _ => "2".to_string(),
    }
}

/// Generates standard `<DR_Menu>` XML matching Infor LN Studio 10.8.
pub fn generate_menu_xml(
    spec: &MenuSpec,
    application: &str,
    default_version_id: &str,
    created_time: Option<&str>,
) -> String {
    let now_iso = created_time.unwrap_or("1970-01-01T00:00:00Z");
    let desc = escape_xml_text(spec.description.as_deref().unwrap_or(&spec.code));
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_version_id));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(application));
    let code = escape_xml_text(&spec.code);
    let version_xml = render_version_xml(Some(now_iso), "", "agent");

    let mut choices_xml = String::new();
    for ch in &spec.choices {
        let ch_pos = ch.position;
        let ch_type = map_menu_choice_type(&ch.choice_type);
        let ch_target = escape_xml_text(&ch.target);
        let ch_desc = escape_xml_text(ch.description.as_deref().unwrap_or(&ch.target));
        let ch_dref = opt_text_tag("descriptionReference", ch.description_reference.as_deref());
        let ch_ih = if ch.initial_hidden.unwrap_or(false) { "true" } else { "false" };
        let ch_ff = opt_text_tag("filterFunction", ch.filter_function.as_deref());
        let ch_fl = opt_text_tag("filterLibrary", ch.filter_library.as_deref());
        let ch_act = if ch.is_active.unwrap_or(true) { "true" } else { "false" };
        let ch_proc = opt_text_tag("processInfo", ch.process_info.as_deref());
        let ch_linked = if ch.description_is_linked.unwrap_or(true) { "true" } else { "false" };

        choices_xml.push_str(&format!(
            "<MenuChoice>{ch_dref}<description>{ch_desc}</description><initialHidden>{ch_ih}</initialHidden>{ch_ff}{ch_fl}<isActive>{ch_act}</isActive>{ch_proc}<menuFieldName>{ch_target}</menuFieldName><menuFieldType>{ch_type}</menuFieldType><descriptionIsLinked>{ch_linked}</descriptionIsLinked><position>{ch_pos}</position></MenuChoice>"
        ));
    }

    format!(
        r#"{XML_DECL_STANDARD}<DR_Menu><description>{desc}</description><versionID>{ver}</versionID><type>menu</type><name>{code}</name>{version_xml}<descriptionReference>{code}</descriptionReference>{choices_xml}<Attachment><type>relnotes</type><name>{code}</name></Attachment><Attachment><type>techdoc</type><name>{code}</name></Attachment><documentation/><application>{app}</application></DR_Menu>"#,
    )
}
