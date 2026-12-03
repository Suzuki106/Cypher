use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;

use crate::tools::Tool;

#[derive(Debug, Serialize, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    id: u64,
    method: String,
    params: Value,
}

#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: u64,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    code: i64,
    message: String,
    #[serde(default)]
    data: Option<Value>,
}

#[derive(Debug)]
pub struct McpClient {
    child: Arc<Mutex<Child>>,
    next_id: Arc<Mutex<u64>>,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    _reader_task: tokio::task::JoinHandle<()>,
    pub tools: Arc<Mutex<Vec<Tool>>>,
}

impl McpClient {
    pub async fn new(
        command: &str,
        args: &[String],
        env: &HashMap<String, String>,
        timeout_secs: u64,
    ) -> Result<Self> {
        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit());
        for (k, v) in env {
            cmd.env(k, v);
        }

        let mut child = cmd.spawn().context("Failed to spawn MCP server")?;
        let _stdin = child.stdin.take().ok_or(anyhow!("Failed to get stdin"))?;
        let stdout = child.stdout.take().ok_or(anyhow!("Failed to get stdout"))?;

        let child = Arc::new(Mutex::new(child));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let next_id = Arc::new(Mutex::new(1u64));
        let tools_cache = Arc::new(Mutex::new(Vec::new()));

        let reader_task = Self::start_reader(
            stdout,
            pending.clone(),
            child.clone(),
            tools_cache.clone(),
        );

        let client = Self {
            child,
            next_id,
            pending,
            _reader_task: reader_task,
            tools: tools_cache,
        };

        client
            .send_request_internal(
                "initialize",
                json!({
                    "protocolVersion": "2024-11-05",
                    "clientInfo": {
                        "name": "cypher",
                        "version": "0.1.0"
                    },
                    "capabilities": {}
                }),
                timeout_secs,
            )
            .await
            .context("MCP initialize failed")?;

        client
            .send_notification("initialized", json!({}))
            .await?;

        let tools_value = client
            .send_request_internal("tools/list", json!({}), timeout_secs)
            .await?;

        let tools = Self::parse_tools(&tools_value)?;
        *client.tools.lock().await = tools;

        Ok(client)
    }

    fn start_reader(
        stdout: tokio::process::ChildStdout,
        pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
        child: Arc<Mutex<Child>>,
        _tools_cache: Arc<Mutex<Vec<Tool>>>,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if line.is_empty() {
                    continue;
                }
                if let Ok(response) = serde_json::from_str::<JsonRpcResponse>(&line) {
                    let id = response.id;
                    let result = if let Some(err) = response.error {
                        Some(json!({
                            "error": format!("{}: {}", err.code, err.message)
                        }))
                    } else {
                        response.result
                    };
                    if let Some(res) = result {
                        if let Some(sender) = pending.lock().await.remove(&id) {
                            let _ = sender.send(res);
                        }
                    }
                } else {
                    tracing::debug!("MCP unrecognized line: {}", line);
                }
            }
            let mut pending = pending.lock().await;
            for (_, sender) in pending.drain() {
                let _ = sender.send(json!({"error": "MCP server terminated"}));
            }
            let mut child = child.lock().await;
            let _ = child.kill().await;
        })
    }

    fn parse_tools(value: &Value) -> Result<Vec<Tool>> {
        let tools_array = value
            .get("tools")
            .and_then(|v| v.as_array())
            .ok_or(anyhow!("Missing 'tools' array"))?;

        let mut tools = Vec::new();
        for item in tools_array {
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or(anyhow!("Tool missing name"))?
                .to_string();
            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let input_schema = item
                .get("inputSchema")
                .cloned()
                .unwrap_or(json!({}));
            tools.push(Tool::new(&name, &description, input_schema));
        }
        Ok(tools)
    }

    async fn send_request_internal(
        &self,
        method: &str,
        params: Value,
        timeout_secs: u64,
    ) -> Result<Value> {
        let id = {
            let mut guard = self.next_id.lock().await;
            let id = *guard;
            *guard += 1;
            id
        };

        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.pending.lock().await;
            pending.insert(id, tx);
        }

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id,
            method: method.to_string(),
            params,
        };
        let request_str = serde_json::to_string(&request)?;
        {
            let mut child_guard = self.child.lock().await;
            let stdin = child_guard.stdin.as_mut().ok_or(anyhow!("Stdin not available"))?;
            stdin.write_all(request_str.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await?;
        }

        match timeout(std::time::Duration::from_secs(timeout_secs), rx).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(_)) => Err(anyhow!("Response channel closed")),
            Err(_) => {
                let mut pending = self.pending.lock().await;
                pending.remove(&id);
                Err(anyhow!("MCP request timed out"))
            }
        }
    }

    async fn send_notification(&self, method: &str, params: Value) -> Result<()> {
        let notification = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        let notif_str = serde_json::to_string(&notification)?;
        let mut child_guard = self.child.lock().await;
        if let Some(stdin) = child_guard.stdin.as_mut() {
            stdin.write_all(notif_str.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await?;
        } else {
            return Err(anyhow!("Stdin closed"));
        }
        Ok(())
    }

    pub async fn call_tool(&self, name: &str, arguments: Value, timeout_secs: u64) -> Result<Value> {
        self.send_request_internal(
            "tools/call",
            json!({
                "name": name,
                "arguments": arguments
            }),
            timeout_secs,
        )
        .await
    }

    pub async fn get_tools(&self) -> Vec<Tool> {
        self.tools.lock().await.clone()
    }

    pub async fn shutdown(&self) {
        let mut child = self.child.lock().await;
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let child = self.child.clone();
        tokio::spawn(async move {
            let mut child = child.lock().await;
            let _ = child.kill().await;
            let _ = child.wait().await;
        });
    }
}
