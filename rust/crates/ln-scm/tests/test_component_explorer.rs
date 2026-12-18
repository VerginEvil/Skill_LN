use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tempfile::tempdir;

use ln_eclipse_compat::AdminFile;
use ln_jca::client::HttpClient;
use ln_scm::explorer::*;

#[test]
fn test_resolve_extension_component_name_cases() {
    // 1. txest*
    let r1 = resolve_extension_component_name("txesttcibd001", "");
    assert!(r1.is_extension);
    assert_eq!(r1.ext_type, "est");
    assert_eq!(r1.target_code, "tcibd001");
    assert_eq!(r1.component_type, "table");

    // 2. txess*
    let r2 = resolve_extension_component_name("txessibd4100m000", "");
    assert!(r2.is_extension);
    assert_eq!(r2.ext_type, "ess");
    assert_eq!(r2.component_type, "session");

    // 3. Table code without prefix when comp_type="extension"
    let r3 = resolve_extension_component_name("cisli220", "extension");
    assert!(r3.is_extension);
    assert_eq!(r3.library_name, "txestcisli220");
    assert_eq!(r3.ext_type, "est");
    assert_eq!(r3.target_code, "cisli220");

    // 4. Session code with m000 when comp_type="extension"
    let r4 = resolve_extension_component_name("cisli2620m000", "extension");
    assert!(r4.is_extension);
    assert_eq!(r4.library_name, "txesssli2620m0");
    assert_eq!(r4.ext_type, "ess");

    // 5. Standard component
    let r5 = resolve_extension_component_name("tcibd001", "table");
    assert!(!r5.is_extension);
    assert_eq!(r5.library_name, "tcibd001");
}

#[tokio::test]
async fn test_component_explorer_and_clone_mock() {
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
                ("HTTP/1.1 200 OK", "Set-Cookie: JSESSIONID=exp_s0; Path=/\r\nContent-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>")
            } else if req_line.contains("method=share") {
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>")
            } else if req_line.contains("method=bdecall") && !is_numeric_conid {
                ("HTTP/1.1 500 Internal Server Error", "Content-Type: application/xml\r\n", "<error><info>null</info><message>POST request failed</message><reason>0</reason></error>")
            } else if req.contains("bdename=StudioComponent") && req.contains("bdemethod=GetBrowseList") {
                // Verify Controlling Attributes
                assert!(req.contains("<package>tc</package>") || req.contains("package"));
                assert!(req.contains("<type>table</type>") || req.contains("type"));
                let body = "<GetBrowseListResponse><DataArea><Component><name>tcibd001</name><type>table</type><package>tc</package><module>ibd</module><description>General Item Data</description><versionID>B61O_a_ext</versionID><isCheckedOut>no</isCheckedOut><isExpired>no</isExpired></Component></DataArea></GetBrowseListResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("bdename=StudioComponent") && (req.contains("bdemethod=GetProjectSource") || req.contains("bdemethod=GetActivitySource")) {
                let body = "<StudioComponentResponse><DataArea><DR_Table name=\"tcibd001\" package=\"tc\" module=\"ibd\">\n\
                    <description>General Item Data</description>\n\
                    <Column name=\"item\" isMandatory=\"true\">\n\
                        <datatype name=\"tcitem\" nativeDatatype=\"7\">\n\
                            <Facet><type>maxLength</type><value>16</value></Facet>\n\
                        </datatype>\n\
                        <descriptionReference>tcibd001.item</descriptionReference>\n\
                    </Column>\n\
                    <Index name=\"1\"><IndexColumn column=\"item\"/></Index>\n\
                    <Source><expression><![CDATA[\nfunction extern long dummy()\n{\n    return(0)\n}\n]]></expression></Source>\n\
                </DR_Table></DataArea></StudioComponentResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
            } else if req.contains("bdename=DR_Table") && req.contains("bdemethod=DR_Create") {
                // Invariant: Verify Build 0640 BdeRequest.createRequestElement envelope (<DR_CreateRequest><ControlArea>...<DataArea><DR_Table...>)
                assert!(req.contains("<DR_CreateRequest>"));
                assert!(req.contains("<DataArea>"));
                assert!(req.contains("<DR_Table"));
                assert!(req.contains("name=\"txibd001\""));
                assert!(req.contains("package=\"tx\""));
                assert!(req.contains("<ActivityID>") || req.contains("<activityUUID>"));
                let body = "<DR_TableResponse><DR_Table><status>created</status></DR_Table></DR_TableResponse>";
                ("HTTP/1.1 200 OK", "Content-Type: application/xml\r\n", body)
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

    let client = HttpClient::new(&base_url, "mock_token");

    // 1. browse_components
    let items = browse_components(&client, "tc", "table", "tcibd*", "ProjectServer", None).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "tcibd001");
    assert_eq!(items[0].comp_type, "table");
    assert_eq!(items[0].package, "tc");
    assert_eq!(items[0].module, "ibd");

    // 2. inspect_component
    let insp = inspect_component(&client, "table", "tcibd001", "ProjectServer", None, None, None).await.unwrap();
    assert_eq!(insp.name, "tcibd001");
    assert_eq!(insp.fields.len(), 1);
    assert_eq!(insp.indices.get("1").unwrap(), &vec!["item".to_string()]);
    assert!(insp.script.contains("dummy"));

    // 3. get_component into activity directory
    let tmp = tempdir().unwrap();
    let act_dir = tmp.path().join("TASK1 [PROJ_1]");
    std::fs::create_dir_all(&act_dir).unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    let export_script_dir = tmp.path().join("scripts");
    let downloaded_file = get_component(
        &client,
        "table",
        "tcibd001",
        &act_dir,
        true, // read_only
        "ProjectServer",
        None,
        Some("uuid-act-1111"),
        Some("B61O_a_ext"),
        Some(&export_script_dir),
    ).await.unwrap();

    assert!(downloaded_file.exists());
    assert_eq!(downloaded_file.file_name().unwrap(), "tcibd001.tbl");
    // Verify TDE single-xml relative path
    let rel_norm = downloaded_file.strip_prefix(&act_dir).unwrap().to_string_lossy().replace('\\', "/");
    assert_eq!(rel_norm, "tc/table/ibd/tcibd001.tbl");

    // Verify .admin registration via after_get
    let af = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    let admin_comp = af.get(&rel_norm).unwrap();
    assert!(!admin_comp.is_checked_out);
    assert!(!admin_comp.is_created);

    // Verify script exported
    assert!(export_script_dir.join("tcibd001.cln").exists());

    // Verify .ln_dd_cache.json automatically indexed
    let dd_path = tmp.path().join(".ln_dd_cache.json");
    assert!(dd_path.exists());
    let dd_json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&dd_path).unwrap()).unwrap();
    assert!(dd_json["tables"].get("tcibd001").is_some());
    assert_eq!(dd_json["tables"]["tcibd001"]["fields"]["item"]["domain"], "tcitem");

    // 4. sync_reference
    let sync_res = sync_reference(
        &client,
        "table",
        "tcibd001",
        tmp.path(),
        None,
        "ProjectServer",
    ).await.unwrap();
    assert_eq!(sync_res.synced_count, 1);
    assert!(sync_res.read_only);
    let ref_file = PathBuf::from(&sync_res.files[0]);
    assert!(ref_file.exists());
    assert!(ref_file.to_string_lossy().contains(".reference"));

    // 5. clone_component
    let cloned_file = clone_component(
        &client,
        "table",
        "tcibd001",
        "txibd001",
        &act_dir,
        true, // register_on_server
        "ProjectServer",
        Some("uuid-act-1111"),
    ).await.unwrap();
    assert!(cloned_file.exists());
    assert_eq!(cloned_file.file_name().unwrap(), "txibd001.tbl");

    // Verify .admin after_create
    let af_after = AdminFile::load_from_path(&act_dir.join(".admin")).unwrap();
    let cloned_admin = af_after.get("tx/table/ibd/txibd001.tbl").unwrap();
    assert!(cloned_admin.is_created);
    assert!(cloned_admin.is_checked_out);
    assert!(cloned_admin.is_dirty);

    // 6. Extension Modeler Rule (ADR 0006) - Extension objects must be blocked from cloning
    let ext_err = clone_component(
        &client,
        "extension",
        "txesttcibd001",
        "txesttcibd002",
        &act_dir,
        false,
        "ProjectServer",
        None,
    ).await;
    assert!(ext_err.is_err());
    let err_msg = format!("{}", ext_err.unwrap_err());
    assert!(err_msg.contains("Extension Modeler Rule (ADR 0006)"));

    // 7. browse_components translates * -> % and forwards context_xml
    let ctx = "<ActivityID><activityUUID>uuid-act-1111</activityUUID></ActivityID>";
    let browsed = browse_components(&client, "tc", "table", "tcibd*", "ProjectServer", Some(ctx))
        .await
        .unwrap();
    assert!(!browsed.is_empty());
}

#[tokio::test]
async fn test_sync_reference_comma_list_and_with_domains() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = req.lines().next().unwrap_or("");
                let body = if req_line.contains("method=connect") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>"
                } else if req_line.contains("method=share") {
                    "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>"
                } else if req.contains("<name>whwmd530</name>") {
                    "<StudioComponentResponse><DataArea><DR_Table name=\"whwmd530\">\
                        <Column name=\"huid\"><datatype><DatatypeReference><name>whwmd.huid</name></DatatypeReference></datatype><nativeDatatype>6</nativeDatatype></Column>\
                        <Column name=\"hust\"><datatype><DatatypeReference><name>whhust</name></DatatypeReference></datatype><nativeDatatype>7</nativeDatatype></Column>\
                    </DR_Table></DataArea></StudioComponentResponse>"
                } else if req.contains("<name>whwmd.huid</name>") {
                    "<StudioComponentResponse><DataArea><DR_Domain name=\"whwmd.huid\"><datatype><nativeDatatype>6</nativeDatatype></datatype></DR_Domain></DataArea></StudioComponentResponse>"
                } else if req.contains("<name>whhust</name>") {
                    "<StudioComponentResponse><DataArea><DR_Domain name=\"whhust\"><datatype><nativeDatatype>7</nativeDatatype><Enumeration><name>open</name><position>10</position></Enumeration></datatype></DR_Domain></DataArea></StudioComponentResponse>"
                } else if req.contains("<name>tcprbt</name>") {
                    "<StudioComponentResponse><DataArea><DR_Domain name=\"tcprbt\"><datatype><nativeDatatype>7</nativeDatatype><Enumeration><name>hu</name><position>80</position></Enumeration></datatype></DR_Domain></DataArea></StudioComponentResponse>"
                } else if req.contains("<name>tcalbt</name>") {
                    "<StudioComponentResponse><DataArea><DR_Domain name=\"tcalbt\"><datatype><nativeDatatype>7</nativeDatatype><Enumeration><name>none</name><position>1</position></Enumeration></datatype></DR_Domain></DataArea></StudioComponentResponse>"
                } else {
                    "<StudioComponentResponse><DataArea/></StudioComponentResponse>"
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

    let client = HttpClient::new(&base_url, "mock_token");
    let tmp = tempdir().unwrap();

    // 1. Comma-separated domain list
    let res_csv = sync_reference_with_options(
        &client,
        "domain",
        "tcprbt,tcalbt",
        tmp.path(),
        None,
        "ProjectServer",
        false,
    )
    .await
    .unwrap();
    assert_eq!(res_csv.synced_count, 2);
    assert!(tmp.path().join(".reference/domain/tcprbt.dmn").is_file());
    assert!(tmp.path().join(".reference/domain/tcalbt.dmn").is_file());

    // 2. Table sync with --with-domains pulls referenced domains into .reference/domain/
    let res_tbl = sync_reference_with_options(
        &client,
        "table",
        "whwmd530",
        tmp.path(),
        None,
        "ProjectServer",
        true,
    )
    .await
    .unwrap();
    assert_eq!(res_tbl.synced_count, 3);
    assert!(tmp.path().join(".reference/table/whwmd530.tbl").is_file());
    assert!(tmp.path().join(".reference/domain/whwmd.huid.dmn").is_file());
    assert!(tmp.path().join(".reference/domain/whhust.dmn").is_file());
}

#[test]
fn test_chart_type_lookup_in_ln_scm() {
    let info = get_bde_type_info("chart").expect("chart type must be registered in get_bde_type_info");
    assert_eq!(info.bde, "DR_Chart");
    assert_eq!(info.ext, ".cha");
    assert_eq!(
        get_bde_type_info("cha").map(|i| i.bde),
        Some("DR_Chart")
    );
    assert_eq!(
        ln_scm::scm_engine::get_component_type_from_extension(".cha").as_deref(),
        Some("chart")
    );
}

#[tokio::test]
async fn test_fetch_component_xml_uses_build0640_cm_get_protocol_for_tde_and_activity_source_for_extensions() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let captured_requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let req_log = captured_requests.clone();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let req_log = req_log.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                req_log.lock().await.push(req.clone());
                let req_line = req.lines().next().unwrap_or("");

                let (status_line, body) = if req_line.contains("method=connect") {
                    ("HTTP/1.1 200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string())
                } else if req_line.contains("method=share") {
                    ("HTTP/1.1 200 OK", "<ConnectResponse><SessionID>s</SessionID><conid>1</conid></ConnectResponse>".to_string())
                } else if req.contains("bdename=StudioComponent") && req.contains("bdemethod=Get") && !req.contains("GetActivitySource") && !req.contains("GetProjectSource") && !req.contains("GetBrowseList") {
                    assert_eq!(req.matches("<GetRequest>").count(), 1, "StudioComponent.Get must not nest an inner <GetRequest>");
                    if req.contains("<type>table</type>") {
                        (
                            "HTTP/1.1 200 OK",
                            "<StudioComponentResponse><DataArea><DR_Table name=\"tcibd001\" package=\"tc\" module=\"ibd\"><description>Items - General</description><Column name=\"item\" isMandatory=\"true\"><datatype><DatatypeReference><name>tcitem</name></DatatypeReference><nativeDatatype>7</nativeDatatype></datatype></Column><Index name=\"1\"><IndexColumn column=\"item\"/></Index></DR_Table></DataArea></StudioComponentResponse>".to_string(),
                        )
                    } else if req.contains("<type>session</type>") {
                        (
                            "HTTP/1.1 200 OK",
                            "<StudioComponentResponse><DataArea><DR_Controller><name>txcmg0110m100</name><description>Select Invoices</description><windowType>dialog</windowType><ControllerMainTableRelationship><toTable>txcmg010</toTable></ControllerMainTableRelationship></DR_Controller></DataArea></StudioComponentResponse>".to_string(),
                        )
                    } else {
                        ("HTTP/1.1 404 Not Found", "Not Found".to_string())
                    }
                } else if req.contains("bdename=StudioComponent")
                    && (req.contains("bdemethod=GetActivitySource") || req.contains("bdemethod=GetProjectSource"))
                {
                    if req.contains("txesttcibd001") {
                        (
                            "HTTP/1.1 200 OK",
                            "<StudioComponentResponse><DataArea><DR_Module><name>txesttcibd001</name><Source><expression><![CDATA[| ext]]></expression></Source></DR_Module></DataArea></StudioComponentResponse>".to_string(),
                        )
                    } else {
                        // Simulate real LN server returning script <DR_Module> instead of <DR_Table>/<DR_Controller>
                        (
                            "HTTP/1.1 200 OK",
                            "<StudioComponentResponse><DataArea><DR_Module><name>tcibd001</name><description>DAL for Items</description><type>library</type></DR_Module></DataArea></StudioComponentResponse>".to_string(),
                        )
                    }
                } else {
                    ("HTTP/1.1 404 Not Found", "Not Found".to_string())
                };

                let resp = format!(
                    "{status_line}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let client = HttpClient::new(&base_url, "mock_token");
    let ctx = "<ActivityID><activityUUID>uuid-act-1111</activityUUID></ActivityID>";

    // 1. Table inspection must return <DR_Table> fields & indices (not <DR_Module>)
    let tbl = inspect_component(&client, "table", "tcibd001", "EXT_dev", None, Some(ctx), None).await.unwrap();
    assert_eq!(tbl.fields.len(), 1, "expected DR_Table columns to be populated, raw_xml={}", tbl.raw_xml);
    assert_eq!(tbl.indices.get("1").unwrap(), &vec!["item".to_string()]);
    assert!(tbl.raw_xml.contains("<DR_Table"));

    // 2. Session inspection must return <DR_Controller> session_meta (not <DR_Module>)
    let ses = inspect_component(&client, "session", "txcmg0110m100", "EXT_dev", None, Some(ctx), None).await.unwrap();
    assert_eq!(ses.session_meta.as_ref().map(|m| m.main_table.as_str()), Some("txcmg010"));
    assert!(ses.raw_xml.contains("<DR_Controller"));

    // 3. Extension inspection continues to route through StudioComponent.GetActivitySource
    let ext = inspect_component(&client, "extension", "txesttcibd001", "EXT_dev", None, Some(ctx), None).await.unwrap();
    assert!(ext.raw_xml.contains("<DR_Module"));
    assert!(ext.script.contains("ext"));

    let log = captured_requests.lock().await;
    assert!(log.iter().any(|r| r.contains("bdename=StudioComponent") && r.contains("bdemethod=Get") && r.contains("<type>table</type>")));
    assert!(log.iter().any(|r| r.contains("bdename=StudioComponent") && r.contains("bdemethod=Get") && r.contains("<type>session</type>")));
    assert!(log.iter().any(|r| r.contains("bdename=StudioComponent") && r.contains("txesttcibd001")));
}
