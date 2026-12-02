use ln_eclipse_compat::{
    MarkersFile, ProblemMarker, MarkerSeverity, AttributeValue,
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
