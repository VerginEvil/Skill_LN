use ln_eclipse_compat::{
    PropertyBucket, ProjectProperties, StudioProjectSettings,
};
use tempfile::tempdir;

#[test]
fn test_property_bucket_basic_roundtrip() {
    let mut bucket = PropertyBucket::new();
    bucket.set_property("Label", "dev_natt_v01108-1", "", "");
    bucket.set_property("labelUUID", "11111111-2222-3333-4444-555555555555", "", "");
    bucket.set_property("ApplicationRelease", "10.8", "", "");
    bucket.set_property("generateComponentSourceFiles", "true", "IStudio_Core", "");

    let bytes = bucket.serialize().unwrap();
    let reloaded = PropertyBucket::deserialize(&bytes).unwrap();

    assert_eq!(reloaded.get_property("Label", "", ""), Some("dev_natt_v01108-1"));
    assert_eq!(reloaded.get_property("labelUUID", "", ""), Some("11111111-2222-3333-4444-555555555555"));
    assert_eq!(reloaded.get_property("ApplicationRelease", "", ""), Some("10.8"));
    assert_eq!(reloaded.get_property("generateComponentSourceFiles", "IStudio_Core", ""), Some("true"));
}

#[test]
fn test_project_properties_and_studio_settings_helpers() {
    let mut bucket = PropertyBucket::new();
    let props = ProjectProperties {
        application_release: Some("10.8".into()),
        customer: Some("INFOR".into()),
        description: Some("My Test Activity".into()),
        environment: Some("dev_env".into()),
        label: Some("my_label".into()),
        label_uuid: Some("uuid-1234".into()),
        language: Some("2".into()),
        package: Some("tx".into()),
        package_combination: Some("tx_vrc".into()),
        package_vrc: Some("B61U_a_live".into()),
        project_server: Some("srv".into()),
        server_user: Some("user".into()),
        solution: Some("sol".into()),
        task_version_id: Some("1001".into()),
        use_proxy: Some("false".into()),
        user: Some("dev".into()),
        version: Some("10.8.0".into()),
        vrc: Some("B61_dev".into()),
        workspace_root: Some(r"C:\workspace".into()),
    };
    props.apply_to_bucket(&mut bucket, "");

    let settings = StudioProjectSettings {
        generate_component_source_files: Some(true),
        generate_form_source_files: Some(false),
        generate_menu_source_files: Some(true),
        generate_report_source_files: Some(false),
    };
    settings.apply_to_bucket(&mut bucket, "");

    let read_props = ProjectProperties::from_bucket(&bucket, "");
    assert_eq!(read_props.label, Some("my_label".into()));
    assert_eq!(read_props.task_version_id, Some("1001".into()));
    assert_eq!(read_props.package_vrc, Some("B61U_a_live".into()));

    let read_settings = StudioProjectSettings::from_bucket(&bucket, "");
    assert_eq!(read_settings.generate_component_source_files, Some(true));
    assert_eq!(read_settings.generate_form_source_files, Some(false));
    assert_eq!(read_settings.generate_menu_source_files, Some(true));
    assert_eq!(read_settings.generate_report_source_files, Some(false));
}

#[test]
fn test_properties_index_golden_binary_roundtrip() {
    let dir = tempdir().unwrap();
    let prop_file = dir.path().join("properties.index");

    let mut bucket = PropertyBucket::new();
    bucket.set_property("Label", "dev_act_v01108-1", "", "");
    bucket.set_property("TaskVersionID", "88219", "", "");
    bucket.set_property("generateComponentSourceFiles", "true", "IStudio_Core", "");
    bucket.save_to_path(&prop_file).unwrap();

    let raw = std::fs::read(&prop_file).unwrap();
    // Eclipse PropertyBucket v1 header byte
    assert_eq!(raw[0], ln_eclipse_compat::properties_index::VERSION);
    assert!(raw.windows(b"dev_act_v01108-1".len()).any(|w| w == b"dev_act_v01108-1"));
    assert!(raw.windows(b"IStudio_Core".len()).any(|w| w == b"IStudio_Core"));

    let reloaded = PropertyBucket::load_from_path(&prop_file).unwrap();
    assert_eq!(reloaded, bucket);
    assert_eq!(reloaded.get_property("Label", "", ""), Some("dev_act_v01108-1"));
    assert_eq!(reloaded.get_property("TaskVersionID", "", ""), Some("88219"));
    assert_eq!(
        reloaded.get_property("generateComponentSourceFiles", "IStudio_Core", ""),
        Some("true")
    );
    assert_eq!(reloaded.serialize().unwrap(), raw);
}
