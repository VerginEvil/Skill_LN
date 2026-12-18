use serde::{Deserialize, Serialize};

use super::common::{escape_xml_text, generate_uuid_v4, render_source_version_xml, render_version_xml};
use super::label::XML_DECL_STANDARD;

pub const STANDARD_COMMANDS: &[(&str, bool, usize)] = &[
    ("start.set", false, 1),
    ("first.view", false, 2),
    ("next.view", false, 3),
    ("prev.view", false, 4),
    ("last.view", false, 5),
    ("def.find", true, 6),
    ("find.data", true, 7),
    ("first.set", true, 8),
    ("next.set", true, 9),
    ("display.set", false, 10),
    ("prev.set", true, 11),
    ("rotate.curr", false, 12),
    ("last.set", true, 13),
    ("add.set", true, 14),
    ("update.db", true, 15),
    ("dupl.occur", true, 16),
    ("recover.set", true, 17),
    ("mark.delete", true, 18),
    ("mark.occur", false, 19),
    ("change.order", false, 20),
    ("modify.set", true, 21),
    ("print.data", false, 23),
    ("create.job", false, 24),
    ("change.frm", true, 25),
    ("first.frm", true, 26),
    ("next.frm", true, 27),
    ("prev.frm", true, 28),
    ("last.frm", true, 29),
    ("resize.frm", false, 31),
    ("cust.grid", false, 32),
    ("cmd.options", false, 33),
    ("zoom", false, 34),
    ("interrupt", false, 35),
    ("end.program", true, 36),
    ("abort.program", true, 37),
    ("text.manager", false, 39),
    ("run.job", false, 40),
    ("global.delete", false, 41),
    ("global.copy", false, 42),
    ("save.defaults", false, 43),
    ("get.defaults", false, 44),
    ("start.chart", false, 45),
    ("start.query", true, 46),
    ("select.all", false, 47),
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionFormFieldSpec {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub label_code: Option<String>,
    #[serde(default)]
    pub mandatory: Option<bool>,
    #[serde(default)]
    pub native_datatype: Option<u32>,
    #[serde(default)]
    pub length: Option<usize>,
    #[serde(default)]
    pub zoom_program: Option<String>,
    #[serde(default)]
    pub zoom_return_field: Option<String>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(alias = "groupID", default)]
    pub group_id: Option<usize>,
    #[serde(alias = "rowScreenPosition", default)]
    pub row: Option<usize>,
    #[serde(alias = "columnScreenPosition", default)]
    pub col: Option<usize>,
    #[serde(alias = "sequenceNumber", default)]
    pub sequence_number: Option<usize>,
    #[serde(alias = "sequenceMode", default)]
    pub sequence_mode: Option<usize>,
    #[serde(alias = "nextField", default)]
    pub next_field: Option<usize>,
    #[serde(alias = "fieldType", default)]
    pub field_type: Option<usize>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(alias = "defaultValue", default)]
    pub default_value: Option<String>,
    #[serde(alias = "displayFormat", default)]
    pub display_format: Option<String>,
    #[serde(alias = "displayFormatLinked", default)]
    pub display_format_linked: Option<bool>,
    #[serde(alias = "overviewSession", default)]
    pub overview_session: Option<bool>,
    #[serde(alias = "detailsSession", default)]
    pub details_session: Option<bool>,
    #[serde(alias = "viewField", default)]
    pub view_field: Option<bool>,
    #[serde(alias = "synchronizedField", default)]
    pub synchronized_field: Option<bool>,
    #[serde(alias = "autoEnableDisable", default)]
    pub auto_enable_disable: Option<bool>,
    #[serde(default)]
    pub hyperlink: Option<bool>,
    #[serde(alias = "echoField", default)]
    pub echo_field: Option<bool>,
    #[serde(alias = "labelPosition", default)]
    pub label_position: Option<usize>,
    #[serde(alias = "fieldAlignment", default)]
    pub field_alignment: Option<usize>,
    #[serde(alias = "labelAlignment", default)]
    pub label_alignment: Option<usize>,
    #[serde(alias = "endXPosition", default)]
    pub end_x_position: Option<usize>,
    #[serde(alias = "columnID", default)]
    pub column_id: Option<usize>,
    #[serde(alias = "displayHeight", default)]
    pub display_height: Option<usize>,
    #[serde(alias = "minimumInputLength", default)]
    pub minimum_input_length: Option<usize>,
    #[serde(default)]
    pub element: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FormCommandSpec {
    pub name: String,
    #[serde(default)]
    pub function: Option<String>,
    #[serde(default)]
    pub label_code: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub sequence: Option<String>,
    #[serde(rename = "type", alias = "cmd_type", default)]
    pub cmd_type: Option<String>,
    #[serde(alias = "activationType", default)]
    pub activation_type: Option<String>,
    #[serde(alias = "showAsButton", default)]
    pub show_as_button: Option<bool>,
    #[serde(alias = "showOnMenu", default)]
    pub show_on_menu: Option<bool>,
    #[serde(alias = "defaultcommand", default)]
    pub default_command: Option<bool>,
    #[serde(default)]
    pub shortcut: Option<String>,
    #[serde(default)]
    pub separator: Option<bool>,
    #[serde(alias = "initialHidden", default)]
    pub initial_hidden: Option<bool>,
    #[serde(alias = "commandAvailability", default)]
    pub command_availability: Option<String>,
    #[serde(alias = "multipleExecution", default)]
    pub multiple_execution: Option<bool>,
    #[serde(alias = "saveBeforeExecution", default)]
    pub save_before_execution: Option<bool>,
    #[serde(alias = "refreshParent", default)]
    pub refresh_parent: Option<bool>,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SatelliteSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControllerReportSpec {
    #[serde(alias = "to_report", alias = "toReport")]
    pub code: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(alias = "descriptionReference", default)]
    pub description_reference: Option<String>,
    #[serde(default)]
    pub group: Option<usize>,
    #[serde(default)]
    pub position: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SynchronizedChildSpec {
    #[serde(alias = "to_session", alias = "toSession")]
    pub code: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(alias = "descriptionReference", default)]
    pub description_reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StandardCommandSpec {
    pub name: String,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(alias = "defaultcommand", default)]
    pub default_command: Option<bool>,
    #[serde(alias = "startcommand", default)]
    pub start_command: Option<bool>,
    #[serde(default)]
    pub position: Option<usize>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormGroupSpec {
    #[serde(alias = "groupID", alias = "group_number")]
    pub group_id: usize,
    #[serde(alias = "parentGroup", default)]
    pub parent_group: usize,
    #[serde(alias = "firstChildGroup", default)]
    pub first_child_group: usize,
    #[serde(alias = "nextGroup", default)]
    pub next_group: usize,
    #[serde(alias = "previousGroup", default)]
    pub previous_group: usize,
    #[serde(alias = "firstField", default)]
    pub first_field: usize,
    #[serde(alias = "groupAlignment", default = "default_group_alignment")]
    pub group_alignment: isize,
    #[serde(alias = "groupHeader", default)]
    pub group_header: Option<String>,
    #[serde(alias = "showGroupBox", default)]
    pub show_group_box: Option<bool>,
    #[serde(default)]
    pub level: Option<usize>,
    #[serde(default)]
    pub repeating: Option<bool>,
    #[serde(alias = "virtualGroup", default)]
    pub virtual_group: Option<bool>,
    #[serde(alias = "overviewSession", default)]
    pub overview_session: Option<bool>,
    #[serde(alias = "detailsSession", default)]
    pub details_session: Option<bool>,
    #[serde(alias = "formFormat", default)]
    pub form_format: Option<usize>,
    #[serde(alias = "nrSubGroups", default)]
    pub nr_sub_groups: Option<usize>,
    #[serde(alias = "subGroupOnNewPage", default)]
    pub sub_group_on_new_page: Option<bool>,
    #[serde(alias = "checkBoxesOnly", default)]
    pub check_boxes_only: Option<bool>,
    #[serde(alias = "nextToOtherGroup", default)]
    pub next_to_other_group: Option<bool>,
    #[serde(alias = "parentTable", default)]
    pub parent_table: Option<String>,
    #[serde(alias = "selectionGroup", default)]
    pub selection_group: Option<bool>,
    #[serde(default)]
    pub miscellaneous: Option<usize>,
}

fn default_group_alignment() -> isize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSpec {
    pub code: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default = "default_window_type")]
    pub window_type: usize, // 1 = Dynamic, 2 = Standard, 3 = MMTController, 4 = Dialog
    #[serde(default = "default_sub_type")]
    pub sub_type: usize,    // 1 = Maintain, 2 = Display, 3 = Process, 4 = Print
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub table_description: Option<String>,
    #[serde(default)]
    pub satellites: Vec<SatelliteSpec>,
    #[serde(default)]
    pub reports: Vec<ControllerReportSpec>,
    #[serde(alias = "synchronized_child", default)]
    pub synchronized_children: Vec<SynchronizedChildSpec>,
    #[serde(alias = "groups", default)]
    pub form_groups: Vec<FormGroupSpec>,
    #[serde(default)]
    pub standard_commands: Vec<StandardCommandSpec>,
    #[serde(default)]
    pub form_commands: Vec<FormCommandSpec>,
    #[serde(default)]
    pub fields: Vec<SessionFormFieldSpec>,
    #[serde(default)]
    pub script: Option<String>,
}

impl Default for SessionSpec {
    fn default() -> Self {
        Self {
            code: String::new(),
            description: None,
            version_id: None,
            application: None,
            window_type: default_window_type(),
            sub_type: default_sub_type(),
            table: None,
            table_description: None,
            satellites: Vec::new(),
            reports: Vec::new(),
            synchronized_children: Vec::new(),
            form_groups: Vec::new(),
            standard_commands: Vec::new(),
            form_commands: Vec::new(),
            fields: Vec::new(),
            script: None,
        }
    }
}

fn default_window_type() -> usize {
    2
}

fn default_sub_type() -> usize {
    1
}

pub fn strip_session_pkg_for_field_label(
    label_code: Option<&str>,
    default_label: &str,
    session_pkg: &str,
) -> String {
    match label_code {
        Some(lbl) if !lbl.is_empty() => {
            let pkg_l = session_pkg.to_ascii_lowercase();
            let lbl_l = lbl.to_ascii_lowercase();
            if !pkg_l.is_empty() && lbl_l.starts_with(&pkg_l) {
                lbl[pkg_l.len()..].to_string()
            } else {
                lbl.to_string()
            }
        }
        _ => default_label.to_string(),
    }
}

pub fn generate_form_field_xml_with_pkg(
    f: &SessionFormFieldSpec,
    table_code: &str,
    seq: usize,
    group_id: usize,
    session_pkg: &str,
) -> String {
    let full_name = if table_code.is_empty() || f.name.contains('.') {
        f.name.clone()
    } else {
        format!("{table_code}.{}", f.name)
    };
    let f_lbl = escape_xml_text(&strip_session_pkg_for_field_label(f.label_code.as_deref(), &full_name, session_pkg));
    let full_name_esc = escape_xml_text(&full_name);
    let is_mand = if f.mandatory.unwrap_or(false) { "true" } else { "false" };
    let f_len = f.length.unwrap_or(20);
    let f_dt = f.native_datatype.unwrap_or(6);
    let zoom_prog = escape_xml_text(f.zoom_program.as_deref().unwrap_or(""));
    let zoom_ret = escape_xml_text(f.zoom_return_field.as_deref().unwrap_or(""));
    let zoom_type = if !zoom_prog.is_empty() { "2" } else { "1" };
    let disp_format = escape_xml_text(
        f.display_format
            .as_deref()
            .unwrap_or(if f_dt == 3 { "ZZZZZ9" } else { "" }),
    );
    let format_linked = if f.display_format_linked.unwrap_or(true) { "true" } else { "false" };
    let desc_len = f
        .description
        .as_ref()
        .map(|d| d.chars().count())
        .unwrap_or_else(|| f.name.chars().count());
    let u_id = escape_xml_text(f.uuid.as_deref().unwrap_or(&generate_uuid_v4()));
    let eff_gid = f.group_id.unwrap_or(group_id);
    let eff_row = f.row.unwrap_or(seq);
    let eff_col = f.col.unwrap_or(44);
    let eff_seq = f.sequence_number.unwrap_or(seq);
    let eff_seq_mode = f.sequence_mode.unwrap_or(seq * 10);
    let eff_next = f.next_field.unwrap_or(0);
    let eff_ftype = f.field_type.unwrap_or(2);
    let domain_tag = super::common::opt_text_tag("domain", f.domain.as_deref());
    let def_val_tag = super::common::opt_text_tag("defaultValue", f.default_value.as_deref());
    let ov_ses = if f.overview_session.unwrap_or(true) { "true" } else { "false" };
    let det_ses = if f.details_session.unwrap_or(true) { "true" } else { "false" };
    let view_fld = if f.view_field.unwrap_or(false) { "true" } else { "false" };
    let sync_fld = if f.synchronized_field.unwrap_or(false) { "true" } else { "false" };
    let auto_ed = if f.auto_enable_disable.unwrap_or(false) { "true" } else { "false" };
    let hyper = if f.hyperlink.unwrap_or(false) { "true" } else { "false" };
    let echo = if f.echo_field.unwrap_or(true) { "true" } else { "false" };
    let lbl_pos = f.label_position.unwrap_or(1);
    let fld_align = f.field_alignment.unwrap_or(5);
    let lbl_align = f.label_alignment.unwrap_or(2);
    let end_x = f.end_x_position.unwrap_or(50);
    let col_id = f.column_id.unwrap_or(1);
    let disp_h = f.display_height.unwrap_or(1);
    let min_in = f.minimum_input_length.unwrap_or(0);
    let elem = f.element.unwrap_or(1);

    format!(
        "<FormField><uuid>{u_id}</uuid><textDirection>10</textDirection><fieldAlignment>{fld_align}</fieldAlignment><indexZoomSession>0</indexZoomSession><iconName/><additionalProperties2>0</additionalProperties2><additionalProperties1>1</additionalProperties1><autoEnableDisable>{auto_ed}</autoEnableDisable><behindEnumConstant>0</behindEnumConstant><hyperlink>{hyper}</hyperlink><searchDescription/><constantValueForYes>0</constantValueForYes><viewField>{view_fld}</viewField><displayHeight>{disp_h}</displayHeight><columnID>{col_id}</columnID><endXPosition>{end_x}</endXPosition><parentField>0</parentField><labelHeightOverview>1</labelHeightOverview><labelLengthOverview>999</labelLengthOverview><labelHeightDetail>1</labelHeightDetail><labelLengthDetail>{desc_len}</labelLengthDetail><labelPosition>{lbl_pos}</labelPosition><dependentOnParentField>false</dependentOnParentField><xPositionLabel>1</xPositionLabel><followUpField>0</followUpField><labelAlignment>{lbl_align}</labelAlignment><windowsControl>0</windowsControl><fieldBelowGrid>false</fieldBelowGrid><overviewSession>{ov_ses}</overviewSession><detailsSession>{det_ses}</detailsSession><childFieldsBehind>false</childFieldsBehind><followUp>false</followUp><nextField>{eff_next}</nextField><groupID>{eff_gid}</groupID><synchronizedField>{sync_fld}</synchronizedField>{def_val_tag}<inputReferenceExpression>1</inputReferenceExpression><fieldLabel>{f_lbl}</fieldLabel><languageUnitExpression/><mandatoryInput>{is_mand}</mandatoryInput><sequenceMode>{eff_seq_mode}</sequenceMode><fieldLength>{f_len}</fieldLength><echoField>{echo}</echoField><message/><defaultExpression>false</defaultExpression><zoomReturnField>{zoom_ret}</zoomReturnField><zoomProgram>{zoom_prog}</zoomProgram><zoomType>{zoom_type}</zoomType><startPositionString>1</startPositionString><linkInputDigitsBefore>true</linkInputDigitsBefore><inputDigitsBefore>{f_len}</inputDigitsBefore><linkDisplayDigitsBefore>true</linkDisplayDigitsBefore><displayDigitsBefore>{f_len}</displayDigitsBefore><minimumInputLength>{min_in}</minimumInputLength><displayFormatLinked>{format_linked}</displayFormatLinked><displayFormat>{disp_format}</displayFormat><fieldType>{eff_ftype}</fieldType>{domain_tag}<element>{elem}</element><fieldName>{full_name_esc}</fieldName><rowScreenPosition>{eff_row}</rowScreenPosition><columnScreenPosition>{eff_col}</columnScreenPosition><sequenceNumber>{eff_seq}</sequenceNumber></FormField>"
    )
}

pub fn generate_form_field_xml(
    f: &SessionFormFieldSpec,
    table_code: &str,
    seq: usize,
    group_id: usize,
) -> String {
    generate_form_field_xml_with_pkg(f, table_code, seq, group_id, "")
}

/// Generates standard Infor LN Studio 10.8 `<DR_Controller>` XML.
pub fn generate_session_xml(
    spec: &SessionSpec,
    application: &str,
    default_version_id: &str,
    ui_script_code: Option<&str>,
    created_time: Option<&str>,
) -> String {
    let now_iso = created_time.unwrap_or("1970-01-01T00:00:00Z");
    let raw_desc = spec.description.as_deref().unwrap_or(&spec.code);
    let raw_ver = spec.version_id.as_deref().unwrap_or(default_version_id);
    let raw_app = spec.application.as_deref().unwrap_or(application);
    let raw_code = &spec.code;

    let desc = escape_xml_text(raw_desc);
    let ver = escape_xml_text(raw_ver);
    let app = escape_xml_text(raw_app);
    let code = escape_xml_text(raw_code);
    let version_xml = render_version_xml(Some(now_iso), "agent", "agent");
    let source_ver_xml = render_source_version_xml(Some(now_iso), "agent", "agent");

    let mut parts = Vec::new();
    parts.push(XML_DECL_STANDARD.to_string());
    parts.push("<DR_Controller>".to_string());
    parts.push(format!("<description>{desc}</description>"));
    parts.push(format!("<versionID>{ver}</versionID>"));
    parts.push("<type>session</type>".to_string());
    parts.push(format!("<name>{code}</name>"));
    parts.push(version_xml.clone());
    parts.push(format!("<descriptionReference>{code}</descriptionReference>"));
    parts.push(format!("<windowType>{}</windowType>", spec.window_type));
    parts.push(format!("<subType>{}</subType>", spec.sub_type));

    // Linked Table Relationship
    if let Some(ref tcode) = spec.table {
        let t_esc = escape_xml_text(tcode);
        let t_desc = escape_xml_text(spec.table_description.as_deref().unwrap_or(tcode));
        let index_usage = "<IndexUsage><nrGroupFields>0</nrGroupFields><sequence>0</sequence><active>false</active><position>1</position></IndexUsage>";
        parts.push(format!(
            "<ControllerTableRelationship><showView>false</showView><dynIndexSwitching>1</dynIndexSwitching>{index_usage}<toTable>{t_esc}</toTable><position>1</position><descriptionReference>{t_esc}</descriptionReference><description>{t_desc}</description><name>{t_esc}</name></ControllerTableRelationship>"
        ));
    }

    // Satellites
    for (sat_pos, sat) in spec.satellites.iter().enumerate() {
        let s_code = escape_xml_text(&sat.code);
        let s_desc = escape_xml_text(sat.description.as_deref().unwrap_or(&sat.code));
        parts.push(format!(
            "<ControllerSatelliteRelationship><name>{s_code}</name><description>{s_desc}</description><descriptionReference>{s_code}</descriptionReference><position>{}</position><documentation/><versionID>{ver}</versionID>{version_xml}<toSession>{s_code}</toSession><initialHidden>false</initialHidden></ControllerSatelliteRelationship>",
            sat_pos + 1
        ));
    }

    // Report Relationships
    for (rpt_pos, rpt) in spec.reports.iter().enumerate() {
        let r_code = escape_xml_text(&rpt.code);
        let r_name = escape_xml_text(rpt.name.as_deref().unwrap_or(&rpt.code));
        let r_desc = escape_xml_text(rpt.description.as_deref().unwrap_or(&rpt.code));
        let r_dref = escape_xml_text(rpt.description_reference.as_deref().unwrap_or(&rpt.code));
        let r_grp = rpt.group.unwrap_or(1);
        let r_pos = rpt.position.unwrap_or(rpt_pos + 1);
        parts.push(format!(
            "<ControllerReportRelationship><name>{r_name}</name><description>{r_desc}</description><descriptionReference>{r_dref}</descriptionReference><group>{r_grp}</group><position>{r_pos}</position><documentation/><versionID>{ver}</versionID>{version_xml}<toReport>{r_code}</toReport></ControllerReportRelationship>"
        ));
    }

    // Synchronized Child Relationships
    for child in &spec.synchronized_children {
        let ch_code = escape_xml_text(&child.code);
        let ch_name = escape_xml_text(child.name.as_deref().unwrap_or(&child.code));
        let ch_desc = escape_xml_text(child.description.as_deref().unwrap_or(&child.code));
        let ch_dref = escape_xml_text(child.description_reference.as_deref().unwrap_or(&child.code));
        parts.push(format!(
            "<ControllerSynchronizedChildRelationship><name>{ch_name}</name><description>{ch_desc}</description><descriptionReference>{ch_dref}</descriptionReference><documentation/><versionID>{ver}</versionID>{version_xml}<toSession>{ch_code}</toSession></ControllerSynchronizedChildRelationship>"
        ));
    }

    // UI Methods
    parts.push("<UIMethod><status>allowed</status><description>Webtop Enabled</description><name>webtop</name></UIMethod>".to_string());
    parts.push("<UIMethod><status>notchecked</status><description>Workflow Enabled</description><name>workflow</name></UIMethod>".to_string());

    // Standard Commands (merge configurable overrides with STANDARD_COMMANDS defaults)
    let mut has_default_start_cmd = false;
    for &(cmd_name, default_act, default_pos) in STANDARD_COMMANDS {
        let ov = spec.standard_commands.iter().find(|c| c.name.eq_ignore_ascii_case(cmd_name));
        let is_act = ov.and_then(|c| c.active).unwrap_or(default_act);
        let is_def = ov.and_then(|c| c.default_command).unwrap_or(false);
        let is_start = ov.and_then(|c| c.start_command).unwrap_or(false);
        if is_start {
            has_default_start_cmd = true;
        }
        let pos = ov.and_then(|c| c.position).unwrap_or(default_pos);
        let desc_tag = super::common::opt_text_tag("description", ov.and_then(|c| c.description.as_deref()));
        let act_str = if is_act { "true" } else { "false" };
        let def_str = if is_def { "true" } else { "false" };
        let start_str = if is_start { "true" } else { "false" };
        parts.push(format!(
            "<StandardCommand><active>{act_str}</active><defaultcommand>{def_str}</defaultcommand><startcommand>{start_str}</startcommand><position>{pos}</position>{desc_tag}<name>{cmd_name}</name></StandardCommand>"
        ));
    }
    for (extra_idx, extra) in spec.standard_commands.iter().enumerate() {
        if !STANDARD_COMMANDS.iter().any(|&(n, _, _)| n.eq_ignore_ascii_case(&extra.name)) {
            let act_str = if extra.active.unwrap_or(true) { "true" } else { "false" };
            let def_str = if extra.default_command.unwrap_or(false) { "true" } else { "false" };
            let start_str = if extra.start_command.unwrap_or(false) { "true" } else { "false" };
            if extra.start_command.unwrap_or(false) {
                has_default_start_cmd = true;
            }
            let pos = extra.position.unwrap_or(50 + extra_idx);
            let desc_tag = super::common::opt_text_tag("description", extra.description.as_deref());
            parts.push(format!(
                "<StandardCommand><active>{act_str}</active><defaultcommand>{def_str}</defaultcommand><startcommand>{start_str}</startcommand><position>{pos}</position>{desc_tag}<name>{}</name></StandardCommand>",
                escape_xml_text(&extra.name)
            ));
        }
    }
    parts.push(format!("<defaultStartCommand>{}</defaultStartCommand>", if has_default_start_cmd { "true" } else { "false" }));

    // Form Commands (nested inside <Form> per tde_schema_0640.json)
    let mut form_commands_xml = String::new();
    for cmd in &spec.form_commands {
        let c_name = escape_xml_text(&cmd.name);
        let c_fn = escape_xml_text(cmd.function.as_deref().unwrap_or(&cmd.name));
        let default_lbl = format!("{raw_code}.{}", cmd.name);
        let c_lbl = escape_xml_text(cmd.label_code.as_deref().unwrap_or(&default_lbl));
        let c_desc = escape_xml_text(cmd.description.as_deref().unwrap_or(&cmd.name));
        let c_pos = escape_xml_text(cmd.position.as_deref().unwrap_or("1"));
        let c_seq = escape_xml_text(cmd.sequence.as_deref().unwrap_or("10"));
        let c_type = escape_xml_text(cmd.cmd_type.as_deref().unwrap_or("1"));
        let c_act_type = escape_xml_text(cmd.activation_type.as_deref().unwrap_or("5"));
        let c_def = if cmd.default_command.unwrap_or(false) { "true" } else { "false" };
        let c_shortcut = super::common::opt_text_tag("shortcut", cmd.shortcut.as_deref());
        let c_sep = if cmd.separator.unwrap_or(false) { "true" } else { "false" };
        let c_sab = if cmd.show_as_button.unwrap_or(true) { "true" } else { "false" };
        let c_som = if cmd.show_on_menu.unwrap_or(true) { "true" } else { "false" };
        let c_ih = if cmd.initial_hidden.unwrap_or(false) { "true" } else { "false" };
        let c_avail = escape_xml_text(cmd.command_availability.as_deref().unwrap_or("1"));
        let c_multi = if cmd.multiple_execution.unwrap_or(false) { "true" } else { "false" };
        let c_save = if cmd.save_before_execution.unwrap_or(false) { "true" } else { "false" };
        let c_ref = if cmd.refresh_parent.unwrap_or(false) { "true" } else { "false" };
        let c_cat = escape_xml_text(cmd.category.as_deref().unwrap_or("5"));

        form_commands_xml.push_str(&format!(
            "<FormCommand><name>{c_name}</name><description>{c_desc}</description><descriptionReference>{c_lbl}</descriptionReference><type>{c_type}</type><position>{c_pos}</position><sequence>{c_seq}</sequence><defaultcommand>{c_def}</defaultcommand><activationType>{c_act_type}</activationType><activationName>{c_fn}</activationName><parent>0</parent>{c_shortcut}<separator>{c_sep}</separator><showAsButton>{c_sab}</showAsButton><showOnMenu>{c_som}</showOnMenu><initialHidden>{c_ih}</initialHidden><commandAvailability>{c_avail}</commandAvailability><multipleExecution>{c_multi}</multipleExecution><saveBeforeExecution>{c_save}</saveBeforeExecution><refreshParent>{c_ref}</refreshParent><category>{c_cat}</category></FormCommand>"
        ));
    }

    // Form & Form Fields Layout
    let mut fields_xml = String::new();
    let t_code = spec.table.as_deref().unwrap_or("");
    let ses_pkg = if raw_code.len() >= 2 { &raw_code[..2] } else { "" };
    for (seq, f) in spec.fields.iter().enumerate() {
        fields_xml.push_str(&generate_form_field_xml_with_pkg(f, t_code, seq + 1, 2, ses_pkg));
    }

    let form_groups_xml = if spec.form_groups.is_empty() {
        "<FormGroup><selectionGroup>false</selectionGroup><parentTable/><miscellaneous>0</miscellaneous><nextToOtherGroup>false</nextToOtherGroup><checkBoxesOnly>false</checkBoxesOnly><formFormat>13</formFormat><subGroupOnNewPage>false</subGroupOnNewPage><nrSubGroups>1</nrSubGroups><firstChildGroup>2</firstChildGroup><virtualGroup>true</virtualGroup><groupAlignment>1</groupAlignment><firstField>0</firstField><nextGroup>0</nextGroup><previousGroup>0</previousGroup><parentGroup>0</parentGroup><overviewSession>true</overviewSession><detailsSession>true</detailsSession><showGroupBox>false</showGroupBox><groupHeader/><level>0</level><repeating>false</repeating><groupID>1</groupID></FormGroup><FormGroup><selectionGroup>false</selectionGroup><parentTable/><miscellaneous>0</miscellaneous><nextToOtherGroup>false</nextToOtherGroup><checkBoxesOnly>false</checkBoxesOnly><formFormat>13</formFormat><subGroupOnNewPage>false</subGroupOnNewPage><nrSubGroups>1</nrSubGroups><firstChildGroup>0</firstChildGroup><virtualGroup>false</virtualGroup><groupAlignment>-2</groupAlignment><firstField>10</firstField><nextGroup>3</nextGroup><previousGroup>0</previousGroup><parentGroup>1</parentGroup><overviewSession>true</overviewSession><detailsSession>true</detailsSession><showGroupBox>false</showGroupBox><groupHeader/><level>1</level><repeating>true</repeating><groupID>2</groupID></FormGroup><FormGroup><selectionGroup>false</selectionGroup><parentTable/><miscellaneous>0</miscellaneous><nextToOtherGroup>false</nextToOtherGroup><checkBoxesOnly>false</checkBoxesOnly><formFormat>13</formFormat><subGroupOnNewPage>false</subGroupOnNewPage><nrSubGroups>1</nrSubGroups><firstChildGroup>0</firstChildGroup><virtualGroup>false</virtualGroup><groupAlignment>-3</groupAlignment><firstField>20</firstField><nextGroup>0</nextGroup><previousGroup>2</previousGroup><parentGroup>1</parentGroup><overviewSession>true</overviewSession><detailsSession>true</detailsSession><showGroupBox>false</showGroupBox><groupHeader/><level>1</level><repeating>false</repeating><groupID>3</groupID></FormGroup>".to_string()
    } else {
        let mut g_xml = String::new();
        for g in &spec.form_groups {
            let sel_grp = if g.selection_group.unwrap_or(false) { "true" } else { "false" };
            let p_tbl = super::common::opt_text_tag("parentTable", g.parent_table.as_deref());
            let misc = g.miscellaneous.unwrap_or(0);
            let next_to = if g.next_to_other_group.unwrap_or(false) { "true" } else { "false" };
            let chk_only = if g.check_boxes_only.unwrap_or(false) { "true" } else { "false" };
            let fmt = g.form_format.unwrap_or(13);
            let new_pg = if g.sub_group_on_new_page.unwrap_or(false) { "true" } else { "false" };
            let nr_sub = g.nr_sub_groups.unwrap_or(1);
            let virt = if g.virtual_group.unwrap_or(false) { "true" } else { "false" };
            let ov = if g.overview_session.unwrap_or(true) { "true" } else { "false" };
            let det = if g.details_session.unwrap_or(true) { "true" } else { "false" };
            let box_vis = if g.show_group_box.unwrap_or(false) { "true" } else { "false" };
            let hdr = super::common::opt_text_tag("groupHeader", g.group_header.as_deref());
            let lvl = g.level.unwrap_or(if g.parent_group == 0 { 0 } else { 1 });
            let rep = if g.repeating.unwrap_or(false) { "true" } else { "false" };
            g_xml.push_str(&format!(
                "<FormGroup><selectionGroup>{sel_grp}</selectionGroup>{p_tbl}<miscellaneous>{misc}</miscellaneous><nextToOtherGroup>{next_to}</nextToOtherGroup><checkBoxesOnly>{chk_only}</checkBoxesOnly><formFormat>{fmt}</formFormat><subGroupOnNewPage>{new_pg}</subGroupOnNewPage><nrSubGroups>{nr_sub}</nrSubGroups><firstChildGroup>{}</firstChildGroup><virtualGroup>{virt}</virtualGroup><groupAlignment>{}</groupAlignment><firstField>{}</firstField><nextGroup>{}</nextGroup><previousGroup>{}</previousGroup><parentGroup>{}</parentGroup><overviewSession>{ov}</overviewSession><detailsSession>{det}</detailsSession><showGroupBox>{box_vis}</showGroupBox>{hdr}<level>{lvl}</level><repeating>{rep}</repeating><groupID>{}</groupID></FormGroup>",
                g.first_child_group, g.group_alignment, g.first_field, g.next_group, g.previous_group, g.parent_group, g.group_id
            ));
        }
        g_xml
    };

    parts.push(format!(
        "<Form>{form_commands_xml}<PhysicalFormLayout>{fields_xml}{form_groups_xml}</PhysicalFormLayout><description>{desc}</description><name>{code}d</name><horizontal>true</horizontal><custProhibited>false</custProhibited><additionalConstraints>1</additionalConstraints><documentation/><application>{app}</application></Form>"
    ));

    // Embedded UI Script
    let default_script;
    let s = if let Some(s) = ui_script_code.or(spec.script.as_deref()) {
        s
    } else {
        let t_code = spec.table.as_deref().unwrap_or("");
        let t_desc = spec.table_description.as_deref().unwrap_or(t_code);
        default_script = format!(
            "|*******************************************************************************\n\
            |* {raw_code}  {raw_ver}\n\
            |* {raw_desc}\n\
            |* Script Type: 123\n\
            |*******************************************************************************\n\n\
            declaration:\n\
            #include <bic_dam>\n\n\
            \ttable\tt{t_code} |* {t_desc}\n\n\
            main.table.io:\n\
            before.write:\n\n\
            before.rewrite:\n\n\
            choice.update.db:\n\
            before.choice:\n\
            \tcheck.all.input()\n"
        );
        &default_script
    };

    let escaped = escape_xml_text(s);
    parts.push(format!(
        "<DR_Module><description>{desc}</description><versionID>{ver}</versionID><type>library</type><name>{code}</name>{version_xml}<Source>{source_ver_xml}<sourceVersionID>{ver}</sourceVersionID><sourceObjectID>1</sourceObjectID><expression>{escaped}</expression><expressionLanguageType>Baan4C</expressionLanguageType><sourceType>1</sourceType><sourceDescription>{desc}</sourceDescription><sourceName>{code}</sourceName></Source><documentation/><Attachment><type>relnotes</type><name>{code}</name></Attachment><Attachment><type>techdoc</type><name>{code}</name></Attachment><additionalConstraints>1</additionalConstraints><additionalInstructions/><keyword>||</keyword><application>{app}</application></DR_Module>"
    ));

    // Session runtime/module metadata & UIScript link (Build 0640 DR_Controller parity)
    let module_type = if matches!(spec.sub_type, 3 | 4) { "4" } else { "1" };
    parts.push("<startInCompanyZero>false</startInCompanyZero>".to_string());
    parts.push("<repSevLang>false</repSevLang>".to_string());
    parts.push("<mainSession>true</mainSession>".to_string());
    parts.push(format!("<moduleType>{module_type}</moduleType>"));
    parts.push("<status>1</status>".to_string());
    parts.push("<documentation/>".to_string());
    parts.push("<objectLabel/>".to_string());
    parts.push(format!("<application>{app}</application>"));
    parts.push(format!("<sessionReferenceDescriptionReference>{code}</sessionReferenceDescriptionReference>"));
    parts.push(format!("<sessionReferenceDescription>{desc}</sessionReferenceDescription>"));
    parts.push(format!("<sessionReference>{code}</sessionReference>"));
    parts.push(format!("<UIScript>{code}</UIScript>"));

    parts.push("</DR_Controller>".to_string());
    parts.join("")
}
