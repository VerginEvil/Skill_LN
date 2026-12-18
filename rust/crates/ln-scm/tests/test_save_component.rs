use std::fs;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_eclipse_compat::{
    try_acquire_workspace_lock, AdminFile, MarkersFile, LN_PROBLEM_MARKER_TYPE,
};
use ln_jca::client::HttpClient;
use ln_scm::scm_engine::{is_file_readonly, set_file_readonly, ScmError};
use ln_scm::{save_component, SaveComponentOptions};

#[derive(Default)]
struct MockSaveServerState {
    calls: Vec<String>,
    put_payloads: Vec<(String, String)>,
    compile_targets: Vec<String>,
}

async fn start_save_mock_server(
    fail_compile_for: &'static str,
    warn_only_for: &'static str,
) -> (String, Arc<Mutex<MockSaveServerState>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let state = Arc::new(Mutex::new(MockSaveServerState::default()));
    let st = state.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let st_conn = st.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("");
                let bde = req_line
                    .split("bdename=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .unwrap_or("");
                let method = req_line
                    .split("bdemethod=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("");

                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=share") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>2</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=disconnect") {
                    "<DisconnectResponse/>".to_string()
                } else if req_line.contains("method=bdecall") {
                    assert!(!req.contains("EndActivity") && !req.contains("FinalizeActivity"));
                    let mut guard = st_conn.lock().await;
                    guard.calls.push(format!("{bde}.{method}"));

                    match (bde, method) {
                        (_, "CheckOut") => {
                            let comp_name = req
                                .split("<name>")
                                .nth(1)
                                .and_then(|s| s.split("</name>").next())
                                .unwrap_or("comp");
                            format!(
                                "<{bde}Response><DataArea><{bde}><name>{comp_name}</name><versionID>B61O_a_0016</versionID><Source><expression><![CDATA[function extern void checked_out_fn() {{}}]]></expression></Source></{bde}></DataArea></{bde}Response>"
                            )
                        }
                        (_, "Put") => {
                            guard.put_payloads.push((bde.to_string(), req.clone()));
                            format!("<{bde}Response><DataArea><versionID>B61O_a_0016</versionID></DataArea></{bde}Response>")
                        }
                        (_, "Compile") => {
                            let comp_name = req
                                .split("<name>")
                                .nth(1)
                                .and_then(|s| s.split("</name>").next())
                                .unwrap_or("comp");
                            guard.compile_targets.push(format!("{bde}:{comp_name}"));
                            if comp_name == fail_compile_for {
                                format!(
                                    "<{bde}ShowResponse><DataArea><compileResult rootFileName=\"p{comp_name}0\">\
                                        <error line=\"4\" source=\"p{comp_name}0\">Table tbad999 not found</error>\
                                        <warning line=\"2\" source=\"p{comp_name}0\" level=\"1\">Unused local</warning>\
                                        <bicCommand>bic6.2 -w p{comp_name}0</bicCommand>\
                                        <summary numberOfErrors=\"1\" numberOfWarnings=\"1\" numberOfSuppressedWarnings=\"0\"/>\
                                    </compileResult></DataArea></{bde}ShowResponse>"
                                )
                            } else if comp_name == warn_only_for {
                                format!(
                                    "<{bde}ShowResponse><DataArea><compileResult rootFileName=\"p{comp_name}0\">\
                                        <warning line=\"3\" source=\"p{comp_name}0\" level=\"1\">Minor style warning</warning>\
                                        <bicCommand>bic6.2 -w p{comp_name}0</bicCommand>\
                                        <summary numberOfErrors=\"0\" numberOfWarnings=\"1\" numberOfSuppressedWarnings=\"0\"/>\
                                    </compileResult></DataArea></{bde}ShowResponse>"
                                )
                            } else if bde == "DR_Report" {
                                format!(
                                    "<DR_ReportShowResponse><DataArea>\
                                        <Source><expression><![CDATA[| Report debug script\nfunction r.before.program()\n{{\n}}]]></expression></Source>\
                                        <compileResult rootFileName=\"r{comp_name}\">\
                                            <warning line=\"1\" source=\"r{comp_name}\" level=\"1\">Report layout hint</warning>\
                                            <bicCommand>repgen6.2 {comp_name}</bicCommand>\
                                            <summary numberOfErrors=\"0\" numberOfWarnings=\"1\" numberOfSuppressedWarnings=\"0\"/>\
                                        </compileResult>\
                                    </DataArea></DR_ReportShowResponse>"
                                )
                            } else {
                                format!(
                                    "<{bde}ShowResponse><DataArea><compileResult rootFileName=\"p{comp_name}0\">\
                                        <bicCommand>bic6.2 -w p{comp_name}0</bicCommand>\
                                        <summary numberOfErrors=\"0\" numberOfWarnings=\"0\" numberOfSuppressedWarnings=\"0\"/>\
                                    </compileResult></DataArea></{bde}ShowResponse>"
                                )
                            }
                        }
                        ("VSC", "executeVSC") => {
                            "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string()
                        }
                        ("FglStudio", "GetComponentDetails") => {
                            "<FglStudioResponse><DataArea><ComponentList><Components>\
                                <Component><type>domain</type><name>tcitem</name><exists>true</exists></Component>\
                                <Component><type>label</type><name>tcgen.item</name><exists>true</exists></Component>\
                            </Components></ComponentList></DataArea></FglStudioResponse>".to_string()
                        }
                        _ => format!("<{bde}Response><DataArea><Ok/></DataArea></{bde}Response>"),
                    }
                } else {
                    "<Ok/>".to_string()
                };

                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    (base_url, state)
}

fn setup_temp_workspace() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let td = tempdir().unwrap();
    let ws = td.path().to_path_buf();
    fs::create_dir_all(ws.join(".metadata")).unwrap();
    let act_dir = ws.join("TASK_SAVE [PROJ_SAVE]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::write(
        act_dir.join(".project"),
        "<projectDescription><name>TASK_SAVE [PROJ_SAVE]</name></projectDescription>",
    )
    .unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-save-1\nTaskName=TASK_SAVE\nApplicationRelease=B61O_a_ext\nDevelopmentTimeRepositoryAddress=PROJ_SAVE_dev\n",
    )
    .unwrap();
    (td, ws, act_dir)
}

#[tokio::test]
async fn test_save_component_all_12_types_and_extension_block() {
    let (base_url, state) = start_save_mock_server("", "").await;
    let (_td, _ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    // 1. ADR 0006 Extension hard-block before any disk/HTTP mutation
    let ext_err = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txesttcibd001".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(ext_err, ScmError::GetOnlyExtension(_)));
    assert!(state.lock().await.calls.is_empty(), "Extension block must prevent all server calls");

    // 2. Create all 12 standard types (plus DAL-less table)
    let fixtures: Vec<(&str, &str, &str, &str, bool)> = vec![
        ("library", "txcmglib01", "tx/library/cmg/txcmglib01.lib", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib01</name><Source><expression><![CDATA[function extern void a() {}]]></expression></Source></DR_Module>", true),
        ("session", "txcmg0100m000", "tx/session/cmg/txcmg0100m000.ses", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Controller><name>txcmg0100m000</name><DR_Module><Source><expression><![CDATA[before.program:\n]]></expression></Source></DR_Module></DR_Controller>", true),
        ("report", "rtxcmg010011000", "tx/report/cmg/rtxcmg010011000.rpt", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Report><name>rtxcmg010011000</name><Source><expression><![CDATA[before.program:\n]]></expression></Source></DR_Report>", true),
        ("menu", "txcmg0001m00", "tx/menu/cmg/txcmg0001m00.mnu", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Menu><name>txcmg0001m00</name></DR_Menu>", true),
        ("table", "txcmg001", "tx/table/cmg/txcmg001.tbl", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txcmg001</name><DR_Module><Source><expression><![CDATA[function extern long before.save.object() { return(0) }]]></expression></Source></DR_Module></DR_Table>", true),
        ("table", "txcmg002", "tx/table/cmg/txcmg002.tbl", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txcmg002</name></DR_Table>", false),
        ("domain", "txcmg.dmn1", "tx/domain/txcmg.dmn1.dmn", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Domain><name>txcmg.dmn1</name><nativeDataType>6</nativeDataType></DR_Domain>", false),
        ("label", "txcmg.lbl1", "tx/label/txcmg.lbl1.lbl", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Label><name>txcmg.lbl1</name><LabelVariant><context>1</context><keyword>LBL1</keyword><description>Desc</description><length>10</length></LabelVariant></DR_Label>", false),
        ("message", "txcmg0001m", "tx/message/cmg/txcmg0001m.msg", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Message><name>txcmg0001m</name></DR_Message>", false),
        ("question", "txcmg0001q", "tx/question/cmg/txcmg0001q.qst", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Question><name>txcmg0001q</name></DR_Question>", false),
        ("function", "itxcmg0001", "tx/function/cmg/itxcmg0001.fnc", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>itxcmg0001</name><Source><expression><![CDATA[function long helper() { return(0) }]]></expression></Source></DR_Module>", false),
        ("additional", "txcmgadd01", "tx/additional/cmg/txcmgadd01.add", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_AdditionalFile><name>txcmgadd01</name></DR_AdditionalFile>", false),
        ("businessobject", "txcmgbod01", "tx/businessobject/cmg/txcmgbod01.bus", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_BusinessObject><name>txcmgbod01</name></DR_BusinessObject>", false),
    ];

    let mut admin = AdminFile::new();
    for (_, _, rel, xml, _) in &fixtures {
        let p = act_dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, xml).unwrap();
        admin.after_create(rel);
    }
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    for (ctype, cname, rel, _, expect_compiled) in &fixtures {
        let res = save_component(
            &client,
            &act_dir,
            "PROJ_SAVE",
            &SaveComponentOptions {
                comp_type: (*ctype).to_string(),
                comp_name: (*cname).to_string(),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        assert!(res.success, "Save failed for {ctype}:{cname}: {}", res.message);
        assert_eq!(res.compiled, *expect_compiled, "Unexpected compile dispatch for {ctype}:{cname}");
        assert_eq!(res.editor_save_batch_nr, 1);

        let disk_xml = fs::read_to_string(act_dir.join(rel)).unwrap();
        assert!(disk_xml.contains("<editorSaveBatchNr>1</editorSaveBatchNr>"));
        if matches!(*ctype, "session" | "table") {
            assert!(
                disk_xml.contains("<cmSaveBatchNr>1</cmSaveBatchNr>"),
                "Expected <cmSaveBatchNr>1</cmSaveBatchNr> synced after Put on {ctype}:{cname}, got: {disk_xml}"
            );
        } else {
            assert!(
                !disk_xml.contains("<cmSaveBatchNr>"),
                "Must not emit <cmSaveBatchNr> on {ctype}:{cname}, got: {disk_xml}"
            );
        }
    }

    // Verify .rptdsrc was written as Read-Only for report
    let rptdsrc = act_dir.join("tx/report/cmg/rtxcmg010011000.rptdsrc");
    assert!(rptdsrc.is_file(), "Report save must create .rptdsrc");
    assert!(is_file_readonly(&rptdsrc), ".rptdsrc must be OS Read-Only");

    // Verify .admin flags after save: isDirty=false, isCheckedOut=true
    let reloaded_admin = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    let lib_entry = reloaded_admin.get("tx/library/cmg/txcmglib01.lib").unwrap();
    assert!(lib_entry.is_checked_out);
    assert!(!lib_entry.is_dirty);

    // Never calls CheckIn / CRDD / End Activity
    let calls = state.lock().await.calls.clone();
    assert!(!calls.iter().any(|c| c.contains("CheckIn") || c.contains("ConvertToRuntime")));
}

#[tokio::test]
async fn test_save_component_guardrail_autocheckout_inject_vsc_strict_and_lock_safe_markers() {
    let (base_url, _state) = start_save_mock_server("txcmglib_err", "txcmglib_warn").await;
    let (_td, ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    // 1. Read-Only Guardrail blocks uncommitted file by default; --auto-checkout succeeds
    let ro_path = act_dir.join("tx/library/cmg/txcmglib_ro.lib");
    fs::create_dir_all(ro_path.parent().unwrap()).unwrap();
    fs::write(&ro_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib_ro</name><Source><expression><![CDATA[| old]]></expression></Source></DR_Module>").unwrap();
    set_file_readonly(&ro_path, true).unwrap();
    let mut admin = AdminFile::new();
    admin.after_get("tx/library/cmg/txcmglib_ro.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let ro_err = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_ro".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(ro_err, ScmError::ReadOnlyComponent(_)));

    let auto_ok = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_ro".to_string(),
            source_code: Some("function extern void injected_fn() {}".to_string()),
            auto_checkout: true,
            vsc: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(auto_ok.success);
    assert!(auto_ok.auto_checked_out);
    assert!(auto_ok.vsc_result.as_ref().is_some_and(|v| v.passed));
    assert!(fs::read_to_string(&ro_path).unwrap().contains("injected_fn()"));

    // 2. Compile error preserves edits on disk while returning success=false and syncing .markers
    let err_path = act_dir.join("tx/library/cmg/txcmglib_err.lib");
    fs::write(&err_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib_err</name><Source><expression><![CDATA[table tbad999]]></expression></Source></DR_Module>").unwrap();
    let mut admin = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    admin.after_checkout("tx/library/cmg/txcmglib_err.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let err_res = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_err".to_string(),
            source_code: Some("table tbad999\nfunction extern void kept_edit() {}".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(!err_res.success);
    assert_eq!(err_res.errors_count, 1);
    assert!(err_res.markers_synced);
    assert!(fs::read_to_string(&err_path).unwrap().contains("kept_edit()"));

    let markers_path = ws.join(".metadata/.plugins/org.eclipse.core.resources/.projects/TASK_SAVE [PROJ_SAVE]/.markers");
    let mf = MarkersFile::load_from_path(&markers_path).unwrap();
    let m = mf
        .markers
        .iter()
        .find(|m| m.file == "tx/library/cmg/txcmglib_err.lib" && m.line_number == 4)
        .expect("Expected error marker at line 4");
    assert_eq!(m.marker_type, LN_PROBLEM_MARKER_TYPE);
    assert!(m.message.contains("tbad999"));

    // 3. When .metadata/.lock is held, save skips .markers without failing and sets markers_synced=false
    let lock_guard = try_acquire_workspace_lock(&ws).unwrap();
    let locked_res = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_err".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(!locked_res.markers_synced, "Must skip .markers when .metadata/.lock is held");
    assert!(locked_res.markers_notice.as_deref().unwrap_or("").contains(".metadata/.lock"));
    drop(lock_guard);

    // 4. Warning-only succeeds by default, fails under --strict
    let warn_path = act_dir.join("tx/library/cmg/txcmglib_warn.lib");
    fs::write(&warn_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib_warn</name><Source><expression><![CDATA[function extern void w() {}]]></expression></Source></DR_Module>").unwrap();
    let mut admin = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    admin.after_checkout("tx/library/cmg/txcmglib_warn.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let warn_ok = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_warn".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(warn_ok.success);
    assert_eq!(warn_ok.warnings_count, 1);

    let warn_strict = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "library".to_string(),
            comp_name: "txcmglib_warn".to_string(),
            strict: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(!warn_strict.success);
}

#[tokio::test]
async fn test_save_function_recompiles_dependents_and_respects_no_dependents() {
    let (base_url, state) = start_save_mock_server("txcmglib_caller", "").await;
    let (_td, _ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    fs::create_dir_all(act_dir.join("tx/function/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/library/cmg")).unwrap();
    fs::write(
        act_dir.join("tx/function/cmg/itxcmg0010.fnc"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>itxcmg0010</name><Source><expression><![CDATA[function long f() { return(0) }]]></expression></Source></DR_Module>",
    )
    .unwrap();
    fs::write(
        act_dir.join("tx/library/cmg/txcmglib_caller.lib"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib_caller</name><Source><expression><![CDATA[#include <itxcmg0010>\nfunction extern void c() {}]]></expression></Source></DR_Module>",
    )
    .unwrap();
    fs::write(
        act_dir.join("tx/library/cmg/txcmglib_other.lib"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib_other</name><Source><expression><![CDATA[function extern void other() {}]]></expression></Source></DR_Module>",
    )
    .unwrap();

    let mut admin = AdminFile::new();
    admin.after_checkout("tx/function/cmg/itxcmg0010.fnc");
    admin.after_checkout("tx/library/cmg/txcmglib_caller.lib");
    admin.after_checkout("tx/library/cmg/txcmglib_other.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. Default: recompiles dependent caller and propagates error
    let res = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "function".to_string(),
            comp_name: "itxcmg0010".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(!res.compiled, ".fnc itself is Put-only");
    assert_eq!(res.dependent_compiles.len(), 1);
    assert_eq!(res.dependent_compiles[0].component, "txcmglib_caller");
    assert!(!res.success, "Error in dependent component must fail save");
    assert_eq!(res.errors_count, 1);

    // 2. --no-dependents skips dependent recompilation
    state.lock().await.compile_targets.clear();
    let res_no_dep = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "function".to_string(),
            comp_name: "itxcmg0010".to_string(),
            no_dependents: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res_no_dep.success);
    assert!(res_no_dep.dependent_compiles.is_empty());
    assert!(state.lock().await.compile_targets.is_empty());
}

#[tokio::test]
async fn test_multi_activity_drift_blocks_and_force_overrides() {
    let (base_url, _state) = start_save_mock_server("", "").await;
    let client = HttpClient::new(&base_url, "mock_token");
    let (td, ws, act1_dir) = setup_temp_workspace();
    let _keep = td;

    let act2_dir = ws.join("TASK_OTHER [PROJ_SAVE]");
    fs::create_dir_all(act1_dir.join("tx/session/wmd")).unwrap();
    fs::create_dir_all(act2_dir.join("tx/session/wmd")).unwrap();

    let ses1 = act1_dir.join("tx/session/wmd/txwmd5430m000.ses");
    let ses2 = act2_dir.join("tx/session/wmd/txwmd5430m000.ses");

    fs::write(
        &ses1,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Session><name>txwmd5430m000</name><modificationDateTime>2026-12-10T10:00:00Z</modificationDateTime><DR_Module><Source><expression><![CDATA[declaration:]]></expression></Source></DR_Module></DR_Session>",
    )
    .unwrap();
    fs::write(
        &ses2,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Session><name>txwmd5430m000</name><modificationDateTime>2026-12-11T12:00:00Z</modificationDateTime><DR_Module><Source><expression><![CDATA[declaration:]]></expression></Source></DR_Module></DR_Session>",
    )
    .unwrap();

    let mut admin1 = AdminFile::new();
    admin1.after_checkout("tx/session/wmd/txwmd5430m000.ses");
    admin1.save_to_path(&act1_dir.join(".admin")).unwrap();

    let mut admin2 = AdminFile::new();
    admin2.after_checkout("tx/session/wmd/txwmd5430m000.ses");
    admin2.save_to_path(&act2_dir.join(".admin")).unwrap();

    // 1. Drift check detects sibling checkout/newer timestamp and blocks save_component
    let err = save_component(
        &client,
        &act1_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "session".to_string(),
            comp_name: "txwmd5430m000".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("MULTI-ACTIVITY DRIFT"), "Expected drift error, got: {msg}");
    assert!(msg.contains("TASK_OTHER [PROJ_SAVE]"), "Expected sibling name in error: {msg}");

    // 2. force: true overrides the drift block
    let ok = save_component(
        &client,
        &act1_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "session".to_string(),
            comp_name: "txwmd5430m000".to_string(),
            force: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(ok.success);
}

#[tokio::test]
async fn test_save_component_online_precheck_uses_targeted_details_and_ttl_cache() {
    let (base_url, state) = start_save_mock_server("", "").await;
    let (_td, ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    fs::create_dir_all(act_dir.join("tx/table/cmg")).unwrap();
    let tbl = act_dir.join("tx/table/cmg/txcmg105.tbl");
    fs::write(
        &tbl,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg105</name><descriptionReference>tcgen.item</descriptionReference><Index><name>1</name><isPrimaryKey>true</isPrimaryKey><isUnique>true</isUnique><isActive>true</isActive><IndexColumn><column>item</column><position>1</position></IndexColumn></Index><Column><name>item</name><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype></datatype><descriptionReference>tcgen.item</descriptionReference></Column></DR_Table>"#,
    )
    .unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/cmg/txcmg105.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. First save --online-precheck hits FglStudio.GetComponentDetails (never GetBrowseList %)
    let res1 = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "table".to_string(),
            comp_name: "txcmg105".to_string(),
            online_precheck: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res1.success);
    assert!(ws.join(".ln_online_cache.json").is_file());
    {
        let calls = &state.lock().await.calls;
        assert!(calls.contains(&"FglStudio.GetComponentDetails".to_string()));
        assert!(!calls.contains(&"StudioComponent.GetBrowseList".to_string()));
    }

    // 2. Second save --online-precheck reuses TTL cache (0 GetComponentDetails calls)
    state.lock().await.calls.clear();
    let res2 = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "table".to_string(),
            comp_name: "txcmg105".to_string(),
            online_precheck: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res2.success);
    assert!(
        !state
            .lock()
            .await
            .calls
            .contains(&"FglStudio.GetComponentDetails".to_string()),
        "Second save --online-precheck must reuse 5-minute TTL cache"
    );

    // 3. Third save --online-precheck --no-cache bypasses TTL cache
    state.lock().await.calls.clear();
    let res3 = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "table".to_string(),
            comp_name: "txcmg105".to_string(),
            online_precheck: true,
            no_cache: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res3.success);
    assert!(
        state
            .lock()
            .await
            .calls
            .contains(&"FglStudio.GetComponentDetails".to_string()),
        "no_cache=true must bypass TTL cache"
    );
}

#[tokio::test]
async fn test_save_layout_only_report_warns_instead_of_blocking() {
    let (base_url, _state) = start_save_mock_server("", "").await;
    let (_td, _ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    fs::create_dir_all(act_dir.join("tx/report/cmg")).unwrap();
    let rpt_path = act_dir.join("tx/report/cmg/rtxcmg010099000.rpt");
    fs::write(
        &rpt_path,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Report><name>rtxcmg010099000</name><Source><expression/></Source></DR_Report>"#,
    )
    .unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/report/cmg/rtxcmg010099000.rpt");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let res = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "report".to_string(),
            comp_name: "rtxcmg010099000".to_string(),
            ..Default::default()
        },
    )
    .await
    .expect("Layout-only report must save with warning instead of blocking");

    assert!(res.success);
    assert!(res.compiled);
    assert!(
        res.pre_validate_warnings
            .iter()
            .any(|w| w.to_ascii_lowercase().contains("layout-only") || w.to_ascii_lowercase().contains("empty")),
        "Expected layout-only warning in pre_validate_warnings, got: {:?}",
        res.pre_validate_warnings
    );
}

#[tokio::test]
async fn test_save_domain_validates_facet_total_digits() {
    let (base_url, state) = start_save_mock_server("", "").await;
    let (_td, _ws, act_dir) = setup_temp_workspace();
    let client = HttpClient::new(&base_url, "tok");

    fs::create_dir_all(act_dir.join("tx/domain")).unwrap();
    let bad_dmn = act_dir.join("tx/domain/txcmg.badtd.dmn");
    fs::write(
        &bad_dmn,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.badtd</name><datatype><Facet><value>abc</value><type>totalDigits</type></Facet><nativeDatatype>3</nativeDatatype></datatype></DR_Domain>"#,
    )
    .unwrap();

    let bad_enum = act_dir.join("tx/domain/txcmg.badenum.dmn");
    fs::write(
        &bad_enum,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.badenum</name><datatype><Facet><value>20</value><type>maxLength</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    )
    .unwrap();

    let good_dmn = act_dir.join("tx/domain/txcmg.goodtd.dmn");
    fs::write(
        &good_dmn,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Domain><name>txcmg.goodtd</name><datatype><Facet><value>15</value><type>totalDigits</type></Facet><nativeDatatype>7</nativeDatatype></datatype></DR_Domain>"#,
    )
    .unwrap();

    let mut admin = AdminFile::new();
    admin.after_create("tx/domain/txcmg.badtd.dmn");
    admin.after_create("tx/domain/txcmg.badenum.dmn");
    admin.after_create("tx/domain/txcmg.goodtd.dmn");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let err_td = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "domain".to_string(),
            comp_name: "txcmg.badtd".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(
        err_td.to_string().contains("totalDigits"),
        "Expected totalDigits pre-validate error, got: {err_td}"
    );
    assert!(state.lock().await.calls.is_empty(), "Pre-validate error must abort before server calls");

    let err_enum = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "domain".to_string(),
            comp_name: "txcmg.badenum".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(
        err_enum.to_string().contains("totalDigits") || err_enum.to_string().contains("maxLength"),
        "Expected enum facet pre-validate error, got: {err_enum}"
    );
    assert!(state.lock().await.calls.is_empty());

    let ok_res = save_component(
        &client,
        &act_dir,
        "PROJ_SAVE",
        &SaveComponentOptions {
            comp_type: "domain".to_string(),
            comp_name: "txcmg.goodtd".to_string(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(ok_res.success);
}
