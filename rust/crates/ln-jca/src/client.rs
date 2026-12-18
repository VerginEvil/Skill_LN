use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE, SET_COOKIE, USER_AGENT};
use reqwest::Client;
use url::Url;

use crate::bde_manager::BdeParams;
use crate::error::{BdeExecutionError, JcaError};
use crate::security::assert_not_prohibited_operation;

pub const DEFAULT_USER_AGENT: &str = "JCAWebClient (LNStudio)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    Direct,
    ViaDaemon,
}

pub type TransportFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

pub type TokenRefreshCallback = Arc<
    dyn Fn(String) -> TransportFuture<'static, Result<String, JcaError>> + Send + Sync,
>;

#[derive(Debug, Clone)]
pub struct DaemonBdeRequest {
    pub backend: String,
    pub token: String,
    pub company: String,
    pub connection_point: String,
    pub bde_params: BdeParams,
}

pub trait DaemonTransport: Send + Sync {
    fn execute_bde<'a>(
        &'a self,
        req: DaemonBdeRequest,
    ) -> TransportFuture<'a, Result<String, JcaError>>;

    fn update_token<'a>(
        &'a self,
        _new_token: &'a str,
    ) -> TransportFuture<'a, Result<(), JcaError>> {
        Box::pin(async { Ok(()) })
    }
}

pub fn is_session_expired_error(err: &JcaError) -> bool {
    match err {
        JcaError::Auth(_) => true,
        JcaError::Bde(bde) => {
            if matches!(bde.status_code, Some(401) | Some(403) | Some(419) | Some(440)) {
                return true;
            }
            let combined = format!("{} {}", bde.message, bde.raw_response).to_lowercase();
            contains_session_expired_marker(&combined)
        }
        JcaError::Protocol(msg) => {
            let low = msg.to_lowercase();
            low.contains("401") || contains_session_expired_marker(&low)
        }
        _ => false,
    }
}

fn contains_session_expired_marker(lower: &str) -> bool {
    [
        "session expired",
        "invalid session",
        "session not found",
        "session timeout",
        "invalid conid",
        "conid not found",
        "not connected",
        "unauthorized",
    ]
    .iter()
    .any(|m| lower.contains(m))
}

#[derive(Debug, Clone, Default)]
pub struct ConnectOptions {
    pub company: Option<String>,
    pub environment: Option<String>,
    pub command: Option<String>,
    pub client_host: Option<String>,
    pub client_ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectResponse {
    pub company: String,
    pub company_desc: String,
    pub current_pack: String,
    pub first_day_of_week: String,
    pub ln_user: String,
    pub timeout: u32,
    pub conid: String,
    pub version: u32,
    pub raw_xml: String,
}

#[derive(Debug, Clone)]
pub struct ConnectionRegistry {
    pub primary_conid: Option<String>,
    pub named_conids: HashMap<String, String>,
    pub default_company: String,
}

impl Default for ConnectionRegistry {
    fn default() -> Self {
        Self {
            primary_conid: None,
            named_conids: HashMap::new(),
            default_company: "0".to_string(),
        }
    }
}

#[derive(Clone)]
pub struct HttpClient {
    base_url: String,
    access_token: Arc<Mutex<String>>,
    cookies: Arc<Mutex<HashMap<String, String>>>,
    client: Client,
    registry: Arc<Mutex<ConnectionRegistry>>,
    resolve_gate: Arc<tokio::sync::Mutex<()>>,
    refresh_gate: Arc<tokio::sync::Mutex<()>>,
    daemon_transport: Arc<Mutex<Option<Arc<dyn DaemonTransport>>>>,
    token_refresh_callback: Arc<Mutex<Option<TokenRefreshCallback>>>,
}

impl HttpClient {
    pub fn new(base_url: &str, access_token: &str) -> Self {
        let client = Client::builder()
            .use_rustls_tls()
            .build()
            .unwrap_or_else(|_| Client::new());

        let clean_base = base_url.trim_end_matches('/').to_string();

        Self {
            base_url: clean_base,
            access_token: Arc::new(Mutex::new(access_token.to_string())),
            cookies: Arc::new(Mutex::new(HashMap::new())),
            client,
            registry: Arc::new(Mutex::new(ConnectionRegistry::default())),
            resolve_gate: Arc::new(tokio::sync::Mutex::new(())),
            refresh_gate: Arc::new(tokio::sync::Mutex::new(())),
            daemon_transport: Arc::new(Mutex::new(None)),
            token_refresh_callback: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_client(base_url: &str, access_token: &str, client: Client) -> Self {
        let clean_base = base_url.trim_end_matches('/').to_string();
        Self {
            base_url: clean_base,
            access_token: Arc::new(Mutex::new(access_token.to_string())),
            cookies: Arc::new(Mutex::new(HashMap::new())),
            client,
            registry: Arc::new(Mutex::new(ConnectionRegistry::default())),
            resolve_gate: Arc::new(tokio::sync::Mutex::new(())),
            refresh_gate: Arc::new(tokio::sync::Mutex::new(())),
            daemon_transport: Arc::new(Mutex::new(None)),
            token_refresh_callback: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_token_refresh_callback(&self, cb: TokenRefreshCallback) {
        if let Ok(mut lock) = self.token_refresh_callback.lock() {
            *lock = Some(cb);
        }
    }

    pub fn clear_token_refresh_callback(&self) {
        if let Ok(mut lock) = self.token_refresh_callback.lock() {
            *lock = None;
        }
    }

    pub fn token_refresh_callback(&self) -> Option<TokenRefreshCallback> {
        self.token_refresh_callback.lock().ok().and_then(|g| g.clone())
    }

    pub async fn refresh_token_on_unauthorized(&self, failed_token: &str) -> Result<String, JcaError> {
        let _guard = self.refresh_gate.lock().await;
        let current = self.get_access_token();
        if !current.is_empty() && current != failed_token {
            return Ok(current);
        }
        let cb = self.token_refresh_callback().ok_or_else(|| {
            JcaError::Auth("Unauthorized (401) and no token refresh callback configured".into())
        })?;
        let new_tok = cb(failed_token.to_string()).await?;
        let trimmed = new_tok.trim();
        if trimmed.is_empty() {
            return Err(JcaError::Auth(
                "Token refresh callback returned an empty access token".into(),
            ));
        }
        self.set_access_token(trimmed);
        Ok(trimmed.to_string())
    }

    pub fn set_daemon_transport(&self, transport: Arc<dyn DaemonTransport>) {
        if let Ok(mut lock) = self.daemon_transport.lock() {
            *lock = Some(transport);
        }
    }

    pub fn clear_daemon_transport(&self) {
        if let Ok(mut lock) = self.daemon_transport.lock() {
            *lock = None;
        }
    }

    pub fn daemon_transport(&self) -> Option<Arc<dyn DaemonTransport>> {
        self.daemon_transport.lock().ok().and_then(|g| g.clone())
    }

    pub fn transport_mode(&self) -> TransportMode {
        if self.daemon_transport().is_some() {
            TransportMode::ViaDaemon
        } else {
            TransportMode::Direct
        }
    }

    pub fn default_company(&self) -> String {
        self.registry
            .lock()
            .map(|r| r.default_company.clone())
            .unwrap_or_else(|_| "0".to_string())
    }

    pub fn has_active_session(&self) -> bool {
        self.registry
            .lock()
            .map(|r| r.primary_conid.is_some() || !r.named_conids.is_empty())
            .unwrap_or(false)
    }

    pub fn clear_session(&self) {
        if let Ok(mut c) = self.cookies.lock() {
            c.clear();
        }
        if let Ok(mut reg) = self.registry.lock() {
            reg.primary_conid = None;
            reg.named_conids.clear();
        }
    }

    pub fn set_default_company(&self, company: &str) {
        let co = company.trim();
        if !co.is_empty() {
            if let Ok(mut reg) = self.registry.lock() {
                reg.default_company = co.to_string();
            }
        }
    }

    pub fn set_access_token(&self, token: &str) {
        if let Ok(mut lock) = self.access_token.lock() {
            *lock = token.to_string();
        }
    }

    pub fn get_access_token(&self) -> String {
        self.access_token.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn get_base_url(&self) -> &str {
        &self.base_url
    }

    fn get_cookie_header(&self) -> Option<String> {
        let lock = self.cookies.lock().ok()?;
        if lock.is_empty() {
            return None;
        }
        let cookie_str = lock
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ");
        Some(cookie_str)
    }

    fn record_cookies_from_headers(&self, headers: &HeaderMap) {
        let mut lock = match self.cookies.lock() {
            Ok(l) => l,
            Err(_) => return,
        };

        for val in headers.get_all(SET_COOKIE) {
            if let Ok(cookie_str) = val.to_str() {
                // Parse key=value before ';'
                let main_part = cookie_str.split(';').next().unwrap_or("").trim();
                if let Some(eq) = main_part.find('=') {
                    let k = main_part[..eq].trim().to_string();
                    let v = main_part[eq + 1..].trim().to_string();
                    if !k.is_empty() {
                        lock.insert(k, v);
                    }
                }
            }
        }
    }

    fn build_headers(&self, content_type: Option<&str>) -> HeaderMap {
        let mut map = HeaderMap::new();
        let tok = self.get_access_token();
        if !tok.is_empty() {
            if let Ok(v) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                map.insert(AUTHORIZATION, v);
            }
        }
        map.insert(USER_AGENT, HeaderValue::from_static(DEFAULT_USER_AGENT));
        map.insert(ACCEPT, HeaderValue::from_static("application/xml"));

        if let Some(ct) = content_type {
            if let Ok(v) = HeaderValue::from_str(ct) {
                map.insert(CONTENT_TYPE, v);
            }
        }

        if let Some(cookie_str) = self.get_cookie_header() {
            if let Ok(v) = HeaderValue::from_str(&cookie_str) {
                map.insert(COOKIE, v);
            }
        }

        map
    }

    /// Connect (`GET ?method=connect`)
    pub async fn connect(&self, options: &ConnectOptions) -> Result<ConnectResponse, JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "connect");
            if let Some(env) = &options.environment {
                q.append_pair("environment", env);
            }
            if let Some(co) = &options.company {
                q.append_pair("company", co);
            }
            if let Some(cmd) = &options.command {
                q.append_pair("command", cmd);
            }
            if let Some(host) = &options.client_host {
                q.append_pair("clientHost", host);
            }
            if let Some(ip) = &options.client_ip {
                q.append_pair("clientIp", ip);
            }
        }

        for attempt in 0..2 {
            let sent_token = self.get_access_token();
            let headers = self.build_headers(None);
            let resp = self.client.get(url.clone()).headers(headers).send().await?;

            self.record_cookies_from_headers(resp.headers());

            let status = resp.status();
            let body = resp.text().await?;

            if status == reqwest::StatusCode::UNAUTHORIZED {
                if attempt == 0 && self.token_refresh_callback().is_some() {
                    self.refresh_token_on_unauthorized(&sent_token).await?;
                    continue;
                }
                return Err(JcaError::Auth(format!("Unauthorized (401): {body}")));
            }

            if !status.is_success() {
                return Err(JcaError::Protocol(format!(
                    "Connect failed with status {}: {}",
                    status, body
                )));
            }

            let parsed = parse_connect_response(&body)?;
            if let Ok(mut reg) = self.registry.lock() {
                reg.primary_conid = Some(parsed.conid.clone());
                reg.named_conids
                    .insert("ProjectServer".to_string(), parsed.conid.clone());
                if let Some(co) = &options.company {
                    if !co.trim().is_empty() {
                        reg.default_company = co.trim().to_string();
                    }
                }
            }
            return Ok(parsed);
        }

        unreachable!("connect retry loop always returns")
    }

    /// Share (`GET ?method=share[&company=<company>]`)
    pub async fn share(&self, company: Option<&str>) -> Result<ConnectResponse, JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "share");
            if let Some(co) = company {
                q.append_pair("company", co);
            }
        }

        for attempt in 0..2 {
            let sent_token = self.get_access_token();
            let headers = self.build_headers(None);
            let resp = self.client.get(url.clone()).headers(headers).send().await?;

            self.record_cookies_from_headers(resp.headers());

            let status = resp.status();
            let body = resp.text().await?;

            if status == reqwest::StatusCode::UNAUTHORIZED {
                if attempt == 0 && self.token_refresh_callback().is_some() {
                    self.refresh_token_on_unauthorized(&sent_token).await?;
                    continue;
                }
                return Err(JcaError::Auth(format!("Unauthorized (401): {body}")));
            }

            if !status.is_success() {
                return Err(JcaError::Protocol(format!(
                    "Share connection failed with status {}: {}",
                    status, body
                )));
            }

            return parse_connect_response(&body);
        }

        unreachable!("share retry loop always returns")
    }

    /// BDE Call (`POST ?method=bdecall&bdename=<name>&bdemethod=<method>&conid=<conid>`)
    pub async fn bde_call(
        &self,
        bde_name: &str,
        bde_method: &str,
        conid: &str,
        request_xml: &str,
    ) -> Result<String, JcaError> {
        // Enforce Protocol-Level Hard-Block
        assert_not_prohibited_operation(bde_name, bde_method, request_xml)?;

        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "bdecall");
            q.append_pair("bdename", bde_name);
            q.append_pair("bdemethod", bde_method);
            q.append_pair("conid", conid);
        }

        for attempt in 0..2 {
            let sent_token = self.get_access_token();
            let headers = self.build_headers(Some("application/xml;charset=utf-8"));
            let resp = self.client.post(url.clone())
                .headers(headers)
                .body(request_xml.to_string())
                .send()
                .await?;

            self.record_cookies_from_headers(resp.headers());

            let status = resp.status();
            let bde_exception_header = resp
                .headers()
                .get("X-Infor-BDEException")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0);

            let body = resp.text().await?;

            if status == reqwest::StatusCode::UNAUTHORIZED {
                if attempt == 0 && self.token_refresh_callback().is_some() {
                    self.refresh_token_on_unauthorized(&sent_token).await?;
                    continue;
                }
                return Err(JcaError::Auth(format!("Unauthorized (401): {body}")));
            }

            if status.as_u16() == 404 {
                return Err(JcaError::Protocol(format!("BDE Endpoint Not Found (404): {body}")));
            }

            if !status.is_success() {
                let msg = extract_tag(&body, "message")
                    .or_else(|| extract_tag(&body, "error"))
                    .unwrap_or_else(|| body.clone());
                return Err(JcaError::Bde(BdeExecutionError {
                    message: msg,
                    bde: bde_name.to_string(),
                    method: bde_method.to_string(),
                    status_code: Some(status.as_u16()),
                    exception_code: None,
                    raw_response: body,
                }));
            }

            if bde_exception_header != 0 {
                let msg = extract_tag(&body, "message")
                    .or_else(|| extract_tag(&body, "InformationArea"))
                    .or_else(|| extract_tag(&body, "Result"))
                    .unwrap_or_else(|| format!("BDE exception {bde_exception_header}"));

                return Err(JcaError::Bde(BdeExecutionError {
                    message: msg,
                    bde: bde_name.to_string(),
                    method: bde_method.to_string(),
                    status_code: Some(status.as_u16()),
                    exception_code: Some(bde_exception_header),
                    raw_response: body,
                }));
            }

            return Ok(body);
        }

        unreachable!("bde_call retry loop always returns")
    }

    /// Keepalive Ping (`GET ?method=ping`)
    pub async fn ping(&self) -> Result<(), JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        url.query_pairs_mut().append_pair("method", "ping");

        let headers = self.build_headers(None);
        let resp = self.client.get(url).headers(headers).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(JcaError::Protocol(format!("Ping failed ({status}): {body}")));
        }
        Ok(())
    }

    /// Resolves a logical JCA connection name (e.g. `"ProjectServer"`, `"EXTce01108_dev"`, `""`)
    /// or an already numeric string to a valid integer `<conid>` from `connect`/`share`.
    pub async fn resolve_conid(&self, logical_or_numeric: &str) -> Result<String, JcaError> {
        let key = logical_or_numeric.trim();
        if !key.is_empty() && key.chars().all(|c| c.is_ascii_digit()) {
            return Ok(key.to_string());
        }

        let _gate = self.resolve_gate.lock().await;

        let (cached_conid, has_primary, company) = {
            let reg = self
                .registry
                .lock()
                .map_err(|_| JcaError::Protocol("ConnectionRegistry lock poisoned".into()))?;
            let found = if key.is_empty() || key == "ProjectServer" {
                reg.primary_conid.clone()
            } else {
                reg.named_conids.get(key).cloned()
            };
            (found, reg.primary_conid.is_some(), reg.default_company.clone())
        };

        if let Some(id) = cached_conid {
            return Ok(id);
        }

        if !has_primary {
            let conn = self
                .connect(&ConnectOptions {
                    company: Some(company.clone()),
                    ..Default::default()
                })
                .await?;
            if key.is_empty() || key == "ProjectServer" {
                return Ok(conn.conid);
            }
        }

        let shared = match self.share(Some(&company)).await {
            Ok(s) => s,
            Err(e) if has_primary && is_session_expired_error(&e) => {
                self.clear_session();
                self.connect(&ConnectOptions {
                    company: Some(company.clone()),
                    ..Default::default()
                })
                .await?;
                self.share(Some(&company)).await?
            }
            Err(e) => return Err(e),
        };
        if let Ok(mut reg) = self.registry.lock() {
            reg.named_conids
                .insert(key.to_string(), shared.conid.clone());
        }
        Ok(shared.conid)
    }

    /// Disconnect (`GET ?method=disconnect[&conid=<conid>]`)
    pub async fn disconnect(&self, conid: Option<&str>) -> Result<(), JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "disconnect");
            if let Some(cid) = conid {
                q.append_pair("conid", cid);
            }
        }

        let headers = self.build_headers(None);
        let _ = self.client.get(url).headers(headers).send().await;

        if let Ok(mut reg) = self.registry.lock() {
            match conid {
                None => {
                    reg.primary_conid = None;
                    reg.named_conids.clear();
                }
                Some(cid) => {
                    if reg.primary_conid.as_deref() == Some(cid) {
                        reg.primary_conid = None;
                        reg.named_conids.clear();
                    } else {
                        reg.named_conids.retain(|_, v| v != cid);
                    }
                }
            }
        }
        Ok(())
    }

    /// Disconnects all shared `<conid>` sessions followed by the primary `<conid>`.
    /// In `ViaDaemon` mode this is a no-op so the persistent daemon session stays alive.
    pub async fn disconnect_all(&self) -> Result<(), JcaError> {
        if self.transport_mode() == TransportMode::ViaDaemon {
            return Ok(());
        }
        let (primary, shared): (Option<String>, Vec<String>) = {
            let reg = self
                .registry
                .lock()
                .map_err(|_| JcaError::Protocol("ConnectionRegistry lock poisoned".into()))?;
            let primary = reg.primary_conid.clone();
            let mut shared = Vec::new();
            for v in reg.named_conids.values() {
                if Some(v) != primary.as_ref() && !shared.contains(v) {
                    shared.push(v.clone());
                }
            }
            (primary, shared)
        };

        for cid in shared {
            let _ = self.disconnect(Some(&cid)).await;
        }
        if let Some(pid) = primary {
            let _ = self.disconnect(Some(&pid)).await;
        }
        Ok(())
    }

    /// DLL Call (`POST ?method=dllcall&conid=<conid>`)
    pub async fn dll_call(&self, conid: &str, request_xml: &str) -> Result<String, JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "dllcall");
            q.append_pair("conid", conid);
        }

        let headers = self.build_headers(Some("application/xml;charset=utf-8"));
        let resp = self.client.post(url)
            .headers(headers)
            .body(request_xml.to_string())
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await?;

        if !status.is_success() {
            return Err(JcaError::Protocol(format!("DLL call failed ({status}): {body}")));
        }

        Ok(body)
    }

    /// File Download (`GET ?method=file_download&filename=<name>[&mode=<mode>]`)
    pub async fn file_download(&self, filename: &str, mode: Option<&str>) -> Result<Vec<u8>, JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "file_download");
            q.append_pair("filename", filename);
            if let Some(m) = mode {
                q.append_pair("mode", m);
            }
        }

        let headers = self.build_headers(None);
        let resp = self.client.get(url).headers(headers).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(JcaError::Protocol(format!("File download failed ({status}): {body}")));
        }

        let bytes = resp.bytes().await?;
        Ok(bytes.to_vec())
    }

    /// File Upload (`POST ?method=file_upload&filename=<name>[&mode=<mode>]`)
    pub async fn file_upload(&self, filename: &str, mode: Option<&str>, data: &[u8]) -> Result<(), JcaError> {
        let mut url = Url::parse(&self.base_url)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("method", "file_upload");
            q.append_pair("filename", filename);
            if let Some(m) = mode {
                q.append_pair("mode", m);
            }
        }

        let headers = self.build_headers(Some("application/octet-stream"));
        let resp = self.client.post(url)
            .headers(headers)
            .body(data.to_vec())
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(JcaError::Protocol(format!("File upload failed ({status}): {body}")));
        }

        Ok(())
    }
}

pub fn extract_tag(xml: &str, tag_name: &str) -> Option<String> {
    let open_tag = format!("<{tag_name}>");
    let close_tag = format!("</{tag_name}>");

    let start_idx = xml.find(&open_tag)?;
    let content_start = start_idx + open_tag.len();
    let end_idx = xml[content_start..].find(&close_tag)?;
    Some(xml[content_start..content_start + end_idx].trim().to_string())
}

pub fn parse_connect_response(body: &str) -> Result<ConnectResponse, JcaError> {
    let company = extract_tag(body, "company").unwrap_or_default();
    let company_desc = extract_tag(body, "companyDesc").unwrap_or_default();
    let current_pack = extract_tag(body, "currentPack").unwrap_or_default();
    let first_day_of_week = extract_tag(body, "firstdayofweek").unwrap_or_default();
    let ln_user = extract_tag(body, "lnuser").unwrap_or_default();
    let timeout: u32 = extract_tag(body, "timeout")
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let conid = extract_tag(body, "conid").unwrap_or_else(|| "1".to_string());
    let version: u32 = extract_tag(body, "version")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);

    if version < 1 {
        return Err(JcaError::Protocol(format!(
            "Unsupported JCA server protocol version: {version}"
        )));
    }

    Ok(ConnectResponse {
        company,
        company_desc,
        current_pack,
        first_day_of_week,
        ln_user,
        timeout,
        conid,
        version,
        raw_xml: body.to_string(),
    })
}
