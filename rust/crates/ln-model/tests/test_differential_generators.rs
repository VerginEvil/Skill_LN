use ln_model::*;
use quick_xml::events::Event;
use quick_xml::Reader;

pub fn find_first_diff(path: &str, a: &CanonicalElement, b: &CanonicalElement) -> Option<String> {
    if a.name != b.name {
        return Some(format!("{path}: tag name mismatch: '{}' != '{}'", a.name, b.name));
    }
    if a.attributes != b.attributes {
        return Some(format!("{path}: attributes mismatch: {:?} != {:?}", a.attributes, b.attributes));
    }
    if a.text != b.text {
        return Some(format!("{path} ({}): text mismatch:\nA: '{}'\nB: '{}'", a.name, a.text, b.text));
    }
    if a.children.len() != b.children.len() {
        return Some(format!(
            "{path} ({}): children count mismatch: {} != {}. A: {:?}, B: {:?}",
            a.name, a.children.len(), b.children.len(),
            a.children.iter().map(|c| &c.name).collect::<Vec<_>>(),
            b.children.iter().map(|c| &c.name).collect::<Vec<_>>()
        ));
    }
    for (i, (ca, cb)) in a.children.iter().zip(b.children.iter()).enumerate() {
        let child_path = format!("{path}/{}[{i}]", ca.name);
        if let Some(diff) = find_first_diff(&child_path, ca, cb) {
            return Some(diff);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<CanonicalElement>,
}

pub fn parse_canonical_xml(xml: &str) -> CanonicalElement {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<CanonicalElement> = Vec::new();
    let mut root: Option<CanonicalElement> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = Vec::new();
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let v = String::from_utf8_lossy(&attr.value).to_string();
                    attrs.push((k, v));
                }
                attrs.sort();
                stack.push(CanonicalElement {
                    name,
                    attributes: attrs,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            Ok(Event::End(_)) => {
                let mut elem = stack.pop().expect("Mismatched closing tag in XML");
                if elem.name == "modificationDateTime" || elem.name == "creationDateTime" {
                    elem.text = "TIMESTAMP".to_string();
                } else {
                    elem.text = elem.text.replace("\r\n", "\n");
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(elem);
                } else {
                    root = Some(elem);
                }
            }
            Ok(Event::Empty(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = Vec::new();
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let v = String::from_utf8_lossy(&attr.value).to_string();
                    attrs.push((k, v));
                }
                attrs.sort();
                let elem = CanonicalElement {
                    name,
                    attributes: attrs,
                    text: String::new(),
                    children: Vec::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(elem);
                } else {
                    root = Some(elem);
                }
            }
            Ok(Event::Text(ref t)) => {
                let text = t.unescape().unwrap_or_default().to_string();
                if !text.trim().is_empty() {
                    if let Some(current) = stack.last_mut() {
                        current.text.push_str(text.trim());
                    }
                }
            }
            Ok(Event::CData(ref c)) => {
                let text = String::from_utf8_lossy(c).to_string();
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(text.trim());
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => panic!("XML parse error: {e:?} in xml:\n{xml}"),
            _ => {}
        }
    }

    root.expect("No root element found in XML")
}

fn assert_golden_xml_matches(label: &str, rust_xml: &str, golden_xml: &str) {
    assert!(
        rust_xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#),
        "{label}: expected standalone=\"no\" Single-Line TDE XML header, got: {}",
        rust_xml.chars().take(80).collect::<String>()
    );
    assert!(
        !rust_xml.contains(">\n<") && !rust_xml.contains(">\r\n<"),
        "{label}: unexpected inter-tag newline in Single-Line TDE XML"
    );

    let rust_dom = parse_canonical_xml(rust_xml);
    let golden_dom = parse_canonical_xml(golden_xml);
    if let Some(diff) = find_first_diff(label, &rust_dom, &golden_dom) {
        panic!("{label} golden diff: {diff}");
    }
    assert_eq!(rust_dom, golden_dom, "{label} XML DOM golden mismatch");
}

#[test]
fn test_golden_message_generator() {
    let spec = MessageSpec {
        code: "txcmg0001".to_string(),
        description: Some("Validation error for batch".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        severity: "3".to_string(),
        text: Some("Batch cannot be processed without approval.".to_string()),
        language: 2,
    };

    let rust_xml = generate_message_xml(&spec, "EXTce01107", "B61O_a_ext");
    assert_golden_xml_matches("Message", &rust_xml, include_str!("golden/message.xml"));
}

#[test]
fn test_golden_question_generator() {
    let spec = QuestionSpec {
        code: "txcmg0002".to_string(),
        description: Some("Confirm batch posting".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        severity: "2".to_string(),
        domain: "tcyesno".to_string(),
        default_answer: "yes".to_string(),
        text: Some("Do you want to post this billing batch?".to_string()),
        language: 2,
    };

    let rust_xml = generate_question_xml(&spec, "EXTce01107", "B61O_a_ext");
    assert_golden_xml_matches("Question", &rust_xml, include_str!("golden/question.xml"));
}

#[test]
fn test_golden_function_generator() {
    let spec = FunctionSpec {
        code: "txcmgf001".to_string(),
        description: Some("Calculation function".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        script: Some("function extern long calc() { return(42); }".to_string()),
    };

    let rust_xml = generate_function_xml(&spec, "EXTce01107", "B61O_a_ext");
    assert_golden_xml_matches("Function", &rust_xml, include_str!("golden/function.xml"));
}

#[test]
fn test_golden_additional_generator() {
    let spec = AdditionalFileSpec {
        code: "txcmgcfg".to_string(),
        description: Some("Config file".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        content: Some("{\"mode\": \"auto\"}".to_string()),
        keyword1: Some("billing".to_string()),
        keyword2: Some("config".to_string()),
        keyword3: Some(String::new()),
    };

    let rust_xml = generate_additional_xml(&spec, "EXTce01107", "B61O_a_ext");
    assert_golden_xml_matches("Additional", &rust_xml, include_str!("golden/additional.xml"));
}

#[test]
fn test_golden_label_generator() {
    let rust_xml = generate_label_xml(
        "txcmg011",
        "Billing Batch",
        "B61O_a_ext",
        "EXTce01107",
        Some(13),
        Some("1970-01-01T00:00:00Z"),
    );
    assert_golden_xml_matches("Label", &rust_xml, include_str!("golden/label.xml"));
}

#[test]
fn test_golden_domain_generator() {
    let spec = DomainSpec {
        name: "txcmg.stat".to_string(),
        description: "Status".to_string(),
        native_datatype: 7,
        display_length: 20,
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        enums: vec![
            EnumItem {
                name: "open".to_string(),
                description: "Open".to_string(),
                position: 10,
                label_code: Some("txcmg.stat010".to_string()),
            },
            EnumItem {
                name: "approved".to_string(),
                description: "Approved".to_string(),
                position: 20,
                label_code: Some("txcmg.stat020".to_string()),
            },
        ],
        facets: Default::default(),
        ..Default::default()
    };

    let rust_xml = generate_domain_xml(&spec, "B61O_a_ext", "EXTce01107");
    assert_golden_xml_matches("Domain", &rust_xml, include_str!("golden/domain.xml"));
}

#[test]
fn test_golden_menu_generator() {
    let spec = MenuSpec {
        code: "txgld0000m001".to_string(),
        description: Some("Enhancements Menu".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        choices: vec![
            MenuChoiceSpec {
                position: 10,
                choice_type: "session".to_string(),
                target: "txcmg0110m100".to_string(),
                description: Some("Billing Batch".to_string()),
                ..Default::default()
            },
            MenuChoiceSpec {
                position: 20,
                choice_type: "menu".to_string(),
                target: "txgld0000m002".to_string(),
                description: Some("Sub Menu".to_string()),
                ..Default::default()
            },
        ],
    };

    let rust_xml = generate_menu_xml(&spec, "EXTce01107", "B61O_a_ext", Some("1970-01-01T00:00:00Z"));
    assert_golden_xml_matches("Menu", &rust_xml, include_str!("golden/menu.xml"));
}

#[test]
fn test_golden_library_generator() {
    let spec = LibrarySpec {
        code: "txibddllitem01".to_string(),
        description: Some("Item General DLL".to_string()),
        library_type: "dll".to_string(),
        target: None,
        version_id: Some("B61O_a_ext".to_string()),
        script: Some("function extern long get_item() { return(0); }".to_string()),
        ..Default::default()
    };

    let rust_xml = generate_library_xml(&spec, "EXTce01107", "B61O_a_ext", Some("1970-01-01T00:00:00Z"));
    assert_golden_xml_matches("Library", &rust_xml, include_str!("golden/library.xml"));
}

#[test]
fn test_golden_report_generator() {
    let spec = ReportSpec {
        code: "txcmg04010100".to_string(),
        description: Some("Billing Summary Report".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        paper_width: 80,
        input_fields: vec![
            ReportInputFieldSpec {
                fieldname: "btno".to_string(),
                domain: Some("tcmcs.long".to_string()),
                native_datatype: Some(3),
                is_table_field: Some(false),
                sort_sequence: 1,
                sort_mode: 1,
                label: Some("tcgen.btno".to_string()),
            },
        ],
        layouts: vec![
            ReportLayoutSpec {
                layout_type: 2,
                rows: 2,
                columns: 80,
                output_expression: "1".to_string(),
                output_fields: vec![],
                specials: vec![
                    ReportSpecialSpec { special_type: 8, label: "tcgen.h.date".to_string(), row: 1, col: 1, len: 10 },
                    ReportSpecialSpec { special_type: 8, label: "tcgen.page".to_string(), row: 1, col: 65, len: 10 },
                ],
                ..Default::default()
            },
            ReportLayoutSpec {
                layout_type: 4,
                rows: 2,
                columns: 80,
                output_expression: "1".to_string(),
                output_fields: vec![
                    ReportOutputFieldSpec {
                        print_expression: "btno".to_string(),
                        domain: Some("tcmcs.long".to_string()),
                        row: 1,
                        col: 1,
                        len: 9,
                    },
                ],
                specials: vec![],
                ..Default::default()
            },
        ],
        script: Some("detail.1: before.layout:".to_string()),
    };

    let rust_xml = generate_report_xml(&spec, "EXTce01107", "B61O_a_ext", None);
    assert_golden_xml_matches("Report", &rust_xml, include_str!("golden/report.xml"));
}

#[test]
fn test_golden_table_generator() {
    let spec = TableSpec {
        code: "txcmg011".to_string(),
        description: Some("Billing Batch Header".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        package: Some("tx".to_string()),
        fields: vec![
            TableFieldSpec {
                name: "btno".to_string(),
                description: Some("Batch Number".to_string()),
                label_code: Some("txcmg011.btno".to_string()),
                domain: Some("tcmcs.long".to_string()),
                native_datatype: Some(3),
                display_length: Some(10),
                default_value: None,
                is_primary_key: Some(true),
                is_mandatory: Some(true),
                is_nullable: Some(false),
                active: Some(true),
                facets: Default::default(),
                ..Default::default()
            },
        ],
        indices: vec![
            IndexSpec {
                id: "1".to_string(),
                description: Some("Primary Index".to_string()),
                label_code: Some("txcmg011.idx1".to_string()),
                primary_key: Some(true),
                unique: Some(true),
                active: Some(true),
                columns: vec![IndexColumnSpec {
                    column: "btno".to_string(),
                    sorting_order: "asc".to_string(),
                }],
            },
        ],
        references: vec![],
        ..Default::default()
    };

    let rust_xml = generate_table_xml(&spec, "EXTce01107", "B61O_a_ext", None, Some("1970-01-01T00:00:00Z"));
    assert_golden_xml_matches("Table", &rust_xml, include_str!("golden/table.xml"));
}

#[test]
fn test_golden_session_generator() {
    let spec = SessionSpec {
        code: "txcmg0110m100".to_string(),
        description: Some("Billing Batch Controller".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        window_type: 2,
        sub_type: 1,
        table: Some("txcmg011".to_string()),
        table_description: Some("Billing Batch Header".to_string()),
        satellites: vec![],
        form_commands: vec![],
        fields: vec![],
        script: None,
        ..Default::default()
    };

    let rust_xml = generate_session_xml(&spec, "EXTce01107", "B61O_a_ext", None, Some("1970-01-01T00:00:00Z"));
    assert_golden_xml_matches("Session", &rust_xml, include_str!("golden/session.xml"));
}

#[test]
fn test_golden_business_object_generator() {
    let spec = BusinessObjectSpec {
        code: "txcmgbod01".to_string(),
        description: Some("Billing Document".to_string()),
        version_id: Some("B61O_a_ext".to_string()),
        application: Some("EXTce01107".to_string()),
        type_of_business_object: "document".to_string(),
        schema_version: "1.0".to_string(),
        ..Default::default()
    };
    let rust_xml = generate_business_object_xml(&spec, "EXTce01107", "B61O_a_ext", Some("1970-01-01T00:00:00Z"));
    let expected = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#,
        r#"<DR_BusinessObject><description>Billing Document</description><versionID>B61O_a_ext</versionID><type>businessobject</type><name>txcmgbod01</name><Version><ObjectID/><classID/><checkInLabel/><documentation/><isExpired>no</isExpired><isCheckedOutParallel>no</isCheckedOutParallel><isCheckedOut>no</isCheckedOut><modificationDateTime>1970-01-01T00:00:00Z</modificationDateTime><modifiedBy>agent</modifiedBy><creationDateTime>1970-01-01T00:00:00Z</creationDateTime><createdBy>agent</createdBy></Version><descriptionReference>txcmgbod01</descriptionReference><documentation/><application>EXTce01107</application><businessObject>txcmgbod01</businessObject><maintainedInStudio>true</maintainedInStudio><typeOfBusinessObject>document</typeOfBusinessObject><lowerCaseBusinessObjectName>txcmgbod01</lowerCaseBusinessObjectName><schemaVersion>1.0</schemaVersion></DR_BusinessObject>"#
    );
    assert_golden_xml_matches("BusinessObject", &rust_xml, expected);
}
