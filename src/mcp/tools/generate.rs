use super::helpers::{
    ToolResult, is_descendant, ok, opt_array3, opt_bool, opt_bool_default, opt_color_arg, opt_f32,
    opt_f32_array3, opt_i64, opt_mirror, opt_string, opt_u64, part_summary, project_summary,
    req_color_arg, req_string, resolve_color_value, resolve_part_id, size_for_coords,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::animation::{AnimationClip, PartKeyframe};
use crate::domain::entities::voxel::{MAX_PART_SIZE, MAX_PROJECT_VOXELS, VoxelPart, VoxelProject};
use crate::domain::services::generators::{
    Axis, ShapeKind, apply_coords, generate_coords, hollow_coords, mirror_coords,
};
use crate::shared::types::{Interpolation, VoxelCoord};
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
) -> HashSet<VoxelCoord> {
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
    execute_generate(service, args, true)
}

pub(crate) fn execute_generate(
    service: &mut StudioService,
    args: &Map<String, Value>,
    manage_undo: bool,
) -> ToolResult {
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

    let offset = opt_f32_array3(args, "offset")?;
    let pivot = opt_f32_array3(args, "pivot")?;
    let rotation_deg = opt_f32_array3(args, "rotation_deg")?;
    let parent_name = opt_string(args, "parent")?;
    let parent_id_arg = opt_u64(args, "parent_id")?;
    let requested_parent = if parent_name.is_some() || parent_id_arg.is_some() {
        Some(resolve_part_id(
            &service.project,
            parent_name.as_deref(),
            parent_id_arg,
        )?)
    } else {
        None
    };

    let color = req_color_arg(&mut service.project, args, "color")?;

    let existing = service
        .project
        .parts
        .iter()
        .position(|p| p.name == part_name);

    let (idx, is_new, coords, shift, prepared_part) = if let Some(idx) = existing {
        if service.project.parts[idx].locked {
            return Err(format!("Part is locked: {part_name}"));
        }
        let existing_id = service.project.parts[idx].id;
        if let Some(pid) = requested_parent {
            if pid == existing_id || is_descendant(&service.project, existing_id, pid) {
                return Err("Reparenting would create a cycle".to_string());
            }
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

    let shifted: HashSet<VoxelCoord> = if shift != [0; 3] {
        coords
            .iter()
            .map(|p| [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]])
            .collect()
    } else {
        coords
    };

    let new_voxels_needed = if prepared_part.is_some() {
        shifted.len()
    } else {
        let existing_part = &service.project.parts[idx];
        shifted
            .iter()
            .filter(|p| !existing_part.voxels.contains_key(*p))
            .count()
    };
    if !service.project.can_add_voxels(new_voxels_needed) {
        return Err(format!(
            "Generated shape would exceed global limit of {MAX_PROJECT_VOXELS} voxels"
        ));
    }

    if manage_undo {
        service.push_undo();
    }
    let idx = if let Some(mut part) = prepared_part {
        part.id = service.project.next_part_id;
        service.project.next_part_id += 1;
        if let Some(pid) = requested_parent {
            part.parent_id = Some(pid);
        }
        service.project.parts.push(part);
        let idx = service.project.parts.len() - 1;
        service.project.active_part_idx = idx;
        idx
    } else {
        idx
    };

    let changed = apply_coords(&mut service.project.parts[idx], &shifted, color);
    if !changed {
        if manage_undo {
            service.rollback_undo();
        }
        return Err("Generation did not change any voxels".to_string());
    }

    if !is_new {
        if let Some(pid) = requested_parent {
            let child_id = service.project.parts[idx].id;
            if !service.project.set_part_parent(child_id, Some(pid)) {
                if manage_undo {
                    service.rollback_undo();
                }
                return Err("Could not set parent for generated part".to_string());
            }
        }
    }
    if let Some(part) = service.project.parts.get_mut(idx) {
        if let Some(off) = offset {
            part.offset = off;
        }
        if let Some(piv) = pivot {
            part.pivot = piv;
        }
        if let Some(rot) = rotation_deg {
            part.rotation_deg = rot;
        }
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

pub fn tool_generate_humanoid(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let project_name = opt_string(args, "name")?;
    let pose = opt_string(args, "pose")?
        .unwrap_or_else(|| "tpose".to_string())
        .to_ascii_lowercase();
    let build = opt_string(args, "build")?
        .unwrap_or_else(|| "male".to_string())
        .to_ascii_lowercase();
    let theme = opt_string(args, "theme")?
        .unwrap_or_else(|| "default".to_string())
        .to_ascii_lowercase();
    let height_voxels = opt_i64(args, "height_voxels")?.unwrap_or(48);
    if !(24..=96).contains(&height_voxels) {
        return Err("'height_voxels' must be between 24 and 96".to_string());
    }
    let h = height_voxels as i32;
    let is_postapoc = matches!(
        theme.as_str(),
        "postapocalyptic" | "post_apocalyptic" | "postapoc" | "raider" | "survivor" | "wasteland"
    );
    let is_scifi = matches!(theme.as_str(), "scifi" | "sci_fi" | "cyberpunk" | "cyber");
    let is_knight = matches!(theme.as_str(), "knight" | "medieval" | "armor");

    let (arm_l_rot, arm_r_rot) = match pose.as_str() {
        "tpose" | "t-pose" | "t_pose" => ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        "apose" | "a-pose" | "a_pose" => ([0.0, 0.0, -35.0], [0.0, 0.0, 35.0]),
        "idle" => ([0.0, 0.0, -76.0], [0.0, 0.0, 76.0]),
        other => {
            return Err(format!(
                "Unknown pose '{other}'. Use 'tpose', 'apose', or 'idle'"
            ));
        }
    };

    if !matches!(
        build.as_str(),
        "male" | "female" | "athletic" | "heavy"
    ) {
        return Err(format!(
            "Unknown build '{build}'. Use 'male', 'female', 'athletic', or 'heavy'"
        ));
    }

    let replace_project = opt_bool_default(args, "replace_project", true)?;

    // Resolve palette colors up front (registering custom hexes cleanly).
    let (def_skin, def_hair, def_shirt, def_pants, def_armor, def_boot, def_accent) =
        if is_postapoc {
            ("#C88E68", "#2B221E", "#4B5340", "#384148", "#6B4A34", "#231E1C", "#B8542C")
        } else if is_scifi {
            ("#D8A684", "#1F2634", "#2D394D", "#222936", "#4D6380", "#1C212A", "#38D6FF")
        } else if is_knight {
            ("#DCAD8C", "#4A3222", "#6D7682", "#3D424B", "#8F99A6", "#2E2520", "#9E2A2B")
        } else {
            ("#DCA882", "#3A281E", "#3B6496", "#313B4D", "#5E4330", "#262220", "#C87A32")
        };

    let mut palette_proj = if replace_project {
        let mut p = VoxelProject::new_blank_scene();
        p.voxel_size_cm = service.project.voxel_size_cm;
        p
    } else {
        service.project.clone()
    };

    let skin_c = match opt_color_arg(&mut palette_proj, args, "skin_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_skin))?,
    };
    let hair_c = match opt_color_arg(&mut palette_proj, args, "hair_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_hair))?,
    };
    let shirt_c = match opt_color_arg(&mut palette_proj, args, "shirt_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_shirt))?,
    };
    let pants_c = match opt_color_arg(&mut palette_proj, args, "pants_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_pants))?,
    };
    let armor_c = match opt_color_arg(&mut palette_proj, args, "armor_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_armor))?,
    };
    let boot_c = match opt_color_arg(&mut palette_proj, args, "boot_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_boot))?,
    };
    let accent_c = match opt_color_arg(&mut palette_proj, args, "accent_color")? {
        Some(c) if c > 0 => c,
        _ => resolve_color_value(&mut palette_proj, &json!(def_accent))?,
    };
    let metal_c = resolve_color_value(&mut palette_proj, &json!("#8D96A0"))?;
    let dark_c = resolve_color_value(&mut palette_proj, &json!("#181A1F"))?;
    let cloth_c = resolve_color_value(&mut palette_proj, &json!("#9B8E74"))?;
    let visor_c = resolve_color_value(&mut palette_proj, &json!("#66C7D6"))?;

    let s = h as f32 / 48.0;
    let leg_h = (h as f32 * 0.42).round() as i32;
    let torso_h = (h as f32 * 0.35).round() as i32;
    let head_h = (h - leg_h - torso_h).max(6);

    let (torso_w, torso_d, leg_w, leg_d, arm_len, arm_thick, head_w, head_d) = match build.as_str()
    {
        "female" => (
            (11.0 * s).round().max(6.0) as i32,
            (7.0 * s).round().max(4.0) as i32,
            (4.0 * s).round().max(3.0) as i32,
            (5.0 * s).round().max(3.0) as i32,
            (15.0 * s).round().max(8.0) as i32,
            (4.0 * s).round().max(3.0) as i32,
            (9.0 * s).round().max(6.0) as i32,
            (9.0 * s).round().max(6.0) as i32,
        ),
        "heavy" => (
            (16.0 * s).round().max(8.0) as i32,
            (10.0 * s).round().max(5.0) as i32,
            (6.0 * s).round().max(3.0) as i32,
            (7.0 * s).round().max(4.0) as i32,
            (17.0 * s).round().max(9.0) as i32,
            (6.0 * s).round().max(3.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
        ),
        "athletic" => (
            (15.0 * s).round().max(7.0) as i32,
            (8.0 * s).round().max(4.0) as i32,
            (5.0 * s).round().max(3.0) as i32,
            (6.0 * s).round().max(4.0) as i32,
            (17.0 * s).round().max(9.0) as i32,
            (5.0 * s).round().max(3.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
        ),
        _ => (
            (14.0 * s).round().max(7.0) as i32,
            (8.0 * s).round().max(4.0) as i32,
            (5.0 * s).round().max(3.0) as i32,
            (6.0 * s).round().max(4.0) as i32,
            (17.0 * s).round().max(9.0) as i32,
            (5.0 * s).round().max(3.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
            (10.0 * s).round().max(6.0) as i32,
        ),
    };

    let base_id = if replace_project {
        1u64
    } else {
        palette_proj.next_part_id
    };
    let torso_id = base_id;
    let head_id = base_id + 1;
    let arm_l_id = base_id + 2;
    let arm_r_id = base_id + 3;
    let leg_l_id = base_id + 4;
    let leg_r_id = base_id + 5;

    // 1. TORSO
    let back_pad = if is_postapoc || is_scifi { 5 } else { 1 };
    let front_pad = 1;
    let side_pad = 1;
    let torso_size = [
        torso_w + side_pad * 2,
        torso_h,
        torso_d + back_pad + front_pad,
    ];
    let mut torso = VoxelPart::new(torso_id, "Torso", torso_size);
    torso.pivot = [
        side_pad as f32 + torso_w as f32 * 0.5,
        0.0,
        back_pad as f32 + torso_d as f32 * 0.5,
    ];
    torso.offset = [0.0, leg_h as f32, 0.0];

    let x0 = side_pad;
    let x1 = side_pad + torso_w - 1;
    let z0 = back_pad;
    let z1 = back_pad + torso_d - 1;
    let cx = (x0 + x1) / 2;

    // Taper waist slightly in lower torso, broader chest in upper torso.
    for y in 0..torso_h {
        let waist_inset = if y >= 2 && y <= torso_h / 3 && torso_w >= 10 {
            1
        } else {
            0
        };
        torso.fill_box(
            [x0 + waist_inset, y, z0],
            [x1 - waist_inset, y, z1],
            shirt_c,
        );
    }
    // Exposed neck base / collar opening on upper chest
    torso.fill_box([cx - 1, torso_h - 1, z1], [cx + 1, torso_h - 1, z1], skin_c);
    // Belt around waist (y = 1..=2)
    let belt_top = (torso_h / 6).clamp(1, 2);
    torso.fill_box([x0, 0, z0], [x1, belt_top, z1], armor_c);
    // Belt buckle front
    torso.fill_box([cx - 1, 0, z1 + 1], [cx + 1, belt_top, z1 + 1], metal_c);
    // Belt pouches on sides
    torso.fill_box([x0 - 1, 0, z0 + 1], [x0 - 1, belt_top, z1 - 1], armor_c);
    torso.fill_box([x1 + 1, 0, z0 + 1], [x1 + 1, belt_top, z1 - 1], armor_c);

    if is_postapoc {
        // Diagonal leather chest harness & bandolier
        for y in (belt_top + 1)..torso_h {
            let t = (y - belt_top) as f32 / (torso_h - belt_top).max(1) as f32;
            let bx = x0 + (t * (torso_w - 2) as f32).round() as i32;
            torso.set([bx.clamp(x0, x1), y, z1 + 1], armor_c);
            torso.set([(bx + 1).clamp(x0, x1), y, z1 + 1], armor_c);
            torso.set([bx.clamp(x0, x1), y, z0 - 1], armor_c);
            if y % 3 == 0 {
                torso.set([bx.clamp(x0, x1), y, z1 + 1], metal_c);
            }
        }
        // Asymmetrical chest armor plate on left pec
        torso.fill_box(
            [cx + 1, torso_h * 55 / 100, z1 + 1],
            [x1, torso_h - 2, z1 + 1],
            accent_c,
        );
        // Scarf / tattered neck wrap
        torso.fill_box(
            [x0 + 1, torso_h - 2, z0],
            [x1 - 1, torso_h - 1, z1],
            cloth_c,
        );
        // Scavenger backpack on back (-Z)
        let bp_x0 = (cx - torso_w / 3).max(x0);
        let bp_x1 = (cx + torso_w / 3).min(x1);
        let bp_y0 = belt_top + 2;
        let bp_y1 = (torso_h - 2).max(bp_y0 + 2);
        torso.fill_box([bp_x0, bp_y0, (z0 - 4).max(0)], [bp_x1, bp_y1, z0 - 1], armor_c);
        // Rolled bedroll on top of backpack
        torso.fill_box(
            [bp_x0 - 1, bp_y1 + 1, (z0 - 3).max(0)],
            [bp_x1 + 1, (bp_y1 + 2).min(torso_h - 1), z0 - 1],
            cloth_c,
        );
        // Metallic canteen / canister accent on backpack
        torso.fill_box([bp_x0, bp_y0 + 1, (z0 - 4).max(0)], [bp_x0 + 1, bp_y0 + 3, (z0 - 4).max(0)], metal_c);
    } else if is_scifi || is_knight {
        torso.fill_box(
            [x0 + 1, torso_h / 2, z1 + 1],
            [x1 - 1, torso_h - 2, z1 + 1],
            armor_c,
        );
        torso.set([cx, torso_h * 3 / 4, z1 + 1], accent_c);
        torso.fill_box([x0 + 2, torso_h / 3, z0 - 1], [x1 - 2, torso_h - 2, z0 - 1], armor_c);
    }

    // 2. HEAD
    let head_size = [head_w, head_h, head_d];
    let mut head = VoxelPart::new(head_id, "Cabeza", head_size);
    head.parent_id = Some(torso_id);
    head.pivot = [head_w as f32 * 0.5, 0.0, head_d as f32 * 0.5];
    head.offset = [0.0, torso_h as f32, 0.0];

    let neck_h = (head_h / 5).max(1);
    let n_pad_x = (head_w / 4).max(2);
    let n_pad_z = (head_d / 4).max(2);
    // Neck cylinder/box
    head.fill_box(
        [n_pad_x, 0, n_pad_z],
        [head_w - 1 - n_pad_x, neck_h, head_d - 1 - n_pad_z],
        skin_c,
    );
    // Cranium + face
    head.fill_box([1, neck_h, 1], [head_w - 2, head_h - 2, head_d - 2], skin_c);
    // Taper crown top
    head.fill_box([2, head_h - 1, 2], [head_w - 3, head_h - 1, head_d - 3], hair_c);
    // Hair top + back
    head.fill_box([1, head_h - 2, 1], [head_w - 2, head_h - 2, head_d - 2], hair_c);
    head.fill_box([1, neck_h + 2, 1], [head_w - 2, head_h - 2, 2], hair_c);
    // Ears
    let ear_y = neck_h + (head_h - neck_h) / 2;
    let ear_z = head_d / 2;
    head.fill_box([0, ear_y - 1, ear_z], [0, ear_y, ear_z + 1], skin_c);
    head.fill_box(
        [head_w - 1, ear_y - 1, ear_z],
        [head_w - 1, ear_y, ear_z + 1],
        skin_c,
    );
    // Nose & eyes on front (+Z = head_d - 2..head_d - 1)
    let fz = head_d - 2;
    let eye_y = neck_h + (head_h - neck_h) * 55 / 100;
    let eye_lx = (head_w / 2) + (head_w / 5).max(1);
    let eye_rx = (head_w / 2) - (head_w / 5).max(1) - if head_w % 2 == 0 { 1 } else { 0 };
    head.set([eye_lx.min(head_w - 2), eye_y, fz], dark_c);
    head.set([eye_rx.max(1), eye_y, fz], dark_c);
    head.set([head_w / 2, eye_y - 1, head_d - 1], skin_c);

    if is_postapoc {
        // Forehead scavenger goggles
        let gog_y = (eye_y + 2).min(head_h - 2);
        head.fill_box([1, gog_y, 1], [head_w - 2, gog_y, head_d - 2], dark_c);
        head.fill_box([eye_rx.max(2) - 1, gog_y, head_d - 1], [eye_rx.max(2) + 1, gog_y, head_d - 1], visor_c);
        head.fill_box([eye_lx.min(head_w - 3) - 1, gog_y, head_d - 1], [eye_lx.min(head_w - 3) + 1, gog_y, head_d - 1], visor_c);
        // Half-face respirator / cloth mask on lower jaw
        let mask_top = (eye_y - 1).max(neck_h + 1);
        head.fill_box([1, neck_h, head_d - 2], [head_w - 2, mask_top, head_d - 1], cloth_c);
        head.fill_box([head_w / 2 - 1, neck_h, head_d - 1], [head_w / 2, neck_h + 1, head_d - 1], metal_c);
    } else if build == "male" || build == "heavy" {
        // Subtle beard / jaw definition
        head.fill_box([2, neck_h, head_d - 2], [head_w - 3, neck_h + 1, head_d - 2], hair_c);
    }

    // 3. LEFT ARM (+X) & 4. RIGHT ARM (-X)
    let arm_size = [arm_len + 1, arm_thick + 2, arm_thick + 2];
    let shoulder_y = (arm_thick + 2) as f32 * 0.5;
    let shoulder_z = (arm_thick + 2) as f32 * 0.5;
    let arm_offset_y = torso_h as f32 - (arm_thick as f32 * 0.5 + 1.0);

    let mut arm_l = VoxelPart::new(arm_l_id, "Brazo Izq", arm_size);
    arm_l.parent_id = Some(torso_id);
    arm_l.pivot = [1.0, shoulder_y, shoulder_z];
    arm_l.offset = [torso_w as f32 * 0.5, arm_offset_y, 0.0];
    arm_l.rotation_deg = arm_l_rot;

    let mut arm_r = VoxelPart::new(arm_r_id, "Brazo Der", arm_size);
    arm_r.parent_id = Some(torso_id);
    arm_r.pivot = [arm_len as f32, shoulder_y, shoulder_z];
    arm_r.offset = [-(torso_w as f32 * 0.5), arm_offset_y, 0.0];
    arm_r.rotation_deg = arm_r_rot;

    // Populate Brazo Izq (shoulder at x=0..1, fingertips at x=arm_len)
    let ay0 = 1;
    let ay1 = arm_thick;
    let az0 = 1;
    let az1 = arm_thick;
    let hand_start = (arm_len * 76 / 100).max(arm_len - 4);
    let sleeve_end_l = if is_postapoc { arm_len / 3 } else { arm_len * 68 / 100 };
    arm_l.fill_box([0, ay0, az0], [sleeve_end_l, ay1, az1], shirt_c);
    arm_l.fill_box([sleeve_end_l + 1, ay0, az0], [arm_len, ay1, az1], skin_c);
    // Hand + thumb (+Z)
    arm_l.fill_box([hand_start, ay0, az0], [arm_len, ay1, az1], if is_postapoc { armor_c } else { skin_c });
    arm_l.set([hand_start, ay0 + 1, az1 + 1], skin_c);
    if is_postapoc {
        // Armored scrap pauldron over left shoulder
        arm_l.fill_box([0, ay0, 0], [arm_len / 4 + 1, ay1 + 1, az1 + 1], armor_c);
        arm_l.fill_box([1, ay1 + 1, 1], [arm_len / 4, ay1 + 1, az1], accent_c);
        // Leather wrist bracer
        arm_l.fill_box([hand_start - 3, ay0, az0], [hand_start - 1, ay1, az1], armor_c);
    }

    // Populate Brazo Der (shoulder at x=arm_len-1..arm_len, fingertips at x=0)
    let hand_end_r = arm_len - hand_start;
    let sleeve_start_r = if is_postapoc { arm_len * 45 / 100 } else { arm_len * 32 / 100 };
    arm_r.fill_box([sleeve_start_r, ay0, az0], [arm_len, ay1, az1], shirt_c);
    arm_r.fill_box([0, ay0, az0], [sleeve_start_r - 1, ay1, az1], skin_c);
    arm_r.fill_box([0, ay0, az0], [hand_end_r, ay1, az1], if is_postapoc { armor_c } else { skin_c });
    arm_r.set([hand_end_r, ay0 + 1, az1 + 1], skin_c);
    if is_postapoc {
        // Rolled sleeve cuff + forearm cloth bandage wrap
        arm_r.fill_box([sleeve_start_r, ay0, az0], [sleeve_start_r + 1, ay1, az1], accent_c);
        arm_r.fill_box([hand_end_r + 1, ay0, az0], [hand_end_r + 4, ay1, az1], cloth_c);
    }

    // 5. LEFT LEG (+X) & 6. RIGHT LEG (-X)
    let leg_size = [leg_w + 1, leg_h, leg_d + 2];
    let leg_cx = leg_w as f32 * 0.5;
    let leg_cz = leg_d as f32 * 0.5;
    let hip_x = (torso_w as f32 * 0.27).max(leg_w as f32 * 0.55);

    let mut leg_l = VoxelPart::new(leg_l_id, "Pierna Izq", leg_size);
    leg_l.parent_id = Some(torso_id);
    leg_l.pivot = [leg_cx, leg_h as f32, leg_cz];
    leg_l.offset = [hip_x, 0.0, 0.0];

    let mut leg_r = VoxelPart::new(leg_r_id, "Pierna Der", leg_size);
    leg_r.parent_id = Some(torso_id);
    leg_r.pivot = [leg_cx, leg_h as f32, leg_cz];
    leg_r.offset = [-hip_x, 0.0, 0.0];

    let boot_h = (leg_h / 4).max(3);
    let knee_y0 = leg_h * 45 / 100;
    let knee_y1 = (knee_y0 + 2).min(leg_h - 1);
    for (is_left, leg) in [(true, &mut leg_l), (false, &mut leg_r)] {
        // Trousers
        leg.fill_box([0, boot_h, 0], [leg_w - 1, leg_h - 1, leg_d - 1], pants_c);
        // Boot shaft & sole
        leg.fill_box([0, 1, 0], [leg_w - 1, boot_h - 1, leg_d - 1], boot_c);
        leg.fill_box([0, 0, 0], [leg_w - 1, 1, leg_d + 1], dark_c);
        leg.fill_box([0, 1, leg_d], [leg_w - 1, 2, leg_d + 1], boot_c);
        if is_postapoc {
            // Asymmetrical knee pad & cargo pocket
            leg.fill_box(
                [0, knee_y0, leg_d],
                [leg_w - 1, knee_y1, leg_d],
                if is_left { accent_c } else { armor_c },
            );
            if is_left {
                leg.fill_box([leg_w, knee_y1 + 1, 1], [leg_w, leg_h - 3, leg_d - 2], armor_c);
            } else {
                // Leg strap / shin guard on right leg
                leg.fill_box([0, boot_h + 1, 0], [leg_w - 1, boot_h + 2, leg_d - 1], armor_c);
            }
        }
    }

    let generated_parts = vec![torso, head, arm_l, arm_r, leg_l, leg_r];
    let added_voxels: usize = generated_parts.iter().map(|p| p.voxels.len()).sum();

    if replace_project {
        if added_voxels > MAX_PROJECT_VOXELS {
            return Err(format!(
                "Humanoid exceeds global limit of {MAX_PROJECT_VOXELS} voxels"
            ));
        }
    } else if !service.project.can_add_voxels(added_voxels) {
        return Err(format!(
            "Humanoid would exceed global limit of {MAX_PROJECT_VOXELS} voxels"
        ));
    }

    service.push_undo();
    if replace_project {
        palette_proj.name = project_name.unwrap_or_else(|| {
            if is_postapoc {
                "Personaje Postapocalíptico".to_string()
            } else {
                "Humanoide".to_string()
            }
        });
        palette_proj.parts = generated_parts;
        palette_proj.active_part_idx = 0;
        palette_proj.next_part_id = base_id + 6;
        let mut clip = AnimationClip::new(1, "Idle");
        clip.duration = 48;
        clip.track_mut(head_id).upsert_keyframe(PartKeyframe {
            frame: 0,
            offset: [0.0, torso_h as f32, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            interp: Interpolation::EaseInOut,
        });
        clip.track_mut(head_id).upsert_keyframe(PartKeyframe {
            frame: 24,
            offset: [0.0, torso_h as f32 + 0.3, 0.0],
            rotation_deg: [0.0, 6.0, 0.0],
            interp: Interpolation::EaseInOut,
        });
        clip.track_mut(head_id).upsert_keyframe(PartKeyframe {
            frame: 48,
            offset: [0.0, torso_h as f32, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            interp: Interpolation::EaseInOut,
        });
        palette_proj.animations = vec![clip];
        palette_proj.active_anim_idx = 0;
        palette_proj.next_anim_id = 2;
        service.project = palette_proj;
    } else {
        service.project.palette = palette_proj.palette;
        service.project.parts.extend(generated_parts);
        service.project.next_part_id = base_id + 6;
        service.project.active_part_idx = service.project.parts.len() - 6;
    }

    ok(json!({
        "summary": format!(
            "Generated articulated '{}' humanoid ({}, {}, {} voxels across 6 rigged parts)",
            theme, build, pose, added_voxels
        ),
        "pose": pose,
        "build": build,
        "theme": theme,
        "height_voxels": h,
        "height_cm": h as f32 * service.project.voxel_size_cm,
        "colors_used": {
            "skin": skin_c,
            "hair": hair_c,
            "shirt": shirt_c,
            "pants": pants_c,
            "armor": armor_c,
            "boot": boot_c,
            "accent": accent_c
        },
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
    let handle = opt_bool_default(args, "handle", true)?;
    let decorated = opt_bool_default(args, "decorated", true)?;

    let body_color = opt_color_arg(&mut service.project, args, "color")?.unwrap_or(49);
    let accent_color = opt_color_arg(&mut service.project, args, "accent_color")?.unwrap_or(36);
    let trim_color = opt_color_arg(&mut service.project, args, "trim_color")?.unwrap_or(53);
    if body_color == 0 || accent_color == 0 || trim_color == 0 {
        return Err("Cup colors must not be 0/transparent".to_string());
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
    if !service.project.can_add_voxels(voxels.len()) {
        return Err(format!(
            "Cup would exceed global limit of {MAX_PROJECT_VOXELS} voxels"
        ));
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
