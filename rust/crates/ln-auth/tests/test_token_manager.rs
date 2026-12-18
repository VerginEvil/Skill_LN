use std::time::{SystemTime, UNIX_EPOCH};
use ln_auth::ionapi::IonapiConfig;
use ln_auth::token_manager::{
    extract_auth_code_from_input, OAuth2TokenManager, TokenData, TokenStatus,
};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

#[test]
fn test_token_status_lifecycle() {
    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));
    let env_name = "TEST_ENV";

    // 1. Missing
    assert_eq!(mgr.check_token_status(env_name), TokenStatus::Missing);

    // 2. Valid token (> 300s left)
    let token_valid = TokenData {
        access_token: "mock_access_token".to_string(),
        refresh_token: Some("mock_refresh_token".to_string()),
        token_type: "Bearer".to_string(),
        expires_in: Some(3600.0),
        expires_at: Some(now() + 1000.0),
        updated_at: Some(now()),
        obtained_at: Some(now()),
        scope: Some("openid".to_string()),
        tenant: Some("TENANT_TEST".to_string()),
        gateway_url: Some("https://mock.gateway".to_string()),
    };
    mgr.save_token(env_name, token_valid).unwrap();

    match mgr.check_token_status(env_name) {
        TokenStatus::Valid { access_token, refresh_token, expires_in } => {
            assert_eq!(access_token, "mock_access_token");
            assert_eq!(refresh_token.as_deref(), Some("mock_refresh_token"));
            assert!(expires_in > 300.0);
        }
        other => panic!("Expected TokenStatus::Valid, got {:?}", other),
    }

    // 3. Needs Refresh (<= 300s left, but has refresh_token)
    let token_needs_refresh = TokenData {
        access_token: "expiring_token".to_string(),
        refresh_token: Some("valid_refresh_token".to_string()),
        token_type: "Bearer".to_string(),
        expires_in: Some(200.0),
        expires_at: Some(now() + 200.0),
        updated_at: Some(now()),
        obtained_at: Some(now()),
        scope: None,
        tenant: None,
        gateway_url: None,
    };
    mgr.save_token(env_name, token_needs_refresh).unwrap();

    match mgr.check_token_status(env_name) {
        TokenStatus::NeedsRefresh { refresh_token, expires_in } => {
            assert_eq!(refresh_token, "valid_refresh_token");
            assert!(expires_in <= 300.0);
        }
        other => panic!("Expected TokenStatus::NeedsRefresh, got {:?}", other),
    }

    // 4. Expired (expired with no refresh_token)
    let token_expired = TokenData {
        access_token: "dead_token".to_string(),
        refresh_token: None,
        token_type: "Bearer".to_string(),
        expires_in: Some(10.0),
        expires_at: Some(now() - 100.0),
        updated_at: Some(now() - 200.0),
        obtained_at: Some(now() - 200.0),
        scope: None,
        tenant: None,
        gateway_url: None,
    };
    mgr.save_token(env_name, token_expired).unwrap();

    match mgr.check_token_status(env_name) {
        TokenStatus::Expired { .. } => {}
        other => panic!("Expected TokenStatus::Expired, got {:?}", other),
    }
}

#[test]
fn test_extract_auth_code_from_input() {
    // 1. Raw code
    assert_eq!(extract_auth_code_from_input("xyz789").unwrap(), "xyz789");

    // 2. oob URI
    assert_eq!(
        extract_auth_code_from_input("oob://localhost/lnstudio?code=MY_AUTH_CODE&state=uuid-1234").unwrap(),
        "MY_AUTH_CODE"
    );

    // 3. HTTP localhost redirect URL
    assert_eq!(
        extract_auth_code_from_input("http://127.0.0.1:8080/callback?code=CODE_HTTP_123&state=abc").unwrap(),
        "CODE_HTTP_123"
    );

    // 4. Input with leading/trailing whitespaces and extra params
    assert_eq!(
        extract_auth_code_from_input("   oob://localhost/lnstudio?state=abc&code=TRIMMED_CODE   ").unwrap(),
        "TRIMMED_CODE"
    );

    // 5. Empty input fails
    assert!(extract_auth_code_from_input("   ").is_err());
}

#[tokio::test]
async fn test_mock_oauth2_refresh_and_sa_flow() {
    // Start a mock OAuth2 server on an ephemeral TCP port
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);

            let resp_body = if req.contains("grant_type=refresh_token") {
                r#"{"access_token":"refreshed_access_token_123","token_type":"Bearer","expires_in":3600,"refresh_token":"refreshed_refresh_token_456"}"#
            } else if req.contains("grant_type=password") {
                r#"{"access_token":"sa_access_token_789","token_type":"Bearer","expires_in":3600}"#
            } else if req.contains("grant_type=authorization_code") {
                r#"{"access_token":"exchanged_access_token","token_type":"Bearer","expires_in":1800,"refresh_token":"exchanged_refresh_token"}"#
            } else {
                r#"{"error":"invalid_request"}"#
            };

            let http_response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            let _ = socket.write_all(http_response.as_bytes()).await;
        }
    });

    let ionapi_json = format!(r#"{{
        "ti": "TEST_TENANT",
        "cn": "Test Client",
        "ci": "client_id_test",
        "cs": "client_secret_test",
        "iu": "{base_url}",
        "pu": "{base_url}",
        "oa": "/auth",
        "ot": "/token",
        "saak": "test_saak",
        "sask": "test_sask"
    }}"#);

    let config = IonapiConfig::from_str(&ionapi_json).unwrap();
    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));

    // Test refresh_access_token
    let ref_tok = mgr.refresh_access_token(&config, "mock_ref").await.unwrap();
    assert_eq!(ref_tok.access_token, "refreshed_access_token_123");
    assert_eq!(ref_tok.refresh_token.as_deref(), Some("refreshed_refresh_token_456"));

    // Test acquire_service_account_token
    let sa_tok = mgr.acquire_service_account_token(&config).await.unwrap();
    assert_eq!(sa_tok.access_token, "sa_access_token_789");

    // Test exchange_authorization_code
    let code_tok = mgr.exchange_authorization_code(&config, "test_code", None).await.unwrap();
    assert_eq!(code_tok.access_token, "exchanged_access_token");
    assert_eq!(code_tok.refresh_token.as_deref(), Some("exchanged_refresh_token"));
}

#[tokio::test]
async fn test_oob_pending_code_capture_and_get_valid_token() {
    use ln_auth::token_manager::parse_oob_uri;

    let (code, state) = parse_oob_uri("oob://localhost/lnstudio?code=OOB_CODE_99&state=st-uuid-1").unwrap();
    assert_eq!(code, "OOB_CODE_99");
    assert_eq!(state.as_deref(), Some("st-uuid-1"));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = socket.read(&mut buf).await;
            let resp_body = r#"{"access_token":"oob_access_tok","token_type":"Bearer","expires_in":3600,"refresh_token":"oob_ref_tok"}"#;
            let http_response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            let _ = socket.write_all(http_response.as_bytes()).await;
        }
    });

    let ionapi_json = format!(r#"{{
        "ti": "TEST_TENANT",
        "cn": "LNStudio",
        "dt": "11",
        "ci": "client_id_test",
        "cs": "client_secret_test",
        "iu": "{base_url}",
        "pu": "{base_url}",
        "oa": "/auth",
        "ot": "/token"
    }}"#);
    let config = IonapiConfig::from_str(&ionapi_json).unwrap();
    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));

    mgr.save_pending_auth_session("DEMO_ENV", "st-uuid-1", None).unwrap();
    mgr.write_captured_oob_code("OOB_CODE_99", Some("st-uuid-1")).unwrap();

    // State mismatch is rejected, state match is accepted
    assert!(mgr.read_pending_code_for_env("DEMO_ENV", Some("wrong-state"), 600.0).is_none());
    assert_eq!(
        mgr.read_pending_code_for_env("DEMO_ENV", Some("st-uuid-1"), 600.0).as_deref(),
        Some("OOB_CODE_99")
    );

    // get_valid_token automatically exchanges pending OOB code and cleans pending files
    let tok = mgr.get_valid_token("DEMO_ENV", Some(&config)).await.unwrap().unwrap();
    assert_eq!(tok.access_token, "oob_access_tok");
    assert!(mgr.load_token("DEMO_ENV").is_some());
    assert!(!dir.path().join(".pending_code_global.txt").exists());
}

#[tokio::test]
async fn test_token_requests_send_basic_auth_and_space_delimited_appscope() {
    use std::sync::{Arc, Mutex};

    let captured_reqs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_bg = captured_reqs.clone();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let cap = cap_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                cap.lock().unwrap().push(req.clone());

                let resp_body = r#"{"access_token":"tok_basic_ok","token_type":"Bearer","expires_in":3600,"refresh_token":"rt_ok"}"#;
                let http_response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_body.len(),
                    resp_body
                );
                let _ = socket.write_all(http_response.as_bytes()).await;
            });
        }
    });

    let ionapi_json = format!(r#"{{
        "ti": "T1",
        "cn": "Client",
        "ci": "my_client",
        "cs": "my_secret",
        "iu": "{base_url}",
        "pu": "{base_url}",
        "oa": "/auth",
        "ot": "/token",
        "sc": "Infor-LN,openid,profile",
        "saak": "sa_key",
        "sask": "sa_sec"
    }}"#);
    let config = IonapiConfig::from_str(&ionapi_json).unwrap();
    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));

    let auth_url = mgr.build_authorization_url(&config, None, Some("st1"));
    assert!(
        auth_url.contains("scope=Infor-LN+openid+profile") || auth_url.contains("scope=Infor-LN%20openid%20profile"),
        "Authorization URL must convert comma-separated AppScope to spaces, got: {auth_url}"
    );
    assert!(!auth_url.contains("Infor-LN%2C"), "Comma must not appear in scope: {auth_url}");

    mgr.acquire_service_account_token(&config).await.unwrap();
    mgr.refresh_access_token(&config, "rt_1").await.unwrap();
    mgr.exchange_authorization_code(&config, "code_1", None).await.unwrap();

    let reqs = captured_reqs.lock().unwrap().clone();
    assert_eq!(reqs.len(), 3);
    // base64("my_client:my_secret") == "bXlfY2xpZW50Om15X3NlY3JldA=="
    for (i, r) in reqs.iter().enumerate() {
        let lower = r.to_ascii_lowercase();
        assert!(
            lower.contains("authorization: basic bxlfy2xpzw50om15x3nly3jlda=="),
            "Request #{i} missing HTTP Basic Auth header: {r}"
        );
        assert!(
            r.contains("client_id=my_client") && r.contains("client_secret=my_secret"),
            "Request #{i} missing form client_id/client_secret alongside Basic Auth: {r}"
        );
    }
    assert!(
        reqs[0].contains("scope=Infor-LN+openid+profile") || reqs[0].contains("scope=Infor-LN%20openid%20profile"),
        "SA token request must send space-delimited scope, got: {}",
        reqs[0]
    );
}

#[test]
fn test_oauth_state_is_cryptographic_random_and_oob_isolated_by_state() {
    use ln_auth::token_manager::generate_oauth_state;

    let s1 = generate_oauth_state();
    let s2 = generate_oauth_state();
    assert_ne!(s1, s2, "Successive OAuth states must be distinct");
    assert!(s1.len() >= 32, "OAuth state must have >= 128 bits of hex entropy: {s1}");

    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));

    mgr.save_pending_auth_session("WS_A", &s1, None).unwrap();
    mgr.save_pending_auth_session("WS_B", &s2, None).unwrap();

    mgr.write_captured_oob_code("CODE_FOR_A", Some(&s1)).unwrap();

    assert_eq!(mgr.read_pending_code_for_env("WS_A", None, 600.0).as_deref(), Some("CODE_FOR_A"));
    assert_eq!(
        mgr.read_pending_code_for_env("WS_B", None, 600.0),
        None,
        "Workspace B must NOT receive Workspace A's OOB code"
    );

    // Unmatched state must fail and never overwrite WS_A or WS_B
    assert!(mgr.write_captured_oob_code("CODE_ROGUE", Some("unmatched_state")).is_err());
    assert_eq!(mgr.read_pending_code_for_env("WS_A", None, 600.0).as_deref(), Some("CODE_FOR_A"));
    assert_eq!(mgr.read_pending_code_for_env("WS_B", None, 600.0), None);
}

#[tokio::test]
async fn test_oauth2_errors_surfaced_not_swallowed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let (status, body) = if req.contains("grant_type=refresh_token") {
                (
                    "HTTP/1.1 400 Bad Request",
                    r#"{"error":"invalid_grant","error_description":"Refresh token expired"}"#,
                )
            } else {
                (
                    "HTTP/1.1 401 Unauthorized",
                    r#"{"error":"invalid_client","error_description":"Bad SA secret"}"#,
                )
            };
            let resp = format!(
                "{status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let cfg_no_sa = IonapiConfig::from_str(&format!(
        r#"{{"ti":"T","ci":"c","cs":"s","iu":"{base_url}","pu":"{base_url}","ot":"/token"}}"#
    ))
    .unwrap();
    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));

    // Save a NeedsRefresh token
    mgr.save_token(
        "ENV_REF",
        TokenData {
            access_token: "old".into(),
            refresh_token: Some("rt_dead".into()),
            token_type: "Bearer".into(),
            expires_in: Some(100.0),
            expires_at: Some(now() + 100.0),
            updated_at: None,
            obtained_at: None,
            scope: None,
            tenant: None,
            gateway_url: None,
        },
    )
    .unwrap();

    let err = mgr
        .get_valid_token("ENV_REF", Some(&cfg_no_sa))
        .await
        .expect_err("get_valid_token must surface OAuth2 refresh error instead of returning Ok(None)");
    let msg = err.to_string();
    assert!(msg.contains("invalid_grant"), "Expected invalid_grant in error: {msg}");
    assert!(msg.contains("Refresh token expired"), "Expected error_description in error: {msg}");

    let cfg_sa = IonapiConfig::from_str(&format!(
        r#"{{"ti":"T","ci":"c","cs":"s","iu":"{base_url}","pu":"{base_url}","ot":"/token","saak":"k","sask":"bad"}}"#
    ))
    .unwrap();
    let sa_err = mgr.get_valid_token("ENV_SA", Some(&cfg_sa)).await.unwrap_err().to_string();
    assert!(sa_err.contains("invalid_client"), "Expected invalid_client: {sa_err}");
    assert!(sa_err.contains("Bad SA secret"), "Expected error_description: {sa_err}");
}

#[test]
fn test_jwt_exp_decoding_and_direct_token_handoff() {
    use ln_auth::token_manager::{decode_jwt_exp, TokenData};

    // Header: {"alg":"HS256","typ":"JWT"} -> eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9
    // Payload: {"sub":"dev","exp":4102444800} (year 2100)
    let payload_b64 = "eyJzdWIiOiJkZXYiLCJleHAiOjQxMDI0NDQ4MDB9";
    let jwt = format!("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.{payload_b64}.sig");
    assert_eq!(decode_jwt_exp(&jwt), Some(4102444800.0));
    assert_eq!(decode_jwt_exp("opaque-token"), None);

    let dir = tempdir().unwrap();
    let mgr = OAuth2TokenManager::new(Some(dir.path().to_path_buf()));
    let tok = mgr
        .ingest_direct_token("ENV_JWT", &jwt, Some("rt_handoff"), None, None)
        .unwrap();
    assert_eq!(tok.expires_at, Some(4102444800.0));
    assert_eq!(tok.refresh_token.as_deref(), Some("rt_handoff"));
    assert!(matches!(mgr.check_token_status("ENV_JWT"), TokenStatus::Valid { .. }));

    // Expired JWT must be rejected unless explicit expires_in is supplied
    // Payload: {"sub":"dev","exp":1000000} -> eyJzdWIiOiJkZXYiLCJleHAiOjEwMDAwMDB9
    let expired_jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZXYiLCJleHAiOjEwMDAwMDB9.sig";
    assert!(mgr.ingest_direct_token("ENV_EXP", expired_jwt, None, None, None).is_err());

    // Opaque token without expires_in defaults to valid lifetime
    let opaque: TokenData = mgr
        .ingest_direct_token("ENV_OPAQUE", "Bearer my-opaque-tok", None, None, None)
        .unwrap();
    assert_eq!(opaque.access_token, "my-opaque-tok");
    assert!(matches!(mgr.check_token_status("ENV_OPAQUE"), TokenStatus::Valid { .. }));
}
