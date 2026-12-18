//! Utilidades JSON-RPC 2.0 para el transporte stdio de MCP.
//!
//! Cada mensaje ocupa una única línea: `\n` delimita los mensajes y el proceso
//! escribe la respuesta y hace `flush()` inmediatamente para no bloquear al cliente.

use serde_json::{Value, json};

pub const SERVER_NAME: &str = "voxelstudio-mcp";
const FALLBACK_VERSION: &str = "2025-06-18";

pub fn protocol_version(params: &Value) -> String {
    params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .unwrap_or(FALLBACK_VERSION)
        .to_string()
}

pub fn initialize_result(params: &Value) -> Value {
    json!({
        "protocolVersion": protocol_version(params),
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false },
            "prompts": { "listChanged": false }
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": "VoxelStudio MCP is a complete, self-contained 3D voxel modeling, character rigging, preview, and export server. IMPORTANT: Never read or inspect the repository source code (src/, Cargo.toml, etc.) to figure out how to model — everything you need is exposed directly by these MCP tools, resources (`voxelstudio://guide`, `voxelstudio://palette`), and prompts (`create_character`).\n\nCHARACTERS & HUMANOIDS: Whenever the user asks for any human or character (e.g., male/female, T-pose, A-pose, idle, post-apocalyptic, raider, survivor, knight, sci-fi), call `voxel_generate_humanoid` FIRST with `build`, `pose` (`tpose` keeps arms horizontal along +-X), `theme` (`postapocalyptic`, `raider`, `survivor`, `scifi`, `knight`, `default`), `height_voxels` (default 48), and optional `#rrggbb` color overrides. It creates an articulated 6-part rigged hierarchy (`Torso`, `Cabeza`, `Brazo Izq`, `Brazo Der`, `Pierna Izq`, `Pierna Der`) with joint pivots and Idle animation.\n\nCUSTOM GEAR, COLORS & ATOMIC EDITS: Use `voxel_get_palette` to inspect palette indices or pre-register `#rrggbb` hex colors. Both `voxel_generate` and `voxel_edit` also accept `#rrggbb` hex strings directly in `color` (auto-registered) and support `offset`, `pivot`, `rotation_deg`, and `parent`/`parent_id`. Use `voxel_batch` to apply up to 100 `add_part`/`generate`/`edit`/`transform_part`/`set_parent` operations atomically in one undo step.\n\nCOORDINATES & RESOLUTION: Local axes have +Y up, +Z front, -Z back, +X left, -X right. `voxel_create_project` defaults to `voxel_size_cm=0.25`; `voxel_set_voxel_size` rescales resolution while preserving physical dimensions; `voxel_generate` accepts `size_cm` (cm) or `size` (voxels). Always call `voxel_preview` (generates an 8-view PNG: top, bottom, front, back, left, right, two 3/4 views) to visually inspect the model, confirm `total_voxels > 0` with `voxel_get_project`, and export with `voxel_export` (.vxls/.vxst/.vox/.obj/.ply)."
    })
}

pub fn response(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub fn error(id: &Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

/// Envuelve el resultado de una herramienta en el formato `tools/call` de MCP.
pub fn tool_result(structured: Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(&structured)
        .unwrap_or_else(|_| "No se pudo serializar el resultado".to_string());
    let mut result = json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    });
    if structured.is_object() && !is_error {
        result
            .as_object_mut()
            .expect("object")
            .insert("structuredContent".to_string(), structured);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_echoes_client_version() {
        let r = initialize_result(&json!({ "protocolVersion": "2025-06-18" }));
        assert_eq!(r["protocolVersion"], "2025-06-18");
        assert_eq!(r["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(r["capabilities"]["tools"]["listChanged"], false);
    }

    #[test]
    fn tool_result_includes_text_and_structured_content() {
        let r = tool_result(json!({"ok": true}), false);
        assert_eq!(r["content"][0]["type"], "text");
        assert_eq!(r["isError"], false);
        assert_eq!(r["structuredContent"]["ok"], true);

        let e = tool_result(json!({"error": "bad"}), true);
        assert_eq!(e["isError"], true);
        assert!(e.get("structuredContent").is_none());
    }

    #[test]
    fn errors_keep_the_request_id() {
        let e = error(&json!(7), -32601, "Method not found");
        assert_eq!(e["id"], 7);
        assert_eq!(e["error"]["code"], -32601);
    }
}
