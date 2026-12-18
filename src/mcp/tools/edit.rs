use super::helpers::{
    ToolResult, expand_mirror, ok, opt_array3, opt_box, opt_color_arg, opt_coordinates, opt_i64,
    opt_mirror, opt_string, opt_u64, part_summary, project_summary, resolve_part_index,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::MAX_PROJECT_VOXELS;
use crate::domain::services::sculpt_ops::{
    MAX_BOX_VOXELS, MAX_BRUSH_RADIUS, apply_box, apply_brush, apply_flood_fill,
    estimate_box_voxels,
};
use crate::shared::types::VoxelCoord;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

fn coords_from_args(
    coordinates: Option<&[VoxelCoord]>,
    box_arg: Option<([i32; 3], [i32; 3])>,
) -> Result<HashSet<VoxelCoord>, String> {
    let mut set = HashSet::new();
    if let Some(list) = coordinates {
        if list.len() > MAX_BOX_VOXELS as usize {
            return Err(format!(
                "Too many coordinates: {} (max {MAX_BOX_VOXELS})",
                list.len()
            ));
        }
        set.extend(list.iter().copied());
    }
    if let Some((min, max)) = box_arg {
        let (lo0, hi0) = (min[0].min(max[0]), max[0].max(min[0]));
        let (lo1, hi1) = (min[1].min(max[1]), max[1].max(min[1]));
        let (lo2, hi2) = (min[2].min(max[2]), max[2].max(min[2]));
        let dx = i64::from(hi0) - i64::from(lo0) + 1;
        let dy = i64::from(hi1) - i64::from(lo1) + 1;
        let dz = i64::from(hi2) - i64::from(lo2) + 1;
        let volume = dx
            .checked_mul(dy)
            .and_then(|v| v.checked_mul(dz))
            .unwrap_or(i64::MAX);
        if volume > MAX_BOX_VOXELS {
            return Err(format!(
                "Box too large: {volume} voxels (max {MAX_BOX_VOXELS})"
            ));
        }
        for x in lo0..=hi0 {
            for y in lo1..=hi1 {
                for z in lo2..=hi2 {
                    if set.len() >= MAX_BOX_VOXELS as usize {
                        return Err(format!(
                            "Edit exceeds maximum of {MAX_BOX_VOXELS} voxels"
                        ));
                    }
                    set.insert([x, y, z]);
                }
            }
        }
    }
    if set.is_empty() {
        return Err("Provide 'coordinates' or 'box'".to_string());
    }
    Ok(set)
}

enum EditMode {
    Set,
    Paint,
    Clear,
}

enum EditPlan {
    Voxels {
        coords: HashSet<VoxelCoord>,
        color: u8,
        mode: EditMode,
    },
    Fill {
        start: VoxelCoord,
        color: u8,
    },
    Box {
        min: [i32; 3],
        max: [i32; 3],
        color: u8,
    },
    Brush {
        center: VoxelCoord,
        radius: i32,
        color: u8,
        only_existing: bool,
    },
}

pub fn tool_edit(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    execute_edit(service, args, true)
}

pub(crate) fn execute_edit(
    service: &mut StudioService,
    args: &Map<String, Value>,
    manage_undo: bool,
) -> ToolResult {
    let operation = super::helpers::req_string(args, "operation")?.to_ascii_lowercase();
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let mirror = opt_mirror(args)?;
    let coordinates = opt_coordinates(args)?;
    let box_arg = opt_box(args)?;
    let center = opt_array3(args, "center")?;
    let radius = opt_i64(args, "radius")?.unwrap_or(1);
    let mode = opt_string(args, "mode")?
        .unwrap_or_else(|| "add".to_string())
        .to_ascii_lowercase();

    let idx = resolve_part_index(&service.project, part_name.as_deref(), part_id)?;
    let locked = service.project.parts[idx].locked;
    if locked {
        return Err(format!(
            "Part is locked: {}",
            service.project.parts[idx].name
        ));
    }

    let color = opt_color_arg(&mut service.project, args, "color")?;

    let plan = match operation.as_str() {
        "set" | "paint" | "clear" => {
            let coords = coords_from_args(coordinates.as_deref(), box_arg)?;
            let color = match operation.as_str() {
                "clear" => 0,
                _ => color.unwrap_or(1),
            };
            if operation != "clear" && color == 0 {
                return Err(format!("'{operation}' requires a color between 1 and 255"));
            }
            let mode = match operation.as_str() {
                "set" => EditMode::Set,
                "paint" => EditMode::Paint,
                _ => EditMode::Clear,
            };
            EditPlan::Voxels {
                coords,
                color,
                mode,
            }
        }
        "fill" => {
            let start = center
                .or_else(|| coordinates.as_ref().and_then(|list| list.first().copied()))
                .ok_or_else(|| "'fill' requires 'center' or 'coordinates'".to_string())?;
            let color = color.unwrap_or(1);
            EditPlan::Fill { start, color }
        }
        "box" => {
            let (min, max) = box_arg.ok_or_else(|| "'box' requires a 'box' object".to_string())?;
            let color = color.unwrap_or(1);
            if color != 0 {
                let est = estimate_box_voxels(min, max, mirror);
                if est <= 0 || est > MAX_BOX_VOXELS {
                    return Err(format!("Box exceeds maximum of {MAX_BOX_VOXELS} voxels"));
                }
                if !service.project.can_add_voxels(est as usize) {
                    return Err(format!(
                        "Box would exceed global project limit of {MAX_PROJECT_VOXELS} voxels"
                    ));
                }
            }
            EditPlan::Box { min, max, color }
        }
        "brush" => {
            let center = center.ok_or_else(|| "'brush' requires 'center'".to_string())?;
            if radius < 1 || radius > MAX_BRUSH_RADIUS as i64 {
                return Err(format!(
                    "'radius' must be between 1 and {MAX_BRUSH_RADIUS}"
                ));
            }
            let radius = radius as i32;
            let (color, only_existing) = match mode.as_str() {
                "erase" => (0u8, false),
                "paint" => {
                    let color = color.unwrap_or(1);
                    if color == 0 {
                        return Err("'paint' brush requires a color between 1 and 255".to_string());
                    }
                    (color, true)
                }
                "add" => {
                    let color = color.unwrap_or(1);
                    if color == 0 {
                        return Err("'add' brush requires a color between 1 and 255".to_string());
                    }
                    (color, false)
                }
                other => {
                    return Err(format!(
                        "Unknown brush mode '{other}'. Use 'add', 'paint', or 'erase'"
                    ));
                }
            };
            EditPlan::Brush {
                center,
                radius,
                color,
                only_existing,
            }
        }
        other => return Err(format!("Unknown operation: {other}")),
    };

    if manage_undo {
        service.push_undo();
    }
    let remaining_budget = service.project.remaining_voxel_budget();
    let Some(part) = service.project.parts.get_mut(idx) else {
        if manage_undo {
            service.rollback_undo();
        }
        return Err("Part disappeared".to_string());
    };

    let (summary, changed) = match plan {
        EditPlan::Voxels {
            mut coords,
            color,
            mode,
        } => {
            expand_mirror(&mut coords, part.size, mirror);
            match mode {
                EditMode::Set => {
                    let new_voxels = coords.iter().filter(|p| !part.voxels.contains_key(*p)).count();
                    if new_voxels > remaining_budget {
                        if manage_undo {
                            service.rollback_undo();
                        }
                        return Err(format!(
                            "Operation would exceed global project limit of {MAX_PROJECT_VOXELS} voxels"
                        ));
                    }
                    let changed =
                        crate::domain::services::generators::apply_coords(part, &coords, color);
                    (
                        format!("Set {} voxels in '{}'", coords.len(), part.name),
                        changed,
                    )
                }
                EditMode::Paint => {
                    let mut count = 0usize;
                    for &p in &coords {
                        if part.in_bounds(p) && part.get(p) != 0 && part.set(p, color) {
                            count += 1;
                        }
                    }
                    (
                        format!("Painted {count} voxels in '{}'", part.name),
                        count > 0,
                    )
                }
                EditMode::Clear => {
                    let mut count = 0usize;
                    for &p in &coords {
                        if part.in_bounds(p) && part.set(p, 0) {
                            count += 1;
                        }
                    }
                    (
                        format!("Cleared {count} voxels in '{}'", part.name),
                        count > 0,
                    )
                }
            }
        }
        EditPlan::Fill { start, color } => {
            let changed = apply_flood_fill(part, start, color, mirror);
            (
                format!(
                    "Flood fill {} in '{}'",
                    if changed {
                        "applied"
                    } else {
                        "found nothing to change"
                    },
                    part.name
                ),
                changed,
            )
        }
        EditPlan::Box { min, max, color } => {
            let changed = apply_box(part, min, max, color, mirror);
            (
                format!(
                    "Box {} in '{}'",
                    if changed { "applied" } else { "no change" },
                    part.name
                ),
                changed,
            )
        }
        EditPlan::Brush {
            center,
            radius,
            color,
            only_existing,
        } => {
            let changed = apply_brush(part, center, color, radius, only_existing, mirror);
            (
                format!(
                    "Brush {} in '{}'",
                    if changed { "applied" } else { "no change" },
                    part.name
                ),
                changed,
            )
        }
    };

    if !changed {
        if manage_undo {
            service.rollback_undo();
        }
        return Err("Operation did not change any voxels".to_string());
    }
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": summary,
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repository_fs::FsProjectRepository;
    use crate::routes::public::PublicRoutes;
    use serde_json::{Map, json};

    fn service() -> StudioService {
        StudioService::new(PublicRoutes::resolve(), Box::new(FsProjectRepository))
    }

    fn edit(service: &mut StudioService, operation: &str, color: u8) -> ToolResult {
        let mut args = Map::new();
        args.insert("operation".into(), json!(operation));
        args.insert(
            "box".into(),
            json!({"min": [0, 0, 0], "max": [2, 2, 2]}),
        );
        args.insert("color".into(), json!(color));
        tool_edit(service, &args)
    }

    #[test]
    fn paint_reports_each_changed_voxel() {
        let mut service = service();
        edit(&mut service, "set", 4).unwrap();
        let (painted, _) = edit(&mut service, "paint", 8).unwrap();
        assert!(painted["summary"]
            .as_str()
            .unwrap()
            .contains("Painted 27"));
    }

    #[test]
    fn failed_edit_keeps_redo_history() {
        let mut service = service();
        service.push_undo();
        service.project.parts[0].set([0, 0, 0], 2);
        assert!(service.undo());
        assert_eq!(service.redo_stack.len(), 1);
        let err = edit(&mut service, "paint", 8).unwrap_err();
        assert!(err.contains("did not change"));
        assert_eq!(service.redo_stack.len(), 1);
        assert!(service.undo_stack.is_empty());
    }
}
