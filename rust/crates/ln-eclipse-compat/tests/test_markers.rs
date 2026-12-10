use ln_eclipse_compat::{
    AttributeValue, MarkerSeverity, MarkersFile, ProblemMarker, LN_PROBLEM_MARKER_TYPE,
};
use std::collections::HashMap;
use tempfile::tempdir;

#[test]
fn test_markers_basic_roundtrip() {
    let mut markers_file = MarkersFile::new();
    let mut attrs = HashMap::new();
    attrs.insert("lineNumber".to_string(), AttributeValue::Int(42));
    attrs.insert("severity".to_string(), AttributeValue::Int(2));
    attrs.insert("message".to_string(), AttributeValue::String("Variable not declared".to_string()));
    attrs.insert("isScriptProblem".to_string(), AttributeValue::Bool(true));

    markers_file.markers.push(ProblemMarker {
        id: 1001,
        marker_type: "org.eclipse.core.resources.problemmarker".to_string(),
        resource_path: "/my_activity/tx/table/cmg/txcmg011.tbl".to_string(),
        file: "tx/table/cmg/txcmg011.tbl".to_string(),
        line_number: 42,
        severity: MarkerSeverity::Error,
        message: "Variable not declared".to_string(),
        is_script_problem: true,
        creation_time: 1700000000000,
        attributes: attrs,
    });

    let bytes = markers_file.serialize().unwrap();
    let reloaded = MarkersFile::deserialize(&bytes).unwrap();

    assert_eq!(reloaded.markers.len(), 1);
    let m = &reloaded.markers[0];
    assert_eq!(m.id, 1001);
    assert_eq!(m.line_number, 42);
    assert_eq!(m.severity, MarkerSeverity::Error);
    assert_eq!(m.message, "Variable not declared");
    assert!(m.is_script_problem);
    assert_eq!(m.file, "tx/table/cmg/txcmg011.tbl");
}

#[test]
fn test_markers_golden_binary_codec_roundtrip() {
    let dir = tempdir().unwrap();
    let markers_path = dir.path().join(".markers");

    let mut markers_file = MarkersFile::new();
    let mut attrs = HashMap::new();
    attrs.insert("lineNumber".to_string(), AttributeValue::Int(15));
    attrs.insert("severity".to_string(), AttributeValue::Int(2));
    attrs.insert("message".to_string(), AttributeValue::String("Syntax error at line 15".to_string()));
    attrs.insert("isScriptProblem".to_string(), AttributeValue::Bool(true));

    markers_file.markers.push(ProblemMarker {
        id: 9999,
        marker_type: "com.infor.ln.studio.problemmarker".to_string(),
        resource_path: "/act_test/tx/session/cmg/txcmg0101m000.ses".to_string(),
        file: "tx/session/cmg/txcmg0101m000.ses".to_string(),
        line_number: 15,
        severity: MarkerSeverity::Error,
        message: "Syntax error at line 15".to_string(),
        is_script_problem: true,
        creation_time: 1700000000,
        attributes: attrs,
    });
    markers_file.save_to_path(&markers_path).unwrap();

    let raw = std::fs::read(&markers_path).unwrap();
    // Eclipse MarkerReader_3 v3 header: big-endian u32 version == 3
    assert_eq!(&raw[0..4], &[0x00, 0x00, 0x00, 0x03]);
    assert!(raw.windows(b"Syntax error at line 15".len()).any(|w| w == b"Syntax error at line 15"));
    assert!(raw.windows(b"com.infor.ln.studio.problemmarker".len()).any(|w| w == b"com.infor.ln.studio.problemmarker"));

    let loaded = MarkersFile::load_from_path(&markers_path).unwrap();
    assert_eq!(loaded.version, 3);
    assert_eq!(loaded.markers.len(), 1);
    let m = &loaded.markers[0];
    assert_eq!(m.id, 9999);
    assert_eq!(m.line_number, 15);
    assert_eq!(m.severity, MarkerSeverity::Error);
    assert_eq!(m.message, "Syntax error at line 15");
    assert_eq!(m.file, "tx/session/cmg/txcmg0101m000.ses");
    assert!(m.is_script_problem);

    let reserialized = loaded.serialize().unwrap();
    let reloaded_again = MarkersFile::deserialize(&reserialized).unwrap();
    assert_eq!(reloaded_again, loaded);
}

#[test]
fn test_markers_replace_and_clear_for_resource() {
    let mut mf = MarkersFile::new();
    let other = ProblemMarker::new_ln_script_problem(
        1,
        "/act/tx/library/cmg/other.lib",
        "/act/tx/library/cmg/other.lib",
        5,
        MarkerSeverity::Warning,
        "Other warning",
        None,
        Some(1700000000),
    );
    let old_target = ProblemMarker::new_ln_script_problem(
        2,
        "/act/tx/library/cmg/target.lib",
        "/act/tx/library/cmg/target.lib",
        10,
        MarkerSeverity::Error,
        "Old error",
        Some("before.save.object"),
        Some(1700000001),
    );
    mf.markers.push(other);
    mf.markers.push(old_target);

    let new_m = ProblemMarker::new_ln_script_problem(
        0,
        "/act/tx/library/cmg/target.lib",
        "/act/tx/library/cmg/target.lib",
        14,
        MarkerSeverity::Error,
        "New error",
        None,
        Some(1700000002),
    );
    mf.replace_markers_for_resource("/act/tx/library/cmg/target.lib", vec![new_m]);

    assert_eq!(mf.markers.len(), 2);
    assert!(mf.markers.iter().any(|m| m.file == "tx/library/cmg/other.lib"));
    let replaced = mf
        .markers
        .iter()
        .find(|m| m.file == "tx/library/cmg/target.lib")
        .unwrap();
    assert_eq!(replaced.marker_type, LN_PROBLEM_MARKER_TYPE);
    assert_eq!(replaced.line_number, 14);
    assert_eq!(replaced.message, "New error");
    assert_eq!(replaced.attributes.get("isScriptProblem"), Some(&AttributeValue::Bool(true)));
    assert_eq!(replaced.attributes.get("userEditable"), Some(&AttributeValue::Bool(false)));

    mf.clear_markers_for_resource("/act/tx/library/cmg/target.lib");
    assert_eq!(mf.markers.len(), 1);
    assert_eq!(mf.markers[0].file, "tx/library/cmg/other.lib");
}
