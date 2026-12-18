use ln_eclipse_compat::{AdminFile, PropertyBucket};
use ln_scm::context::{ActivityDotProject, WorkspaceContext};
use std::path::Path;
use tempfile::tempdir;

#[test]
fn test_workspace_context_discover_hermetic() {
    let tmp = tempdir().unwrap();
    let ws = tmp.path();

    let settings_dir = ws
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.runtime")
        .join(".settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=TEST_ENV\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://mock.example.com/TENANT/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    let act_dir = ws.join("task_01 [PROJ_A]");
    std::fs::create_dir_all(&act_dir).unwrap();
    std::fs::write(
        act_dir.join(".project"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<projectDescription>\n\t<name>task_01 [PROJ_A]</name>\n</projectDescription>\n",
    )
    .unwrap();

    let admin = AdminFile::new();
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let idx_path = ws
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.resources")
        .join(".projects")
        .join("task_01 [PROJ_A]")
        .join(".indexes")
        .join("properties.index");
    let mut bucket = PropertyBucket::new();
    bucket.set_property("ProjectName", "PROJ_A", "", "");
    bucket.set_property("TaskName", "task_01", "", "");
    bucket.set_property("Label", "uuid-lbl-001", "", "");
    bucket.set_property("ApplicationRelease", "10.8", "", "");
    bucket.set_property("DevelopmentEnvironment", "DEV", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", "PROJ_A_dev", "", "");
    bucket.set_property("RunTimeRepositoryAddress", "PROJ_A_rt", "", "");
    bucket.save_to_path(&idx_path).unwrap();

    let ctx = WorkspaceContext::discover(Some(ws), Some(&act_dir)).unwrap();
    assert_eq!(ctx.env_name, "TEST_ENV");
    assert_eq!(ctx.endpoint_url, "https://mock.example.com/TENANT/LN/webservice");
    assert_eq!(ctx.company, "0");

    let (resolved_dir, dot_proj) = ctx.resolve_activity(None).unwrap();
    assert_eq!(resolved_dir, act_dir);
    assert_eq!(dot_proj.project_name, "PROJ_A");
    assert_eq!(dot_proj.task_name, "task_01");
    assert_eq!(dot_proj.label, "uuid-lbl-001");
    assert_eq!(dot_proj.dev_repo_address, "PROJ_A_dev");
    assert_eq!(dot_proj.rt_repo_address, "PROJ_A_rt");
}

#[test]
fn test_workspace_context_real_scs_tst_workspace() {
    let real_ws = Path::new(r"C:\Users\nutdo\OneDrive\Documents\workspace_lnstudio\SCS_TST");
    let real_act = real_ws.join("dev_natt_v01108-1 [EXTce01108]");
    if !real_act.exists() {
        eprintln!("[SKIP] Real SCS_TST activity not found at {:?}", real_act);
        return;
    }

    let ctx = WorkspaceContext::discover(Some(real_ws), Some(&real_act)).unwrap();
    assert_eq!(ctx.env_name, "SCS_TST");
    assert!(
        ctx.endpoint_url.contains("SLNBGS786BCXMXWQ_TST/LN/webservice"),
        "Unexpected endpoint: {}",
        ctx.endpoint_url
    );
    assert_eq!(ctx.company, "0");

    let dot_proj = ActivityDotProject::from_activity_dir(&real_act).unwrap();
    assert_eq!(dot_proj.project_name, "EXTce01108");
    assert_eq!(dot_proj.task_name, "dev_natt_v01108-1");
    assert!(!dot_proj.label.is_empty(), "Expected non-empty label UUID from real activity");
    assert_eq!(dot_proj.dev_repo_address, "EXTce01108_dev");
    assert_eq!(dot_proj.rt_repo_address, "EXTce01108_rt");
}

#[test]
fn test_workspace_discover_fails_fast_when_ambiguous_and_loads_cloudenv_ionapi() {
    let tmp = tempdir().unwrap();
    let ws_root = tmp.path().join("ws_root");
    for name in ["WS_ONE", "WS_TWO"] {
        let sdir = ws_root.join(name).join(".metadata").join(".plugins").join("org.eclipse.core.runtime").join(".settings");
        std::fs::create_dir_all(&sdir).unwrap();
        std::fs::write(
            sdir.join("com.infor.erpln.jca.connectivity.prefs"),
            format!("ActivationType1=http_oauth2\nCloudEnvironment1={name}\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://gw.example.com/T/LN/webservice\nName1=ProjectServer\n"),
        ).unwrap();
    }

    // Ambiguous root with 2 workspaces and no override/CWD match must fail fast listing available workspaces
    let err = WorkspaceContext::discover_with_root(None, None, Some(&ws_root)).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("WS_ONE") && msg.contains("WS_TWO"), "Expected available workspaces in error: {msg}");

    // Infers workspace even from nested file/dir inside activity
    let act = ws_root.join("WS_TWO").join("act_01 [EXTdemo]");
    let nested = act.join("tx").join("session").join("inr");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(act.join(".project"), "<projectDescription><name>act_01 [EXTdemo]</name></projectDescription>").unwrap();
    let ctx = WorkspaceContext::discover_with_root(None, Some(&nested), Some(&ws_root)).unwrap();
    assert_eq!(ctx.env_name, "WS_TWO");
}

#[test]
fn test_load_ionapi_from_user_home_cloudenv_prefs() {
    let tmp = tempdir().unwrap();
    let ln_studio_dir = tmp.path().join(".ln_studio");
    std::fs::create_dir_all(&ln_studio_dir).unwrap();
    std::fs::write(
        ln_studio_dir.join("com.infor.erpln.jca.connectivity.cloudenv.prefs"),
        "EnvironmentsCount=1\nEnvironmentName0=MY_TENANT\nTenantID0=T1\nClientID0=CI\nClientSecret0=CS\nGatewayURL0=https\\://gw.example.com\nAuthorizationCodeURL0=https\\://sso.example.com/auth\nRequestTokenURL0=https\\://sso.example.com/token\nRevokeTokenURL0=https\\://sso.example.com/revoke\nAppScope0=Infor-LN\n",
    )
    .unwrap();

    let cfg = WorkspaceContext::load_ionapi_from_cloudenv_with_home("MY_TENANT", None, Some(tmp.path()))
        .expect("Must find cloudenv.prefs in ~/.ln_studio");
    assert_eq!(cfg.tenant_id, "T1");
    assert_eq!(cfg.client_id, "CI");
}

#[test]
fn test_load_ionapi_persists_and_reuses_studio_home_cache() {
    let home_tmp = tempdir().unwrap();
    let studio_tmp = tempdir().unwrap();
    let settings_dir = studio_tmp.path().join("configuration").join(".settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.cloudenv.prefs"),
        "EnvironmentsCount=1\nEnvironmentName0=CACHE_TEST_ENV\nTenantID0=T_CACHE\nClientID0=CI_CACHE\nClientSecret0=CS_CACHE\nGatewayURL0=https\\://gw.example.com\nAuthorizationCodeURL0=https\\://sso.example.com/auth\nRequestTokenURL0=https\\://sso.example.com/token\nRevokeTokenURL0=https\\://sso.example.com/revoke\nAppScope0=Infor-LN\n",
    )
    .unwrap();

    let cfg1 = WorkspaceContext::load_ionapi_from_cloudenv_with_home(
        "CACHE_TEST_ENV",
        Some(studio_tmp.path()),
        Some(home_tmp.path()),
    )
    .expect("First lookup with studio_override must succeed");
    assert_eq!(cfg1.tenant_id, "T_CACHE");

    let cache_file = home_tmp.path().join(".ln_studio").join("studio_home.txt");
    assert!(cache_file.is_file(), "Must cache discovered studio_home.txt");

    let cfg2 = WorkspaceContext::load_ionapi_from_cloudenv_with_home(
        "CACHE_TEST_ENV",
        None,
        Some(home_tmp.path()),
    )
    .expect("Subsequent lookup without studio_override must reuse studio_home.txt");
    assert_eq!(cfg2.client_id, "CI_CACHE");
}

#[test]
fn test_workspace_discover_explicit_missing_workspace_does_not_fallback() {
    let tmp = tempdir().unwrap();
    let ws_root = tmp.path().join("ws_root");
    let sdir = ws_root
        .join("EXISTING_WS")
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.runtime")
        .join(".settings");
    std::fs::create_dir_all(&sdir).unwrap();
    std::fs::write(
        sdir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=EXISTING_ENV\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://gw.example.com/T/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    // Even when a single valid workspace exists under ws_root, an explicit missing override must fail
    let missing = tmp.path().join("DOES_NOT_EXIST");
    let err = WorkspaceContext::discover_with_root(Some(&missing), None, Some(&ws_root))
        .expect_err("Explicit missing workspace must return WorkspaceNotFound instead of falling back");
    assert!(
        err.to_string().contains("Workspace could not be discovered"),
        "Unexpected error: {err}"
    );
}

#[tokio::test]
async fn test_build_authenticated_client_reactive_401_refresh_via_refresh_token_and_sa() {
    use ln_auth::{OAuth2TokenManager, TokenData};
    use ln_jca::bde_manager::{BdeExecutionMode, BdeParams, JcaBdeManager};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let oauth_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let oauth_addr = oauth_listener.local_addr().unwrap();
    let oauth_url = format!("http://127.0.0.1:{}", oauth_addr.port());

    let jca_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let jca_addr = jca_listener.local_addr().unwrap();
    let jca_url = format!("http://{jca_addr}/TENANT/LN/webservice");

    let oauth_grants = Arc::new(Mutex::new(Vec::<String>::new()));
    let og_bg = oauth_grants.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = oauth_listener.accept().await {
            let og = og_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let body = if req.contains("grant_type=refresh_token") {
                    og.lock().unwrap().push("refresh_token".into());
                    r#"{"access_token":"refreshed_tok_401","refresh_token":"rt_2","expires_in":3600,"token_type":"Bearer"}"#
                } else {
                    og.lock().unwrap().push("password".into());
                    r#"{"access_token":"sa_tok_401","expires_in":3600,"token_type":"Bearer"}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    let active_valid_token = Arc::new(Mutex::new("refreshed_tok_401".to_string()));
    let avt_bg = active_valid_token.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = jca_listener.accept().await {
            let avt = avt_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("");
                let expected = format!("Bearer {}", *avt.lock().unwrap());
                let (status, body) = if !auth.contains(&expected) {
                    ("HTTP/1.1 401 Unauthorized", "Invalid token")
                } else if req.contains("method=connect") {
                    ("HTTP/1.1 200 OK", "<ConnectResponse><company>0</company><conid>1</conid><version>1</version></ConnectResponse>")
                } else if req.contains("method=bdecall") {
                    ("HTTP/1.1 200 OK", "<ApplicationListResponse><DataArea><Ok/></DataArea></ApplicationListResponse>")
                } else {
                    ("HTTP/1.1 200 OK", "<DisconnectResponse/>")
                };
                let resp = format!(
                    "{status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    let tmp = tempdir().unwrap();
    let ws = tmp.path().join("WS_401");
    let tok_dir = tmp.path().join("tokens");
    let settings_dir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        format!(
            "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1=ENV_401\nCompany1=0\nHostName1={}\n",
            jca_url.replace(':', "\\:")
        ),
    )
    .unwrap();

    std::fs::write(
        ws.join("tenant.ionapi"),
        format!(
            r#"{{"ti":"T","ci":"c","cs":"s","iu":"{oauth_url}","pu":"{oauth_url}","ot":"/token","saak":"sa_k","sask":"sa_s"}}"#
        ),
    )
    .unwrap();

    // Seed a cached token that looks valid locally (not expired by clock) with refresh_token,
    // but server rejects it with 401 -> must refresh via refresh_token and retry once.
    let mgr = OAuth2TokenManager::new(Some(tok_dir.clone()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    mgr.save_token(
        "ENV_401",
        TokenData {
            access_token: "revoked_tok".into(),
            refresh_token: Some("rt_1".into()),
            token_type: "Bearer".into(),
            expires_in: Some(3600.0),
            expires_at: Some(now + 3600.0),
            updated_at: None,
            obtained_at: None,
            scope: None,
            tenant: None,
            gateway_url: None,
        },
    )
    .unwrap();

    let ctx = WorkspaceContext::discover(Some(&ws), None).unwrap();
    let client = ctx.build_authenticated_client_with_token_dir(Some(&tok_dir)).await.unwrap();
    let bde_mgr = JcaBdeManager::new(&client, "ProjectServer");
    let res = bde_mgr
        .execute(&BdeParams {
            bde_name: "Application".into(),
            method_name: "List".into(),
            mode: Some(BdeExecutionMode::List),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(res.contains("<Ok/>"));
    assert_eq!(client.get_access_token(), "refreshed_tok_401");
    assert_eq!(mgr.load_token("ENV_401").unwrap().access_token, "refreshed_tok_401");
    assert!(oauth_grants.lock().unwrap().contains(&"refresh_token".to_string()));
}
