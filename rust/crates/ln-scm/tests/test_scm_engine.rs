use std::fs;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_eclipse_compat::AdminFile;
use ln_jca::client::HttpClient;
use ln_scm::scm_engine::*;

#[tokio::test]
async fn test_get_only_extension_blocking() {
    let td = tempdir().unwrap();
    let act_dir = td.path();
    let client = HttpClient::new("http://127.0.0.1:9999", "dummy_token");

    // 1. Prefix checks
    let err = assert_not_extension_for_scm("txesswhwmd4300m000", "session").unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    let err = assert_not_extension_for_scm("txestwhwmd400", "table").unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    let err = assert_not_extension_for_scm("whwmd400.eto", "extension").unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    let err = assert_not_extension_for_scm("whwmd400", "ess").unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    // 2. Direct SCM operation blocks
    let err = checkout_component(&client, "session", "txesswhwmd4300m000", act_dir, "PROJ", None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    let err = checkin_component(&client, "table", "txestwhwmd400", act_dir, "PROJ", "comment", None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));

    let err = put_component(&client, "session", "txesswhwmd4300m000", act_dir, "PROJ", None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("[GET_ONLY_EXTENSION]"));
}

#[tokio::test]
async fn test_end_activity_gate_hard_block() {
    let err = end_activity_gate("PROJ_1", "TASK1").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("[HARD-BLOCKED]"));
    assert!(msg.contains("ADR 0007"));
    assert!(msg.contains("TASK1"));
    assert!(msg.contains("PROJ_1"));
}

#[tokio::test]
async fn test_readonly_guardrail() {
    let td = tempdir().unwrap();
    let act_dir = td.path();
    let client = HttpClient::new("http://127.0.0.1:9999", "dummy_token");

    let comp_file = act_dir.join("tt").join("table").join("adv").join("ttadv999.tbl");
    fs::create_dir_all(comp_file.parent().unwrap()).unwrap();
    fs::write(&comp_file, "<DR_Table><name>ttadv999</name><expression>code</expression></DR_Table>").unwrap();

    set_file_readonly(&comp_file, true).unwrap();
    assert!(is_file_readonly(&comp_file));

    // Attempting put on read-only file fails
    let err = put_component(&client, "table", "ttadv999", act_dir, "PROJ", None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("[READ_ONLY_COMPONENT]"));

    // Clearing read-only allows it to pass the read-only guardrail
    set_file_readonly(&comp_file, false).unwrap();
    assert!(!is_file_readonly(&comp_file));
}

#[tokio::test]
async fn test_scm_lifecycle_mock_server() {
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

            let (status_line, headers, body) = if req_line.contains("method=connect") {
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=eng_s0; Path=/\r\nContent-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>")
            } else if req_line.contains("method=share") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>")
            } else if req_line.contains("method=bdecall") && !is_numeric_conid {
                ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>")
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=CheckOut") {
                assert!(req.contains("<name>ttadv999</name>"));
                assert!(req.contains("<type>table</type>"));
                assert!(req.contains("<optionalContent>yes</optionalContent>"));
                let body = "<DR_TableResponse><DataArea><DR_Table><name>ttadv999</name><versionID>B61O_a_ext.1</versionID><dateTime>2026-11-12T10:00:00Z</dateTime><expression>initial code</expression></DR_Table></DataArea></DR_TableResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=Put") {
                assert!(req.contains("<name>ttadv999</name>"));
                let body = "<DR_TableResponse><DataArea><DR_Table><name>ttadv999</name><versionID>B61O_a_ext.2</versionID><dateTime>2026-11-12T10:05:00Z</dateTime></DR_Table></DataArea></DR_TableResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=CheckIn") {
                assert!(req.contains("<documentation>Checked in by test</documentation>"));
                let body = "<DR_TableResponse><DataArea><DR_Table><name>ttadv999</name><versionID>B61O_a_ext.3</versionID><dateTime>2026-11-12T10:10:00Z</dateTime></DR_Table></DataArea></DR_TableResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=UndoCheckOut") {
                assert!(req.contains("<name>ttadv999</name>"));
                assert!(req.contains("<versionID>see Activity ID</versionID>"));
                let body = "<DR_TableResponse><DataArea><DR_Table><name>ttadv999</name><versionID>B61O_a_ext.1</versionID><dateTime>2026-11-12T10:15:00Z</dateTime></DR_Table></DataArea></DR_TableResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else {
                ("HTTP/1.1 404 Not Found", "Content-Type: text/plain\r\n", "Unknown")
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

    let client = HttpClient::new(&base_url, "test_token");
    let td = tempdir().unwrap();
    let act_dir = td.path();

    // 1. CheckOut component
    let checked_out = checkout_component(&client, "table", "ttadv999", act_dir, "PROJ_1", Some("B61O_a_ext"), None)
        .await
        .unwrap();

    assert!(checked_out.path.exists());
    assert!(!is_file_readonly(&checked_out.path));
    assert_eq!(checked_out.receipt.status, "SUCCESS");
    assert_eq!(checked_out.receipt.version_id, "B61O_a_ext.1");
    assert_eq!(checked_out.receipt.receipt_token.len(), 16);

    // Verify .admin status
    let admin_p = act_dir.join(".admin");
    let admin = AdminFile::load_from_path(&admin_p).unwrap();
    let rel_p = checked_out.path.strip_prefix(act_dir).unwrap().to_string_lossy().to_string();
    let comp = admin.get(&rel_p).expect("Admin component must exist");
    assert!(comp.is_checked_out);

    // 2. Put component
    let put_receipt = put_component(&client, "table", "ttadv999", act_dir, "PROJ_1", Some("B61O_a_ext"), None)
        .await
        .unwrap();
    assert_eq!(put_receipt.status, "SUCCESS");
    assert_eq!(put_receipt.version_id, "B61O_a_ext.2");

    // 3. CheckIn component
    let checkin_receipt = checkin_component(
        &client,
        "table",
        "ttadv999",
        act_dir,
        "PROJ_1",
        "Checked in by test",
        Some("B61O_a_ext"),
        None,
    )
    .await
    .unwrap();

    assert_eq!(checkin_receipt.status, "SUCCESS");
    assert_eq!(checkin_receipt.version_id, "B61O_a_ext.3");
    assert!(is_file_readonly(&checked_out.path));

    // Verify .admin after checkin
    let admin = AdminFile::load_from_path(&admin_p).unwrap();
    let comp = admin.get(&rel_p).unwrap();
    assert!(!comp.is_checked_out);
    assert!(comp.is_ever_checked_in);

    // 4. UndoCheckOut component (check out first, then uncheckout)
    set_file_readonly(&checked_out.path, false).unwrap();
    let _ = checkout_component(&client, "table", "ttadv999", act_dir, "PROJ_1", Some("B61O_a_ext"), None)
        .await
        .unwrap();

    let uncheckout_receipt = uncheckout_component(&client, "table", "ttadv999", act_dir, "PROJ_1", Some("B61O_a_ext"), None)
        .await
        .unwrap();
    assert_eq!(uncheckout_receipt.status, "SUCCESS");
    assert!(is_file_readonly(&checked_out.path));

    let admin = AdminFile::load_from_path(&admin_p).unwrap();
    let comp = admin.get(&rel_p).unwrap();
    assert!(!comp.is_checked_out);
}

#[test]
fn test_parse_scm_receipt_errors() {
    let err_xml = "<error><message>Component locked by user jsmith</message></error>";
    let err = parse_scm_receipt(err_xml, "ttadv999", "table", "CheckOut", "TASK1", "UUID", "B61O").unwrap_err();
    assert!(err.to_string().contains("[SCM_SERVER_ERROR]"));

    let conflict_xml = "<DR_TableResponse><error>Lock conflict occurred on database table</error></DR_TableResponse>";
    let err = parse_scm_receipt(conflict_xml, "ttadv999", "table", "CheckOut", "TASK1", "UUID", "B61O").unwrap_err();
    assert!(err.to_string().contains("[SCM_SERVER_ERROR]"));

    let empty = parse_scm_receipt("", "ttadv999", "table", "CheckOut", "TASK1", "UUID", "B61O").unwrap_err();
    assert!(empty.to_string().contains("empty response"));
}

#[test]
fn test_build_checkin_payload_injection() {
    let xml = "<DR_Table><name>ttadv999</name><expression>hello</expression></DR_Table>";
    let injected = build_checkin_payload(xml, "Fix bug #123 & verify <tag>").unwrap();
    assert!(injected.contains("<Version><documentation>Fix bug #123 &amp; verify &lt;tag&gt;</documentation></Version>"));
    assert!(injected.contains("<expression>hello</expression>"));
}

#[test]
fn test_activity_cloud_scm_detection_in_indexes_and_exact_case_checkout() {
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act = ws.join("dev_act [EXTdemo]");
    std::fs::create_dir_all(&act).unwrap();

    let idx = ws
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.resources")
        .join(".projects")
        .join("dev_act [EXTdemo]")
        .join(".indexes")
        .join("properties.index");

    let mut bucket = ln_eclipse_compat::PropertyBucket::new();
    bucket.set_property("ApplicationUsesSCM", "no", "", "");
    bucket.set_property("Label", "uuid-cloud-act-001", "", "");
    bucket.set_property("TaskName", "dev_act", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", "EXTdemo_dev", "", "");
    bucket.save_to_path(&idx).unwrap();

    let (enabled, reason) = is_project_scm_enabled(&act);
    assert!(enabled, "Expected Activity-based Cloud SCM enabled despite ApplicationUsesSCM=no, got: {reason}");

    // Genuine NON_SCM (no Label/TaskName/dev repo) in .indexes/properties.index must return false
    let mut bucket_non = ln_eclipse_compat::PropertyBucket::new();
    bucket_non.set_property("ApplicationUsesSCM", "no", "", "");
    bucket_non.save_to_path(&idx).unwrap();
    let (disabled, _) = is_project_scm_enabled(&act);
    assert!(!disabled, "Expected genuine ApplicationUsesSCM=no without Cloud SCM metadata to return false");

    let payload = build_checkout_payload("DR_Label", "txinr.addr", "label", "B61O_a_ext", "dev_act", Some("uuid-cloud-act-001"));
    assert!(payload.contains("<name>txinr.addr</name>"), "payload={payload}");
}

#[test]
fn test_sync_admin_preserves_flags_uses_after_create_and_skips_extensions() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();

    let ses_file = act.join("tx").join("session").join("inr").join("txinr1110m000.ses");
    let new_lbl = act.join("tx").join("label").join("txwh.clot.lbl");
    let ext_lib = act.join("tx").join("library").join("ess").join("txesswhwmd4300.lib");
    std::fs::create_dir_all(ses_file.parent().unwrap()).unwrap();
    std::fs::create_dir_all(new_lbl.parent().unwrap()).unwrap();
    std::fs::create_dir_all(ext_lib.parent().unwrap()).unwrap();
    std::fs::write(&ses_file, "<DR_Controller><name>txinr1110m000</name></DR_Controller>").unwrap();
    std::fs::write(&new_lbl, "<DR_Label><name>txwh.clot</name></DR_Label>").unwrap();
    std::fs::write(&ext_lib, "<DR_Module><name>txesswhwmd4300</name></DR_Module>").unwrap();

    // Pre-existing .admin entry for session with CheckedOut + Dirty + EverCheckedIn + activity folder m_path prefix, plus a missing file
    let admin_path = act.join(".admin");
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/session/inr/txinr1110m000.ses");
    {
        let e = admin.get_mut("tx/session/inr/txinr1110m000.ses").unwrap();
        e.is_dirty = true;
        e.path = "dev_act [EXTce01108]/tx/session/inr/txinr1110m000.ses".to_string();
    }
    admin.after_create("tx/label/deleted.lbl");
    admin.save_to_path(&admin_path).unwrap();

    // Default sync_admin preserves missing entries (no prune) and preserves m_path prefix + flags
    let res = ln_scm::scm_engine::sync_admin(act).unwrap();
    assert_eq!(res.added, vec!["tx/label/txwh.clot.lbl"]);
    assert!(res.removed.is_empty(), "Default sync_admin must not prune missing entries");
    assert!(act.join(".admin.bak").exists(), "Expected .admin.bak backup");

    let reloaded = AdminFile::load_from_path(&admin_path).unwrap();
    let ses_entry = reloaded.get("tx/session/inr/txinr1110m000.ses").unwrap();
    assert!(ses_entry.is_checked_out, "Existing CheckedOut flag must be preserved");
    assert!(ses_entry.is_dirty, "Existing Dirty flag must be preserved");
    assert_eq!(
        ses_entry.path,
        "dev_act [EXTce01108]/tx/session/inr/txinr1110m000.ses",
        "Activity folder m_path prefix must be preserved"
    );
    assert!(reloaded.get("tx/label/deleted.lbl").is_some(), "Missing entry must be kept without --prune");

    let lbl_entry = reloaded.get("tx/label/txwh.clot.lbl").unwrap();
    assert!(lbl_entry.is_created, "New writable disk file must use after_create");
    assert!(lbl_entry.is_checked_out);
    assert!(lbl_entry.is_dirty);

    // Prune mode removes deleted.lbl
    let res_prune = ln_scm::scm_engine::sync_admin_with_options(act, true).unwrap();
    assert_eq!(res_prune.removed, vec!["tx/label/deleted.lbl"]);
    let reloaded_pruned = AdminFile::load_from_path(&admin_path).unwrap();
    assert!(reloaded_pruned.get("tx/library/ess/txesswhwmd4300.lib").is_none(), "Extension must be skipped");
    assert!(reloaded_pruned.get("tx/label/deleted.lbl").is_none(), "Deleted file must be pruned with prune=true");
}

#[test]
fn test_sync_admin_fails_fast_on_corrupt_admin_and_respects_readonly_new_files() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    let lbl = act.join("tx").join("label").join("txro.lbl");
    std::fs::create_dir_all(lbl.parent().unwrap()).unwrap();
    std::fs::write(&lbl, "<DR_Label><name>txro</name></DR_Label>").unwrap();

    // 1. Corrupt .admin must fail fast without overwriting
    let admin_path = act.join(".admin");
    std::fs::write(&admin_path, b"CORRUPT_ADMIN_BYTES").unwrap();
    let err = ln_scm::scm_engine::sync_admin(act).unwrap_err();
    assert!(
        err.to_string().to_lowercase().contains("admin") || err.to_string().to_lowercase().contains("corrupt") || err.to_string().to_lowercase().contains("malformed") || err.to_string().to_lowercase().contains("magic"),
        "Unexpected error message: {err}"
    );
    assert_eq!(std::fs::read(&admin_path).unwrap(), b"CORRUPT_ADMIN_BYTES");

    // 2. Read-only untracked file gets after_get (isCheckedout=false), not after_create
    std::fs::remove_file(&admin_path).unwrap();
    let mut perms = std::fs::metadata(&lbl).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&lbl, perms).unwrap();

    let res = ln_scm::scm_engine::sync_admin(act).unwrap();
    assert_eq!(res.added, vec!["tx/label/txro.lbl"]);
    let admin = AdminFile::load_from_path(&admin_path).unwrap();
    let ro_entry = admin.get("tx/label/txro.lbl").unwrap();
    assert!(!ro_entry.is_checked_out, "Read-Only untracked file must not be marked checked out");
    assert!(!ro_entry.is_created);

    // Cleanup readonly for tempdir removal
    let mut perms_rw = std::fs::metadata(&lbl).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms_rw.set_readonly(false);
    std::fs::set_permissions(&lbl, perms_rw).unwrap();
}

#[tokio::test]
async fn test_put_and_checkin_auto_dr_create_and_checkout_mock_server() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let created = Arc::new(AtomicBool::new(false));
    let checked_out = Arc::new(AtomicBool::new(false));
    let captured_create_req: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));

    let c_created = created.clone();
    let c_checked_out = checked_out.clone();
    let c_create_req = captured_create_req.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let (status_line, headers, body) = if req_line.contains("method=connect") {
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=s0; Path=/\r\nContent-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>")
            } else if req_line.contains("method=share") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>")
            } else if req.contains("bdename=DR_Label") && req.contains("bdemethod=DR_Create") {
                *c_create_req.lock().await = req.clone();
                c_created.store(true, Ordering::SeqCst);
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_LabelResponse><DataArea><DR_Label><name>txwh.clot</name><versionID>B61O_a_ext.1</versionID></DR_Label></DataArea></DR_LabelResponse>")
            } else if req.contains("bdename=DR_Label") && req.contains("bdemethod=CheckOut") {
                c_checked_out.store(true, Ordering::SeqCst);
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_LabelResponse><DataArea><DR_Label><name>txwh.clot</name><versionID>B61O_a_ext.1</versionID></DR_Label></DataArea></DR_LabelResponse>")
            } else if req.contains("bdename=DR_Label") && (req.contains("bdemethod=Put") || req.contains("bdemethod=CheckIn")) {
                if !c_created.load(Ordering::SeqCst) {
                    ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><message>Label not found</message></error>")
                } else if !c_checked_out.load(Ordering::SeqCst) {
                    ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><message>Label has not been checked out</message></error>")
                } else {
                    ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_LabelResponse><DataArea><DR_Label><name>txwh.clot</name><versionID>B61O_a_ext.2</versionID></DR_Label></DataArea></DR_LabelResponse>")
                }
            } else {
                ("HTTP/1.1 404 Not Found", "Content-Type: text/plain\r\n", "Unknown")
            };

            let resp = format!(
                "{}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                status_line, headers, body.len(), body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let client = HttpClient::new(&base_url, "test_token");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("dev_test [EXTce01107]");
    fs::create_dir_all(&act_dir).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription/>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/label/txwh.clot.lbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let lbl_path = act_dir.join("tx").join("label").join("txwh.clot.lbl");
    fs::create_dir_all(lbl_path.parent().unwrap()).unwrap();
    fs::write(&lbl_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Label><name>txwh.clot</name></DR_Label>").unwrap();

    let put_res = put_component(&client, "label", "txwh.clot", &act_dir, "EXTce01107", Some("B61O_a_ext"), None)
        .await
        .unwrap();
    assert_eq!(put_res.status, "SUCCESS");
    assert!(created.load(Ordering::SeqCst));
    assert!(checked_out.load(Ordering::SeqCst));

    let create_req_body = captured_create_req.lock().await.clone();
    assert!(!create_req_body.contains("request=<?xml"), "DR_Create payload should strip <?xml declaration");

    created.store(false, Ordering::SeqCst);
    checked_out.store(false, Ordering::SeqCst);
    let cki_res = checkin_component(&client, "label", "txwh.clot", &act_dir, "EXTce01107", "Add lot label", Some("B61O_a_ext"), None)
        .await
        .unwrap();
    assert_eq!(cki_res.status, "SUCCESS");
    assert!(created.load(Ordering::SeqCst));
    assert!(checked_out.load(Ordering::SeqCst));
}

#[test]
fn test_sort_components_by_dependency_order() {
    let mut targets = vec![
        ("menu".to_string(), "txcmg0000m001".to_string()),
        ("session".to_string(), "txcmg0111m000".to_string()),
        ("table".to_string(), "txcmg011".to_string()),
        ("domain".to_string(), "txcmg.rmkc".to_string()),
        ("report".to_string(), "txcmg011000001".to_string()),
        ("library".to_string(), "txcmgdll001".to_string()),
        ("label".to_string(), "txtxcmg011.rmkc".to_string()),
        ("label".to_string(), "txcmg.rmkc005".to_string()),
    ];

    sort_components_by_dependency_order(&mut targets);

    let ordered_types: Vec<&str> = targets.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(
        ordered_types,
        vec!["label", "label", "domain", "table", "library", "report", "session", "menu"]
    );
    assert_eq!(targets[0].1, "txcmg.rmkc005");
    assert_eq!(targets[1].1, "txtxcmg011.rmkc");
}

#[test]
fn test_resolve_activity_context_reads_binary_property_bucket() {
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act_dir = ws.join("TASK99 [EXTproj]");
    fs::create_dir_all(&act_dir).unwrap();

    // No .settings/properties.index — only Eclipse binary PropertyBucket!
    let idx_path = ws
        .join(".metadata")
        .join(".plugins")
        .join("org.eclipse.core.resources")
        .join(".projects")
        .join("TASK99 [EXTproj]")
        .join(".indexes")
        .join("properties.index");
    let mut bucket = ln_eclipse_compat::PropertyBucket::new();
    bucket.set_property("Label", "uuid-bucket-99", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", "EXTproj_dev", "", "");
    bucket.set_property("ApplicationRelease", "B61O_a_ext", "", "");
    bucket.set_property("TaskName", "TASK99", "", "");
    bucket.save_to_path(&idx_path).unwrap();

    let (ctx, cp) = ln_scm::activity::resolve_activity_context(&act_dir);
    let ctx_xml = ctx.expect("Expected <ActivityID> context resolved from binary PropertyBucket");
    assert!(
        ctx_xml.contains("<activityUUID>uuid-bucket-99</activityUUID>"),
        "Got ctx: {ctx_xml}"
    );
    assert_eq!(cp, "EXTproj_dev");

    // Binary PropertyBucket takes precedence over stale .settings/properties.index
    let settings_dir = act_dir.join(".settings");
    fs::create_dir_all(&settings_dir).unwrap();
    fs::write(
        settings_dir.join("properties.index"),
        "activityUUID=stale-text-uuid\nconnectionPoint=STALE_dev\n",
    )
    .unwrap();
    let (ctx2, cp2) = ln_scm::activity::resolve_activity_context(&act_dir);
    assert!(ctx2.unwrap().contains("<activityUUID>uuid-bucket-99</activityUUID>"));
    assert_eq!(cp2, "EXTproj_dev");
}

#[test]
fn test_discover_dirty_components_does_not_collide_same_stem_tbl_and_lbl() {
    let tmp = tempdir().unwrap();
    let act_dir = tmp.path().join("TASK_SAME [PROJ_1]");
    fs::create_dir_all(act_dir.join("tx/table/abc")).unwrap();
    fs::create_dir_all(act_dir.join("tx/label")).unwrap();
    fs::write(act_dir.join("tx/table/abc/txabc001.tbl"), "<DR_Table><name>txabc001</name></DR_Table>").unwrap();
    fs::write(act_dir.join("tx/label/txabc001.lbl"), "<DR_Label><name>txabc001</name></DR_Label>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_create("tx/table/abc/txabc001.tbl");
    admin.after_create("tx/label/txabc001.lbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let discovered = discover_dirty_components(&act_dir);
    let pairs: Vec<(&str, &str)> = discovered
        .iter()
        .map(|d| (d.comp_type.as_str(), d.name.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![("label", "txabc001"), ("table", "txabc001")],
        "Both label and table with identical stem must be discovered and sorted label-first"
    );
}

#[tokio::test]
async fn test_checkout_uncheckout_checkin_route_dev_and_use_dependency_order() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let share_targets: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let bde_ops: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let share_clone = share_targets.clone();
    let ops_clone = bde_ops.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                share_clone.lock().await.push(req_line.to_string());
                "<ConnectResponse><SessionID>s</SessionID><conid>5</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=bdecall") {
                let conid = req_line
                    .split("conid=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();
                let bde = req_line
                    .split("bdename=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .unwrap_or("")
                    .to_string();
                let method = req_line
                    .split("bdemethod=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();
                assert!(
                    req.contains("<activityContext>PROJ_ORD_dev</activityContext>"),
                    "BDE request must carry <activityContext>PROJ_ORD_dev</activityContext>, got: {req}"
                );
                ops_clone.lock().await.push((method.clone(), bde.clone(), conid));
                format!("<{bde}Response><DataArea><{bde}><versionID>B61O_a_ext</versionID><Source><expression>code</expression></Source></{bde}></DataArea></{bde}Response>")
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

    let tmp = tempdir().unwrap();
    let act_dir = tmp.path().join("TASK_ORD [PROJ_ORD]");
    fs::create_dir_all(act_dir.join("tx/menu/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/session/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/table/cmg")).unwrap();
    fs::create_dir_all(act_dir.join("tx/domain")).unwrap();
    fs::create_dir_all(act_dir.join("tx/label")).unwrap();
    fs::write(act_dir.join("tx/menu/cmg/txcmg0000m001.mnu"), "<DR_Menu><name>txcmg0000m001</name></DR_Menu>").unwrap();
    fs::write(act_dir.join("tx/session/cmg/txcmg0100m000.ses"), "<DR_Controller><name>txcmg0100m000</name><DR_Module><Source><expression>code</expression></Source></DR_Module></DR_Controller>").unwrap();
    fs::write(act_dir.join("tx/table/cmg/txcmg011.tbl"), "<DR_Table><name>txcmg011</name><expression>code</expression></DR_Table>").unwrap();
    fs::write(act_dir.join("tx/domain/txcmg.dom1.dmn"), "<DR_Domain><name>txcmg.dom1</name></DR_Domain>").unwrap();
    fs::write(act_dir.join("tx/label/txcmg.lbl1.lbl"), "<DR_Label><name>txcmg.lbl1</name></DR_Label>").unwrap();

    let client = HttpClient::new(&base_url, "tok");

    // 1. checkout_activity without filter must order label -> domain -> table -> session -> menu and route via PROJ_ORD_dev (conid=5)
    let cko_batch = checkout_activity(&client, &act_dir, "PROJ_ORD", None, None, None)
        .await
        .unwrap();
    assert_eq!(cko_batch.processed_count, 5);

    // 2. uncheckout_component must route via PROJ_ORD_dev (conid=5)
    let _ = uncheckout_component(&client, "table", "txcmg011", &act_dir, "PROJ_ORD", None, None)
        .await
        .unwrap();

    // 3. checkin_activity with reversed filter_components must sort in dependency order
    let rev_filter = vec![
        ("menu".to_string(), "txcmg0000m001".to_string()),
        ("session".to_string(), "txcmg0100m000".to_string()),
        ("table".to_string(), "txcmg011".to_string()),
        ("domain".to_string(), "txcmg.dom1".to_string()),
        ("label".to_string(), "txcmg.lbl1".to_string()),
    ];
    let _ = checkout_component(&client, "table", "txcmg011", &act_dir, "PROJ_ORD", None, None).await.unwrap();
    let cki_batch = checkin_activity(&client, &act_dir, "PROJ_ORD", "ordered checkin", None, None, Some(&rev_filter))
        .await
        .unwrap();
    assert_eq!(cki_batch.processed_count, 5);

    let shares = share_targets.lock().await.clone();
    assert!(
        !shares.is_empty(),
        "Expected method=share for PROJ_ORD_dev, got: {shares:?}"
    );
    assert_eq!(
        client.resolve_conid("PROJ_ORD_dev").await.unwrap(),
        "5",
        "PROJ_ORD_dev must be cached in shared conids"
    );

    let recorded = bde_ops.lock().await.clone();
    assert!(
        recorded.iter().all(|(_, _, conid)| conid == "5"),
        "Every BDE call (CheckOut, UndoCheckOut, CheckIn) must route through shared PROJ_ORD_dev conid=5, got: {recorded:?}"
    );
    let cko_bdes: Vec<&str> = recorded
        .iter()
        .take(5)
        .map(|(_, bde, _)| bde.as_str())
        .collect();
    assert_eq!(
        cko_bdes,
        vec!["DR_Label", "DR_Domain", "DR_Table", "DR_Controller", "DR_Menu"]
    );
    let cki_bdes: Vec<&str> = recorded
        .iter()
        .rev()
        .take(5)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|(_, bde, _)| bde.as_str())
        .collect();
    assert_eq!(
        cki_bdes,
        vec!["DR_Label", "DR_Domain", "DR_Table", "DR_Controller", "DR_Menu"]
    );
}

async fn start_put_fault_mock_server(
    mode: &'static str,
) -> (String, Arc<Mutex<Vec<String>>>) {
    use std::sync::atomic::{AtomicBool, Ordering};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let ops = Arc::new(Mutex::new(Vec::new()));
    let ops_bg = ops.clone();
    let created = Arc::new(AtomicBool::new(false));
    let checked_out = Arc::new(AtomicBool::new(false));

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let ops_c = ops_bg.clone();
            let created_c = created.clone();
            let checked_out_c = checked_out.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 32768];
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
                    "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=bdecall") {
                    ops_c.lock().await.push(format!("{bde}.{method}"));
                    match (mode, method) {
                        ("http200_xml_fault", "Put") => {
                            if !created_c.load(Ordering::SeqCst) || !checked_out_c.load(Ordering::SeqCst) {
                                "<DR_TableResponse><InformationArea><Message type=\"error\"><message>Component txabc100 does not exist on server</message></Message></InformationArea></DR_TableResponse>".to_string()
                            } else {
                                "<DR_TableResponse><DataArea><DR_Table><name>txabc100</name><versionID>B61O_a_ext.2</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                            }
                        }
                        ("http200_xml_fault", "DR_Create") | ("proactive", "DR_Create") => {
                            created_c.store(true, Ordering::SeqCst);
                            "<DR_TableResponse><DataArea><DR_Table><name>txabc100</name><versionID>B61O_a_ext.1</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                        }
                        ("http200_xml_fault", "CheckOut") | ("proactive", "CheckOut") => {
                            checked_out_c.store(true, Ordering::SeqCst);
                            "<DR_TableResponse><DataArea><DR_Table><name>txabc100</name><versionID>B61O_a_ext.1</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                        }
                        ("proactive", "Put") => {
                            "<DR_TableResponse><DataArea><DR_Table><name>txabc100</name><versionID>B61O_a_ext.2</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                        }
                        ("dr_create_fault", "DR_Create") => {
                            "<DR_TableResponse><DataArea><error><message>DR_Create denied by server</message></error></DataArea></DR_TableResponse>".to_string()
                        }
                        ("checkout_fault", "DR_Create") => {
                            "<DR_TableResponse><DataArea><Ok/></DataArea></DR_TableResponse>".to_string()
                        }
                        ("checkout_fault", "CheckOut") => {
                            "<DR_TableResponse><InformationArea><Message type=\"error\"><message>Lock conflict on CheckOut</message></Message></InformationArea></DR_TableResponse>".to_string()
                        }
                        _ => "<DR_TableResponse><DataArea><Ok/></DataArea></DR_TableResponse>".to_string(),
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

    (base_url, ops)
}

#[tokio::test]
async fn test_put_component_http_200_xml_fault_triggers_dr_create_and_checkout() {
    let (base_url, ops) = start_put_fault_mock_server("http200_xml_fault").await;
    let client = HttpClient::new(&base_url, "tok");

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_F [PROJ_F]");
    let tbl_path = act_dir.join("tx/table/abc/txabc100.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_F [PROJ_F]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<DR_Table><name>txabc100</name><DR_Module><Source><expression>code</expression></Source></DR_Module></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc100.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let receipt = put_component(&client, "table", "txabc100", &act_dir, "PROJ_F", Some("B61O_a_ext"), None)
        .await
        .expect("HTTP 200 XML missing-on-server fault should trigger DR_Create -> CheckOut -> Put");
    assert_eq!(receipt.status, "SUCCESS");
    assert_eq!(receipt.version_id, "B61O_a_ext.2");

    let recorded = ops.lock().await.clone();
    assert_eq!(
        recorded,
        vec![
            "DR_Table.Put",
            "DR_Table.DR_Create",
            "DR_Table.CheckOut",
            "DR_Table.Put",
        ]
    );
}

#[tokio::test]
async fn test_put_component_proactive_dr_create_when_admin_is_created() {
    let (base_url, ops) = start_put_fault_mock_server("proactive").await;
    let client = HttpClient::new(&base_url, "tok");

    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_P [PROJ_P]");
    let tbl_path = act_dir.join("tx/table/abc/txabc100.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_P [PROJ_P]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<DR_Table><name>txabc100</name><DR_Module><Source><expression>code</expression></Source></DR_Module></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/table/abc/txabc100.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let receipt = put_component(&client, "table", "txabc100", &act_dir, "PROJ_P", Some("B61O_a_ext"), None)
        .await
        .expect("Proactive DR_Create -> CheckOut -> Put should succeed");
    assert_eq!(receipt.status, "SUCCESS");

    let recorded = ops.lock().await.clone();
    assert_eq!(
        recorded,
        vec![
            "DR_Table.DR_Create",
            "DR_Table.CheckOut",
            "DR_Table.Put",
        ]
    );
}

#[tokio::test]
async fn test_put_component_surfaces_dr_create_and_checkout_receipt_failures() {
    // 1. DR_Create HTTP 200 XML fault surfaces explicitly without calling CheckOut or Put
    let (url_create_fail, ops_create_fail) = start_put_fault_mock_server("dr_create_fault").await;
    let client1 = HttpClient::new(&url_create_fail, "tok");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_E [PROJ_E]");
    let tbl_path = act_dir.join("tx/table/abc/txabc100.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_E [PROJ_E]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<DR_Table><name>txabc100</name><DR_Module><Source><expression>code</expression></Source></DR_Module></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/table/abc/txabc100.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let err1 = put_component(&client1, "table", "txabc100", &act_dir, "PROJ_E", Some("B61O_a_ext"), None)
        .await
        .unwrap_err();
    assert!(
        err1.to_string().contains("DR_Create denied by server"),
        "Expected DR_Create fault message, got: {err1}"
    );
    assert_eq!(ops_create_fail.lock().await.as_slice(), &["DR_Table.DR_Create"]);

    // 2. CheckOut HTTP 200 XML fault surfaces explicitly without calling Put
    let (url_cko_fail, ops_cko_fail) = start_put_fault_mock_server("checkout_fault").await;
    let client2 = HttpClient::new(&url_cko_fail, "tok");
    let err2 = put_component(&client2, "table", "txabc100", &act_dir, "PROJ_E", Some("B61O_a_ext"), None)
        .await
        .unwrap_err();
    assert!(
        err2.to_string().contains("Lock conflict on CheckOut"),
        "Expected CheckOut fault message, got: {err2}"
    );
    assert_eq!(
        ops_cko_fail.lock().await.as_slice(),
        &["DR_Table.DR_Create", "DR_Table.CheckOut"]
    );
}

#[tokio::test]
async fn test_checkin_precondition_blocks_readonly_and_not_checked_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let hit_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hit_clone = hit_count.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            hit_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n")
                .await;
        }
    });

    let client = HttpClient::new(&base_url, "tok");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_CI [PROJ_CI]");
    let tbl_path = act_dir.join("tx/table/abc/txabc201.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_CI [PROJ_CI]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<DR_Table><name>txabc201</name></DR_Table>").unwrap();

    // 1. OS Read-Only file must be rejected before any server call
    set_file_readonly(&tbl_path, true).unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc201.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let err_ro = checkin_component(&client, "table", "txabc201", &act_dir, "PROJ_CI", "ci", None, None)
        .await
        .unwrap_err();
    assert!(matches!(err_ro, ScmError::ReadOnlyComponent(_)), "Expected ReadOnlyComponent, got: {err_ro}");
    assert_eq!(hit_count.load(std::sync::atomic::Ordering::SeqCst), 0);

    // 2. Writable file that is NOT checked out / created in .admin must also be rejected before any server call
    set_file_readonly(&tbl_path, false).unwrap();
    let mut admin2 = AdminFile::new();
    admin2.after_get("tx/table/abc/txabc201.tbl");
    admin2.save_to_path(&act_dir.join(".admin")).unwrap();

    let err_not_co = checkin_component(&client, "table", "txabc201", &act_dir, "PROJ_CI", "ci", None, None)
        .await
        .unwrap_err();
    assert!(matches!(err_not_co, ScmError::ReadOnlyComponent(_)), "Expected ReadOnlyComponent for non-checked-out .admin entry, got: {err_not_co}");
    assert_eq!(hit_count.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn test_checkin_writes_back_server_dr_xml_compacted_and_readonly() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let captured_req: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let cap_clone = captured_req.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>3</conid></ConnectResponse>".to_string()
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=CheckIn") {
                *cap_clone.lock().await = req.clone();
                // Multi-line server-returned <DR_Table> inside <DataArea> with committed revision/timestamp
                "<DR_TableResponse>\n  <DataArea>\n    <DR_Table>\n      <name>txabc202</name>\n      <versionID>B61O_a_ext.7</versionID>\n      <serverCommittedStamp>2026-12-18T04:00:00Z</serverCommittedStamp>\n      <Version>\n        <documentation>Committed doc</documentation>\n      </Version>\n    </DR_Table>\n  </DataArea>\n</DR_TableResponse>".to_string()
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

    let client = HttpClient::new(&base_url, "tok");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_WB [PROJ_WB]");
    let tbl_path = act_dir.join("tx/table/abc/txabc202.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_WB [PROJ_WB]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc202</name><Version/></DR_Table>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc202.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let receipt = checkin_component(&client, "table", "txabc202", &act_dir, "PROJ_WB", "Committed doc", None, None)
        .await
        .unwrap();
    assert_eq!(receipt.version_id, "B61O_a_ext.7");

    let req_sent = captured_req.lock().await.clone();
    assert!(req_sent.contains("<Version><documentation>Committed doc</documentation></Version>"), "CheckIn must attach documentation, got: {req_sent}");

    let disk_xml = fs::read_to_string(&tbl_path).unwrap();
    assert!(disk_xml.contains("<serverCommittedStamp>2026-12-18T04:00:00Z</serverCommittedStamp>"), "Server-returned <DR_Table> must be written back to disk, got: {disk_xml}");
    assert!(disk_xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#));
    assert!(!ln_model::generators::label::has_multiline_outside_script(&disk_xml), "Written XML must be Single-Line TDE XML, got: {disk_xml}");
    assert!(is_file_readonly(&tbl_path), "Checked-in file must have OS Read-Only set");

    let reloaded = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    let entry = reloaded.get("tx/table/abc/txabc202.tbl").unwrap();
    assert!(!entry.is_checked_out);
    assert!(entry.is_ever_checked_in);
    assert!(!entry.is_dirty);
}

#[tokio::test]
async fn test_checkin_writeback_preserves_full_xml_with_cdata_and_comments() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>4</conid></ConnectResponse>".to_string()
            } else if req.contains("bdename=DR_Module") && req.contains("bdemethod=CheckIn") {
                "<DR_ModuleResponse>\n  <DataArea>\n    <!-- </DR_Library> decoy in comment -->\n    <DR_Library note=\"attr </DR_Library> decoy\">\n      <name>txcmglib01</name>\n      <versionID>B61O_a_ext.9</versionID>\n      <Source><expression><![CDATA[/* </DR_Library> */\nfunction extern void ok() {\n}]]></expression></Source>\n    </DR_Library>\n  </DataArea>\n</DR_ModuleResponse>".to_string()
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

    let client = HttpClient::new(&base_url, "tok");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_CDATA [PROJ_CD]");
    let lib_path = act_dir.join("tx/library/cmg/txcmglib01.lib");
    fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_CDATA [PROJ_CD]</name></projectDescription>").unwrap();
    fs::write(
        &lib_path,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Library><name>txcmglib01</name><Source><expression><![CDATA[function extern void old() {}]]></expression></Source></DR_Library>",
    )
    .unwrap();

    let mut admin = AdminFile::new();
    admin.after_checkout("tx/library/cmg/txcmglib01.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let receipt = checkin_component(&client, "library", "txcmglib01", &act_dir, "PROJ_CD", "CDATA writeback", None, None)
        .await
        .unwrap();
    assert_eq!(receipt.version_id, "B61O_a_ext.9");

    let disk_xml = fs::read_to_string(&lib_path).unwrap();
    assert!(
        disk_xml.contains("/* </DR_Library> */"),
        "Write-back must preserve CDATA contents, got: {disk_xml}"
    );
    assert!(
        disk_xml.contains("function extern void ok()"),
        "Write-back must NOT truncate at CDATA closing tag, got: {disk_xml}"
    );
    assert!(
        disk_xml.trim_end().ends_with("</DR_Library>"),
        "Write-back must end with closing </DR_Library>, got: {disk_xml}"
    );
    assert!(
        !disk_xml.contains("decoy in comment"),
        "Outer XML comment before <DR_Library> must not be included, got: {disk_xml}"
    );
}

#[tokio::test]
async fn test_checkin_with_check_vsc_blocks_on_vsc_failure_and_unaccepted_warnings() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let vsc_mode = Arc::new(std::sync::atomic::AtomicU8::new(0));
    let bde_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let vsc_mode_c = vsc_mode.clone();
    let bde_calls_c = bde_calls.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("");

            let body = if req_line.contains("method=connect") {
                "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=share") {
                "<ConnectResponse><SessionID>s</SessionID><conid>5</conid></ConnectResponse>".to_string()
            } else if req.contains("bdename=VSC") && req.contains("bdemethod=executeVSC") {
                bde_calls_c.lock().await.push("VSC.executeVSC".to_string());
                match vsc_mode_c.load(std::sync::atomic::Ordering::SeqCst) {
                    // 0: blocking error
                    0 => "<VSCShowResponse><DataArea><vscResult verificationCode=\"ERROR\"><warning warningID=\"W1\" accepted=\"false\" blocking=\"true\">Blocking rule</warning></vscResult></DataArea></VSCShowResponse>".to_string(),
                    // 1: non-blocking but unaccepted warning
                    1 => "<VSCShowResponse><DataArea><vscResult verificationCode=\"WARNING\"><warning warningID=\"W2\" accepted=\"false\" blocking=\"false\">Unaccepted warning</warning></vscResult></DataArea></VSCShowResponse>".to_string(),
                    // 2: accepted warning -> passes
                    _ => "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"><warning warningID=\"W2\" accepted=\"true\" blocking=\"false\">Accepted warning</warning></vscResult></DataArea></VSCShowResponse>".to_string(),
                }
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=CheckIn") {
                bde_calls_c.lock().await.push("DR_Table.CheckIn".to_string());
                "<DR_TableResponse><DataArea><DR_Table><name>txabc300</name><versionID>B61O_a_ext.10</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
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

    let client = HttpClient::new(&base_url, "tok");
    let td = tempdir().unwrap();
    let act_dir = td.path().join("TASK_VSC_CKI [PROJ_VC]");
    let tbl_path = act_dir.join("tx/table/abc/txabc300.tbl");
    fs::create_dir_all(tbl_path.parent().unwrap()).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>TASK_VSC_CKI [PROJ_VC]</name></projectDescription>").unwrap();
    fs::write(&tbl_path, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc300</name><Version/></DR_Table>").unwrap();

    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc300.tbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. Blocking VSC error aborts before DR_Table.CheckIn
    vsc_mode.store(0, std::sync::atomic::Ordering::SeqCst);
    let err_blk = checkin_component_with_options(
        &client, "table", "txabc300", &act_dir, "PROJ_VC", "ci", None, None,
        CheckinOptions { check_vsc: true },
    )
    .await
    .unwrap_err();
    assert!(err_blk.to_string().contains("VSC"), "Expected VSC failure message, got: {err_blk}");
    assert!(!is_file_readonly(&tbl_path), "Failed check-in must keep file writable");
    assert!(
        !bde_calls.lock().await.contains(&"DR_Table.CheckIn".to_string()),
        "DR_Table.CheckIn must NOT run when VSC fails"
    );

    // 2. Unaccepted warning aborts before DR_Table.CheckIn
    bde_calls.lock().await.clear();
    vsc_mode.store(1, std::sync::atomic::Ordering::SeqCst);
    let err_unacc = checkin_component_with_options(
        &client, "table", "txabc300", &act_dir, "PROJ_VC", "ci", None, None,
        CheckinOptions { check_vsc: true },
    )
    .await
    .unwrap_err();
    assert!(err_unacc.to_string().contains("VSC"), "Expected VSC unaccepted warning error, got: {err_unacc}");
    assert!(
        !bde_calls.lock().await.contains(&"DR_Table.CheckIn".to_string()),
        "DR_Table.CheckIn must NOT run when VSC reports unaccepted warnings"
    );

    // 3. Accepted warning passes VSC and completes DR_Table.CheckIn
    bde_calls.lock().await.clear();
    vsc_mode.store(2, std::sync::atomic::Ordering::SeqCst);
    let receipt = checkin_component_with_options(
        &client, "table", "txabc300", &act_dir, "PROJ_VC", "ci", None, None,
        CheckinOptions { check_vsc: true },
    )
    .await
    .unwrap();
    assert_eq!(receipt.version_id, "B61O_a_ext.10");
    assert_eq!(
        bde_calls.lock().await.as_slice(),
        &["VSC.executeVSC".to_string(), "DR_Table.CheckIn".to_string()]
    );
}

#[tokio::test]
async fn test_put_proactive_dr_create_tolerates_already_checked_out_for_same_activity() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let ops = Arc::new(Mutex::new(Vec::<String>::new()));
    let ops_bg = ops.clone();
    let checkout_activity = Arc::new(Mutex::new("dev_same_1".to_string()));
    let ca_bg = checkout_activity.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let ops_bg = ops_bg.clone();
            let ca_bg = ca_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 16384];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("");
                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=share") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
                } else if req.contains("bdemethod=DR_Create") {
                    ops_bg.lock().await.push("DR_Create".to_string());
                    "<DR_LabelResponse><InformationArea><Message><messageText>Label already exists</messageText></Message></InformationArea></DR_LabelResponse>".to_string()
                } else if req.contains("bdemethod=CheckOut") {
                    ops_bg.lock().await.push("CheckOut".to_string());
                    let act = ca_bg.lock().await.clone();
                    format!(
                        "<DR_LabelResponse><InformationArea><Message><messageCode>-12</messageCode><messageType>Error</messageType><messageText>Label has been checked out by Test User for activity {act}</messageText></Message></InformationArea></DR_LabelResponse>"
                    )
                } else if req.contains("bdemethod=Put") {
                    ops_bg.lock().await.push("Put".to_string());
                    "<DR_LabelResponse><DataArea><DR_Label><name>txcmg.smk9</name><versionID>B61O_a_ext</versionID></DR_Label></DataArea></DR_LabelResponse>".to_string()
                } else {
                    "<ok/>".to_string()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let td = tempdir().unwrap();
    let act_dir = td.path().join("dev_same_1 [EXTce01109]");
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::write(act_dir.join(".project"), "<projectDescription><name>dev_same_1 [EXTce01109]</name></projectDescription>").unwrap();
    fs::write(act_dir.join(".settings").join("properties.index"), "activityUUID=u-1\nsoftwareProject=EXTce01109\nTaskName=dev_same_1\n").unwrap();
    let lbl = act_dir.join("tx").join("label").join("txcmg.smk9.lbl");
    fs::create_dir_all(lbl.parent().unwrap()).unwrap();
    fs::write(&lbl, "<DR_Label><name>txcmg.smk9</name></DR_Label>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_create("tx/label/txcmg.smk9.lbl");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let client = HttpClient::new(&base_url, "tok");
    let receipt = put_component(&client, "label", "txcmg.smk9", &act_dir, "EXTce01109", None, None)
        .await
        .expect("Same-activity already-checked-out fault should proceed to Put");
    assert_eq!(receipt.status, "SUCCESS");
    assert_eq!(ops.lock().await.as_slice(), &["DR_Create", "CheckOut", "Put"]);

    // Different activity must still fail before Put!
    *checkout_activity.lock().await = "dev_other_99".to_string();
    let mut admin2 = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    admin2.after_create("tx/label/txcmg.smk9.lbl");
    admin2.save_to_path(&act_dir.join(".admin")).unwrap();
    let err = put_component(&client, "label", "txcmg.smk9", &act_dir, "EXTce01109", None, None)
        .await
        .expect_err("Different activity checkout must still reject");
    assert!(err.to_string().contains("dev_other_99"), "Expected other activity error, got: {err}");
}
