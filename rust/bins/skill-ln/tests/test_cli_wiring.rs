use clap::Parser;
use ln_eclipse_compat::{AdminFile, PropertyBucket};
use skill_ln::cli::Cli;
use skill_ln::commands::{execute_command, execute_command_with_options};
use std::sync::{Arc, OnceLock};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

fn cli_env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[tokio::test]
async fn test_cli_five_generators_single_xml_canonical_paths() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    AdminFile::new().save_to_path(&act.join(".admin")).unwrap();

    let script_file = tmp.path().join("fn_body.4gl");
    std::fs::write(&script_file, "function extern void txcmgf001_hello()\n{\n}\n").unwrap();
    let content_file = tmp.path().join("cfg.json");
    std::fs::write(&content_file, "{\"ok\":true}").unwrap();

    let cmds = vec![
        vec![
            "skill-ln",
            "message",
            "--code",
            "txcmg0001",
            "--severity",
            "3",
            "--text",
            "Order blocked",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "question",
            "--code",
            "txcmg0002",
            "--domain",
            "tcyesno",
            "--text",
            "Proceed?",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "function",
            "--code",
            "txcmgf001",
            "--script-file",
            script_file.to_str().unwrap(),
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "additional",
            "--code",
            "txcmgcfg",
            "--content-file",
            content_file.to_str().unwrap(),
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "report",
            "--code",
            "txcmg04010100",
            "--paper-width",
            "132",
            "--activity",
            act.to_str().unwrap(),
        ],
    ];

    for args in cmds {
        let cli = Cli::parse_from(args);
        execute_command(cli.command).await.unwrap();
    }

    // Legacy plural dirs must NOT exist
    for plural in ["messages", "questions", "functions", "additional", "reports"] {
        assert!(
            !act.join(plural).exists(),
            "Legacy plural directory {:?} must not exist",
            plural
        );
    }

    // Canonical paths & zero-attribute TDE elements
    let msg_path = act.join("tx/message/txcmg0001.msg");
    let qst_path = act.join("tx/question/txcmg0002.qst");
    let fnc_path = act.join("tx/function/cmg/txcmgf001.fnc");
    let add_path = act.join("tx/additional/cmg/txcmgcfg.add");
    let rpt_path = act.join("tx/report/cmg/txcmg04010100.rpt");

    for (p, elem, name_val) in [
        (&msg_path, "DR_Message", "txcmg0001"),
        (&qst_path, "DR_Question", "txcmg0002"),
        (&fnc_path, "DR_Module", "txcmgf001"),
        (&add_path, "DR_AdditionalFile", "txcmgcfg"),
        (&rpt_path, "DR_Report", "txcmg04010100"),
    ] {
        assert!(p.exists(), "Canonical file missing: {:?}", p);
        let xml = std::fs::read_to_string(p).unwrap();
        assert!(xml.contains(&format!("<{elem}>")), "Expected <{elem}> in {:?}", p);
        assert!(xml.contains(&format!("<name>{name_val}</name>")), "Expected <name> child in {:?}", p);
        assert!(
            !xml.contains(&format!("<{elem} name=")),
            "Attribute stub forbidden in {:?}",
            p
        );
    }

    let admin = AdminFile::load_from_path(&act.join(".admin")).unwrap();
    assert!(admin.get("tx/message/txcmg0001.msg").is_some());
    assert!(admin.get("tx/question/txcmg0002.qst").is_some());
    assert!(admin.get("tx/function/cmg/txcmgf001.fnc").is_some());
    assert!(admin.get("tx/additional/cmg/txcmgcfg.add").is_some());
    assert!(admin.get("tx/report/cmg/txcmg04010100.rpt").is_some());
}

#[tokio::test]
async fn test_cli_all_server_commands_wire_to_jca() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_bg = seen.clone();

    tokio::spawn(async move {
        let mut share_n = 1u32;
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 32768];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let req_line = req.lines().next().unwrap_or("").to_string();
            seen_bg.lock().await.push(req_line.clone());

            let is_numeric_conid = req_line
                .split("conid=")
                .nth(1)
                .map(|r| r.split(['&', ' ']).next().unwrap_or(""))
                .map(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit()))
                .unwrap_or(false);

            let (status, headers, body) = if req_line.contains("method=connect") {
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=cli_s0; Path=/\r\nContent-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string())
            } else if req_line.contains("method=share") {
                let cid = share_n;
                share_n += 1;
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", format!("<ConnectResponse><SessionID>s</SessionID><conid>{cid}</conid></ConnectResponse>"))
            } else if req_line.contains("method=ping") {
                ("HTTP/1.1 200 OK", "Content-Type: text/plain\r\n", "pong".to_string())
            } else if req_line.contains("method=disconnect") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DisconnectResponse/>".to_string())
            } else if req_line.contains("method=bdecall") && !is_numeric_conid {
                ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>".to_string())
            } else if req_line.contains("bdename=Application") && req_line.contains("bdemethod=List") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<ApplicationListResponse><DataArea><Application><name>PM</name><description>PM App</description><release>10.8</release></Application></DataArea></ApplicationListResponse>".to_string())
            } else if req_line.contains("bdename=SoftwareProject") && req_line.contains("bdemethod=List") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<SoftwareProjectListResponse><DataArea><SoftwareProject><projectName>PROJ_1</projectName><projectDescription>Demo</projectDescription><projectStatus>active</projectStatus><typeOfProject>standard</typeOfProject><Task><taskName>task_01</taskName><taskStatus>opened</taskStatus><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo></Task></SoftwareProject></DataArea></SoftwareProjectListResponse>".to_string())
            } else if req_line.contains("bdename=SoftwareProject_V2") && req_line.contains("bdemethod=Show") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>PROJ_1</projectName><projectDescription>Demo</projectDescription><projectVersionID>B61O_a_ext</projectVersionID><developmentEnvironment>DEV</developmentEnvironment><developmentRepositoryAddress>PROJ_1_dev</developmentRepositoryAddress><runtimeRepositoryAddress>PROJ_1_rt</runtimeRepositoryAddress><integrationWithPMC>false</integrationWithPMC><Package>tx</Package><Task><taskName>task_01</taskName><labelUUID>uuid-lbl-1</labelUUID><taskUUID>uuid-tsk-1</taskUUID><taskVersionID>1</taskVersionID><taskDescription>T1</taskDescription><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo><taskStatus>opened</taskStatus><taskSeverity>medium</taskSeverity><functionalChange>no</functionalChange></Task></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string())
            } else if req_line.contains("bdename=SoftwareProject_V2") && req_line.contains("bdemethod=Change") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<SoftwareProject_V2ChangeResponse><DataArea><SoftwareProject_V2><Task><taskName>task_02</taskName><labelUUID>uuid-lbl-2</labelUUID><taskVersionID>1</taskVersionID><taskStatus>created</taskStatus></Task></SoftwareProject_V2></DataArea></SoftwareProject_V2ChangeResponse>".to_string())
            } else if req_line.contains("bdename=SoftwareProject") && req_line.contains("bdemethod=Change") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<SoftwareProjectChangeResponse><DataArea><SoftwareProject><Task><taskVersionID>2</taskVersionID></Task></SoftwareProject></DataArea></SoftwareProjectChangeResponse>".to_string())
            } else if req_line.contains("bdename=CMLabel") && req_line.contains("bdemethod=GetModifiedComponents") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<CMLabelResponse><DataArea><ModifiedComponent><name>tcibd001</name><type>table</type><package>tc</package></ModifiedComponent></DataArea></CMLabelResponse>".to_string())
            } else if req_line.contains("bdename=FglStudio") && req_line.contains("bdemethod=CleanActivity") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioResponse><DataArea><Success/></DataArea></FglStudioResponse>".to_string())
            } else if req_line.contains("bdename=StudioComponent") && req_line.contains("bdemethod=GetBrowseList") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<GetBrowseListResponse><DataArea><Component><name>tcibd001</name><type>table</type><package>tc</package><module>ibd</module><description>Item Data</description><versionID>B61O_a_ext</versionID><isCheckedOut>no</isCheckedOut><isExpired>no</isExpired></Component></DataArea></GetBrowseListResponse>".to_string())
            } else if req_line.contains("bdename=StudioComponent") && (req_line.contains("bdemethod=GetProjectSource") || req_line.contains("bdemethod=GetActivitySource")) {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<StudioComponentResponse><DataArea><DR_Table xmlns=\"http://www.infor.com/businessline/application/dr\" version=\"1.0\"><description>Item</description><name>tcibd001</name><Column><name>item</name></Column><Source><expression><![CDATA[function extern void dummy()\n{\n}\n]]></expression></Source></DR_Table></DataArea></StudioComponentResponse>".to_string())
            } else if req_line.contains("bdemethod=DR_Create") || req_line.contains("bdemethod=CheckOut") || req_line.contains("bdemethod=Put") || req_line.contains("bdemethod=CheckIn") || req_line.contains("bdemethod=UndoCheckOut") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<Response><DataArea><DR_Table><name>tcibd001</name><versionID>B61O_a_ext.1</versionID><dateTime>2026-11-13T00:00:00Z</dateTime><Source><expression><![CDATA[function extern void dummy()\n{\n}\n]]></expression></Source></DR_Table></DataArea></Response>".to_string())
            } else if req_line.contains("bdename=FglStudio") && req_line.contains("bdemethod=compileSource") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioShowResponse><DataArea><compileResult><summary totalErrors=\"0\" totalWarnings=\"0\"/></compileResult></DataArea></FglStudioShowResponse>".to_string())
            } else if req_line.contains("bdename=FglStudio") && req_line.contains("bdemethod=Searchpattern") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioResponse><DataArea><results><match component=\"tcibd001\" line=\"10\" snippet=\"db.eq\" type=\"table\" package=\"tc\"/></results></DataArea></FglStudioResponse>".to_string())
            } else if req_line.contains("bdemethod=isValidFunction") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<fglstudioResponse><DataArea><result>true</result></DataArea></fglstudioResponse>".to_string())
            } else if req_line.contains("bdemethod=GetCallHierarchyData") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<fglstudioResponse><DataArea><hierarchy><caller name=\"main_fn\" type=\"function\" file=\"tcibd001.4gl\" line=\"5\"/></hierarchy></DataArea></fglstudioResponse>".to_string())
            } else if req_line.contains("bdemethod=OpenDeclarationFunction") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioResponse><DataArea><compCodeFunction>txlib01</compCodeFunction><compTypeFunction>library</compTypeFunction><lineno>12</lineno></DataArea></FglStudioResponse>".to_string())
            } else if req_line.contains("bdemethod=GetScriptComponents") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioResponse><DataArea><components><component name=\"tcibd001\" type=\"table\" versionID=\"B61O_a_ext\"/></components></DataArea></FglStudioResponse>".to_string())
            } else if req_line.contains("bdemethod=GetRevisions") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<FglStudioResponse><DataArea><revisions><revision number=\"1\" versionID=\"B61O_a_ext\" date=\"2026-01-01\" time=\"00:00:00\" author=\"u\" comment=\"init\" task=\"task_01\"/></revisions></DataArea></FglStudioResponse>".to_string())
            } else if req_line.contains("bdemethod=GetRevision") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_TableResponse><DataArea><DR_Table><name>tcibd001</name><Source><expression><![CDATA[| rev1]]></expression></Source></DR_Table></DataArea></DR_TableResponse>".to_string())
            } else if req_line.contains("bdename=DR_Report") && req_line.contains("bdemethod=Generate") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_ReportResponse><DataArea><DR_Report><name>txcmg04010100</name><Source><expression><![CDATA[| rep]]></expression></Source></DR_Report></DataArea></DR_ReportResponse>".to_string())
            } else if req_line.contains("bdemethod=Compile") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_TableShowResponse><DataArea><compileResult><summary totalErrors=\"0\" totalWarnings=\"0\"/></compileResult></DataArea></DR_TableShowResponse>".to_string())
            } else if req_line.contains("bdemethod=ValidateDevelopmentActivity") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<DR_SolutionShowResponse><DataArea><Ok/></DataArea></DR_SolutionShowResponse>".to_string())
            } else {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<Ok/>".to_string())
            };

            let resp = format!("{status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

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
    let tbl_path = act.join("tc/table/ibd/tcibd001.tbl");
    std::fs::write(
        &tbl_path,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DR_Table xmlns=\"http://www.infor.com/businessline/application/dr\" version=\"1.0\">\n  <name>tcibd001</name>\n  <Source><expression><![CDATA[function extern void dummy()\n{\n}\n]]></expression></Source>\n</DR_Table>\n",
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

    let _env_guard = cli_env_lock().lock().await;
    std::env::set_var("LN_WORKSPACE", ws);
    std::env::set_var("LN_JCA_ENDPOINT", &base_url);
    std::env::set_var("LN_ACCESS_TOKEN", "cli_mock_tok");

    let ws_s = ws.to_str().unwrap();
    let act_s = act.to_str().unwrap();

    let invocations: Vec<Vec<&str>> = vec![
        vec!["skill-ln", "project"],
        vec!["skill-ln", "project-info", "--project", "PROJ_1"],
        vec!["skill-ln", "activity", "--project", "PROJ_1"],
        vec!["skill-ln", "clean-activity", "--project", "PROJ_1", "--task", "task_01"],
        vec!["skill-ln", "explorer", "--type", "table", "--filter", "tcibd*", "--project", "PROJ_1", "--workspace", ws_s],
        vec!["skill-ln", "get-component", "--type", "table", "--name", "tcibd001", "--inspect", "--project", "PROJ_1", "--workspace", ws_s],
        vec!["skill-ln", "sync-reference", "--type", "table", "--name", "tcibd001", "--workspace-dir", ws_s],
        vec!["skill-ln", "compile-source", "--package", "tc", "--code", "function extern void f() {}"],
        vec!["skill-ln", "search-server", "--pattern", "db.eq", "--package", "tc"],
        vec!["skill-ln", "call-hierarchy", "--source-file", "tcibd001.4gl", "--function", "dummy", "--mode", "callers"],
        vec!["skill-ln", "open-declaration", "--comp", "tcibd001", "--type", "table", "--function", "dummy"],
        vec!["skill-ln", "related-components", "--package", "tc", "--code", "table ttcibd001"],
        vec!["skill-ln", "revisions", "--type", "table", "--name", "tcibd001"],
        vec!["skill-ln", "diff-component", "--type", "table", "--name", "tcibd001", "--activity", act_s],
        vec!["skill-ln", "generate-report-server", "--code", "txcmg04010100", "--table", "tcibd001", "--activity", act_s],
        vec!["skill-ln", "checkout-component", "--type", "table", "--name", "tcibd001", "--activity", act_s, "--project", "PROJ_1"],
        vec!["skill-ln", "checkin-component", "--type", "table", "--name", "tcibd001", "--activity", act_s, "--project", "PROJ_1", "--comment", "ci"],
        vec!["skill-ln", "prepare-end-activity", "--activity", act_s, "--project", "PROJ_1"],
        vec!["skill-ln", "deploy-test", "--type", "table", "--name", "tcibd001", "--activity", act_s, "--mode", "compile-only", "--dry-run"],
        vec!["skill-ln", "build", "--activity", act_s],
    ];

    for args in invocations {
        let cli = Cli::parse_from(args);
        execute_command(cli.command).await.unwrap();
    }

    std::env::remove_var("LN_WORKSPACE");
    std::env::remove_var("LN_JCA_ENDPOINT");
    std::env::remove_var("LN_ACCESS_TOKEN");

    let log = seen.lock().await;
    assert!(log.iter().any(|l| l.contains("bdename=Application")), "Expected Application.List JCA hit");
    assert!(log.iter().any(|l| l.contains("bdename=SoftwareProject_V2")), "Expected SoftwareProject_V2.Show JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=CleanActivity")), "Expected CleanActivity JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=GetBrowseList")), "Expected GetBrowseList JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=compileSource")), "Expected compileSource JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=Searchpattern")), "Expected Searchpattern JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=GetRevisions")), "Expected GetRevisions JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=CheckOut")), "Expected CheckOut JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=CheckIn")), "Expected CheckIn JCA hit");
    assert!(log.iter().any(|l| l.contains("bdemethod=ValidateDevelopmentActivity")), "Expected ValidateDevelopmentActivity JCA hit");
    assert!(log.iter().any(|l| l.contains("method=disconnect")), "Expected clean disconnect on exit");
}

#[test]
fn test_cli_login_missing_ionapi_reports_actionable_error() {
    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let out = std::process::Command::new(bin)
        .args(["--workspace", "NONEXISTENT_IONAPI_TEST_WS", "login"])
        .output()
        .expect("Failed to spawn skill-ln login");
    assert!(!out.status.success(), "login without credentials must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Could not locate OAuth2 client credentials"),
        "Expected actionable missing-credentials error, got: {stderr}"
    );
    assert!(
        stderr.contains("LN_STUDIO_HOME"),
        "Expected LN_STUDIO_HOME guidance in stderr, got: {stderr}"
    );
    assert!(
        !stderr.contains("Silent renewal pending"),
        "Must not emit misleading 'Silent renewal pending' banner: {stderr}"
    );
    assert!(
        !stderr.contains("<authorization_url>"),
        "Must not emit fake <authorization_url> placeholder: {stderr}"
    );
}

#[tokio::test]
async fn test_cli_core5_and_remaining_authoring_flags() {
    let tmp = tempdir().unwrap();
    let act = tmp.path();
    std::fs::write(
        act.join(".project"),
        "<projectDescription><name>dev_act [EXTce01108]</name></projectDescription>",
    )
    .unwrap();
    AdminFile::new().save_to_path(&act.join(".admin")).unwrap();

    let rpt_script = tmp.path().join("rpt_body.4gl");
    std::fs::write(&rpt_script, "detail.1:\nbefore.layout:\n\tlattr.print = true\n").unwrap();

    let cmds = vec![
        vec![
            "skill-ln",
            "label",
            "--code",
            "txcmg.lbl1",
            "--description",
            "Batch & <ID>",
            "--context",
            "10",
            "--language",
            "3",
            "--height",
            "2",
            "--length",
            "25",
            "--keyword",
            "BATCH",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "message",
            "--code",
            "txcmg0011",
            "--severity",
            "4",
            "--language",
            "3",
            "--text",
            "A & B < C",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "question",
            "--code",
            "txcmg0012",
            "--domain",
            "tcyesno",
            "--severity",
            "3",
            "--default-answer",
            "no",
            "--language",
            "4",
            "--text",
            "Continue > 0?",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "additional",
            "--code",
            "txcmgcfg2",
            "--description",
            "Config file",
            "--keyword1",
            "CFG",
            "--activity",
            act.to_str().unwrap(),
        ],
        vec![
            "skill-ln",
            "report",
            "--code",
            "txcmg04010101",
            "--paper-width",
            "132",
            "--description",
            "Wide report",
            "--script-file",
            rpt_script.to_str().unwrap(),
            "--activity",
            act.to_str().unwrap(),
        ],
    ];

    for args in cmds {
        let cli = Cli::parse_from(args);
        execute_command(cli.command).await.unwrap();
    }

    let lbl_xml = std::fs::read_to_string(act.join("tx/label/txcmg.lbl1.lbl")).unwrap();
    assert!(lbl_xml.contains("<DR_Label>"));
    assert!(lbl_xml.contains("<context>10</context>"));
    assert!(lbl_xml.contains("<language>3</language>"));
    assert!(lbl_xml.contains("<height>2</height>"));
    assert!(lbl_xml.contains("<length>25</length>"));
    assert!(lbl_xml.contains("<keyword>BATCH</keyword>"));
    assert!(lbl_xml.contains("<description>Batch &amp; &lt;ID&gt;</description>"));

    let msg_xml = std::fs::read_to_string(act.join("tx/message/txcmg0011.msg")).unwrap();
    assert!(msg_xml.contains("<severity>4</severity>"));
    assert!(msg_xml.contains("<language>3</language>"));
    assert!(msg_xml.contains("<description>A &amp; B &lt; C</description>"));
    assert!(!msg_xml.contains("<text>"));

    let qst_xml = std::fs::read_to_string(act.join("tx/question/txcmg0012.qst")).unwrap();
    assert!(qst_xml.contains("<severity>3</severity>"));
    assert!(qst_xml.contains("<defaultAnswer>no</defaultAnswer>"));
    assert!(qst_xml.contains("<language>4</language>"));
    assert!(qst_xml.contains("<description>Continue &gt; 0?</description>"));
    assert!(!qst_xml.contains("<text>"));

    let add_xml = std::fs::read_to_string(act.join("tx/additional/cmg/txcmgcfg2.add")).unwrap();
    assert!(add_xml.contains("<keyword1>CFG</keyword1>"));
    assert!(add_xml.contains("<FileString>"));

    let rpt_xml = std::fs::read_to_string(act.join("tx/report/cmg/txcmg04010101.rpt")).unwrap();
    assert!(rpt_xml.contains("<description>Wide report</description>"));
    assert!(rpt_xml.contains("<Source>"));
    assert!(rpt_xml.contains("lattr.print = true"));
}

async fn start_cli_subprocess_mock_jca() -> (String, Arc<Mutex<Vec<(String, String)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let calls_bg = calls.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let calls_c = calls_bg.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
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
                    .unwrap_or("")
                    .to_string();
                let method = req_line
                    .split("bdemethod=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();

                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=share") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
                } else if req_line.contains("method=disconnect") {
                    "<DisconnectResponse/>".to_string()
                } else if req_line.contains("method=bdecall") {
                    calls_c.lock().await.push((bde.clone(), method.clone()));
                    match (bde.as_str(), method.as_str()) {
                        ("DR_Report", "Generate") => {
                            "<DR_ReportResponse><DataArea><DR_Report><name>txcmg04010100</name><Source><expression><![CDATA[| server rpt]]></expression></Source></DR_Report></DataArea></DR_ReportResponse>".to_string()
                        }
                        (_, "Compile") => {
                            format!("<{bde}ShowResponse><DataArea><compileResult><summary totalErrors=\"0\" totalWarnings=\"0\"/></compileResult></DataArea></{bde}ShowResponse>")
                        }
                        _ => {
                            format!("<{bde}Response><DataArea><{bde}><versionID>B61O_a_ext.1</versionID></{bde}></DataArea></{bde}Response>")
                        }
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

    (base_url, calls)
}

fn setup_mock_ws_and_act(ws: &std::path::Path, task: &str, proj: &str) -> std::path::PathBuf {
    let settings_dir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&settings_dir).unwrap();
    std::fs::write(
        settings_dir.join("com.infor.erpln.jca.connectivity.prefs"),
        "ActivationType1=http_oauth2\nCloudEnvironment1=MOCK_ENV\nCompany1=0\nConfigurationCount=2\nHostName1=https\\://unused.invalid/LN/webservice\nName1=ProjectServer\n",
    )
    .unwrap();

    let act = ws.join(format!("{task} [{proj}]"));
    std::fs::create_dir_all(act.join(".settings")).unwrap();
    std::fs::write(
        act.join(".project"),
        format!("<projectDescription><name>{task} [{proj}]</name></projectDescription>"),
    )
    .unwrap();
    AdminFile::new().save_to_path(&act.join(".admin")).unwrap();

    let mut bucket = PropertyBucket::new();
    bucket.set_property("ProjectName", proj, "", "");
    bucket.set_property("TaskName", task, "", "");
    bucket.set_property("Label", "uuid-pipe-1", "", "");
    bucket.set_property("ApplicationRelease", "B61O_a_ext", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", &format!("{proj}_dev"), "", "");
    bucket.save_to_path(&act.join(".settings/properties.index")).unwrap();
    act
}

#[tokio::test]
async fn test_cli_component_push_orders_dependencies_and_validates() {
    let (base_url, calls) = start_cli_subprocess_mock_jca().await;
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act = setup_mock_ws_and_act(ws, "task_push", "PROJ_PUSH");

    let spec_path = tmp.path().join("schema.yaml");
    std::fs::write(
        &spec_path,
        r#"
version_id: B61O_a_ext
application: PROJ_PUSH
labels:
  - name: txcmg.lbl1
    description: Test Label
domains:
  - name: txcmg.dmn1
    description: Test Domain
    native_datatype: 6
    length: 10
tables:
  - code: txcmg010
    description: Test Table
    has_dal: true
    fields:
      - name: txcmg010.idno
        domain: txcmg.dmn1
        is_primary_key: true
    indices:
      - id: "1"
        columns: [txcmg010.idno]
sessions:
  - code: txcmg0110m000
    description: Test Session
    main_table: txcmg010
"#,
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let out = tokio::process::Command::new(bin)
        .env("LN_WORKSPACE", ws)
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok")
        .args([
            "component",
            "--spec",
            spec_path.to_str().unwrap(),
            "--output-dir",
            act.to_str().unwrap(),
            "--push",
        ])
        .output()
        .await
        .expect("run skill-ln component --push");

    assert!(
        out.status.success(),
        "component --push failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let recorded = calls.lock().await.clone();
    let put_order: Vec<&str> = recorded
        .iter()
        .filter(|(_, m)| m == "Put")
        .map(|(b, _)| b.as_str())
        .collect();
    assert_eq!(
        put_order,
        vec!["DR_Label", "DR_Label", "DR_Label", "DR_Label", "DR_Label", "DR_Domain", "DR_Table", "DR_Controller"],
        "Expected dependency order Put sequence, got: {recorded:?}"
    );
    assert!(
        recorded.iter().any(|(b, m)| b == "DR_Label" && m == "DR_Create"),
        "Expected DR_Create on newly generated label: {recorded:?}"
    );

    // Single-component --push on label
    calls.lock().await.clear();
    let out_lbl = tokio::process::Command::new(bin)
        .env("LN_WORKSPACE", ws)
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok")
        .args([
            "label",
            "--code",
            "txcmg.lbl2",
            "--description",
            "Single Label",
            "--activity",
            act.to_str().unwrap(),
            "--push",
        ])
        .output()
        .await
        .expect("run skill-ln label --push");
    assert!(
        out_lbl.status.success(),
        "label --push failed:\n{}",
        String::from_utf8_lossy(&out_lbl.stderr)
    );
    let lbl_calls = calls.lock().await.clone();
    assert_eq!(
        lbl_calls,
        vec![
            ("DR_Label".to_string(), "DR_Create".to_string()),
            ("DR_Label".to_string(), "CheckOut".to_string()),
            ("DR_Label".to_string(), "Put".to_string()),
        ]
    );
}

#[tokio::test]
async fn test_cli_pipeline_executes_gen_sync_validate_put_compile_and_respects_flags() {
    let (base_url, calls) = start_cli_subprocess_mock_jca().await;
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act_skip = setup_mock_ws_and_act(ws, "task_skip", "PROJ_PIPE");

    let spec_path = tmp.path().join("pipe_schema.yaml");
    std::fs::write(
        &spec_path,
        r#"
version_id: B61O_a_ext
application: PROJ_PIPE
domains:
  - name: txcmg.dmn2
    description: Pipe Domain
    native_datatype: 6
    length: 8
tables:
  - code: txcmg020
    description: Pipe Table
    has_dal: true
    fields:
      - name: txcmg020.code
        domain: txcmg.dmn2
        is_primary_key: true
    indices:
      - id: "1"
        columns: [txcmg020.code]
sessions:
  - code: txcmg0220m000
    description: Pipe Session
    main_table: txcmg020
"#,
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_skill-ln");

    // 1. --skip-build: Generate -> SyncAdmin -> Validate only (zero JCA calls)
    let out_skip = tokio::process::Command::new(bin)
        .env("LN_WORKSPACE", ws)
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok")
        .args([
            "pipeline",
            "--spec",
            spec_path.to_str().unwrap(),
            "--output-dir",
            act_skip.to_str().unwrap(),
            "--skip-build",
        ])
        .output()
        .await
        .expect("run skill-ln pipeline --skip-build");
    assert!(
        out_skip.status.success(),
        "pipeline --skip-build failed:\n{}",
        String::from_utf8_lossy(&out_skip.stderr)
    );
    assert!(calls.lock().await.is_empty(), "--skip-build must not call JCA");
    assert!(act_skip.join("tx/table/cmg/txcmg020.tbl").is_file());

    // 2. Full pipeline with --auto-fix: Generate -> SyncAdmin -> Validate --fix -> Put --all-created -> Compile
    let act_full = setup_mock_ws_and_act(ws, "task_full", "PROJ_PIPE");
    let out_full = tokio::process::Command::new(bin)
        .env("LN_WORKSPACE", ws)
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok")
        .args([
            "pipeline",
            "--spec",
            spec_path.to_str().unwrap(),
            "--output-dir",
            act_full.to_str().unwrap(),
            "--auto-fix",
        ])
        .output()
        .await
        .expect("run skill-ln pipeline --auto-fix");
    assert!(
        out_full.status.success(),
        "pipeline --auto-fix failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out_full.stdout),
        String::from_utf8_lossy(&out_full.stderr)
    );

    let recorded = calls.lock().await.clone();
    let put_bdes: Vec<&str> = recorded
        .iter()
        .filter(|(_, m)| m == "Put")
        .map(|(b, _)| b.as_str())
        .collect();
    assert_eq!(
        put_bdes,
        vec!["DR_Label", "DR_Label", "DR_Label", "DR_Label", "DR_Domain", "DR_Table", "DR_Controller"],
        "Expected all created items Put in dependency order, got: {recorded:?}"
    );
    let compile_bdes: Vec<&str> = recorded
        .iter()
        .filter(|(_, m)| m == "Compile")
        .map(|(b, _)| b.as_str())
        .collect();
    assert_eq!(
        compile_bdes,
        vec!["DR_Table", "DR_Controller"],
        "Only compilable components (DAL table, session) must be compiled, got: {recorded:?}"
    );
}

#[tokio::test]
async fn test_cli_report_from_server_invokes_dr_report_generate() {
    let (base_url, calls) = start_cli_subprocess_mock_jca().await;
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act = setup_mock_ws_and_act(ws, "task_rpt", "PROJ_RPT");

    let bin = env!("CARGO_BIN_EXE_skill-ln");
    let out = tokio::process::Command::new(bin)
        .env("LN_WORKSPACE", ws)
        .env("LN_JCA_ENDPOINT", &base_url)
        .env("LN_ACCESS_TOKEN", "cli_tok")
        .args([
            "report",
            "--code",
            "txcmg04010100",
            "--table",
            "tcibd001",
            "--paper-width",
            "132",
            "--from-server",
            "--activity",
            act.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("run skill-ln report --from-server");

    assert!(
        out.status.success(),
        "report --from-server failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let recorded = calls.lock().await.clone();
    assert!(
        recorded.contains(&("DR_Report".to_string(), "Generate".to_string())),
        "Expected DR_Report.Generate call, got: {recorded:?}"
    );
    let rpt_file = act.join("tx/report/cmg/txcmg04010100.rpt");
    assert!(rpt_file.is_file(), "Server-generated .rpt must be written to disk");
    let admin = AdminFile::load_from_path(&act.join(".admin")).unwrap();
    assert!(admin.get("tx/report/cmg/txcmg04010100.rpt").is_some());
}

#[tokio::test]
async fn test_cli_ticket05_inspect_cdf_ext_and_targeted_validate_online() {
    let _env_guard = cli_env_lock().lock().await;
    let (base_url, calls) = start_cli_subprocess_mock_jca().await;
    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    let act = setup_mock_ws_and_act(ws, "task_t05", "PROJ_T05");

    std::fs::create_dir_all(act.join("tx/table/cmg")).unwrap();
    std::fs::write(
        act.join("tx/table/cmg/txcmg101.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg101</name><descriptionReference>tcgen.item</descriptionReference><Index><name>1</name><isPrimaryKey>true</isPrimaryKey><isUnique>true</isUnique><isActive>true</isActive><IndexColumn><column>item</column><position>1</position></IndexColumn></Index><Column><name>item</name><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype></datatype><descriptionReference>tcgen.item</descriptionReference></Column></DR_Table>"#,
    )
    .unwrap();

    std::env::set_var("LN_WORKSPACE", ws);
    std::env::set_var("LN_JCA_ENDPOINT", &base_url);
    std::env::set_var("LN_ACCESS_TOKEN", "cli_tok");

    // 1. get-component --inspect --with-cdf --json must not write .ln_dd_cache.json
    let cli_insp = Cli::parse_from([
        "skill-ln",
        "--no-daemon",
        "--workspace",
        ws.to_str().unwrap(),
        "get-component",
        "--type",
        "table",
        "--name",
        "tcibd001",
        "--inspect",
        "--with-cdf",
        "--json",
        "--project",
        "PROJ_T05",
    ]);
    execute_command_with_options(cli_insp.command, cli_insp.workspace, cli_insp.no_daemon)
        .await
        .expect("get-component --inspect --with-cdf --json");
    assert!(!ws.join(".ln_dd_cache.json").exists(), "inspect must not write .ln_dd_cache.json");
    assert!(
        calls.lock().await.contains(&("FglStudio".to_string(), "GetCDFFields".to_string())),
        "Expected FglStudio.GetCDFFields"
    );

    // 2. get-component --inspect --with-ext on session
    let cli_ext = Cli::parse_from([
        "skill-ln",
        "--no-daemon",
        "--workspace",
        ws.to_str().unwrap(),
        "get-component",
        "--type",
        "session",
        "--name",
        "txcmg1101m000",
        "--inspect",
        "--with-ext",
        "--project",
        "PROJ_T05",
    ]);
    execute_command_with_options(cli_ext.command, cli_ext.workspace, cli_ext.no_daemon)
        .await
        .expect("get-component --inspect --with-ext");
    assert!(!ws.join(".ln_dd_cache.json").exists(), "inspect --with-ext must not write .ln_dd_cache.json");
    {
        let c = calls.lock().await;
        assert!(c.contains(&("FglStudio".to_string(), "GetExtFormFields".to_string())), "Expected FglStudio.GetExtFormFields");
        assert!(c.contains(&("FglStudio".to_string(), "GetExtCustomFormCommands".to_string())), "Expected FglStudio.GetExtCustomFormCommands");
    }

    // 3. validate --online --no-cache --check-tiv --check-permissions
    calls.lock().await.clear();
    let cli_val = Cli::parse_from([
        "skill-ln",
        "--no-daemon",
        "validate",
        act.to_str().unwrap(),
        "--online",
        "--no-cache",
        "--check-tiv",
        "--check-permissions",
    ]);
    let _ = execute_command_with_options(cli_val.command, cli_val.workspace, cli_val.no_daemon).await;

    std::env::remove_var("LN_WORKSPACE");
    std::env::remove_var("LN_JCA_ENDPOINT");
    std::env::remove_var("LN_ACCESS_TOKEN");

    let recorded = calls.lock().await.clone();
    assert!(
        recorded.contains(&("FglStudio".to_string(), "GetComponentDetails".to_string())),
        "Expected FglStudio.GetComponentDetails, got: {recorded:?}"
    );
    assert!(
        recorded.contains(&("FglStudio".to_string(), "getMaxTiv".to_string())),
        "Expected FglStudio.getMaxTiv, got: {recorded:?}"
    );
    assert!(
        recorded.contains(&("FglStudio".to_string(), "hasPermissionForComponent".to_string())),
        "Expected FglStudio.hasPermissionForComponent, got: {recorded:?}"
    );
}

#[tokio::test]
async fn test_cli_vsc_subcommands_and_confirm_gate() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let seen: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_c = seen.clone();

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
                "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string()
            } else if req_line.contains("method=bdecall") {
                seen_c.lock().await.push((method.clone(), req.clone()));
                match method.as_str() {
                    "isVSCEnabled" => "<VSCShowResponse><DataArea><isVSCEnabled>true</isVSCEnabled></DataArea></VSCShowResponse>".to_string(),
                    "List" => "<VSCListResponse><DataArea><VSC warningID=\"W9\" messageID=\"VSC0009\" componentName=\"txabc001\" componentType=\"table\">Msg</VSC></DataArea></VSCListResponse>".to_string(),
                    "getVSCMessageHelp" => "<VSCShowResponse><DataArea><VSC><helpText>Help text</helpText></VSC></DataArea></VSCShowResponse>".to_string(),
                    "AcceptWarning" | "DeclineWarning" => "<VSCShowResponse><DataArea><Ok/></DataArea></VSCShowResponse>".to_string(),
                    _ => "<Ok/>".to_string(),
                }
            } else {
                "<Ok/>".to_string()
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    std::fs::create_dir_all(ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings")).unwrap();
    let act = ws.join("TASK_V [PROJ_V]");
    std::fs::create_dir_all(act.join(".settings")).unwrap();
    std::fs::write(act.join(".project"), "<projectDescription><name>TASK_V [PROJ_V]</name></projectDescription>").unwrap();
    std::fs::write(act.join(".settings/properties.index"), "TaskName=TASK_V\nDevelopmentTimeRepositoryAddress=PROJ_V_dev\n").unwrap();
    let act_s = act.to_str().unwrap();

    // Tier 3 gate without --confirm fails before touching network
    let cli_gate = Cli::parse_from([
        "skill-ln", "--no-daemon", "vsc", "accept", "--warning-id", "W9", "--reason", "Ok", "--activity", act_s,
    ]);
    let gate_err = execute_command_with_options(cli_gate.command, cli_gate.workspace, cli_gate.no_daemon)
        .await
        .unwrap_err();
    assert!(gate_err.to_string().contains("SAFETY_GATE_TIER3"), "Got: {gate_err}");
    assert!(seen.lock().await.is_empty());

    let _env_guard = cli_env_lock().lock().await;
    std::env::set_var("LN_WORKSPACE", ws);
    std::env::set_var("LN_JCA_ENDPOINT", &base_url);
    std::env::set_var("LN_ACCESS_TOKEN", "cli_vsc_tok");

    for args in [
        vec!["skill-ln", "--no-daemon", "vsc", "check", "--activity", act_s, "--json"],
        vec!["skill-ln", "--no-daemon", "vsc", "list", "--type", "table", "--name", "txabc001", "--activity", act_s, "--json"],
        vec!["skill-ln", "--no-daemon", "vsc", "help", "--message-id", "VSC0009", "--activity", act_s, "--json"],
        vec!["skill-ln", "--no-daemon", "vsc", "accept", "--warning-id", "W9", "--reason", "Approved", "--confirm", "--activity", act_s, "--json"],
        vec!["skill-ln", "--no-daemon", "vsc", "decline", "--warning-id", "W9", "--confirm", "--activity", act_s, "--json"],
    ] {
        let cli = Cli::parse_from(args);
        execute_command_with_options(cli.command, cli.workspace, cli.no_daemon)
            .await
            .unwrap();
    }

    std::env::remove_var("LN_WORKSPACE");
    std::env::remove_var("LN_JCA_ENDPOINT");
    std::env::remove_var("LN_ACCESS_TOKEN");

    let recorded = seen.lock().await.clone();
    assert_eq!(
        recorded.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
        vec!["isVSCEnabled", "List", "getVSCMessageHelp", "AcceptWarning", "DeclineWarning"]
    );
    assert!(recorded[3].1.contains("<acceptionReason>Approved</acceptionReason>"));
}

#[tokio::test]
async fn test_cli_checkin_component_and_activity_check_vsc_flag() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_c = seen.clone();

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
            } else if req_line.contains("method=bdecall") {
                let bde = req_line.split("bdename=").nth(1).and_then(|s| s.split(['&', ' ']).next()).unwrap_or("");
                let m = req_line.split("bdemethod=").nth(1).and_then(|s| s.split(['&', ' ']).next()).unwrap_or("");
                seen_c.lock().await.push(format!("{bde}.{m}"));
                if bde == "VSC" && m == "executeVSC" {
                    "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string()
                } else {
                    "<DR_TableResponse><DataArea><DR_Table><name>txabc401</name><versionID>B61O_a_ext.2</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                }
            } else {
                "<Ok/>".to_string()
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let tmp = tempdir().unwrap();
    let ws = tmp.path();
    std::fs::create_dir_all(ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings")).unwrap();
    let act = ws.join("TASK_CKI [PROJ_CK]");
    let tbl1 = act.join("tx/table/abc/txabc401.tbl");
    let tbl2 = act.join("tx/table/abc/txabc402.tbl");
    std::fs::create_dir_all(tbl1.parent().unwrap()).unwrap();
    std::fs::create_dir_all(act.join(".settings")).unwrap();
    std::fs::write(act.join(".project"), "<projectDescription><name>TASK_CKI [PROJ_CK]</name></projectDescription>").unwrap();
    std::fs::write(act.join(".settings/properties.index"), "TaskName=TASK_CKI\nDevelopmentTimeRepositoryAddress=PROJ_CK_dev\n").unwrap();
    std::fs::write(&tbl1, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc401</name><Version/></DR_Table>").unwrap();
    std::fs::write(&tbl2, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc402</name><Version/></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc401.tbl");
    admin.after_checkout("tx/table/abc/txabc402.tbl");
    admin.save_to_path(&act.join(".admin")).unwrap();

    let act_s = act.to_str().unwrap();
    let _env_guard = cli_env_lock().lock().await;
    std::env::set_var("LN_WORKSPACE", ws);
    std::env::set_var("LN_JCA_ENDPOINT", &base_url);
    std::env::set_var("LN_ACCESS_TOKEN", "cli_cki_tok");

    let cli1 = Cli::parse_from([
        "skill-ln", "--no-daemon", "checkin-component", "--type", "table", "--name", "txabc401", "--activity", act_s, "--project", "PROJ_CK", "--check-vsc",
    ]);
    execute_command_with_options(cli1.command, cli1.workspace, cli1.no_daemon).await.unwrap();

    let cli2 = Cli::parse_from([
        "skill-ln", "--no-daemon", "checkin-activity", "--activity", act_s, "--project", "PROJ_CK", "--check-vsc",
    ]);
    execute_command_with_options(cli2.command, cli2.workspace, cli2.no_daemon).await.unwrap();

    std::env::remove_var("LN_WORKSPACE");
    std::env::remove_var("LN_JCA_ENDPOINT");
    std::env::remove_var("LN_ACCESS_TOKEN");

    let log = seen.lock().await.clone();
    assert_eq!(
        log,
        vec![
            "VSC.executeVSC".to_string(),
            "DR_Table.CheckIn".to_string(),
            "VSC.executeVSC".to_string(),
            "DR_Table.CheckIn".to_string(),
        ]
    );
}
