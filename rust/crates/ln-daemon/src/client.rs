use std::path::{Path, PathBuf};
use std::time::Duration;
use ln_jca::bde_manager::BdeExecutionMode;
use ln_jca::client::{DaemonBdeRequest, DaemonTransport, TransportFuture};
use ln_jca::error::{BdeExecutionError, JcaError};
use serde_json::{json, Value};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::registry::{get_daemon_reg_file, DaemonInfo};

#[derive(Error, Debug)]
pub enum DaemonClientError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Daemon not running or registration file missing: {0}")]
    NotRunning(String),
    #[error("Daemon timeout: {0}")]
    Timeout(String),
    #[error("Daemon RPC error (code {code}): {message}")]
    Rpc { code: i64, message: String },
}

pub struct DaemonClient {
    workspace_path: Option<PathBuf>,
    port: Option<u16>,
}

impl DaemonClient {
    pub fn new(workspace_path: Option<&Path>) -> Self {
        Self {
            workspace_path: workspace_path.map(|p| p.to_path_buf()),
            port: None,
        }
    }

    pub fn with_port(port: u16) -> Self {
        Self {
            workspace_path: None,
            port: Some(port),
        }
    }

    pub fn get_info(&self) -> Result<DaemonInfo, DaemonClientError> {
        let reg_file = get_daemon_reg_file(self.workspace_path.as_deref());
        if !reg_file.exists() {
            return Err(DaemonClientError::NotRunning(format!(
                "Registration file '{}' not found",
                reg_file.display()
            )));
        }
        let content = std::fs::read_to_string(&reg_file)?;
        let info: DaemonInfo = serde_json::from_str(&content)?;
        Ok(info)
    }

    pub fn get_port(&self) -> Result<u16, DaemonClientError> {
        if let Some(p) = self.port {
            return Ok(p);
        }
        let info = self.get_info()?;
        Ok(info.port)
    }

    pub async fn send_rpc(&self, method: &str, params: Value, timeout_dur: Duration) -> Result<Value, DaemonClientError> {
        match self.send_rpc_with_error_data(method, params, timeout_dur).await {
            Ok(v) => Ok(v),
            Err(RpcSendError::Client(e)) => Err(e),
            Err(RpcSendError::Rpc { code, message, .. }) => {
                Err(DaemonClientError::Rpc { code, message })
            }
        }
    }

    async fn send_rpc_with_error_data(
        &self,
        method: &str,
        params: Value,
        timeout_dur: Duration,
    ) -> Result<Value, RpcSendError> {
        let port = self.get_port().map_err(RpcSendError::Client)?;
        let stream = timeout(timeout_dur, TcpStream::connect(("127.0.0.1", port)))
            .await
            .map_err(|_| RpcSendError::Client(DaemonClientError::Timeout("Connect timeout".into())))?
            .map_err(|e| RpcSendError::Client(DaemonClientError::Io(e)))?;

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        let req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let mut line = serde_json::to_string(&req)
            .map_err(|e| RpcSendError::Client(DaemonClientError::Json(e)))?;
        line.push('\n');

        timeout(timeout_dur, writer.write_all(line.as_bytes()))
            .await
            .map_err(|_| RpcSendError::Client(DaemonClientError::Timeout("Write timeout".into())))?
            .map_err(|e| RpcSendError::Client(DaemonClientError::Io(e)))?;
        timeout(timeout_dur, writer.flush())
            .await
            .map_err(|_| RpcSendError::Client(DaemonClientError::Timeout("Flush timeout".into())))?
            .map_err(|e| RpcSendError::Client(DaemonClientError::Io(e)))?;

        let mut resp_line = String::new();
        timeout(timeout_dur, reader.read_line(&mut resp_line))
            .await
            .map_err(|_| RpcSendError::Client(DaemonClientError::Timeout("Read timeout".into())))?
            .map_err(|e| RpcSendError::Client(DaemonClientError::Io(e)))?;

        if resp_line.trim().is_empty() {
            return Err(RpcSendError::Client(DaemonClientError::NotRunning(
                "Empty response from daemon".into(),
            )));
        }

        let resp: Value = serde_json::from_str(&resp_line)
            .map_err(|e| RpcSendError::Client(DaemonClientError::Json(e)))?;
        if let Some(err_val) = resp.get("error") {
            let code = err_val.get("code").and_then(|c| c.as_i64()).unwrap_or(-32000);
            let message = err_val
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown error")
                .to_string();
            let data = err_val.get("data").cloned();
            return Err(RpcSendError::Rpc {
                code,
                message,
                data,
            });
        }

        Ok(resp.get("result").cloned().unwrap_or(Value::Null))
    }

    pub async fn ping(&self) -> Result<bool, DaemonClientError> {
        let res = self.send_rpc("ping", json!({}), Duration::from_secs(3)).await?;
        Ok(res.get("status").and_then(|s| s.as_str()) == Some("ok"))
    }

    pub async fn status(&self) -> Result<Value, DaemonClientError> {
        self.send_rpc("status", json!({}), Duration::from_secs(5)).await
    }

    pub async fn update_token(&self, new_token: &str) -> Result<bool, DaemonClientError> {
        let res = self.send_rpc("update_token", json!({ "token": new_token }), Duration::from_secs(5)).await?;
        Ok(res.get("status").and_then(|s| s.as_str()) == Some("updated"))
    }

    pub async fn shutdown(&self) -> Result<bool, DaemonClientError> {
        let res = self.send_rpc("shutdown", json!({}), Duration::from_secs(5)).await?;
        Ok(res.get("status").and_then(|s| s.as_str()) == Some("shutting_down"))
    }
}

enum RpcSendError {
    Client(DaemonClientError),
    Rpc {
        code: i64,
        message: String,
        data: Option<Value>,
    },
}

/// Transparent `ln-jca` transport that executes BDE calls through a persistent `ln-daemon`.
pub struct LnDaemonTransport {
    client: DaemonClient,
    timeout: Duration,
}

impl LnDaemonTransport {
    pub fn new(client: DaemonClient) -> Self {
        Self {
            client,
            timeout: Duration::from_secs(120),
        }
    }

    pub fn with_timeout(client: DaemonClient, timeout: Duration) -> Self {
        Self { client, timeout }
    }
}

impl DaemonTransport for LnDaemonTransport {
    fn execute_bde<'a>(
        &'a self,
        req: DaemonBdeRequest,
    ) -> TransportFuture<'a, Result<String, JcaError>> {
        Box::pin(async move {
            let p = &req.bde_params;
            let mode_str = p.mode.unwrap_or(BdeExecutionMode::Bde).as_str();
            let mut rpc_params = json!({
                "backend": req.backend,
                "token": req.token,
                "company": req.company,
                "connectionPoint": req.connection_point,
                "bde": p.bde_name,
                "method": p.method_name,
                "mode": mode_str,
                "requestXml": p.request_xml.as_deref().unwrap_or(""),
                "controllingAttributes": p.controlling_attributes,
            });
            if let Some(obj) = rpc_params.as_object_mut() {
                if let Some(ctx) = &p.context_xml {
                    obj.insert("contextXml".to_string(), json!(ctx));
                }
                if let Some(max) = p.max_objects {
                    obj.insert("maxObjects".to_string(), json!(max));
                }
                if let Some(sel) = &p.selection {
                    obj.insert("selectionJson".to_string(), serde_json::to_value(sel).unwrap_or(Value::Null));
                }
                if let Some(filt) = &p.filter {
                    obj.insert("filterJson".to_string(), serde_json::to_value(filt).unwrap_or(Value::Null));
                }
            }

            match self
                .client
                .send_rpc_with_error_data("execute_bde", rpc_params, self.timeout)
                .await
            {
                Ok(res) => {
                    let xml = res
                        .get("xml")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    Ok(xml)
                }
                Err(RpcSendError::Client(e)) => Err(map_daemon_client_error(e)),
                Err(RpcSendError::Rpc { code, message, data }) => {
                    Err(reconstruct_jca_error(code, message, data))
                }
            }
        })
    }

    fn update_token<'a>(
        &'a self,
        new_token: &'a str,
    ) -> TransportFuture<'a, Result<(), JcaError>> {
        Box::pin(async move {
            self.client
                .update_token(new_token)
                .await
                .map(|_| ())
                .map_err(map_daemon_client_error)
        })
    }
}

fn map_daemon_client_error(e: DaemonClientError) -> JcaError {
    match e {
        DaemonClientError::Io(io_e) => JcaError::Io(io_e),
        DaemonClientError::NotRunning(msg) => {
            JcaError::Io(std::io::Error::new(std::io::ErrorKind::ConnectionRefused, msg))
        }
        DaemonClientError::Timeout(msg) => {
            JcaError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, msg))
        }
        DaemonClientError::Json(je) => JcaError::Protocol(je.to_string()),
        DaemonClientError::Rpc { message, .. } => JcaError::Protocol(message),
    }
}

fn reconstruct_jca_error(code: i64, message: String, data: Option<Value>) -> JcaError {
    if let Some(d) = data {
        match d.get("kind").and_then(|v| v.as_str()) {
            Some("bde") => {
                return JcaError::Bde(BdeExecutionError {
                    message: d.get("message").and_then(|v| v.as_str()).unwrap_or(&message).to_string(),
                    bde: d.get("bde").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                    method: d.get("method").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                    status_code: d.get("status_code").and_then(|v| v.as_u64()).map(|n| n as u16),
                    exception_code: d.get("exception_code").and_then(|v| v.as_i64()).map(|n| n as i32),
                    raw_response: d.get("raw_response").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                });
            }
            Some("auth") => {
                let msg = d.get("message").and_then(|v| v.as_str()).unwrap_or(&message).to_string();
                return JcaError::Auth(msg);
            }
            Some("prohibited") => {
                let msg = d.get("message").and_then(|v| v.as_str()).unwrap_or(&message).to_string();
                return JcaError::Prohibited(msg);
            }
            Some("protocol") => {
                let msg = d.get("message").and_then(|v| v.as_str()).unwrap_or(&message).to_string();
                return JcaError::Protocol(msg);
            }
            _ => {}
        }
    }
    if code == -32003 {
        JcaError::Prohibited(message)
    } else {
        JcaError::Protocol(message)
    }
}
