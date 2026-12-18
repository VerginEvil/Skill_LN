use clap::Parser;
use skill_ln::cli::Cli;
use skill_ln::commands::execute_command;

#[tokio::test]
async fn test_cli_fn_search_and_doc_search() {
    let fn_cli = Cli::parse_from(["skill-ln", "fn-search", "dal.set.error", "--limit", "5", "--json"]);
    let res = execute_command(fn_cli.command).await;
    assert!(res.is_ok(), "fn-search must succeed");

    let doc_cli = Cli::parse_from(["skill-ln", "doc-search", "dal2", "--limit", "3", "--json"]);
    let res_doc = execute_command(doc_cli.command).await;
    assert!(res_doc.is_ok(), "doc-search must succeed");

    let doc_studio_cli = Cli::parse_from([
        "skill-ln", "doc-search", "connectivity", "--skill", "studio", "--dir", "studio_guide", "--limit", "3", "--json",
    ]);
    assert!(execute_command(doc_studio_cli.command).await.is_ok(), "doc-search --skill studio must succeed");

    let doc_all_cli = Cli::parse_from([
        "skill-ln", "doc-search", "SCM", "--skill", "all", "--limit", "5", "--json",
    ]);
    assert!(execute_command(doc_all_cli.command).await.is_ok(), "doc-search --skill all must succeed");

    let doc_dir_only = Cli::parse_from([
        "skill-ln", "doc-search", "breakpoints", "--dir", "studio_guide", "--limit", "3",
    ]);
    assert!(execute_command(doc_dir_only.command).await.is_ok(), "doc-search --dir studio_guide must infer studio scope");
}

#[tokio::test]
async fn test_cli_end_activity_gate_hard_blocked() {
    let end_cli = Cli::parse_from([
        "skill-ln", "end-activity",
        "--task", "task_01",
        "--project", "EXTce01107",
    ]);

    let err = execute_command(end_cli.command).await;
    assert!(err.is_err(), "end-activity must be hard-blocked");
    let err_msg = err.unwrap_err().to_string();
    assert!(
        err_msg.contains("PreCommitBoundaryError"),
        "Error message must contain PreCommitBoundaryError, got: {}",
        err_msg
    );
}

#[tokio::test]
async fn test_cli_checkout_component_extension_blocked() {
    let chk_cli = Cli::parse_from([
        "skill-ln", "checkout-component",
        "--type", "library",
        "--name", "txesssli2620m0",
        "--activity", "test_act",
    ]);

    let err = execute_command(chk_cli.command).await;
    assert!(err.is_err(), "checkout on tx* extension component must fail");
    let err_msg = err.unwrap_err().to_string();
    assert!(
        err_msg.contains("ReadOnlyComponentError"),
        "Error message must contain ReadOnlyComponentError, got: {}",
        err_msg
    );
}

#[tokio::test]
async fn test_cli_mcp_setup_output() {
    let setup_cli = Cli::parse_from(["skill-ln", "mcp-setup", "--client", "generic"]);
    let res = execute_command(setup_cli.command).await;
    assert!(res.is_ok());
}

#[test]
fn test_cli_child_process_no_stack_overflow() {
    let bin = env!("CARGO_BIN_EXE_skill-ln");

    let ver = std::process::Command::new(bin)
        .arg("--version")
        .output()
        .expect("Failed to spawn skill-ln --version");
    assert!(
        ver.status.success(),
        "skill-ln --version failed (status={:?}): stderr={}",
        ver.status,
        String::from_utf8_lossy(&ver.stderr)
    );

    let fn_search = std::process::Command::new(bin)
        .args(["fn-search", "db.insert", "--limit", "3", "--json"])
        .output()
        .expect("Failed to spawn skill-ln fn-search");
    assert!(
        fn_search.status.success(),
        "skill-ln fn-search failed (status={:?}): stderr={}",
        fn_search.status,
        String::from_utf8_lossy(&fn_search.stderr)
    );
}

#[tokio::test]
async fn test_cli_import_dd_txt_and_audit_dd_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let dd_dir = tmp.path().join("Table Definitions");
    std::fs::create_dir_all(&dd_dir).unwrap();
    std::fs::write(
        dd_dir.join("cisli220.txt"),
        "Table : ci sli 220 Headers\n1 sfcp Company tcncmp Integer 2 Yes Yes Not applicab\n",
    )
    .unwrap();
    let out_cache = tmp.path().join(".ln_dd_cache.json");

    let imp_cli = Cli::parse_from([
        "skill-ln",
        "import-dd-txt",
        dd_dir.to_str().unwrap(),
        "--out",
        out_cache.to_str().unwrap(),
    ]);
    let res = execute_command(imp_cli.command).await;
    assert!(res.is_ok(), "import-dd-txt must succeed: {:?}", res);
    assert!(out_cache.exists());

    let script = tmp.path().join("s.cln");
    std::fs::write(
        &script,
        "declaration:\n    table tcisli220\nfunction void f() {\n    cisli220.missing_xyz = 1\n}\n",
    )
    .unwrap();
    let aud_cli = Cli::parse_from([
        "skill-ln",
        "audit-4gl",
        script.to_str().unwrap(),
        "--mode",
        "general",
        "--dd-dir",
        dd_dir.to_str().unwrap(),
        "--json",
    ]);
    let aud_res = execute_command(aud_cli.command).await;
    assert!(aud_res.is_ok());
}

#[test]
fn test_login_workspace_path_resolves_to_env_name() {
    let tmp = tempfile::tempdir().unwrap();
    let ws_dir = tmp.path().join("MY_WS_FOLDER");
    let settings_dir = ws_dir
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.runtime")
        .join(".settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=CANONICAL_ENV\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://mock.example.com/T/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    let key = skill_ln::commands::resolve_login_token_key(Some(ws_dir.to_str().unwrap()), None);
    assert_eq!(key.unwrap(), "CANONICAL_ENV");
}

#[tokio::test]
async fn test_cli_inject_enforces_readonly_guardrail() {
    let tmp = tempfile::tempdir().unwrap();
    let script = tmp.path().join("u.4gl");
    let target = tmp.path().join("txinr1110m000.ses");
    std::fs::write(&script, "before.program:\n").unwrap();
    std::fs::write(&target, "<DR_Controller><DR_Module><Source><expression>old</expression></Source></DR_Module></DR_Controller>").unwrap();

    let mut perms = std::fs::metadata(&target).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&target, perms).unwrap();

    let cli = Cli::parse_from([
        "skill-ln",
        "inject",
        "--source",
        script.to_str().unwrap(),
        "--target",
        target.to_str().unwrap(),
    ]);
    let err = execute_command(cli.command).await.unwrap_err();
    assert!(err.to_string().contains("ReadOnlyComponentError"), "Got: {err}");

    let mut perms_rw = std::fs::metadata(&target).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms_rw.set_readonly(false);
    std::fs::set_permissions(&target, perms_rw).unwrap();
}

#[tokio::test]
async fn test_environments_and_login_status_parity_with_silent_refresh() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = std::thread::spawn(move || {
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let body = r#"{"access_token":"mock-refreshed-token","refresh_token":"mock-rt-2","expires_in":3600,"token_type":"Bearer"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });

    let tmp_home = tempfile::tempdir().unwrap();
    let ws_dir = tmp_home.path().join("CUSTOM_WS_FOLDER");
    let settings_dir = ws_dir
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.runtime")
        .join(".settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=MOCK_CANON_ENV\nCompany1=100\nConfigurationCount=2\nHostName1=https\\://mock.example.com/T/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    let ln_studio_dir = tmp_home.path().join(".ln_studio");
    let tok_dir = ln_studio_dir.join("tokens");
    std::fs::create_dir_all(&tok_dir).unwrap();

    let ionapi_json = serde_json::json!({
        "ti": "MOCK_CANON_ENV",
        "ci": "cid",
        "cs": "csec",
        "iu": format!("http://{}/", addr),
        "pu": format!("http://{}/", addr),
        "oa": format!("http://{}/as/authorization.oauth2", addr),
        "ot": format!("http://{}/as/token.oauth2", addr)
    });
    let ionapi_cfg = ln_auth::IonapiConfig::from_str(&ionapi_json.to_string()).unwrap();
    ln_auth::sync_cloudenv_prefs(
        &ln_studio_dir.join("com.infor.erpln.jca.connectivity.cloudenv.prefs"),
        "MOCK_CANON_ENV",
        &ionapi_cfg,
    )
    .unwrap();

    let expired_tok = serde_json::json!({
        "access_token": "old-expired",
        "refresh_token": "old-rt",
        "expires_at": 1000.0
    });
    std::fs::write(tok_dir.join("MOCK_CANON_ENV.json"), expired_tok.to_string()).unwrap();

    // Verify environments path, login --workspace <path>, and login --workspace <env_name> produce identical valid refreshed status
    let (env_key, env_ctx, env_rep) = skill_ln::commands::check_and_refresh_env_auth(
        Some(ws_dir.to_str().unwrap()),
        None,
        Some(tmp_home.path()),
    )
    .await
    .unwrap();
    assert_eq!(env_key, "MOCK_CANON_ENV");
    assert_eq!(env_ctx.unwrap().env_name, "MOCK_CANON_ENV");
    assert_eq!(env_rep.status, "valid");
    assert_eq!(env_rep.access_token.as_deref(), Some("mock-refreshed-token"));

    let (path_key, _, path_rep) = skill_ln::commands::check_and_refresh_env_auth(
        Some(ws_dir.to_str().unwrap()),
        None,
        Some(tmp_home.path()),
    )
    .await
    .unwrap();
    let (name_key, _, name_rep) = skill_ln::commands::check_and_refresh_env_auth(
        Some("MOCK_CANON_ENV"),
        None,
        Some(tmp_home.path()),
    )
    .await
    .unwrap();
    assert_eq!(path_key, "MOCK_CANON_ENV");
    assert_eq!(name_key, "MOCK_CANON_ENV");
    assert_eq!(path_rep.status, "valid");
    assert_eq!(name_rep.status, "valid");

    drop(srv);
}

#[tokio::test]
async fn test_global_workspace_and_new_verbs_parse_and_strict_audit() {
    use clap::Parser;
    use skill_ln::cli::{Cli, Commands};

    // Global --workspace accepted both before and after subcommand
    let c1 = Cli::parse_from(["skill-ln", "--workspace", "WS_A", "login", "--status"]);
    assert_eq!(c1.workspace.as_deref(), Some("WS_A"));
    let c2 = Cli::parse_from(["skill-ln", "login", "--workspace", "WS_A", "--status"]);
    assert_eq!(c2.workspace.as_deref(), Some("WS_A"));

    // New put-component (put), compile-component (compile), deploy-test --no-checkin parse cleanly
    let c_put = Cli::parse_from(["skill-ln", "put", "--type", "library", "--name", "txlib001", "--all-dirty"]);
    assert!(matches!(c_put.command, Commands::PutComponent { all_dirty: true, .. }));

    let c_comp = Cli::parse_from(["skill-ln", "compile", "--type", "library", "--name", "txlib001"]);
    assert!(matches!(c_comp.command, Commands::CompileComponent { .. }));

    let c_dt = Cli::parse_from([
        "skill-ln", "deploy-test", "--type", "library", "--name", "txlib001", "--activity", "act", "--no-checkin",
    ]);
    assert!(matches!(c_dt.command, Commands::DeployTest { no_checkin: true, .. }));

    // audit-4gl --strict fails on WARNING (CAV005) while passing when only INFO (DMN001) exists
    let tmp = tempfile::tempdir().unwrap();
    let warn_script = tmp.path().join("warn_cav005.cln");
    std::fs::write(
        &warn_script,
        "declaration:\n    extern domain tctran dlg.ttyp\nfunctions:\nfunction void helper(ref domain tctran o.val) {\n}\nfunction extern void run.me() {\n    helper(dlg.ttyp)\n}\n",
    )
    .unwrap();
    let cli_warn = Cli::parse_from([
        "skill-ln", "audit-4gl", warn_script.to_str().unwrap(), "--mode", "general", "--strict",
    ]);
    assert!(execute_command(cli_warn.command).await.is_err());

    let info_only_script = tmp.path().join("info_only.cln");
    std::fs::write(
        &info_only_script,
        "declaration:\n    domain tcdate my.utc\nfunctions:\nfunction extern long test.ok() {\n    my.utc = utc.num()\n    return(0)\n}\n",
    )
    .unwrap();
    let cli_info = Cli::parse_from([
        "skill-ln", "audit-4gl", info_only_script.to_str().unwrap(), "--mode", "general", "--strict",
    ]);
    assert!(execute_command(cli_info.command).await.is_ok());
}

#[tokio::test]
async fn test_cli_extension_hooks_extract_and_inject_drift_guard() {
    use clap::Parser;
    use skill_ln::cli::{Cli, Commands};
    use std::process::Command;

    let tmp = tempfile::tempdir().unwrap();
    let ext_file = tmp.path().join("whwmd530.cln");
    std::fs::write(
        &ext_file,
        r#"#context_on "declarations"
table twhwmd530
#include <bic_dal2>
#context_off

#context_on "after.save"
function extern long after.save.object(...)
{
    table.super()
    return(0)
}
#context_off
"#,
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let ok_out = Command::new(bin)
        .args(["extension-hooks", ext_file.to_str().unwrap(), "--hook", "after.save"])
        .output()
        .unwrap();
    assert!(ok_out.status.success(), "stderr: {}", String::from_utf8_lossy(&ok_out.stderr));
    let stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(stdout.contains("function extern long after.save.object(...)"), "stdout: {stdout}");
    assert!(stdout.contains("table.super()"), "stdout: {stdout}");
    assert!(!stdout.contains("#context_on"), "Must strip #context_on: {stdout}");
    assert!(!stdout.contains("#context_off"), "Must strip #context_off: {stdout}");
    assert!(!stdout.contains("=== Extension Hooks"), "Must not print list header: {stdout}");

    let bad_out = Command::new(bin)
        .args(["extension-hooks", ext_file.to_str().unwrap(), "--hook", "missing.hook"])
        .output()
        .unwrap();
    assert!(!bad_out.status.success());
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(stderr.contains("Available hooks:"), "Expected available hooks hint: {stderr}");

    // Multi-activity drift guard on `inject` + `--force` override
    let act1 = tmp.path().join("ACT_1 [PROJ]");
    let act2 = tmp.path().join("ACT_2 [PROJ]");
    std::fs::create_dir_all(act1.join("tx/session/wmd")).unwrap();
    std::fs::create_dir_all(act2.join("tx/session/wmd")).unwrap();

    let ses1 = act1.join("tx/session/wmd/txwmd5430m000.ses");
    let ses2 = act2.join("tx/session/wmd/txwmd5430m000.ses");
    std::fs::write(&ses1, "<DR_Controller><modificationDateTime>2026-12-10T10:00:00Z</modificationDateTime><DR_Module><Source><expression>old1</expression></Source></DR_Module></DR_Controller>").unwrap();
    std::fs::write(&ses2, "<DR_Controller><modificationDateTime>2026-12-11T10:00:00Z</modificationDateTime><DR_Module><Source><expression>old2</expression></Source></DR_Module></DR_Controller>").unwrap();

    let mut af1 = ln_eclipse_compat::AdminFile::new();
    af1.after_checkout("tx/session/wmd/txwmd5430m000.ses");
    af1.save_to_path(&act1.join(".admin")).unwrap();
    let mut af2 = ln_eclipse_compat::AdminFile::new();
    af2.after_checkout("tx/session/wmd/txwmd5430m000.ses");
    af2.save_to_path(&act2.join(".admin")).unwrap();

    let new_src = tmp.path().join("new_src.cln");
    std::fs::write(&new_src, "before.program:\n").unwrap();

    let cli_blocked = Cli::parse_from([
        "skill-ln", "inject", "--source", new_src.to_str().unwrap(), "--target", ses1.to_str().unwrap(),
    ]);
    let err = execute_command(cli_blocked.command).await.unwrap_err();
    assert!(err.to_string().contains("MULTI-ACTIVITY DRIFT"), "Expected drift block, got: {err}");

    let cli_force = Cli::parse_from([
        "skill-ln", "inject", "--source", new_src.to_str().unwrap(), "--target", ses1.to_str().unwrap(), "--force",
    ]);
    execute_command(cli_force.command).await.unwrap();
    assert!(std::fs::read_to_string(&ses1).unwrap().contains("before.program:"));

    // Verify --with-domains and save --force flags parse cleanly
    let c_sr = Cli::parse_from([
        "skill-ln", "sync-reference", "--type", "table", "--name", "whwmd530", "--with-domains",
    ]);
    assert!(matches!(c_sr.command, Commands::SyncReference { with_domains: true, .. }));
    let c_sv = Cli::parse_from([
        "skill-ln", "save", "--type", "session", "--name", "txwmd5430m000", "--force",
    ]);
    assert!(matches!(c_sv.command, Commands::SaveComponent { force: true, .. }));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cli_connect_persists_saak_sask_ru_and_verifies_live_connectivity() {
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::process::Command;

    let oauth_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let oauth_addr = oauth_listener.local_addr().unwrap();
    let oauth_url = format!("http://{oauth_addr}");
    let oauth_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let os_bg = oauth_seen.clone();

    tokio::spawn(async move {
        while let Ok((mut sock, _)) = oauth_listener.accept().await {
            let os = os_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                os.lock().unwrap().push(req);
                let body = r#"{"access_token":"sa_connect_tok","expires_in":3600,"token_type":"Bearer"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    let jca_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let jca_addr = jca_listener.local_addr().unwrap();
    let jca_base = format!("http://{jca_addr}");
    let jca_methods = Arc::new(Mutex::new(Vec::<String>::new()));
    let jm_bg = jca_methods.clone();

    tokio::spawn(async move {
        while let Ok((mut sock, _)) = jca_listener.accept().await {
            let jm = jm_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("");
                let (status, body) = if !auth.contains("Bearer sa_connect_tok") {
                    ("HTTP/1.1 401 Unauthorized", "Missing SA token")
                } else if req.contains("method=connect") {
                    jm.lock().unwrap().push("connect".into());
                    ("HTTP/1.1 200 OK", "<ConnectResponse><company>0</company><conid>42</conid><version>1</version></ConnectResponse>")
                } else if req.contains("method=ping") {
                    jm.lock().unwrap().push("ping".into());
                    ("HTTP/1.1 200 OK", "pong")
                } else if req.contains("method=bdecall") {
                    jm.lock().unwrap().push("bdecall".into());
                    ("HTTP/1.1 200 OK", "<ApplicationListResponse><DataArea><Application><name>PM</name><description>PM</description><release>10.8</release></Application></DataArea></ApplicationListResponse>")
                } else {
                    jm.lock().unwrap().push("disconnect".into());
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

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("ln_data");
    let ws = tmp.path().join("SA_WS");
    let sdir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&sdir).unwrap();
    std::fs::write(
        sdir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1=SA_ENV\nCompany1=0\nHostName1=https\\://stale.invalid/T/LN/webservice\n",
    )
    .unwrap();

    let ionapi_src = tmp.path().join("source_sa.ionapi");
    std::fs::write(
        &ionapi_src,
        format!(
            r#"{{
                "ti": "TENANT_SA",
                "cn": "SA App",
                "ci": "cid_sa",
                "cs": "csec_sa",
                "iu": "{jca_base}",
                "pu": "{oauth_url}",
                "ot": "/token",
                "sc": "Infor-LN,openid",
                "saak": "my_saak_val",
                "sask": "my_sask_val",
                "ru": "oob://localhost/custom_ru"
            }}"#
        ),
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let out = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_JCA_ENDPOINT")
        .env_remove("LN_ACCESS_TOKEN")
        .args([
            "--workspace",
            ws.to_str().unwrap(),
            "connect",
            "--ionapi",
            ionapi_src.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("run skill-ln connect");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "connect failed:\nstdout={stdout}\nstderr={stderr}");
    assert!(stdout.contains("Connected & verified JCA ping"), "Expected live ping verification: {stdout}");

    // Persisted local .ionapi retains saak, sask, ru
    let persisted = data_dir.join("SA_ENV.ionapi");
    assert!(persisted.is_file(), "Expected persisted local .ionapi at {:?}", persisted);
    let persisted_cfg = ln_auth::IonapiConfig::load_from_path(&persisted).unwrap();
    assert_eq!(persisted_cfg.saak.as_deref(), Some("my_saak_val"));
    assert_eq!(persisted_cfg.sask.as_deref(), Some("my_sask_val"));
    assert_eq!(persisted_cfg.redirect_uri, "oob://localhost/custom_ru");

    // Verify OAuth2 Basic Auth + space-delimited scope & JCA ping
    {
        let ore = oauth_seen.lock().unwrap();
        assert!(!ore.is_empty());
        assert!(ore[0].to_ascii_lowercase().contains("authorization: basic "));
        assert!(ore[0].contains("scope=Infor-LN+openid") || ore[0].contains("scope=Infor-LN%20openid"));
    }
    {
        let jm = jca_methods.lock().unwrap();
        assert!(jm.contains(&"connect".to_string()));
        assert!(jm.contains(&"ping".to_string()));
    }

    // Delete original source_sa.ionapi; subsequent command must still resolve persisted local .ionapi
    std::fs::remove_file(&ionapi_src).unwrap();
    let proj_out = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_JCA_ENDPOINT")
        .env_remove("LN_ACCESS_TOKEN")
        .args(["--workspace", ws.to_str().unwrap(), "--no-daemon", "project"])
        .output()
        .await
        .expect("run skill-ln project after connect");
    assert!(
        proj_out.status.success(),
        "project after connect failed: {}",
        String::from_utf8_lossy(&proj_out.stderr)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cli_login_direct_token_handoff_jwt_exp_stdin_env_and_daemon_hotswap() {
    use std::process::Stdio;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::process::Command;

    struct DaemonStopGuard {
        bin: String,
        data_dir: std::path::PathBuf,
        ws: std::path::PathBuf,
    }
    impl Drop for DaemonStopGuard {
        fn drop(&mut self) {
            let _ = std::process::Command::new(&self.bin)
                .env("LN_STUDIO_DATA_DIR", &self.data_dir)
                .args(["--workspace", self.ws.to_str().unwrap(), "daemon", "--stop"])
                .output();
        }
    }

    // Header + Payload {"sub":"dev","exp":4102444800} + sig
    let jwt_1 = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZXYiLCJleHAiOjQxMDI0NDQ4MDB9.sig1";
    let jwt_2 = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZXYiLCJleHAiOjQxMDI0NDQ4MDB9.sig2";

    let jca_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let jca_addr = jca_listener.local_addr().unwrap();
    let jca_endpoint = format!("http://{jca_addr}/TENANT/LN/webservice");
    let bde_auths = Arc::new(Mutex::new(Vec::<String>::new()));
    let ba_bg = bde_auths.clone();

    tokio::spawn(async move {
        while let Ok((mut sock, _)) = jca_listener.accept().await {
            let ba = ba_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let body = if req.contains("method=connect") {
                    "<ConnectResponse><company>0</company><conid>1</conid><version>1</version></ConnectResponse>"
                } else if req.contains("method=bdecall") {
                    ba.lock().unwrap().push(auth);
                    "<ApplicationListResponse><DataArea><Application><name>PM</name><description>PM</description><release>10.8</release></Application></DataArea></ApplicationListResponse>"
                } else if req.contains("method=ping") {
                    "pong"
                } else {
                    "<DisconnectResponse/>"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("ln_data");
    let ws = tmp.path().join("HANDOFF_WS");
    let sdir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&sdir).unwrap();
    std::fs::write(
        sdir.join("com.infor.erpln.jca.connectivity.prefs"),
        format!(
            "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1=HANDOFF_ENV\nCompany1=0\nHostName1={}\n",
            jca_endpoint.replace(':', "\\:")
        ),
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let _daemon_guard = DaemonStopGuard {
        bin: bin.to_string(),
        data_dir: data_dir.clone(),
        ws: ws.clone(),
    };

    // 1. Seed initial token and start daemon via `project`
    let p0 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env("LN_ACCESS_TOKEN", "initial_tok")
        .args(["--workspace", ws.to_str().unwrap(), "project"])
        .output()
        .await
        .unwrap();
    assert!(p0.status.success(), "seed project failed: {}", String::from_utf8_lossy(&p0.stderr));

    // 2. Direct handoff via --access-token + --refresh-token -> decodes JWT exp, caches, hot-swaps daemon
    let l1 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_ACCESS_TOKEN")
        .args([
            "--workspace",
            ws.to_str().unwrap(),
            "login",
            "--access-token",
            jwt_1,
            "--refresh-token",
            "rt_handoff_1",
            "--json",
        ])
        .output()
        .await
        .unwrap();
    assert!(
        l1.status.success(),
        "login --access-token failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&l1.stdout),
        String::from_utf8_lossy(&l1.stderr)
    );
    let tok_mgr = ln_auth::OAuth2TokenManager::new(Some(data_dir.join("tokens")));
    let cached1 = tok_mgr.load_token("HANDOFF_ENV").expect("Token must be cached");
    assert_eq!(cached1.access_token, jwt_1);
    assert_eq!(cached1.refresh_token.as_deref(), Some("rt_handoff_1"));
    assert_eq!(cached1.expires_at, Some(4102444800.0));

    let p1 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_ACCESS_TOKEN")
        .args(["--workspace", ws.to_str().unwrap(), "project"])
        .output()
        .await
        .unwrap();
    assert!(p1.status.success());

    // 3. Direct handoff via --token-stdin + --expires-in
    let mut child = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_ACCESS_TOKEN")
        .args([
            "--workspace",
            ws.to_str().unwrap(),
            "login",
            "--token-stdin",
            "--expires-in",
            "1200",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("Bearer {jwt_2}\n").as_bytes())
        .await
        .unwrap();
    let l2 = child.wait_with_output().await.unwrap();
    assert!(
        l2.status.success(),
        "login --token-stdin failed: {}",
        String::from_utf8_lossy(&l2.stderr)
    );
    assert_eq!(tok_mgr.load_token("HANDOFF_ENV").unwrap().access_token, jwt_2);

    let p2 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env_remove("LN_ACCESS_TOKEN")
        .args(["--workspace", ws.to_str().unwrap(), "project"])
        .output()
        .await
        .unwrap();
    assert!(p2.status.success());

    // 4. Direct handoff via LN_ACCESS_TOKEN on `skill-ln login`
    let l3 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env("LN_ACCESS_TOKEN", jwt_1)
        .args(["--workspace", ws.to_str().unwrap(), "login"])
        .output()
        .await
        .unwrap();
    assert!(l3.status.success(), "login with LN_ACCESS_TOKEN failed: {}", String::from_utf8_lossy(&l3.stderr));
    assert_eq!(tok_mgr.load_token("HANDOFF_ENV").unwrap().access_token, jwt_1);

    let _ = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .args(["--workspace", ws.to_str().unwrap(), "daemon", "--stop"])
        .output()
        .await;

    let auths = bde_auths.lock().unwrap().clone();
    assert!(
        auths.iter().any(|a| a.contains(&format!("Bearer {jwt_1}"))),
        "Daemon must use hot-swapped jwt_1: {auths:?}"
    );
    assert!(
        auths.iter().any(|a| a.contains(&format!("Bearer {jwt_2}"))),
        "Daemon must use hot-swapped jwt_2: {auths:?}"
    );
}

#[test]
fn test_cli_login_env_vs_workspace_resolution() {
    use std::process::Command;

    let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZXYiLCJleHAiOjQxMDI0NDQ4MDB9.sig_env";
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("ln_data");
    let ws_alpha = tmp.path().join("WS_ALPHA");
    let sdir_a = ws_alpha.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&sdir_a).unwrap();
    std::fs::write(
        sdir_a.join("com.infor.erpln.jca.connectivity.prefs"),
        "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1=ENV_ALPHA\nCompany1=0\nHostName1=https\\://alpha.invalid/T/LN/webservice\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");

    // --env ENV_BETA while LN_WORKSPACE points to WS_ALPHA must NOT contaminate ENV_ALPHA
    let out1 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .env("LN_WORKSPACE", &ws_alpha)
        .args(["login", "--env", "ENV_BETA", "--access-token", jwt, "--json"])
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "login --env failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&out1.stdout),
        String::from_utf8_lossy(&out1.stderr)
    );
    assert!(data_dir.join("tokens").join("ENV_BETA.json").is_file());
    assert!(!data_dir.join("tokens").join("ENV_ALPHA.json").exists());

    // --workspace WS_ALPHA + --env CUSTOM_ENV uses CUSTOM_ENV as token key
    let out2 = Command::new(bin)
        .env("LN_STUDIO_DATA_DIR", &data_dir)
        .args([
            "--workspace",
            ws_alpha.to_str().unwrap(),
            "login",
            "--env",
            "CUSTOM_ENV",
            "--access-token",
            jwt,
        ])
        .output()
        .unwrap();
    assert!(out2.status.success(), "login --workspace --env failed: {}", String::from_utf8_lossy(&out2.stderr));
    assert!(data_dir.join("tokens").join("CUSTOM_ENV.json").is_file());
    assert!(!data_dir.join("tokens").join("ENV_ALPHA.json").exists());
}
