use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use base64::Engine as _;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::ionapi::IonapiConfig;

pub const TOKEN_EXPIRY_BUFFER_SECONDS: f64 = 300.0; // 5-minute safety buffer

/// Resolves `~/.ln_studio` (or `LN_STUDIO_DATA_DIR` override for isolated test runs).
pub fn ln_studio_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("LN_STUDIO_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ln_studio")
}

/// Generates a cryptographic random OAuth2 `state` token (128 bits).
pub fn generate_oauth_state() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::getrandom(&mut bytes).is_err() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        bytes = nanos.to_le_bytes();
    }
    let mut hex = String::with_capacity(35);
    hex.push_str("ln_");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Converts comma- and whitespace-separated `AppScope` values into OAuth2 space-delimited scope strings.
pub fn normalize_scope(raw_scope: &str) -> String {
    raw_scope
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Strips optional `Bearer ` prefix from a pasted/env token.
pub fn strip_bearer_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
        trimmed[7..].trim()
    } else {
        trimmed
    }
}

/// Decodes the `exp` numeric claim (Unix seconds) from a JWT access token without verifying signature.
pub fn decode_jwt_exp(token: &str) -> Option<f64> {
    let tok = strip_bearer_prefix(token);
    let mut parts = tok.split('.');
    let _hdr = parts.next()?;
    let payload_b64 = parts.next()?;
    let _sig = parts.next()?;
    if parts.next().is_some() || payload_b64.is_empty() {
        return None;
    }
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64.trim_end_matches('='))
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(payload_b64.trim_end_matches('=')))
        .ok()?;
    let json_val: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    json_val.get("exp").and_then(|v| v.as_f64())
}

#[derive(Error, Debug)]
pub enum TokenError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("HTTP request error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("URL parse error: {0}")]
    UrlParse(#[from] url::ParseError),
    #[error("OAuth2 error: {0}")]
    OAuth2(String),
    #[error("Authentication required for environment '{0}'")]
    AuthRequired(String),
}

/// Token payload matching `~/.ln_studio/tokens/<env>.json` exactly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenData {
    pub access_token: String,
    pub refresh_token: Option<String>,
    #[serde(default = "default_bearer")]
    pub token_type: String,
    pub expires_in: Option<f64>,
    pub expires_at: Option<f64>,
    pub updated_at: Option<f64>,
    pub obtained_at: Option<f64>,
    pub scope: Option<String>,
    pub tenant: Option<String>,
    pub gateway_url: Option<String>,
}

fn default_bearer() -> String {
    "Bearer".to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenStatus {
    Valid {
        expires_in: f64,
        access_token: String,
        refresh_token: Option<String>,
    },
    NeedsRefresh {
        expires_in: f64,
        refresh_token: String,
    },
    Expired {
        expires_in: f64,
    },
    Missing,
}

pub struct OAuth2TokenManager {
    pub cache_dir: PathBuf,
    client: Client,
}

impl Default for OAuth2TokenManager {
    fn default() -> Self {
        Self::new(None)
    }
}

impl OAuth2TokenManager {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        let dir = cache_dir.unwrap_or_else(|| ln_studio_data_dir().join("tokens"));

        // Configure client with rustls-tls-native-certs and system proxies
        let client = Client::builder()
            .use_rustls_tls()
            .user_agent("JCAWebClient (LNStudio)")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            cache_dir: dir,
            client,
        }
    }

    pub fn with_client(cache_dir: Option<PathBuf>, client: Client) -> Self {
        let mut mgr = Self::new(cache_dir);
        mgr.client = client;
        mgr
    }

    fn get_token_path(&self, env_name: &str) -> PathBuf {
        let safe_name: String = env_name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect();
        self.cache_dir.join(format!("{safe_name}.json"))
    }

    pub fn load_token(&self, env_name: &str) -> Option<TokenData> {
        let path = self.get_token_path(env_name);
        if !path.exists() {
            return None;
        }
        let mut file = File::open(path).ok()?;
        let mut content = String::new();
        file.read_to_string(&mut content).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn save_token(&self, env_name: &str, mut token_data: TokenData) -> Result<PathBuf, TokenError> {
        std::fs::create_dir_all(&self.cache_dir)?;
        let path = self.get_token_path(env_name);

        let now = now_seconds();
        if token_data.expires_at.is_none() {
            if let Some(exp_in) = token_data.expires_in {
                token_data.expires_at = Some(now + exp_in);
            }
        }
        token_data.updated_at = Some(now);
        if token_data.obtained_at.is_none() {
            token_data.obtained_at = Some(now);
        }

        let json = serde_json::to_string_pretty(&token_data)?;
        std::fs::write(&path, json)?;
        Ok(path)
    }

    pub fn check_token_status(&self, env_name: &str) -> TokenStatus {
        let cached = match self.load_token(env_name) {
            Some(t) if !t.access_token.is_empty() => t,
            _ => return TokenStatus::Missing,
        };

        let now = now_seconds();
        let expires_at = cached.expires_at.unwrap_or(0.0);
        let time_left = expires_at - now;

        if time_left > TOKEN_EXPIRY_BUFFER_SECONDS {
            TokenStatus::Valid {
                expires_in: time_left,
                access_token: cached.access_token,
                refresh_token: cached.refresh_token,
            }
        } else if let Some(ref_tok) = cached.refresh_token {
            if !ref_tok.is_empty() {
                TokenStatus::NeedsRefresh {
                    expires_in: time_left.max(0.0),
                    refresh_token: ref_tok,
                }
            } else {
                TokenStatus::Expired {
                    expires_in: time_left.max(0.0),
                }
            }
        } else {
            TokenStatus::Expired {
                expires_in: time_left.max(0.0),
            }
        }
    }

    pub fn build_authorization_url(
        &self,
        config: &IonapiConfig,
        redirect_uri: Option<&str>,
        state: Option<&str>,
    ) -> String {
        let eff_redirect = redirect_uri.unwrap_or(&config.redirect_uri);
        let gen_state = generate_oauth_state();
        let eff_state = state.filter(|s| !s.trim().is_empty()).unwrap_or(&gen_state);

        let sep = if config.auth_url.contains('?') { "&" } else { "?" };
        let mut params = vec![
            ("client_id", config.client_id.clone()),
            ("response_type", "code".to_string()),
            ("redirect_uri", eff_redirect.to_string()),
            ("state", eff_state.to_string()),
        ];
        let scope = normalize_scope(&config.scope);
        if !scope.is_empty() && scope != "openid" {
            params.push(("scope", scope));
        }

        let encoded = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(params)
            .finish();

        format!("{}{sep}{encoded}", config.auth_url)
    }

    /// Tier 2a: Refresh access token using cached refresh_token
    pub async fn refresh_access_token(
        &self,
        config: &IonapiConfig,
        refresh_token: &str,
    ) -> Result<TokenData, TokenError> {
        let mut form = HashMap::new();
        form.insert("grant_type", "refresh_token");
        form.insert("refresh_token", refresh_token);
        form.insert("client_id", &config.client_id);
        form.insert("client_secret", &config.client_secret);

        let resp = self
            .client
            .post(&config.token_url)
            .basic_auth(&config.client_id, Some(&config.client_secret))
            .form(&form)
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let mut data = parse_oauth2_token_response("Token refresh failed", status, &body)?;
        if data.refresh_token.is_none() {
            data.refresh_token = Some(refresh_token.to_string());
        }

        Ok(data.into_token_data(config))
    }

    /// Tier 2b: Service Account password grant (`saak`/`sask`)
    pub async fn acquire_service_account_token(
        &self,
        config: &IonapiConfig,
    ) -> Result<TokenData, TokenError> {
        let saak = config
            .saak
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| TokenError::OAuth2("Missing or empty saak in .ionapi".into()))?;
        let sask = config
            .sask
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| TokenError::OAuth2("Missing or empty sask in .ionapi".into()))?;

        let scope = normalize_scope(&config.scope);
        let scope_val = if scope.is_empty() { "openid" } else { scope.as_str() };

        let mut form = HashMap::new();
        form.insert("grant_type", "password");
        form.insert("username", saak);
        form.insert("password", sask);
        form.insert("client_id", &config.client_id);
        form.insert("client_secret", &config.client_secret);
        form.insert("scope", scope_val);

        let resp = self
            .client
            .post(&config.token_url)
            .basic_auth(&config.client_id, Some(&config.client_secret))
            .form(&form)
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let data = parse_oauth2_token_response("Service Account login failed", status, &body)?;
        Ok(data.into_token_data(config))
    }

    /// Tier 3: Exchange authorization code for token
    pub async fn exchange_authorization_code(
        &self,
        config: &IonapiConfig,
        code: &str,
        redirect_uri: Option<&str>,
    ) -> Result<TokenData, TokenError> {
        let eff_redirect = redirect_uri.unwrap_or(&config.redirect_uri);
        let mut form = HashMap::new();
        form.insert("grant_type", "authorization_code");
        form.insert("code", code);
        form.insert("client_id", &config.client_id);
        form.insert("client_secret", &config.client_secret);
        form.insert("redirect_uri", eff_redirect);

        let resp = self
            .client
            .post(&config.token_url)
            .basic_auth(&config.client_id, Some(&config.client_secret))
            .form(&form)
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let data = parse_oauth2_token_response("Authorization code exchange failed", status, &body)?;
        Ok(data.into_token_data(config))
    }

    /// Ingests a user-supplied access token (JWT or opaque), validating expiry and persisting it.
    pub fn ingest_direct_token(
        &self,
        env_name: &str,
        raw_token: &str,
        refresh_token: Option<&str>,
        expires_in: Option<f64>,
        config: Option<&IonapiConfig>,
    ) -> Result<TokenData, TokenError> {
        let access_token = strip_bearer_prefix(raw_token).to_string();
        if access_token.is_empty() {
            return Err(TokenError::OAuth2("Provided access token is empty".into()));
        }

        let now = now_seconds();
        let (eff_expires_in, eff_expires_at) = if let Some(exp_in) = expires_in {
            if !exp_in.is_finite() || exp_in <= 0.0 {
                return Err(TokenError::OAuth2(format!(
                    "Invalid --expires-in value '{exp_in}': must be positive"
                )));
            }
            (Some(exp_in), Some(now + exp_in))
        } else if let Some(jwt_exp) = decode_jwt_exp(&access_token) {
            if jwt_exp <= now {
                return Err(TokenError::OAuth2(
                    "Provided JWT access token is already expired (exp claim is in the past)".into(),
                ));
            }
            (Some(jwt_exp - now), Some(jwt_exp))
        } else {
            (Some(3600.0), Some(now + 3600.0))
        };

        let clean_refresh = refresh_token
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let token_data = TokenData {
            access_token,
            refresh_token: clean_refresh,
            token_type: "Bearer".to_string(),
            expires_in: eff_expires_in,
            expires_at: eff_expires_at,
            updated_at: Some(now),
            obtained_at: Some(now),
            scope: config.map(|c| normalize_scope(&c.scope)),
            tenant: config.map(|c| c.tenant_id.clone()),
            gateway_url: config.map(|c| c.gateway_url.clone()),
        };

        self.save_token(env_name, token_data.clone())?;
        Ok(token_data)
    }

    /// Executes the full 3-Tier Automated OAuth2 Token Lifecycle.
    pub async fn get_access_token(
        &self,
        env_name: &str,
        config: &IonapiConfig,
    ) -> Result<String, TokenError> {
        if let Some(tok) = self.get_valid_token(env_name, Some(config)).await? {
            return Ok(tok.access_token);
        }

        // Tier 3: Requires Interactive Browser / Login
        let auth_url = self.build_authorization_url(config, None, None);
        Err(TokenError::AuthRequired(format!(
            "No valid token found for '{env_name}'. Please authenticate via browser: {auth_url}"
        )))
    }

    /// Returns a valid `TokenData` from cache, silent refresh, pending OOB code exchange,
    /// or Service Account grant without launching interactive prompts.
    pub async fn get_valid_token(
        &self,
        env_name: &str,
        config: Option<&IonapiConfig>,
    ) -> Result<Option<TokenData>, TokenError> {
        let mut refresh_err: Option<TokenError> = None;

        match self.check_token_status(env_name) {
            TokenStatus::Valid { .. } => return Ok(self.load_token(env_name)),
            TokenStatus::NeedsRefresh { refresh_token, .. } => {
                if let Some(cfg) = config {
                    match self.refresh_access_token(cfg, &refresh_token).await {
                        Ok(tok) => {
                            let _ = self.save_token(env_name, tok.clone());
                            return Ok(Some(tok));
                        }
                        Err(e) => {
                            refresh_err = Some(e);
                        }
                    }
                }
            }
            _ => {}
        }

        if let Some(cfg) = config {
            if let Some(code) = self.read_pending_code_for_env(env_name, None, 600.0) {
                let tok = self.exchange_authorization_code(cfg, &code, None).await?;
                let _ = self.save_token(env_name, tok.clone());
                self.clear_pending_auth_files(env_name);
                return Ok(Some(tok));
            }
            if cfg.has_service_account() {
                let tok = self.acquire_service_account_token(cfg).await?;
                let _ = self.save_token(env_name, tok.clone());
                return Ok(Some(tok));
            }
        }

        if let Some(err) = refresh_err {
            return Err(err);
        }

        Ok(None)
    }

    pub fn save_pending_auth_session(
        &self,
        env_name: &str,
        state: &str,
        ionapi_path: Option<&str>,
    ) -> Result<PathBuf, TokenError> {
        std::fs::create_dir_all(&self.cache_dir)?;
        let safe = safe_env_key(env_name);
        let path = self.cache_dir.join(format!(".pending_auth_{safe}.json"));
        let sess = PendingAuthSession {
            workspace: env_name.to_string(),
            state: state.to_string(),
            ionapi_path: ionapi_path.map(ToString::to_string),
            created_at: now_seconds(),
        };
        std::fs::write(&path, serde_json::to_string_pretty(&sess)?)?;
        Ok(path)
    }

    pub fn load_pending_auth_session(&self, env_name: &str) -> Option<PendingAuthSession> {
        let safe = safe_env_key(env_name);
        let path = self.cache_dir.join(format!(".pending_auth_{safe}.json"));
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn write_captured_oob_code(&self, code: &str, state: Option<&str>) -> Result<PathBuf, TokenError> {
        std::fs::create_dir_all(&self.cache_dir)?;
        let now = now_seconds();
        let clean_state = state.map(str::trim).filter(|s| !s.is_empty());
        let payload = serde_json::to_string(&PendingCodePayload {
            code: code.to_string(),
            state: clean_state.map(ToString::to_string),
            captured_at: Some(now),
        })?;

        if let Some(st) = clean_state {
            let mut matched_paths = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if fname.starts_with(".pending_auth_") && fname.ends_with(".json") {
                        if let Ok(raw) = std::fs::read_to_string(&p) {
                            if let Ok(sess) = serde_json::from_str::<PendingAuthSession>(&raw) {
                                if !sess.state.is_empty()
                                    && sess.state == st
                                    && !sess.workspace.trim().is_empty()
                                {
                                    let safe = safe_env_key(sess.workspace.trim());
                                    let target = self.cache_dir.join(format!(".pending_code_{safe}.txt"));
                                    std::fs::write(&target, &payload)?;
                                    matched_paths.push(target);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(first) = matched_paths.into_iter().next() {
                return Ok(first);
            }
            return Err(TokenError::OAuth2(format!(
                "No pending auth session matches OOB state '{st}'"
            )));
        }

        let global = self.cache_dir.join(".pending_code_global.txt");
        std::fs::write(&global, &payload)?;
        Ok(global)
    }

    pub fn read_pending_code_for_env(
        &self,
        env_name: &str,
        expected_state: Option<&str>,
        max_age_seconds: f64,
    ) -> Option<String> {
        let eff_state = expected_state
            .map(ToString::to_string)
            .or_else(|| self.load_pending_auth_session(env_name).map(|s| s.state))
            .filter(|s| !s.is_empty());

        let safe = safe_env_key(env_name);
        let candidates = if eff_state.is_some() {
            vec![self.cache_dir.join(format!(".pending_code_{safe}.txt"))]
        } else {
            vec![
                self.cache_dir.join(format!(".pending_code_{safe}.txt")),
                self.cache_dir.join(".pending_code_global.txt"),
            ]
        };
        let now = now_seconds();

        for cand in candidates {
            if !cand.is_file() {
                continue;
            }
            let raw = match std::fs::read_to_string(&cand) {
                Ok(s) => s.trim().to_string(),
                Err(_) => continue,
            };
            if raw.is_empty() {
                continue;
            }
            let mtime = std::fs::metadata(&cand)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(now);

            let (code, code_state, captured_at) = if raw.starts_with('{') {
                match serde_json::from_str::<PendingCodePayload>(&raw) {
                    Ok(p) => (
                        p.code.trim().to_string(),
                        p.state.filter(|s| !s.trim().is_empty()),
                        p.captured_at.unwrap_or(mtime),
                    ),
                    Err(_) => continue,
                }
            } else {
                match extract_auth_code_from_input(&raw) {
                    Ok(c) => (c, None, mtime),
                    Err(_) => continue,
                }
            };

            if code.is_empty() || (now - captured_at) > max_age_seconds {
                continue;
            }
            if let Some(exp) = eff_state.as_deref() {
                if code_state.as_deref() == Some(exp) {
                    return Some(code);
                }
                continue;
            }
            return Some(code);
        }
        None
    }

    pub fn clear_pending_auth_files(&self, env_name: &str) {
        let safe = safe_env_key(env_name);
        for p in [
            self.cache_dir.join(format!(".pending_code_{safe}.txt")),
            self.cache_dir.join(".pending_code_global.txt"),
            self.cache_dir.join(format!(".pending_auth_{safe}.json")),
        ] {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAuthSession {
    pub workspace: String,
    pub state: String,
    pub ionapi_path: Option<String>,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PendingCodePayload {
    code: String,
    state: Option<String>,
    captured_at: Option<f64>,
}

fn safe_env_key(env_name: &str) -> String {
    env_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

/// Parses `code` and optional `state` from an `oob://` or HTTP redirect URI.
pub fn parse_oob_uri(uri: &str) -> Option<(String, Option<String>)> {
    let text = uri.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(parsed) = Url::parse(text) {
        let mut code = None;
        let mut state = None;
        for (k, v) in parsed.query_pairs() {
            if k == "code" && !v.trim().is_empty() {
                code = Some(v.trim().to_string());
            } else if k == "state" && !v.trim().is_empty() {
                state = Some(v.trim().to_string());
            }
        }
        if let Some(c) = code {
            return Some((c, state));
        }
    }
    extract_auth_code_from_input(text).ok().map(|c| (c, None))
}

#[derive(Deserialize)]
struct RawTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default = "default_bearer")]
    token_type: String,
    expires_in: Option<f64>,
    scope: Option<String>,
}

impl RawTokenResponse {
    fn into_token_data(self, config: &IonapiConfig) -> TokenData {
        let now = now_seconds();
        let expires_at = self.expires_in.map(|exp| now + exp);
        TokenData {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            token_type: self.token_type,
            expires_in: self.expires_in,
            expires_at,
            updated_at: Some(now),
            obtained_at: Some(now),
            scope: self.scope.or_else(|| Some(config.scope.clone())),
            tenant: Some(config.tenant_id.clone()),
            gateway_url: Some(config.gateway_url.clone()),
        }
    }
}

/// Extracts OAuth2 `code` parameter from pasted redirected URL or raw code.
pub fn extract_auth_code_from_input(input_str: &str) -> Result<String, TokenError> {
    let text = input_str.trim();
    if text.is_empty() {
        return Err(TokenError::OAuth2("Empty authorization code input".into()));
    }

    if text.contains("code=") {
        if let Ok(parsed) = Url::parse(text) {
            for (k, v) in parsed.query_pairs() {
                if k == "code" && !v.is_empty() {
                    return Ok(v.to_string());
                }
            }
        }

        // Fallback search
        if let Some(pos) = text.find("code=") {
            let sub = &text[pos + 5..];
            let end = sub.find('&').or_else(|| sub.find('#')).unwrap_or(sub.len());
            let code = &sub[..end];
            if !code.is_empty() {
                return Ok(code.to_string());
            }
        }
    }

    Ok(text.to_string())
}

fn parse_oauth2_token_response(
    action: &str,
    status: reqwest::StatusCode,
    body: &str,
) -> Result<RawTokenResponse, TokenError> {
    if !status.is_success() {
        let detail = format_oauth2_error_detail(body);
        return Err(TokenError::OAuth2(format!(
            "{action} (HTTP {}): {detail}",
            status.as_u16()
        )));
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if val.get("error").is_some() {
            let detail = format_oauth2_error_detail(body);
            return Err(TokenError::OAuth2(format!("{action}: {detail}")));
        }
    }
    serde_json::from_str::<RawTokenResponse>(body)
        .map_err(|e| TokenError::OAuth2(format!("{action}: invalid token JSON ({e}): {body}")))
}

fn format_oauth2_error_detail(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        let err = val.get("error").and_then(|v| v.as_str()).unwrap_or("").trim();
        let desc = val
            .get("error_description")
            .or_else(|| val.get("message"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if !err.is_empty() && !desc.is_empty() {
            return format!("{err} - {desc}");
        }
        if !err.is_empty() {
            return err.to_string();
        }
        if !desc.is_empty() {
            return desc.to_string();
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "<empty response>".to_string()
    } else {
        trimmed.to_string()
    }
}

fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
