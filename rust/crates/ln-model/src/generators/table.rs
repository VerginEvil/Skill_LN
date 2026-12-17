use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::datatypes::{is_line_number_column, NativeDatatype};
use super::common::{escape_xml_text, opt_text_tag, render_source_version_xml, render_version_xml};
use super::label::XML_DECL_STANDARD;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColumnRelationshipSpec {
    pub column: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub position: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableFieldSpec {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub label_code: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub native_datatype: Option<u32>,
    #[serde(default)]
    pub display_length: Option<usize>,
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub is_primary_key: Option<bool>,
    #[serde(alias = "unique", default)]
    pub is_unique: Option<bool>,
    #[serde(default)]
    pub is_mandatory: Option<bool>,
    #[serde(default)]
    pub is_nullable: Option<bool>,
    #[serde(default = "default_true")]
    pub active: Option<bool>,
    #[serde(alias = "columnDepth", default)]
    pub column_depth: Option<usize>,
    #[serde(alias = "type", default)]
    pub column_type: Option<String>,
    #[serde(alias = "combined", default)]
    pub combined_columns: Vec<ColumnRelationshipSpec>,
    #[serde(default)]
    pub facets: HashMap<String, String>,
}

impl Default for TableFieldSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: None,
            label_code: None,
            domain: None,
            native_datatype: None,
            display_length: None,
            default_value: None,
            is_primary_key: None,
            is_unique: None,
            is_mandatory: None,
            is_nullable: None,
            active: default_true(),
            column_depth: None,
            column_type: None,
            combined_columns: Vec::new(),
            facets: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexColumnSpec {
    pub column: String,
    #[serde(default = "default_sort")]
    pub sorting_order: String, // "asc" or "desc"
}

fn default_sort() -> String {
    "asc".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexSpec {
    pub id: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub label_code: Option<String>,
    #[serde(default)]
    pub primary_key: Option<bool>,
    #[serde(default)]
    pub unique: Option<bool>,
    #[serde(default = "default_true")]
    pub active: Option<bool>,
    pub columns: Vec<IndexColumnSpec>,
}

fn default_true() -> Option<bool> {
    Some(true)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TableReferenceSpec {
    #[serde(alias = "to_table")]
    pub reference_table: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(alias = "companyField", default)]
    pub company_field: Option<String>,
    #[serde(default)]
    pub delete_rule: Option<String>,
    #[serde(default)]
    pub update_rule: Option<String>,
    #[serde(default)]
    pub multiplicity: Option<String>,
    #[serde(default)]
    pub from_columns: Vec<String>,
    #[serde(default)]
    pub to_columns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TableSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub has_dal: Option<bool>,
    #[serde(default)]
    pub fields: Vec<TableFieldSpec>,
    #[serde(default)]
    pub indices: Vec<IndexSpec>,
    #[serde(default)]
    pub references: Vec<TableReferenceSpec>,
}

/// Generates standard Infor LN Studio 10.8 `<DR_Table>` XML.
pub fn generate_table_xml(
    spec: &TableSpec,
    application: &str,
    default_version_id: &str,
    dal_code: Option<&str>,
    created_time: Option<&str>,
) -> String {
    let now_iso = created_time.unwrap_or("1970-01-01T00:00:00Z");
    let raw_desc = spec.description.as_deref().unwrap_or(&spec.code);
    let raw_ver = spec.version_id.as_deref().unwrap_or(default_version_id);
    let raw_name = &spec.code;

    let desc = escape_xml_text(raw_desc);
    let ver = escape_xml_text(raw_ver);
    let name = escape_xml_text(raw_name);
    let app = escape_xml_text(application);
    let version_xml = render_version_xml(Some(now_iso), "agent", "agent");
    let source_ver_xml = render_source_version_xml(Some(now_iso), "agent", "agent");

    let mut parts = Vec::new();
    parts.push(XML_DECL_STANDARD.to_string());
    parts.push("<DR_Table>".to_string());
    parts.push(format!("<description>{desc}</description>"));
    parts.push(format!("<versionID>{ver}</versionID>"));
    parts.push("<type>table</type>".to_string());
    parts.push(format!("<name>{name}</name>"));
    parts.push(version_xml.clone());
    parts.push(format!("<descriptionReference>{name}</descriptionReference>"));

    // Attachments
    parts.push(format!("<Attachment><type>relnotes</type><name>{name}</name></Attachment>"));
    parts.push(format!("<Attachment><type>techdoc</type><name>{name}</name></Attachment>"));
    for f in &spec.fields {
        let fname = escape_xml_text(&f.name);
        parts.push(format!("<Attachment><type>relnotes</type><name>{name}.{fname}</name></Attachment>"));
        parts.push(format!("<Attachment><type>techdoc</type><name>{name}.{fname}</name></Attachment>"));
    }

    // Indices
    for ind in &spec.indices {
        let idx_id = escape_xml_text(&ind.id);
        let idx_desc = escape_xml_text(ind.description.as_deref().unwrap_or(&ind.id));
        let idx_label = escape_xml_text(ind.label_code.as_deref().unwrap_or(&ind.id));
        let is_pk = if ind.primary_key.unwrap_or(false) { "true" } else { "false" };
        let is_unq = if ind.unique.unwrap_or(false) { "true" } else { "false" };
        let is_act = if ind.active.unwrap_or(true) { "true" } else { "false" };

        let mut idx_cols = String::new();
        for (c_pos, col) in ind.columns.iter().enumerate() {
            idx_cols.push_str(&format!(
                "<IndexColumn><sortingOrder>{}</sortingOrder><column>{}</column><position>{}</position></IndexColumn>",
                escape_xml_text(&col.sorting_order),
                escape_xml_text(&col.column),
                c_pos + 1
            ));
        }

        parts.push(format!(
            "<Index><descriptionReference>{idx_label}</descriptionReference><description>{idx_desc}</description>{idx_cols}<isActive>{is_act}</isActive><isPrimaryKey>{is_pk}</isPrimaryKey><isUnique>{is_unq}</isUnique><name>{idx_id}</name></Index>"
        ));
    }

    // Table Relationships
    for r in &spec.references {
        let to_tbl = escape_xml_text(&r.reference_table);
        let default_rel = format!("ref_{}", r.reference_table);
        let rel_name = escape_xml_text(r.name.as_deref().unwrap_or(&default_rel));
        let del_rule = escape_xml_text(r.delete_rule.as_deref().unwrap_or("not_delete_restricted"));
        let upd_rule = escape_xml_text(r.update_rule.as_deref().unwrap_or("restrict"));
        let mult = escape_xml_text(r.multiplicity.as_deref().unwrap_or("one_to_many"));

        let mut col_rels = String::new();
        for (from_c, to_c) in r.from_columns.iter().zip(r.to_columns.iter()) {
            col_rels.push_str(&format!(
                "<TableRelationshipColumn><to>{}</to><from>{}</from></TableRelationshipColumn>",
                escape_xml_text(to_c),
                escape_xml_text(from_c)
            ));
        }

        let company_xml = opt_text_tag("companyField", r.company_field.as_deref());
        parts.push(format!(
            "<TableRelationship>{company_xml}<toTable>{to_tbl}</toTable>{col_rels}<deleteRule>{del_rule}</deleteRule><updateRule>{upd_rule}</updateRule><referentialIntegrityCheck>true</referentialIntegrityCheck><multiplicity>{mult}</multiplicity><type>association</type><name>{rel_name}</name></TableRelationship>"
        ));
    }

    // Columns
    for (pos, f) in spec.fields.iter().enumerate() {
        let fname = escape_xml_text(&f.name);
        let fdesc = escape_xml_text(f.description.as_deref().unwrap_or(&f.name));
        let default_flabel = format!("{raw_name}.{}", f.name);
        let flabel = escape_xml_text(f.label_code.as_deref().unwrap_or(&default_flabel));
        let c_null = if f.is_nullable.unwrap_or(false) { "true" } else { "false" };
        let c_act = if f.active.unwrap_or(true) { "true" } else { "false" };
        let pk_xml = match f.is_primary_key {
            Some(pk) => format!("<isPrimaryKey>{}</isPrimaryKey>", if pk { "true" } else { "false" }),
            None => String::new(),
        };
        let unq_xml = match f.is_unique {
            Some(unq) => format!("<isUnique>{}</isUnique>", if unq { "true" } else { "false" }),
            None => String::new(),
        };
        let col_depth = f.column_depth.unwrap_or(0);

        // Enforce Line Number Non-Mandatory Rule (TBL003 / ADR 0017)
        let is_mand = if let Some(m) = f.is_mandatory {
            if m { "true" } else { "false" }
        } else {
            let _ = is_line_number_column(&f.name);
            "false"
        };

        let def_val_tag = if let Some(ref d) = f.default_value {
            format!("<defaultValue>{}</defaultValue>", escape_xml_text(d))
        } else {
            String::new()
        };

        let raw_domain = f.domain.as_deref().unwrap_or("tcdsca");
        let c_domain = escape_xml_text(raw_domain);
        let dt_code = f.native_datatype.unwrap_or_else(|| {
            NativeDatatype::from_str_hint(raw_domain).as_u32()
        });

        let mut facets_xml = String::new();
        let mut sorted_facets: Vec<(&String, &String)> = f.facets.iter().collect();
        sorted_facets.sort_by_key(|(k, _)| *k);
        for (ftype, fval) in sorted_facets {
            facets_xml.push_str(&format!(
                "<Facet><value>{}</value><type>{}</type></Facet>",
                escape_xml_text(fval),
                escape_xml_text(ftype)
            ));
        }
        if let Some(dlen) = f.display_length {
            let ftype = if matches!(dt_code, 3 | 5 | 7) { "totalDigits" } else { "maxLength" };
            if !f.facets.contains_key(ftype) {
                facets_xml.push_str(&format!("<Facet><value>{dlen}</value><type>{ftype}</type></Facet>"));
            }
        }

        let mut col_rels_xml = String::new();
        for (cr_idx, cr) in f.combined_columns.iter().enumerate() {
            let cr_col = escape_xml_text(&cr.column);
            let cr_desc = escape_xml_text(cr.description.as_deref().unwrap_or(&cr.column));
            let cr_pos = cr.position.unwrap_or(cr_idx + 1);
            col_rels_xml.push_str(&format!(
                "<ColumnRelationship><column>{cr_col}</column><description>{cr_desc}</description><position>{cr_pos}</position></ColumnRelationship>"
            ));
        }
        let col_type = escape_xml_text(
            f.column_type
                .as_deref()
                .unwrap_or(if f.combined_columns.is_empty() { "simple" } else { "combined" }),
        );

        parts.push(format!(
            "<Column><descriptionReference>{flabel}</descriptionReference><description>{fdesc}</description><additionalInstructions>columnDepth:{col_depth}</additionalInstructions>{col_rels_xml}{pk_xml}{unq_xml}<isNullable>{c_null}</isNullable><isActive>{c_act}</isActive><isMandatory>{is_mand}</isMandatory>{def_val_tag}<position>{}</position><datatype>{facets_xml}<nativeDatatype>{dt_code}</nativeDatatype><name>{c_domain}</name></datatype><type>{col_type}</type><name>{fname}</name></Column>",
            pos + 1
        ));
    }

    // Documentation
    parts.push("<documentation/>".to_string());

    // Embedded DAL script (optional when has_dal == Some(false))
    if spec.has_dal != Some(false) || dal_code.is_some() {
        let dal_script = if let Some(dal) = dal_code {
            dal.to_string()
        } else {
            format!(
                "|*******************************************************************************\n\
                |* {raw_name}  {raw_ver}\n\
                |* {raw_desc}\n\
                |* Script Type: DAL\n\
                |*******************************************************************************\n\n\
                #include <bic_dal2>\n\n\
                table t{raw_name}\n\n\
                function extern boolean method.is.allowed(long i.method)\n\
                {{\n\
                \ton case i.method\n\
                \tcase DAL_NEW:\n\
                \t\tbreak\n\
                \tcase DAL_UPDATE:\n\
                \t\tbreak\n\
                \tcase DAL_DESTROY:\n\
                \t\tbreak\n\
                \tendcase\n\
                \treturn(true)\n\
                }}\n"
            )
        };

        let escaped_dal = escape_xml_text(&dal_script);

        parts.push(format!(
            "<DR_Module><description>{desc}</description><versionID>{ver}</versionID><type>library</type><name>{name}</name>{version_xml}<Source>{source_ver_xml}<sourceVersionID>{ver}</sourceVersionID><sourceObjectID>1</sourceObjectID><expression>{escaped_dal}</expression><expressionLanguageType>Baan4C</expressionLanguageType><sourceType>2</sourceType><sourceDescription>{desc}</sourceDescription><sourceName>{name}</sourceName></Source><documentation/><Attachment><type>techdoc</type><name>{name}</name></Attachment><application>{app}</application></DR_Module>"
        ));
    }

    parts.push(format!("<application>{app}</application>"));
    parts.push("</DR_Table>".to_string());

    parts.join("")
}
