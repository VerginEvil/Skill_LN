use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use ln_eclipse_compat::{try_acquire_file_lock, AdminFile, PropertyBucket};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
struct CliDaemonMockState {
    connect_calls: usize,
    share_calls: usize,
    disconnect_calls: usize,
    bde_calls: Vec<String>,
}

async fn start_cli_daemon_mock_jca() -> (String, Arc<Mutex<CliDaemonMockState>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(Mutex::new(CliDaemonMockState::default()));
    let st_bg = state.clone();
    let next_conid = Arc::new(AtomicUsize::new(1));

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let st = st_bg.clone();
            let cid_gen = next_conid.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 32768];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("").to_string();

                let (status, headers, body) = if req_line.contains("method=connect") {
                    st.lock().unwrap().connect_calls += 1;
                    let cid = cid_gen.fetch_add(1, Ordering::SeqCst);
                    (
                        "HTTP/1.1 200 OK",
                        "Set-Cookie: JSESSIONID=cli_daemon_s; Path=/\r\nContent-Type: application/xml\r\n",
                        format!("<ConnectResponse><SessionID>s</SessionID><conid>{cid}</conid><version>1</version></ConnectResponse>"),
                    )
                } else if req_line.contains("method=share") {
                    st.lock().unwrap().share_calls += 1;
                    let cid = cid_gen.fetch_add(1, Ordering::SeqCst);
                    (
                        "HTTP/1.1 200 OK",
                        "Content-Type: application/xml\r\n",
                        format!("<ConnectResponse><SessionID>s</SessionID><conid>{cid}</conid><version>1</version></ConnectResponse>"),
                    )
                } else if req_line.contains("method=ping") {
                    ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n", "pong".to_string())
                } else if req_line.contains("method=disconnect") {
                    st.lock().unwrap().disconnect_calls += 1;
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DisconnectResponse/>".to_string())
                } else if req_line.contains("method=bdecall") {
                    let bde = req_line
                        .split("bdename=")
                        .nth(1)
                        .and_then(|s| s.split(['&', ' ']).next())
                        .unwrap_or("");
                    let meth = req_line
                        .split("bdemethod=")
                        .nth(1)
                        .and_then(|s| s.split(['&', ' ']).next())
                        .unwrap_or("");
                    st.lock().unwrap().bde_calls.push(format!("{bde}.{meth}"));
                    let xml = match (bde, meth) {
                        ("Application", "List") => "<ApplicationListResponse><DataArea><Application><name>PM</name><description>PM App</description><release>10.8</release></Application></DataArea></ApplicationListResponse>".to_string(),
                        ("SoftwareProject_V2", "Show") => "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>PROJ_1</projectName><projectDescription>Demo</projectDescription><projectVersionID>B61O_a_ext</projectVersionID><developmentEnvironment>DEV</developmentEnvironment><developmentRepositoryAddress>PROJ_1_dev</developmentRepositoryAddress><runtimeRepositoryAddress>PROJ_1_rt</runtimeRepositoryAddress><integrationWithPMC>false</integrationWithPMC><Package>tx</Package><Task><taskName>task_01</taskName><labelUUID>uuid-lbl-1</labelUUID><taskUUID>uuid-tsk-1</taskUUID><taskVersionID>1</taskVersionID><taskDescription>T1</taskDescription><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo><taskStatus>opened</taskStatus><taskSeverity>medium</taskSeverity><functionalChange>no</functionalChange></Task></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string(),
                        ("FglStudio", "GetRevisions") => "<FglStudioResponse><DataArea><revisions><revision number=\"1\" versionID=\"B61O_a_ext\" date=\"2026-01-01\" time=\"00:00:00\" author=\"u\" comment=\"init\" task=\"task_01\"/></revisions></DataArea></FglStudioResponse>".to_string(),
                        _ => format!("<{bde}Response><DataArea><Ok/></DataArea></{bde}Response>"),
                    };
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", xml)
                } else {
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<Ok/>".to_string())
                };

                let resp = format!(
                    "{status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    (format!("http://{addr}/TENANT/LN/webservice"), state)
}

fn setup_test_workspace() -> tempfile::TempDir {
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let settings_dir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=MOCK_ENV\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://unused.invalid/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    let act = ws.join("task_01 [PROJ_1]");
    std::fs::create_dir_all(act.join("tc/table/ibd")).unwrap();
    std::fs::write(
        act.join(".project"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<projectDescription>\n\t<name>task_01 [PROJ_1]</name>\n</projectDescription>\n",
    )
    .unwrap();
    let mut admin = AdminFile::new();
    admin.after_get("tc/table/ibd/tcibd001.tbl");
    admin.save_to_path(&act.join(".admin")).unwrap();

    let mut bucket = PropertyBucket::new();
    bucket.set_property("ProjectName", "PROJ_1", "", "");
    bucket.set_property("TaskName", "task_01", "", "");
    bucket.set_property("Label", "uuid-lbl-1", "", "");
    bucket.set_property("ApplicationRelease", "B61O_a_ext", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", "PROJ_1_dev", "", "");
    bucket.save_to_path(&act.join(".settings/properties.index")).unwrap();

    tmp
}

#[test]
fn test_cli_daemon_start_status_token_stop_and_single_leader() {
    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let ws = setup_test_workspace();
    let ws_s = ws.path().to_str().unwrap();

    // 1. Start daemon in background
    let start_out = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--start"])
        .output()
        .expect("Failed to run daemon --start");
    assert!(
        start_out.status.success(),
        "daemon --start failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&start_out.stdout),
        String::from_utf8_lossy(&start_out.stderr)
    );

    // 2. Status reports running
    let status_out = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--status"])
        .output()
        .expect("Failed to run daemon --status");
    assert!(status_out.status.success());
    let status_txt = String::from_utf8_lossy(&status_out.stdout);
    assert!(status_txt.contains("Running:   true"), "Expected Running: true, got: {status_txt}");

    // 3. Single-leader lock: second foreground start must fail
    let fg_dup = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--start", "--foreground"])
        .output()
        .expect("Failed to run duplicate daemon --start --foreground");
    assert!(
        !fg_dup.status.success(),
        "Second daemon on same workspace must fail single-leader lock"
    );

    // 4. Token hot-swap via CLI
    let tok_out = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--token", "hot-tok-123"])
        .output()
        .expect("Failed to run daemon --token");
    assert!(tok_out.status.success());

    // 5. Stop daemon
    let stop_out = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--stop"])
        .output()
        .expect("Failed to run daemon --stop");
    assert!(stop_out.status.success());

    let after_stop = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--status"])
        .output()
        .expect("Failed to run daemon --status after stop");
    let after_txt = String::from_utf8_lossy(&after_stop.stdout);
    assert!(
        after_txt.contains("Inactive") || after_txt.contains("Running:   false"),
        "Expected inactive after stop, got: {after_txt}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cli_auto_daemon_reuses_session_and_respects_no_daemon_and_fallback() {
    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let (base_url, state) = start_cli_daemon_mock_jca().await;
    let ws = setup_test_workspace();
    let ws_s = ws.path().to_str().unwrap();

    // 1. Consecutive CLI remote commands auto-start workspace daemon and share ONE connect()
    for args in [
        vec!["--workspace", ws_s, "project"],
        vec!["--workspace", ws_s, "activity", "--project", "PROJ_1"],
        vec!["--workspace", ws_s, "revisions", "--type", "table", "--name", "tcibd001"],
    ] {
        let out = Command::new(bin)
            .args(&args)
            .env("LN_JCA_ENDPOINT", &base_url)
            .env("LN_ACCESS_TOKEN", "cli_tok_1")
            .env_remove("LN_NO_DAEMON")
            .output()
            .expect("Failed to invoke skill-ln CLI");
        assert!(
            out.status.success(),
            "CLI {:?} failed: stdout={}, stderr={}",
            args,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    {
        let s = state.lock().unwrap();
        assert_eq!(s.connect_calls, 1, "3 CLI calls via auto-daemon must share 1 connect(), got {}", s.connect_calls);
        assert_eq!(s.disconnect_calls, 0, "Daemon must keep JCA session alive across CLI exits");
        assert!(s.bde_calls.iter().any(|b| b == "Application.List"));
        assert!(s.bde_calls.iter().any(|b| b == "SoftwareProject_V2.Show"));
        assert!(s.bde_calls.iter().any(|b| b == "FglStudio.GetRevisions"));
    }

    // 2. --no-daemon bypasses daemon and runs Direct HTTP (connect + disconnect)
    let no_daemon_out = Command::new(bin)
        .args(["--workspace", ws_s, "--no-daemon", "project"])
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok_1")
        .env_remove("LN_NO_DAEMON")
        .output()
        .expect("Failed to invoke --no-daemon");
    assert!(no_daemon_out.status.success());

    {
        let s = state.lock().unwrap();
        assert_eq!(s.connect_calls, 2, "--no-daemon must open a direct connection");
        assert!(s.disconnect_calls >= 1, "--no-daemon must disconnect on exit");
    }

    // 3. LN_NO_DAEMON=1 bypasses daemon
    let env_opt_out = Command::new(bin)
        .args(["--workspace", ws_s, "project"])
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok_1")
        .env("LN_NO_DAEMON", "1")
        .output()
        .expect("Failed to invoke with LN_NO_DAEMON=1");
    assert!(env_opt_out.status.success());
    {
        let s = state.lock().unwrap();
        assert_eq!(s.connect_calls, 3, "LN_NO_DAEMON=1 must bypass daemon");
    }

    // 4. Stop the auto-started daemon cleanly
    let stop_out = Command::new(bin)
        .args(["--workspace", ws_s, "daemon", "--stop"])
        .output()
        .expect("Failed to stop auto-daemon");
    assert!(stop_out.status.success());
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;

    // 5. Fallback to Direct mode when daemon lock is held by a non-daemon stub (startup unavailable)
    let lock_file = ln_daemon::get_daemon_lock_file(Some(ws.path()));
    let _held_lock = try_acquire_file_lock(&lock_file).expect("Test must acquire daemon lock to simulate blocked startup");

    let fallback_out = Command::new(bin)
        .args(["--workspace", ws_s, "project"])
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok_1")
        .env_remove("LN_NO_DAEMON")
        .output()
        .expect("Failed to invoke CLI during daemon fallback");
    assert!(
        fallback_out.status.success(),
        "CLI must fall back cleanly to Direct mode when daemon is unavailable: stderr={}",
        String::from_utf8_lossy(&fallback_out.stderr)
    );
    let fb_stdout = String::from_utf8_lossy(&fallback_out.stdout);
    assert!(fb_stdout.contains("PM"), "Expected Application.List output in fallback mode, got: {fb_stdout}");
}
