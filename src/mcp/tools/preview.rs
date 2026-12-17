use super::helpers::{ToolResult, ok, opt_i64, project_summary, req_string};
use crate::application::studio_service::StudioService;
use crate::infrastructure::preview_renderer::render_multiview_png;
use serde_json::{Map, Value, json};
use std::path::Path;

const DEFAULT_WIDTH: i64 = 1920;
const DEFAULT_HEIGHT: i64 = 1080;

pub fn tool_preview(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let path = req_string(args, "path")?;
    let output = Path::new(path);
    if output
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("png"))
    {
        return Err("Preview output path must use the .png extension".to_string());
    }

    let width = opt_i64(args, "width")?.unwrap_or(DEFAULT_WIDTH);
    let height = opt_i64(args, "height")?.unwrap_or(DEFAULT_HEIGHT);
    let width = u32::try_from(width).map_err(|_| "'width' must be a positive integer")?;
    let height = u32::try_from(height).map_err(|_| "'height' must be a positive integer")?;

    render_multiview_png(&service.project, output, width, height)?;

    let project = project_summary(&service.project);
    let voxel_count = project["total_voxels"].as_u64().unwrap_or(0);
    ok(json!({
        "summary": format!("Rendered an 8-view preview to {}", output.display()),
        "path": output.display().to_string(),
        "width": width,
        "height": height,
        "view_count": 8,
        "views": [
            "superior",
            "3/4 frente derecha",
            "frente",
            "derecha",
            "inferior",
            "3/4 frente izquierda",
            "atras",
            "izquierda"
        ],
        "voxel_count": voxel_count,
        "voxel_size_cm": service.project.voxel_size_cm
    }))
}
