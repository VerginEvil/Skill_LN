use std::fs;
use tempfile::tempdir;

use ln_eclipse_compat::AdminFile;
use ln_model::validator::validate_activity;

#[test]
fn test_golden_four_layer_activity_validator() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    let admin_file = act.join(".admin");
    let mut af = AdminFile::new();

    // 1. Table with valid index and columns, but referencing a missing label 'txcmg011.desc' (Layer 3)
    let tbl_path = act.join("tx").join("table").join("cmg").join("txcmg011.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    let tbl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr" version="1.0">
  <name>txcmg011</name>
  <descriptionReference>txcmg011.desc</descriptionReference>
  <Column>
    <name>orno</name>
    <nativeDatatype>3</nativeDatatype>
  </Column>
  <Index>
    <name>1</name>
    <IndexColumn><name>orno</name></IndexColumn>
  </Index>
</DR_Table>"#;
    fs::write(&tbl_path, tbl_xml).unwrap();
    af.after_create("tx/table/cmg/txcmg011.tbl");

    // 2. Session with a FormGroup hierarchy error (Layer 2)
    let ses_path = act.join("tx").join("session").join("cmg").join("txcmg0100m000.ses");
    fs::create_dir_all(ses_path.parent().unwrap()).unwrap();
    let ses_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Controller xmlns="http://www.infor.com/businessline/application/dr" version="1.0">
  <name>txcmg0100m000</name>
  <toTable>txcmg011</toTable>
  <FormGroup>
    <groupNumber>1</groupNumber>
    <parentGroup>999</parentGroup>
  </FormGroup>
</DR_Controller>"#;
    fs::write(&ses_path, ses_xml).unwrap();
    af.after_create("tx/session/cmg/txcmg0100m000.ses");

    // Save .admin
    af.save_to_path(&admin_file).unwrap();

    // Run Rust validator
    let rust_report = validate_activity(act, false, false);
    assert_eq!(
        rust_report.errors().len(),
        4,
        "Expected exact 4 golden errors (2 Single-Line XML + Layer 2 parentGroup + Layer 3 missing label), got: {:?}",
        rust_report.errors()
    );

    assert_eq!(
        rust_report
            .errors()
            .iter()
            .filter(|d| d.layer == 2 && d.message.contains("Component XML must be single-line"))
            .count(),
        2,
        "Rust should detect 2 Single-Line XML violations (Layer 2)"
    );

    assert!(
        rust_report
            .errors()
            .iter()
            .any(|d| d.layer == 3 && d.message.contains("txcmg011.desc")),
        "Rust should detect missing label txcmg011.desc (Layer 3)"
    );
    assert!(
        rust_report
            .errors()
            .iter()
            .any(|d| d.layer == 2 && d.message.contains("non-existent parentGroup '999'")),
        "Rust should detect non-existent parentGroup '999' (Layer 2)"
    );

    // 3. Add an unregistered library with a 4GL syntax error inside <expression> (Layer 1 + Layer 4)
    let lib_path = act.join("tx").join("library").join("cmg").join("txcmg001.lib");
    fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    let lib_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Module><name>txcmg001</name><Source><expression><![CDATA[function extern void bad_fn() { if x = 1 then }]]></expression></Source></DR_Module>"#;
    fs::write(&lib_path, lib_xml).unwrap();

    let report_all_layers = validate_activity(act, false, false);
    assert!(
        report_all_layers
            .diagnostics
            .iter()
            .any(|d| d.layer == 1 && d.message.contains("txcmg001.lib")),
        "Layer 1 should flag unregistered component in .admin: {:?}",
        report_all_layers.diagnostics
    );
    assert!(
        report_all_layers
            .errors()
            .iter()
            .any(|d| d.layer == 4),
        "Layer 4 should flag 4GL syntax error in embedded script: {:?}",
        report_all_layers.errors()
    );
}
