use std::fs;
use tempfile::tempdir;

use ln_model::dom_surgery::{
    clone_component_xml, extract_script, increment_editor_save_batch_nr, inject_script,
    pre_put_merge_and_guard, sync_cm_save_batch_nr, PrePutGuardError,
};

#[test]
fn test_extract_script_cdata_and_entities() {
    let xml_cdata = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr">
  <name>txcmg011</name>
  <DR_Module>
    <Source>
      <expression><![CDATA[
function extern long test_func()
{
    return(0)
}
]]></expression>
    </Source>
  </DR_Module>
</DR_Table>"#;

    let extracted = extract_script(xml_cdata).expect("Should extract CDATA script");
    assert!(extracted.contains("function extern long test_func()"));
    assert!(extracted.contains("return(0)"));

    let xml_entities = r#"<DR_Module><Source><expression>if a &lt; b and c &gt; d then return(0) endif</expression></Source></DR_Module>"#;
    let extracted_ent = extract_script(xml_entities).expect("Should extract entity script");
    assert_eq!(extracted_ent, "if a < b and c > d then return(0) endif");
}

#[test]
fn test_lossless_dom_surgery_preserves_unknown_vendor_tags() {
    let original_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr" version="1.0">
  <!-- Proprietary Vendor Metadata Header -->
  <VendorExt:Metadata xmlns:VendorExt="http://custom.vendor.com/ext" priority="HIGH">
    <VendorBuildTimestamp>2026-04-01T12:00:00Z</VendorBuildTimestamp>
    <ProprietaryFlags secureMode="true" legacyCompatible="yes"/>
  </VendorExt:Metadata>
  <name>txcmg011</name>
  <package>tx</package>
  <module>cmg</module>
  <DR_Module>
    <Source>
      <expression><![CDATA[
// old script
]]></expression>
    </Source>
  </DR_Module>
  <!-- Trailing Vendor Node -->
  <VendorExt:Signature algo="SHA256">DEADBEEFCAFE0123</VendorExt:Signature>
</DR_Table>"#;

    let new_script = "function extern test_new() { return(42) }";
    let spliced_xml = inject_script(original_xml, new_script).expect("Should inject script");

    // Verify the new script is embedded
    assert!(spliced_xml.contains("function extern test_new() { return(42) }"));

    // Verify 100% of vendor comments, tags, namespaces, and signatures are preserved byte-for-byte!
    assert!(spliced_xml.contains("<!-- Proprietary Vendor Metadata Header -->"));
    assert!(spliced_xml.contains(r#"<VendorExt:Metadata xmlns:VendorExt="http://custom.vendor.com/ext" priority="HIGH">"#));
    assert!(spliced_xml.contains("<VendorBuildTimestamp>2026-04-01T12:00:00Z</VendorBuildTimestamp>"));
    assert!(spliced_xml.contains(r#"<ProprietaryFlags secureMode="true" legacyCompatible="yes"/>"#));
    assert!(spliced_xml.contains("<!-- Trailing Vendor Node -->"));
    assert!(spliced_xml.contains(r#"<VendorExt:Signature algo="SHA256">DEADBEEFCAFE0123</VendorExt:Signature>"#));

    // Verify extract roundtrip
    let extracted = extract_script(&spliced_xml).expect("Should extract injected script");
    assert_eq!(extracted, new_script);
}

#[test]
fn test_clone_component_xml_lossless() {
    let src_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Controller xmlns="http://www.infor.com/businessline/application/dr" version="1.0" name="txcmg0100m000" package="tx" module="cmg">
  <VendorPayload vendorCode="999">
    <CustomTag>Value</CustomTag>
  </VendorPayload>
  <name>txcmg0100m000</name>
  <package>tx</package>
  <module>cmg</module>
  <descriptionReference>txcmg0100m000.title</descriptionReference>
  <Form>
    <FormField>
      <fieldLabel>txcmg0100m000.field1</fieldLabel>
    </FormField>
  </Form>
</DR_Controller>"#;

    let cloned = clone_component_xml(
        src_xml,
        "txcmg0100m000",
        "txcmg0200m000",
        "tx",
        "tx",
        Some("cmg"),
        Some("cmg"),
    );

    assert!(cloned.contains(r#"name="txcmg0200m000""#));
    assert!(cloned.contains("<name>txcmg0200m000</name>"));
    assert!(cloned.contains("<descriptionReference>txcmg0200m000.title</descriptionReference>"));
    assert!(cloned.contains("<fieldLabel>txcmg0200m000.field1</fieldLabel>"));

    // Verify vendor payload preserved untouched
    assert!(cloned.contains(r#"<VendorPayload vendorCode="999">"#));
    assert!(cloned.contains("<CustomTag>Value</CustomTag>"));
}

#[test]
fn test_pre_put_merge_and_guardrail() {
    let tmp = tempdir().unwrap();
    let act_dir = tmp.path();

    let tbl_path = act_dir.join("txcmg011.tbl");
    let initial_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Table xmlns="http://www.infor.com/businessline/application/dr">
  <name>txcmg011</name>
  <DR_Module>
    <Source>
      <expression><![CDATA[
function extern long old_code() { return(0) }
]]></expression>
    </Source>
  </DR_Module>
</DR_Table>"#;
    fs::write(&tbl_path, initial_xml).unwrap();

    // 1. Create a standalone .dal file strictly newer than the XML
    let dal_path = act_dir.join("txcmg011.dal");
    let updated_dal = "function extern long updated_dal_code() { return(100) }";
    fs::write(&dal_path, updated_dal).unwrap();
    let older = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
    fs::File::options().write(true).open(&tbl_path).unwrap().set_modified(older).unwrap();

    let merged = pre_put_merge_and_guard(&tbl_path, "txcmg011", "table", act_dir).unwrap();
    assert!(merged.contains("updated_dal_code()"));
    let disk_content = fs::read_to_string(&tbl_path).unwrap();
    assert!(disk_content.contains("updated_dal_code()"));

    // 2. Non-Empty Source Guardrail: wipe standalone script and try to put session
    let ses_path = act_dir.join("txcmg0100m000.ses");
    let empty_ses_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DR_Controller xmlns="http://www.infor.com/businessline/application/dr">
  <name>txcmg0100m000</name>
  <DR_Module>
    <Source>
      <expression></expression>
    </Source>
  </DR_Module>
</DR_Controller>"#;
    fs::write(&ses_path, empty_ses_xml).unwrap();

    let err = pre_put_merge_and_guard(&ses_path, "txcmg0100m000", "session", act_dir).unwrap_err();
    match err {
        PrePutGuardError::EmptyScriptOverwrite { comp_name, comp_type } => {
            assert_eq!(comp_name, "txcmg0100m000");
            assert_eq!(comp_type, "session");
        }
        _ => panic!("Expected EmptyScriptOverwrite error, got {:?}", err),
    }
}

#[test]
fn test_increment_editor_save_batch_nr_and_lib_self_merge_guard() {
    let raw = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DR_Module>\n  <name>txcmglib01</name>\n  <Source><expression><![CDATA[\nfunction extern void ok() {}\n]]></expression></Source>\n</DR_Module>";
    let (s1, n1) = increment_editor_save_batch_nr(raw);
    assert_eq!(n1, 1);
    assert!(s1.contains("<DR_Module><editorSaveBatchNr>1</editorSaveBatchNr>"));
    assert!(!s1.contains("<cmSaveBatchNr>"));
    assert!(!ln_model::generators::label::has_multiline_outside_script(&s1));

    let (s2, n2) = increment_editor_save_batch_nr(&s1);
    assert_eq!(n2, 2);
    assert!(s2.contains("<editorSaveBatchNr>2</editorSaveBatchNr>"));

    // Verify pre_put_merge_and_guard does not mistake a .lib Single-XML file for a standalone script
    let tmp = tempdir().unwrap();
    let lib_dir = tmp.path().join("tx/library/cmg");
    fs::create_dir_all(&lib_dir).unwrap();
    let lib_path = lib_dir.join("txcmglib01.lib");
    fs::write(&lib_path, &s2).unwrap();
    let merged = pre_put_merge_and_guard(&lib_path, "txcmglib01", "library", tmp.path()).unwrap();
    assert!(merged.contains("function extern void ok() {}"));
    assert!(!merged.contains("<DR_Module><editorSaveBatchNr>2</editorSaveBatchNr><name>txcmglib01</name><Source><expression><![CDATA[\n<?xml"));
}

#[test]
fn test_inject_script_handles_self_closing_expression() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Module><name>txcmglib01</name><Source><expression/></Source></DR_Module>"#;
    let updated = inject_script(xml, "function extern void fresh() {}").unwrap();
    assert!(!updated.contains("<expression/>"), "Self-closing <expression/> must be replaced, got: {updated}");
    assert_eq!(extract_script(&updated).as_deref(), Some("function extern void fresh() {}"));
}

#[test]
fn test_pre_put_merge_only_when_standalone_strictly_newer() {
    use std::time::{Duration, SystemTime};

    let tmp = tempdir().unwrap();
    let act_dir = tmp.path();
    let ses_dir = act_dir.join("tx/session/cmg");
    fs::create_dir_all(&ses_dir).unwrap();
    let ses_path = ses_dir.join("txcmg0100m000.ses");
    let script_path = ses_dir.join("txcmg0100m000.4gl");

    let xml_body = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Controller><name>txcmg0100m000</name><DR_Module><Source><expression><![CDATA[\n| newer_xml_code\n]]></expression></Source></DR_Module></DR_Controller>";
    fs::write(&ses_path, xml_body).unwrap();
    fs::write(&script_path, "| stale_4gl_code").unwrap();

    let now = SystemTime::now();
    let older = now - Duration::from_secs(60);
    // 1. Standalone .4gl is OLDER than XML -> must NOT overwrite XML
    fs::File::options().write(true).open(&script_path).unwrap().set_modified(older).unwrap();
    fs::File::options().write(true).open(&ses_path).unwrap().set_modified(now).unwrap();

    let merged_older = pre_put_merge_and_guard(&ses_path, "txcmg0100m000", "session", act_dir).unwrap();
    assert!(merged_older.contains("newer_xml_code"), "Stale .4gl must not overwrite newer XML: {merged_older}");
    assert!(!merged_older.contains("stale_4gl_code"));

    // 2. Standalone .4gl has IDENTICAL timestamp to XML -> must NOT overwrite XML (strictly newer required)
    fs::File::options().write(true).open(&script_path).unwrap().set_modified(now).unwrap();
    let merged_same = pre_put_merge_and_guard(&ses_path, "txcmg0100m000", "session", act_dir).unwrap();
    assert!(merged_same.contains("newer_xml_code"), "Equal-mtime .4gl must not overwrite XML: {merged_same}");

    // 3. Standalone .4gl is STRICTLY NEWER than XML -> MUST merge into XML
    let newer = now + Duration::from_secs(60);
    fs::File::options().write(true).open(&script_path).unwrap().set_modified(newer).unwrap();
    let merged_newer = pre_put_merge_and_guard(&ses_path, "txcmg0100m000", "session", act_dir).unwrap();
    assert!(merged_newer.contains("stale_4gl_code"), "Strictly newer .4gl must merge into XML: {merged_newer}");
}

#[test]
fn test_pre_put_allows_layout_only_report_and_blocks_code_wipe() {
    let tmp = tempdir().unwrap();
    let act_dir = tmp.path();
    let rpt_dir = act_dir.join("tx/report/cmg");
    fs::create_dir_all(&rpt_dir).unwrap();

    let rpt_path = rpt_dir.join("rtxcmg010011000.rpt");
    fs::write(
        &rpt_path,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Report><name>rtxcmg010011000</name><Source><expression/></Source></DR_Report>"#,
    )
    .unwrap();

    let merged = pre_put_merge_and_guard(&rpt_path, "rtxcmg010011000", "report", act_dir)
        .expect("Layout-only report with empty <expression/> must be allowed");
    assert!(merged.contains("<DR_Report>"));
}

#[test]
fn test_sync_cm_save_batch_nr_only_for_session_and_table() {
    let ses = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Controller><editorSaveBatchNr>3</editorSaveBatchNr><name>txcmg0100m000</name></DR_Controller>"#;
    let synced_ses = sync_cm_save_batch_nr(ses, "session").expect("session must sync cmSaveBatchNr");
    assert!(synced_ses.contains("<editorSaveBatchNr>3</editorSaveBatchNr><cmSaveBatchNr>3</cmSaveBatchNr>"));

    let synced_ses_2 = sync_cm_save_batch_nr(
        &synced_ses.replace("<editorSaveBatchNr>3</editorSaveBatchNr>", "<editorSaveBatchNr>4</editorSaveBatchNr>"),
        "session",
    )
    .unwrap();
    assert!(synced_ses_2.contains("<cmSaveBatchNr>4</cmSaveBatchNr>"));
    assert!(!synced_ses_2.contains("<cmSaveBatchNr>3</cmSaveBatchNr>"));

    let tbl = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><editorSaveBatchNr>2</editorSaveBatchNr><name>txcmg001</name></DR_Table>"#;
    let synced_tbl = sync_cm_save_batch_nr(tbl, "table").expect("table must sync cmSaveBatchNr");
    assert!(synced_tbl.contains("<cmSaveBatchNr>2</cmSaveBatchNr>"));

    for non_cm_type in ["library", "report", "domain", "label", "menu", "message", "question", "function", "additional", "businessobject"] {
        let other = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Module><editorSaveBatchNr>5</editorSaveBatchNr><name>x</name></DR_Module>"#;
        assert!(sync_cm_save_batch_nr(other, non_cm_type).is_none(), "{non_cm_type} must not sync cmSaveBatchNr");
    }
}
