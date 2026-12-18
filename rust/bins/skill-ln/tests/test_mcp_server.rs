use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use ln_eclipse_compat::admin::AdminFile;
use ln_model::path_resolver::resolve_tde_relative_path;
use skill_ln::mcp::{
    execute_tool, handle_jsonrpc_request, list_registered_tools,
    JsonRpcRequest,
};

#[tokio::test]
async fn test_mcp_initialize_and_ping() {
    let init_req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(1)),
        method: "initialize".to_string(),
        params: Some(json!({
            "protocolVersion": "2024-11-05",
            "clientInfo": {"name": "test-client", "version": "1.0.0"}
        })),
    };

    let res = handle_jsonrpc_request(init_req).await.expect("initialize must return response");
    assert_eq!(res.jsonrpc, "2.0");
    assert_eq!(res.id, Some(json!(1)));
    let result = res.result.expect("result must be present");
    assert_eq!(result["serverInfo"]["name"], "infor-ln-studio-mcp");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));

    let ping_req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(2)),
        method: "ping".to_string(),
        params: None,
    };
    let res_ping = handle_jsonrpc_request(ping_req).await.expect("ping must return response");
    assert_eq!(res_ping.id, Some(json!(2)));
    assert_eq!(res_ping.result, Some(json!({})));
}

#[test]
fn test_mcp_tools_list_schema_and_count() {
    let tools = list_registered_tools();
    assert_eq!(tools.len(), 34, "Must expose exactly 34 MCP tools");

    let expected_tools = [
        "ln_list_environments",
        "ln_login",
        "ln_connect",
        "ln_explore_projects",
        "ln_explore_activities",
        "ln_explore_components",
        "ln_create_activity",
        "ln_clean_activity",
        "ln_get_component",
        "ln_sync_reference",
        "ln_checkout_component",
        "ln_uncheckout_component",
        "ln_put_component",
        "ln_compile_component",
        "ln_save_component",
        "ln_checkin_component",
        "ln_checkout_activity",
        "ln_checkin_activity",
        "ln_create_component",
        "ln_clone_component",
        "ln_validate_activity",
        "ln_deploy_test",
        "ln_prepare_end_activity",
        "ln_sync_activity",
        "ln_end_activity",
        "ln_vsc",
        "ln_project_activity",
        "ln_code_intelligence",
        "ln_version_diff",
        "ln_adhoc_compile",
        "ln_fn_search",
        "ln_doc_search",
        "ln_doc_read",
        "ln_audit_4gl",
    ];

    let names: Vec<String> = tools
        .iter()
        .filter_map(|t| t["name"].as_str().map(|s| s.to_string()))
        .collect();

    for et in expected_tools {
        assert!(names.contains(&et.to_string()), "Tool '{}' missing from registry", et);
    }
}

#[tokio::test]
async fn test_mcp_execute_tools_parity_and_envelope() {
    // 1. ln_list_environments
    let res = execute_tool("ln_list_environments", &json!({})).await;
    assert_eq!(res["isError"], false);
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("workspaces"));

    // 1b. ln_put_component, ln_compile_component & ln_save_component (mock + ADR 0006 block)
    let res_put = execute_tool("ln_put_component", &json!({"type": "library", "name": "txlib001", "activity": ".", "mock": true})).await;
    assert_eq!(res_put["isError"], false);
    let res_comp = execute_tool("ln_compile_component", &json!({"type": "library", "name": "txlib001", "activity": ".", "mock": true})).await;
    assert_eq!(res_comp["isError"], false);
    let res_save = execute_tool("ln_save_component", &json!({"type": "library", "name": "txlib001", "activity": ".", "mock": true})).await;
    assert_eq!(res_save["isError"], false);
    let res_save_ext = execute_tool("ln_save_component", &json!({"type": "library", "name": "txesttcibd001", "activity": ".", "mock": true})).await;
    assert_eq!(res_save_ext["isError"], true);
    assert!(res_save_ext["content"][0]["text"].as_str().unwrap().contains("GET_ONLY_EXTENSION"));

    // 2. ln_explore_projects
    let res = execute_tool("ln_explore_projects", &json!({"mock": true})).await;
    assert_eq!(res["isError"], false);
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("EXTce01107"));

    // 3. ln_checkout_component (Standard component -> success)
    let res = execute_tool("ln_checkout_component", &json!({
        "type": "table",
        "name": "ttadv300",
        "activity": "act1",
        "project": "EXTce01107",
        "mock": true
    })).await;
    assert_eq!(res["isError"], false);
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("checked_out"));

    // 4. ln_checkout_component (Extension Modeler tx* component -> ReadOnlyComponentError)
    let res_ext = execute_tool("ln_checkout_component", &json!({
        "type": "library",
        "name": "txesssli2620m0",
        "activity": "act1",
        "project": "EXTce01107",
        "mock": true
    })).await;
    assert_eq!(res_ext["isError"], true);
    let text = res_ext["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("ReadOnlyComponentError"), "Expected ReadOnlyComponentError, got: {}", text);

    // 5. ln_end_activity (Hard blocked -> PreCommitBoundaryError)
    let res_end = execute_tool("ln_end_activity", &json!({
        "activity": "act1",
        "project": "EXTce01107"
    })).await;
    assert_eq!(res_end["isError"], true);
    let text = res_end["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("PreCommitBoundaryError"), "Expected PreCommitBoundaryError, got: {}", text);

    // 6. ln_adhoc_compile
    let res = execute_tool("ln_adhoc_compile", &json!({
        "package_code": "tx",
        "source_code": "function extern void test() { }",
        "mock": true
    })).await;
    assert_eq!(res["isError"], false);
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("compiled"));

    // 7. ln_sync_activity
    let res_sync = execute_tool("ln_sync_activity", &json!({
        "activity": "act1",
        "project": "EXTce01107",
        "mock": true
    })).await;
    assert_eq!(res_sync["isError"], false, "ln_sync_activity failed: {:?}", res_sync);
    let sync_text = res_sync["content"][0]["text"].as_str().unwrap();
    assert!(sync_text.contains("refreshed_count"));
}

#[tokio::test]
async fn test_mcp_create_component_all_12_types_canonical_paths() {
    let dir = tempfile::tempdir().unwrap();
    let act_dir = dir.path().join("dev_act1 [EXTce01108]");
    std::fs::create_dir_all(&act_dir).unwrap();
    std::fs::write(
        act_dir.join(".project"),
        "<projectDescription><name>dev_act1 [EXTce01108]</name></projectDescription>",
    )
    .unwrap();
    AdminFile::default().save_to_path(&act_dir.join(".admin")).unwrap();

    let cases = [
        ("table", "txcmg0001", "tbl"),
        ("session", "txcmg0100m000", "ses"),
        ("domain", "txcmg.dmn1", "dmn"),
        ("library", "txcmg0001lib", "lib"),
        ("menu", "txcmg0001m00", "mnu"),
        ("label", "txcmg0001lbl", "lbl"),
        ("message", "txcmg0001msg", "msg"),
        ("question", "txcmg0001qst", "qst"),
        ("function", "itxcmg0001fn", "fnc"),
        ("additional", "txcmgadd01", "add"),
        ("report", "rtxcmg010011000", "rpt"),
        ("businessobject", "txcmgbod01", "bus"),
    ];

    for (ctype, code, ext) in cases {
        let res = execute_tool(
            "ln_create_component",
            &json!({
                "type": ctype,
                "code": code,
                "description": format!("MCP created {}", code),
                "activity": act_dir.to_string_lossy()
            }),
        )
        .await;
        assert_eq!(
            res["isError"], false,
            "ln_create_component failed for {}: {:?}",
            ctype, res
        );

        let expected_rel = resolve_tde_relative_path(ctype, code, ext).unwrap();
        let full = act_dir.join(&expected_rel);
        assert!(
            full.exists(),
            "Expected canonical path {} for {} ({:?})",
            full.display(),
            ctype,
            res
        );

        let content = std::fs::read_to_string(&full).unwrap();
        assert!(
            content.contains("<?xml") || content.contains("<root>"),
            "Expected valid Single-XML content for {}, got: {}",
            ctype,
            content
        );
        for forbidden in [
            "<DR_Message name=",
            "<DR_Question name=",
            "<DR_Function name=",
            "<DR_Additional name=",
            "<DR_Report name=",
        ] {
            assert!(
                !content.contains(forbidden),
                "Found forbidden attribute stub {} in {}",
                forbidden,
                ctype
            );
        }

        let admin = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
        let norm = expected_rel.to_string_lossy().replace('\\', "/");
        assert!(
            admin.get(&norm).is_some(),
            "Missing {} in .admin after creating {}",
            norm,
            ctype
        );
    }

    for legacy_dir in ["messages", "questions", "functions", "additional", "reports"] {
        assert!(
            !act_dir.join(legacy_dir).exists(),
            "Legacy plural directory '{}' must never be created",
            legacy_dir
        );
    }
}

#[derive(Default)]
struct McpMockJcaState {
    next_conid: usize,
    bde_calls: Vec<String>,
    non_numeric_conid_seen: bool,
    disconnects: usize,
}

fn form_decode(input: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in input.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let dec = |s: &str| {
                let s = s.replace('+', " ");
                let mut out = String::new();
                let mut chars = s.bytes().peekable();
                while let Some(b) = chars.next() {
                    if b == b'%' {
                        let h1 = chars.next().unwrap_or(b'0');
                        let h2 = chars.next().unwrap_or(b'0');
                        if let Ok(val) = u8::from_str_radix(&format!("{}{}", h1 as char, h2 as char), 16) {
                            out.push(val as char);
                        }
                    } else {
                        out.push(b as char);
                    }
                }
                out
            };
            map.insert(dec(k), dec(v));
        }
    }
    map
}

async fn start_mcp_mock_jca() -> (String, Arc<Mutex<McpMockJcaState>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(Mutex::new(McpMockJcaState::default()));
    let state_clone = state.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let st = state_clone.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]);
                let req_line = raw.lines().next().unwrap_or("");
                let query = req_line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|u| u.split_once('?').map(|(_, q)| q))
                    .unwrap_or("");
                let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
                let mut params = form_decode(query);
                params.extend(form_decode(body));
                let method = params.get("method").map(String::as_str).unwrap_or("");

                let (status, resp_xml) = match method {
                    "ping" => ("200 OK", "pong".to_string()),
                    "connect" | "share" => {
                        let mut s = st.lock().unwrap();
                        let id = s.next_conid;
                        s.next_conid += 1;
                        (
                            "200 OK",
                            format!("<ConnectResponse><SessionID>mcp_s</SessionID><conid>{id}</conid></ConnectResponse>"),
                        )
                    }
                    "disconnect" => {
                        st.lock().unwrap().disconnects += 1;
                        ("200 OK", "<DisconnectResponse/>".to_string())
                    }
                    "bdecall" => {
                        let conid = params.get("conid").cloned().unwrap_or_default();
                        let bde = params.get("bdename").cloned().unwrap_or_default();
                        let bde_m = params.get("bdemethod").cloned().unwrap_or_default();
                        let mut s = st.lock().unwrap();
                        if conid.is_empty() || !conid.chars().all(|c| c.is_ascii_digit()) {
                            s.non_numeric_conid_seen = true;
                            (
                                "500 Internal Server Error",
                                "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>".to_string(),
                            )
                        } else {
                            s.bde_calls.push(format!("{}.{}", bde, bde_m));
                            let xml = match (bde.as_str(), bde_m.as_str()) {
                                ("SoftwareProject", "List") => "<SoftwareProjectListResponse><DataArea><SoftwareProject><projectName>LIVE_PROJ_88</projectName><projectDescription>Live Stateful Project</projectDescription><projectStatus>active</projectStatus><typeOfProject>standard</typeOfProject><Task><taskName>LIVE_TASK_99</taskName><taskStatus>opened</taskStatus><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo></Task></SoftwareProject></DataArea></SoftwareProjectListResponse>".to_string(),
                                ("SoftwareProject_V2", "Show") => "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>LIVE_PROJ_88</projectName><projectDescription>Live Stateful Project</projectDescription><projectVersionID>B61O_a_ext</projectVersionID><developmentEnvironment>DEV</developmentEnvironment><developmentRepositoryAddress>LIVE_PROJ_88_dev</developmentRepositoryAddress><runtimeRepositoryAddress>LIVE_PROJ_88_rt</runtimeRepositoryAddress><integrationWithPMC>false</integrationWithPMC><Package>tx</Package><Task><taskName>LIVE_TASK_99</taskName><labelUUID>uuid-lbl-99</labelUUID><taskUUID>uuid-tsk-99</taskUUID><taskVersionID>1</taskVersionID><taskDescription>Live Task</taskDescription><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo><taskStatus>opened</taskStatus><taskSeverity>medium</taskSeverity><functionalChange>no</functionalChange></Task></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string(),
                                ("StudioComponent", "GetProjectSource") | ("StudioComponent", "GetActivitySource") => "<StudioComponentResponse><DataArea><DR_Table xmlns=\"http://www.infor.com/businessline/application/dr\" version=\"1.0\"><description>Item</description><name>tcibd001</name><Column><name>item</name></Column><Source><expression><![CDATA[function extern void dummy() {}]]></expression></Source></DR_Table></DataArea></StudioComponentResponse>".to_string(),
                                ("FglStudio", "compileSource") => "<FglStudioResponse><DataArea><compileResult><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></FglStudioResponse>".to_string(),
                                (_, "Compile") => format!("<{bde}ShowResponse><DataArea><compileResult rootFileName=\"ptxlib01\"><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></{bde}ShowResponse>"),
                                (_, "GetRevisions") => "<FglStudioResponse><DataArea><revisions><revision number=\"7\" versionID=\"B61O_a_ext\" date=\"2026-01-01\" time=\"00:00:00\" author=\"dev\" comment=\"Live rev\" task=\"LIVE_TASK_99\"/></revisions></DataArea></FglStudioResponse>".to_string(),
                                ("VSC", "isVSCEnabled") => "<VSCShowResponse><DataArea><isVSCEnabled>true</isVSCEnabled></DataArea></VSCShowResponse>".to_string(),
                                ("VSC", "List") => "<VSCListResponse><DataArea><VSC warningID=\"W10\" messageID=\"VSC001\" componentName=\"txabc001\" componentType=\"table\">Warning text</VSC></DataArea></VSCListResponse>".to_string(),
                                ("VSC", "getVSCMessageHelp") => "<VSCShowResponse><DataArea><VSC><helpText>Help for VSC001</helpText></VSC></DataArea></VSCShowResponse>".to_string(),
                                _ => format!("<{}Response><DataArea><Ok/></DataArea></{}Response>", bde, bde),
                            };
                            ("200 OK", xml)
                        }
                    }
                    "show" => ("200 OK", "<show><ok>true</ok></show>".to_string()),
                    _ => ("200 OK", "<ok>true</ok>".to_string()),
                };

                let reply = format!(
                    "HTTP/1.1 {}\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    resp_xml.len(),
                    resp_xml
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    (format!("http://{}", addr), state)
}

#[tokio::test]
async fn test_mcp_tools_against_stateful_mock_jca_server() {
    let (endpoint, state) = start_mcp_mock_jca().await;
    let dir = tempfile::tempdir().unwrap();
    let act_dir = dir.path().join("live_act [LIVE_PROJ_88]");
    std::fs::create_dir_all(&act_dir).unwrap();
    std::fs::write(
        act_dir.join(".project"),
        "<projectDescription><name>live_act [LIVE_PROJ_88]</name></projectDescription>",
    )
    .unwrap();

    // 1. ln_connect
    let res = execute_tool(
        "ln_connect",
        &json!({
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_connect failed: {:?}", res);

    // 2. ln_explore_projects (NO mock flag -> hits stateful JCA server)
    let res = execute_tool(
        "ln_explore_projects",
        &json!({
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_explore_projects failed: {:?}", res);
    let txt = res["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("LIVE_PROJ_88"), "Expected LIVE_PROJ_88 from live mock JCA, got: {}", txt);

    // 3. ln_explore_activities
    let res = execute_tool(
        "ln_explore_activities",
        &json!({
            "project": "LIVE_PROJ_88",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_explore_activities failed: {:?}", res);
    let txt = res["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("LIVE_TASK_99"), "Expected LIVE_TASK_99, got: {}", txt);

    // 4. ln_adhoc_compile
    let res = execute_tool(
        "ln_adhoc_compile",
        &json!({
            "package_code": "tx",
            "source_code": "function extern void ok() {}",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_adhoc_compile failed: {:?}", res);

    // 5. ln_version_diff (list_revisions)
    let res = execute_tool(
        "ln_version_diff",
        &json!({
            "action": "list_revisions",
            "comp_type": "table",
            "comp_name": "tcibd001",
            "project": "LIVE_PROJ_88",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_version_diff failed: {:?}", res);

    {
        let st = state.lock().unwrap();
        assert!(!st.non_numeric_conid_seen, "JCA server rejected non-numeric conid");
        assert!(st.bde_calls.iter().any(|b| b == "SoftwareProject.List"));
        assert!(st.bde_calls.iter().any(|b| b == "FglStudio.compileSource"));
        assert!(st.disconnects >= 1, "Expected cleanup disconnect calls");
    }

    // 6. ln_save_component against stateful mock JCA server
    std::fs::create_dir_all(act_dir.join("tx/library/cmg")).unwrap();
    let lib_file = act_dir.join("tx/library/cmg/txcmglib01.lib");
    std::fs::write(
        &lib_file,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Module><name>txcmglib01</name><Source><expression><![CDATA[function extern void ok() {}]]></expression></Source></DR_Module>",
    )
    .unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/library/cmg/txcmglib01.lib");
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    let res_save = execute_tool(
        "ln_save_component",
        &json!({
            "type": "library",
            "name": "txcmglib01",
            "activity": act_dir.to_string_lossy(),
            "project": "LIVE_PROJ_88",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_save["isError"], false, "ln_save_component failed: {:?}", res_save);
    let save_txt = res_save["content"][0]["text"].as_str().unwrap();
    assert!(save_txt.contains("editor_save_batch_nr"));
}

#[test]
fn test_mcp_stdio_child_process_roundtrip() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_skill-ln"))
        .arg("mcp-stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn skill-ln mcp-stdio");

    let reqs = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"roundtrip","version":"1.0"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ln_list_environments","arguments":{}}}"#,
        "\n"
    );

    {
        let stdin = child.stdin.as_mut().unwrap();
        stdin.write_all(reqs.as_bytes()).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "mcp-stdio exited non-zero: {}", String::from_utf8_lossy(&output.stderr));

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<serde_json::Value> = stdout_str
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("valid json-rpc response line"))
        .collect();
    assert_eq!(lines.len(), 3, "Expected 3 responses, got: {}", stdout_str);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "infor-ln-studio-mcp");
    assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 34);
    assert_eq!(lines[2]["result"]["isError"], false);
}

#[test]
fn test_export_mcp_schema_matches_tools_list_and_typed_schemas() {
    let out = Command::new(env!("CARGO_BIN_EXE_skill-ln"))
        .arg("export-mcp-schema")
        .output()
        .expect("Failed to execute skill-ln export-mcp-schema");
    assert!(
        out.status.success(),
        "export-mcp-schema failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let manifest: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("export-mcp-schema must emit valid JSON");
    assert_eq!(manifest["tool_count"], 34);
    let exported_tools = manifest["tools"].as_array().expect("tools must be array");
    assert_eq!(exported_tools.len(), 34);

    let in_proc_tools = list_registered_tools();
    assert_eq!(exported_tools, &in_proc_tools);

    for tool in exported_tools {
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "Tool {} schema must be object", tool["name"]);
        assert!(schema["properties"].is_object(), "Tool {} schema missing properties", tool["name"]);
        assert!(schema.get("$schema").is_none(), "Tool {} should not embed $schema", tool["name"]);
    }
}

#[tokio::test]
async fn test_mcp_typed_schemars_validation_rejects_invalid_payloads() {
    // 1. Missing required field `project` on ln_explore_activities
    let missing_req = execute_tool("ln_explore_activities", &json!({})).await;
    assert_eq!(missing_req["isError"], true);
    let msg = missing_req["content"][0]["text"].as_str().unwrap();
    assert!(msg.contains("Invalid arguments"), "Got: {msg}");

    // 2. Wrong field type (`mock` as string instead of bool)
    let wrong_type = execute_tool("ln_explore_projects", &json!({"mock": "not-a-bool"})).await;
    assert_eq!(wrong_type["isError"], true);
    assert!(wrong_type["content"][0]["text"].as_str().unwrap().contains("Invalid arguments"));

    // 3. Invalid enum variant (`mode` on ln_deploy_test)
    let bad_enum = execute_tool(
        "ln_deploy_test",
        &json!({"type": "table", "name": "txcmg001", "activity": ".", "mode": "invalid-mode"}),
    )
    .await;
    assert_eq!(bad_enum["isError"], true);
    assert!(bad_enum["content"][0]["text"].as_str().unwrap().contains("Invalid arguments"));
}

#[tokio::test]
async fn test_mcp_kb_and_audit_tools() {
    // 1. ln_fn_search
    let fn_res = execute_tool("ln_fn_search", &json!({"query": "seq.open", "limit": 5})).await;
    assert_eq!(fn_res["isError"], false);
    assert!(fn_res["content"][0]["text"].as_str().unwrap().contains("seq.open"));

    // 2. ln_doc_search
    let doc_res = execute_tool("ln_doc_search", &json!({"query": "seq.open", "limit": 3})).await;
    assert_eq!(doc_res["isError"], false);
    let doc_txt = doc_res["content"][0]["text"].as_str().unwrap();
    assert!(doc_txt.contains("seq.open"), "Got: {doc_txt}");

    // 3. ln_doc_read
    let parsed: serde_json::Value = serde_json::from_str(doc_txt).unwrap();
    let first_path = parsed["result"]["results"][0]["rel_path"].as_str().unwrap();
    let read_res = execute_tool(
        "ln_doc_read",
        &json!({"path": first_path, "start_line": 1, "end_line": 10}),
    )
    .await;
    assert_eq!(read_res["isError"], false, "Got: {:?}", read_res);

    // 4. ln_audit_4gl
    let td = tempfile::tempdir().unwrap();
    let cln = td.path().join("sample_ok.cln");
    std::fs::write(&cln, "declaration:\n\tlong\tg.ok\n").unwrap();
    let audit_res = execute_tool(
        "ln_audit_4gl",
        &json!({"path": cln.to_string_lossy(), "mode": "general"}),
    )
    .await;
    assert_eq!(audit_res["isError"], false);
    assert!(audit_res["content"][0]["text"].as_str().unwrap().contains("\"passed\": true"));
}

#[tokio::test]
async fn test_mcp_stdio_session_pool_reuses_conid_hot_swaps_token_and_disconnects_on_eof() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use tokio::io::{AsyncBufReadExt, BufReader};
    use skill_ln::mcp::run_stdio_server_with_io;

    #[derive(Default)]
    struct PoolMockState {
        connect_calls: usize,
        share_calls: usize,
        disconnect_calls: usize,
        bde_records: Vec<(String, String, String, String)>,
    }

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let endpoint = format!("http://{addr}");

    let state = Arc::new(Mutex::new(PoolMockState::default()));
    let expire_next = Arc::new(AtomicBool::new(false));
    let next_conid = Arc::new(AtomicUsize::new(10));

    let st_bg = state.clone();
    let exp_bg = expire_next.clone();
    let cid_bg = next_conid.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let st = st_bg.clone();
            let exp = exp_bg.clone();
            let cid_gen = cid_bg.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
                let query = req_line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|u| u.split_once('?').map(|(_, q)| q))
                    .unwrap_or("");
                let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
                let mut params = form_decode(query);
                params.extend(form_decode(body));
                let method = params.get("method").map(String::as_str).unwrap_or("");

                let auth_hdr = raw
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let cookie_hdr = raw
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("cookie:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();

                let (status, extra_hdr, resp_xml) = match method {
                    "connect" => {
                        let mut s = st.lock().unwrap();
                        s.connect_calls += 1;
                        let gen = s.connect_calls;
                        let id = cid_gen.fetch_add(1, Ordering::SeqCst);
                        (
                            "200 OK",
                            format!("Set-Cookie: JSESSIONID=pool_cookie_{gen}; Path=/\r\n"),
                            format!("<ConnectResponse><SessionID>s{gen}</SessionID><conid>{id}</conid><version>1</version></ConnectResponse>"),
                        )
                    }
                    "share" => {
                        let mut s = st.lock().unwrap();
                        s.share_calls += 1;
                        let id = cid_gen.fetch_add(1, Ordering::SeqCst);
                        (
                            "200 OK",
                            String::new(),
                            format!("<ConnectResponse><SessionID>sh</SessionID><conid>{id}</conid><version>1</version></ConnectResponse>"),
                        )
                    }
                    "disconnect" => {
                        st.lock().unwrap().disconnect_calls += 1;
                        ("200 OK", String::new(), "<DisconnectResponse/>".to_string())
                    }
                    "bdecall" => {
                        if exp.swap(false, Ordering::SeqCst) {
                            (
                                "500 Internal Server Error",
                                String::new(),
                                "<error><message>Session expired</message></error>".to_string(),
                            )
                        } else {
                            let bde = params.get("bdename").cloned().unwrap_or_default();
                            let bde_m = params.get("bdemethod").cloned().unwrap_or_default();
                            let conid = params.get("conid").cloned().unwrap_or_default();
                            st.lock().unwrap().bde_records.push((
                                format!("{bde}.{bde_m}"),
                                conid,
                                cookie_hdr,
                                auth_hdr,
                            ));
                            let xml = match (bde.as_str(), bde_m.as_str()) {
                                ("SoftwareProject", "List") => "<SoftwareProjectListResponse><DataArea><SoftwareProject><projectName>POOL_PROJ</projectName><projectDescription>Pool</projectDescription><projectStatus>active</projectStatus><typeOfProject>standard</typeOfProject><Task><taskName>POOL_TASK</taskName><taskStatus>opened</taskStatus><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo></Task></SoftwareProject></DataArea></SoftwareProjectListResponse>".to_string(),
                                ("SoftwareProject_V2", "Show") => "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>POOL_PROJ</projectName><projectDescription>Pool</projectDescription><projectVersionID>B61O_a_ext</projectVersionID><developmentEnvironment>DEV</developmentEnvironment><developmentRepositoryAddress>POOL_PROJ_dev</developmentRepositoryAddress><runtimeRepositoryAddress>POOL_PROJ_rt</runtimeRepositoryAddress><integrationWithPMC>false</integrationWithPMC><Package>tx</Package><Task><taskName>POOL_TASK</taskName><labelUUID>uuid-1</labelUUID><taskUUID>uuid-2</taskUUID><taskVersionID>1</taskVersionID><taskDescription>Pool Task</taskDescription><typeOfTask>feature</typeOfTask><assignedTo>u</assignedTo><taskStatus>opened</taskStatus><taskSeverity>medium</taskSeverity><functionalChange>no</functionalChange></Task></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string(),
                                ("FglStudio", "compileSource") => "<FglStudioResponse><DataArea><compileResult><summary numberOfErrors=\"0\" numberOfWarnings=\"0\"/></compileResult></DataArea></FglStudioResponse>".to_string(),
                                _ => format!("<{bde}Response><DataArea><Ok/></DataArea></{bde}Response>"),
                            };
                            ("200 OK", String::new(), xml)
                        }
                    }
                    _ => ("200 OK", String::new(), "<Ok/>".to_string()),
                };

                let reply = format!(
                    "HTTP/1.1 {status}\r\n{extra_hdr}Content-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_xml}",
                    resp_xml.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    let ws_dir = tempfile::tempdir().unwrap();
    let ws_str = ws_dir.path().to_string_lossy().to_string();

    let (client_in, server_in) = tokio::io::duplex(65536);
    let (server_out, client_out) = tokio::io::duplex(65536);

    let server_task = tokio::spawn(async move {
        run_stdio_server_with_io(server_in, server_out).await
    });

    let mut writer = client_in;
    let mut reader = BufReader::new(client_out);

    async fn send_and_recv(
        writer: &mut tokio::io::DuplexStream,
        reader: &mut BufReader<tokio::io::DuplexStream>,
        req: serde_json::Value,
    ) -> serde_json::Value {
        let mut line = serde_json::to_string(&req).unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
        writer.flush().await.unwrap();
        let mut resp = String::new();
        reader.read_line(&mut resp).await.unwrap();
        serde_json::from_str::<serde_json::Value>(&resp).unwrap()
    }

    // 1. ln_connect establishes session in pool
    let r1 = send_and_recv(
        &mut writer,
        &mut reader,
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "ln_connect", "arguments": { "workspace": ws_str, "endpoint": endpoint, "access_token": "tok-1" } }
        }),
    )
    .await;
    assert_eq!(r1["result"]["isError"], false, "ln_connect failed: {r1}");

    // 2. ln_explore_projects reuses primary conid + cookie without second connect()
    let r2 = send_and_recv(
        &mut writer,
        &mut reader,
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "ln_explore_projects", "arguments": { "workspace": ws_str, "endpoint": endpoint, "access_token": "tok-1" } }
        }),
    )
    .await;
    assert_eq!(r2["result"]["isError"], false, "ln_explore_projects failed: {r2}");

    // 3. ln_adhoc_compile hot-swaps token to tok-2 and shares named CP once
    let r3 = send_and_recv(
        &mut writer,
        &mut reader,
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "ln_adhoc_compile", "arguments": { "workspace": ws_str, "endpoint": endpoint, "access_token": "tok-2", "package_code": "tx", "source_code": "function extern void ok() {}" } }
        }),
    )
    .await;
    assert_eq!(r3["result"]["isError"], false, "ln_adhoc_compile failed: {r3}");

    // 4. ln_explore_activities reuses pooled primary conid
    let r4 = send_and_recv(
        &mut writer,
        &mut reader,
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "ln_explore_activities", "arguments": { "workspace": ws_str, "endpoint": endpoint, "project": "POOL_PROJ" } }
        }),
    )
    .await;
    assert_eq!(r4["result"]["isError"], false, "ln_explore_activities failed: {r4}");

    {
        let s = state.lock().unwrap();
        assert_eq!(s.connect_calls, 1, "Consecutive MCP calls must reuse 1 connect() handshake");
        assert_eq!(s.share_calls, 1, "Expected exactly 1 share() handshake");
        assert_eq!(s.disconnect_calls, 0, "Pool must NOT disconnect between tool calls");
        assert!(s.bde_records.iter().any(|(b, _, ck, _)| b == "SoftwareProject.List" && ck.contains("pool_cookie_1")));
        assert!(s.bde_records.iter().any(|(b, _, _, auth)| b == "FglStudio.compileSource" && auth.contains("Bearer tok-2")));
    }

    // 5. Simulate expired session on server; next call must auto-reconnect and succeed
    expire_next.store(true, Ordering::SeqCst);
    let r5 = send_and_recv(
        &mut writer,
        &mut reader,
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "ln_adhoc_compile", "arguments": { "workspace": ws_str, "endpoint": endpoint, "package_code": "tx", "source_code": "function extern void ok2() {}" } }
        }),
    )
    .await;
    assert_eq!(r5["result"]["isError"], false, "Auto-reconnect after session expiry failed: {r5}");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.connect_calls, 2, "Expired session must trigger fresh connect()");
        assert!(s.bde_records.last().unwrap().2.contains("pool_cookie_2"));
    }

    // 6. Drop stdin (EOF) -> server shuts down and calls disconnect_all()
    drop(writer);
    server_task.await.unwrap().unwrap();
    {
        let s = state.lock().unwrap();
        assert!(s.disconnect_calls >= 2, "EOF shutdown must disconnect primary and shared conids, got {}", s.disconnect_calls);
    }
}

#[tokio::test]
async fn test_mcp_create_component_core5_rich_authoring() {
    let td = tempfile::tempdir().unwrap();
    let act_dir = td.path().join("dev_act1");
    std::fs::create_dir_all(&act_dir).unwrap();
    std::fs::write(
        act_dir.join(".project"),
        "<projectDescription><name>dev_act1 [EXTce01108]</name></projectDescription>",
    )
    .unwrap();
    AdminFile::default().save_to_path(&act_dir.join(".admin")).unwrap();

    let rich_cases = vec![
        (
            "label",
            "txcmg.richlbl",
            "lbl",
            json!({
                "context": 10,
                "language": 2,
                "height": 2,
                "length": 20,
                "keyword": "KWD",
                "variants": [
                    { "length": 10, "context": 1, "description": "Short Lbl" },
                    { "length": 30, "context": 2, "description": "Long & Detailed" }
                ]
            }),
            vec!["<context>1</context>", "<context>2</context>", "<height>2</height>", "<keyword>KWD</keyword>", "<description>Long &amp; Detailed</description>"],
        ),
        (
            "domain",
            "txcmg.amt",
            "dmn",
            json!({
                "datatype": "numeric",
                "length": 15,
                "totalDigits": 15,
                "fractionDigits": 4,
                "range": "0..99999999999.9999",
                "rangeMessage": "txcmg0001",
                "displayFormat": "ZZZ,ZZZ,ZZ9.9999",
                "internalFormat": "99999999999V9999",
                "alignment": "right",
                "conversion": "none",
                "roundingMethod": "normal",
                "divideFactor": 1
            }),
            vec!["<Facet><value>15</value><type>totalDigits</type></Facet>", "<Facet><value>4</value><type>fractionDigits</type></Facet>", "<rangeMessage>txcmg0001</rangeMessage>", "<alignment>2</alignment>"],
        ),
        (
            "table",
            "txcmg101",
            "tbl",
            json!({
                "has_dal": false,
                "fields": [
                    {
                        "name": "btno",
                        "domain": "txcmg.amt",
                        "is_primary_key": true,
                        "is_unique": true,
                        "display_length": 12,
                        "columnDepth": 1
                    },
                    {
                        "name": "cwar",
                        "domain": "tccwar",
                        "combined": ["btno"]
                    }
                ],
                "indices": [
                    { "number": 1, "columns": ["btno"], "is_unique": true, "is_primary_key": true }
                ],
                "references": [
                    {
                        "to_table": "tcibd001",
                        "companyField": "txcmg101.comp",
                        "from_columns": ["cwar"],
                        "to_columns": ["cwar"]
                    }
                ]
            }),
            vec!["<companyField>txcmg101.comp</companyField>", "<isPrimaryKey>true</isPrimaryKey>", "<isUnique>true</isUnique>", "<ColumnRelationship>", "<column>btno</column>", "<descriptionReference>txcmg101.btno</descriptionReference>"],
        ),
        (
            "session",
            "txcmg1101m000",
            "ses",
            json!({
                "type": "display",
                "main_table": "txcmg101",
                "form_groups": [
                    { "name": "grp1", "description": "Header Group" }
                ],
                "fields": [
                    { "name": "txcmg101.btno", "sequence": 1, "form_group": "grp1", "mandatory": true }
                ],
                "form_commands": [
                    { "name": "cmd_ok", "label": "txcmg.richlbl", "command_type": "function", "target": "exec.ok" }
                ],
                "reports": [
                    { "report": "rtxcmg110111000", "group": 1 }
                ],
                "synchronized_children": [
                    { "session": "txcmg1102m000" }
                ]
            }),
            vec!["<subType>2</subType>", "<FormGroup>", "<groupHeader>Header Group</groupHeader>", "<FormCommand>", "<ControllerReportRelationship>", "<ControllerSynchronizedChildRelationship>"],
        ),
        (
            "report",
            "rtxcmg110111000",
            "rpt",
            json!({
                "paper_width": 132,
                "input_fields": [
                    { "name": "txcmg101.btno", "domain": "txcmg.amt" }
                ],
                "layouts": [
                    { "type": "before.field", "input_field": "txcmg101.btno", "text": "Batch:" }
                ]
            }),
            vec!["<inputField>txcmg101.btno</inputField>"],
        ),
        (
            "menu",
            "txcmg1000m00",
            "mnu",
            json!({
                "filter_library": "txcmg0001lib",
                "filter_function": "filter.menu",
                "items": [
                    { "sequence": 1, "type": "session", "target": "txcmg1101m000", "description": "Maintain" }
                ]
            }),
            vec!["<filterLibrary>txcmg0001lib</filterLibrary>", "<filterFunction>filter.menu</filterFunction>"],
        ),
    ];

    for (ctype, code, ext, spec, expected_snippets) in rich_cases {
        let res = execute_tool(
            "ln_create_component",
            &json!({
                "type": ctype,
                "code": code,
                "description": format!("Rich {}", code),
                "activity": act_dir.to_string_lossy(),
                "spec": spec
            }),
        )
        .await;
        assert_eq!(res["isError"], false, "ln_create_component failed for {}: {:?}", ctype, res);

        let rel = resolve_tde_relative_path(ctype, code, ext).unwrap();
        let full = act_dir.join(&rel);
        let content = std::fs::read_to_string(&full).unwrap();
        for snip in expected_snippets {
            assert!(
                content.contains(snip),
                "Expected snippet '{}' in {} XML:\n{}",
                snip,
                ctype,
                content
            );
        }
        if ctype == "table" {
            assert!(!content.contains("<DR_Module>"), "has_dal: false must omit <DR_Module>");
            assert!(!content.contains("txtx"), "Must not double tx prefix: {}", content);
        }
        if ctype == "report" {
            assert!(!content.contains("<Source>"), "report without script must omit <Source>");
        }
        if ctype == "session" {
            let form_pos = content.find("<Form>").unwrap();
            let form_end = content.find("</Form>").unwrap();
            let cmd_pos = content.find("<FormCommand>").unwrap();
            assert!(cmd_pos > form_pos && cmd_pos < form_end, "<FormCommand> must be inside <Form>");
        }

        let insp = ln_model::inspector::inspect_unknown_nodes_with_log_path(&content, ext, None)
            .expect("inspector succeeds");
        assert!(
            insp.is_empty(),
            "Schema unmapped packets for {}: {:?}",
            ctype,
            insp
        );
    }
}

#[tokio::test]
async fn test_ln_checkout_component_does_not_pass_comment_as_base_vrc() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let captured_checkout_xml: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let cap_clone = captured_checkout_xml.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let cap = cap_clone.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]);
                let req_line = raw.lines().next().unwrap_or("");
                let query = req_line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|u| u.split_once('?').map(|(_, q)| q))
                    .unwrap_or("");
                let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
                let mut params = form_decode(query);
                params.extend(form_decode(body));
                let method = params.get("method").map(String::as_str).unwrap_or("");

                let resp_xml = match method {
                    "ping" => "pong".to_string(),
                    "connect" | "share" => "<ConnectResponse><SessionID>s</SessionID><conid>2</conid></ConnectResponse>".to_string(),
                    "disconnect" => "<DisconnectResponse/>".to_string(),
                    "bdecall" => {
                        let bde_m = params.get("bdemethod").map(String::as_str).unwrap_or("");
                        if bde_m == "CheckOut" {
                            *cap.lock().unwrap() = body.to_string();
                            "<DR_TableResponse><DataArea><DR_Table><name>tcibd001</name><versionID>B61O_a_ext</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                        } else {
                            "<ok/>".to_string()
                        }
                    }
                    _ => "<ok/>".to_string(),
                };
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_xml.len(),
                    resp_xml
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let act_dir = dir.path().join("act1 [PROJ_1]");
    std::fs::create_dir_all(act_dir.join("tc/table/ibd")).unwrap();
    let mut bucket = ln_eclipse_compat::PropertyBucket::new();
    bucket.set_property("ApplicationRelease", "B61O_a_ext", "", "");
    bucket.set_property("Label", "uuid-cko-1", "", "");
    bucket.set_property("TaskName", "act1", "", "");
    bucket.set_property("DevelopmentTimeRepositoryAddress", "PROJ_1_dev", "", "");
    let idx = dir.path().join(".metadata/.plugins/org.eclipse.core.resources/.projects/act1 [PROJ_1]/.indexes/properties.index");
    bucket.save_to_path(&idx).unwrap();

    let res = execute_tool(
        "ln_checkout_component",
        &json!({
            "type": "table",
            "name": "tcibd001",
            "activity": act_dir.to_string_lossy(),
            "project": "PROJ_1",
            "comment": "my checkout note",
            "endpoint": format!("http://{}", addr),
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res["isError"], false, "ln_checkout_component failed: {:?}", res);
    let req_xml = captured_checkout_xml.lock().unwrap().clone();
    assert!(
        req_xml.contains("<versionID>B61O_a_ext</versionID>"),
        "CheckOut must use resolved base_vrc, got: {req_xml}"
    );
    assert!(
        !req_xml.contains("<versionID>my checkout note</versionID>"),
        "CheckOut must NEVER pass comment into <versionID>, got: {req_xml}"
    );
}

#[tokio::test]
async fn test_mcp_create_component_push_and_put_component_batch_flags() {
    let (endpoint, state) = start_mcp_mock_jca().await;
    let dir = tempfile::tempdir().unwrap();
    let act_dir = dir.path().join("act_batch [LIVE_PROJ_88]");
    std::fs::create_dir_all(&act_dir).unwrap();
    std::fs::write(
        act_dir.join(".project"),
        "<projectDescription><name>act_batch [LIVE_PROJ_88]</name></projectDescription>",
    )
    .unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. ln_create_component with push: true validates and pushes (DR_Create -> CheckOut -> Put)
    let res_create = execute_tool(
        "ln_create_component",
        &json!({
            "type": "label",
            "code": "txcmg.mcp1",
            "description": "MCP Push Label",
            "activity": act_dir.to_string_lossy(),
            "push": true,
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_create["isError"], false, "ln_create_component(push=true) failed: {:?}", res_create);
    {
        let calls = &state.lock().unwrap().bde_calls;
        assert!(calls.contains(&"DR_Label.DR_Create".to_string()), "Expected DR_Label.DR_Create, got: {calls:?}");
        assert!(calls.contains(&"DR_Label.CheckOut".to_string()), "Expected DR_Label.CheckOut, got: {calls:?}");
        assert!(calls.contains(&"DR_Label.Put".to_string()), "Expected DR_Label.Put, got: {calls:?}");
    }

    // 2. ln_put_component with all_created: true pushes all created items in dependency order
    for (ctype, code, spec) in [
        ("menu", "txcmg0000m001", json!({})),
        ("session", "txcmg0100m000", json!({"table": "txcmg010"})),
        ("table", "txcmg010", json!({"fields": [{"name": "txcmg010.idno", "domain": "txcmg.dmn1", "is_primary_key": true}], "indices": [{"number": 1, "columns": ["txcmg010.idno"]}]})),
        ("domain", "txcmg.dmn1", json!({"datatype": "string", "length": 10})),
    ] {
        let r = execute_tool(
            "ln_create_component",
            &json!({
                "type": ctype,
                "code": code,
                "description": code,
                "activity": act_dir.to_string_lossy(),
                "spec": spec
            }),
        )
        .await;
        assert_eq!(r["isError"], false, "setup ln_create_component {ctype} failed: {:?}", r);
    }

    state.lock().unwrap().bde_calls.clear();
    let res_created = execute_tool(
        "ln_put_component",
        &json!({
            "activity": act_dir.to_string_lossy(),
            "all_created": true,
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_created["isError"], false, "ln_put_component(all_created=true) failed: {:?}", res_created);
    let created_puts: Vec<String> = state
        .lock()
        .unwrap()
        .bde_calls
        .iter()
        .filter(|c| c.ends_with(".Put"))
        .cloned()
        .collect();
    assert_eq!(
        created_puts,
        vec![
            "DR_Label.Put",
            "DR_Domain.Put",
            "DR_Table.Put",
            "DR_Controller.Put",
            "DR_Menu.Put",
        ]
    );

    // 3. ln_put_component with all_dirty: true pushes dirty components in dependency order
    for (ct, cn, ext) in [
        ("menu", "txcmg0000m001", "mnu"),
        ("table", "txcmg010", "tbl"),
        ("domain", "txcmg.dmn1", "dmn"),
    ] {
        let p = act_dir.join(resolve_tde_relative_path(ct, cn, ext).unwrap());
        ln_scm::scm_engine::set_file_readonly(&p, true).unwrap();
    }
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/session/cmg/txcmg0100m000.ses");
    admin.get_mut("tx/session/cmg/txcmg0100m000.ses").unwrap().is_dirty = true;
    admin.after_checkout("tx/label/txcmg.mcp1.lbl");
    admin.get_mut("tx/label/txcmg.mcp1.lbl").unwrap().is_dirty = true;
    admin.save_to_path(&act_dir.join(".admin")).unwrap();

    state.lock().unwrap().bde_calls.clear();
    let res_dirty = execute_tool(
        "ln_put_component",
        &json!({
            "activity": act_dir.to_string_lossy(),
            "all_dirty": true,
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": dir.path().to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_dirty["isError"], false, "ln_put_component(all_dirty=true) failed: {:?}", res_dirty);
    let dirty_puts: Vec<String> = state
        .lock()
        .unwrap()
        .bde_calls
        .iter()
        .filter(|c| c.ends_with(".Put"))
        .cloned()
        .collect();
    assert_eq!(dirty_puts, vec!["DR_Label.Put", "DR_Controller.Put"]);
}

#[tokio::test]
async fn test_mcp_inspect_with_cdf_ext_no_dd_mutation_and_targeted_validate_online() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let endpoint = format!("http://{addr}");

    let bde_log: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let log_bg = bde_log.clone();
    let cid_seq = Arc::new(std::sync::atomic::AtomicUsize::new(1));

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let log_c = log_bg.clone();
            let cid_c = cid_seq.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
                let query = req_line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|u| u.split_once('?').map(|(_, q)| q))
                    .unwrap_or("");
                let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
                let mut params = form_decode(query);
                params.extend(form_decode(body));
                let method = params.get("method").map(String::as_str).unwrap_or("");

                let resp_xml = match method {
                    "ping" => "pong".to_string(),
                    "connect" | "share" => {
                        let id = cid_c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        format!("<ConnectResponse><SessionID>s</SessionID><conid>{id}</conid></ConnectResponse>")
                    }
                    "disconnect" => "<DisconnectResponse/>".to_string(),
                    "bdecall" => {
                        let bde = params.get("bdename").cloned().unwrap_or_default();
                        let bde_m = params.get("bdemethod").cloned().unwrap_or_default();
                        let xml_arg = params.get("xml").cloned().unwrap_or_default();
                        log_c.lock().unwrap().push((bde.clone(), bde_m.clone(), xml_arg.clone()));

                        match (bde.as_str(), bde_m.as_str()) {
                            ("SoftwareProject_V2", "Show") => "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>T05_MCP_PROJ</projectName><projectVersionID>10.8_T05</projectVersionID><applicationRelease>10.8_T05</applicationRelease></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string(),
                            ("StudioComponent", "GetActivitySource") | ("StudioComponent", "GetProjectSource") => {
                                if xml_arg.contains("<type>session</type>") {
                                    "<StudioComponentResponse><DataArea><DR_Controller><name>txcmg1101m000</name><versionID>10.8_T05</versionID><subType>1</subType><toTable>tcibd001</toTable><Form><FormField><fieldName>tcibd001.item</fieldName><sequence>1</sequence></FormField><FormCommand><name>cmd_go</name><description>Go</description></FormCommand></Form></DR_Controller></DataArea></StudioComponentResponse>".to_string()
                                } else {
                                    "<StudioComponentResponse><DataArea><DR_Table><name>tcibd001</name><versionID>10.8_T05</versionID><Column><name>item</fieldName><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype></datatype></Column></DR_Table></DataArea></StudioComponentResponse>".to_string()
                                }
                            }
                            ("FglStudio", "GetCDFFields") => "<FglStudioResponse><DataArea><FglStudio><Column name=\"cdf_x\"><datatype><name>tcmcs.str10</name></datatype><description>CDF X</description></Column></FglStudio></DataArea></FglStudioResponse>".to_string(),
                            ("FglStudio", "GetExtFormFields") => "<FglStudioResponse><DataArea><FglStudio><FormField><fieldName>tcibd001.cdf_x</fieldName><groupID>1</groupID><sequence>50</sequence></FormField></FglStudio></DataArea></FglStudioResponse>".to_string(),
                            ("FglStudio", "GetExtCustomFormCommands") => "<FglStudioResponse><DataArea><FglStudio><FormCommand><name>ext_cmd</name><description>Ext Cmd</description></FormCommand></FglStudio></DataArea></FglStudioResponse>".to_string(),
                            ("FglStudio", "GetComponentDetails") => "<FglStudioResponse><DataArea><ComponentList><Components><Component><type>domain</type><name>tcitem</name><exists>true</exists></Component><Component><type>label</type><name>tcgen.item</name><exists>true</exists></Component></Components></ComponentList></DataArea></FglStudioResponse>".to_string(),
                            ("FglStudio", "getMaxTiv") => "<FglStudioShowResponse><DataArea><FglStudio><tivLevel>1070</tivLevel></FglStudio></DataArea></FglStudioShowResponse>".to_string(),
                            ("FglStudio", "hasPermissionForComponent") => "<FglStudioResponse><DataArea><FglStudio><RetVal>yes</RetVal></FglStudio></DataArea></FglStudioResponse>".to_string(),
                            _ => format!("<{bde}Response><DataArea><Ok/></DataArea></{bde}Response>"),
                        }
                    }
                    _ => "<ok/>".to_string(),
                };
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_xml.len(),
                    resp_xml
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let ws = dir.path();
    std::fs::create_dir_all(ws.join(".metadata")).unwrap();
    let act_dir = ws.join("act_t05 [T05_MCP_PROJ]");
    std::fs::create_dir_all(act_dir.join("tx/table/cmg")).unwrap();
    std::fs::write(
        act_dir.join("tx/table/cmg/txcmg101.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg101</name><descriptionReference>tcgen.item</descriptionReference><Column><name>item</name><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype></datatype><descriptionReference>tcgen.item</descriptionReference></Column></DR_Table>"#,
    )
    .unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. ln_get_component(inspect_only=true, with_cdf=true) must NOT write .ln_dd_cache.json
    let res_tbl = execute_tool(
        "ln_get_component",
        &json!({
            "type": "table",
            "name": "tcibd001",
            "inspect_only": true,
            "with_cdf": true,
            "project": "T05_MCP_PROJ",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": ws.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_tbl["isError"], false, "inspect table failed: {res_tbl:?}");
    let tbl_txt = res_tbl["content"][0]["text"].as_str().unwrap();
    assert!(tbl_txt.contains("cdf_x"), "Expected CDF field cdf_x in inspect output: {tbl_txt}");
    assert!(
        !ws.join(".ln_dd_cache.json").exists(),
        "Pure read-only inspect must NOT mutate .ln_dd_cache.json"
    );

    // 2. ln_get_component(inspect_only=true, with_ext=true) on session returns ext fields & commands
    let res_ses = execute_tool(
        "ln_get_component",
        &json!({
            "type": "session",
            "name": "txcmg1101m000",
            "inspect_only": true,
            "with_ext": true,
            "project": "T05_MCP_PROJ",
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": ws.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_ses["isError"], false, "inspect session failed: {res_ses:?}");
    let ses_txt = res_ses["content"][0]["text"].as_str().unwrap();
    assert!(ses_txt.contains("tcibd001.cdf_x"), "Expected ext_form_fields: {ses_txt}");
    assert!(ses_txt.contains("ext_cmd"), "Expected ext_custom_form_commands: {ses_txt}");

    // 3. ln_validate_activity(online=true, no_cache=true, check_tiv=true, check_permissions=true)
    bde_log.lock().unwrap().clear();
    let res_val = execute_tool(
        "ln_validate_activity",
        &json!({
            "activity": act_dir.to_string_lossy(),
            "online": true,
            "no_cache": true,
            "check_tiv": true,
            "check_permissions": true,
            "endpoint": endpoint,
            "access_token": "tok-mcp",
            "workspace": ws.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(res_val["isError"], false, "ln_validate_activity failed: {res_val:?}");
    let calls = bde_log.lock().unwrap().clone();
    assert!(calls.iter().any(|(b, m, _)| b == "FglStudio" && m == "GetComponentDetails"));
    assert!(calls.iter().any(|(b, m, _)| b == "FglStudio" && m == "getMaxTiv"));
    assert!(calls.iter().any(|(b, m, _)| b == "FglStudio" && m == "hasPermissionForComponent"));
    assert!(!calls.iter().any(|(b, m, _)| b == "StudioComponent" && m == "GetBrowseList"));
}

#[tokio::test]
async fn test_mcp_ln_login_direct_token_handoff_hotswaps_pool() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    use skill_ln::mcp::run_stdio_server_with_io;

    let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZXYiLCJleHAiOjQxMDI0NDQ4MDB9.sig_mcp";
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let endpoint = format!("http://{addr}/TENANT/LN/webservice");
    let seen_auths = Arc::new(Mutex::new(Vec::<String>::new()));
    let sa_bg = seen_auths.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let sa = sa_bg.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
                let auth_hdr = raw
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();

                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>1</conid><version>1</version></ConnectResponse>"
                } else if req_line.contains("method=bdecall") {
                    sa.lock().unwrap().push(auth_hdr);
                    "<SoftwareProjectListResponse><DataArea><SoftwareProject><projectName>P1</projectName><projectDescription>D</projectDescription><projectStatus>active</projectStatus><typeOfProject>standard</typeOfProject></SoftwareProject></DataArea></SoftwareProjectListResponse>"
                } else {
                    "<DisconnectResponse/>"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    let tmp = tempfile::tempdir().unwrap();
    let ws = tmp.path().join("MCP_HANDOFF_WS");
    let sdir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&sdir).unwrap();
    std::fs::write(
        sdir.join("com.infor.erpln.jca.connectivity.prefs"),
        format!(
            "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1=MCP_HANDOFF_ENV_{}\nCompany1=0\nHostName1={}\n",
            std::process::id(),
            endpoint.replace(':', "\\:")
        ),
    )
    .unwrap();
    let env_key = format!("MCP_HANDOFF_ENV_{}", std::process::id());
    let ws_str = ws.to_string_lossy().to_string();

    let (client_in, server_in) = tokio::io::duplex(65536);
    let (server_out, client_out) = tokio::io::duplex(65536);
    let server_task = tokio::spawn(async move {
        run_stdio_server_with_io(server_in, server_out).await
    });
    let mut writer = client_in;
    let mut reader = BufReader::new(client_out);

    async fn call_mcp(
        writer: &mut tokio::io::DuplexStream,
        reader: &mut BufReader<tokio::io::DuplexStream>,
        id: u64,
        name: &str,
        arguments: serde_json::Value,
    ) -> serde_json::Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let mut line = serde_json::to_string(&req).unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
        writer.flush().await.unwrap();
        let mut resp = String::new();
        reader.read_line(&mut resp).await.unwrap();
        serde_json::from_str(&resp).unwrap()
    }

    // 1. Establish pooled session with initial token
    let r1 = call_mcp(
        &mut writer,
        &mut reader,
        1,
        "ln_connect",
        json!({ "workspace": ws_str, "endpoint": endpoint, "access_token": "tok-initial" }),
    )
    .await;
    assert_eq!(r1["result"]["isError"], false, "ln_connect failed: {r1}");

    // 2. Call ln_login with direct JWT access_token + refresh_token
    let r2 = call_mcp(
        &mut writer,
        &mut reader,
        2,
        "ln_login",
        json!({ "workspace": ws_str, "access_token": jwt, "refresh_token": "rt-mcp-1" }),
    )
    .await;
    assert_eq!(r2["result"]["isError"], false, "ln_login direct handoff failed: {r2}");

    // 3. Subsequent MCP call without explicit access_token uses hot-swapped JWT in pool
    let r3 = call_mcp(
        &mut writer,
        &mut reader,
        3,
        "ln_explore_projects",
        json!({ "workspace": ws_str, "endpoint": endpoint }),
    )
    .await;
    assert_eq!(r3["result"]["isError"], false, "ln_explore_projects failed: {r3}");

    drop(writer);
    server_task.await.unwrap().unwrap();

    // Clean up token written to default cache dir
    let tok_file = ln_auth::ln_studio_data_dir().join("tokens").join(format!("{env_key}.json"));
    let _ = std::fs::remove_file(tok_file);

    let auths = seen_auths.lock().unwrap().clone();
    assert!(
        auths.iter().any(|a| a.contains(&format!("Bearer {jwt}"))),
        "MCP pool must hot-swap to new JWT token, saw: {auths:?}"
    );
}

#[tokio::test]
async fn test_mcp_vsc_tool_and_tier3_gate() {
    // Tier 3 gate rejects accept and decline without confirm=true even in mock mode
    let r_acc_blocked = execute_tool(
        "ln_vsc",
        &json!({ "action": "accept", "warning_id": "W1", "reason": "ok", "mock": true }),
    )
    .await;
    assert_eq!(r_acc_blocked["isError"], true);
    assert!(r_acc_blocked["content"][0]["text"].as_str().unwrap().contains("SAFETY_GATE_TIER3"));

    let r_dec_blocked = execute_tool(
        "ln_vsc",
        &json!({ "action": "decline", "warning_id": "W1", "mock": true }),
    )
    .await;
    assert_eq!(r_dec_blocked["isError"], true);
    assert!(r_dec_blocked["content"][0]["text"].as_str().unwrap().contains("SAFETY_GATE_TIER3"));

    // Live mock-JCA tests across all 5 actions
    let (base_url, calls) = start_mcp_mock_jca().await;
    let td = tempfile::tempdir().unwrap();
    let ws = td.path();
    let act = ws.join("TASK_MV [PROJ_MV]");
    std::fs::create_dir_all(act.join(".settings")).unwrap();
    std::fs::write(act.join(".project"), "<projectDescription><name>TASK_MV [PROJ_MV]</name></projectDescription>").unwrap();
    std::fs::write(act.join(".settings/properties.index"), "TaskName=TASK_MV\nDevelopmentTimeRepositoryAddress=PROJ_MV_dev\n").unwrap();
    let act_s = act.to_string_lossy().to_string();
    let ws_s = ws.to_string_lossy().to_string();

    for (payload, expected_substr) in [
        (json!({ "action": "check", "activity": act_s, "workspace": ws_s, "endpoint": base_url, "access_token": "tok" }), "enabled"),
        (json!({ "action": "list", "type": "table", "name": "txabc001", "activity": act_s, "workspace": ws_s, "endpoint": base_url, "access_token": "tok" }), "warnings"),
        (json!({ "action": "help", "message_id": "VSC001", "activity": act_s, "workspace": ws_s, "endpoint": base_url, "access_token": "tok" }), "help_text"),
        (json!({ "action": "accept", "warning_id": "W10", "reason": "Legacy approved", "confirm": true, "activity": act_s, "workspace": ws_s, "endpoint": base_url, "access_token": "tok" }), "accept"),
        (json!({ "action": "decline", "warning_id": "W10", "confirm": true, "activity": act_s, "workspace": ws_s, "endpoint": base_url, "access_token": "tok" }), "decline"),
    ] {
        let res = execute_tool("ln_vsc", &payload).await;
        assert_eq!(res["isError"], false, "ln_vsc failed for {payload}: {res}");
        let txt = res["content"][0]["text"].as_str().unwrap();
        assert!(txt.contains(expected_substr), "Expected '{expected_substr}' in {txt}");
    }

    let seen = calls.lock().unwrap().bde_calls.clone();
    assert!(seen.iter().any(|c| c.contains("VSC.isVSCEnabled")));
    assert!(seen.iter().any(|c| c.contains("VSC.List")));
    assert!(seen.iter().any(|c| c.contains("VSC.getVSCMessageHelp")));
    assert!(seen.iter().any(|c| c.contains("VSC.AcceptWarning")));
    assert!(seen.iter().any(|c| c.contains("VSC.DeclineWarning")));
}

#[tokio::test]
async fn test_mcp_pooled_explicit_token_recovers_on_401_via_ionapi_refresh() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    use skill_ln::mcp::run_stdio_server_with_io;

    // 1. Mock OAuth2 token server (saak/sask client_credentials -> fresh-sa-tok)
    let oauth_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let oauth_addr = oauth_listener.local_addr().unwrap();
    let oauth_hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let oauth_hits_bg = oauth_hits.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = oauth_listener.accept().await {
            let hits = oauth_hits_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let _ = stream.read(&mut buf).await;
                hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let json_body = r#"{"access_token":"fresh-sa-tok","token_type":"Bearer","expires_in":3600}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json_body.len(),
                    json_body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    // 2. Mock JCA server: rejects stale-explicit-tok with 401, accepts fresh-sa-tok
    let jca_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let jca_addr = jca_listener.local_addr().unwrap();
    let jca_endpoint = format!("http://{jca_addr}/TENANT/LN/webservice");
    let seen_auths = Arc::new(Mutex::new(Vec::<String>::new()));
    let sa_bg = seen_auths.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = jca_listener.accept().await {
            let sa = sa_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 16384];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
                let auth_hdr = raw
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                sa.lock().unwrap().push(auth_hdr.clone());

                let (status, body) = if !auth_hdr.contains("Bearer fresh-sa-tok") && !req_line.contains("method=disconnect") {
                    ("401 Unauthorized", "Unauthorized".to_string())
                } else if req_line.contains("method=connect") {
                    ("200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string())
                } else if req_line.contains("method=bdecall") {
                    ("200 OK", "<SoftwareProjectListResponse><DataArea><SoftwareProject><projectName>P1</projectName><projectDescription>D</projectDescription><projectStatus>active</projectStatus><typeOfProject>standard</typeOfProject></SoftwareProject></DataArea></SoftwareProjectListResponse>".to_string())
                } else {
                    ("200 OK", "<DisconnectResponse/>".to_string())
                };

                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    let tmp = tempfile::tempdir().unwrap();
    let ws = tmp.path().join("MCP_401_WS");
    let sdir = ws.join(".metadata/.plugins/org.eclipse.core.runtime/.settings");
    std::fs::create_dir_all(&sdir).unwrap();
    let env_key = format!("MCP_401_POOL_ENV_{}", std::process::id());
    std::fs::write(
        sdir.join("com.infor.erpln.jca.connectivity.prefs"),
        format!(
            "ConfigurationCount=2\nName1=ProjectServer\nActivationType1=http_oauth2\nCloudEnvironment1={env_key}\nCompany1=0\nHostName1={}\n",
            jca_endpoint.replace(':', "\\:")
        ),
    )
    .unwrap();
    std::fs::write(
        ws.join(format!("{env_key}.ionapi")),
        json!({
            "ti": "TENANT",
            "cn": "LN",
            "ci": "client_id",
            "cs": "client_secret",
            "iu": format!("http://{jca_addr}"),
            "pu": format!("http://{oauth_addr}/as/"),
            "ot": "token.oauth2",
            "oa": "authorization.oauth2",
            "saak": "sa_key",
            "sask": "sa_secret"
        })
        .to_string(),
    )
    .unwrap();
    let ws_str = ws.to_string_lossy().to_string();

    let (client_in, server_in) = tokio::io::duplex(65536);
    let (server_out, client_out) = tokio::io::duplex(65536);
    let server_task = tokio::spawn(async move {
        run_stdio_server_with_io(server_in, server_out).await
    });
    let mut writer = client_in;
    let mut reader = BufReader::new(client_out);

    async fn call_mcp(
        writer: &mut tokio::io::DuplexStream,
        reader: &mut BufReader<tokio::io::DuplexStream>,
        id: u64,
        name: &str,
        arguments: serde_json::Value,
    ) -> serde_json::Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let mut line = serde_json::to_string(&req).unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
        writer.flush().await.unwrap();
        let mut resp = String::new();
        reader.read_line(&mut resp).await.unwrap();
        serde_json::from_str(&resp).unwrap()
    }

    // 1. Explicit stale access_token on initial pooled ln_connect must recover via 401 refresh
    let r1 = call_mcp(
        &mut writer,
        &mut reader,
        1,
        "ln_connect",
        json!({ "workspace": ws_str, "endpoint": jca_endpoint, "access_token": "stale-explicit-tok" }),
    )
    .await;
    assert_eq!(r1["result"]["isError"], false, "Pooled ln_connect with stale explicit token must recover on 401: {r1}");

    // 2. Subsequent pooled call re-passing a stale explicit token must also recover via 401 refresh
    let r2 = call_mcp(
        &mut writer,
        &mut reader,
        2,
        "ln_explore_projects",
        json!({ "workspace": ws_str, "endpoint": jca_endpoint, "access_token": "stale-explicit-tok" }),
    )
    .await;
    assert_eq!(r2["result"]["isError"], false, "Reused pooled call with stale explicit token must recover on 401: {r2}");

    drop(writer);
    server_task.await.unwrap().unwrap();

    let tok_file = ln_auth::ln_studio_data_dir().join("tokens").join(format!("{env_key}.json"));
    let _ = std::fs::remove_file(tok_file);

    assert!(oauth_hits.load(std::sync::atomic::Ordering::SeqCst) >= 1, "Expected OAuth2 refresh hit on 401");
    let auths = seen_auths.lock().unwrap().clone();
    assert!(
        auths.iter().any(|a| a.contains("Bearer fresh-sa-tok")),
        "Expected retry with refreshed token fresh-sa-tok, got: {auths:?}"
    );
}

#[tokio::test]
async fn test_mcp_checkin_component_with_check_vsc_gates_on_vsc() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let endpoint = format!("http://{addr}");

    let vsc_fail = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let bde_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let vsc_fail_bg = vsc_fail.clone();
    let bde_bg = bde_calls.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let vf = vsc_fail_bg.clone();
            let bc = bde_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 16384];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
                let query = req_line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|u| u.split_once('?').map(|(_, q)| q))
                    .unwrap_or("");
                let body_raw = raw.split("\r\n\r\n").nth(1).unwrap_or("");
                let mut params = form_decode(query);
                params.extend(form_decode(body_raw));
                let method = params.get("method").map(String::as_str).unwrap_or("");

                let resp_xml = match method {
                    "ping" => "pong".to_string(),
                    "connect" | "share" => "<ConnectResponse><SessionID>s</SessionID><conid>3</conid></ConnectResponse>".to_string(),
                    "disconnect" => "<DisconnectResponse/>".to_string(),
                    "bdecall" => {
                        let bde = params.get("bdename").map(String::as_str).unwrap_or("");
                        let bde_m = params.get("bdemethod").map(String::as_str).unwrap_or("");
                        bc.lock().unwrap().push(format!("{bde}.{bde_m}"));
                        if bde == "VSC" && bde_m == "executeVSC" {
                            if vf.load(std::sync::atomic::Ordering::SeqCst) {
                                "<VSCShowResponse><DataArea><vscResult verificationCode=\"WARNING\"><warning warningID=\"W99\" accepted=\"false\" blocking=\"false\">Unaccepted</warning></vscResult></DataArea></VSCShowResponse>".to_string()
                            } else {
                                "<VSCShowResponse><DataArea><vscResult verificationCode=\"SUCCESS\"/></DataArea></VSCShowResponse>".to_string()
                            }
                        } else {
                            "<DR_TableResponse><DataArea><DR_Table><name>txabc500</name><versionID>B61O_a_ext.5</versionID></DR_Table></DataArea></DR_TableResponse>".to_string()
                        }
                    }
                    _ => "<Ok/>".to_string(),
                };
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_xml.len(),
                    resp_xml
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    let td = tempfile::tempdir().unwrap();
    let ws = td.path();
    let act = ws.join("TASK_MVSC [PROJ_MVSC]");
    let tbl = act.join("tx/table/abc/txabc500.tbl");
    std::fs::create_dir_all(tbl.parent().unwrap()).unwrap();
    std::fs::create_dir_all(act.join(".settings")).unwrap();
    std::fs::write(act.join(".project"), "<projectDescription><name>TASK_MVSC [PROJ_MVSC]</name></projectDescription>").unwrap();
    std::fs::write(act.join(".settings/properties.index"), "TaskName=TASK_MVSC\nDevelopmentTimeRepositoryAddress=PROJ_MVSC_dev\n").unwrap();
    std::fs::write(&tbl, "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><DR_Table><name>txabc500</name><Version/></DR_Table>").unwrap();
    let mut admin = AdminFile::new();
    admin.after_checkout("tx/table/abc/txabc500.tbl");
    admin.save_to_path(&act.join(".admin")).unwrap();

    // 1. Fails before CheckIn when check_vsc=true and VSC has unaccepted warning
    let r_fail = execute_tool(
        "ln_checkin_component",
        &json!({
            "type": "table",
            "name": "txabc500",
            "activity": act.to_string_lossy(),
            "project": "PROJ_MVSC",
            "comment": "ci",
            "check_vsc": true,
            "endpoint": endpoint,
            "access_token": "tok",
            "workspace": ws.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(r_fail["isError"], true, "Expected check_vsc failure, got: {r_fail}");
    assert!(!bde_calls.lock().unwrap().contains(&"DR_Table.CheckIn".to_string()));

    // 2. Passes VSC then calls CheckIn
    bde_calls.lock().unwrap().clear();
    vsc_fail.store(false, std::sync::atomic::Ordering::SeqCst);
    let r_ok = execute_tool(
        "ln_checkin_component",
        &json!({
            "type": "table",
            "name": "txabc500",
            "activity": act.to_string_lossy(),
            "project": "PROJ_MVSC",
            "comment": "ci",
            "check_vsc": true,
            "endpoint": endpoint,
            "access_token": "tok",
            "workspace": ws.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(r_ok["isError"], false, "Expected check_vsc pass + checkin, got: {r_ok}");
    assert_eq!(
        bde_calls.lock().unwrap().as_slice(),
        &["VSC.executeVSC".to_string(), "DR_Table.CheckIn".to_string()]
    );
}
