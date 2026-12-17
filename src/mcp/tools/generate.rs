use super::helpers::{
    ToolResult, ok, opt_array3, opt_bool, opt_f32, opt_f32_array3, opt_mirror, opt_string, opt_u8,
    part_summary, project_summary, req_string, size_for_coords,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::{MAX_PART_SIZE, VoxelPart};
use crate::domain::services::generators::{
    Axis, ShapeKind, apply_coords, generate_coords, hollow_coords, mirror_coords,
};
use crate::shared::types::VoxelCoord;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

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
        mirror_coords(&mut coords, center, size, mirror);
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
    if let Some(ps) = part_size
        && ps.iter().any(|v| *v <= 0 || *v > MAX_PART_SIZE)
    {
        return Err(format!(
            "'part_size' dimensions must be between 1 and {MAX_PART_SIZE} voxels"
        ));
    }
    let explicit_center = opt_array3(args, "center")?;
    if let Some(c) = explicit_center
        && c.iter().any(|v| v.abs() > MAX_PART_SIZE)
    {
        return Err(format!(
            "'center' coordinates must be between -{MAX_PART_SIZE} and {MAX_PART_SIZE}"
        ));
    }

    let existing = service
        .project
        .parts
        .iter()
        .position(|p| p.name == part_name);

    let (idx, is_new, coords, shift, prepared_part) = if let Some(idx) = existing {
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
        (idx, false, coords, [0; 3], None)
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
        let part = VoxelPart::new(0, part_name.clone(), part_size);
        (0, true, coords, shift, Some(part))
    };

    service.push_undo();
    let idx = if let Some(mut part) = prepared_part {
        part.id = service.project.next_part_id;
        service.project.next_part_id += 1;
        service.project.parts.push(part);
        let idx = service.project.parts.len() - 1;
        service.project.active_part_idx = idx;
        idx
    } else {
        idx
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
        service.rollback_undo();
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

pub fn tool_generate_cup(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?.unwrap_or_else(|| "Taza".to_string());
    if part_name.trim().is_empty() {
        return Err("'part' must not be empty".to_string());
    }

    let diameter_cm = opt_f32(args, "diameter_cm")?.unwrap_or(9.0);
    let height_cm = opt_f32(args, "height_cm")?.unwrap_or(10.0);
    let wall_thickness_cm = opt_f32(args, "wall_thickness_cm")?.unwrap_or(0.5);
    let bottom_thickness_cm = opt_f32(args, "bottom_thickness_cm")?.unwrap_or(0.75);
    let handle_width_cm = opt_f32(args, "handle_width_cm")?.unwrap_or(4.0);
    let handle_thickness_cm = opt_f32(args, "handle_thickness_cm")?.unwrap_or(1.25);
    let handle = if args.contains_key("handle") {
        opt_bool(args, "handle")?
    } else {
        true
    };
    let decorated = if args.contains_key("decorated") {
        opt_bool(args, "decorated")?
    } else {
        true
    };
    let body_color = opt_u8(args, "color")?.unwrap_or(49);
    let accent_color = opt_u8(args, "accent_color")?.unwrap_or(36);
    let trim_color = opt_u8(args, "trim_color")?.unwrap_or(53);
    if body_color == 0 || accent_color == 0 || trim_color == 0 {
        return Err("Cup colors must be between 1 and 255".to_string());
    }

    let resolution = service.project.voxel_size_cm;
    let diameter = cm_to_voxels(diameter_cm, resolution, "diameter_cm", 6.0, 40.0)?;
    let height = cm_to_voxels(height_cm, resolution, "height_cm", 6.0, 40.0)?;
    let wall = cm_to_voxels(
        wall_thickness_cm,
        resolution,
        "wall_thickness_cm",
        0.25,
        1.5,
    )?;
    let bottom = cm_to_voxels(
        bottom_thickness_cm,
        resolution,
        "bottom_thickness_cm",
        0.25,
        2.0,
    )?;
    let handle_width = if handle {
        cm_to_voxels(handle_width_cm, resolution, "handle_width_cm", 2.0, 10.0)?
    } else {
        0
    };
    let handle_thickness = if handle {
        cm_to_voxels(
            handle_thickness_cm,
            resolution,
            "handle_thickness_cm",
            0.5,
            2.5,
        )?
    } else {
        0
    };
    let radius = diameter / 2;
    if radius < 4 || wall >= radius / 2 || height < 8 {
        return Err("Cup dimensions are too small for the selected wall thickness".to_string());
    }

    let padding = 2;
    let center_x = padding + radius + 1;
    let center_z = padding + radius + 1;
    let body_edge_x = center_x + radius;
    let width = body_edge_x + handle_width + padding + 1;
    let depth = center_z + radius + padding + 1;
    let part_size = [width, height, depth];
    if part_size
        .iter()
        .any(|dimension| *dimension < 1 || *dimension > MAX_PART_SIZE)
    {
        return Err("Generated cup exceeds the maximum part dimensions".to_string());
    }
    let bounds_cells = part_size
        .iter()
        .try_fold(1usize, |volume, axis| volume.checked_mul(*axis as usize));
    if bounds_cells.is_none_or(|cells| cells > MAX_GENERATED_BOUNDS_CELLS) {
        return Err(format!(
            "Cup bounds exceed the generation limit of {MAX_GENERATED_BOUNDS_CELLS} cells"
        ));
    }

    let base_thickness = bottom.clamp(1, (height / 4).max(1));
    let lip_height = ((0.5 / resolution).round() as i32)
        .clamp(1, 2)
        .min(height / 8);
    let lip_start = height - lip_height.max(1);
    let base_radius = ((radius as f32 * 0.90).round() as i32).clamp(2, (radius - wall - 1).max(2));
    let foot_radius = (base_radius - 1).max(1) as f32;
    let mut outer_profile = Vec::with_capacity(height as usize);
    let mut inner_profile = Vec::with_capacity(height as usize);
    let mut voxels: HashMap<VoxelCoord, u8> = HashMap::new();

    for y in 0..height {
        let (outer, inner) = if y < base_thickness {
            let outer = if y < base_thickness.min(2) {
                foot_radius
            } else {
                base_radius as f32
            };
            (outer, 0.0)
        } else if y < lip_start {
            let wall_height = (lip_start - base_thickness).max(1) as f32;
            let t = (y - base_thickness) as f32 / wall_height;
            let outer = base_radius as f32 + (radius - base_radius) as f32 * t;
            (outer, outer - wall as f32)
        } else {
            (radius as f32, radius as f32 - wall as f32)
        };
        outer_profile.push(outer);
        inner_profile.push(inner);

        let band_lower = base_thickness + ((height - base_thickness) * 20 / 100).max(2);
        let band_upper = height * 3 / 4;
        let interior_band = height / 2;
        let min_x = center_x - radius - 1;
        let max_x = center_x + radius + 1;
        let min_z = center_z - radius - 1;
        let max_z = center_z + radius + 1;
        for x in min_x..=max_x {
            for z in min_z..=max_z {
                let distance = ((x - center_x).pow(2) + (z - center_z).pow(2)) as f32;
                let distance = distance.sqrt();
                let in_base = y < base_thickness && distance <= outer;
                let in_wall = y >= base_thickness && distance <= outer && distance >= inner;
                if !in_base && !in_wall {
                    continue;
                }

                let mut color = body_color;
                if decorated {
                    let outer_surface = distance >= outer - 0.75;
                    let inner_surface = y >= base_thickness && distance <= inner + 0.75;
                    if y == 0 && outer_surface {
                        color = accent_color;
                    } else if outer_surface && (y == band_lower || y == band_upper) {
                        color = accent_color;
                    } else if outer_surface && (y == band_lower + 1 || y == band_upper + 1) {
                        color = trim_color;
                    } else if inner_surface && (y == interior_band || y == interior_band + 1) {
                        color = accent_color;
                    } else if y == height - 1 && distance >= outer - 1.25 {
                        color = trim_color;
                    } else if y == height - 1 && distance <= inner + 0.75 {
                        color = accent_color;
                    }
                }
                voxels.insert([x, y, z], color);
            }
        }
    }

    if decorated {
        paint_floor_motif(
            &mut voxels,
            center_x,
            center_z,
            base_thickness - 1,
            base_radius as f32,
            accent_color,
            trim_color,
        );
        paint_front_emblem(
            &mut voxels,
            center_x,
            center_z,
            &outer_profile,
            &inner_profile,
            accent_color,
            trim_color,
        );
    }

    if handle {
        add_open_handle(
            &mut voxels,
            center_x,
            center_z,
            &outer_profile,
            height,
            handle_width,
            handle_thickness,
            body_color,
        );
    }

    if voxels.is_empty() {
        return Err("Cup generation produced no voxels".to_string());
    }

    let existing = service
        .project
        .parts
        .iter()
        .position(|part| part.name == part_name);
    let reuse_empty_default = existing.is_none()
        && service.project.parts.len() == 1
        && service.project.parts[0].voxels.is_empty()
        && service.project.parts[0].parent_id.is_none();
    let part_idx = if let Some(idx) = existing {
        let part = &service.project.parts[idx];
        if part.locked {
            return Err(format!("Part is locked: {part_name}"));
        }
        if !part.voxels.is_empty() {
            return Err(format!(
                "Part '{part_name}' already has voxels; choose an empty part name or remove the existing part"
            ));
        }
        if part.parent_id.is_some() {
            return Err(format!("Part '{part_name}' must be a root part"));
        }
        idx
    } else if reuse_empty_default {
        0
    } else {
        usize::MAX
    };

    service.push_undo();
    let idx = if part_idx == usize::MAX {
        service
            .project
            .add_part(part_name.clone(), part_size, [0.0; 3])
    } else {
        part_idx
    };
    let part = &mut service.project.parts[idx];
    part.name = part_name.clone();
    part.size = part_size;
    part.offset = [0.0; 3];
    part.pivot = [part_size[0] as f32 * 0.5, 0.0, part_size[2] as f32 * 0.5];
    part.rotation_deg = [0.0; 3];
    part.voxels = voxels;
    let part = part.clone();
    service.project.active_part_idx = idx;

    ok(json!({
        "summary": format!("Generated detailed cup '{}'", part_name),
        "part": part_summary(&part),
        "body_size_cm": [diameter_cm, height_cm, diameter_cm],
        "overall_width_cm": diameter_cm + if handle { handle_width_cm } else { 0.0 },
        "voxel_size_cm": resolution,
        "project": project_summary(&service.project),
    }))
}

fn cm_to_voxels(
    cm: f32,
    resolution: f32,
    name: &str,
    min_cm: f32,
    max_cm: f32,
) -> Result<i32, String> {
    if !cm.is_finite() || cm < min_cm || cm > max_cm {
        return Err(format!("'{name}' must be between {min_cm} and {max_cm} cm"));
    }
    let voxels = (cm / resolution).round();
    if !voxels.is_finite() || voxels < 1.0 || voxels > 512.0 {
        return Err(format!("'{name}' exceeds the supported voxel dimensions"));
    }
    Ok(voxels as i32)
}

fn paint_floor_motif(
    voxels: &mut HashMap<VoxelCoord, u8>,
    center_x: i32,
    center_z: i32,
    y: i32,
    radius: f32,
    accent: u8,
    trim: u8,
) {
    let inner_ring = (radius * 0.64).max(2.0);
    let outer_ring = (radius * 0.43).max(1.5);
    if y < 0 {
        return;
    }
    let extent = radius.ceil() as i32;
    for x in center_x - extent..=center_x + extent {
        for z in center_z - extent..=center_z + extent {
            let distance = ((x - center_x).pow(2) + (z - center_z).pow(2)) as f32;
            let distance = distance.sqrt();
            let color = if (distance - inner_ring).abs() <= 0.7 {
                Some(accent)
            } else if (distance - outer_ring).abs() <= 0.7 || distance <= 1.0 {
                Some(trim)
            } else {
                None
            };
            if let (Some(color), Some(voxel)) = (color, voxels.get_mut(&[x, y, z])) {
                *voxel = color;
            }
        }
    }
}

fn paint_front_emblem(
    voxels: &mut HashMap<VoxelCoord, u8>,
    center_x: i32,
    center_z: i32,
    outer_profile: &[f32],
    inner_profile: &[f32],
    accent: u8,
    trim: u8,
) {
    let center_y = outer_profile.len() as i32 / 2;
    for dx in -7..=7 {
        for dy in -7..=7 {
            let y = center_y + dy;
            if y < 0 || y as usize >= outer_profile.len() {
                continue;
            }
            let outer = outer_profile[y as usize];
            let inner = inner_profile[y as usize];
            let radial = (outer * outer - (dx * dx) as f32).max(0.0).sqrt();
            let z = center_z + radial.floor() as i32;
            let coord = [center_x + dx, y, z];
            let distance = ((dx * dx + dy * dy) as f32).sqrt();
            let color = if distance <= 1.1 || (distance - 6.0).abs() <= 0.55 {
                Some(trim)
            } else if inner < outer && distance <= 4.8 {
                let angle = (dy as f32).atan2(dx as f32);
                let petal = ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
                let petal_angle = petal as f32 * std::f32::consts::FRAC_PI_4;
                let px = 3.5 * petal_angle.cos();
                let py = 3.5 * petal_angle.sin();
                if ((dx as f32 - px).powi(2) + (dy as f32 - py).powi(2)).sqrt() <= 1.45 {
                    Some(accent)
                } else {
                    None
                }
            } else {
                None
            };
            if let (Some(color), Some(voxel)) = (color, voxels.get_mut(&coord)) {
                *voxel = color;
            }
        }
    }
}

fn add_open_handle(
    voxels: &mut HashMap<VoxelCoord, u8>,
    center_x: i32,
    center_z: i32,
    outer_profile: &[f32],
    height: i32,
    extension: i32,
    thickness: i32,
    color: u8,
) {
    let tube_radius = (thickness as f32 * 0.5).max(1.0);
    let lower_y = (height as f32 * 0.28).round() as i32;
    let upper_y = (height as f32 * 0.72).round() as i32;
    let lower_edge = center_x + outer_profile[lower_y as usize].round() as i32;
    let upper_edge = center_x + outer_profile[upper_y as usize].round() as i32;
    let start = [
        lower_edge as f32 + tube_radius - 1.0,
        lower_y as f32,
        center_z as f32,
    ];
    let end = [
        upper_edge as f32 + tube_radius - 1.0,
        upper_y as f32,
        center_z as f32,
    ];
    let target_mid_x =
        center_x as f32 + outer_profile.last().copied().unwrap_or(0.0) + extension as f32
            - tube_radius;
    let control_x = (target_mid_x - 0.125 * (start[0] + end[0])) / 0.75;
    let control_a = [control_x, height as f32 * 0.12, center_z as f32];
    let control_b = [control_x, height as f32 * 0.88, center_z as f32];
    let samples: Vec<[f32; 3]> = (0..=64)
        .map(|step| cubic_bezier(start, control_a, control_b, end, step as f32 / 64.0))
        .collect();
    let radius_squared = tube_radius * tube_radius;
    let min_x = (samples
        .iter()
        .map(|point| point[0])
        .fold(f32::INFINITY, f32::min)
        - tube_radius)
        .floor() as i32;
    let max_x = (samples
        .iter()
        .map(|point| point[0])
        .fold(f32::NEG_INFINITY, f32::max)
        + tube_radius)
        .ceil() as i32;
    let min_y = (samples
        .iter()
        .map(|point| point[1])
        .fold(f32::INFINITY, f32::min)
        - tube_radius)
        .floor() as i32;
    let max_y = (samples
        .iter()
        .map(|point| point[1])
        .fold(f32::NEG_INFINITY, f32::max)
        + tube_radius)
        .ceil() as i32;
    let min_z = (center_z as f32 - tube_radius).floor() as i32;
    let max_z = (center_z as f32 + tube_radius).ceil() as i32;

    for x in min_x..=max_x {
        for y in min_y.max(0)..=max_y.min(height - 1) {
            for z in min_z..=max_z {
                let point = [x as f32, y as f32, z as f32];
                if samples.windows(2).any(|segment| {
                    point_segment_distance_squared(point, segment[0], segment[1]) <= radius_squared
                }) {
                    voxels.entry([x, y, z]).or_insert(color);
                }
            }
        }
    }
}

fn cubic_bezier(
    start: [f32; 3],
    control_a: [f32; 3],
    control_b: [f32; 3],
    end: [f32; 3],
    t: f32,
) -> [f32; 3] {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    let mut point = [0.0; 3];
    for axis in 0..3 {
        point[axis] = weights[0] * start[axis]
            + weights[1] * control_a[axis]
            + weights[2] * control_b[axis]
            + weights[3] * end[axis];
    }
    point
}

fn point_segment_distance_squared(point: [f32; 3], start: [f32; 3], end: [f32; 3]) -> f32 {
    let segment = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let to_point = [
        point[0] - start[0],
        point[1] - start[1],
        point[2] - start[2],
    ];
    let length_squared =
        segment[0] * segment[0] + segment[1] * segment[1] + segment[2] * segment[2];
    let dot = to_point[0] * segment[0] + to_point[1] * segment[1] + to_point[2] * segment[2];
    let t = if length_squared > 0.0 {
        (dot / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = point[0] - (start[0] + t * segment[0]);
    let dy = point[1] - (start[1] + t * segment[1]);
    let dz = point[2] - (start[2] + t * segment[2]);
    dx * dx + dy * dy + dz * dz
}
