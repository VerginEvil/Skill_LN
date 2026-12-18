use std::fs;
use tempfile::tempdir;

use ln_eclipse_compat::AdminFile;
use ln_model::{generate_label_xml, generate_label_xml_with_context};
use ln_model::validator::validate_activity;

#[test]
fn test_validator_layer1_layout_and_admin() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    // 1. Missing .admin
    let report1 = validate_activity(act, false, false);
    assert!(report1.warnings().iter().any(|d| d.layer == 1 && d.message.contains("missing .admin")));

    // 2. Initialize .admin
    let admin_file = act.join(".admin");
    let af = AdminFile::new();
    af.save_to_path(&admin_file).unwrap();

    // 3. Add legacy plural directory (ADR 0012 violation)
    let plural_tbl = act.join("tx").join("tables").join("cmg").join("txcmg011.tbl");
    fs::create_dir_all(plural_tbl.parent().unwrap()).unwrap();
    fs::write(&plural_tbl, "<DR_Table><name>txcmg011</name></DR_Table>").unwrap();

    let report2 = validate_activity(act, false, false);
    assert!(report2.errors().iter().any(|d| d.layer == 1 && d.message.contains("Legacy plural directory structure detected")));
}

#[test]
fn test_validator_layer2_layer3_and_layer4() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    let admin_file = act.join(".admin");
    let mut af = AdminFile::new();

    // Add table with invalid nativeDatatype (Layer 2 violation) and missing index (Layer 2)
    let tbl_path = act.join("tx").join("table").join("cmg").join("txcmg011.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    let tbl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr">
  <name>txcmg011</name>
  <descriptionReference>txcmg011.title</descriptionReference>
  <Column>
    <name>orno</name>
    <nativeDatatype>999</nativeDatatype>
  </Column>
  <DR_Module>
    <Source>
      <expression><![CDATA[
function extern long broken_func()
{
    // SYN001: Unbalanced bracket
    if true then
    return(0)
}
]]></expression>
    </Source>
  </DR_Module>
</DR_Table>"#;
    fs::write(&tbl_path, tbl_xml).unwrap();
    af.after_create("tx/table/cmg/txcmg011.tbl");
    af.save_to_path(&admin_file).unwrap();

    let report = validate_activity(act, false, false);

    // Layer 2: invalid datatype 999 and table missing index
    assert!(report.errors().iter().any(|d| d.layer == 2 && d.message.contains("invalid nativeDatatype 999")));
    assert!(report.errors().iter().any(|d| d.layer == 2 && d.message.contains("must define at least one <Index>")));

    // Layer 3: referenced label 'txcmg011.title' not found in activity label catalog
    assert!(report.errors().iter().any(|d| d.layer == 3 && d.message.contains("Referenced label 'txcmg011.title' not found")));

    // Layer 4: SYN001 syntax error in 4GL script
    assert!(report.diagnostics.iter().any(|d| d.layer == 4 && (d.message.contains("SYN001") || d.message.contains("Unbalanced") || d.message.contains("if"))));
}

#[test]
fn test_validator_safe_fix_mode() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    let admin_file = act.join(".admin");
    let af = AdminFile::new();
    af.save_to_path(&admin_file).unwrap();

    // Create a table referencing missing label 'txcmg011.title'
    let tbl_path = act.join("tx").join("table").join("cmg").join("txcmg011.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    let tbl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr">
  <name>txcmg011</name>
  <descriptionReference>txcmg011.title</descriptionReference>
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

    // Notice we do NOT register it in .admin yet (testing untracked auto-sync)

    let report_before = validate_activity(act, false, false);
    assert!(report_before.errors().iter().any(|d| d.layer == 3 && d.message.contains("Referenced label 'txcmg011.title' not found")));
    assert!(report_before.warnings().iter().any(|d| d.layer == 1 && d.message.contains("not registered in .admin")));

    // Now run with fix: true
    let report_fixed = validate_activity(act, false, true);
    assert!(!report_fixed.repaired_items.is_empty(), "Repairs should have been recorded");

    // Verify missing label was NOT fabricated offline (ADR 0030)
    let fixed_lbl_file = act.join("tx").join("label").join("txcmg011.title.lbl");
    assert!(!fixed_lbl_file.is_file(), "Offline .lbl stub must NOT be auto-generated");
    assert!(
        report_fixed.repaired_items.iter().any(|r| r.contains("Skipped offline .lbl stub generation")),
        "Expected ADR 0030 guidance note in repaired_items: {:?}",
        report_fixed.repaired_items
    );

    // Verify .admin was synced
    let af_after = AdminFile::load_from_path(&admin_file).unwrap();
    assert!(af_after.entries.contains_key("tx/table/cmg/txcmg011.tbl") || af_after.entries.contains_key("tx\\table\\cmg\\txcmg011.tbl"));
}

#[test]
fn test_validate_real_server_tbl_with_datatype_and_indexcolumn() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    let tbl_path = act.join("tx").join("etable").join("cmg").join("cmg011.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    let tbl_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>cmg011</name><Column><isMandatory>true</isMandatory><datatype><nativeDatatype>3</nativeDatatype><name>tfgld.btno</name></datatype><descriptionReference>txcmg011.btno</descriptionReference><type>simple</type><name>btno</name></Column><Index><isActive>true</isActive><isUnique>true</isUnique><IndexColumn><sortingOrder>asc</sortingOrder><column>btno</column><position>1</position></IndexColumn><name>1</name></Index></DR_Table>"#;
    fs::write(&tbl_path, tbl_xml).unwrap();

    let ses_path = act.join("tx").join("esess").join("cmg").join("cmg0512m000.ses");
    fs::create_dir_all(ses_path.parent().unwrap()).unwrap();
    let ses_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>cmg0512m000</name><ControllerTableRelationship><toTable>txcmg011</toTable></ControllerTableRelationship><Form><PhysicalFormLayout><FormField><fieldName>txcmg011.btno</fieldName></FormField></PhysicalFormLayout></Form></DR_Controller>"#;
    fs::write(&ses_path, ses_xml).unwrap();

    let mut af = AdminFile::new();
    af.after_get("tx/etable/cmg/cmg011.tbl");
    af.after_get("tx/esess/cmg/cmg0512m000.ses");
    af.save_to_path(&act.join(".admin")).unwrap();

    let report = validate_activity(act, false, false);
    assert!(
        report.errors().is_empty(),
        "Expected 0 errors on valid server .tbl/.ses XML, got: {:?}",
        report.errors()
    );
    assert!(
        report.warnings().is_empty(),
        "Expected 0 warnings on valid server .tbl/.ses XML, got: {:?}",
        report.warnings()
    );
}

#[test]
fn test_validate_real_workspace_dev_natt_v01108() {
    let Ok(real_act_str) = std::env::var("LN_TEST_REAL_ACTIVITY") else {
        eprintln!("[SKIP] LN_TEST_REAL_ACTIVITY not set");
        return;
    };
    let real_act = std::path::Path::new(&real_act_str);
    if !real_act.exists() {
        eprintln!("[SKIP] Real activity not found at {:?}", real_act);
        return;
    }

    let report = validate_activity(real_act, false, false);
    let non_layer4_errors: Vec<_> = report
        .errors()
        .into_iter()
        .filter(|d| d.layer != 4)
        .collect();
    assert!(
        non_layer4_errors.is_empty(),
        "Expected 0 Layer 1/2/3 errors on real activity dev_natt_v01108-1, got: {:?}",
        non_layer4_errors
    );

    let tbl_or_ses_errors: Vec<_> = report
        .errors()
        .into_iter()
        .filter(|d| !d.file_path.ends_with("txesssli2620m0.lib"))
        .collect();
    assert!(
        tbl_or_ses_errors.is_empty(),
        "Expected 0 errors outside txesssli2620m0.lib on dev_natt_v01108-1, got: {:?}",
        tbl_or_ses_errors
    );
}

#[test]
fn test_layer2_rejects_multiline_xml_and_fix_compacts_single_line() {
    let td = tempfile::tempdir().unwrap();
    let act = td.path().join("dev_test [EXTce01108]");
    let lbl_dir = act.join("tx").join("label");
    let tbl_dir = act.join("tx").join("table").join("inr");
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::create_dir_all(&tbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();
    AdminFile::new().save_to_path(&act.join(".admin")).unwrap();

    let bad_lbl = lbl_dir.join("txinr.bad.lbl");
    fs::write(
        &bad_lbl,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DR_Label>\n  <name>txinr.bad</name>\n</DR_Label>\n",
    )
    .unwrap();
    fs::write(
        tbl_dir.join("txinr110.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txinr110</name><descriptionReference>txinr.missing</descriptionReference><Column><name>item</name><datatype><nativeDatatype>6</nativeDatatype></datatype></Column><Index><IndexColumn><name>item</name></IndexColumn></Index></DR_Table>"#,
    )
    .unwrap();

    let report = validate_activity(&act, false, false);
    assert!(
        report.errors().iter().any(|d| d.layer == 2 && (d.message.to_lowercase().contains("single-line") || d.message.to_lowercase().contains("whitespace"))),
        "Expected Layer 2 single-line error, got: {:?}",
        report.errors()
    );

    validate_activity(&act, false, true);
    let fixed_bad = fs::read_to_string(&bad_lbl).unwrap();
    assert!(!fixed_bad.contains('\n'), "Expected --fix to compact writable pretty-printed XML");
    assert!(
        !lbl_dir.join("txinr.missing.lbl").is_file(),
        "Expected --fix NOT to fabricate offline .lbl stub"
    );
}

#[test]
fn test_layer3_collects_child_description_references_and_checks_reference_labels() {
    let td = tempfile::tempdir().unwrap();
    let ws = td.path();
    let ref_lbl = ws.join(".reference").join("label");
    fs::create_dir_all(&ref_lbl).unwrap();
    fs::write(
        ref_lbl.join("txwh.cwar.lbl"),
        generate_label_xml("txwh.cwar", "Warehouse", "B61O_a_ext", "EXTce01108", None, None),
    )
    .unwrap();

    let act = ws.join("dev_test [EXTce01108]");
    let tbl_dir = act.join("tx").join("table").join("inr");
    let ses_dir = act.join("tx").join("session").join("inr");
    let lbl_dir = act.join("tx").join("label");
    fs::create_dir_all(&tbl_dir).unwrap();
    fs::create_dir_all(&ses_dir).unwrap();
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();
    let mut af = AdminFile::new();
    af.after_get("tx/label/txinr110.lbl");
    af.after_get("tx/label/txinr1110m000.lbl");
    af.save_to_path(&act.join(".admin")).unwrap();

    fs::write(
        lbl_dir.join("txinr110.lbl"),
        generate_label_xml_with_context("txinr110", "Tbl", "B61O_a_ext", "EXTce01108", None, None, 2),
    )
    .unwrap();
    fs::write(
        lbl_dir.join("txinr1110m000.lbl"),
        generate_label_xml_with_context("txinr1110m000", "Ses", "B61O_a_ext", "EXTce01108", None, None, 2),
    )
    .unwrap();

    fs::write(
        tbl_dir.join("txinr110.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txinr110</name><descriptionReference>txinr110</descriptionReference><Column><name>col1</name><descriptionReference>txinr110.missingcol</descriptionReference><datatype><nativeDatatype>6</nativeDatatype></datatype></Column><Index><name>1</name><descriptionReference>txinr110001</descriptionReference><IndexColumn><name>col1</name></IndexColumn></Index></DR_Table>"#,
    )
    .unwrap();

    fs::write(
        ses_dir.join("txinr1110m000.ses"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>txinr1110m000</name><descriptionReference>txinr1110m000</descriptionReference><FormCommand><name>cmd1</name><descriptionReference>txinr.missingcmd</descriptionReference></FormCommand><Form><PhysicalFormLayout><FormField><fieldName>wh.cwar</fieldName><fieldLabel>wh.cwar</fieldLabel></FormField></PhysicalFormLayout></Form></DR_Controller>"#,
    )
    .unwrap();

    let report = validate_activity(&act, false, false);
    let msgs: Vec<String> = report.errors().into_iter().filter(|d| d.layer == 3).map(|d| d.message.clone()).collect();
    assert!(msgs.iter().any(|m| m.contains("txinr110.missingcol")), "Missing Column child descriptionReference: {msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("txinr110001")), "Missing Index child descriptionReference: {msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("txinr.missingcmd")), "Missing FormCommand child descriptionReference: {msgs:?}");
    assert!(!msgs.iter().any(|m| m.contains("wh.cwar")), "Should resolve txwh.cwar from .reference/label/: {msgs:?}");

    // Also add fieldLabel referencing missing inr.fldfix and verify --fix does NOT fabricate txinr.fldfix.lbl
    fs::write(
        ses_dir.join("txinr1110m000.ses"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>txinr1110m000</name><descriptionReference>txinr1110m000</descriptionReference><Form><PhysicalFormLayout><FormField><fieldName>txinr110.fldfix</fieldName><fieldLabel>inr.fldfix</fieldLabel></FormField></PhysicalFormLayout></Form></DR_Controller>"#,
    )
    .unwrap();
    let rep_fix = validate_activity(&act, false, true);
    assert!(!lbl_dir.join("txinr.fldfix.lbl").is_file(), "Expected --fix NOT to create missing label offline");
    assert!(
        rep_fix.errors().iter().any(|d| d.layer == 3 && d.message.contains("txinr.fldfix")),
        "Expected Layer 3 missing label error for txinr.fldfix: {:?}",
        rep_fix.errors()
    );
}

#[test]
fn test_scoped_validate_filter_and_ses_ui_parity_warnings() {
    let tmp = tempdir().unwrap();
    let act = tmp.path().join("dev_act [EXTce01108]");
    let ses_inr = act.join("tx").join("session").join("inr");
    let ses_cmg = act.join("tx").join("session").join("cmg");
    let lbl_dir = act.join("tx").join("label");
    fs::create_dir_all(&ses_inr).unwrap();
    fs::create_dir_all(&ses_cmg).unwrap();
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();
    let mut af = AdminFile::new();
    af.after_get("tx/label/txinr1110m000.lbl");
    af.after_get("tx/label/txinr.cmd.lbl");
    af.after_get("tx/label/txinr.f1.lbl");
    af.save_to_path(&act.join(".admin")).unwrap();

    fs::write(
        lbl_dir.join("txinr1110m000.lbl"),
        generate_label_xml_with_context("txinr1110m000", "INR", "B61O_a_ext", "EXTce01108", None, None, 2),
    ).unwrap();
    fs::write(
        lbl_dir.join("txinr.cmd.lbl"),
        generate_label_xml_with_context("txinr.cmd", "Run", "B61O_a_ext", "EXTce01108", None, None, 10),
    ).unwrap();
    fs::write(
        lbl_dir.join("txinr.f1.lbl"),
        generate_label_xml_with_context("txinr.f1", "F1", "B61O_a_ext", "EXTce01108", None, None, 1),
    ).unwrap();

    // Unrelated broken legacy session
    fs::write(
        ses_cmg.join("txcmg9990m000.ses"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>txcmg9990m000</name><descriptionReference>txcmg.broken_missing</descriptionReference></DR_Controller>"#,
    ).unwrap();

    // Target session with showAsButton=false, overlapping row/col, and script-form parity mismatches
    fs::write(
        ses_inr.join("txinr1110m000.ses"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><name>txinr1110m000</name><descriptionReference>txinr1110m000</descriptionReference><FormCommand><name>exec.run</name><descriptionReference>txinr.cmd</descriptionReference><type>1</type><activationType>5</activationType><activationName>missing.cmd.fn</activationName><showAsButton>false</showAsButton></FormCommand><Form><PhysicalFormLayout><FormField><fieldName>form.unbound1</fieldName><fieldLabel>inr.f1</fieldLabel><groupID>2</groupID><rowScreenPosition>1</rowScreenPosition><columnScreenPosition>44</columnScreenPosition></FormField><FormField><fieldName>form.unbound2</fieldName><fieldLabel>inr.f1</fieldLabel><groupID>2</groupID><rowScreenPosition>1</rowScreenPosition><columnScreenPosition>44</columnScreenPosition></FormField></PhysicalFormLayout></Form><DR_Module><name>txinr1110m000</name><Source><expression>declaration:
    extern domain tcitem form.unbound1
functions:
function extern void other.fn()
{
}
</expression><sourceType>1</sourceType></Source></DR_Module></DR_Controller>"#,
    ).unwrap();

    let mut v = ln_model::validator::ActivityValidator::new(act.clone(), false, false);
    v.set_scope(vec!["txinr*".to_string()], vec![]);
    let report = v.run();

    assert_eq!(report.errors().len(), 0, "Scoped validate must ignore txcmg9990m000 error: {:?}", report.errors());
    let warns: Vec<String> = report.warnings().into_iter().map(|d| d.message.clone()).collect();
    assert!(warns.iter().any(|m| m.contains("showAsButton")), "Expected showAsButton warning: {warns:?}");
    assert!(warns.iter().any(|m| m.contains("overlap")), "Expected rowScreenPosition overlap warning: {warns:?}");
    assert!(warns.iter().any(|m| m.contains("form.unbound2") && m.contains("extern")), "Expected missing extern warning for form.unbound2: {warns:?}");
    assert!(!warns.iter().any(|m| m.contains("form.unbound1") && m.contains("extern")), "form.unbound1 IS extern and must not warn: {warns:?}");
    assert!(warns.iter().any(|m| m.contains("missing.cmd.fn")), "Expected missing activationName warning: {warns:?}");
}

#[test]
fn test_label_variant_validation_rules_and_utf8() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let lbl_dir = act.join("tx").join("label");
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    let mut af = AdminFile::new();

    // 1. Obsolete label without <LabelVariant> -> Error
    fs::write(
        lbl_dir.join("txcmg.old.lbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Label><name>txcmg.old</name><description>Old</description><helpText>Old</helpText></DR_Label>"#,
    ).unwrap();
    af.after_get("tx/label/txcmg.old.lbl");

    // 2. <length> shorter than description -> Error
    fs::write(
        lbl_dir.join("txcmg.short.lbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Label><name>txcmg.short</name><LabelVariant><keyword>REMARK</keyword><isActive>1</isActive><description>Remark Cheque</description><height>1</height><length>5</length><context>1</context><language>2</language></LabelVariant></DR_Label>"#,
    ).unwrap();
    af.after_get("tx/label/txcmg.short.lbl");

    // 3. <length> larger than description + keyword > 10 chars -> Warnings (not Errors)
    fs::write(
        lbl_dir.join("txcmg.pad.lbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Label><name>txcmg.pad</name><LabelVariant><keyword>EXPORT CSV LONG</keyword><isActive>1</isActive><description>Export CSV</description><height>1</height><length>16</length><context>1</context><language>2</language></LabelVariant></DR_Label>"#,
    ).unwrap();
    af.after_get("tx/label/txcmg.pad.lbl");

    // 4. Valid UTF-8 Thai enum label (7 chars) -> 0 diagnostics
    fs::write(
        lbl_dir.join("txcmg.rmkc005.lbl"),
        generate_label_xml_with_context("txcmg.rmkc005", "รับเช็ค", "B61O_a_ext", "EXTce01107", None, None, 3),
    ).unwrap();
    af.after_get("tx/label/txcmg.rmkc005.lbl");
    af.save_to_path(&act.join(".admin")).unwrap();

    let report = validate_activity(act, false, false);
    let errs: Vec<String> = report.errors().into_iter().map(|d| d.message.clone()).collect();
    let warns: Vec<String> = report.warnings().into_iter().map(|d| d.message.clone()).collect();

    assert!(errs.iter().any(|m| m.contains("missing required <LabelVariant>")), "Expected missing LabelVariant error: {errs:?}");
    assert!(errs.iter().any(|m| m.contains("shorter than <description> length")), "Expected short length error: {errs:?}");
    assert!(!errs.iter().any(|m| m.contains("exceeds <description> length")), "Padded length should warn, not error: {errs:?}");
    assert!(warns.iter().any(|m| m.contains("exceeds <description> length")), "Expected padded length warning: {warns:?}");
    assert!(warns.iter().any(|m| m.contains("exceeds LN Studio 10-character limit")), "Expected keyword > 10 warning: {warns:?}");
    assert!(!report.diagnostics.iter().any(|d| d.file_path.contains("txcmg.rmkc005")), "Valid Thai label should have 0 diagnostics");
}

#[test]
fn test_domain_enum_facets_documentation_and_context3_validation() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let dmn_dir = act.join("tx").join("domain");
    let lbl_dir = act.join("tx").join("label");
    fs::create_dir_all(&dmn_dir).unwrap();
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    let mut af = AdminFile::new();

    // Bad enum domain: missing <documentation/>, uses maxLength, missing label txcmg.bad010
    fs::write(
        dmn_dir.join("txcmg.bad.dmn"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.bad</name><Version><documentation/></Version><Enumeration><descriptionReference>txcmg.bad010</descriptionReference><description>One</description><name>one</name><position>10</position></Enumeration><datatype><Facet><value>20</value><type>maxLength</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    ).unwrap();
    af.after_get("tx/domain/txcmg.bad.dmn");

    // Good enum domain whose label has context=1 instead of context=3
    fs::write(
        dmn_dir.join("txcmg.ctx1.dmn"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.ctx1</name><Version><documentation/></Version><documentation/><Enumeration><descriptionReference>txcmg.ctx1010</descriptionReference><description>One</description><name>one</name><position>10</position></Enumeration><datatype><Facet><value>20</value><type>totalDigits</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    ).unwrap();
    af.after_get("tx/domain/txcmg.ctx1.dmn");
    fs::write(
        lbl_dir.join("txcmg.ctx1010.lbl"),
        generate_label_xml_with_context("txcmg.ctx1010", "One", "B61O_a_ext", "EXTce01107", None, None, 1),
    ).unwrap();
    af.after_get("tx/label/txcmg.ctx1010.lbl");

    // Good enum domain with valid context=3 label
    fs::write(
        dmn_dir.join("txcmg.ok.dmn"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.ok</name><Version><documentation/></Version><documentation/><Enumeration><descriptionReference>txcmg.ok010</descriptionReference><description>รับเช็ค</description><name>ok01</name><position>10</position></Enumeration><datatype><Facet><value>20</value><type>totalDigits</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    ).unwrap();
    af.after_get("tx/domain/txcmg.ok.dmn");
    fs::write(
        lbl_dir.join("txcmg.ok010.lbl"),
        generate_label_xml_with_context("txcmg.ok010", "รับเช็ค", "B61O_a_ext", "EXTce01107", None, None, 3),
    ).unwrap();
    af.after_get("tx/label/txcmg.ok010.lbl");

    af.save_to_path(&act.join(".admin")).unwrap();

    let report = validate_activity(act, false, false);
    let errs: Vec<String> = report.errors().into_iter().map(|d| d.message.clone()).collect();
    let warns: Vec<String> = report.warnings().into_iter().map(|d| d.message.clone()).collect();

    assert!(errs.iter().any(|m| m.contains("missing <documentation/>")), "Expected missing <documentation/> error: {errs:?}");
    assert!(errs.iter().any(|m| m.contains("not maxLength")), "Expected maxLength on enum error: {errs:?}");
    assert!(errs.iter().any(|m| m.contains("missing required <Facet><type>totalDigits</type>")), "Expected missing totalDigits error: {errs:?}");
    assert!(warns.iter().any(|m| m.contains("txcmg.ctx1010") && m.contains("<context>3</context>")), "Expected context 3 warning: {warns:?}");
    assert!(!report.diagnostics.iter().any(|d| d.file_path.contains("txcmg.ok")), "Valid enum domain should have 0 diagnostics");

    // Strict mode checks missing enum label and elevates context=3 warning to error
    let strict_rep = validate_activity(act, true, false);
    assert!(strict_rep.errors().iter().any(|d| d.layer == 3 && d.message.contains("txcmg.bad010")), "Expected missing enum label error: {:?}", strict_rep.errors());
    assert!(strict_rep.errors().iter().any(|d| d.layer == 3 && d.message.contains("txcmg.ctx1010")), "Expected strict context 3 error: {:?}", strict_rep.errors());
}

#[test]
fn test_referenced_unpushed_label_and_domain_block() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let lbl_dir = act.join("tx").join("label");
    let dmn_dir = act.join("tx").join("domain");
    let tbl_dir = act.join("tx").join("table").join("cmg");
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::create_dir_all(&dmn_dir).unwrap();
    fs::create_dir_all(&tbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    fs::write(
        lbl_dir.join("txcmg011.lbl"),
        generate_label_xml_with_context("txcmg011", "Billing", "B61O_a_ext", "EXTce01107", None, None, 2),
    ).unwrap();
    fs::write(
        lbl_dir.join("txtxcmg011.rmkc.lbl"),
        generate_label_xml_with_context("txtxcmg011.rmkc", "Remark Cheque", "B61O_a_ext", "EXTce01107", None, None, 1),
    ).unwrap();
    fs::write(
        lbl_dir.join("txcmg.rmkc005.lbl"),
        generate_label_xml_with_context("txcmg.rmkc005", "รับเช็ค", "B61O_a_ext", "EXTce01107", None, None, 3),
    ).unwrap();
    fs::write(
        dmn_dir.join("txcmg.rmkc.dmn"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.rmkc</name><Version><documentation/></Version><documentation/><Enumeration><descriptionReference>txcmg.rmkc005</descriptionReference><description>รับเช็ค</description><name>rmkc01</name><position>5</position></Enumeration><datatype><Facet><value>20</value><type>totalDigits</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    ).unwrap();
    fs::write(
        tbl_dir.join("txcmg011.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg011</name><descriptionReference>txcmg011</descriptionReference><Column><name>rmkc</name><descriptionReference>txtxcmg011.rmkc</descriptionReference><datatype><nativeDatatype>7</nativeDatatype><name>txcmg.rmkc</name></datatype></Column><Index><name>1</name><IndexColumn><column>rmkc</column></IndexColumn></Index></DR_Table>"#,
    ).unwrap();

    let mut af = AdminFile::new();
    af.after_checkout("tx/table/cmg/txcmg011.tbl");
    af.after_get("tx/label/txcmg011.lbl");
    af.after_create("tx/label/txtxcmg011.rmkc.lbl");
    af.after_create("tx/label/txcmg.rmkc005.lbl");
    af.after_create("tx/domain/txcmg.rmkc.dmn");
    af.save_to_path(&act.join(".admin")).unwrap();

    // Unpushed (is_created && is_dirty) referenced by checked-out table and domain -> blocking Layer 3 errors
    let rep_before = validate_activity(act, false, false);
    let l3_errs: Vec<String> = rep_before.errors().into_iter().filter(|d| d.layer == 3).map(|d| d.message.clone()).collect();
    assert!(l3_errs.iter().any(|m| m.contains("[LOCAL-ONLY / UNPUSHED]") && m.contains("txtxcmg011.rmkc")), "Expected unpushed label block: {l3_errs:?}");
    assert!(l3_errs.iter().any(|m| m.contains("[LOCAL-ONLY / UNPUSHED]") && m.contains("txcmg.rmkc005")), "Expected unpushed enum label block: {l3_errs:?}");
    assert!(l3_errs.iter().any(|m| m.contains("[LOCAL-ONLY / UNPUSHED]") && m.contains("txcmg.rmkc")), "Expected unpushed domain block: {l3_errs:?}");

    // Simulate put-component (after_put clears is_dirty while keeping is_created=true)
    af.after_put("tx/label/txtxcmg011.rmkc.lbl");
    af.after_put("tx/label/txcmg.rmkc005.lbl");
    af.after_put("tx/domain/txcmg.rmkc.dmn");
    af.save_to_path(&act.join(".admin")).unwrap();

    let rep_after = validate_activity(act, true, false);
    assert!(
        !rep_after.errors().iter().any(|d| d.message.contains("[LOCAL-ONLY / UNPUSHED]")),
        "After after_put(), Layer 3 unpushed blocking errors must clear: {:?}",
        rep_after.errors()
    );
}

#[test]
fn test_validator_l3_inherited_std_labels_and_sel_use_no_false_positives() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let lbl_dir = act.join("tx").join("label");
    let ses_dir = act.join("tx").join("session").join("wmd");
    fs::create_dir_all(&lbl_dir).unwrap();
    fs::create_dir_all(&ses_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    fs::write(
        lbl_dir.join("txwmd5430m000.lbl"),
        generate_label_xml_with_context("txwmd5430m000", "Print HU", "B61O_a_ext", "EXTce01107", None, None, 2),
    )
    .unwrap();

    let ses_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Session><name>txwmd5430m000</name><descriptionReference>txwmd5430m000</descriptionReference><toTable>whwmd530</toTable><selectionGroup>true</selectionGroup><FormField><fieldName>sel.use.whwmd530</fieldName><fieldLabel>whgen.h.unit</fieldLabel></FormField><FormField><fieldName>hu.f</fieldName><fieldLabel>gen.from.uc</fieldLabel></FormField><FormField><fieldName>hu.t</fieldName><fieldLabel>gen.to.uc</fieldLabel></FormField><FormField><fieldName>sep.f</fieldName><fieldLabel>gen.hyphen</fieldLabel></FormField><DR_Module><Source><expression><![CDATA[declaration:
    extern domain whwmd.huid hu.f, hu.t
    extern domain tcmcs.str1 sep.f
]]></expression></Source></DR_Module></DR_Session>"#;
    fs::write(ses_dir.join("txwmd5430m000.ses"), ses_xml).unwrap();

    let mut af = AdminFile::new();
    af.after_get("tx/label/txwmd5430m000.lbl");
    af.after_checkout("tx/session/wmd/txwmd5430m000.ses");
    af.save_to_path(&act.join(".admin")).unwrap();

    let report = validate_activity(act, true, false);
    let l3: Vec<_> = report.diagnostics.iter().filter(|d| d.layer == 3).collect();
    assert!(
        l3.is_empty(),
        "Expected 0 Layer 3 diagnostics for inherited gen.*/whgen.* labels and sel.use.whwmd530, got: {l3:?}"
    );
}

#[test]
fn test_layer2_checks_all_12_types_against_tde_schema_0640() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    // Generate all 12 valid component types via YAML compiler
    let valid_yaml = r#"
version_id: B61O_a_ext
application: EXTce01107
labels:
  - { name: txcmg.lbl1, description: Label One }
domains:
  - { name: txcmg.dmn1, datatype: string, length: 20, description: Domain One }
tables:
  - code: txcmg011
    description: Table One
    module: cmg
    fields:
      - { name: btno, domain: tcmcs.long, type: long, mandatory: true }
    indices:
      - { id: 1, columns: [btno], primary_key: true }
sessions:
  - { code: txcmg0110m000, description: Session One, table: txcmg011 }
libraries:
  - { code: txcmgdll01, module: cmg, type: dll, description: Lib One }
menus:
  - code: txgld0000m001
    module: gld
    description: Menu One
    choices:
      - { position: 10, type: session, target: txcmg0110m000, description: Open }
reports:
  - { code: txcmg04010100, module: cmg, description: Report One }
messages:
  - { code: txcmg0001, description: Msg One, severity: "3", text: "Error" }
questions:
  - { code: txcmg0002, description: Qst One, severity: "2", domain: tcyesno, default_answer: yes, text: "Ok?" }
functions:
  - { code: txcmgf001, module: cmg, description: Fn One }
additionals:
  - { code: txcmgcfg, module: cmg, description: Add One, content: "{}" }
business_objects:
  - { code: txcmgbus01, module: cmg, description: Bus One }
"#;
    ln_model::compile_schema_to_tde(valid_yaml, act, true, Some("2026-01-01T00:00:00Z")).unwrap();

    let ok_report = validate_activity(act, true, false);
    let l2_diags: Vec<_> = ok_report.diagnostics.iter().filter(|d| d.layer == 2).collect();
    assert!(
        l2_diags.is_empty(),
        "Expected 0 Layer 2 diagnostics for all 12 schema-true components, got: {l2_diags:?}"
    );

    // Inject invalid tags into remaining component types (.msg, .add, .bus, .fnc, .mnu, .lib)
    fs::write(
        act.join("tx/message/txcmg0001.msg"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Message><name>txcmg0001</name><MessageTranslation><language>2</language><text>Invalid tag</text></MessageTranslation></DR_Message>"#,
    ).unwrap();
    fs::write(
        act.join("tx/additional/cmg/txcmgcfg.add"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_AdditionalFile><name>txcmgcfg</name><FileContent><content>bad</content></FileContent></DR_AdditionalFile>"#,
    ).unwrap();
    fs::write(
        act.join("tx/businessobject/cmg/txcmgbus01.bus"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_BusinessObject><name>txcmgbus01</name><bogusBusField>x</bogusBusField></DR_BusinessObject>"#,
    ).unwrap();
    fs::write(
        act.join("tx/function/cmg/txcmgf001.fnc"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Module><name>txcmgf001</name><bogusFncField>x</bogusFncField></DR_Module>"#,
    ).unwrap();
    fs::write(
        act.join("tx/menu/gld/txgld0000m001.mnu"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Menu><name>txgld0000m001</name><bogusMenuField>x</bogusMenuField></DR_Menu>"#,
    ).unwrap();
    fs::write(
        act.join("tx/library/cmg/txcmgdll01.lib"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Module><name>txcmgdll01</name><bogusLibField>x</bogusLibField></DR_Module>"#,
    ).unwrap();

    let bad_report = validate_activity(act, false, false);
    let l2_msgs: Vec<String> = bad_report
        .diagnostics
        .iter()
        .filter(|d| d.layer == 2)
        .map(|d| d.message.clone())
        .collect();
    for needle in ["text", "content", "bogusBusField", "bogusFncField", "bogusMenuField", "bogusLibField"] {
        assert!(
            l2_msgs.iter().any(|m| m.contains(needle)),
            "Expected Layer 2 schema inspection to catch '{needle}', got: {l2_msgs:?}"
        );
    }
}

#[test]
fn test_layer4_audits_table_dal_scripts_in_dal2_mode() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let tbl_dir = act.join("tx/table/cmg");
    fs::create_dir_all(&tbl_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    // Script intentionally omits #include <bic_dal2> so only explicit mode="dal2" triggers DAL001/DAL005
    let dal_script = "table ttxcmg011\nfunction extern long before.save.object(long mode)\n{\n\tmessage(\"forbidden ui in dal\")\n\tcommit.transaction()\n\treturn(0)\n}\n";
    let tbl_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg011</name><Column><name>btno</name><datatype><nativeDatatype>3</nativeDatatype></datatype></Column><Index><name>1</name><IndexColumn><column>btno</column></IndexColumn></Index><DR_Module><Source><expression>{}</expression></Source></DR_Module></DR_Table>"#,
        dal_script.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    );
    fs::write(tbl_dir.join("txcmg011.tbl"), tbl_xml).unwrap();
    let mut af = AdminFile::new();
    af.after_create("tx/table/cmg/txcmg011.tbl");
    af.save_to_path(&act.join(".admin")).unwrap();

    let report = validate_activity(act, false, false);
    let l4_msgs: Vec<String> = report
        .diagnostics
        .iter()
        .filter(|d| d.layer == 4)
        .map(|d| d.message.clone())
        .collect();
    assert!(
        l4_msgs.iter().any(|m| m.contains("DAL001") || m.contains("DAL005") || m.contains("commit.transaction")),
        "Expected Layer 4 to audit .tbl in dal2 mode and trigger DAL001/DAL005, got: {l4_msgs:?}"
    );
}

#[test]
fn test_layer3_honors_server_domains_on_report_input_fields() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let rpt_dir = act.join("tx/report/cmg");
    fs::create_dir_all(&rpt_dir).unwrap();
    fs::write(act.join(".project"), "<projectDescription/>").unwrap();

    let rpt_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Report><name>txcmg04010100</name><InputField><fieldname>txval</fieldname><domain>txcmg.srvdom</domain></InputField></DR_Report>"#;
    fs::write(rpt_dir.join("txcmg04010100.rpt"), rpt_xml).unwrap();
    let mut af = AdminFile::new();
    af.after_create("tx/report/cmg/txcmg04010100.rpt");
    af.save_to_path(&act.join(".admin")).unwrap();

    // Offline without server_domains -> warns about unknown activity domain txcmg.srvdom
    let offline_rep = validate_activity(act, false, false);
    assert!(
        offline_rep.warnings().iter().any(|d| d.layer == 3 && d.message.contains("txcmg.srvdom")),
        "Expected offline warning for unknown txcmg.srvdom: {:?}",
        offline_rep.warnings()
    );

    // Online with server_domains containing txcmg.srvdom -> no unknown domain warning
    let mut v = ln_model::validator::ActivityValidator::new(act.to_path_buf(), false, false);
    v.set_online_domains(["txcmg.srvdom".to_string()].into_iter().collect());
    v.run();
    assert!(
        !v.report.diagnostics.iter().any(|d| d.layer == 3 && d.message.contains("txcmg.srvdom")),
        "Expected server_domains to suppress unknown domain warning for txcmg.srvdom: {:?}",
        v.report.diagnostics
    );
}
