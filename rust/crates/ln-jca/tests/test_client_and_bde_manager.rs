use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
use ln_jca::client::{ConnectOptions, HttpClient};
use ln_jca::filter::{BdeFilter, BdeSelection};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn test_jca_client_and_bde_manager_lifecycle() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);

            let req_lower = req.to_lowercase();
            let req_line = req.lines().next().unwrap_or("");
            let is_numeric_conid = req_line
                .split("conid=")
                .nth(1)
                .map(|rest| rest.split(['&', ' ']).next().unwrap_or(""))
                .map(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit()))
                .unwrap_or(false);

            let (status_line, headers, body) = if req.contains("method=connect") {
                assert!(req_lower.contains("authorization: bearer mock_access_token"));
                assert!(req_lower.contains("user-agent: jcawebclient (lnstudio)"));
                let body = "<ConnectResponse><company>0</company><companyDesc>Test Co</companyDesc><currentPack>B61U_a</currentPack><firstdayofweek>1</firstdayofweek><lnuser>testuser</lnuser><timeout>300</timeout><conid>1</conid><version>1</version></ConnectResponse>";
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=mock_session_123; Path=/\r\nContent-Type: application/xml\r\n", body)
            } else if req.contains("method=share") {
                assert!(req_lower.contains("cookie: jsessionid=mock_session_123"));
                let body = "<ConnectResponse><company>0</company><conid>2</conid><version>1</version></ConnectResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("method=disconnect") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DisconnectResponse/>")
            } else if req.contains("method=ping") {
                assert!(req_lower.contains("cookie: jsessionid=mock_session_123"));
                ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n", "pong")
            } else if req.contains("method=bdecall") && !is_numeric_conid {
                ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>")
            } else if req.contains("method=bdecall") && req.contains("bdemethod=ListItems") {
                assert!(req_lower.contains("cookie: jsessionid=mock_session_123"));
                if req.contains("<iteratorID>42</iteratorID>") {
                    // Page 2 (end)
                    let body = "<ListItemsResponse><ControlArea><iteratorID>-1</iteratorID></ControlArea><DataArea><Item id=\"2\"/></DataArea></ListItemsResponse>";
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
                } else {
                    // Page 1
                    let body = "<ListItemsResponse><ControlArea><iteratorID>42</iteratorID></ControlArea><DataArea><Item id=\"1\"/></DataArea></ListItemsResponse>";
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
                }
            } else if req.contains("method=bdecall") && req.contains("bdemethod=GetItem") {
                // SHOW mode
                let body = "<GetItemResponse><ControlArea/><DataArea><ItemDetail id=\"100\"><name>Widget</name></ItemDetail></DataArea></GetItemResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("method=bdecall") && req.contains("bdemethod=FailCall") {
                // BDE Exception via header
                let body = "<InformationArea><message>Invalid component ID</message></InformationArea>";
                ("HTTP/1.1 200 OK", "X-Infor-BDEException: 101\r\nContent-Type: application/xml\r\n", body)
            } else if req.contains("method=file_download") {
                ("HTTP/1.1 200 OK", "Content-Type: application/octet-stream\r\n", "mock_file_content")
            } else if req.contains("method=file_upload") {
                ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n", "uploaded")
            } else {
                ("HTTP/1.1 404 Not Found", "Content-Type: text/plain\r\n", "Not Found")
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

    let client = HttpClient::new(&base_url, "mock_access_token");

    // 1. Connect
    let connect_resp = client.connect(&ConnectOptions::default()).await.unwrap();
    assert_eq!(connect_resp.company, "0");
    assert_eq!(connect_resp.company_desc, "Test Co");
    assert_eq!(connect_resp.ln_user, "testuser");
    assert_eq!(connect_resp.conid, "1");
    assert_eq!(connect_resp.version, 1);

    // 2. Share
    let share_resp = client.share(Some("0")).await.unwrap();
    assert_eq!(share_resp.conid, "2");

    // 3. Keepalive ping
    client.ping().await.unwrap();

    // 4. JcaBdeManager - Mode 0 (LIST) with 2-page pagination loop
    let bde_mgr = JcaBdeManager::new(&client, "1");
    let list_params = BdeParams {
        bde_name: "ItemManager".into(),
        method_name: "ListItems".into(),
        mode: Some(BdeExecutionMode::List),
        selection: Some(BdeSelection::from_fields(&["item", "dsca"])),
        filter: BdeFilter::parse("item == 'A'"),
        max_objects: Some(10),
        ..Default::default()
    };
    let list_result = bde_mgr.execute(&list_params).await.unwrap();
    assert!(list_result.contains("<Item id=\"1\"/>"));
    assert!(list_result.contains("<Item id=\"2\"/>"));
    assert_eq!(list_result, "<DataArea><Item id=\"1\"/><Item id=\"2\"/></DataArea>");

    // 5. JcaBdeManager - Mode 1 (SHOW) extracting first child of DataArea
    let show_params = BdeParams {
        bde_name: "ItemManager".into(),
        method_name: "GetItem".into(),
        mode: Some(BdeExecutionMode::Show),
        request_xml: Some("<Query id=\"100\"/>".into()),
        ..Default::default()
    };
    let show_result = bde_mgr.execute(&show_params).await.unwrap();
    assert_eq!(show_result, "<ItemDetail id=\"100\"><name>Widget</name></ItemDetail>");

    // 6. X-Infor-BDEException handling
    let fail_params = BdeParams {
        bde_name: "ItemManager".into(),
        method_name: "FailCall".into(),
        mode: Some(BdeExecutionMode::Bde),
        ..Default::default()
    };
    let err = bde_mgr.execute(&fail_params).await.unwrap_err();
    match err {
        ln_jca::JcaError::Bde(bde_err) => {
            assert_eq!(bde_err.exception_code, Some(101));
            assert!(bde_err.message.contains("Invalid component ID"));
        }
        other => panic!("Expected JcaError::Bde, got {:?}", other),
    }

    // 7. File Download & Upload
    let downloaded = client.file_download("sample.txt", Some("text")).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&downloaded), "mock_file_content");

    client.file_upload("sample.txt", Some("text"), b"new_data").await.unwrap();

    // 8. Protocol Hard-Block pre-check against EndActivity
    let blocked_params = BdeParams {
        bde_name: "ActivityManager".into(),
        method_name: "EndActivity".into(),
        mode: Some(BdeExecutionMode::Bde),
        ..Default::default()
    };
    let blocked_err = bde_mgr.execute(&blocked_params).await.unwrap_err();
    match blocked_err {
        ln_jca::JcaError::Bde(bde_err) => {
            assert!(bde_err.message.contains("[PROHIBITED_OPERATION]"));
        }
        other => panic!("Expected JcaError::Bde prohibited operation, got {:?}", other),
    }
}

#[tokio::test]
async fn test_conid_multiplexing_logical_to_numeric() {
    use std::sync::Arc;
    use tokio::sync::Mutex;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen_bg = seen.clone();

    tokio::spawn(async move {
        let mut share_counter = 1u32;
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("").to_string();
            seen_bg.lock().await.push(req_line.clone());

            let (status_line, headers, body) = if req_line.contains("method=connect") {
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=s0; Path=/\r\nContent-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string())
            } else if req_line.contains("method=share") {
                let cid = share_counter;
                share_counter += 1;
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", format!("<ConnectResponse><SessionID>s</SessionID><conid>{cid}</conid></ConnectResponse>"))
            } else if req_line.contains("method=disconnect") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DisconnectResponse/>".to_string())
            } else if req_line.contains("method=bdecall") {
                let conid = req_line
                    .split("conid=")
                    .nth(1)
                    .map(|r| r.split(['&', ' ']).next().unwrap_or(""))
                    .unwrap_or("");
                if conid.is_empty() || !conid.chars().all(|c| c.is_ascii_digit()) {
                    ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>".to_string())
                } else {
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<ShowResponse><DataArea><Ok/></DataArea></ShowResponse>".to_string())
                }
            } else {
                ("HTTP/1.1 404 Not Found", "Content-Type: text/plain\r\n", "Not Found".to_string())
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

    let client = HttpClient::new(&base_url, "mock_token");

    // 1. ProjectServer -> auto connects to conid=0
    let mgr_ps = JcaBdeManager::new(&client, "ProjectServer");
    let show = BdeParams {
        bde_name: "SoftwareProject_V2".into(),
        method_name: "Show".into(),
        mode: Some(BdeExecutionMode::Show),
        ..Default::default()
    };
    let res0 = mgr_ps.execute(&show).await.unwrap();
    assert!(res0.contains("<Ok/>"));

    // 2. Repository CP -> auto shares to conid=1
    let mgr_dev = JcaBdeManager::new(&client, "EXTce01108_dev");
    let res1 = mgr_dev.execute(&show).await.unwrap();
    assert!(res1.contains("<Ok/>"));

    // 3. Cached reuse: calling EXTce01108_dev again reuses conid=1 without extra share
    let res1b = mgr_dev.execute(&show).await.unwrap();
    assert!(res1b.contains("<Ok/>"));

    // 4. Direct resolve check
    assert_eq!(client.resolve_conid("ProjectServer").await.unwrap(), "0");
    assert_eq!(client.resolve_conid("EXTce01108_dev").await.unwrap(), "1");
    assert_eq!(client.resolve_conid("").await.unwrap(), "0");
    assert_eq!(client.resolve_conid("42").await.unwrap(), "42");

    // 5. Cleanup disconnects
    client.disconnect_all().await.unwrap();

    let log = seen.lock().await;
    let connect_count = log.iter().filter(|l| l.contains("method=connect")).count();
    let share_count = log.iter().filter(|l| l.contains("method=share")).count();
    let disconnect_count = log.iter().filter(|l| l.contains("method=disconnect")).count();
    assert_eq!(connect_count, 1);
    assert_eq!(share_count, 1);
    assert!(disconnect_count >= 2);
}

#[tokio::test]
async fn test_http_client_via_daemon_transport_and_fallback() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use ln_jca::client::{DaemonBdeRequest, DaemonTransport, TransportFuture, TransportMode};
    use ln_jca::error::JcaError;

    struct MockDaemonTransport {
        calls: AtomicUsize,
        fail_io: bool,
    }

    impl DaemonTransport for MockDaemonTransport {
        fn execute_bde<'a>(&'a self, req: DaemonBdeRequest) -> TransportFuture<'a, Result<String, JcaError>> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                if self.fail_io {
                    return Err(JcaError::Io(std::io::Error::new(
                        std::io::ErrorKind::ConnectionRefused,
                        "daemon unavailable",
                    )));
                }
                assert_eq!(req.bde_params.bde_name, "Application");
                assert_eq!(req.bde_params.method_name, "List");
                assert_eq!(req.connection_point, "ProjectServer");
                Ok("<DataArea><Application><name>DAEMON_APP</name></Application></DataArea>".to_string())
            })
        }
    }

    // Direct HTTP mock server for fallback verification
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let direct_hits = Arc::new(AtomicUsize::new(0));
    let direct_hits_bg = direct_hits.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");
            direct_hits_bg.fetch_add(1, Ordering::SeqCst);

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>7</conid><version>1</version></ConnectResponse>"
            } else if req_line.contains("method=bdecall") {
                "<ApplicationListResponse><DataArea><Application><name>DIRECT_APP</name></Application></DataArea></ApplicationListResponse>"
            } else {
                "<DisconnectResponse/>"
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    // 1. ViaDaemon routes BDE without touching HTTP and skips disconnect_all
    let client = HttpClient::new(&base_url, "tok-1");
    assert_eq!(client.transport_mode(), TransportMode::Direct);
    let ok_transport = Arc::new(MockDaemonTransport {
        calls: AtomicUsize::new(0),
        fail_io: false,
    });
    client.set_daemon_transport(ok_transport.clone());
    assert_eq!(client.transport_mode(), TransportMode::ViaDaemon);

    let mgr = JcaBdeManager::new(&client, "ProjectServer");
    let params = BdeParams {
        bde_name: "Application".into(),
        method_name: "List".into(),
        mode: Some(BdeExecutionMode::List),
        ..Default::default()
    };
    let out = mgr.execute(&params).await.unwrap();
    assert!(out.contains("DAEMON_APP"));
    assert_eq!(ok_transport.calls.load(Ordering::SeqCst), 1);
    assert_eq!(direct_hits.load(Ordering::SeqCst), 0);

    // disconnect_all in ViaDaemon mode must NOT disconnect the daemon's shared session
    client.disconnect_all().await.unwrap();
    assert_eq!(direct_hits.load(Ordering::SeqCst), 0);

    // 2. When daemon transport fails with IO error, client falls back cleanly to Direct mode
    let dead_transport = Arc::new(MockDaemonTransport {
        calls: AtomicUsize::new(0),
        fail_io: true,
    });
    client.set_daemon_transport(dead_transport.clone());
    let fallback_out = mgr.execute(&params).await.unwrap();
    assert!(fallback_out.contains("DIRECT_APP"));
    assert_eq!(client.transport_mode(), TransportMode::Direct);
    assert!(direct_hits.load(Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn test_bde_manager_auto_reconnect_on_expired_session() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let connect_calls = Arc::new(AtomicUsize::new(0));
    let bde_calls = Arc::new(AtomicUsize::new(0));
    let connect_bg = connect_calls.clone();
    let bde_bg = bde_calls.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let (status, body) = if req_line.contains("method=connect") {
                let c = connect_bg.fetch_add(1, Ordering::SeqCst) + 1;
                (
                    "HTTP/1.1 200 OK",
                    format!("<ConnectResponse><SessionID>s{c}</SessionID><conid>{c}</conid><version>1</version></ConnectResponse>"),
                )
            } else if req_line.contains("method=bdecall") {
                let b = bde_bg.fetch_add(1, Ordering::SeqCst) + 1;
                if b == 2 {
                    // Simulate expired session on the 2nd BDE call (conid=1)
                    (
                        "HTTP/1.1 500 Internal Server Error",
                        "<error><message>Session expired for conid 1</message></error>".to_string(),
                    )
                } else {
                    (
                        "HTTP/1.1 200 OK",
                        format!("<ShowResponse><DataArea><Ok call=\"{b}\"/></DataArea></ShowResponse>"),
                    )
                }
            } else {
                ("HTTP/1.1 200 OK", "<Ok/>".to_string())
            };

            let resp = format!(
                "{}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status,
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let client = HttpClient::new(&base_url, "tok");
    let mgr = JcaBdeManager::new(&client, "ProjectServer");
    let show = BdeParams {
        bde_name: "SoftwareProject_V2".into(),
        method_name: "Show".into(),
        mode: Some(BdeExecutionMode::Show),
        ..Default::default()
    };

    // Call 1 succeeds with initial connect (conid=1)
    let r1 = mgr.execute(&show).await.unwrap();
    assert!(r1.contains("call=\"1\""));
    assert_eq!(connect_calls.load(Ordering::SeqCst), 1);

    // Call 2 hits expired session on server, auto-reconnects (conid=2), and succeeds on retry
    let r2 = mgr.execute(&show).await.unwrap();
    assert!(r2.contains("call=\"3\""));
    assert_eq!(connect_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn test_http_client_reactive_401_refresh_and_retry_once_on_connect_share_bde_call() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use ln_jca::client::TokenRefreshCallback;
    use ln_jca::error::JcaError;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let accepted_token = Arc::new(Mutex::new("fresh_1".to_string()));
    let accepted_bg = accepted_token.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let acc = accepted_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("");
                let auth_hdr = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("");
                let expected = format!("Bearer {}", *acc.lock().unwrap());

                let (status, headers, body) = if !auth_hdr.contains(&expected) {
                    (
                        "HTTP/1.1 401 Unauthorized",
                        "Content-Type: text/plain\r\n",
                        "Token expired or invalid",
                    )
                } else if req_line.contains("method=connect") {
                    (
                        "HTTP/1.1 200 OK",
                        "Set-Cookie: JSESSIONID=s_401; Path=/\r\nContent-Type: application/xml\r\n",
                        "<ConnectResponse><company>0</company><conid>10</conid><version>1</version></ConnectResponse>",
                    )
                } else if req_line.contains("method=share") {
                    (
                        "HTTP/1.1 200 OK",
                        "Content-Type: application/xml\r\n",
                        "<ConnectResponse><company>0</company><conid>11</conid><version>1</version></ConnectResponse>",
                    )
                } else if req_line.contains("method=bdecall") {
                    (
                        "HTTP/1.1 200 OK",
                        "Content-Type: application/xml\r\n",
                        "<ShowResponse><DataArea><Ok/></DataArea></ShowResponse>",
                    )
                } else {
                    ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n", "ok")
                };

                let resp = format!(
                    "{status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let refresh_count = Arc::new(AtomicUsize::new(0));
    let rc_bg = refresh_count.clone();
    let tokens = Arc::new(Mutex::new(vec!["fresh_3".to_string(), "fresh_2".to_string(), "fresh_1".to_string()]));
    let toks_bg = tokens.clone();

    let cb: TokenRefreshCallback = Arc::new(move |_failed_tok| {
        let rc = rc_bg.clone();
        let t = toks_bg.clone();
        Box::pin(async move {
            rc.fetch_add(1, Ordering::SeqCst);
            let next = t.lock().unwrap().pop().unwrap_or_else(|| "never_valid".to_string());
            Ok(next)
        })
    });

    let client = HttpClient::new(&base_url, "stale_0");
    client.set_token_refresh_callback(cb);

    // 1. connect gets 401 with stale_0 -> refreshes to fresh_1 -> retries once -> succeeds
    let conn = client.connect(&ConnectOptions::default()).await.unwrap();
    assert_eq!(conn.conid, "10");
    assert_eq!(client.get_access_token(), "fresh_1");
    assert_eq!(refresh_count.load(Ordering::SeqCst), 1);

    // 2. share gets 401 when server rotates expected token to fresh_2 -> refreshes -> retries once -> succeeds
    *accepted_token.lock().unwrap() = "fresh_2".to_string();
    let sh = client.share(Some("0")).await.unwrap();
    assert_eq!(sh.conid, "11");
    assert_eq!(client.get_access_token(), "fresh_2");
    assert_eq!(refresh_count.load(Ordering::SeqCst), 2);

    // 3. bde_call gets 401 when server rotates expected token to fresh_3 -> refreshes -> retries once -> succeeds
    *accepted_token.lock().unwrap() = "fresh_3".to_string();
    let bde_res = client
        .bde_call("DR_Table", "Get", "11", "<GetRequest/>")
        .await
        .unwrap();
    assert!(bde_res.contains("<Ok/>"));
    assert_eq!(client.get_access_token(), "fresh_3");
    assert_eq!(refresh_count.load(Ordering::SeqCst), 3);

    // 4. Infinite-loop prevention: if refreshed token ALSO gets 401, retry only once and return JcaError::Auth
    *accepted_token.lock().unwrap() = "server_only_secret".to_string();
    let err = client
        .bde_call("DR_Table", "Get", "11", "<GetRequest/>")
        .await
        .expect_err("Repeated 401 after single retry must return JcaError::Auth");
    assert!(matches!(err, JcaError::Auth(_)), "Expected JcaError::Auth, got: {err:?}");
    assert_eq!(refresh_count.load(Ordering::SeqCst), 4, "Must refresh only once per failing call");
}

#[test]
fn test_build_request_envelope_for_dr_create_matches_jca_bde_request() {
    let client = HttpClient::new("http://127.0.0.1:0", "tok");
    let mgr = JcaBdeManager::new(&client, "EXT_dev");
    let ctrl = mgr.build_control_area(
        "DR_Create",
        None,
        None,
        Some("<ActivityID><activityName>a1</activityName></ActivityID>"),
        None,
        None,
        None,
        &std::collections::HashMap::new(),
    );
    let env = mgr.build_request_envelope("DR_Create", &ctrl, Some("<DR_Label><name>txcmg.smk9</name></DR_Label>"));
    assert!(env.starts_with("<DR_CreateRequest><ControlArea>"));
    assert!(env.contains("<ActivityID><activityName>a1</activityName></ActivityID>"));
    assert!(env.contains("<DataArea><DR_Label><name>txcmg.smk9</name></DR_Label></DataArea></DR_CreateRequest>"));
}
