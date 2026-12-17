use super::helpers::{ok, project_summary, ToolResult};
use crate::application::studio_service::StudioService;
use serde_json::{Map, Value, json};

pub fn tool_undo(service: &mut StudioService, _args: &Map<String, Value>) -> ToolResult {
    let done = service.undo();
    ok(json!({
        "summary": if done { "Undo applied" } else { "Nothing to undo" },
        "undone": done,
        "project": project_summary(&service.project),
    }))
}

pub fn tool_redo(service: &mut StudioService, _args: &Map<String, Value>) -> ToolResult {
    let done = service.redo();
    ok(json!({
        "summary": if done { "Redo applied" } else { "Nothing to redo" },
        "redone": done,
        "project": project_summary(&service.project),
    }))
}
