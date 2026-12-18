use std::time::Duration;
use ln_daemon::client::DaemonClient;
use ln_daemon::server::{DaemonServer, DaemonServerError};
use serde_json::json;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn test_daemon_server_client_lifecycle_and_fifo() {
    // 1. Mock JCA HTTP server
    let http_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_port = http_listener.local_addr().unwrap().port();
    let backend_url = format!("http://127.0.0.1:{http_port}/TENANT/LN/webservice");

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = http_listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);

            let (status_line, body) = if req.contains("method=connect") {
                ("HTTP/1.1 200 OK", "<ConnectResponse><company>0</company><conid>1</conid><version>1</version></ConnectResponse>")
            } else if req.contains("method=share") {
                ("HTTP/1.1 200 OK", "<ConnectResponse><company>0</company><conid>2</conid><version>1</version></ConnectResponse>")
            } else if req.contains("method=bdecall") {
                ("HTTP/1.1 200 OK", "<BdeResponse><DataArea><Result>Success</Result></DataArea></BdeResponse>")
            } else if req.contains("method=disconnect") {
                ("HTTP/1.1 200 OK", "<DisconnectResponse/>")
            } else {
                ("HTTP/1.1 404 Not Found", "Not Found")
            };

            let resp = format!(
                "{}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status_line,
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let ws_dir = tempdir().unwrap();
    let ws_path = ws_dir.path();

    // 2. Start DaemonServer
    let server = DaemonServer::with_timeouts(Some(ws_path), 0, 1800, 60);
    let ws_path_buf = ws_path.to_path_buf();

    let server_task = tokio::spawn(async move {
        let _ = server.run().await;
    });

    // Wait briefly for daemon to initialize and write registration file
    tokio::time::sleep(Duration::from_millis(150)).await;

    // 3. Connect DaemonClient
    let client = DaemonClient::new(Some(&ws_path_buf));
    let info = client.get_info().expect("Should read daemon registration");
    assert_eq!(info.engine, "rust-native");
    assert!(info.port > 0);

    // 4. Test Single-Leader lock: second daemon on same workspace must fail
    let second_server = DaemonServer::new(Some(&ws_path_buf), 0);
    match second_server.run().await {
        Err(DaemonServerError::AlreadyRunning) => {}
        other => panic!("Expected DaemonServerError::AlreadyRunning, got {:?}", other),
    }

    // 5. Test ping
    let ping_ok = client.ping().await.expect("Ping should succeed");
    assert!(ping_ok);

    // 6. Test status
    let status_res = client.status().await.expect("Status should succeed");
    assert_eq!(status_res.get("status").and_then(|s| s.as_str()), Some("running"));

    // 7. Test update_token
    let token_ok = client.update_token("new_hot_swap_token").await.expect("Update token should succeed");
    assert!(token_ok);

    // 8. Test execute_bde
    let bde_params = json!({
        "backend": backend_url,
        "tenant": "TENANT",
        "token": "bearer_token",
        "bde": "ItemManager",
        "method": "GetItem",
        "mode": "BDE",
        "requestXml": "<Query/>"
    });
    let bde_res = client.send_rpc("execute_bde", bde_params, Duration::from_secs(5)).await.unwrap();
    assert!(bde_res.get("xml").and_then(|x| x.as_str()).unwrap().contains("<Result>Success</Result>"));

    // 9. Test security hard-block on EndActivity
    let blocked_params = json!({
        "backend": backend_url,
        "tenant": "TENANT",
        "token": "bearer_token",
        "bde": "ActivityManager",
        "method": "EndActivity",
        "mode": "BDE",
    });
    let blocked_err = client.send_rpc("execute_bde", blocked_params, Duration::from_secs(5)).await.unwrap_err();
    match blocked_err {
        ln_daemon::client::DaemonClientError::Rpc { code, message } => {
            assert_eq!(code, -32003);
            assert!(message.contains("[SECURITY_BLOCK]"));
        }
        other => panic!("Expected RPC error -32003, got {:?}", other),
    }

    // 10. Test concurrent FIFO requests over multiple client handles
    let mut handles = Vec::new();
    for _i in 0..5 {
        let port = info.port;
        handles.push(tokio::spawn(async move {
            let cl = DaemonClient::with_port(port);
            cl.ping().await.unwrap()
        }));
    }
    for h in handles {
        let ok = h.await.unwrap();
        assert!(ok);
    }

    // 11. Test shutdown
    let shutdown_ok = client.shutdown().await.expect("Shutdown should succeed");
    assert!(shutdown_ok);

    let _ = server_task.await;
}

#[tokio::test]
async fn test_ln_daemon_transport_reuses_jca_session_preserves_errors_and_recovers_expired_session() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use ln_daemon::LnDaemonTransport;
    use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
    use ln_jca::client::HttpClient;
    use ln_jca::error::JcaError;
    use ln_jca::filter::{BdeFilter, BdeSelection, ComparisonOperator, FilterExpression, LogicalOperator};

    let http_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_port = http_listener.local_addr().unwrap().port();
    let backend_url = format!("http://127.0.0.1:{http_port}/TENANT/LN/webservice");

    let connect_count = Arc::new(AtomicUsize::new(0));
    let share_count = Arc::new(AtomicUsize::new(0));
    let bde_count = Arc::new(AtomicUsize::new(0));
    let disconnect_count = Arc::new(AtomicUsize::new(0));
    let last_auth = Arc::new(std::sync::Mutex::new(String::new()));
    let last_body = Arc::new(std::sync::Mutex::new(String::new()));

    let cc = connect_count.clone();
    let sc = share_count.clone();
    let bc = bde_count.clone();
    let dc = disconnect_count.clone();
    let la = last_auth.clone();
    let lb = last_body.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = http_listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_lower = req.to_lowercase();
            let body_part = req.split("\r\n\r\n").nth(1).unwrap_or("").to_string();

            if let Some(auth_line) = req.lines().find(|l| l.to_ascii_lowercase().starts_with("authorization:")) {
                *la.lock().unwrap() = auth_line.trim().to_string();
            }
            if !body_part.is_empty() {
                *lb.lock().unwrap() = body_part.clone();
            }

            let (status_line, headers, body) = if req.contains("method=connect") {
                let id = cc.fetch_add(1, Ordering::SeqCst) + 1;
                (
                    "HTTP/1.1 200 OK",
                    format!("Set-Cookie: JSESSIONID=daemon_s{id}; Path=/\r\nContent-Type: application/xml\r\n"),
                    format!("<ConnectResponse><company>100</company><conid>{id}</conid><version>1</version></ConnectResponse>"),
                )
            } else if req.contains("method=share") {
                let id = sc.fetch_add(1, Ordering::SeqCst) + 10;
                assert!(req_lower.contains("cookie: jsessionid=daemon_s"));
                (
                    "HTTP/1.1 200 OK",
                    "Content-Type: application/xml\r\n".to_string(),
                    format!("<ConnectResponse><company>100</company><conid>{id}</conid><version>1</version></ConnectResponse>"),
                )
            } else if req.contains("method=bdecall") {
                assert!(req_lower.contains("cookie: jsessionid=daemon_s"));
                if req.contains("bdemethod=MissingComp") {
                    (
                        "HTTP/1.1 200 OK",
                        "X-Infor-BDEException: 404\r\nContent-Type: application/xml\r\n".to_string(),
                        "<InformationArea><message>Component not found</message></InformationArea>".to_string(),
                    )
                } else {
                    let call_n = bc.fetch_add(1, Ordering::SeqCst) + 1;
                    if call_n == 3 {
                        (
                            "HTTP/1.1 500 Internal Server Error",
                            "Content-Type: application/xml\r\n".to_string(),
                            "<error><message>Session expired</message></error>".to_string(),
                        )
                    } else {
                        (
                            "HTTP/1.1 200 OK",
                            "Content-Type: application/xml\r\n".to_string(),
                            format!("<BdeResponse><DataArea><Result call=\"{call_n}\">Success</Result></DataArea></BdeResponse>"),
                        )
                    }
                }
            } else if req.contains("method=disconnect") {
                dc.fetch_add(1, Ordering::SeqCst);
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n".to_string(), "<DisconnectResponse/>".to_string())
            } else {
                ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n".to_string(), "pong".to_string())
            };

            let resp = format!(
                "{}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                status_line,
                headers,
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let ws_dir = tempdir().unwrap();
    let ws_path = ws_dir.path().to_path_buf();
    let server = DaemonServer::with_timeouts(Some(&ws_path), 0, 1800, 60);
    let server_task = tokio::spawn(async move {
        let _ = server.run().await;
    });
    tokio::time::sleep(Duration::from_millis(150)).await;

    let daemon_client = DaemonClient::new(Some(&ws_path));
    let transport = Arc::new(LnDaemonTransport::new(daemon_client));
    let http_client = HttpClient::new(&backend_url, "tok_initial");
    http_client.set_default_company("100");
    http_client.set_daemon_transport(transport);

    // 1. First call via ProjectServer -> 1 connect
    let mgr_ps = JcaBdeManager::new(&http_client, "ProjectServer");
    let r1 = mgr_ps
        .execute(&BdeParams {
            bde_name: "SoftwareProject_V2".into(),
            method_name: "Show".into(),
            mode: Some(BdeExecutionMode::Show),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(r1.contains("call=\"1\""));
    assert_eq!(connect_count.load(Ordering::SeqCst), 1);

    // 2. Second call via PROJ_dev with programmatic BdeFilter + BdeSelection -> 1 share, 0 extra connects
    let mgr_dev = JcaBdeManager::new(&http_client, "PROJ_dev");
    let filter = BdeFilter::with_expression(FilterExpression::Logical {
        operator: LogicalOperator::And,
        expressions: vec![FilterExpression::Comparison {
            operator: ComparisonOperator::Eq,
            attribute: "name".into(),
            value: "tcibd001".into(),
        }],
    });
    http_client.set_access_token("tok_hotswap");
    let r2 = mgr_dev
        .execute(&BdeParams {
            bde_name: "DR_Table".into(),
            method_name: "Get".into(),
            mode: Some(BdeExecutionMode::Show),
            selection: Some(BdeSelection::from_fields(&["name", "description"])),
            filter: Some(filter),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(r2.contains("call=\"2\""));
    assert_eq!(connect_count.load(Ordering::SeqCst), 1);
    assert_eq!(share_count.load(Ordering::SeqCst), 1);
    assert!(last_auth.lock().unwrap().contains("Bearer tok_hotswap"));
    let sent_xml = last_body.lock().unwrap().clone();
    assert!(sent_xml.contains("<selectionAttribute>name</selectionAttribute>"), "Selection lost over daemon: {sent_xml}");
    assert!(sent_xml.contains("<attributeName>name</attributeName>"), "Programmatic filter lost over daemon: {sent_xml}");

    // 3. Structured BDE exception preserves exception_code across daemon RPC
    let bde_err = mgr_dev
        .execute(&BdeParams {
            bde_name: "DR_Table".into(),
            method_name: "MissingComp".into(),
            mode: Some(BdeExecutionMode::Bde),
            ..Default::default()
        })
        .await
        .unwrap_err();
    match bde_err {
        JcaError::Bde(e) => {
            assert_eq!(e.exception_code, Some(404));
            assert!(e.message.contains("Component not found"));
        }
        other => panic!("Expected structured JcaError::Bde, got {:?}", other),
    }

    // 4. Session expiry triggers automatic reconnect inside daemon and retries once
    let r3 = mgr_dev
        .execute(&BdeParams {
            bde_name: "DR_Table".into(),
            method_name: "Get".into(),
            mode: Some(BdeExecutionMode::Show),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(r3.contains("call=\"4\""));
    assert_eq!(connect_count.load(Ordering::SeqCst), 2);

    // 5. disconnect_all on ViaDaemon client must NOT tear down daemon session
    http_client.disconnect_all().await.unwrap();
    assert_eq!(disconnect_count.load(Ordering::SeqCst), 0);

    // 6. Daemon shutdown disconnects JCA sessions cleanly
    DaemonClient::new(Some(&ws_path)).shutdown().await.unwrap();
    let _ = server_task.await;
    assert!(disconnect_count.load(Ordering::SeqCst) >= 1);
}

#[tokio::test]
async fn test_daemon_idle_timeout_auto_shutdown() {
    let ws_dir = tempdir().unwrap();
    let ws_path = ws_dir.path().to_path_buf();
    let server = DaemonServer::with_timeouts(Some(&ws_path), 0, 1, 60);
    let server_task = tokio::spawn(async move { server.run().await });

    tokio::time::sleep(Duration::from_millis(150)).await;
    let client = DaemonClient::new(Some(&ws_path));
    assert!(client.ping().await.unwrap());

    // Wait past 1s idle timeout (+ 500ms poll tick)
    tokio::time::sleep(Duration::from_millis(1800)).await;
    let res = server_task.await.unwrap();
    assert!(res.is_ok(), "Daemon should exit cleanly on idle timeout: {:?}", res);
    assert!(client.get_info().is_err(), "Registration file must be removed on idle shutdown");
}

#[tokio::test]
async fn test_via_daemon_reactive_401_refresh_updates_daemon_and_retries_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use ln_daemon::LnDaemonTransport;
    use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
    use ln_jca::client::{HttpClient, TokenRefreshCallback};

    let http_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_port = http_listener.local_addr().unwrap().port();
    let backend_url = format!("http://127.0.0.1:{http_port}/TENANT/LN/webservice");

    let seen_auth = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let sa_bg = seen_auth.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = http_listener.accept().await {
            let sa = sa_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                sa.lock().unwrap().push(auth.clone());

                let (status, body) = if !auth.contains("Bearer tok_fresh") {
                    ("HTTP/1.1 401 Unauthorized", "Expired")
                } else if req.contains("method=connect") {
                    ("HTTP/1.1 200 OK", "<ConnectResponse><company>0</company><conid>1</conid><version>1</version></ConnectResponse>")
                } else if req.contains("method=bdecall") {
                    ("HTTP/1.1 200 OK", "<ShowResponse><DataArea><Ok>RefreshedViaDaemon</Ok></DataArea></ShowResponse>")
                } else {
                    ("HTTP/1.1 200 OK", "<DisconnectResponse/>")
                };

                let resp = format!(
                    "{status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let ws_dir = tempdir().unwrap();
    let ws_path = ws_dir.path().to_path_buf();
    let server = DaemonServer::with_timeouts(Some(&ws_path), 0, 1800, 60);
    let server_task = tokio::spawn(async move {
        let _ = server.run().await;
    });
    tokio::time::sleep(Duration::from_millis(150)).await;

    let daemon_client = DaemonClient::new(Some(&ws_path));
    let transport = Arc::new(LnDaemonTransport::new(daemon_client));
    let http_client = HttpClient::new(&backend_url, "tok_stale");
    let refresh_calls = Arc::new(AtomicUsize::new(0));
    let rc_bg = refresh_calls.clone();
    let cb: TokenRefreshCallback = Arc::new(move |_| {
        let rc = rc_bg.clone();
        Box::pin(async move {
            rc.fetch_add(1, Ordering::SeqCst);
            Ok("tok_fresh".to_string())
        })
    });
    http_client.set_token_refresh_callback(cb);
    http_client.set_daemon_transport(transport);

    let mgr = JcaBdeManager::new(&http_client, "ProjectServer");
    let res = mgr
        .execute(&BdeParams {
            bde_name: "Application".into(),
            method_name: "List".into(),
            mode: Some(BdeExecutionMode::Show),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(res.contains("RefreshedViaDaemon"));
    assert_eq!(refresh_calls.load(Ordering::SeqCst), 1);
    assert_eq!(http_client.get_access_token(), "tok_fresh");

    DaemonClient::new(Some(&ws_path)).shutdown().await.unwrap();
    let _ = server_task.await;
}
