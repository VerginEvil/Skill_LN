use std::fs;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_jca::client::HttpClient;
use ln_scm::{
    vsc_accept_warning, vsc_decline_warning, vsc_get_message_help, vsc_is_enabled, vsc_list,
};

#[tokio::test]
async fn test_vsc_lifecycle_all_5_proxies_and_tier3_gate() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let captured: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_c = captured.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");
            let method = req_line
                .split("bdemethod=")
                .nth(1)
                .and_then(|s| s.split(['&', ' ']).next())
                .unwrap_or("")
                .to_string();

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>4</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=bdecall") {
                cap_c.lock().await.push((method.clone(), req.clone()));
                match method.as_str() {
                    "isVSCEnabled" => "<VSCShowResponse><DataArea><isVSCEnabled>true</isVSCEnabled></DataArea></VSCShowResponse>".to_string(),
                    "List" => "<VSCListResponse><DataArea><VSC warningID=\"W7001\" messageID=\"VSC0102\" componentName=\"txabc001\" componentType=\"table\" accepted=\"false\" blocking=\"true\" priority=\"high\" location=\"line 12\" element=\"before.save.object\">Missing transaction guard</VSC></DataArea></VSCListResponse>".to_string(),
                    "getVSCMessageHelp" => "<VSCShowResponse><DataArea><VSC><messageID>VSC0102</messageID><helpText>Use retryable transaction wrapper.</helpText></VSC></DataArea></VSCShowResponse>".to_string(),
                    "AcceptWarning" => "<VSCShowResponse><DataArea><Ok/></DataArea></VSCShowResponse>".to_string(),
                    "DeclineWarning" => "<VSCShowResponse><DataArea><Ok/></DataArea></VSCShowResponse>".to_string(),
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
    let act_dir = td.path().join("TASK_VSC [PROJ_V]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_VSC [PROJ_V]</name></projectDescription>").unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-vsc-1\nTaskName=TASK_VSC\nDevelopmentTimeRepositoryAddress=PROJ_V_dev\n",
    )
    .unwrap();

    let client = HttpClient::new(&base_url, "tok");

    // 1. Tier 3 gate blocks AcceptWarning & DeclineWarning BEFORE any network I/O when confirm=false
    let accept_gate = vsc_accept_warning(&client, "W7001", "Approved exception", false, "PROJ_V", Some(&act_dir))
        .await
        .unwrap_err();
    assert!(accept_gate.to_string().contains("SAFETY_GATE_TIER3"), "Got: {accept_gate}");

    let decline_gate = vsc_decline_warning(&client, "W7001", None, false, "PROJ_V", Some(&act_dir))
        .await
        .unwrap_err();
    assert!(decline_gate.to_string().contains("SAFETY_GATE_TIER3"), "Got: {decline_gate}");
    assert!(captured.lock().await.is_empty(), "Tier 3 block must make zero BDE calls");

    // 2. VSC.isVSCEnabled (Tier 1)
    let enabled = vsc_is_enabled(&client, "PROJ_V", Some(&act_dir)).await.unwrap();
    assert!(enabled.enabled);

    // 3. VSC.List filtered by VSC.componentName and VSC.componentType (Tier 1)
    let items = vsc_list(&client, Some("table"), Some("txabc001"), "PROJ_V", Some(&act_dir))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].warning_id, "W7001");
    assert_eq!(items[0].message_id, "VSC0102");
    assert_eq!(items[0].component_name, "txabc001");
    assert_eq!(items[0].component_type, "table");
    assert!(items[0].blocking);

    // 4. VSC.getVSCMessageHelp (Tier 1)
    let help = vsc_get_message_help(&client, "VSC0102", "PROJ_V", Some(&act_dir))
        .await
        .unwrap();
    assert_eq!(help.message_id, "VSC0102");
    assert!(help.help_text.contains("Use retryable transaction wrapper."));

    // 5. VSC.AcceptWarning with confirm=true (Tier 3)
    let acc = vsc_accept_warning(&client, "W7001", "Approved legacy exception", true, "PROJ_V", Some(&act_dir))
        .await
        .unwrap();
    assert!(acc.success);
    assert_eq!(acc.action, "accept");

    // 6. VSC.DeclineWarning with confirm=true (Tier 3)
    let dec = vsc_decline_warning(&client, "W7001", None, true, "PROJ_V", Some(&act_dir))
        .await
        .unwrap();
    assert!(dec.success);
    assert_eq!(dec.action, "decline");

    // Verify exact wire contracts
    let log = captured.lock().await.clone();
    assert_eq!(
        log.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
        vec!["isVSCEnabled", "List", "getVSCMessageHelp", "AcceptWarning", "DeclineWarning"]
    );
    assert!(log[0].1.contains("<activityContext>PROJ_V_dev</activityContext>"));
    assert!(log[1].1.contains("<attributeName>VSC.componentName</attributeName><instanceValue>txabc001</instanceValue>"));
    assert!(log[1].1.contains("<attributeName>VSC.componentType</attributeName><instanceValue>table</instanceValue>"));
    assert!(log[2].1.contains("<VSC><messageID>VSC0102</messageID></VSC>"));
    assert!(
        log[3].1.contains("<VSC><warningID>W7001</warningID><acceptionReason>Approved legacy exception</acceptionReason></VSC>"),
        "AcceptWarning must send exact <acceptionReason> tag, got: {}",
        log[3].1
    );
    assert!(log[4].1.contains("<VSC><warningID>W7001</warningID></VSC>"));
}
