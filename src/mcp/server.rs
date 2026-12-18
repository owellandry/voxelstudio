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

pub struct LaunchOptions {
    pub mcp: bool,
    pub project: Option<std::path::PathBuf>,
}

/// Lee `mcp` / `--mcp` / `--stdio` y `--project <ruta>` o `--project=<ruta>`.
pub fn parse_launch_args<I, S>(args: I) -> LaunchOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|arg| arg.as_ref().to_string()).collect();
    let mcp = args
        .iter()
        .any(|arg| arg == "mcp" || arg == "--mcp" || arg == "--stdio");
    let mut project = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if let Some(path) = arg.strip_prefix("--project=") {
            project = Some(std::path::PathBuf::from(path));
        } else if arg == "--project" {
            if let Some(path) = args.get(index + 1) {
                project = Some(std::path::PathBuf::from(path));
                index += 1;
            }
        }
        index += 1;
    }
    LaunchOptions { mcp, project }
}

pub fn run_stdio(project: Option<&std::path::Path>) {
    if std::env::args().skip(1).any(|arg| arg == "--help" || arg == "-h") {
        println!("{HELP}");
        return;
    }

    let mut session = McpSession::new();
    if let Some(path) = project {
        if let Err(error) = session.service.open_project(path) {
            eprintln!(
                "[voxelstudio-mcp] no se pudo abrir {}: {error}",
                path.display()
            );
            std::process::exit(1);
        }
    }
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
    let Some(obj) = message.as_object() else {
        return Some(protocol::error(
            &Value::Null,
            -32600,
            "Invalid Request: expected JSON object",
        ));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return id.map(|req_id| {
            protocol::error(&req_id, -32600, "Invalid Request: missing 'method' string")
        });
    };
    let id = id?;
    let params = obj
        .get("params")
        .filter(|p| !p.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));

    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(protocol::initialize_result(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::all_tools() })),
        "tools/call" => call_tool(session, &params),
        "resources/list" => Ok(list_resources()),
        "resources/read" => read_resource(session, &params),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
        "prompts/list" => Ok(list_prompts()),
        "prompts/get" => get_prompt(&params),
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

fn list_resources() -> Value {
    json!({
        "resources": [
            {
                "uri": "voxelstudio://guide",
                "name": "VoxelStudio Modeling & Character Guide",
                "description": "Coordinate axes, humanoid T-pose rigging, palette usage, batch sculpting, and preview/export workflow.",
                "mimeType": "text/markdown"
            },
            {
                "uri": "voxelstudio://palette",
                "name": "Current Project Palette",
                "description": "Live list of active colors in the current project with indices, #RRGGBB hex codes, RGBA channels, and semantic groups.",
                "mimeType": "application/json"
            }
        ]
    })
}

fn read_resource(session: &McpSession, params: &Value) -> Result<Value, (i64, String)> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or((-32602, "Missing required parameter 'uri'".to_string()))?;

    match uri {
        "voxelstudio://guide" => Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "text/markdown",
                "text": modeling_guide_markdown()
            }]
        })),
        "voxelstudio://palette" => {
            let entries: Vec<Value> = session
                .service
                .project
                .palette
                .iter()
                .enumerate()
                .filter(|(idx, rgba)| *idx > 0 && rgba[3] > 0)
                .map(|(idx, rgba)| {
                    json!({
                        "index": idx,
                        "hex": format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]),
                        "rgba": rgba,
                        "group": palette_semantic_group(idx as u8)
                    })
                })
                .collect();
            let text = serde_json::to_string_pretty(&json!({
                "color_count": entries.len(),
                "colors": entries
            }))
            .unwrap_or_else(|_| "{}".to_string());
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }]
            }))
        }
        _ => Err((-32602, format!("Unknown resource URI: {uri}"))),
    }
}

fn palette_semantic_group(idx: u8) -> &'static str {
    match idx {
        1..=8 => "grayscale_base",
        9..=16 => "skin_wood_leather",
        17..=24 => "red_rust_terracotta",
        25..=32 => "olive_moss_foliage",
        33..=40 => "blue_slate_denim",
        41..=48 => "ochre_amber_sand",
        49..=56 => "neutral_steel_cloth",
        57..=64 => "purple_neon_accent",
        _ => "custom",
    }
}

fn list_prompts() -> Value {
    json!({
        "prompts": [
            {
                "name": "create_character",
                "description": "Guided workflow to create an articulated voxel character directly with MCP tools (without reading any source code).",
                "arguments": [
                    {
                        "name": "description",
                        "description": "Character brief (e.g. 'post-apocalyptic male survivor in T-pose with backpack and goggles')",
                        "required": true
                    },
                    {
                        "name": "pose",
                        "description": "Optional pose: tpose, apose, or idle",
                        "required": false
                    },
                    {
                        "name": "theme",
                        "description": "Optional theme: postapocalyptic, raider, survivor, scifi, knight, default",
                        "required": false
                    },
                    {
                        "name": "build",
                        "description": "Optional build: male, female, athletic, heavy",
                        "required": false
                    }
                ]
            }
        ]
    })
}

fn get_prompt(params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "Missing required parameter 'name'".to_string()))?;

    if name != "create_character" {
        return Err((-32602, format!("Unknown prompt: {name}")));
    }

    let args = params.get("arguments").and_then(Value::as_object);
    let description = args
        .and_then(|a| a.get("description"))
        .and_then(Value::as_str)
        .unwrap_or("post-apocalyptic male character in T-pose");
    let pose = args
        .and_then(|a| a.get("pose"))
        .and_then(Value::as_str)
        .unwrap_or("tpose");
    let theme = args
        .and_then(|a| a.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("postapocalyptic");
    let build = args
        .and_then(|a| a.get("build"))
        .and_then(Value::as_str)
        .unwrap_or("male");

    let text = format!(
        "Create the following voxel character directly using VoxelStudio MCP tools (DO NOT read project source files):\n\
         Brief: {description}\n\n\
         Recommended steps:\n\
         1. Call `voxel_generate_humanoid` with `build=\"{build}\"`, `pose=\"{pose}\"`, `theme=\"{theme}\"`, `height_voxels=48` (and optional `#rrggbb` color overrides matching the brief).\n\
         2. Inspect `voxel_get_palette` or pass `#rrggbb` hex colors directly to `voxel_generate` / `voxel_batch` if you want extra accessories (e.g., helmet, canteen, shoulder armor, weapon holster, scar/beard edits) attached with `parent: \"Torso\"` or `parent: \"Cabeza\"`.\n\
         3. Call `voxel_preview` to render an 8-view PNG and verify silhouette, symmetry, and contact points.\n\
         4. Export with `voxel_export` (`.vxls`, `.vxst`, `.vox`, `.obj`, or `.ply`) when ready."
    );

    Ok(json!({
        "description": "Create an articulated voxel character via VoxelStudio MCP tools",
        "messages": [
            {
                "role": "user",
                "content": {
                    "type": "text",
                    "text": text
                }
            }
        ]
    }))
}

fn modeling_guide_markdown() -> &'static str {
    "# VoxelStudio MCP Modeling Guide\n\n\
     Do NOT inspect repository source code to model assets; use the MCP tools below directly.\n\n\
     ## 1. Coordinate System\n\
     - `+Y`: Up\n\
     - `+Z`: Front (character face / chest)\n\
     - `-Z`: Back (backpack / spine)\n\
     - `+X`: Character's Left / Viewport Right\n\
     - `-X`: Character's Right / Viewport Left\n\n\
     ## 2. Humanoid Characters (`voxel_generate_humanoid`)\n\
     - Creates 6 rigged parts (`Torso`, `Cabeza`, `Brazo Izq`, `Brazo Der`, `Pierna Izq`, `Pierna Der`) with joint pivots and an `Idle` animation clip.\n\
     - `pose`: `tpose` (horizontal arms along `+-X`), `apose` (arms lowered 35 deg), or `idle`.\n\
     - `build`: `male`, `female`, `athletic`, `heavy`.\n\
     - `theme`: `postapocalyptic`, `raider`, `survivor`, `scifi`, `knight`, `default`.\n\
     - Color overrides (`skin_color`, `hair_color`, `shirt_color`, `pants_color`, `armor_color`, `boot_color`, `accent_color`) accept palette indices (`1..255`) or `#rrggbb` hex strings.\n\n\
     ## 3. Custom Parts, Accessories & Atomic Batches\n\
     - `voxel_get_palette`: Inspects active palette colors and can pre-register `#rrggbb` hex codes.\n\
     - `voxel_generate` & `voxel_edit`: Accept `#rrggbb` colors directly. `voxel_generate` supports `offset`, `pivot`, `rotation_deg`, and `parent` / `parent_id`.\n\
     - `voxel_batch`: Runs up to 100 `add_part`, `generate`, `edit`, `transform_part`, and `set_parent` operations atomically in a single undo step.\n\n\
     ## 4. Visual Verification & Export\n\
     - `voxel_preview`: Saves an 8-view PNG (top, bottom, front, back, left, right, two 3/4 views).\n\
     - `voxel_export`: Saves `.vxls`, `.vxst`, `.vox`, `.obj` (+ `.mtl`), or `.ply`."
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
        assert!(init[0]["result"]["capabilities"]["resources"].is_object());
        assert!(init[0]["result"]["capabilities"]["prompts"].is_object());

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
    fn resources_and_prompts_are_served() {
        let mut session = McpSession::new();
        let res_list = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":10,"method":"resources/list"}"#);
        assert_eq!(res_list[0]["result"]["resources"].as_array().unwrap().len(), 2);

        let res_read = handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"voxelstudio://guide"}}"#,
        );
        assert!(res_read[0]["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("voxel_generate_humanoid"));

        let res_pal = handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":12,"method":"resources/read","params":{"uri":"voxelstudio://palette"}}"#,
        );
        assert!(res_pal[0]["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("color_count"));

        let prompt_list = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":13,"method":"prompts/list"}"#);
        assert_eq!(prompt_list[0]["result"]["prompts"][0]["name"], "create_character");

        let prompt_get = handle_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":14,"method":"prompts/get","params":{"name":"create_character","arguments":{"description":"hombre postapocaliptico en tpose"}}}"#,
        );
        assert!(prompt_get[0]["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("voxel_generate_humanoid"));
    }

    #[test]
    fn malformed_json_and_unknown_methods() {
        let mut session = McpSession::new();
        let bad = handle_line(&mut session, "{no es json");
        assert_eq!(bad[0]["error"]["code"], -32700);

        let invalid = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":2}"#);
        assert_eq!(invalid[0]["error"]["code"], -32600);
        assert_eq!(invalid[0]["id"], 2);

        let unknown = handle_line(&mut session, r#"{"jsonrpc":"2.0","id":3,"method":"foo/bar"}"#);
        assert_eq!(unknown[0]["error"]["code"], -32601);
        assert_eq!(unknown[0]["id"], 3);
    }
}

#[cfg(test)]
mod launch_tests {
    use super::parse_launch_args;

    #[test]
    fn accepts_mcp_aliases_and_project_flag() {
        let spaced = parse_launch_args(["--stdio", "--project", "modelo.vxls"]);
        assert!(spaced.mcp);
        assert_eq!(
            spaced.project.unwrap().to_string_lossy(),
            "modelo.vxls"
        );
        let equals = parse_launch_args(["--mcp", "--project=otro.vxls"]);
        assert!(equals.mcp);
        assert_eq!(equals.project.unwrap().to_string_lossy(), "otro.vxls");
        let gui = parse_launch_args(["--project", "escena.vxls"]);
        assert!(!gui.mcp);
        assert!(gui.project.is_some());
    }
}
