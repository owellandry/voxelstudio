use super::helpers::{
    ToolResult, is_descendant, ok, opt_array3, opt_f32_array3, opt_string, opt_u64, part_summary,
    project_summary, resolve_part_id, resolve_part_index, unique_project_name,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::{MAX_PART_SIZE, VoxelPart};
use serde_json::{Map, Value, json};

pub fn tool_add_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    execute_add_part(service, args, true)
}

pub(crate) fn execute_add_part(
    service: &mut StudioService,
    args: &Map<String, Value>,
    manage_undo: bool,
) -> ToolResult {
    let base = super::helpers::req_string(args, "name")?.to_string();
    if base.trim().is_empty() {
        return Err("'name' cannot be empty".to_string());
    }
    let size = opt_array3(args, "size")?.unwrap_or([32, 32, 32]);
    if size.iter().any(|v| *v <= 0 || *v > MAX_PART_SIZE) {
        return Err(format!("'size' must be between 1 and {MAX_PART_SIZE}"));
    }
    let offset = opt_f32_array3(args, "offset")?.unwrap_or([0.0; 3]);
    let pivot = opt_f32_array3(args, "pivot")?;
    let rotation_deg = opt_f32_array3(args, "rotation_deg")?;
    let parent_name = opt_string(args, "parent")?;
    let parent_id_arg = opt_u64(args, "parent_id")?;
    let parent_id = if parent_name.is_some() || parent_id_arg.is_some() {
        Some(resolve_part_id(
            &service.project,
            parent_name.as_deref(),
            parent_id_arg,
        )?)
    } else {
        None
    };

    if manage_undo {
        service.push_undo();
    }
    let name = unique_project_name(&service.project, base.trim());
    let id = service.project.next_part_id;
    service.project.next_part_id += 1;
    let mut part = VoxelPart::new(id, name, size);
    part.offset = offset;
    if let Some(p) = pivot {
        part.pivot = p;
    }
    if let Some(r) = rotation_deg {
        part.rotation_deg = r;
    }
    if let Some(pid) = parent_id {
        part.parent_id = Some(pid);
    }
    service.project.parts.push(part);
    let idx = service.project.parts.len() - 1;
    service.project.active_part_idx = idx;
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": format!("Added part '{}'", part.name),
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

pub fn tool_set_parent(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    execute_set_parent(service, args, true)
}

pub(crate) fn execute_set_parent(
    service: &mut StudioService,
    args: &Map<String, Value>,
    manage_undo: bool,
) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let parent_name = opt_string(args, "parent")?;
    let parent_id_arg = opt_u64(args, "parent_id")?;
    let child = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
    let parent_id = if parent_name.is_some() || parent_id_arg.is_some() {
        Some(resolve_part_id(
            &service.project,
            parent_name.as_deref(),
            parent_id_arg,
        )?)
    } else {
        None
    };

    if Some(child) == parent_id {
        return Err("A part cannot be its own parent".to_string());
    }
    if let Some(parent_id) = parent_id {
        if !service.project.parts.iter().any(|p| p.id == parent_id) {
            return Err(format!("Parent part not found: id {parent_id}"));
        }
        if is_descendant(&service.project, child, parent_id) {
            return Err("Reparenting would create a cycle".to_string());
        }
    }
    if service
        .project
        .part_by_id(child)
        .is_some_and(|part| part.parent_id == parent_id)
    {
        let child_part = service.project.part_by_id(child).cloned();
        return ok(json!({
            "summary": format!("Parent of part {child} is unchanged"),
            "part": part_summary(child_part.as_ref().expect("child exists")),
            "project": project_summary(&service.project),
        }));
    }
    if manage_undo {
        service.push_undo();
    }
    if !service.project.set_part_parent(child, parent_id) {
        if manage_undo {
            service.rollback_undo();
        }
        return Err("Could not reparent part (cycle or missing parent)".to_string());
    }
    let child_part = service.project.part_by_id(child).cloned();
    ok(json!({
        "summary": format!("Set parent of part {child} to {}", parent_id.map(|p| p.to_string()).unwrap_or_else(|| "root".to_string())),
        "part": part_summary(child_part.as_ref().expect("child exists")),
        "project": project_summary(&service.project),
    }))
}

pub fn tool_transform_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    execute_transform_part(service, args, true)
}

pub(crate) fn execute_transform_part(
    service: &mut StudioService,
    args: &Map<String, Value>,
    manage_undo: bool,
) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let offset = opt_f32_array3(args, "offset")?;
    let rotation = opt_f32_array3(args, "rotation_deg")?;
    let pivot = opt_f32_array3(args, "pivot")?;
    if offset.is_none() && rotation.is_none() && pivot.is_none() {
        return Err("Provide at least one of offset, rotation_deg or pivot".to_string());
    }
    let idx = resolve_part_index(&service.project, part_name.as_deref(), part_id)?;
    if service.project.parts[idx].locked {
        return Err(format!(
            "Part is locked: {}",
            service.project.parts[idx].name
        ));
    }
    if manage_undo {
        service.push_undo();
    }
    let Some(part) = service.project.parts.get_mut(idx) else {
        if manage_undo {
            service.rollback_undo();
        }
        return Err("Part not found".to_string());
    };
    if let Some(v) = offset {
        part.offset = v;
    }
    if let Some(v) = rotation {
        part.rotation_deg = v;
    }
    if let Some(v) = pivot {
        part.pivot = v;
    }
    let part = part.clone();
    ok(json!({
        "summary": format!("Updated transform of '{}'", part.name),
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

pub fn tool_duplicate_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let id = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
    service.push_undo();
    let Some(idx) = service.project.duplicate_part(id) else {
        service.rollback_undo();
        return Err(format!("Part not found: id {id}"));
    };
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": format!("Duplicated part as '{}'", part.name),
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

pub fn tool_remove_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let id = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
    if service.project.parts.len() <= 1 {
        return Err("A project must keep at least one part".to_string());
    }
    service.push_undo();
    if !service.project.remove_part(id) {
        service.rollback_undo();
        return Err(format!("Part not found: id {id}"));
    }
    ok(json!({
        "summary": format!("Removed part {id}"),
        "project": project_summary(&service.project),
    }))
}
