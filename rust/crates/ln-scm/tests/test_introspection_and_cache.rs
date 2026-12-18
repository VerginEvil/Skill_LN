use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use ln_eclipse_compat::AdminFile;
use ln_jca::client::HttpClient;
use ln_scm::explorer::{
    inspect_component_with_options, sync_reference_with_options, InspectOptions,
};
use ln_scm::introspection::{
    get_cdf_fields, get_component_details, get_ext_custom_form_commands, get_ext_form_fields,
    get_max_report_tiv, get_max_tiv, get_module_source, get_object_list, has_permission,
    has_permission_for_component, is_checkbox_domain, resolve_online_references,
    ComponentDetailRequest, OnlineValidationOptions,
};

#[derive(Default)]
struct MockIntrospectionState {
    share_targets: Vec<String>,
    bde_requests: Vec<(String, String, String, String)>, // (bde, method, conid, body)
    browse_filters: Vec<String>,
    get_source_requests: Vec<String>,
    fail_get_component_details: bool,
}

async fn start_introspection_mock_server(
    fail_get_component_details: bool,
) -> (String, Arc<Mutex<MockIntrospectionState>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}/TENANT/LN/webservice", addr.port());

    let state = Arc::new(Mutex::new(MockIntrospectionState {
        fail_get_component_details,
        ..Default::default()
    }));
    let st_bg = state.clone();
    let share_counter = Arc::new(AtomicUsize::new(1));

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let st = st_bg.clone();
            let sc = share_counter.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                let req_line = raw.lines().next().unwrap_or("");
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
                let conid = req_line
                    .split("conid=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .unwrap_or("")
                    .to_string();

                let (status, headers, body) = if req_line.contains("method=connect") {
                    (
                        "200 OK",
                        "Set-Cookie: JSESSIONID=s_intro; Path=/\r\nContent-Type: application/xml\r\n",
                        "<ConnectResponse><SessionID>s</SessionID><conid>0</conid></ConnectResponse>".to_string(),
                    )
                } else if req_line.contains("method=share") {
                    let cid = sc.fetch_add(1, Ordering::SeqCst);
                    st.lock().await.share_targets.push(req_line.to_string());
                    (
                        "200 OK",
                        "Content-Type: application/xml\r\n",
                        format!("<ConnectResponse><SessionID>s</SessionID><conid>{cid}</conid></ConnectResponse>"),
                    )
                } else if req_line.contains("method=bdecall") {
                    let req_body = raw.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                    let decoded_body = url_decode_form_body(&req_body);
                    let mut guard = st.lock().await;
                    guard.bde_requests.push((
                        bde.clone(),
                        method.clone(),
                        conid.clone(),
                        decoded_body.clone(),
                    ));

                    match (bde.as_str(), method.as_str()) {
                        ("FglStudio", "GetComponentDetails") => {
                            if guard.fail_get_component_details {
                                (
                                    "500 Internal Server Error",
                                    "Content-Type: application/xml\r\n",
                                    "<error><message>GetComponentDetails unavailable</message></error>".to_string(),
                                )
                            } else {
                                // Echo back each requested <Component> with exists=true
                                let mut comps_xml = String::new();
                                for chunk in decoded_body.split("<Component>").skip(1) {
                                    let comp_block = chunk.split("</Component>").next().unwrap_or("");
                                    let ctype = comp_block
                                        .split("<type>")
                                        .nth(1)
                                        .and_then(|s| s.split("</type>").next())
                                        .unwrap_or("table");
                                    let cname = comp_block
                                        .split("<name>")
                                        .nth(1)
                                        .and_then(|s| s.split("</name>").next())
                                        .unwrap_or("");
                                    if !cname.is_empty() {
                                        comps_xml.push_str(&format!(
                                            "<Component><type>{ctype}</type><name>{cname}</name><versionID>10.8_REL</versionID><description>Desc {cname}</description><exists>true</exists></Component>"
                                        ));
                                    }
                                }
                                (
                                    "200 OK",
                                    "Content-Type: application/xml\r\n",
                                    format!("<FglStudioResponse><DataArea><ComponentList><Components>{comps_xml}</Components></ComponentList></DataArea></FglStudioResponse>"),
                                )
                            }
                        }
                        ("StudioComponent", "GetBrowseList") => {
                            guard.browse_filters.push(decoded_body.clone());
                            let resp = if decoded_body.contains("tcitem") || decoded_body.contains("tcgen.item") || decoded_body.contains("tcibd001") {
                                "<GetBrowseListResponse><DataArea><Component><name>tcitem</name><type>domain</type><package>tc</package><versionID>10.8_REL</versionID></Component><Component><name>tcgen.item</name><type>label</type><package>tc</package><versionID>10.8_REL</versionID></Component><Component><name>tcibd001</name><type>table</type><package>tc</package><versionID>10.8_REL</versionID></Component></DataArea></GetBrowseListResponse>"
                            } else {
                                "<GetBrowseListResponse><DataArea/></GetBrowseListResponse>"
                            };
                            ("200 OK", "Content-Type: application/xml\r\n", resp.to_string())
                        }
                        ("FglStudio", "GetCDFFields") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioResponse><DataArea><FglStudio><Column name=\"cdf_note\" isMandatory=\"false\"><datatype name=\"tcmcs.str50\" nativeDatatype=\"1\"><Facet><type>maxLength</type><value>50</value></Facet></datatype><description>Customer Note</description><descriptionReference>tx.cdf_note</descriptionReference></Column></FglStudio></DataArea></FglStudioResponse>".to_string(),
                        ),
                        ("FglStudio", "GetExtFormFields") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioResponse><DataArea><FglStudio><FormField><fieldName>tcibd001.cdf_ext</fieldName><fieldLabel>cdf_ext</fieldLabel><domain>tcmcs.str20</domain><nativeDatatype>1</nativeDatatype><groupID>1</groupID><sequence>99</sequence></FormField></FglStudio></DataArea></FglStudioResponse>".to_string(),
                        ),
                        ("FglStudio", "GetExtCustomFormCommands") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioResponse><DataArea><FglStudio><FormCommand><name>ext_sync</name><description>Sync Extension</description><descriptionReference>tx.ext_sync</descriptionReference><type>2</type><activationType>1</activationType><activationName>sync.exec</activationName><showAsButton>true</showAsButton></FormCommand></FglStudio></DataArea></FglStudioResponse>".to_string(),
                        ),
                        ("FglStudio", "getMaxTiv") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioShowResponse><DataArea><FglStudio><tivLevel>1070</tivLevel></FglStudio></DataArea></FglStudioShowResponse>".to_string(),
                        ),
                        ("FglStudio", "getMaxReportTiv") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioShowResponse><DataArea><FglStudio><tivLevel>1060</tivLevel></FglStudio></DataArea></FglStudioShowResponse>".to_string(),
                        ),
                        ("FglStudio", "isCheckboxDomain") => {
                            let val = if decoded_body.contains("tcyesno") { "1" } else { "0" };
                            (
                                "200 OK",
                                "Content-Type: application/xml\r\n",
                                format!("<FglStudioResponse><DataArea><FglStudio><RetVal>{val}</RetVal></FglStudio></DataArea></FglStudioResponse>"),
                            )
                        }
                        ("FglStudio", "hasPermission") | ("FglStudio", "hasPermissionForComponent") => {
                            let val = if decoded_body.contains("denied") { "no" } else { "yes" };
                            (
                                "200 OK",
                                "Content-Type: application/xml\r\n",
                                format!("<FglStudioResponse><DataArea><FglStudio><RetVal>{val}</RetVal></FglStudio></DataArea></FglStudioResponse>"),
                            )
                        }
                        ("FglStudio", "GetObjectList") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<FglStudioResponse><DataArea><FglStudio><Object><name>otxcmg010</name><type>library</type><objectType>object</objectType><versionID>10.8_REL</versionID><status>compiled</status></Object></FglStudio></DataArea></FglStudioResponse>".to_string(),
                        ),
                        ("DR_Module", "GetActivitySource") | ("DR_Module", "GetProjectSource") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<DR_ModuleResponse><DataArea><DR_Module><name>txcmglib01</name><Source><expression><![CDATA[function extern void mod_fn() {}]]></expression></Source></DR_Module></DataArea></DR_ModuleResponse>".to_string(),
                        ),
                        ("SoftwareProject_V2", "Show") => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            "<SoftwareProject_V2ShowResponse><DataArea><SoftwareProject_V2><projectName>PROJ_T05</projectName><projectVersionID>10.8_PRD_VRC</projectVersionID><applicationRelease>10.8_PRD_VRC</applicationRelease><developmentRepositoryAddress>PROJ_T05_dev</developmentRepositoryAddress></SoftwareProject_V2></DataArea></SoftwareProject_V2ShowResponse>".to_string(),
                        ),
                        ("StudioComponent", "GetProjectSource") | ("StudioComponent", "GetActivitySource") => {
                            guard.get_source_requests.push(decoded_body.clone());
                            let comp_xml = component_xml_fixture(&decoded_body);
                            (
                                "200 OK",
                                "Content-Type: application/xml\r\n",
                                format!("<StudioComponentResponse><DataArea>{comp_xml}</DataArea></StudioComponentResponse>"),
                            )
                        }
                        _ => (
                            "200 OK",
                            "Content-Type: application/xml\r\n",
                            format!("<{bde}Response><DataArea><Ok/></DataArea></{bde}Response>"),
                        ),
                    }
                } else {
                    ("200 OK", "Content-Type: text/plain\r\n", "pong".to_string())
                };

                let resp = format!(
                    "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    (base_url, state)
}

fn url_decode_form_body(input: &str) -> String {
    let raw = input
        .split('&')
        .find_map(|p| p.strip_prefix("xml="))
        .unwrap_or(input);
    let s = raw.replace('+', " ");
    let mut out = String::new();
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let h1 = bytes.next().unwrap_or(b'0');
            let h2 = bytes.next().unwrap_or(b'0');
            if let Ok(v) = u8::from_str_radix(&format!("{}{}", h1 as char, h2 as char), 16) {
                out.push(v as char);
            }
        } else {
            out.push(b as char);
        }
    }
    out
}

fn component_xml_fixture(req_xml: &str) -> String {
    let cname = req_xml
        .split("<name>")
        .nth(1)
        .and_then(|s| s.split("</name>").next())
        .unwrap_or("");
    let ctype = req_xml
        .split("<type>")
        .nth(1)
        .and_then(|s| s.split("</type>").next())
        .unwrap_or("table");

    match ctype {
        "table" => format!(
            "<DR_Table><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Table {cname}</description><descriptionReference>{cname}</descriptionReference><application>tx</application>\
            <Column><name>item</name><description>Item</description><descriptionReference>{cname}.item</descriptionReference><isMandatory>true</isMandatory><isPrimaryKey>true</isPrimaryKey><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype><Facet><type>maxLength</type><value>16</value></Facet></datatype></Column>\
            <Index><name>1</name><isPrimaryKey>true</isPrimaryKey><isUnique>true</isUnique><IndexColumn><column>item</column><position>1</position></IndexColumn></Index>\
            <TableRelationship><name>ref_tcibd001</name><toTable>tcibd001</toTable><companyField>{cname}.comp</companyField><TableRelationshipColumn><from>item</from><to>item</to></TableRelationshipColumn></TableRelationship>\
            <DR_Module><Source><expression><![CDATA[function extern long before.save.object() {{ return(0) }}]]></expression></Source></DR_Module></DR_Table>"
        ),
        "domain" => format!(
            "<DR_Domain><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Domain {cname}</description><application>tx</application>\
            <datatype><nativeDatatype>7</nativeDatatype><Facet><type>totalDigits</type><value>4</value></Facet><Facet><type>maxLength</type><value>12</value></Facet></datatype>\
            <Enumeration><name>open</name><position>10</position><description>Open</description><descriptionReference>tx.open</descriptionReference></Enumeration></DR_Domain>"
        ),
        "label" => format!(
            "<DR_Label><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Label {cname}</description><application>tx</application>\
            <LabelVariant><context>1</context><language>2</language><height>1</height><length>15</length><keyword>LBL</keyword><description>Short Label</description><isActive>1</isActive></LabelVariant>\
            <LabelVariant><context>10</context><language>2</language><height>1</height><length>25</length><keyword>LBLCMD</keyword><description>Command Label</description><isActive>1</isActive></LabelVariant></DR_Label>"
        ),
        "session" => format!(
            "<DR_Controller><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Session {cname}</description><application>tx</application><windowType>2</windowType><subType>1</subType><toTable>txcmg101</toTable>\
            <Form><FormGroup><groupID>1</groupID><groupHeader>Main Group</groupHeader></FormGroup>\
            <FormField><fieldName>txcmg101.item</fieldName><fieldLabel>item</fieldLabel><groupID>1</groupID><sequence>10</sequence></FormField>\
            <FormCommand><name>cmd_run</name><description>Run</description><descriptionReference>tx.cmd_run</descriptionReference><type>2</type><activationType>1</activationType><activationName>do.run</activationName><showAsButton>true</showAsButton></FormCommand></Form>\
            <StandardCommand><name>add.set</name><active>true</active></StandardCommand>\
            <ControllerReportRelationship><report>rtxcmg110111000</report><group>1</group></ControllerReportRelationship>\
            <ControllerSynchronizedChildRelationship><toSession>txcmg1102m000</toSession></ControllerSynchronizedChildRelationship>\
            <DR_Module><Source><expression><![CDATA[before.program:\n]]></expression></Source></DR_Module></DR_Controller>"
        ),
        "report" => format!(
            "<DR_Report><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Report {cname}</description><application>tx</application><table>txcmg101</table>\
            <PageSetup><Paper><width>132</width><height>-1</height></Paper></PageSetup>\
            <InputField><fieldname>txcmg101.item</fieldname><domain>tcitem</domain><sortSequence>1</sortSequence></InputField>\
            <Layout><layoutType>4</layoutType><sequence>1</sequence><rows>2</rows><columns>132</columns><PhysicalReportLayout><ReportOutputField><printExpression>txcmg101.item</printExpression><domain>tcitem</domain></ReportOutputField></PhysicalReportLayout></Layout>\
            <Source><expression><![CDATA[detail.1:\nbefore.layout:\n]]></expression></Source></DR_Report>"
        ),
        "menu" => format!(
            "<DR_Menu><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Menu {cname}</description><application>tx</application>\
            <MenuChoice><position>10</position><menuFieldType>1</menuFieldType><menuFieldName>txcmg1101m000</menuFieldName><description>Maintain</description><isActive>true</isActive></MenuChoice></DR_Menu>"
        ),
        "message" => format!(
            "<DR_Message><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Message {cname}</description><application>tx</application><severity>3</severity><hasHelp>false</hasHelp>\
            <MessageTranslation><language>2</language><description>Invalid item</description></MessageTranslation></DR_Message>"
        ),
        "question" => format!(
            "<DR_Question><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Question {cname}</description><application>tx</application><severity>2</severity><domain>tcyesno</domain><defaultAnswer>yes</defaultAnswer><hasHelp>false</hasHelp>\
            <QuestionTranslation><language>2</language><description>Proceed?</description></QuestionTranslation></DR_Question>"
        ),
        "library" => format!(
            "<DR_Module><name>{cname}</name><type>library</type><versionID>10.8_PRD_VRC</versionID><description>Library {cname}</description><application>tx</application>\
            <ModuleRelationship><moduleName>itxcmg001</moduleName><position>1</position></ModuleRelationship>\
            <Source><sourceType>6</sourceType><expressionLanguageType>Baan4C</expressionLanguageType><expression><![CDATA[function extern void lib_fn() {{}}]]></expression></Source></DR_Module>"
        ),
        "function" => format!(
            "<DR_Module><name>{cname}</name><type>function</type><versionID>10.8_PRD_VRC</versionID><description>Function {cname}</description><application>tx</application>\
            <Source><sourceType>6</sourceType><expressionLanguageType>Baan4C</expressionLanguageType><expression><![CDATA[function long helper() {{ return(0) }}]]></expression></Source></DR_Module>"
        ),
        "additional" => format!(
            "<DR_AdditionalFile><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>Additional {cname}</description><application>tx</application><isEditable>true</isEditable><includeContent>true</includeContent><keyword1>CFG</keyword1><FileContent><FileString><position>1</position><base64EncodedString>aGVsbG8=</base64EncodedString></FileString></FileContent></DR_AdditionalFile>"
        ),
        "businessobject" => format!(
            "<DR_BusinessObject><name>{cname}</name><versionID>10.8_PRD_VRC</versionID><description>BOD {cname}</description><application>tx</application><businessObject>{cname}</businessObject><typeOfBusinessObject>document</typeOfBusinessObject><schemaVersion>1.0</schemaVersion><maintainedInStudio>true</maintainedInStudio></DR_BusinessObject>"
        ),
        _ => format!("<Unknown><name>{cname}</name></Unknown>"),
    }
}

#[tokio::test]
async fn test_get_component_details_batches_at_20_and_0640_introspection_bdes() {
    let (base_url, state) = start_introspection_mock_server(false).await;
    let client = HttpClient::new(&base_url, "tok");
    let ctx_xml = "<ActivityID><activityUUID>uuid-t05</activityUUID></ActivityID>";

    // 1. 45 items -> must batch into 3 calls (20 + 20 + 5) over PROJ_T05_dev with ActivityID
    let reqs: Vec<ComponentDetailRequest> = (1..=45)
        .map(|i| ComponentDetailRequest {
            comp_type: "label".to_string(),
            name: format!("txcmg.lbl{i:02}"),
        })
        .collect();
    let details = get_component_details(&client, &reqs, "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(details.len(), 45);
    assert!(details.iter().all(|d| d.exists));

    assert_eq!(client.resolve_conid("PROJ_T05_dev").await.unwrap(), "1");
    {
        let st = state.lock().await;
        assert!(!st.share_targets.is_empty(), "Expected method=share for PROJ_T05_dev");
        let gcd_calls: Vec<_> = st
            .bde_requests
            .iter()
            .filter(|(b, m, _, _)| b == "FglStudio" && m == "GetComponentDetails")
            .collect();
        assert_eq!(gcd_calls.len(), 3, "45 components must batch into 3 requests of 20/20/5");
        assert!(gcd_calls.iter().all(|(_, _, cid, _)| cid == "1"), "Must route through PROJ_T05_dev conid=1");
        assert_eq!(gcd_calls[0].3.matches("<Component>").count(), 20);
        assert_eq!(gcd_calls[1].3.matches("<Component>").count(), 20);
        assert_eq!(gcd_calls[2].3.matches("<Component>").count(), 5);
        assert!(gcd_calls.iter().all(|(_, _, _, body)| body.contains("uuid-t05")));
    }

    // 2. GetCDFFields
    let cdfs = get_cdf_fields(&client, "tcibd001", "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(cdfs.len(), 1);
    assert_eq!(cdfs[0].name, "cdf_note");
    assert_eq!(cdfs[0].domain, "tcmcs.str50");
    assert_eq!(cdfs[0].max_length, "50");

    // 3. GetExtFormFields & GetExtCustomFormCommands
    let ext_fields = get_ext_form_fields(&client, "tcibd0101m000", "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(ext_fields.len(), 1);
    assert_eq!(ext_fields[0].name, "tcibd001.cdf_ext");

    let ext_cmds =
        get_ext_custom_form_commands(&client, "tcibd0101m000", "PROJ_T05_dev", Some(ctx_xml))
            .await
            .unwrap();
    assert_eq!(ext_cmds.len(), 1);
    assert_eq!(ext_cmds[0].name, "ext_sync");

    // Verify <packageCode>tc</packageCode><moduleCode>ibd</moduleCode><sessionCode>0101m000</sessionCode>
    {
        let st = state.lock().await;
        let ext_req = st
            .bde_requests
            .iter()
            .find(|(b, m, _, _)| b == "FglStudio" && m == "GetExtFormFields")
            .unwrap();
        assert!(ext_req.3.contains("<packageCode>tc</packageCode>"));
        assert!(ext_req.3.contains("<moduleCode>ibd</moduleCode>"));
        assert!(ext_req.3.contains("<sessionCode>0101m000</sessionCode>"));
    }

    // 4. getMaxTiv / getMaxReportTiv
    let tiv = get_max_tiv(&client, "tx", "table", "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(tiv.tiv_level, "1070");
    assert_eq!(tiv.numeric_level, Some(1070));

    let rtiv = get_max_report_tiv(&client, "tx", "report", "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(rtiv.tiv_level, "1060");

    // 5. isCheckboxDomain
    assert!(is_checkbox_domain(&client, "tcyesno", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());
    assert!(!is_checkbox_domain(&client, "tcitem", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());

    // 6. hasPermission / hasPermissionForComponent
    assert!(has_permission(&client, "tx", "table", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());
    assert!(!has_permission(&client, "denied", "table", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());
    assert!(has_permission_for_component(&client, "table", "txcmg101", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());
    assert!(!has_permission_for_component(&client, "table", "denied001", "PROJ_T05_dev", Some(ctx_xml)).await.unwrap());

    // 7. GetObjectList & DR_Module.GetActivitySource / GetProjectSource
    let objs = get_object_list(&client, "tx", "library", "txcmglib01", "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert_eq!(objs.len(), 1);
    assert_eq!(objs[0].name, "otxcmg010");

    let act_src = get_module_source(&client, "library", "txcmglib01", Some("10.8_PRD_VRC"), "PROJ_T05_dev", Some(ctx_xml))
        .await
        .unwrap();
    assert!(act_src.contains("mod_fn"));
    let proj_src = get_module_source(&client, "library", "txcmglib01", Some("10.8_PRD_VRC"), "PROJ_T05_dev", None)
        .await
        .unwrap();
    assert!(proj_src.contains("mod_fn"));

    let st = state.lock().await;
    assert!(st.bde_requests.iter().any(|(b, m, _, _)| b == "DR_Module" && m == "GetActivitySource"));
    assert!(st.bde_requests.iter().any(|(b, m, _, _)| b == "DR_Module" && m == "GetProjectSource"));
}

#[tokio::test]
async fn test_targeted_online_validation_ttl_cache_and_prefix_fallback() {
    let (base_url, state) = start_introspection_mock_server(false).await;
    let client = HttpClient::new(&base_url, "tok");

    let td = tempdir().unwrap();
    let ws = td.path();
    fs::create_dir_all(ws.join(".metadata")).unwrap();
    let act_dir = ws.join("T05_ACT [PROJ_T05]");
    fs::create_dir_all(act_dir.join("tx/table/cmg")).unwrap();
    fs::create_dir_all(act_dir.join(".settings")).unwrap();
    fs::write(
        act_dir.join(".settings/properties.index"),
        "activityUUID=uuid-t05\nTaskName=T05_ACT\nDevelopmentTimeRepositoryAddress=PROJ_T05_dev\n",
    )
    .unwrap();
    fs::write(
        act_dir.join("tx/table/cmg/txcmg101.tbl"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Table><name>txcmg101</name><descriptionReference>tcgen.item</descriptionReference><Column><name>item</name><datatype><name>tcitem</name><nativeDatatype>7</nativeDatatype></datatype><descriptionReference>tcgen.item</descriptionReference></Column><TableRelationship><toTable>tcibd001</toTable></TableRelationship></DR_Table>"#,
    )
    .unwrap();
    AdminFile::new().save_to_path(&act_dir.join(".admin")).unwrap();

    // 1. First pass: resolves only referenced items via GetComponentDetails, never full tc % scan
    let res1 = resolve_online_references(
        &client,
        &act_dir,
        &OnlineValidationOptions {
            cache_dir: Some(ws.to_path_buf()),
            no_cache: false,
            check_tiv: true,
            check_permissions: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res1.labels.contains("tcgen.item"));
    assert!(res1.domains.contains("tcitem"));
    assert!(res1.components.contains(&("table".to_string(), "tcibd001".to_string())));
    assert!(ws.join(".ln_online_cache.json").is_file());

    {
        let st = state.lock().await;
        assert!(st.browse_filters.is_empty(), "Targeted GetComponentDetails must avoid browse % dumps");
        assert!(st.bde_requests.iter().any(|(b, m, _, _)| b == "FglStudio" && m == "GetComponentDetails"));
        assert!(st.bde_requests.iter().any(|(b, m, _, _)| b == "FglStudio" && m == "getMaxTiv"));
        assert!(st.bde_requests.iter().any(|(b, m, _, _)| b == "FglStudio" && m == "hasPermissionForComponent"));
    }

    // 2. Second pass with cache enabled: zero GetComponentDetails network hits
    state.lock().await.bde_requests.clear();
    let res2 = resolve_online_references(
        &client,
        &act_dir,
        &OnlineValidationOptions {
            cache_dir: Some(ws.to_path_buf()),
            no_cache: false,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res2.labels.contains("tcgen.item"));
    assert!(res2.domains.contains("tcitem"));
    assert!(
        state.lock().await.bde_requests.is_empty(),
        "5-minute TTL cache must eliminate repeated server calls"
    );

    // 3. Third pass with no_cache=true: bypasses cache and hits GetComponentDetails again
    let res3 = resolve_online_references(
        &client,
        &act_dir,
        &OnlineValidationOptions {
            cache_dir: Some(ws.to_path_buf()),
            no_cache: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res3.labels.contains("tcgen.item"));
    assert!(
        state
            .lock()
            .await
            .bde_requests
            .iter()
            .any(|(b, m, _, _)| b == "FglStudio" && m == "GetComponentDetails"),
        "no_cache=true must bypass TTL cache"
    );

    // 4. Fallback when GetComponentDetails errors: uses targeted prefix browse (never bare '%')
    let (fb_url, fb_state) = start_introspection_mock_server(true).await;
    let fb_client = HttpClient::new(&fb_url, "tok");
    let res_fb = resolve_online_references(
        &fb_client,
        &act_dir,
        &OnlineValidationOptions {
            cache_dir: Some(ws.to_path_buf()),
            no_cache: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(res_fb.labels.contains("tcgen.item"));
    assert!(res_fb.domains.contains("tcitem"));
    let fb_filters = fb_state.lock().await.browse_filters.clone();
    assert!(!fb_filters.is_empty());
    assert!(
        fb_filters.iter().all(|f| !f.contains("LIKE '%'")),
        "Targeted prefix fallback must never issue bare '%' catalog dumps: {fb_filters:?}"
    );
}

#[tokio::test]
async fn test_inspect_component_all_12_types_with_cdf_ext_and_no_dd_mutation() {
    let (base_url, state) = start_introspection_mock_server(false).await;
    let client = HttpClient::new(&base_url, "tok");

    let cases = vec![
        ("table", "txcmg101"),
        ("domain", "txcmg.stat"),
        ("label", "txcmg.lbl1"),
        ("session", "txcmg1101m000"),
        ("report", "rtxcmg110111000"),
        ("menu", "txcmg0001m00"),
        ("message", "txcmg0001"),
        ("question", "txcmg0002"),
        ("library", "txcmglib01"),
        ("function", "itxcmg001"),
        ("additional", "txcmgcfg"),
        ("businessobject", "txcmgbod"),
    ];

    for (ctype, cname) in cases {
        let with_cdf = ctype == "table";
        let with_ext = ctype == "session";
        let insp = inspect_component_with_options(
            &client,
            ctype,
            cname,
            "PROJ_T05_dev",
            None,
            Some("<ActivityID><activityUUID>uuid-t05</activityUUID></ActivityID>"),
            None,
            InspectOptions { with_cdf, with_ext },
        )
        .await
        .unwrap();

        assert_eq!(insp.name, cname);
        assert_eq!(insp.comp_type, ctype);
        assert_eq!(insp.version_id, "10.8_PRD_VRC");
        match ctype {
            "table" => {
                assert_eq!(insp.fields.len(), 1);
                assert_eq!(insp.index_details.len(), 1);
                assert_eq!(insp.table_relationships.len(), 1);
                assert_eq!(insp.cdf_fields.len(), 1);
                assert_eq!(insp.cdf_fields[0].name, "cdf_note");
            }
            "domain" => {
                assert_eq!(insp.datatype, "7");
                assert_eq!(insp.facets.get("totalDigits").map(String::as_str), Some("4"));
                assert!(insp.enums.contains_key("open"));
            }
            "label" => {
                assert_eq!(insp.label_variants.len(), 2);
                assert_eq!(insp.label_variants[1].context, "10");
            }
            "session" => {
                let sm = insp.session_meta.as_ref().expect("session_meta");
                assert_eq!(sm.main_table, "txcmg101");
                assert_eq!(sm.form_groups.len(), 1);
                assert_eq!(sm.form_fields.len(), 1);
                assert_eq!(sm.form_commands.len(), 1);
                assert_eq!(sm.reports.len(), 1);
                assert_eq!(sm.synchronized_children.len(), 1);
                assert_eq!(insp.ext_form_fields.len(), 1);
                assert_eq!(insp.ext_custom_form_commands.len(), 1);
            }
            "report" => {
                let rm = insp.report_meta.as_ref().expect("report_meta");
                assert_eq!(rm.table, "txcmg101");
                assert_eq!(rm.paper_width, "132");
                assert_eq!(rm.input_fields.len(), 1);
                assert_eq!(rm.layouts.len(), 1);
            }
            "menu" => {
                assert_eq!(insp.menu_choices.len(), 1);
                assert_eq!(insp.menu_choices[0].target, "txcmg1101m000");
            }
            "message" => {
                let mm = insp.message_meta.as_ref().expect("message_meta");
                assert_eq!(mm.severity, "3");
                assert_eq!(mm.translations.len(), 1);
            }
            "question" => {
                let qm = insp.question_meta.as_ref().expect("question_meta");
                assert_eq!(qm.domain, "tcyesno");
                assert_eq!(qm.default_answer, "yes");
                assert_eq!(qm.translations.len(), 1);
            }
            "library" | "function" => {
                let modm = insp.module_meta.as_ref().expect("module_meta");
                assert_eq!(modm.expression_language, "Baan4C");
                assert!(!insp.script.is_empty());
            }
            "additional" => {
                let am = insp.additional_meta.as_ref().expect("additional_meta");
                assert_eq!(am.keyword1, "CFG");
                assert!(am.is_editable);
            }
            "businessobject" => {
                let bm = insp.business_object_meta.as_ref().expect("business_object_meta");
                assert_eq!(bm.type_of_business_object, "document");
                assert_eq!(bm.schema_version, "1.0");
            }
            _ => unreachable!(),
        }
    }

    // Verify GetProjectSource/GetActivitySource never received hardcoded B61O_a_ext when base_vrc was None
    let src_reqs = state.lock().await.get_source_requests.clone();
    assert!(
        src_reqs.iter().all(|r| !r.contains("B61O_a_ext")),
        "inspect_component must not hardcode B61O_a_ext: {src_reqs:?}"
    );
}

#[tokio::test]
async fn test_sync_reference_batches_dd_cache_with_real_timestamp_and_resolved_release() {
    let (base_url, state) = start_introspection_mock_server(false).await;
    let client = HttpClient::new(&base_url, "tok");
    let td = tempdir().unwrap();

    let res = sync_reference_with_options(
        &client,
        "table",
        "txcmg101,txcmg102,txcmg103",
        td.path(),
        None,
        "PROJ_T05_dev",
        false,
    )
    .await
    .unwrap();
    assert_eq!(res.synced_count, 3);

    let dd_path = td.path().join(".ln_dd_cache.json");
    assert!(dd_path.is_file());
    let dd_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&dd_path).unwrap()).unwrap();
    let updated_at = dd_json["updated_at"].as_str().unwrap();
    assert_ne!(updated_at, "2026-11-12T00:00:00Z");
    assert!(updated_at.ends_with('Z') && updated_at.contains('T'));
    assert_eq!(dd_json["application_release"], "10.8_PRD_VRC");
    assert!(dd_json["tables"].get("txcmg101").is_some());
    assert!(dd_json["tables"].get("txcmg102").is_some());
    assert!(dd_json["tables"].get("txcmg103").is_some());

    let src_reqs = state.lock().await.get_source_requests.clone();
    assert!(
        src_reqs.iter().all(|r| r.contains("<versionID>10.8_PRD_VRC</versionID>")),
        "sync-reference must use resolved project application_release: {src_reqs:?}"
    );
}
