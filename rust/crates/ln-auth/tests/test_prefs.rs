use ln_auth::ionapi::IonapiConfig;
use ln_auth::prefs::{
    read_connectivity_prefs, read_prefs_file, sync_cloudenv_prefs, sync_connectivity_prefs,
    write_prefs_file,
};
use std::collections::BTreeMap;
use tempfile::tempdir;

#[test]
fn test_prefs_file_raw_read_write() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("test.prefs");

    let mut map = BTreeMap::new();
    map.insert("eclipse.preferences.version".into(), "1".into());
    map.insert("key:with:colons".into(), "val:with:colons".into());
    map.insert("simple".into(), "value".into());

    write_prefs_file(&file_path, &map).unwrap();

    let read_back = read_prefs_file(&file_path).unwrap();
    assert_eq!(read_back.get("eclipse.preferences.version"), Some(&"1".to_string()));
    assert_eq!(read_back.get("key:with:colons"), Some(&"val:with:colons".to_string()));
    assert_eq!(read_back.get("simple"), Some(&"value".to_string()));
}

#[test]
fn test_sync_cloudenv_prefs() {
    let dir = tempdir().unwrap();
    let prefs_path = dir.path().join("com.infor.erpln.jca.connectivity.cloudenv.prefs");

    let ionapi_json = r#"{
        "ti": "TENANT_DEV",
        "cn": "Test Env",
        "ci": "client_123",
        "cs": "secret_abc",
        "iu": "https://gateway.example.com",
        "pu": "https://auth.example.com",
        "oa": "/auth",
        "ot": "/token",
        "or": "/revoke"
    }"#;
    let config = IonapiConfig::from_str(ionapi_json).unwrap();

    sync_cloudenv_prefs(&prefs_path, "DEV", &config).unwrap();

    let props = read_prefs_file(&prefs_path).unwrap();
    assert_eq!(props.get("EnvironmentsCount"), Some(&"1".to_string()));
    assert_eq!(props.get("EnvironmentName0"), Some(&"DEV".to_string()));
    assert_eq!(props.get("TenantID0"), Some(&"TENANT_DEV".to_string()));
    assert_eq!(props.get("GatewayURL0"), Some(&"https://gateway.example.com".to_string()));
    assert_eq!(props.get("ClientID0"), Some(&"client_123".to_string()));
}

#[test]
fn test_sync_connectivity_prefs() {
    let dir = tempdir().unwrap();
    let prefs_path = dir.path().join("com.infor.erpln.jca.connectivity.prefs");

    let ionapi_json = r#"{
        "ti": "TENANT_DEV",
        "cn": "Test Env",
        "ci": "client_123",
        "cs": "secret_abc",
        "iu": "https://gateway.example.com",
        "pu": "https://auth.example.com",
        "oa": "/auth",
        "ot": "/token",
        "or": "/revoke"
    }"#;
    let config = IonapiConfig::from_str(ionapi_json).unwrap();

    sync_connectivity_prefs(&prefs_path, "DEV", &config, Some("MyProject")).unwrap();

    let conns = read_connectivity_prefs(&prefs_path).unwrap();
    assert!(conns.contains_key("ProjectServer"));
    let proj_server = conns.get("ProjectServer").unwrap();
    assert_eq!(proj_server.get("ActivationType"), Some(&"http_oauth2".to_string()));
    assert_eq!(proj_server.get("CloudEnvironment"), Some(&"DEV".to_string()));
    assert_eq!(
        proj_server.get("HostName"),
        Some(&"https://gateway.example.com/TENANT_DEV/LN/webservice".to_string())
    );

    // Dev address created
    assert!(conns.contains_key("MyProject_dev"));
    // Rt address created
    assert!(conns.contains_key("MyProject_rt"));
}

#[test]
fn test_read_connectivity_prefs_exact_index_no_1_vs_11_collision() {
    let dir = tempdir().unwrap();
    let prefs_path = dir.path().join("com.infor.erpln.jca.connectivity.prefs");
    std::fs::write(
        &prefs_path,
        "\
ConfigurationCount=12\n\
Name1=ProjectServer\n\
HostName1=https\\://server1.example.com/T/LN/webservice\n\
CloudEnvironment1=ENV_ONE\n\
http_oauth21=true\n\
Name11=Other_dev\n\
HostName11=https\\://server11.example.com/T/LN/webservice\n\
http_oauth211=false\n\
CustomAttr11=val11\n",
    )
    .unwrap();

    let conns = read_connectivity_prefs(&prefs_path).unwrap();
    let ps = conns.get("ProjectServer").expect("ProjectServer slot 1");
    assert_eq!(ps.get("_index").map(String::as_str), Some("1"));
    assert_eq!(
        ps.get("HostName").map(String::as_str),
        Some("https://server1.example.com/T/LN/webservice")
    );
    assert_eq!(ps.get("http_oauth2").map(String::as_str), Some("true"));
    assert!(
        !ps.contains_key("Name1") && !ps.contains_key("HostName1") && !ps.contains_key("CustomAttr1"),
        "Slot 1 must not absorb properties from slot 11: {ps:?}"
    );

    let other = conns.get("Other_dev").expect("Other_dev slot 11");
    assert_eq!(other.get("_index").map(String::as_str), Some("11"));
    assert_eq!(
        other.get("HostName").map(String::as_str),
        Some("https://server11.example.com/T/LN/webservice")
    );
    assert_eq!(other.get("http_oauth2").map(String::as_str), Some("false"));
    assert_eq!(other.get("CustomAttr").map(String::as_str), Some("val11"));
}

#[test]
fn test_prefs_roundtrip_escapes_backslash_and_equals() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("escape.prefs");

    let mut map = BTreeMap::new();
    map.insert(r"key\with=special:chars".into(), r"C:\work\dir\a=b:c".into());
    write_prefs_file(&file_path, &map).unwrap();

    let raw = std::fs::read_to_string(&file_path).unwrap();
    assert!(raw.contains(r"C\:\\work\\dir\\a\=b\:c"), "Expected escaped value in raw file: {raw}");
    assert!(raw.contains(r"key\\with\=special\:chars="), "Expected escaped key in raw file: {raw}");

    let decoded = read_prefs_file(&file_path).unwrap();
    assert_eq!(
        decoded.get(r"key\with=special:chars").map(String::as_str),
        Some(r"C:\work\dir\a=b:c")
    );
}

#[test]
fn test_sync_connectivity_prefs_dynamic_slots_preserve_6_and_7() {
    let dir = tempdir().unwrap();
    let prefs_path = dir.path().join("com.infor.erpln.jca.connectivity.prefs");
    std::fs::write(
        &prefs_path,
        "\
ConfigurationCount=8\n\
Name0=Debug\n\
Name1=ProjectServer\n\
HostName1=https\\://old.example.com/T/LN/webservice\n\
Name6=ExistingProj_dev\n\
Description6=Existing Dev\n\
Name7=ExistingProj_rt\n\
Description7=Existing Rt\n",
    )
    .unwrap();

    let config = IonapiConfig::from_str(
        r#"{
            "ti": "TENANT_NEW",
            "cn": "New Env",
            "ci": "client_123",
            "cs": "secret_abc",
            "iu": "https://gateway.example.com",
            "pu": "https://auth.example.com"
        }"#,
    )
    .unwrap();

    sync_connectivity_prefs(&prefs_path, "NEW_ENV", &config, Some("NewProj")).unwrap();

    let conns = read_connectivity_prefs(&prefs_path).unwrap();
    assert_eq!(
        conns.get("ExistingProj_dev").and_then(|m| m.get("_index")).map(String::as_str),
        Some("6"),
        "Slot 6 must be preserved without overwriting"
    );
    assert_eq!(
        conns.get("ExistingProj_rt").and_then(|m| m.get("_index")).map(String::as_str),
        Some("7"),
        "Slot 7 must be preserved without overwriting"
    );
    assert!(conns.contains_key("NewProj_dev"));
    assert!(conns.contains_key("NewProj_rt"));
    let new_dev_idx: usize = conns["NewProj_dev"]["_index"].parse().unwrap();
    let new_rt_idx: usize = conns["NewProj_rt"]["_index"].parse().unwrap();
    assert!(new_dev_idx >= 8 && new_rt_idx >= 8 && new_dev_idx != new_rt_idx);

    let props = read_prefs_file(&prefs_path).unwrap();
    let count: usize = props["ConfigurationCount"].parse().unwrap();
    assert!(count >= 10);

    // Re-syncing NewProj updates existing slots in-place without growing ConfigurationCount
    sync_connectivity_prefs(&prefs_path, "NEW_ENV", &config, Some("NewProj")).unwrap();
    let props2 = read_prefs_file(&prefs_path).unwrap();
    assert_eq!(props2["ConfigurationCount"], count.to_string());
}

#[test]
fn test_sync_connectivity_prefs_respects_metadata_lock() {
    let dir = tempdir().unwrap();
    let ws = dir.path();
    let settings_dir = ws
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.runtime")
        .join(".settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    let prefs_path = settings_dir.join("com.infor.erpln.jca.connectivity.prefs");
    let sentinel = "ConfigurationCount=1\nName0=Sentinel\n";
    std::fs::write(&prefs_path, sentinel).unwrap();

    let config = IonapiConfig::from_str(
        r#"{
            "ti": "T",
            "ci": "c",
            "cs": "s",
            "iu": "https://gw.example.com",
            "pu": "https://sso.example.com"
        }"#,
    )
    .unwrap();

    let lock = ln_eclipse_compat::try_acquire_workspace_lock(ws).unwrap();
    let err = sync_connectivity_prefs(&prefs_path, "DEV", &config, Some("Proj"))
        .expect_err("Must refuse write while .metadata/.lock is held");
    assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
    assert_eq!(std::fs::read_to_string(&prefs_path).unwrap(), sentinel);

    drop(lock);
    sync_connectivity_prefs(&prefs_path, "DEV", &config, Some("Proj"))
        .expect("Must succeed after lock released");
    let conns = read_connectivity_prefs(&prefs_path).unwrap();
    assert!(conns.contains_key("Proj_dev"));
}
