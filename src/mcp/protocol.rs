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
            "tools": { "listChanged": false }
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": "VoxelStudio MCP: voxel_create_project acepta voxel_size_cm=0.25, 0.5 o 1.0 (por defecto 0.25 cm para más detalle). voxel_set_voxel_size cambia la resolución preservando dimensiones: subdivide al elegir voxeles más finos y combina por mayoría de color al elegirlos más gruesos. Para generar un objeto con medidas reales y más detalle, usa voxel_generate con size_cm=[ancho,alto,profundidad] en lugar de size (conteos de voxeles); cm se convierte a voxeles según la resolución del proyecto. size usa conteos y coordenadas/offsets siguen expresadas en voxeles. Usa primero un generador especializado cuando exista; voxel_generate_cup crea una taza hueca con pared fina y asa tubular abierta que se une al exterior en dos puntos. Para otros objetos, diseña primero silueta y proporciones, usa varias partes solo cuando aporten función y evita bloques macizos en objetos huecos. Mantén aperturas y cavidades libres, une componentes en sus puntos de contacto y añade detalles finos después de resolver la forma principal. Antes de exportar una malla, confirma con voxel_get_project que total_voxels sea mayor que 0; el MCP rechaza exportaciones .obj/.ply/.vox vacías. voxel_preview crea un PNG 1920x1080 con ocho vistas (superior, inferior, frente, atras, izquierda, derecha y dos angulos 3/4); frente mira desde +Z y derecha desde +X; recibe una ruta .png y permite cambiar width/height. Formas: box, sphere, ellipsoid, cylinder, cone, pyramid. Edita con voxel_edit; organiza partes con voxel_add_part/voxel_set_parent/voxel_transform_part; exporta .vxls/.vxst/.vox/.obj/.ply. OBJ y PLY se exportan en metros; .vox conserva la cuadrícula, pero no puede guardar los centímetros por voxel. voxel_undo/voxel_redo deshacen/rehacen."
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
