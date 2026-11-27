use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::ionapi::IonapiConfig;

pub const TOKEN_EXPIRY_BUFFER_SECONDS: f64 = 300.0; // 5-minute safety buffer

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
        let dir = cache_dir.unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".ln_studio")
                .join("tokens")
        });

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
        let gen_state = uuid_v4_simple();
        let eff_state = state.unwrap_or(&gen_state);

        let sep = if config.auth_url.contains('?') { "&" } else { "?" };
        let mut params = vec![
            ("client_id", config.client_id.clone()),
            ("response_type", "code".to_string()),
            ("redirect_uri", eff_redirect.to_string()),
            ("state", eff_state.to_string()),
        ];
        if !config.scope.is_empty() && config.scope != "openid" {
            params.push(("scope", config.scope.clone()));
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

        let resp = self.client.post(&config.token_url)
            .form(&form)
            .send()
            .await?;

        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_default();
            return Err(TokenError::OAuth2(format!("Token refresh failed: {err_text}")));
        }

        let mut data: RawTokenResponse = resp.json().await?;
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
        let saak = config.saak.as_deref().ok_or_else(|| TokenError::OAuth2("Missing saak in .ionapi".into()))?;
        let sask = config.sask.as_deref().ok_or_else(|| TokenError::OAuth2("Missing sask in .ionapi".into()))?;

        let mut form = HashMap::new();
        form.insert("grant_type", "password");
        form.insert("username", saak);
        form.insert("password", sask);
        form.insert("client_id", &config.client_id);
        form.insert("client_secret", &config.client_secret);
        form.insert("scope", if config.scope.is_empty() { "openid" } else { &config.scope });

        let resp = self.client.post(&config.token_url)
            .form(&form)
            .send()
            .await?;

        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_default();
            return Err(TokenError::OAuth2(format!("Service Account login failed: {err_text}")));
        }

        let data: RawTokenResponse = resp.json().await?;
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

        let resp = self.client.post(&config.token_url)
            .form(&form)
            .send()
            .await?;

        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_default();
            return Err(TokenError::OAuth2(format!("Authorization code exchange failed: {err_text}")));
        }

        let data: RawTokenResponse = resp.json().await?;
        Ok(data.into_token_data(config))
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
        match self.check_token_status(env_name) {
            TokenStatus::Valid { .. } => return Ok(self.load_token(env_name)),
            TokenStatus::NeedsRefresh { refresh_token, .. } => {
                if let Some(cfg) = config {
                    if let Ok(tok) = self.refresh_access_token(cfg, &refresh_token).await {
                        let _ = self.save_token(env_name, tok.clone());
                        return Ok(Some(tok));
                    }
                }
            }
            _ => {}
        }

        if let Some(cfg) = config {
            if let Some(code) = self.read_pending_code_for_env(env_name, None, 600.0) {
                if let Ok(tok) = self.exchange_authorization_code(cfg, &code, None).await {
                    let _ = self.save_token(env_name, tok.clone());
                    self.clear_pending_auth_files(env_name);
                    return Ok(Some(tok));
                }
            }
            if cfg.has_service_account() {
                let tok = self.acquire_service_account_token(cfg).await?;
                let _ = self.save_token(env_name, tok.clone());
                return Ok(Some(tok));
            }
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
        let payload = serde_json::to_string(&PendingCodePayload {
            code: code.to_string(),
            state: state.map(ToString::to_string),
            captured_at: Some(now),
        })?;

        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for e in entries.flatten() {
                let p = e.path();
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if fname.starts_with(".pending_auth_") && fname.ends_with(".json") {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Ok(sess) = serde_json::from_str::<PendingAuthSession>(&raw) {
                            let state_ok = match state {
                                Some(st) if !st.is_empty() && !sess.state.is_empty() => st == sess.state,
                                _ => true,
                            };
                            if state_ok && !sess.workspace.trim().is_empty() {
                                let safe = safe_env_key(sess.workspace.trim());
                                let _ = std::fs::write(
                                    self.cache_dir.join(format!(".pending_code_{safe}.txt")),
                                    &payload,
                                );
                            }
                        }
                    }
                } else if fname.starts_with(".pending_code_")
                    && fname.ends_with(".txt")
                    && fname != ".pending_code_global.txt"
                {
                    let _ = std::fs::write(&p, &payload);
                }
            }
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
        let candidates = [
            self.cache_dir.join(format!(".pending_code_{safe}.txt")),
            self.cache_dir.join(".pending_code_global.txt"),
        ];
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

            if code.is_empty() {
                continue;
            }
            if let (Some(exp), Some(got)) = (eff_state.as_deref(), code_state.as_deref()) {
                if exp == got {
                    return Some(code);
                }
                continue;
            }
            if (now - captured_at) <= max_age_seconds {
                return Some(code);
            }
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

fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn uuid_v4_simple() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{:032x}", now)
}
