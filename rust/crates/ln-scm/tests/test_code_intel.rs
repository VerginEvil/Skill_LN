use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_jca::client::HttpClient;
use ln_scm::code_intel::*;

#[tokio::test]
async fn test_fglstudio_code_intel_mock_suite() {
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
            } else if req.contains("bdename=FglStudio") && req.contains("bdemethod=compileSource") {
                assert!(req.contains("<packageCode>tx</packageCode>"));
                assert!(req.contains("select * from tccom001"));
                "<FglStudioShowResponse><DataArea><compileResult><error line=\"5\" source=\"adhoc.4gl\">Syntax error</error><warning line=\"2\" source=\"adhoc.4gl\" level=\"W2\">Unused variable</warning><bicCommand>bic6.2 -w adhoc.4gl</bicCommand><summary totalErrors=\"1\" totalWarnings=\"1\"/></compileResult></DataArea></FglStudioShowResponse>"
            } else if req.contains("bdename=FglStudio") && req.contains("bdemethod=Searchpattern") {
                assert!(req.contains("<pattern>db.update</pattern>"));
                assert!(req.contains("<packageCode>wh</packageCode>"));
                "<FglStudioResponse><DataArea><results><match component=\"whwmd4100m000\" line=\"120\" snippet=\"db.update(twhwmd400)\" type=\"session\" package=\"wh\"/><match component=\"whwmd400\" line=\"45\" snippet=\"db.update\" type=\"table\" package=\"wh\"/></results></DataArea></FglStudioResponse>"
            } else if req.contains("bdename=fglstudio") && req.contains("bdemethod=isValidFunction") {
                assert!(req.contains("<sourceFileName>whwmd4100m000.4gl</sourceFileName>"));
                assert!(req.contains("<pattern>calculate_total</pattern>"));
                "<fglstudioResponse><DataArea><result>true</result></DataArea></fglstudioResponse>"
            } else if req.contains("bdename=fglstudio") && req.contains("bdemethod=GetCallHierarchyData") {
                assert!(req.contains("<callMode>callers</callMode>"));
                "<fglstudioResponse><DataArea><hierarchy><caller name=\"process_order\" type=\"function\" file=\"whwmd4100m000.4gl\" line=\"88\"/><caller name=\"batch_run\" type=\"function\" file=\"whwmd4200m000.4gl\" line=\"215\"/></hierarchy></DataArea></fglstudioResponse>"
            } else if req.contains("bdename=FglStudio") && req.contains("bdemethod=OpenDeclarationFunction") {
                assert!(req.contains("<compCodeFunction>whwmd4100m000</compCodeFunction>"));
                assert!(req.contains("<function>calculate_total</function>"));
                "<FglStudioResponse><DataArea><compCodeFunction>txwhwmdlib01</compCodeFunction><compTypeFunction>library</compTypeFunction><lineno>142</lineno></DataArea></FglStudioResponse>"
            } else if req.contains("bdename=FglStudio") && req.contains("bdemethod=GetScriptComponents") {
                assert!(req.contains("<packageCode>tx</packageCode>"));
                "<FglStudioResponse><DataArea><components><component name=\"whwmd400\" type=\"table\" versionID=\"B61O_a_ext\"/><component name=\"itccom0001\" type=\"include\" versionID=\"B61O_a_ext\"/></components></DataArea></FglStudioResponse>"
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

    // 1. Test compile_source_adhoc
    let comp_res = compile_source_adhoc(
        &client,
        "tx",
        "select * from tccom001",
        "-w",
        "TEST_PROJ",
        None,
    ).await.unwrap();

    assert!(!comp_res.success); // Has 1 error
    assert_eq!(comp_res.package_code, "tx");
    assert_eq!(comp_res.bic_command, "bic6.2 -w adhoc.4gl");
    assert_eq!(comp_res.errors.len(), 1);
    assert_eq!(comp_res.errors[0].line, 5);
    assert_eq!(comp_res.warnings.len(), 1);
    assert_eq!(comp_res.warnings[0].line, 2);

    // 2. Test search_server_pattern
    let search_res = search_server_pattern(
        &client,
        "db.update",
        "wh",
        "TEST_PROJ",
        None,
    ).await.unwrap();

    assert_eq!(search_res.total_matches, 2);
    assert_eq!(search_res.matches[0].component, "whwmd4100m000");
    assert_eq!(search_res.matches[0].line, 120);
    assert_eq!(search_res.matches[0].comp_type, "session");
    assert_eq!(search_res.matches[1].component, "whwmd400");
    assert_eq!(search_res.matches[1].line, 45);

    // 3. Test get_call_hierarchy
    let call_res = get_call_hierarchy(
        &client,
        "whwmd4100m000.4gl",
        "calculate_total",
        "callers",
        "TEST_PROJ",
        None,
    ).await.unwrap();

    assert!(call_res.is_valid);
    assert_eq!(call_res.total_nodes, 2);
    assert_eq!(call_res.hierarchy[0].function, "process_order");
    assert_eq!(call_res.hierarchy[0].line, 88);
    assert_eq!(call_res.hierarchy[1].function, "batch_run");
    assert_eq!(call_res.hierarchy[1].line, 215);

    // 4. Test open_declaration
    let decl_res = open_declaration(
        &client,
        "whwmd4100m000",
        "session",
        "calculate_total",
        "",
        "TEST_PROJ",
        None,
    ).await.unwrap();

    assert!(decl_res.found);
    assert_eq!(decl_res.component_code, "txwhwmdlib01");
    assert_eq!(decl_res.component_type, "library");
    assert_eq!(decl_res.line_number, 142);

    // 5. Test get_related_script_components
    let rel_res = get_related_script_components(
        &client,
        "tx",
        "#include <itccom0001>\ntable twhwmd400\n",
        "TEST_PROJ",
        None,
    ).await.unwrap();

    assert_eq!(rel_res.total_components, 2);
    assert_eq!(rel_res.components[0].name, "whwmd400");
    assert_eq!(rel_res.components[0].comp_type, "table");
    assert_eq!(rel_res.components[1].name, "itccom0001");
    assert_eq!(rel_res.components[1].comp_type, "include");
}

#[tokio::test]
async fn test_compile_source_adhoc_bde_mode_default_flags_escaping_and_faults() {
    use tempfile::tempdir;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_clone = captured.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            cap_clone.lock().await.push(req.clone());
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>3</conid></ConnectResponse>"
            } else if req.contains("bdename=FglStudio") && req.contains("bdemethod=compileSource") {
                assert!(req.contains("<compileSourceRequest>"), "Must execute in Bde mode (<compileSourceRequest>), got: {req}");
                assert!(req_line.contains("conid=3"), "Must route via <project>_dev shared conid");
                assert!(req.contains("<ActivityID>"), "Must include <ActivityID> when activity supplied");
                if req.contains("<flags>-u</flags>") {
                    "<FglStudio><compileResult/></FglStudio>"
                } else if req.contains("invalid_code") {
                    "<FglStudioResponse><DataArea><error><message>Can't open input file '2610'</message></error></DataArea></FglStudioResponse>"
                } else if req.contains("basename_error") {
                    "<FglStudio><compileResult rootFileName=\"c:\\bse\\tmp/tmp426480369\"><error source=\"tmp426480369\" line=\"4\">'undeclared' not declared</error><summary numberOfErrors=\"1\"/><bicCommand>bic6.2 -w ${BSE_TMP}/tmp426480369</bicCommand></compileResult></FglStudio>"
                } else {
                    assert!(req.contains("<flags>-w</flags>"), "Empty flags must default to -w so bic6.2 executes cleanly");
                    assert!(req.contains("&lt;itccom0001&gt;"), "XML special chars in source must be entity-escaped");
                    "<FglStudioResponse><DataArea><compileResult rootFileName=\"adhoc.4gl\"><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></FglStudioResponse>"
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
    let act_dir = td.path().join("TASK_CI [PROJ_CI]");
    std::fs::create_dir_all(act_dir.join(".settings")).unwrap();
    std::fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_CI [PROJ_CI]</name></projectDescription>").unwrap();
    std::fs::write(act_dir.join(".settings/properties.index"), "activityUUID=uuid-ci-1\nDevelopmentTimeRepositoryAddress=PROJ_CI_dev\n").unwrap();

    let client = HttpClient::new(&base_url, "tok");

    // 1. Valid source with empty flags and XML chars (`<itccom0001>`)
    let ok_res = compile_source_adhoc(
        &client,
        "tx",
        "#include <itccom0001>\nfunction extern void ok() {}",
        "",
        "PROJ_CI",
        Some(&act_dir),
    )
    .await
    .unwrap();
    assert!(ok_res.success);
    assert!(ok_res.errors.is_empty());

    // 2. Server fault without <compileResult> must report success=false
    let err_res = compile_source_adhoc(
        &client,
        "tx",
        "invalid_code",
        "",
        "PROJ_CI",
        Some(&act_dir),
    )
    .await
    .unwrap();
    assert!(!err_res.success, "Fault response must never falsely report success=true");
    assert!(!err_res.errors.is_empty());

    // 3. Empty <compileResult/> with no bicCommand (e.g. -u flag rejected by bic6.2) must fail
    let empty_res = compile_source_adhoc(
        &client,
        "tc",
        "function extern void ok() {}",
        "-u",
        "PROJ_CI",
        Some(&act_dir),
    )
    .await
    .unwrap();
    assert!(!empty_res.success, "Empty <compileResult/> without bicCommand must report success=false");
    assert_eq!(empty_res.errors.len(), 1);
    assert_eq!(empty_res.errors[0].code, "COMPILE_SOURCE_EMPTY_RESULT");

    // 4. Full-path rootFileName vs basename source must set is_include=false
    let base_res = compile_source_adhoc(
        &client,
        "tc",
        "basename_error",
        "",
        "PROJ_CI",
        Some(&act_dir),
    )
    .await
    .unwrap();
    assert!(!base_res.success);
    assert_eq!(base_res.errors.len(), 1);
    assert!(!base_res.errors[0].is_include, "Basename matching full-path rootFileName is not an #include");
}

#[tokio::test]
async fn test_code_intel_routes_through_project_dev() {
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
                "<ConnectResponse><SessionID>s</SessionID><conid>3</conid></ConnectResponse>"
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
                conids_clone.lock().await.push((bde_m, conid));
                "<FglStudioResponse><DataArea><ok/></DataArea></FglStudioResponse>"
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

    let client = HttpClient::new(&base_url, "tok");
    let _ = search_server_pattern(&client, "pat", "tx", "DEV_PROJ", None).await.unwrap();
    let _ = get_call_hierarchy(&client, "lib.4gl", "fn_a", "callers", "DEV_PROJ", None).await.unwrap();
    let _ = open_declaration(&client, "lib", "library", "fn_a", "", "DEV_PROJ", None).await.unwrap();
    let _ = get_related_script_components(&client, "tx", "", "DEV_PROJ", None).await.unwrap();

    let shares = share_targets.lock().await.clone();
    assert!(!shares.is_empty(), "Expected method=share for DEV_PROJ_dev");
    assert_eq!(client.resolve_conid("DEV_PROJ_dev").await.unwrap(), "3");
    let conids = bde_conids.lock().await.clone();
    assert!(
        conids.iter().all(|(_, cid)| cid == "3"),
        "All code_intel calls must route through DEV_PROJ_dev conid=3, got: {conids:?}"
    );
}
