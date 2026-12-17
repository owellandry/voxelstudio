use crate::application::studio_service::StudioService;
use crate::mcp::tools;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::io::{self, BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "voxelstudio-mcp";

#[derive(Deserialize)]
struct Request {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    params: Option<Value>,
}

#[derive(Serialize)]
struct ErrorObject {
    code: i64,
    message: String,
}

#[derive(Serialize)]
struct Response {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorObject>,
}

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }

    fn method_not_found() -> Self {
        Self {
            code: -32601,
            message: "Method not found".to_string(),
        }
    }
}

pub struct McpServer {
    service: StudioService,
}

impl McpServer {
    pub fn new(service: StudioService) -> Self {
        Self { service }
    }

    pub fn run_stdio(&mut self) -> Result<(), String> {
        let stdin = io::stdin();
        let mut stdout = io::stdout();

        for line in stdin.lock().lines() {
            let line = line.map_err(|e| format!("Failed to read stdin: {e}"))?;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let request: Request = match serde_json::from_str(line) {
                Ok(request) => request,
                Err(err) => {
                    let response = Response {
                        jsonrpc: "2.0",
                        id: Value::Null,
                        result: None,
                        error: Some(ErrorObject {
                            code: -32700,
                            message: format!("Parse error: {err}"),
                        }),
                    };
                    write_response(&mut stdout, &response)?;
                    continue;
                }
            };

            if request.id.is_none() {
                self.handle_notification(&request.method);
                continue;
            }

            let response = self.handle_request(&request);
            write_response(&mut stdout, &response)?;
        }

        Ok(())
    }

    fn handle_notification(&mut self, method: &str) {
        // MCP notifications do not receive responses. Unknown notifications are
        // ignored so clients can send version-specific lifecycle messages.
        let _ = method;
    }

    fn handle_request(&mut self, request: &Request) -> Response {
        let id = request.id.clone().unwrap_or(Value::Null);
        match self.dispatch(&request.method, request.params.as_ref()) {
            Ok(result) => Response {
                jsonrpc: "2.0",
                id,
                result: Some(result),
                error: None,
            },
            Err(err) => Response {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(ErrorObject {
                    code: err.code,
                    message: err.message,
                }),
            },
        }
    }

    fn dispatch(&mut self, method: &str, params: Option<&Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => self.initialize(
                params.ok_or_else(|| RpcError::invalid_params("Missing params object"))?,
            ),
            "tools/list" => Ok(json!({ "tools": tools::all_tools() })),
            "tools/call" => self.tools_call(
                params.ok_or_else(|| RpcError::invalid_params("Missing params object"))?,
            ),
            "ping" => Ok(json!({})),
            _ => Err(RpcError::method_not_found()),
        }
    }

    fn initialize(&self, params: &Value) -> Result<Value, RpcError> {
        let params = params
            .as_object()
            .ok_or_else(|| RpcError::invalid_params("initialize params must be an object"))?;
        let requested = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(PROTOCOL_VERSION);
        let version = if requested == PROTOCOL_VERSION {
            requested
        } else {
            PROTOCOL_VERSION
        };

        Ok(json!({
            "protocolVersion": version,
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": "Use the voxel_* tools to create, generate, edit, inspect and export voxel projects. The server keeps one project in memory; use voxel_export to persist it.",
        }))
    }

    fn tools_call(&mut self, params: &Value) -> Result<Value, RpcError> {
        let params = params
            .as_object()
            .ok_or_else(|| RpcError::invalid_params("tools/call params must be an object"))?;
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::invalid_params("'name' is required"))?;

        let args_value = params.get("arguments").unwrap_or(&Value::Null);
        let args: Map<String, Value> = if args_value.is_null() {
            Map::new()
        } else {
            args_value
                .as_object()
                .cloned()
                .ok_or_else(|| RpcError::invalid_params("'arguments' must be an object"))?
        };

        match tools::call_tool(&mut self.service, name, &args) {
            Ok((structured, text)) => Ok(json!({
                "content": [{"type": "text", "text": text}],
                "structuredContent": structured,
                "isError": false,
            })),
            Err(message) => Ok(json!({
                "content": [{"type": "text", "text": message}],
                "isError": true,
            })),
        }
    }
}

fn write_response<W: Write>(writer: &mut W, response: &Response) -> Result<(), String> {
    let message = serde_json::to_string(response)
        .map_err(|e| format!("Failed to serialize response: {e}"))?;
    writeln!(writer, "{message}").map_err(|e| format!("Failed to write stdout: {e}"))?;
    writer
        .flush()
        .map_err(|e| format!("Failed to flush stdout: {e}"))
}
