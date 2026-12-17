use super::helpers::{
    ToolResult, ok, opt_array3, opt_bool, opt_f32_array3, opt_mirror, opt_u8, part_summary,
    project_summary, req_string, size_for_coords,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::{MAX_PART_SIZE, VoxelPart};
use crate::domain::services::generators::{
    Axis, ShapeKind, apply_coords, generate_coords, hollow_coords, mirror_coords,
};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const MAX_GENERATED_BOUNDS_CELLS: usize = 2_000_000;

fn build_coords(
    shape: ShapeKind,
    size: [i32; 3],
    center: [i32; 3],
    axis: Axis,
    hollow: bool,
    mirror: crate::shared::types::MirrorAxes,
) -> HashSet<crate::shared::types::VoxelCoord> {
    let mut coords = generate_coords(shape, size, center, axis);
    if hollow {
        hollow_coords(&mut coords);
    }
    if mirror.x || mirror.y || mirror.z {
        mirror_coords(&mut coords, center, mirror);
    }
    coords
}

fn shape_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Box => "box",
        ShapeKind::Sphere => "sphere",
        ShapeKind::Ellipsoid => "ellipsoid",
        ShapeKind::Cylinder => "cylinder",
        ShapeKind::Cone => "cone",
        ShapeKind::Pyramid => "pyramid",
    }
}

pub fn tool_generate(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = req_string(args, "part")?.to_string();
    let shape = ShapeKind::parse(req_string(args, "shape")?)
        .ok_or_else(|| format!("Unknown shape. Use one of: {}", ShapeKind::all().join(", ")))?;
    let size_voxels = opt_array3(args, "size")?;
    let size_cm = opt_f32_array3(args, "size_cm")?;
    let size = match (size_voxels, size_cm) {
        (Some(size), None) => size,
        (None, Some(size_cm)) => {
            if size_cm.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return Err("'size_cm' values must be positive numbers".to_string());
            }
            size_cm.map(|cm| (cm / service.project.voxel_size_cm).round().max(1.0) as i32)
        }
        (Some(_), Some(_)) => {
            return Err("Provide either 'size' or 'size_cm', not both".to_string());
        }
        (None, None) => {
            return Err("Provide 'size' in voxels or 'size_cm' in centimeters".to_string());
        }
    };
    if size.iter().any(|v| *v <= 0 || *v > MAX_PART_SIZE) {
        return Err(format!(
            "Shape dimensions must be between 1 and {MAX_PART_SIZE} voxels"
        ));
    }
    let bounds_cells = size
        .iter()
        .try_fold(1usize, |volume, axis| volume.checked_mul(*axis as usize));
    if bounds_cells.is_none_or(|cells| cells > MAX_GENERATED_BOUNDS_CELLS) {
        return Err(format!(
            "Shape bounds exceed the generation limit of {MAX_GENERATED_BOUNDS_CELLS} cells; split the object into smaller parts"
        ));
    }
    let color = opt_u8(args, "color")?
        .filter(|v| *v > 0)
        .ok_or_else(|| "'color' is required and must be between 1 and 255".to_string())?;
    let axis = match args.get("axis") {
        None | Some(Value::Null) => Axis::Y,
        Some(value) => Axis::parse(value.as_str().ok_or("'axis' must be a string")?)
            .ok_or_else(|| "'axis' must be one of x, y, z".to_string())?,
    };
    let hollow = opt_bool(args, "hollow")?;
    let mirror = opt_mirror(args)?;
    let part_size = opt_array3(args, "part_size")?;
    let explicit_center = opt_array3(args, "center")?;

    let existing = service
        .project
        .parts
        .iter()
        .position(|p| p.name == part_name);

    service.push_undo();
    let (idx, is_new, coords, shift) = if let Some(idx) = existing {
        if service.project.parts[idx].locked {
            return Err(format!("Part is locked: {part_name}"));
        }
        let center = explicit_center.unwrap_or_else(|| {
            let p = &service.project.parts[idx];
            [p.size[0] / 2, p.size[1] / 2, p.size[2] / 2]
        });
        let coords = build_coords(shape, size, center, axis, hollow, mirror);
        if coords.is_empty() {
            return Err("Generated shape is empty".to_string());
        }
        (idx, false, coords, [0; 3])
    } else {
        let (part_size, shift, coords) = if let Some(ps) = part_size {
            let center = explicit_center.unwrap_or([ps[0] / 2, ps[1] / 2, ps[2] / 2]);
            let coords = build_coords(shape, size, center, axis, hollow, mirror);
            if coords.is_empty() {
                return Err("Generated shape is empty".to_string());
            }
            (ps, [0; 3], coords)
        } else {
            let center = explicit_center.unwrap_or([16, 16, 16]);
            let coords = build_coords(shape, size, center, axis, hollow, mirror);
            if coords.is_empty() {
                return Err("Generated shape is empty".to_string());
            }
            let (part_size, min) = size_for_coords(&coords, 2);
            (part_size, min, coords)
        };

        let id = service.project.next_part_id;
        service.project.next_part_id += 1;
        let part = VoxelPart::new(id, part_name.clone(), part_size);
        service.project.parts.push(part);
        let idx = service.project.parts.len() - 1;
        service.project.active_part_idx = idx;
        (idx, true, coords, shift)
    };

    let shifted: HashSet<crate::shared::types::VoxelCoord> = if shift != [0; 3] {
        coords
            .iter()
            .map(|p| [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]])
            .collect()
    } else {
        coords
    };
    let changed = apply_coords(&mut service.project.parts[idx], &shifted, color);
    if !changed {
        if is_new {
            let new_id = service.project.parts[idx].id;
            service.project.remove_part(new_id);
        }
        return Err("Generation did not change any voxels".to_string());
    }

    let summary_text = format!(
        "Generated {} in '{}' ({} voxels, {} part)",
        shape_name(shape),
        part_name,
        shifted.len(),
        if is_new { "created" } else { "updated" }
    );
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": summary_text,
        "size_voxels": size,
        "size_cm": size.map(|axis| axis as f32 * service.project.voxel_size_cm),
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}
