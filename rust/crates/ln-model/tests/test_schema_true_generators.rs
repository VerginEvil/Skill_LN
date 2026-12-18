use ln_model::inspector::inspect_unknown_nodes_with_log_path;
use ln_model::*;
use quick_xml::events::Event;
use quick_xml::Reader;

fn assert_valid_xml(label: &str, xml: &str) {
    assert!(
        xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#),
        "{label}: expected standalone=\"no\" XML header, got: {}",
        xml.chars().take(100).collect::<String>()
    );
    assert!(
        !xml.contains("xmlns=\"http://www.infor.com/businessline/application/dr\""),
        "{label}: root tag must not have synthetic xmlns: {xml}"
    );
    assert!(
        !has_multiline_outside_script(xml),
        "{label}: generated XML must be single-line outside scripts: {xml}"
    );
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(_)) => depth += 1,
            Ok(Event::End(_)) => depth = depth.checked_sub(1).expect("unmatched end tag"),
            Ok(Event::Eof) => break,
            Err(e) => panic!("{label}: invalid XML ({e:?}):\n{xml}"),
            _ => {}
        }
        buf.clear();
    }
    assert_eq!(depth, 0, "{label}: unclosed XML tags");

    let unmapped = inspect_unknown_nodes_with_log_path(xml, label, None)
        .unwrap_or_else(|e| panic!("{label}: inspector failed: {e}"));
    assert!(
        unmapped.is_empty(),
        "{label}: expected 0 tde_schema_0640 unmapped packets, got: {unmapped:#?}\nXML:\n{xml}"
    );
}

#[test]
fn test_all_12_generators_pass_tde_schema_0640_and_escape_special_chars() {
    let special_desc = "Order & Line <1> \"Test\" 'Quote'";

    // 1. Label
    let lbl_xml = generate_label_xml(
        "txcmg.lbl1",
        special_desc,
        "B61O_a_ext",
        "EXTce01107",
        None,
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("label", &lbl_xml);
    assert!(lbl_xml.contains("<DR_Label><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description>"));
    assert!(lbl_xml.contains("<Version>"));

    // 2. Domain
    let dmn_xml = generate_domain_xml(
        &DomainSpec {
            name: "txcmg.stat".to_string(),
            description: special_desc.to_string(),
            native_datatype: 7,
            display_length: 20,
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            enums: vec![EnumItem {
                name: "open".to_string(),
                description: special_desc.to_string(),
                position: 10,
                label_code: Some("txcmg.stat010".to_string()),
            }],
            facets: Default::default(),
            ..Default::default()
        },
        "B61O_a_ext",
        "EXTce01107",
    );
    assert_valid_xml("domain", &dmn_xml);
    assert!(dmn_xml.contains("<DR_Domain><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description>"));
    assert!(dmn_xml.contains("<Version>"));
    let str_dmn_xml = generate_domain_xml(
        &DomainSpec {
            name: "txcmg.str".to_string(),
            description: "String Domain".to_string(),
            native_datatype: 6,
            display_length: 20,
            ..Default::default()
        },
        "B61O_a_ext",
        "EXTce01107",
    );
    assert_valid_xml("domain", &str_dmn_xml);
    assert!(str_dmn_xml.contains("<conversion>1</conversion>"));
    assert!(str_dmn_xml.contains("<alignment>1</alignment>"));

    // 3. Table
    let tbl_xml = generate_table_xml(
        &TableSpec {
            code: "txcmg011".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            package: Some("tx".to_string()),
            fields: vec![TableFieldSpec {
                name: "orno".to_string(),
                description: Some(special_desc.to_string()),
                label_code: Some("txcmg011.orno".to_string()),
                domain: Some("tcorno".to_string()),
                native_datatype: Some(6),
                display_length: Some(9),
                default_value: Some("\"0\"".to_string()),
                is_primary_key: Some(true),
                is_mandatory: Some(true),
                is_nullable: Some(false),
                active: Some(true),
                facets: Default::default(),
                ..Default::default()
            }],
            indices: vec![IndexSpec {
                id: "1".to_string(),
                description: Some(special_desc.to_string()),
                label_code: Some("txcmg011001".to_string()),
                primary_key: Some(true),
                unique: Some(true),
                active: Some(true),
                columns: vec![IndexColumnSpec {
                    column: "orno".to_string(),
                    sorting_order: "asc".to_string(),
                }],
            }],
            references: vec![],
            ..Default::default()
        },
        "EXTce01107",
        "B61O_a_ext",
        Some("if a < 1 & b > 2 then msg = \"x\" & 'y' endif"),
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("table", &tbl_xml);
    assert!(tbl_xml.contains("<DR_Table><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description>"));
    assert!(tbl_xml.contains("&quot;x&quot; &amp; &apos;y&apos;"));

    // 4. Session (with FormCommand inside Form + subType)
    let ses_xml = generate_session_xml(
        &SessionSpec {
            code: "txcmg0110m000".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            window_type: 2,
            sub_type: 1,
            table: Some("txcmg011".to_string()),
            table_description: Some(special_desc.to_string()),
            satellites: vec![],
            form_commands: vec![FormCommandSpec {
                name: "exec.user.0".to_string(),
                function: Some("run.cmd".to_string()),
                label_code: Some("txcmg0110m000.cmd".to_string()),
                description: Some(special_desc.to_string()),
                position: Some("1".to_string()),
                sequence: Some("10".to_string()),
                ..Default::default()
            }],
            fields: vec![SessionFormFieldSpec {
                name: "orno".to_string(),
                description: Some(special_desc.to_string()),
                label_code: Some("txcmg011.orno".to_string()),
                mandatory: Some(true),
                native_datatype: Some(6),
                length: Some(9),
                zoom_program: None,
                zoom_return_field: None,
                ..Default::default()
            }],
            script: Some("declaration: string s(10) | \"a\" & 'b'".to_string()),
            ..Default::default()
        },
        "EXTce01107",
        "B61O_a_ext",
        None,
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("session", &ses_xml);
    assert!(ses_xml.contains("<subType>1</subType>"));
    let form_start = ses_xml.find("<Form>").expect("<Form> missing");
    let form_end = ses_xml.find("</Form>").expect("</Form> missing");
    let cmd_pos = ses_xml.find("<FormCommand>").expect("<FormCommand> missing");
    assert!(
        cmd_pos > form_start && cmd_pos < form_end,
        "<FormCommand> must be inside <Form>: {ses_xml}"
    );

    // 5. Report
    let rpt_xml = generate_report_xml(
        &ReportSpec {
            code: "txcmg04010100".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            paper_width: 132,
            input_fields: vec![],
            layouts: vec![],
            script: Some("detail.1:\nbefore.layout:\n\tx = \"a & b < c\"".to_string()),
        },
        "EXTce01107",
        "B61O_a_ext",
        None,
    );
    assert_valid_xml("report", &rpt_xml);
    assert!(rpt_xml.contains("<DR_Report><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description>"));
    assert!(rpt_xml.contains("<modificationDateTime>"));

    // 6. Message
    let msg_xml = generate_message_xml(
        &MessageSpec {
            code: "txcmg0001".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            severity: "3".to_string(),
            text: Some(special_desc.to_string()),
            language: 2,
        },
        "EXTce01107",
        "B61O_a_ext",
    );
    assert_valid_xml("message", &msg_xml);
    assert!(msg_xml.contains("<MessageTranslation><language>2</language><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description></MessageTranslation>"));
    assert!(!msg_xml.contains("<text>"));
    assert!(msg_xml.contains("<Version>"));

    // 7. Question
    let qst_xml = generate_question_xml(
        &QuestionSpec {
            code: "txcmg0002".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            severity: "2".to_string(),
            domain: "tcyesno".to_string(),
            default_answer: "yes".to_string(),
            text: Some(special_desc.to_string()),
            language: 2,
        },
        "EXTce01107",
        "B61O_a_ext",
    );
    assert_valid_xml("question", &qst_xml);
    assert!(qst_xml.contains("<QuestionTranslation><language>2</language><description>Order &amp; Line &lt;1&gt; &quot;Test&quot; &apos;Quote&apos;</description></QuestionTranslation>"));
    assert!(!qst_xml.contains("<text>"));
    assert!(qst_xml.contains("<Version>"));

    // 8. Additional
    let add_xml = generate_additional_xml(
        &AdditionalFileSpec {
            code: "txcmgcfg".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            content: Some("{\"key\": \"val & <xml>\"}".to_string()),
            keyword1: Some("a & b".to_string()),
            keyword2: Some("<tag>".to_string()),
            keyword3: Some("'q'".to_string()),
        },
        "EXTce01107",
        "B61O_a_ext",
    );
    assert_valid_xml("additional", &add_xml);
    assert!(add_xml.contains("<FileContent><FileString><position>1</position><base64EncodedString>"));
    assert!(!add_xml.contains("<content>"));
    assert!(add_xml.contains("<Version>"));

    // 9. Function
    let fnc_xml = generate_function_xml(
        &FunctionSpec {
            code: "txcmgf001".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            script: Some("function extern void f() { | ]]> test }".to_string()),
        },
        "EXTce01107",
        "B61O_a_ext",
    );
    assert_valid_xml("function", &fnc_xml);
    assert!(fnc_xml.contains("<Version>"));
    assert!(fnc_xml.contains("<sourceVersion>"));
    assert!(fnc_xml.contains("<sourceVersionID>B61O_a_ext</sourceVersionID>"));
    assert!(fnc_xml.contains("<sourceObjectID>1</sourceObjectID>"));
    assert!(fnc_xml.contains("<expressionLanguageType>Baan4C</expressionLanguageType>"));
    assert!(fnc_xml.contains("<sourceDescription>"));
    assert!(fnc_xml.contains("<sourceName>txcmgf001</sourceName>"));

    // 10. Menu
    let mnu_xml = generate_menu_xml(
        &MenuSpec {
            code: "txgld0000m001".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            choices: vec![MenuChoiceSpec {
                position: 10,
                choice_type: "session".to_string(),
                target: "txcmg0110m000".to_string(),
                description: Some(special_desc.to_string()),
                ..Default::default()
            }],
        },
        "EXTce01107",
        "B61O_a_ext",
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("menu", &mnu_xml);

    // 11. Library
    let lib_xml = generate_library_xml(
        &LibrarySpec {
            code: "txibddll01".to_string(),
            description: Some(special_desc.to_string()),
            library_type: "dll".to_string(),
            target: None,
            version_id: Some("B61O_a_ext".to_string()),
            script: Some("function extern void ok() { a = \"x\" & 'y' }".to_string()),
            ..Default::default()
        },
        "EXTce01107",
        "B61O_a_ext",
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("library", &lib_xml);

    // 12. Business Object
    let bus_xml = generate_business_object_xml(
        &BusinessObjectSpec {
            code: "txcmgbus01".to_string(),
            description: Some(special_desc.to_string()),
            version_id: Some("B61O_a_ext".to_string()),
            application: Some("EXTce01107".to_string()),
            type_of_business_object: "document".to_string(),
            schema_version: "1.0".to_string(),
            ..Default::default()
        },
        "EXTce01107",
        "B61O_a_ext",
        Some("2026-01-01T00:00:00Z"),
    );
    assert_valid_xml("businessobject", &bus_xml);
}

#[test]
fn test_inspector_flags_misplaced_form_command_outside_form() {
    let bad_ses = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>txcmg0110m000</name><FormCommand><name>cmd1</name></FormCommand><Form><name>txcmg0110m000d</name></Form></DR_Controller>"#;
    let unmapped = inspect_unknown_nodes_with_log_path(bad_ses, "txcmg0110m000", None).unwrap();
    assert!(
        unmapped.iter().any(|u| u.xml_path == "DR_Controller/FormCommand"),
        "Expected DR_Controller/FormCommand to be flagged as misplaced, got: {unmapped:?}"
    );
}
