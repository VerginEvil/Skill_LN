use std::collections::HashMap;
use std::path::Path;
use ln_jca::client::HttpClient;
use serde_json::json;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use crate::mcp::protocol::{JsonRpcRequest, JsonRpcResponse};
use crate::mcp::tools::{execute_tool_with_pool, list_registered_tools};

#[derive(Default)]
pub struct JcaSessionPool {
    sessions: tokio::sync::Mutex<HashMap<(String, String), HttpClient>>,
}

impl JcaSessionPool {
    pub fn new() -> Self {
        Self::default()
    }

    fn normalize_workspace(workspace_dir: &Path) -> String {
        workspace_dir
            .canonicalize()
            .unwrap_or_else(|_| workspace_dir.to_path_buf())
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase()
    }

    fn key(workspace_dir: &Path, endpoint_url: &str) -> (String, String) {
        let ws = Self::normalize_workspace(workspace_dir);
        let ep = endpoint_url.trim().trim_end_matches('/').to_string();
        (ws, ep)
    }

    pub async fn get_existing(&self, workspace_dir: &Path, endpoint_url: &str) -> Option<HttpClient> {
        let k = Self::key(workspace_dir, endpoint_url);
        let map = self.sessions.lock().await;
        map.get(&k).cloned()
    }

    pub async fn get_or_insert(
        &self,
        workspace_dir: &Path,
        endpoint_url: &str,
        access_token: &str,
        default_company: &str,
    ) -> HttpClient {
        let k = Self::key(workspace_dir, endpoint_url);
        let mut map = self.sessions.lock().await;
        if let Some(existing) = map.get(&k) {
            if !access_token.is_empty() && existing.get_access_token() != access_token {
                existing.set_access_token(access_token);
            }
            existing.set_default_company(default_company);
            return existing.clone();
        }
        let client = HttpClient::new(endpoint_url, access_token);
        client.set_default_company(default_company);
        map.insert(k, client.clone());
        client
    }

    pub async fn get_or_insert_with_client(
        &self,
        workspace_dir: &Path,
        template: &HttpClient,
        default_company: &str,
    ) -> HttpClient {
        let k = Self::key(workspace_dir, template.get_base_url());
        let mut map = self.sessions.lock().await;
        if let Some(existing) = map.get(&k) {
            let tok = template.get_access_token();
            if !tok.is_empty() && existing.get_access_token() != tok {
                existing.set_access_token(&tok);
            }
            if let Some(cb) = template.token_refresh_callback() {
                existing.set_token_refresh_callback(cb);
            }
            existing.set_default_company(default_company);
            return existing.clone();
        }
        template.set_default_company(default_company);
        map.insert(k, template.clone());
        template.clone()
    }

    pub async fn update_token_for_workspace(&self, workspace_dir: &Path, new_token: &str) {
        if new_token.is_empty() {
            return;
        }
        let ws_key = Self::normalize_workspace(workspace_dir);
        let map = self.sessions.lock().await;
        for ((ws, _), client) in map.iter() {
            if ws == &ws_key {
                client.set_access_token(new_token);
            }
        }
    }

    pub async fn disconnect_all(&self) {
        let clients: Vec<HttpClient> = {
            let mut map = self.sessions.lock().await;
            map.drain().map(|(_, c)| c).collect()
        };
        for c in clients {
            let _ = c.disconnect_all().await;
        }
    }
}

pub async fn handle_jsonrpc_request(request: JsonRpcRequest) -> Option<JsonRpcResponse> {
    handle_jsonrpc_request_with_pool(request, None).await
}

pub async fn handle_jsonrpc_request_with_pool(
    request: JsonRpcRequest,
    pool: Option<&JcaSessionPool>,
) -> Option<JsonRpcResponse> {
    let method = request.method.as_str();

    // Ignore notifications
    if request.id.is_none() && method.starts_with("notifications/") {
        return None;
    }

    match method {
        "initialize" => {
            let params = request.params.unwrap_or_else(|| json!({}));
            let proto = params.get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("2024-11-05");

            Some(JsonRpcResponse::success(
                request.id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "infor-ln-studio-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ))
        }

        "ping" => Some(JsonRpcResponse::success(request.id, json!({}))),

        "shutdown" => {
            if let Some(p) = pool {
                p.disconnect_all().await;
            }
            Some(JsonRpcResponse::success(request.id, json!({})))
        }

        "tools/list" => Some(JsonRpcResponse::success(
            request.id,
            json!({
                "tools": list_registered_tools()
            }),
        )),

        "tools/call" => {
            let params = request.params.unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() {
                return Some(JsonRpcResponse::error(
                    request.id,
                    -32602,
                    "Missing tool name in tools/call".to_string(),
                ));
            }
            let empty_args = json!({});
            let args = params.get("arguments").unwrap_or(&empty_args);
            let res = Box::pin(execute_tool_with_pool(name, args, pool)).await;
            Some(JsonRpcResponse::success(request.id, res))
        }

        _ => Some(JsonRpcResponse::error(
            request.id,
            -32601,
            format!("Method not found: '{}'", method),
        )),
    }
}

pub async fn run_stdio_server() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    run_stdio_server_with_io(stdin, stdout).await
}

pub async fn run_stdio_server_with_io<R, W>(
    reader: R,
    writer: W,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let buf_reader = BufReader::new(reader);
    run_stdio_server_with_buf_io(buf_reader, writer).await
}

async fn run_stdio_server_with_buf_io<R, W>(
    reader: R,
    mut stdout: W,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let pool = JcaSessionPool::new();
    let mut lines = reader.lines();

    eprintln!("[ln-studio-mcp] Stdio JSON-RPC 2.0 server started (listening on stdin)...");

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[ln-studio-mcp] Failed to parse JSON-RPC request: {}", e);
                let err_resp = JsonRpcResponse::error(
                    None,
                    -32700,
                    format!("Parse error: {}", e),
                );
                let out = serde_json::to_string(&err_resp)?;
                stdout.write_all(out.as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
                continue;
            }
        };

        let is_exit = req.method == "exit";
        if let Some(resp) = Box::pin(handle_jsonrpc_request_with_pool(req, Some(&pool))).await {
            let out = serde_json::to_string(&resp)?;
            stdout.write_all(out.as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
        }
        if is_exit {
            break;
        }
    }

    pool.disconnect_all().await;
    eprintln!("[ln-studio-mcp] Stdio server shutting down.");
    Ok(())
}
