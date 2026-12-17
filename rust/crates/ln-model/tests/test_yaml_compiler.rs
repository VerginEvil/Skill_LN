use std::fs;
use tempfile::tempdir;
use ln_model::*;
use ln_eclipse_compat::admin::AdminFile;

const SAMPLE_YAML: &str = r#"
version_id: B61O_a_ext
application: EXTce01107

domains:
  - name: txcmg.remk
    package: tx
    datatype: string
    length: 100
    description: Billing Remarks
  - name: txcmg.stat
    package: tx
    datatype: enum
    description: Batch Status
    constants:
      - { value: 1, name: open, label: Open }
      - { value: 2, name: approved, label: Approved }
      - { value: 3, name: closed, label: Closed }

tables:
  - code: txcmg011
    description: Billing Batch Header
    package: tx
    module: cmg
    fields:
      - name: btno
        domain: tcmcs.long
        type: long
        mandatory: true
      - name: remk
        domain: txcmg.remk
        type: string
        length: 100
      - name: stat
        domain: txcmg.stat
        type: enum
      - name: lino
        domain: tcmcs.long
        type: long
    indices:
      - id: 1
        columns: [btno]
        primary_key: true

sessions:
  - code: txcmg0110m100
    description: Billing Batch MMT Controller
    type: mmt_controller
    table: txcmg011
    satellites: [txcmg0510m000, txcmg0512m000]
    form_commands:
      - { name: exec.user.0, function: generate.billing, label_code: txcmg0110m100.cmd1, description: Generate Billing }

libraries:
  - code: txibddllitem01
    module: ibd
    type: dll
    description: Item General DLL

menus:
  - code: txgld0000m001
    module: gld
    description: Enhancements Menu
    choices:
      - { position: 10, type: session, target: txcmg0110m100, description: Billing Batch }

reports:
  - code: txcmg04010100
    module: cmg
    description: Billing Summary Report

messages:
  - code: txcmg0001
    description: Validation error for batch
    severity: "3"
    text: "Batch cannot be processed without approval."

questions:
  - code: txcmg0002
    description: Confirm batch posting
    severity: "2"
    domain: tcyesno
    default_answer: yes
    text: "Do you want to post this billing batch?"

functions:
  - code: txcmgf001
    module: cmg
    description: Calculate Batch Total

additionals:
  - code: txcmgcfg
    module: cmg
    description: Config payload
    content: "{\"enabled\": true}"

business_objects:
  - code: txcmgbus01
    module: cmg
    description: Batch BOD
"#;

#[test]
fn test_compile_schema_to_tde_full_pipeline() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let res = compile_schema_to_tde(SAMPLE_YAML, root, true, Some("2026-01-01T00:00:00Z")).unwrap();
    assert!(res.admin_updated);
    assert!(res.admin_path.is_some());

    // Verify all 12 component files exist in the exact Single-XML TDE layout:
    // Module-scoped: {pkg}/{type}/{mod}/{name}.{ext}
    let tbl_path = root.join("tx/table/cmg/txcmg011.tbl");
    assert!(tbl_path.exists(), "Table path missing: {:?}", tbl_path);
    let tbl_content = fs::read_to_string(&tbl_path).unwrap();
    assert!(tbl_content.contains("<name>txcmg011</name>"));
    // TBL003 line number non-mandatory rule verification
    assert!(tbl_content.contains("<name>lino</name>"));
    assert!(tbl_content.contains("<isMandatory>false</isMandatory>"));

    let ses_path = root.join("tx/session/cmg/txcmg0110m100.ses");
    assert!(ses_path.exists(), "Session path missing: {:?}", ses_path);

    let lib_path = root.join("tx/library/ibd/txibddllitem01.lib");
    assert!(lib_path.exists(), "Library path missing: {:?}", lib_path);

    let mnu_path = root.join("tx/menu/gld/txgld0000m001.mnu");
    assert!(mnu_path.exists(), "Menu path missing: {:?}", mnu_path);

    let rpt_path = root.join("tx/report/cmg/txcmg04010100.rpt");
    assert!(rpt_path.exists(), "Report path missing: {:?}", rpt_path);

    let fnc_path = root.join("tx/function/cmg/txcmgf001.fnc");
    assert!(fnc_path.exists(), "Function path missing: {:?}", fnc_path);

    let add_path = root.join("tx/additional/cmg/txcmgcfg.add");
    assert!(add_path.exists(), "Additional file path missing: {:?}", add_path);

    let bus_path = root.join("tx/businessobject/cmg/txcmgbus01.bus");
    assert!(bus_path.exists(), "BusinessObject path missing: {:?}", bus_path);

    // Package-scoped: {pkg}/{type}/{name}.{ext} - NO {mod} subfolder!
    let dmn_remk = root.join("tx/domain/txcmg.remk.dmn");
    assert!(dmn_remk.exists(), "Domain path missing: {:?}", dmn_remk);

    let dmn_stat = root.join("tx/domain/txcmg.stat.dmn");
    assert!(dmn_stat.exists(), "Domain path missing: {:?}", dmn_stat);

    let msg_path = root.join("tx/message/txcmg0001.msg");
    assert!(msg_path.exists(), "Message path missing: {:?}", msg_path);

    let qst_path = root.join("tx/question/txcmg0002.qst");
    assert!(qst_path.exists(), "Question path missing: {:?}", qst_path);

    let lbl_tbl = root.join("tx/label/txcmg011.lbl");
    assert!(lbl_tbl.exists(), "Label path missing: {:?}", lbl_tbl);

    let lbl_stat_open = root.join("tx/label/txcmg.stat010.lbl");
    assert!(lbl_stat_open.exists(), "Enum label missing: {:?}", lbl_stat_open);
    let lbl_stat_xml = fs::read_to_string(&lbl_stat_open).unwrap();
    assert!(lbl_stat_xml.contains("<context>3</context>"), "Enum label must have context 3: {lbl_stat_xml}");
    assert!(lbl_stat_xml.contains("<length>4</length>"), "Enum label must match char length: {lbl_stat_xml}");

    let lbl_remk_path = root.join("tx/label/txcmg011.remk.lbl");
    assert!(lbl_remk_path.exists(), "Field label must not double-prefix txtx: {:?}", lbl_remk_path);
    assert!(!root.join("tx/label/txtxcmg011.remk.lbl").exists(), "Double-prefixed txtx label must not exist");
    let lbl_remk_xml = fs::read_to_string(&lbl_remk_path).unwrap();
    assert!(lbl_remk_xml.contains("<length>4</length>"), "Table column label length must match description len, not display_length: {lbl_remk_xml}");

    // Verify .admin registration
    let admin_file = AdminFile::load_from_path(&root.join(".admin")).unwrap();
    let entries = &admin_file.entries;
    assert!(!entries.is_empty());
    assert!(entries.iter().any(|(p, _)| p == "tx/table/cmg/txcmg011.tbl"));
    assert!(entries.iter().any(|(p, _)| p == "tx/session/cmg/txcmg0110m100.ses"));
    assert!(entries.iter().any(|(p, _)| p == "tx/domain/txcmg.stat.dmn"));
    assert!(entries.iter().any(|(p, _)| p == "tx/label/txcmg011.lbl"));
}

#[test]
fn test_block_legacy_plural_folders() {
    let bad_path = std::path::Path::new("tx/tables/cmg/txcmg011.tbl");
    let err = validate_no_legacy_plural(bad_path);
    assert!(matches!(err, Err(TdePathError::LegacyPluralFolderBlocked(_))));

    let good_path = std::path::Path::new("tx/table/cmg/txcmg011.tbl");
    assert!(validate_no_legacy_plural(good_path).is_ok());
}

#[test]
fn test_compile_yaml_core5_rich_authoring_and_schema_validation() {
    let rich_yaml = r#"
version_id: B61O_a_ext
application: EXTce01107

labels:
  - name: txcmg.cmd.run
    description: Run Batch
    context: 10
    language: 3
    height: 2
    keyword: RUNBATCH
  - name: txcmg.multi
    description: Multi Variant Label
    variants:
      - { context: 1, language: 2, height: 1, length: 20, keyword: MULTI1, description: Multi Variant One }
      - { context: 2, language: 3, height: 2, length: 25, keyword: MULTI2, description: Multi Variant Two }

domains:
  - name: txcmg.remk
    package: tx
    datatype: string
    length: 100
    min_length: 2
    description: Remarks
  - name: txcmg.amnt
    package: tx
    datatype: numeric
    totalDigits: 15
    fractionDigits: 4
    range: "0..999999"
    rangeMessage: "Out of range"
    displayFormat: "ZZZZ9.9999"
    internalFormat: "N15.4"
    alignment: 6
    conversion: 2
    roundingMethod: 1
    divideFactor: 2
    description: Custom Amount

tables:
  - code: txcmg020
    description: Pure Data Table
    package: tx
    module: cmg
    has_dal: false
    fields:
      - name: btno
        domain: tcmcs.long
        type: long
        is_primary_key: true
        is_unique: true
        mandatory: true
        display_length: 9
        columnDepth: 2
      - name: comp_key
        type: combined
        combined:
          - { column: btno, description: Batch No }
          - { column: lino, description: Line No }
    indices:
      - id: 1
        columns: [btno]
        primary_key: true
        unique: true
    references:
      - reference_table: tccom001
        companyField: comp
        from_columns: [btno]
        to_columns: [emno]

sessions:
  - code: txcmg0210m000
    description: Display With Report
    window_type: 1
    sub_type: 2
    table: txcmg020
    reports: [txcmg04020100]
    synchronized_children: [txcmg0210s000]
    standard_commands:
      - { name: print.data, active: true, default_command: true }
    form_groups:
      - { groupID: 1, parentGroup: 0, firstChildGroup: 2, level: 0, virtualGroup: true }
      - { groupID: 2, parentGroup: 1, firstChildGroup: 0, level: 1, repeating: false, groupHeader: Header }
    form_commands:
      - { name: exec.user.0, function: run.batch, label_code: txcmg.cmd.run, description: Run Batch }
    fields:
      - name: btno
        group_id: 2
        row: 3
        col: 20
        field_type: 2
        display_format: "ZZZZ9"
        overview_session: false
        details_session: true
        view_field: true

menus:
  - code: txgld0000m002
    module: gld
    description: Filtered Menu
    choices:
      - position: 10
        type: query
        target: txcmgq001
        description: Query Item
        filter_library: txcmgdll01
        filter_function: can.open.query
        initial_hidden: true
        is_active: false

reports:
  - code: txcmg04020100
    module: cmg
    description: Wide Group Report
    paper_width: 132
    layouts:
      - layout_type: 3
        rows: 2
        columns: 132
        input_field: btno
        output_expression: "1"
        output_fields:
          - { print_expression: btno, domain: tcmcs.long, row: 1, col: 1, len: 9 }
"#;

    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let res = compile_schema_to_tde(rich_yaml, root, true, Some("2026-01-01T00:00:00Z")).unwrap();
    assert!(!res.generated_files.is_empty());

    // Every generated file must pass tde_schema_0640 inspection
    for gf in &res.generated_files {
        let unmapped = ln_model::inspector::inspect_unknown_nodes_with_log_path(&gf.content, &gf.name, None).unwrap();
        assert!(unmapped.is_empty(), "Unmapped nodes in {}: {unmapped:?}\n{}", gf.relative_path, gf.content);
    }

    // Label upgrades
    let cmd_lbl = fs::read_to_string(root.join("tx/label/txcmg.cmd.run.lbl")).unwrap();
    assert!(cmd_lbl.contains("<context>10</context>"));
    assert!(cmd_lbl.contains("<language>3</language>"));
    assert!(cmd_lbl.contains("<height>2</height>"));
    assert!(cmd_lbl.contains("<keyword>RUNBATCH</keyword>"));

    let multi_lbl = fs::read_to_string(root.join("tx/label/txcmg.multi.lbl")).unwrap();
    assert!(multi_lbl.contains("<keyword>MULTI1</keyword>"));
    assert!(multi_lbl.contains("<keyword>MULTI2</keyword>"));

    // Domain upgrades (length forwarded to maxLength + rich facets/attrs)
    let dmn_remk = fs::read_to_string(root.join("tx/domain/txcmg.remk.dmn")).unwrap();
    assert!(dmn_remk.contains("<Facet><value>100</value><type>maxLength</type></Facet>"), "{dmn_remk}");
    assert!(dmn_remk.contains("<Facet><value>2</value><type>minLength</type></Facet>"), "{dmn_remk}");

    let dmn_amnt = fs::read_to_string(root.join("tx/domain/txcmg.amnt.dmn")).unwrap();
    assert!(dmn_amnt.contains("<Facet><value>15</value><type>totalDigits</type></Facet>"), "{dmn_amnt}");
    assert!(dmn_amnt.contains("<Facet><value>4</value><type>fractionDigits</type></Facet>"), "{dmn_amnt}");
    assert!(dmn_amnt.contains("<range>0..999999</range>"));
    assert!(dmn_amnt.contains("<rangeMessage>Out of range</rangeMessage>"));
    assert!(dmn_amnt.contains("<displayFormat>ZZZZ9.9999</displayFormat>"));
    assert!(dmn_amnt.contains("<internalFormat>N15.4</internalFormat>"));
    assert!(dmn_amnt.contains("<alignment>6</alignment>"));
    assert!(dmn_amnt.contains("<conversion>2</conversion>"));
    assert!(dmn_amnt.contains("<roundingMethod>1</roundingMethod>"));
    assert!(dmn_amnt.contains("<divideFactor>2</divideFactor>"));

    // Table upgrades (no txtx, has_dal: false, isPrimaryKey, isUnique, display_length, columnDepth, combined, companyField)
    assert!(root.join("tx/label/txcmg020.btno.lbl").exists());
    assert!(!root.join("tx/label/txtxcmg020.btno.lbl").exists());
    let tbl_xml = fs::read_to_string(root.join("tx/table/cmg/txcmg020.tbl")).unwrap();
    assert!(!tbl_xml.contains("<DR_Module>"), "has_dal: false must omit DR_Module: {tbl_xml}");
    assert!(tbl_xml.contains("<additionalInstructions>columnDepth:2</additionalInstructions>"));
    assert!(tbl_xml.contains("<isPrimaryKey>true</isPrimaryKey>"));
    assert!(tbl_xml.contains("<isUnique>true</isUnique>"));
    assert!(tbl_xml.contains("<Facet><value>9</value><type>totalDigits</type></Facet>"));
    assert!(tbl_xml.contains("<ColumnRelationship><column>btno</column><description>Batch No</description><position>1</position></ColumnRelationship>"));
    assert!(tbl_xml.contains("<type>combined</type>"));
    assert!(tbl_xml.contains("<companyField>comp</companyField>"));

    // Session upgrades
    let ses_xml = fs::read_to_string(root.join("tx/session/cmg/txcmg0210m000.ses")).unwrap();
    assert!(ses_xml.contains("<subType>2</subType>"));
    assert!(ses_xml.contains("<ControllerReportRelationship>"));
    assert!(ses_xml.contains("<toReport>txcmg04020100</toReport>"));
    assert!(ses_xml.contains("<ControllerSynchronizedChildRelationship>"));
    assert!(ses_xml.contains("<toSession>txcmg0210s000</toSession>"));
    assert!(ses_xml.contains("<StandardCommand><active>true</active><defaultcommand>true</defaultcommand><startcommand>false</startcommand><position>23</position><description/><name>print.data</name></StandardCommand>"));
    assert!(ses_xml.contains("<groupHeader>Header</groupHeader>"));
    assert!(ses_xml.contains("<rowScreenPosition>3</rowScreenPosition>"));
    assert!(ses_xml.contains("<columnScreenPosition>20</columnScreenPosition>"));
    assert!(ses_xml.contains("<viewField>true</viewField>"));
    assert!(ses_xml.contains("<overviewSession>false</overviewSession>"));
    // Real UUID check (8-4-4-4-12 hex)
    assert!(!ses_xml.contains("uuid-field-"), "Must emit real UUIDs instead of uuid-field-N");
    let uuid_re = regex::Regex::new(r"<uuid>[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}</uuid>").unwrap();
    assert!(uuid_re.is_match(&ses_xml), "Expected RFC-4122 v4 UUID in session XML: {ses_xml}");

    // Menu upgrades
    let mnu_xml = fs::read_to_string(root.join("tx/menu/gld/txgld0000m002.mnu")).unwrap();
    assert!(mnu_xml.contains("<menuFieldType>3</menuFieldType>"));
    assert!(mnu_xml.contains("<filterLibrary>txcmgdll01</filterLibrary>"));
    assert!(mnu_xml.contains("<filterFunction>can.open.query</filterFunction>"));
    assert!(mnu_xml.contains("<initialHidden>true</initialHidden>"));
    assert!(mnu_xml.contains("<isActive>false</isActive>"));

    // Report upgrades (132-col grid, inputField, optional script omitted)
    let rpt_xml = fs::read_to_string(root.join("tx/report/cmg/txcmg04020100.rpt")).unwrap();
    assert!(rpt_xml.contains("<inputField>btno</inputField>"));
    assert!(!rpt_xml.contains("<Source>"), "Report without script must omit <Source>");
    assert!(!rpt_xml.contains(ln_model::generators::report::DEFAULT_80COL_GRID_BASE64), "132-col report must not emit 80-col grid");
    assert!(rpt_xml.contains("<Paper><height>-1</height><width>132</width></Paper>"));
}
