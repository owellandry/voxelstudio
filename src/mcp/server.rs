//! Servidor MCP sobre stdio (JSON-RPC 2.0, un mensaje por línea).
//!
//! Es el transporte estándar que usan Claude Desktop, Claude Code, Cursor,
//! OpenCode y otros clientes: el cliente lanza `cargo run -- mcp`, escribe
//! peticiones en stdin y el servidor responde por stdout.

use super::protocol;
use super::session::McpSession;
use super::tools;
use serde_json::{json, Map, Value};
use std::io::{self, BufRead, BufReader, Write};

const HELP: &str = "VoxelStudio MCP server (stdio JSON-RPC)\n\
Uso: cargo run -- mcp\n\
El cliente MCP debe lanzar este proceso y comunicarse por stdin/stdout.";

pub fn run_stdio() {
    if std::env::args().skip(1).any(|arg| arg == "--help" || arg == "-h") {
        println!("{HELP}");
        return;
    }

    let mut session = McpSession::new();
    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut writer = io::BufWriter::new(stdout.lock());
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break, // El cliente cerró stdin.
            Ok(_) => {}
            Err(error) => {
                eprintln!("[voxelstudio-mcp] error leyendo stdin: {error}");
                break;
            }
        }
        if line.trim().is_empty() {
            continue;
        }

        for response in handle_line(&mut session, &line) {
            let Ok(serialized) = serde_json::to_string(&response) else {
                continue;
            };
            if writer.write_all(serialized.as_bytes()).is_err()
                || writer.write_all(b"\n").is_err()
                || writer.flush().is_err()
            {
                return; // Cliente desconectado.
            }
        }
    }
}

/// Procesa una línea (o un lote JSON-RPC) y devuelve cero o más respuestas.
pub fn handle_line(session: &mut McpSession, line: &str) -> Vec<Value> {
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Array(batch)) => batch
            .iter()
            .filter_map(|message| handle_message(session, message))
            .collect(),
        Ok(message) => handle_message(session, &message).into_iter().collect(),
        Err(_) => vec![protocol::error(&Value::Null, -32700, "Parse error: JSON inválido")],
    }
}

/// Devuelve `None` para notificaciones (que no llevan `id`).
pub fn handle_message(session: &mut McpSession, message: &Value) -> Option<Value> {
    let method = message.get("method")?.as_str()?;
    let id = message.get("id")?.clone();
    let params = message
        .get("params")
        .filter(|p| !p.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));

    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(protocol::initialize_result(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::all_tools() })),
        "tools/call" => call_tool(session, &params),
        "resources/list" => Ok(json!({ "resources": [] })),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "logging/setLevel" => Ok(json!({})),
        "completion/complete" => Ok(json!({
            "completion": { "values": [], "total": 0, "hasMore": false }
        })),
        _ => Err((-32601, format!("Method not found: {method}"))),
    };

    Some(match result {
        Ok(value) => protocol::response(&id, value),
        Err((code, message)) => protocol::error(&id, code, message),
    })
}

/// Traduce el resultado del registro de herramientas al formato MCP.
/// Los errores de ejecución se devuelven con `isError: true`, no como
/// errores JSON-RPC (así la IA puede leerlos y corregir su llamada).
fn call_tool(session: &mut McpSession, params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "Falta el parámetro 'name'".to_string()))?;
    let args: Map<String, Value> = match params.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => {
            return Err((-32602, "'arguments' debe ser un objeto JSON".to_string()));
        }
    };

    let result = tools::call_tool(&mut session.service, name, &args);
    Ok(match result {
        Ok((value, text)) => {
            let mut response = json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            });
            if value.is_object() {
                response
                    .as_object_mut()
                    .expect("object")
                    .insert("structuredContent".to_string(), value);
            }
            response
        }
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_and_tool_call_over_lines() {
        let mut session = McpSession::new();
        let init = handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        );
        assert_eq!(init.len(), 1);
        assert_eq!(init[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(init[0]["result"]["serverInfo"]["name"], "voxelstudio-mcp");

        // Las notificaciones no generan respuesta.
        assert!(handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        )
        .is_empty());

        let list = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        assert_eq!(list[0]["id"], 1);
        assert!(list[0]["result"]["tools"].as_array().unwrap().len() >= 10);

        let create = handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"voxel_create_project","arguments":{"template":"blank"}}}"#,
        );
        assert_eq!(create[0]["id"], 2);
        assert_eq!(create[0]["result"]["isError"], false);
    }

    #[test]
    fn malformed_json_and_unknown_methods() {
        let mut session = McpSession::new();
        let bad = handle_line(&mut session, "{no es json");
        assert_eq!(bad[0]["error"]["code"], -32700);

        let unknown = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":3,"method":"foo/bar"}"#);
        assert_eq!(unknown[0]["error"]["code"], -32601);
        assert_eq!(unknown[0]["id"], 3);
    }
}
