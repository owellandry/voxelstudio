//! MCP Tools module
//!
//! This module contains all the MCP tool implementations organized by functionality:
//! - `schemas`: JSON schema definitions for all tools
//! - `helpers`: Shared utility functions and types
//! - `project`: Project creation, loading, import/export
//! - `generate`: Shape generation tools
//! - `edit`: Voxel editing operations
//! - `parts`: Part management (add, remove, transform, duplicate)
//! - `undo_redo`: Undo/redo operations

mod edit;
mod generate;
mod helpers;
mod parts;
mod preview;
mod project;
mod schemas;
mod undo_redo;

pub use helpers::ToolResult;

use crate::application::studio_service::StudioService;
use serde_json::{Map, Value};

/// Returns all tool schemas for MCP protocol discovery
pub fn all_tools() -> Vec<Value> {
    schemas::all_schemas()
}

/// Dispatches a tool call to the appropriate handler
pub fn call_tool(service: &mut StudioService, name: &str, args: &Map<String, Value>) -> ToolResult {
    match name {
        "voxel_create_project" => project::tool_create_project(service, args),
        "voxel_set_voxel_size" => project::tool_set_voxel_size(service, args),
        "voxel_generate" => generate::tool_generate(service, args),
        "voxel_generate_cup" => generate::tool_generate_cup(service, args),
        "voxel_edit" => edit::tool_edit(service, args),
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
            ("color", json!(20)),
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
}
