use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, opt_text_tag, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EnumItem {
    pub name: String,
    pub description: String,
    pub position: usize,
    #[serde(default)]
    pub label_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainSpec {
    pub name: String,
    pub description: String,
    #[serde(default = "default_datatype")]
    pub native_datatype: u32,
    #[serde(alias = "length", default = "default_length")]
    pub display_length: usize,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub enums: Vec<EnumItem>,
    #[serde(default)]
    pub facets: HashMap<String, String>,
    #[serde(alias = "totalDigits", default)]
    pub total_digits: Option<usize>,
    #[serde(alias = "fractionDigits", default)]
    pub fraction_digits: Option<usize>,
    #[serde(alias = "maxLength", default)]
    pub max_length: Option<usize>,
    #[serde(alias = "minLength", default)]
    pub min_length: Option<usize>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(alias = "rangeMessage", default)]
    pub range_message: Option<String>,
    #[serde(alias = "displayFormat", default)]
    pub display_format: Option<String>,
    #[serde(alias = "internalFormat", default)]
    pub internal_format: Option<String>,
    #[serde(default)]
    pub alignment: Option<u32>,
    #[serde(default)]
    pub conversion: Option<u32>,
    #[serde(alias = "roundingMethod", default)]
    pub rounding_method: Option<u32>,
    #[serde(alias = "divideFactor", default)]
    pub divide_factor: Option<u32>,
}

impl Default for DomainSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            native_datatype: default_datatype(),
            display_length: default_length(),
            version_id: None,
            application: None,
            enums: Vec::new(),
            facets: HashMap::new(),
            total_digits: None,
            fraction_digits: None,
            max_length: None,
            min_length: None,
            range: None,
            range_message: None,
            display_format: None,
            internal_format: None,
            alignment: None,
            conversion: None,
            rounding_method: None,
            divide_factor: None,
        }
    }
}

fn default_datatype() -> u32 {
    7 // Enum
}

fn default_length() -> usize {
    20
}

/// Generates production-grade `<DR_Domain>` XML matching Infor LN Studio 10.8.
pub fn generate_domain_xml(spec: &DomainSpec, default_ver: &str, default_app: &str) -> String {
    let ver = escape_xml_text(spec.version_id.as_deref().unwrap_or(default_ver));
    let app = escape_xml_text(spec.application.as_deref().unwrap_or(default_app));
    let desc = escape_xml_text(&spec.description);
    let name = escape_xml_text(&spec.name);
    let version_xml = render_version_xml(None, "", "");

    let mut enums_xml = String::new();
    for e in &spec.enums {
        let e_ref = escape_xml_text(
            e.label_code
                .as_deref()
                .unwrap_or(&format!("{}{:03}", spec.name, e.position)),
        );
        let e_desc = escape_xml_text(&e.description);
        let e_name = escape_xml_text(&e.name);
        enums_xml.push_str(&format!(
            "<Enumeration><descriptionReference>{e_ref}</descriptionReference><description>{e_desc}</description><name>{e_name}</name><position>{}</position></Enumeration>",
            e.position
        ));
    }

    let mut facets_xml = String::new();
    let mut emitted_facets = std::collections::HashSet::new();
    if spec.native_datatype == 7 {
        let tot = spec
            .total_digits
            .map(|v| v.to_string())
            .or_else(|| spec.facets.get("totalDigits").cloned())
            .unwrap_or_else(|| "20".to_string());
        facets_xml.push_str(&format!("<Facet><value>{}</value><type>totalDigits</type></Facet>", escape_xml_text(&tot)));
        emitted_facets.insert("totalDigits");
    } else if spec.native_datatype == 3 || spec.native_datatype == 5 {
        let tot = spec
            .total_digits
            .map(|v| v.to_string())
            .or_else(|| spec.facets.get("totalDigits").cloned())
            .or_else(|| spec.max_length.map(|v| v.to_string()))
            .or_else(|| spec.facets.get("maxLength").cloned())
            .unwrap_or_else(|| spec.display_length.to_string());
        facets_xml.push_str(&format!("<Facet><value>{}</value><type>totalDigits</type></Facet>", escape_xml_text(&tot)));
        emitted_facets.insert("totalDigits");
        if spec.native_datatype == 5 || spec.fraction_digits.is_some() || spec.facets.contains_key("fractionDigits") {
            let frac = spec
                .fraction_digits
                .map(|v| v.to_string())
                .or_else(|| spec.facets.get("fractionDigits").cloned())
                .unwrap_or_else(|| "2".to_string());
            facets_xml.push_str(&format!("<Facet><value>{}</value><type>fractionDigits</type></Facet>", escape_xml_text(&frac)));
            emitted_facets.insert("fractionDigits");
        }
    } else {
        let max_l = spec
            .max_length
            .map(|v| v.to_string())
            .or_else(|| spec.facets.get("maxLength").cloned())
            .unwrap_or_else(|| spec.display_length.to_string());
        let min_l = spec
            .min_length
            .map(|v| v.to_string())
            .or_else(|| spec.facets.get("minLength").cloned())
            .unwrap_or_else(|| "1".to_string());
        facets_xml.push_str(&format!(
            "<Facet><value>{}</value><type>maxLength</type></Facet><Facet><value>{}</value><type>minLength</type></Facet>",
            escape_xml_text(&max_l),
            escape_xml_text(&min_l)
        ));
        emitted_facets.insert("maxLength");
        emitted_facets.insert("minLength");
    }

    let mut extra_facets: Vec<(&String, &String)> = spec
        .facets
        .iter()
        .filter(|(k, _)| !emitted_facets.contains(k.as_str()))
        .collect();
    extra_facets.sort_by_key(|(k, _)| *k);
    for (k, v) in extra_facets {
        facets_xml.push_str(&format!(
            "<Facet><value>{}</value><type>{}</type></Facet>",
            escape_xml_text(v),
            escape_xml_text(k)
        ));
    }

    let range_msg_xml = opt_text_tag("rangeMessage", spec.range_message.as_deref());
    let range_xml = opt_text_tag("range", spec.range.as_deref());
    let disp_fmt_xml = opt_text_tag("displayFormat", spec.display_format.as_deref());
    let int_fmt_xml = opt_text_tag("internalFormat", spec.internal_format.as_deref());
    let rounding = spec.rounding_method.unwrap_or(4);
    let divide = spec.divide_factor.unwrap_or(0);
    let is_string_dt = matches!(spec.native_datatype, 6 | 11);
    let conversion = spec.conversion.unwrap_or(if is_string_dt { 1 } else { 4 });
    let alignment = spec.alignment.unwrap_or(if is_string_dt { 1 } else { 5 });

    format!(
        r#"{XML_DECL_STANDARD}<DR_Domain><description>{desc}</description><versionID>{ver}</versionID><type>domain</type><name>{name}</name>{version_xml}<documentation/><Attachment><type>relnotes</type><name>{name}</name></Attachment><Attachment><type>techdoc</type><name>{name}</name></Attachment>{enums_xml}{range_msg_xml}{range_xml}{disp_fmt_xml}<roundingMethod>{rounding}</roundingMethod><divideFactor>{divide}</divideFactor><displayLength>{}</displayLength>{int_fmt_xml}<conversion>{conversion}</conversion><alignment>{alignment}</alignment><application>{app}</application><datatype>{facets_xml}<nativeDatatype>{}</nativeDatatype></datatype></DR_Domain>"#,
        spec.display_length, spec.native_datatype
    )
}
