//! MCP Tools module
//!
//! This module contains all the MCP tool implementations organized by functionality:
//! - `schemas`: JSON schema definitions for all tools
//! - `helpers`: Shared utility functions and types
//! - `project`: Project creation, palette inspection, loading, import/export
//! - `generate`: Shape, cup, and articulated humanoid generation tools
//! - `edit`: Voxel editing operations
//! - `parts`: Part management (add, remove, transform, duplicate)
//! - `undo_redo`: Undo/redo operations

mod edit;
mod generate;
pub mod helpers;
mod parts;
mod preview;
mod project;
mod schemas;
mod undo_redo;

pub use helpers::ToolResult;

use crate::application::studio_service::StudioService;
use serde_json::{Map, Value, json};

/// Returns all tool schemas for MCP protocol discovery
pub fn all_tools() -> Vec<Value> {
    schemas::all_schemas()
}

/// Dispatches a tool call to the appropriate handler
pub fn call_tool(service: &mut StudioService, name: &str, args: &Map<String, Value>) -> ToolResult {
    match name {
        "voxel_create_project" => project::tool_create_project(service, args),
        "voxel_get_palette" => project::tool_get_palette(service, args),
        "voxel_set_voxel_size" => project::tool_set_voxel_size(service, args),
        "voxel_generate_humanoid" => generate::tool_generate_humanoid(service, args),
        "voxel_generate" => generate::tool_generate(service, args),
        "voxel_generate_cup" => generate::tool_generate_cup(service, args),
        "voxel_edit" => edit::tool_edit(service, args),
        "voxel_batch" => tool_batch(service, args),
        "voxel_add_part" => parts::tool_add_part(service, args),
        "voxel_set_parent" => parts::tool_set_parent(service, args),
        "voxel_transform_part" => parts::tool_transform_part(service, args),
        "voxel_duplicate_part" => parts::tool_duplicate_part(service, args),
        "voxel_remove_part" => parts::tool_remove_part(service, args),
        "voxel_get_project" => project::tool_get_project(service, args),
        "voxel_preview" => preview::tool_preview(service, args),
        "voxel_export" => project::tool_export(service, args),
        "voxel_import" => project::tool_import(service, args),
        "voxel_undo" => undo_redo::tool_undo(service, args),
        "voxel_redo" => undo_redo::tool_redo(service, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn tool_batch(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let ops = args
        .get("operations")
        .and_then(Value::as_array)
        .ok_or_else(|| "'operations' is required and must be an array".to_string())?;
    if ops.is_empty() || ops.len() > 100 {
        return Err("'operations' must contain between 1 and 100 items".to_string());
    }

    service.push_undo();
    let mut step_summaries = Vec::with_capacity(ops.len());
    for (idx, item) in ops.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            service.rollback_undo();
            return Err(format!("Batch item {idx} must be an object"));
        };
        let Some(op_name) = obj.get("tool").and_then(Value::as_str) else {
            service.rollback_undo();
            return Err(format!("Batch item {idx} missing 'tool' string"));
        };
        let op_args = match obj.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(m)) => m.clone(),
            Some(_) => {
                service.rollback_undo();
                return Err(format!("Batch item {idx} 'arguments' must be an object"));
            }
        };

        let res = match op_name {
            "add_part" | "voxel_add_part" => parts::execute_add_part(service, &op_args, false),
            "generate" | "voxel_generate" => generate::execute_generate(service, &op_args, false),
            "edit" | "voxel_edit" => edit::execute_edit(service, &op_args, false),
            "transform_part" | "voxel_transform_part" => {
                parts::execute_transform_part(service, &op_args, false)
            }
            "set_parent" | "voxel_set_parent" => {
                parts::execute_set_parent(service, &op_args, false)
            }
            other => Err(format!("Unsupported batch operation: {other}")),
        };
        match res {
            Ok((_val, text)) => step_summaries.push(text),
            Err(err) => {
                service.rollback_undo();
                return Err(format!("Batch failed at step {idx} ({op_name}): {err}"));
            }
        }
    }

    helpers::ok(json!({
        "summary": format!("Executed {} batch operations", step_summaries.len()),
        "steps": step_summaries,
        "project": helpers::project_summary(&service.project),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repository_fs::FsProjectRepository;
    use crate::routes::public::PublicRoutes;
    use serde_json::json;

    fn test_service() -> StudioService {
        let routes = PublicRoutes::resolve();
        StudioService::new(routes, Box::new(FsProjectRepository))
    }

    fn args(values: &[(&str, Value)]) -> Map<String, Value> {
        values
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect()
    }

    #[test]
    fn generate_box_and_edit_box() {
        let mut service = test_service();
        let create = args(&[("template", json!("blank"))]);
        call_tool(&mut service, "voxel_create_project", &create).unwrap();

        let generate = args(&[
            ("part", json!("Body")),
            ("shape", json!("box")),
            ("size", json!([8, 8, 8])),
            ("color", json!("#3366AA")),
        ]);
        call_tool(&mut service, "voxel_generate", &generate).unwrap();
        assert_eq!(service.project.total_voxels(), 512);

        let edit = args(&[
            ("operation", json!("set")),
            ("part", json!("Body")),
            ("box", json!({"min": [0, 0, 0], "max": [1, 1, 1]})),
            ("color", json!(42)),
        ]);
        call_tool(&mut service, "voxel_edit", &edit).unwrap();
        assert_eq!(service.project.total_voxels(), 520);

        let undo = args(&[]);
        call_tool(&mut service, "voxel_undo", &undo).unwrap();
        assert_eq!(service.project.total_voxels(), 512);

        let redo = args(&[]);
        call_tool(&mut service, "voxel_redo", &redo).unwrap();
        assert_eq!(service.project.total_voxels(), 520);
    }

    #[test]
    fn generate_postapocalyptic_tpose_humanoid_and_palette() {
        let mut service = test_service();
        let pal_args = args(&[("register_colors", json!(["#774422"]))]);
        let (pal, _) = call_tool(&mut service, "voxel_get_palette", &pal_args).unwrap();
        assert!(pal["color_count"].as_u64().unwrap() >= 64);

        let hum_args = args(&[
            ("build", json!("male")),
            ("pose", json!("tpose")),
            ("theme", json!("postapocalyptic")),
        ]);
        let (hum, _) = call_tool(&mut service, "voxel_generate_humanoid", &hum_args).unwrap();
        assert_eq!(hum["pose"], "tpose");
        assert_eq!(hum["theme"], "postapocalyptic");
        assert_eq!(service.project.parts.len(), 6);
        assert!(service.project.total_voxels() > 1500);
        assert_eq!(service.project.parts[2].rotation_deg, [0.0, 0.0, 0.0]);
        assert_eq!(service.project.parts[3].rotation_deg, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn batch_is_atomic_and_single_undo() {
        let mut service = test_service();
        let batch_ok = args(&[(
            "operations",
            json!([
                {"tool": "add_part", "arguments": {"name": "Gear", "size": [10, 10, 10]}},
                {"tool": "edit", "arguments": {"operation": "box", "part": "Gear", "box": {"min": [0, 0, 0], "max": [2, 2, 2]}, "color": "#AA5522"}}
            ]),
        )]);
        call_tool(&mut service, "voxel_batch", &batch_ok).unwrap();
        assert_eq!(service.project.total_voxels(), 27);
        assert_eq!(service.undo_stack.len(), 1);

        let batch_fail = args(&[(
            "operations",
            json!([
                {"tool": "add_part", "arguments": {"name": "Temp", "size": [4, 4, 4]}},
                {"tool": "edit", "arguments": {"operation": "paint", "part": "Temp", "box": {"min": [0, 0, 0], "max": [1, 1, 1]}, "color": 5}}
            ]),
        )]);
        assert!(call_tool(&mut service, "voxel_batch", &batch_fail).is_err());
        assert!(service.project.parts.iter().all(|p| p.name != "Temp"));
    }
}
