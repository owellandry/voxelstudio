use crate::domain::entities::voxel::{VoxelPart, VoxelProject};
use crate::shared::types::{MirrorAxes, VoxelCoord};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

pub type ToolResult = Result<(Value, String), String>;

pub const MAX_READ_VOXELS: usize = 100_000;

pub fn ok(value: Value) -> ToolResult {
    let text = value
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("OK")
        .to_string();
    Ok((value, text))
}

pub fn req_string<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("'{key}' is required and must be a string"))
}

pub fn opt_string(args: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("'{key}' must be a string")),
    }
}

pub fn opt_i64(args: &Map<String, Value>, key: &str) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be an integer")),
        Some(_) => Err(format!("'{key}' must be an integer")),
    }
}

pub fn opt_f32(args: &Map<String, Value>, key: &str) -> Result<Option<f32>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let v = n
                .as_f64()
                .ok_or_else(|| format!("'{key}' must be a number"))? as f32;
            if !v.is_finite() {
                return Err(format!("'{key}' must be a finite f32 number"));
            }
            Ok(Some(v))
        }
        Some(_) => Err(format!("'{key}' must be a number")),
    }
}

pub fn opt_u64(args: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be a non-negative integer")),
        Some(_) => Err(format!("'{key}' must be a non-negative integer")),
    }
}

pub fn opt_u8(args: &Map<String, Value>, key: &str) -> Result<Option<u8>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let v = n
                .as_u64()
                .ok_or_else(|| format!("'{key}' must be an integer"))?;
            if v > u8::MAX as u64 {
                Err(format!("'{key}' must be between 0 and 255"))
            } else {
                Ok(Some(v as u8))
            }
        }
        Some(_) => Err(format!("'{key}' must be an integer")),
    }
}

pub fn opt_bool(args: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("'{key}' must be a boolean")),
    }
}

pub fn opt_bool_default(
    args: &Map<String, Value>,
    key: &str,
    default: bool,
) -> Result<bool, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("'{key}' must be a boolean")),
    }
}

pub fn resolve_color_value(project: &mut VoxelProject, value: &Value) -> Result<u8, String> {
    if let Some(index) = value.as_u64() {
        if index > 255 {
            return Err("Índice de color fuera de rango (0..=255)".to_string());
        }
        return Ok(index as u8);
    }

    let raw = value
        .as_str()
        .ok_or_else(|| "'color' debe ser un índice (0..=255) o una cadena '#rrggbb'".to_string())?
        .trim();
    let lower = raw.to_ascii_lowercase();
    if lower == "none" || lower == "erase" || lower == "transparent" || lower == "0" {
        return Ok(0);
    }
    if let Ok(index) = lower.parse::<u8>() {
        return Ok(index);
    }

    let hex = raw.strip_prefix('#').unwrap_or(raw);
    if (hex.len() != 6 && hex.len() != 8) || !hex.is_ascii() {
        return Err(format!(
            "Color hex inválido: '{raw}' (usa #rrggbb o #rrggbbaa)"
        ));
    }
    let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| "Color hex inválido".to_string())?;
    let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| "Color hex inválido".to_string())?;
    let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| "Color hex inválido".to_string())?;
    let a = if hex.len() == 8 {
        u8::from_str_radix(&hex[6..8], 16).map_err(|_| "Color hex inválido".to_string())?
    } else {
        255
    };
    let rgba = [r, g, b, a];

    for (i, entry) in project.palette.iter().enumerate().skip(1) {
        if *entry == rgba {
            return Ok(i as u8);
        }
    }
    for (i, entry) in project.palette.iter_mut().enumerate().skip(1) {
        if *entry == [0, 0, 0, 0] {
            *entry = rgba;
            return Ok(i as u8);
        }
    }
    Err("La paleta está llena (255 colores)".to_string())
}

pub fn opt_color_arg(
    project: &mut VoxelProject,
    args: &Map<String, Value>,
    key: &str,
) -> Result<Option<u8>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => resolve_color_value(project, value).map(Some),
    }
}

pub fn req_color_arg(
    project: &mut VoxelProject,
    args: &Map<String, Value>,
    key: &str,
) -> Result<u8, String> {
    let Some(value) = args.get(key).filter(|v| !v.is_null()) else {
        return Err(format!("'{key}' is required (palette index 1..=255 or '#rrggbb')"));
    };
    let idx = resolve_color_value(project, value)?;
    if idx == 0 {
        return Err(format!("'{key}' must not be 0/transparent"));
    }
    Ok(idx)
}

pub fn parse_coord(value: &Value) -> Result<VoxelCoord, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "coordinate must be [x,y,z]".to_string())?;
    if arr.len() != 3 {
        return Err("coordinate must have exactly 3 items".to_string());
    }
    let mut out = [0i32; 3];
    for (i, item) in arr.iter().enumerate() {
        let n = item
            .as_i64()
            .ok_or_else(|| "coordinate items must be integers".to_string())?;
        out[i] = i32::try_from(n).map_err(|_| format!("coordinate item {i} is out of range"))?;
    }
    Ok(out)
}

pub fn opt_array3(args: &Map<String, Value>, key: &str) -> Result<Option<[i32; 3]>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => {
            let arr = args
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("'{key}' must be an array"))?;
            if arr.len() != 3 {
                return Err(format!("'{key}' must have exactly 3 items"));
            }
            let mut out = [0i32; 3];
            for (i, item) in arr.iter().enumerate() {
                let n = item
                    .as_i64()
                    .ok_or_else(|| format!("'{key}': item {i} must be an integer"))?;
                out[i] =
                    i32::try_from(n).map_err(|_| format!("'{key}': item {i} is out of range"))?;
            }
            Ok(Some(out))
        }
    }
}

pub fn opt_f32_array3(args: &Map<String, Value>, key: &str) -> Result<Option<[f32; 3]>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => {
            let arr = args
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("'{key}' must be an array"))?;
            if arr.len() != 3 {
                return Err(format!("'{key}' must have exactly 3 items"));
            }
            let mut out = [0f32; 3];
            for (i, item) in arr.iter().enumerate() {
                let n = item
                    .as_f64()
                    .ok_or_else(|| format!("'{key}': item {i} must be a number"))?;
                let v = n as f32;
                if !v.is_finite() {
                    return Err(format!("'{key}': item {i} must be a finite f32 number"));
                }
                out[i] = v;
            }
            Ok(Some(out))
        }
    }
}

pub fn opt_mirror(args: &Map<String, Value>) -> Result<MirrorAxes, String> {
    let Some(value) = args.get("mirror") else {
        return Ok(MirrorAxes::default());
    };
    if value.is_null() {
        return Ok(MirrorAxes::default());
    }
    let obj = value
        .as_object()
        .ok_or_else(|| "'mirror' must be an object".to_string())?;
    Ok(MirrorAxes {
        x: obj.get("x").and_then(Value::as_bool).unwrap_or(false),
        y: obj.get("y").and_then(Value::as_bool).unwrap_or(false),
        z: obj.get("z").and_then(Value::as_bool).unwrap_or(false),
    })
}

pub fn parse_box(value: &Value) -> Result<([i32; 3], [i32; 3]), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "'box' must be an object".to_string())?;
    let min = obj
        .get("min")
        .ok_or_else(|| "'box.min' is required".to_string())
        .and_then(parse_coord)?;
    let max = obj
        .get("max")
        .ok_or_else(|| "'box.max' is required".to_string())
        .and_then(parse_coord)?;
    Ok((min, max))
}

pub fn opt_coordinates(args: &Map<String, Value>) -> Result<Option<Vec<VoxelCoord>>, String> {
    let Some(value) = args.get("coordinates") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let arr = value
        .as_array()
        .ok_or_else(|| "'coordinates' must be an array".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(parse_coord(item)?);
    }
    Ok(Some(out))
}

pub fn opt_box(args: &Map<String, Value>) -> Result<Option<([i32; 3], [i32; 3])>, String> {
    match args.get("box") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => parse_box(value).map(Some),
    }
}

pub fn resolve_part_index(
    project: &VoxelProject,
    part: Option<&str>,
    part_id: Option<u64>,
) -> Result<usize, String> {
    match (part, part_id) {
        (Some(name), Some(id)) => {
            let by_name = project.parts.iter().position(|p| p.name == name);
            let by_id = project.parts.iter().position(|p| p.id == id);
            match (by_name, by_id) {
                (Some(i), Some(j)) if i == j => Ok(i),
                _ => Err("'part' and 'part_id' refer to different parts".to_string()),
            }
        }
        (Some(name), None) => project
            .parts
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| format!("Part not found: {name}")),
        (None, Some(id)) => project
            .parts
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| format!("Part not found: id {id}")),
        (None, None) => project
            .parts
            .get(project.active_part_idx)
            .map(|_| project.active_part_idx)
            .ok_or_else(|| "No active part".to_string()),
    }
}

pub fn resolve_part_id(
    project: &VoxelProject,
    part: Option<&str>,
    part_id: Option<u64>,
) -> Result<u64, String> {
    let idx = resolve_part_index(project, part, part_id)?;
    Ok(project.parts[idx].id)
}

pub fn unique_project_name(project: &VoxelProject, base: &str) -> String {
    if !project.parts.iter().any(|p| p.name == base) {
        return base.to_string();
    }
    let mut n = 2u32;
    while project
        .parts
        .iter()
        .any(|p| p.name == format!("{base} ({n})"))
    {
        n += 1;
    }
    format!("{base} ({n})")
}

pub fn is_descendant(project: &VoxelProject, ancestor: u64, mut current: u64) -> bool {
    for _ in 0..=project.parts.len() {
        if current == ancestor {
            return true;
        }
        let Some(part) = project.parts.iter().find(|p| p.id == current) else {
            return false;
        };
        match part.parent_id {
            Some(parent) => current = parent,
            None => return false,
        }
    }
    false
}

pub fn voxel_bounds(part: &VoxelPart) -> Option<([i32; 3], [i32; 3])> {
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    let mut any = false;
    for p in part.voxels.keys() {
        any = true;
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    if any { Some((min, max)) } else { None }
}

pub fn part_summary(part: &VoxelPart) -> Value {
    json!({
        "id": part.id,
        "name": part.name,
        "parent_id": part.parent_id,
        "visible": part.visible,
        "locked": part.locked,
        "size": part.size,
        "offset": part.offset,
        "pivot": part.pivot,
        "rotation_deg": part.rotation_deg,
        "voxel_count": part.voxels.len(),
        "bounds": voxel_bounds(part).map(|(min, max)| json!({"min": min, "max": max})),
    })
}

pub fn project_summary(project: &VoxelProject) -> Value {
    let parts: Vec<Value> = project
        .parts
        .iter()
        .map(|part| {
            let mut summary = part_summary(part);
            if let Some(obj) = summary.as_object_mut() {
                obj.insert(
                    "size_cm".to_string(),
                    json!(part.size.map(|axis| axis as f32 * project.voxel_size_cm)),
                );
                obj.insert(
                    "offset_cm".to_string(),
                    json!(part.offset.map(|axis| axis * project.voxel_size_cm)),
                );
                obj.insert(
                    "pivot_cm".to_string(),
                    json!(part.pivot.map(|axis| axis * project.voxel_size_cm)),
                );
            }
            summary
        })
        .collect();
    let animations: Vec<Value> = project
        .animations
        .iter()
        .map(|clip| {
            json!({
                "id": clip.id,
                "name": clip.name,
                "fps": clip.fps,
                "duration": clip.duration,
                "looping": clip.looping,
                "track_count": clip.tracks.len(),
                "keyframe_count": clip.tracks.iter().map(|t| t.keyframes.len()).sum::<usize>(),
            })
        })
        .collect();
    json!({
        "name": project.name,
        "voxel_size_cm": project.voxel_size_cm,
        "active_part_idx": project.active_part_idx,
        "active_part_id": project.parts.get(project.active_part_idx).map(|p| p.id),
        "total_voxels": project.total_voxels(),
        "parts": parts,
        "animations": animations,
        "palette_size": project.palette.len(),
    })
}

pub fn coords_bounds(coords: &HashSet<VoxelCoord>) -> Option<([i32; 3], [i32; 3])> {
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    let mut any = false;
    for p in coords {
        any = true;
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    if any { Some((min, max)) } else { None }
}

pub fn size_for_coords(coords: &HashSet<VoxelCoord>, pad: i32) -> ([i32; 3], [i32; 3]) {
    let (min, max) = coords_bounds(coords).unwrap_or(([0, 0, 0], [0, 0, 0]));
    let pad64 = i64::from(pad);
    let mut size = [1i32; 3];
    let mut origin = [0i32; 3];
    for axis in 0..3 {
        let lo = i64::from(min[axis]) - pad64;
        let hi = i64::from(max[axis]) + pad64;
        let span = (hi - lo + 1).clamp(1, i64::from(i32::MAX));
        size[axis] = span as i32;
        origin[axis] = lo.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    }
    (size, origin)
}

pub fn expand_mirror(coords: &mut HashSet<VoxelCoord>, size: [i32; 3], mirror: MirrorAxes) {
    if !(mirror.x || mirror.y || mirror.z) {
        return;
    }
    let seeds: Vec<VoxelCoord> = coords.iter().copied().collect();
    for point in seeds {
        for mirrored in crate::domain::services::sculpt_ops::mirrored_coords(point, size, mirror) {
            coords.insert(mirrored);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_on_two_axes_produces_four_voxels() {
        let mut coords = HashSet::new();
        coords.insert([1, 0, 2]);
        expand_mirror(
            &mut coords,
            [8, 8, 8],
            MirrorAxes {
                x: true,
                y: false,
                z: true,
            },
        );
        assert_eq!(coords.len(), 4);
        assert!(coords.contains(&[6, 0, 5]));
    }
}
