use std::fs;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_eclipse_compat::AdminFile;
use ln_jca::client::HttpClient;
use ln_scm::build::*;

#[tokio::test]
async fn test_compile_diagnostics_and_mock_server() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let captured_requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let req_log = captured_requests.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();

            let mut log = req_log.lock().await;
            log.push(req.clone());
            drop(log);

            let req_line = req.lines().next().unwrap_or("");
            let is_numeric_conid = req_line
                .split("conid=")
                .nth(1)
                .map(|r| r.split(['&', ' ']).next().unwrap_or(""))
                .map(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit()))
                .unwrap_or(false);

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>"
            } else if req_line.contains("method=bdecall") && !is_numeric_conid {
                let resp = "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/xml\r\nContent-Length: 74\r\nConnection: close\r\n\r\n<error><info>null</info><message>POST request failed</message><reason>0</reason></error>";
                let _ = socket.write_all(resp.as_bytes()).await;
                continue;
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=Compile") {
                assert!(req.contains("<name>ttadv999</name>"));
                assert!(req.contains("<isCheckedOut>yes</isCheckedOut>"));
                "<DR_TableShowResponse><DataArea><compileResult><error line=\"42\" source=\"ttadv999.4gl\">Undefined identifier 'foo'</error><warning line=\"15\" source=\"ttadv999.4gl\" level=\"W1\">Variable 'bar' is unused</warning><bicCommand>bic6.2 -w -u ttadv999</bicCommand><summary totalErrors=\"1\" totalWarnings=\"1\"/></compileResult></DataArea></DR_TableShowResponse>"
            } else if req.contains("bdename=DR_Table")
                && (req.contains("bdemethod=ConvertToRuntime") || req.contains("bdemethod=CreateTables"))
            {
                assert!(req.contains("executionMethod"));
                assert!(req.contains("synchronous"));
                "<DR_TableResponse><DataArea><ok/></DataArea></DR_TableResponse>"
            } else if req.contains("bdename=VSC") && req.contains("bdemethod=executeVSC") {
                assert!(req.contains("<componentName>ttadv999</componentName>"));
                assert!(req.contains("<componentType>table</componentType>"));
                "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"><warning accepted=\"false\" blocking=\"false\" messageID=\"W100\" warningID=\"WARN1\" priority=\"low\" location=\"line 10\" element=\"elem\"><![CDATA[Formatting hint]]></warning></vscResult></DataArea></VSCShowResponse>"
            } else {
                "<ok/>"
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let client = HttpClient::new(&base_url, "test_token");
    let td = tempdir().unwrap();
    let act_dir = td.path();

    // 1. Test Compile with error diagnostics parsing
    let comp_res = compile_component(&client, "table", "ttadv999", "PROJ_1", Some(act_dir), true)
        .await
        .unwrap();

    assert!(!comp_res.success);
    assert_eq!(comp_res.errors.len(), 1);
    assert_eq!(comp_res.errors[0].line, 42);
    assert_eq!(comp_res.errors[0].message, "Undefined identifier 'foo'");
    assert_eq!(comp_res.errors[0].source, "ttadv999.4gl");

    assert_eq!(comp_res.warnings.len(), 1);
    assert_eq!(comp_res.warnings[0].line, 15);
    assert_eq!(comp_res.warnings[0].code, "W1");

    assert_eq!(comp_res.bic_command, "bic6.2 -w -u ttadv999");
    assert_eq!(comp_res.summary.get("totalErrors").map(|s| s.as_str()), Some("1"));

    // 2. Test ConvertToRuntime (CRDD)
    let crdd_ok = convert_to_runtime(&client, "table", "ttadv999", "PROJ_1", Some(act_dir))
        .await
        .unwrap();
    assert!(crdd_ok);

    // 3. Test CreateTables
    let ct_ok = create_tables(&client, "ttadv999", "PROJ_1", Some(act_dir))
        .await
        .unwrap();
    assert!(ct_ok);

    // 4. Test ExecuteVSC and .admin update
    let comp_file = act_dir.join("tt").join("table").join("adv").join("ttadv999.tbl");
    fs::create_dir_all(comp_file.parent().unwrap()).unwrap();
    fs::write(&comp_file, "<DR_Table><name>ttadv999</name></DR_Table>").unwrap();

    let admin_path = act_dir.join(".admin");
    let mut admin = AdminFile::new();
    admin.after_create("tt/table/adv/ttadv999.tbl");
    admin.save_to_path(&admin_path).unwrap();

    let vsc_res = execute_vsc(&client, "table", "ttadv999", "PROJ_1", Some(act_dir))
        .await
        .unwrap();

    assert!(vsc_res.passed);
    assert_eq!(vsc_res.verification_code, "SUCCESS");
    assert_eq!(vsc_res.warnings.len(), 1);
    assert!(!vsc_res.warnings[0].blocking);
    assert_eq!(vsc_res.warnings[0].message, "Formatting hint");

    // Verify .admin m_isVSCHappy is true
    let updated_admin = AdminFile::load_from_path(&admin_path).unwrap();
    let comp = updated_admin.get("tt/table/adv/ttadv999.tbl").unwrap();
    assert!(comp.is_vsc_happy);
}

#[tokio::test]
async fn test_deploy_test_dry_run_and_extension_block() {
    let td = tempdir().unwrap();
    let act_dir = td.path();
    let client = HttpClient::new("http://127.0.0.1:9999", "dummy");

    // 1. Extension component block
    let err = deploy_test(&client, "session", "txesswhwmd4300m000", act_dir, "PROJ_1", "comment", "compile-only", false, false)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]") || err.to_string().contains("Extension Modeler Rule"));

    // 2. Dry run compile-only
    let dry_res = deploy_test(&client, "table", "ttadv999", act_dir, "PROJ_1", "comment", "compile-only", true, false)
        .await
        .unwrap();
    assert!(dry_res.dry_run);
    assert!(dry_res.success);
    assert_eq!(dry_res.planned_steps, vec!["Put", "Compile", "executeVSC", "CheckIn"]);
    assert!(dry_res.lock_warning.is_empty());

    // 2b. Dry run compile-only with no_checkin=true
    let dry_no_ci = deploy_test(&client, "table", "ttadv999", act_dir, "PROJ_1", "comment", "compile-only", true, true)
        .await
        .unwrap();
    assert_eq!(dry_no_ci.planned_steps, vec!["Put", "Compile", "executeVSC"]);

    // 3. Dry run schema-crdd with table lock warning
    let dry_schema = deploy_test(&client, "table", "ttadv999", act_dir, "PROJ_1", "comment", "schema-crdd", true, false)
        .await
        .unwrap();
    assert!(dry_schema.dry_run);
    assert!(dry_schema.success);
    assert_eq!(
        dry_schema.planned_steps,
        vec!["Put", "Compile", "ConvertToRuntime", "CreateTables", "executeVSC", "CheckIn"]
    );
    assert!(dry_schema.lock_warning.contains("[TABLE LOCK WARNING]"));
}

#[tokio::test]
async fn test_prepare_end_activity_and_diagnose() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();

            let req_line = req.lines().next().unwrap_or("");
            let is_numeric_conid = req_line
                .split("conid=")
                .nth(1)
                .map(|r| r.split(['&', ' ']).next().unwrap_or(""))
                .map(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit()))
                .unwrap_or(false);

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>"
            } else if req_line.contains("method=bdecall") && !is_numeric_conid {
                let resp = "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/xml\r\nContent-Length: 74\r\nConnection: close\r\n\r\n<error><info>null</info><message>POST request failed</message><reason>0</reason></error>";
                let _ = socket.write_all(resp.as_bytes()).await;
                continue;
            } else if req.contains("bdename=CMLabel") && req.contains("bdemethod=GetModifiedComponents") {
                "<CMLabelResponse><DataArea><ModifiedComponent><name>ttadv999</name><type>table</type></ModifiedComponent></DataArea></CMLabelResponse>"
            } else if req.contains("bdename=DR_Solution") && req.contains("bdemethod=ValidateDevelopmentActivity") {
                assert!(req.contains("<CMLabel>"));
                assert!(req.contains("<name>ttadv999</name>"));
                "<DR_SolutionShowResponse><DataArea><result>VALID</result></DataArea></DR_SolutionShowResponse>"
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=Compile") {
                "<DR_TableShowResponse><DataArea><compileResult/></DataArea></DR_TableShowResponse>"
            } else {
                "<ok/>"
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let client = HttpClient::new(&base_url, "test_token");
    let td = tempdir().unwrap();
    let act_dir = td.path();

    // Bootstrap local metadata files: .project, .admin, .settings/properties.index
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK1 [PROJ_1]</name></projectDescription>").unwrap();
    let admin_path = act_dir.join(".admin");
    let mut admin = AdminFile::new();
    admin.after_create("tt/table/adv/ttadv999.tbl");
    admin.save_to_path(&admin_path).unwrap();

    let settings_dir = act_dir.join(".settings");
    fs::create_dir_all(&settings_dir).unwrap();
    fs::write(settings_dir.join("properties.index"), "activityUUID=uuid-123\nsoftwareProject=PROJ_1\nTaskName=TASK1\n").unwrap();

    let comp_file = act_dir.join("tt").join("table").join("adv").join("ttadv999.tbl");
    fs::create_dir_all(comp_file.parent().unwrap()).unwrap();
    fs::write(&comp_file, "<DR_Table><name>ttadv999</name><expression>table tttadv999</expression></DR_Table>").unwrap();

    // Run prepare_end_activity (includes VSC execution unless skip_vsc=true)
    let prep_res = prepare_end_activity(&client, act_dir, "PROJ_1", false).await.unwrap();
    assert_eq!(prep_res.activity, "TASK1");
    assert_eq!(prep_res.project, "PROJ_1");
    assert!(prep_res.server_valid);
    assert!(prep_res.metadata_synced);
    assert!(prep_res.ready_for_human_review);
    assert_eq!(prep_res.components_count, 1);
    assert!(prep_res.commit_summary.contains("READY FOR HUMAN DELIVERY APPROVAL"));

    // Run diagnose
    let diag = diagnose(&client, "table", "ttadv999", "PROJ_1", Some(act_dir)).await.unwrap();
    assert_eq!(diag.component, "ttadv999");
    assert!(diag.compiler_success);
}

#[tokio::test]
async fn test_sync_activity_refreshes_committed_and_preserves_dirty() {
    use ln_scm::scm_engine::is_file_readonly;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let browse_saw_ctx = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let b_ctx = browse_saw_ctx.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
            } else if req.contains("bdename=StudioComponent") && req.contains("bdemethod=GetBrowseList") {
                if req.contains("uuid-sync-99") || req.contains("ActivityID") {
                    b_ctx.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                "<DataArea>\
                    <DR_Label><name>txwh.clot</name><versionID>B61O_a_ext.9</versionID><isCheckedOut>no</isCheckedOut><isCheckedOutParallel>no</isCheckedOutParallel></DR_Label>\
                    <DR_Label><name>txwh.par1</name><versionID>B61O_a_ext.2</versionID><isCheckedOut>no</isCheckedOut><isCheckedOutParallel>yes</isCheckedOutParallel></DR_Label>\
                </DataArea>".to_string()
            } else if req.contains("bdename=StudioComponent") && req.contains("bdemethod=GetActivitySource") {
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DR_Label>\n  <name>txwh.clot</name>\n  <versionID>B61O_a_ext.9</versionID>\n</DR_Label>\n".to_string()
            } else {
                "<ok/>".to_string()
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let client = HttpClient::new(&base_url, "test_token");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("dev_sync [EXTce01107]");
    fs::create_dir_all(&act_dir).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>dev_sync [EXTce01107]</name></projectDescription>").unwrap();
    let settings = act_dir.join(".settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(settings.join("properties.index"), "activityUUID=uuid-sync-99\nsoftwareProject=EXTce01107\nTaskName=dev_sync\n").unwrap();

    let mut admin = AdminFile::new();

    // 1. Committed label on server (clean locally)
    let lbl_path = act_dir.join("tx").join("label").join("txwh.clot.lbl");
    fs::create_dir_all(lbl_path.parent().unwrap()).unwrap();
    fs::write(&lbl_path, "<DR_Label><name>txwh.clot</name><versionID>OLD</versionID></DR_Label>").unwrap();
    admin.after_get("tx/label/txwh.clot.lbl");

    // 2. Parallel-locked label on server
    let par_path = act_dir.join("tx").join("label").join("txwh.par1.lbl");
    fs::write(&par_path, "<DR_Label><name>txwh.par1</name><versionID>OLD_PAR</versionID></DR_Label>").unwrap();
    admin.after_get("tx/label/txwh.par1.lbl");

    // 3. Locally Dirty session
    let ses_path = act_dir.join("tx").join("session").join("wh").join("txwh1100m000.ses");
    fs::create_dir_all(ses_path.parent().unwrap()).unwrap();
    fs::write(&ses_path, "<DR_Controller><name>txwh1100m000</name><localEdit>1</localEdit></DR_Controller>").unwrap();
    admin.after_create("tx/session/wh/txwh1100m000.ses");

    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let summary = sync_activity(&client, &act_dir, "EXTce01107").await.unwrap();
    assert_eq!(summary.refreshed.len(), 1);
    assert_eq!(summary.refreshed[0].name, "txwh.clot");
    assert!(browse_saw_ctx.load(std::sync::atomic::Ordering::SeqCst));

    let new_lbl = fs::read_to_string(&lbl_path).unwrap();
    assert!(new_lbl.contains("B61O_a_ext.9"));
    assert!(!new_lbl.contains(">\n"));
    assert!(is_file_readonly(&lbl_path));

    assert!(fs::read_to_string(&ses_path).unwrap().contains("<localEdit>1</localEdit>"));
    assert!(summary.skipped_local.iter().any(|s| s.name == "txwh1100m000"));
    assert!(fs::read_to_string(&par_path).unwrap().contains("OLD_PAR"));
    assert!(summary.skipped_server.iter().any(|s| s.name == "txwh.par1"));

    let reloaded = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    let e = reloaded.get("tx/label/txwh.clot.lbl").unwrap();
    assert!(!e.is_checked_out);
    assert!(!e.is_dirty);
}

#[tokio::test]
async fn test_compile_diagnostics_parity_include_context_and_dev_conid() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let saw_share = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saw_share_clone = saw_share.clone();
    let compile_conids: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let compile_conids_clone = compile_conids.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let conid = req_line
                .split("conid=")
                .nth(1)
                .map(|r| r.split(['&', ' ']).next().unwrap_or("").to_string())
                .unwrap_or_default();

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
            } else if req_line.contains("method=share") {
                saw_share_clone.store(true, std::sync::atomic::Ordering::SeqCst);
                "<ConnectResponse><SessionID>s</SessionID><conid>7</conid></ConnectResponse>"
            } else if req.contains("bdename=DR_Module") && req.contains("bdemethod=Compile") {
                compile_conids_clone.lock().await.push(conid);
                "<DR_ModuleShowResponse><DataArea><compileResult rootFileName=\"ptxcmg00010\">\
                    <error line=\"18\" source=\"ptxcmg00010\">Unknown symbol 'bad_var'</error>\
                    <error line=\"9\" source=\"itxcmg00020\">Missing semicolon in include</error>\
                    <error line=\"5\" source=\"ptxcmg00010\">Invalid return (context: before.save.object)</error>\
                    <warning line=\"12\" source=\"ptxcmg00010\" level=\"2\">Implicit conversion</warning>\
                    <bicCommand>bic6.2 -w ptxcmg00010</bicCommand>\
                    <summary numberOfErrors=\"3\" numberOfWarnings=\"1\" numberOfSuppressedWarnings=\"4\"/>\
                </compileResult></DataArea></DR_ModuleShowResponse>"
            } else {
                "<ok/>"
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_D [PROJ_DEV]");
    let lib_dir = act_dir.join("tx/library/cmg");
    fs::create_dir_all(&lib_dir).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_D [PROJ_DEV]</name></projectDescription>").unwrap();
    let settings = act_dir.join(".settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(settings.join("properties.index"), "DevelopmentTimeRepositoryAddress=PROJ_DEV_dev\nTaskName=TASK_D\n").unwrap();

    // Context-bearing script: line 1 = #context_on "before.save.object", line 2 = function extern long before.save.object()
    let lib_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib01</name><Source><expression><![CDATA[#context_on \"before.save.object\"\nfunction extern long before.save.object()\n{\n\tlong a\n\treturn(0)\n}\n#context_off]]></expression></Source></DR_Module>";
    fs::write(lib_dir.join("txcmglib01.lib"), lib_xml).unwrap();

    let client = HttpClient::new(&base_url, "tok");
    let res = compile_component(&client, "library", "txcmglib01", "PROJ_DEV", Some(&act_dir), true)
        .await
        .unwrap();

    assert!(saw_share.load(std::sync::atomic::Ordering::SeqCst), "Compile must route via <project>_dev shared connection");
    assert_eq!(compile_conids.lock().await.as_slice(), &["7"]);
    assert!(!res.success);
    assert_eq!(res.root_file_name, "ptxcmg00010");
    assert_eq!(res.suppressed_warnings, 4);
    assert_eq!(res.bic_command, "bic6.2 -w ptxcmg00010");
    assert_eq!(res.errors.len(), 3);
    assert!(!res.errors[0].is_include);
    assert!(res.errors[1].is_include, "Include error source != rootFileName must set is_include=true");
    assert_eq!(res.errors[1].source, "itxcmg00020");
    assert_eq!(res.errors[2].context.as_deref(), Some("before.save.object"));
    assert_eq!(res.errors[2].line, 2, "Expected #context_on line remapping from raw line 5 to 2");
    assert_eq!(res.warnings.len(), 1);
    assert_eq!(res.warnings[0].level, "2");
}

#[tokio::test]
async fn test_build_activity_puts_in_dependency_order_before_compile_and_segregates_extensions() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let ops: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let ops_clone = ops.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
            } else if req.contains("bdemethod=Put") || req.contains("bdemethod=Compile") {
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
                ops_clone.lock().await.push(format!("{method}:{bde}"));
                if method == "Compile" {
                    format!("<{bde}ShowResponse><DataArea><compileResult><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></{bde}ShowResponse>")
                } else {
                    format!("<{bde}Response><DataArea><versionID>B61O_a_0016</versionID></DataArea></{bde}Response>")
                }
            } else {
                "<ok/>".to_string()
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_B [PROJ_B]");
    fs::create_dir_all(act_dir.join("tx/label")).unwrap();
    fs::create_dir_all(act_dir.join("tx/domain")).unwrap();
    fs::create_dir_all(act_dir.join("tx/library/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/session/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/library/ess")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_B [PROJ_B]</name></projectDescription>").unwrap();

    fs::write(act_dir.join("tx/session/cmg/txcmg0100m000.ses"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Controller><name>txcmg0100m000</name><DR_Module><Source><expression><![CDATA[| ses]]></expression></Source></DR_Module></DR_Controller>").unwrap();
    fs::write(act_dir.join("tx/library/cmg/txcmglib01.lib"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib01</name><Source><expression><![CDATA[function extern void ok() {}]]></expression></Source></DR_Module>").unwrap();
    fs::write(act_dir.join("tx/domain/txcmg.dmn1.dmn"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Domain><name>txcmg.dmn1</name><nativeDataType>6</nativeDataType></DR_Domain>").unwrap();
    fs::write(act_dir.join("tx/label/txcmg.lbl1.lbl"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Label><name>txcmg.lbl1</name><LabelVariant><context>1</context><description>Test</description><length>10</length></LabelVariant></DR_Label>").unwrap();
    // Extension component must be segregated and never Put/Compiled
    fs::write(act_dir.join("tx/library/ess/txesstxcmg01.lib"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txesstxcmg01</name></DR_Module>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_create("tx/session/cmg/txcmg0100m000.ses");
    admin.after_create("tx/library/cmg/txcmglib01.lib");
    admin.after_create("tx/domain/txcmg.dmn1.dmn");
    admin.after_create("tx/label/txcmg.lbl1.lbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");
    let res = build_activity(&client, &act_dir, "PROJ_B").await.unwrap();
    assert!(res.success);
    assert_eq!(res.put_count, 4);
    assert_eq!(res.compiled_count, 2, "Only library and session are compilable; label and domain are Put-only");
    assert_eq!(res.segregated_extensions, 1);

    let recorded = ops.lock().await.clone();
    assert_eq!(
        recorded,
        vec![
            "Put:DR_Label",
            "Put:DR_Domain",
            "Put:DR_Module",
            "Put:DR_Controller",
            "Compile:DR_Module",
            "Compile:DR_Controller",
        ]
    );
}

#[test]
fn test_parse_compile_response_basename_root_file_not_marked_as_include() {
    let xml = "<FglStudio><compileResult rootFileName=\"c:\\bse\\tmp/tmp426480369\">\
        <error source=\"tmp426480369\" line=\"4\">'undeclared' not declared</error>\
        <error source=\"itxcmg00010\" line=\"12\">Missing field</error>\
        <warning source=\"tmp426480369\" line=\"2\" level=\"2\">Unused var</warning>\
        <summary numberOfErrors=\"2\" numberOfWarnings=\"1\"/>\
        <bicCommand>bic6.2 -w ${BSE_TMP}/tmp426480369</bicCommand>\
        </compileResult></FglStudio>";
    let res = parse_compile_response(xml, None);
    assert!(!res.success);
    assert_eq!(res.errors.len(), 2);
    assert!(!res.errors[0].is_include, "Basename of rootFileName must not set is_include=true");
    assert!(res.errors[1].is_include, "Different include filename must set is_include=true");
    assert_eq!(res.warnings.len(), 1);
    assert!(!res.warnings[0].is_include);
}

#[tokio::test]
async fn test_crdd_create_tables_prepare_end_activity_route_dev_and_reject_xml_faults() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let share_targets: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let bde_conids: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let share_clone = share_targets.clone();
    let conids_clone = bde_conids.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
            } else if req_line.contains("method=share") {
                share_clone.lock().await.push(req_line.to_string());
                "<ConnectResponse><SessionID>s</SessionID><conid>9</conid></ConnectResponse>"
            } else if req_line.contains("method=bdecall") {
                let conid = req_line
                    .split("conid=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();
                let bde_m = req_line
                    .split("bdemethod=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();
                conids_clone.lock().await.push((bde_m.clone(), conid));
                if bde_m == "ConvertToRuntime" {
                    // Contains "ok" in "Token"
                    "<DR_TableResponse><DataArea><error><message>Token error in CRDD</message></error></DataArea></DR_TableResponse>"
                } else if bde_m == "CreateTables" {
                    // Contains "ok" in "bookkeeper"
                    "<Fault><faultstring>Locked by bookkeeper</faultstring></Fault>"
                } else if bde_m == "GetModifiedComponents" {
                    "<CMLabelResponse><DataArea/></CMLabelResponse>"
                } else if bde_m == "ValidateDevelopmentActivity" {
                    "<DR_SolutionShowResponse><DataArea><result>VALID</result></DataArea></DR_SolutionShowResponse>"
                } else {
                    "<ok/>"
                }
            } else {
                "<ok/>"
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_DEV [DEV_P]");
    fs::create_dir_all(&act_dir).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_DEV [DEV_P]</name></projectDescription>").unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");

    let crdd_ok = convert_to_runtime(&client, "table", "txabc001", "DEV_P", Some(&act_dir))
        .await
        .unwrap();
    assert!(!crdd_ok, "convert_to_runtime must reject <error> XML fault containing 'ok'");

    let ct_ok = create_tables(&client, "txabc001", "DEV_P", Some(&act_dir))
        .await
        .unwrap();
    assert!(!ct_ok, "create_tables must reject <Fault> XML fault containing 'ok'");

    let prep = prepare_end_activity(&client, &act_dir, "DEV_P", true)
        .await
        .unwrap();
    assert!(prep.server_valid);

    let shares = share_targets.lock().await.clone();
    assert!(
        !shares.is_empty(),
        "Expected method=share for DEV_P_dev, got: {shares:?}"
    );
    assert_eq!(
        client.resolve_conid("DEV_P_dev").await.unwrap(),
        "9",
        "DEV_P_dev must be cached in shared conids"
    );
    let recorded = bde_conids.lock().await.clone();
    assert!(
        recorded.iter().all(|(_, cid)| cid == "9"),
        "ConvertToRuntime, CreateTables, and prepare_end_activity must route through DEV_P_dev conid=9, got: {recorded:?}"
    );
}

#[tokio::test]
async fn test_deploy_test_skips_compile_on_metadata_and_dal_less_table() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let calls_c = calls.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");
            let bde = req_line.split("bdename=").nth(1).and_then(|s| s.split('&').next()).unwrap_or("");
            let method = req_line.split("bdemethod=").nth(1).and_then(|s| s.split(['&', ' ']).next()).unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>2</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=bdecall") {
                calls_c.lock().await.push(format!("{bde}.{method}"));
                match method {
                    "Put" | "CheckIn" => format!("<{bde}Response><DataArea><{bde}><versionID>B61O_a_ext.2</versionID></{bde}></DataArea></{bde}Response>"),
                    "executeVSC" => "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string(),
                    _ => "<Ok/>".to_string(),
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
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_DT [PROJ_DT]");
    fs::create_dir_all(act_dir.join("tx/domain")).unwrap();
    fs::create_dir_all(act_dir.join("tx/table/abc")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_DT [PROJ_DT]</name></projectDescription>").unwrap();
    fs::write(act_dir.join("tx/domain/txabc.dmn1.dmn"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Domain><name>txabc.dmn1</name><nativeDatatype>6</nativeDatatype></DR_Domain>").unwrap();
    fs::write(act_dir.join("tx/table/abc/txabc001.tbl"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc001</name></DR_Table>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_checkout("tx/domain/txabc.dmn1.dmn");
    admin.after_checkout("tx/table/abc/txabc001.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");

    // 1. Dry-run for domain must NOT include Compile
    let dry_dmn = deploy_test(&client, "domain", "txabc.dmn1", &act_dir, "PROJ_DT", "ci", "compile-only", true, false)
        .await
        .unwrap();
    assert!(!dry_dmn.planned_steps.contains(&"Compile".to_string()), "Domain dry_run must omit Compile: {:?}", dry_dmn.planned_steps);

    // 2. Live deploy_test for domain skips Compile
    let res_dmn = deploy_test(&client, "domain", "txabc.dmn1", &act_dir, "PROJ_DT", "ci", "compile-only", false, false)
        .await
        .unwrap();
    assert!(res_dmn.success);
    assert!(!res_dmn.compiled);
    assert!(res_dmn.checked_in);
    assert!(!calls.lock().await.iter().any(|c| c.ends_with(".Compile")));

    // 3. Live deploy_test for DAL-less table skips Compile
    calls.lock().await.clear();
    let res_tbl = deploy_test(&client, "table", "txabc001", &act_dir, "PROJ_DT", "ci", "compile-only", false, false)
        .await
        .unwrap();
    assert!(res_tbl.success);
    assert!(!res_tbl.compiled);
    assert!(res_tbl.checked_in);
    assert!(!calls.lock().await.iter().any(|c| c.ends_with(".Compile")));
}

#[tokio::test]
async fn test_deploy_test_aborts_before_checkin_on_crdd_create_tables_or_vsc_failure() {
    async fn run_case(fail_stage: &'static str) -> (DeployTestResult, Vec<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
        let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let calls_c = calls.clone();

        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 16384];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("");
                let bde = req_line.split("bdename=").nth(1).and_then(|s| s.split('&').next()).unwrap_or("");
                let method = req_line.split("bdemethod=").nth(1).and_then(|s| s.split(['&', ' ']).next()).unwrap_or("");

                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=share") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>2</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=bdecall") {
                    calls_c.lock().await.push(format!("{bde}.{method}"));
                    match method {
                        "Put" | "CheckIn" => format!("<{bde}Response><DataArea><{bde}><versionID>B61O_a_ext.2</versionID></{bde}></DataArea></{bde}Response>"),
                        "Compile" => format!("<{bde}ShowResponse><DataArea><compileResult><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></{bde}ShowResponse>"),
                        "ConvertToRuntime" if fail_stage == "crdd" => "<DR_TableResponse><DataArea><error><message>Token lock in CRDD</message></error></DataArea></DR_TableResponse>".to_string(),
                        "CreateTables" if fail_stage == "create_tables" => "<DR_TableResponse><DataArea><Fault><faultstring>Reconfigure failed (bookkeeper)</faultstring></Fault></DataArea></DR_TableResponse>".to_string(),
                        "executeVSC" if fail_stage == "vsc" => "<VSCShowResponse><DataArea><vscResult verificationCode=\"ERROR\"><warning accepted=\"false\" blocking=\"true\" messageID=\"VSC0099\" warningID=\"W99\" priority=\"high\" location=\"line 1\" element=\"tbl\">Blocking VSC error</warning></vscResult></DataArea></VSCShowResponse>".to_string(),
                        "executeVSC" => "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string(),
                        _ => "<Ok/>".to_string(),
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
            }
        });

        let td = tempdir().unwrap();
        let act_dir = td.path().join("TASK_F [PROJ_F]");
        fs::create_dir_all(act_dir.join("tx/table/abc")).unwrap();
        fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_F [PROJ_F]</name></projectDescription>").unwrap();
        fs::write(act_dir.join("tx/table/abc/txabc001.tbl"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc001</name><DR_Module><Source><expression><![CDATA[| dal]]></expression></Source></DR_Module></DR_Table>").unwrap();
        let mut admin = AdminFile::new();
        admin.after_checkout("tx/table/abc/txabc001.tbl");
        admin.save_to_path(&act_dir.join(".admin")).unwrap();

        let client = HttpClient::new(&base_url, "tok");
        let res = deploy_test(&client, "table", "txabc001", &act_dir, "PROJ_F", "ci", "schema-crdd", false, false)
            .await
            .unwrap();
        let recorded = calls.lock().await.clone();
        (res, recorded)
    }

    let (crdd_fail, crdd_calls) = run_case("crdd").await;
    assert!(!crdd_fail.success, "CRDD fault must fail deploy_test");
    assert!(!crdd_fail.crdd);
    assert!(!crdd_fail.checked_in);
    assert!(!crdd_calls.iter().any(|c| c.ends_with(".CheckIn")), "Must abort before CheckIn on CRDD fail: {crdd_calls:?}");

    let (ct_fail, ct_calls) = run_case("create_tables").await;
    assert!(!ct_fail.success, "CreateTables fault must fail deploy_test");
    assert!(!ct_fail.create_tables);
    assert!(!ct_fail.checked_in);
    assert!(!ct_calls.iter().any(|c| c.ends_with(".CheckIn")), "Must abort before CheckIn on CreateTables fail: {ct_calls:?}");

    let (vsc_fail, vsc_calls) = run_case("vsc").await;
    assert!(!vsc_fail.success, "VSC blocking error must fail deploy_test");
    assert!(!vsc_fail.vsc_passed);
    assert!(!vsc_fail.checked_in);
    assert!(!vsc_calls.iter().any(|c| c.ends_with(".CheckIn")), "Must abort before CheckIn on VSC fail: {vsc_calls:?}");
}

#[tokio::test]
async fn test_prepare_end_activity_single_cmlabel_admin_cp_validation_results_and_filtered_vsc() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let shares: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let share_seq = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let val_reqs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let vsc_targets: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let shares_c = shares.clone();
    let share_seq_c = share_seq.clone();
    let val_c = val_reqs.clone();
    let vsc_c = vsc_targets.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                shares_c.lock().await.push(req_line.to_string());
                let idx = share_seq_c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if idx == 0 {
                    "<ConnectResponse><SessionID>s</SessionID><conid>9</conid></ConnectResponse>".to_string()
                } else {
                    "<ConnectResponse><SessionID>s</SessionID><conid>11</conid></ConnectResponse>".to_string()
                }
            } else if req.contains("bdename=CMLabel") && req.contains("bdemethod=GetModifiedComponents") {
                "<CMLabelResponse><DataArea><ModifiedComponent><name>txabc002</name><type>table</type></ModifiedComponent></DataArea></CMLabelResponse>".to_string()
            } else if req.contains("bdename=DR_Solution") && req.contains("bdemethod=ValidateDevelopmentActivity") {
                val_c.lock().await.push(req.clone());
                "<DR_SolutionShowResponse><DataArea>\
                    <ValidationResult><SoftwareProject>PROJ_A</SoftwareProject><ComponentType>table</ComponentType><ComponentCode>txabc002</ComponentCode><MessageType>error</MessageType><Message>Missing reference label</Message></ValidationResult>\
                    <ValidationResult><SoftwareProject>PROJ_A</SoftwareProject><ComponentType>session</ComponentType><ComponentCode>txabc0100m000</ComponentCode><MessageType>warning</MessageType><Message>Minor layout warning</Message></ValidationResult>\
                </DataArea></DR_SolutionShowResponse>".to_string()
            } else if req.contains("bdename=VSC") && req.contains("bdemethod=executeVSC") {
                let comp = req.split("<componentName>").nth(1).and_then(|s| s.split("</componentName>").next()).unwrap_or("").to_string();
                vsc_c.lock().await.push(comp);
                "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string()
            } else {
                "<Ok/>".to_string()
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_P [PROJ_A]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::create_dir_all(act_dir.join("tx/table/abc")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_P [PROJ_A]</name></projectDescription>").unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-prep-1\nTaskName=TASK_P\nDevelopmentEnvironment=LN_TST\nDevelopmentTimeRepositoryAddress=PROJ_A_dev\n",
    )
    .unwrap();

    // Untouched read-only file (after_get) -> must NEVER have VSC run on it
    let ro_tbl = act_dir.join("tx/table/abc/txabc001.tbl");
    fs::write(&ro_tbl, "<DR_Table><name>txabc001</name></DR_Table>").unwrap();
    ln_scm::scm_engine::set_file_readonly(&ro_tbl, true).unwrap();

    // Created / modified writable file -> MUST have VSC run on it
    let mod_tbl = act_dir.join("tx/table/abc/txabc002.tbl");
    fs::write(&mod_tbl, "<DR_Table><name>txabc002</name></DR_Table>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_get("tx/table/abc/txabc001.tbl");
    admin.after_create("tx/table/abc/txabc002.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");
    let prep = prepare_end_activity(&client, &act_dir, "PROJ_A", false)
        .await
        .unwrap();

    // 1. Single <CMLabel> wrapper (no double-wrapping)
    let sent_reqs = val_reqs.lock().await.clone();
    assert_eq!(sent_reqs.len(), 1);
    assert!(sent_reqs[0].contains("<CMLabel><ModifiedComponent>"), "Expected single <CMLabel> wrapper, got: {}", sent_reqs[0]);
    assert!(!sent_reqs[0].contains("<CMLabel><CMLabel>"), "Double-wrapped <CMLabel> forbidden: {}", sent_reqs[0]);

    // 2. Routed ValidateDevelopmentActivity over LN_TST_admin (separate share conid=11 vs PROJ_A_dev conid=9)
    assert_eq!(shares.lock().await.len(), 2, "Expected two share calls (PROJ_A_dev and LN_TST_admin)");
    assert_eq!(client.resolve_conid("PROJ_A_dev").await.unwrap(), "9");
    assert_eq!(client.resolve_conid("LN_TST_admin").await.unwrap(), "11");
    assert!(sent_reqs[0].contains("conid=11"), "ValidateDevelopmentActivity must use LN_TST_admin conid=11");

    // 3. Structural <ValidationResult> parsing and error detection
    assert!(!prep.server_valid, "Error ValidationResult must mark server_valid=false");
    assert_eq!(prep.validation_results.len(), 2);
    assert_eq!(prep.validation_results[0].software_project, "PROJ_A");
    assert_eq!(prep.validation_results[0].component_type, "table");
    assert_eq!(prep.validation_results[0].component_code, "txabc002");
    assert_eq!(prep.validation_results[0].message_type, "error");
    assert_eq!(prep.validation_results[0].message, "Missing reference label");

    // 4. VSC ran ONLY on modified/created/checked-out txabc002, NEVER on untouched read-only txabc001
    let vsc_ran = vsc_targets.lock().await.clone();
    assert_eq!(vsc_ran, vec!["txabc002".to_string()]);
}

#[tokio::test]
async fn test_prepare_end_activity_falls_back_to_dev_when_admin_returns_bde_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let share_seq = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let val_conids: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let admin_status = Arc::new(std::sync::atomic::AtomicU16::new(500));
    let share_seq_c = share_seq.clone();
    let val_conids_c = val_conids.clone();
    let admin_status_c = admin_status.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let (status, body) = if req_line.contains("method=connect") {
                ("200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string())
            } else if req_line.contains("method=share") {
                let idx = share_seq_c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if idx == 0 {
                    ("200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>9</conid></ConnectResponse>".to_string())
                } else {
                    ("200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>11</conid></ConnectResponse>".to_string())
                }
            } else if req.contains("bdename=CMLabel") && req.contains("bdemethod=GetModifiedComponents") {
                ("200 OK", "<CMLabelResponse><DataArea><ModifiedComponent><name>txabc002</name><type>table</type></ModifiedComponent></DataArea></CMLabelResponse>".to_string())
            } else if req.contains("bdename=DR_Solution") && req.contains("bdemethod=ValidateDevelopmentActivity") {
                let conid = req_line
                    .split("conid=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();
                val_conids_c.lock().await.push(conid.clone());
                if conid == "11" {
                    let st = admin_status_c.load(std::sync::atomic::Ordering::SeqCst);
                    if st == 401 {
                        ("401 Unauthorized", "Unauthorized".to_string())
                    } else {
                        ("500 Internal Server Error", "<error><message>Unknown connection point LN_TST_admin</message></error>".to_string())
                    }
                } else {
                    ("200 OK", "<DR_SolutionShowResponse><DataArea><Ok/></DataArea></DR_SolutionShowResponse>".to_string())
                }
            } else {
                ("200 OK", "<Ok/>".to_string())
            };

            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_FB [PROJ_A]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_FB [PROJ_A]</name></projectDescription>").unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-fb-1\nTaskName=TASK_FB\nDevelopmentEnvironment=LN_TST\nDevelopmentTimeRepositoryAddress=PROJ_A_dev\n",
    )
    .unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. JcaError::Bde on _admin must fall back to PROJ_A_dev (conid=9)
    let client = HttpClient::new(&base_url, "tok");
    let prep = prepare_end_activity(&client, &act_dir, "PROJ_A", true)
        .await
        .unwrap();
    assert!(
        prep.server_valid,
        "ValidateDevelopmentActivity must succeed via _dev fallback after _admin BDE error"
    );
    assert_eq!(
        val_conids.lock().await.as_slice(),
        &["11".to_string(), "9".to_string()],
        "Must attempt _admin (11) then fall back to _dev (9)"
    );

    // 2. JcaError::Auth (401) on _admin must NOT fall back to _dev
    val_conids.lock().await.clear();
    admin_status.store(401, std::sync::atomic::Ordering::SeqCst);
    let prep_auth = prepare_end_activity(&client, &act_dir, "PROJ_A", true)
        .await
        .unwrap();
    assert!(!prep_auth.server_valid, "Auth error must not fall back to _dev");
    let auth_conids = val_conids.lock().await.clone();
    assert!(!auth_conids.is_empty());
    assert!(
        auth_conids.iter().all(|c| c == "11"),
        "401 Auth error must propagate immediately without _dev fallback, got: {auth_conids:?}"
    );
}

#[tokio::test]
async fn test_execute_vsc_payload_and_prepare_end_activity_skips_when_vsc_disabled() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let seen_calls: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_c = seen_calls.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");
            let bde = req_line.split("bdename=").nth(1).and_then(|s| s.split('&').next()).unwrap_or("").to_string();
            let method = req_line.split("bdemethod=").nth(1).and_then(|s| s.split(['&', ' ']).next()).unwrap_or("").to_string();

            let (extra_hdr, body) = if req_line.contains("method=connect") {
                ("", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string())
            } else if req_line.contains("method=share") {
                ("", "<ConnectResponse><SessionID>s</SessionID><conid>5</conid></ConnectResponse>".to_string())
            } else if req_line.contains("method=bdecall") {
                seen_c.lock().await.push((format!("{bde}.{method}"), req.clone()));
                match (bde.as_str(), method.as_str()) {
                    ("CMLabel", "GetModifiedComponents") => ("", "<CMLabelResponse><DataArea><ModifiedComponent><name>txabc002</name><type>table</type></ModifiedComponent></DataArea></CMLabelResponse>".to_string()),
                    ("DR_Solution", "ValidateDevelopmentActivity") => ("", "<DR_SolutionShowResponse><DataArea/></DR_SolutionShowResponse>".to_string()),
                    ("VSC", "isVSCEnabled") => ("", "<VSC><isEnabled></isEnabled></VSC>".to_string()),
                    ("VSC", "executeVSC") => ("X-Infor-BDEException: -12\r\n", "<VSCShowResponse><InformationArea><Message><messageCode>tlvscs3400.17</messageCode><messageType>Error</messageType><messageText>Verification Code not found for package combination.</messageText></Message></InformationArea></VSCShowResponse>".to_string()),
                    _ => ("", "<Ok/>".to_string()),
                }
            } else {
                ("", "<Ok/>".to_string())
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\n{}Content-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                extra_hdr,
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_VSC_OFF [PROJ_A]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::create_dir_all(act_dir.join("tx/table/abc")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_VSC_OFF [PROJ_A]</name></projectDescription>").unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-voff\nTaskName=TASK_VSC_OFF\nDevelopmentEnvironment=LN_TST\nDevelopmentTimeRepositoryAddress=PROJ_A_dev\n",
    )
    .unwrap();
    fs::write(act_dir.join("tx/table/abc/txabc002.tbl"), "<DR_Table><name>txabc002</name></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/table/abc/txabc002.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");

    // 1. Direct execute_vsc must omit <packageCombination> and surface VSC.executeVSC errors directly without DR_* fallback
    let vsc_err = execute_vsc(&client, "table", "txabc002", "PROJ_A", Some(&act_dir))
        .await
        .unwrap_err();
    assert!(vsc_err.to_string().contains("tlvscs3400.17"), "Expected real VSC error, got: {vsc_err}");
    let calls = seen_calls.lock().await.clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "VSC.executeVSC");
    assert!(
        !calls[0].1.contains("<packageCombination>"),
        "executeVSC must match Build 0640 ExecuteVSC.class without <packageCombination>: {}",
        calls[0].1
    );

    // 2. prepare_end_activity must skip executeVSC when VSC.isVSCEnabled returns false
    seen_calls.lock().await.clear();
    let prep = prepare_end_activity(&client, &act_dir, "PROJ_A", false)
        .await
        .unwrap();
    assert!(prep.vsc_passed, "Disabled VSC should not fail prepare_end_activity");
    assert!(prep.vsc_results.is_empty());
    let prep_calls = seen_calls.lock().await.clone();
    assert!(prep_calls.iter().any(|(m, _)| m == "VSC.isVSCEnabled"));
    assert!(!prep_calls.iter().any(|(m, _)| m == "VSC.executeVSC"));
}
