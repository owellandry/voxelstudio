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
        Some(Value::Number(n)) => n
            .as_f64()
            .map(|v| Some(v as f32))
            .ok_or_else(|| format!("'{key}' must be a number")),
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

pub fn req_array3(args: &Map<String, Value>, key: &str) -> Result<[i32; 3], String> {
    args.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("'{key}' is required and must be an array"))?;
    let arr = args.get(key).and_then(Value::as_array).unwrap();
    if arr.len() != 3 {
        return Err(format!("'{key}' must have exactly 3 items"));
    }
    let mut out = [0i32; 3];
    for (i, item) in arr.iter().enumerate() {
        let n = item
            .as_i64()
            .ok_or_else(|| format!("'{key}': item {i} must be an integer"))?;
        out[i] = i32::try_from(n).map_err(|_| format!("'{key}': item {i} is out of range"))?;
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
                out[i] = n as f32;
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
    let min = [min[0] - pad, min[1] - pad, min[2] - pad];
    let max = [max[0] + pad, max[1] + pad, max[2] + pad];
    (
        [
            max[0] - min[0] + 1,
            max[1] - min[1] + 1,
            max[2] - min[2] + 1,
        ],
        min,
    )
}

pub fn expand_mirror(coords: &mut HashSet<VoxelCoord>, size: [i32; 3], mirror: MirrorAxes) {
    if !(mirror.x || mirror.y || mirror.z) {
        return;
    }
    let mut additions = Vec::new();
    if mirror.x {
        for p in coords.iter() {
            let mut q = *p;
            q[0] = size[0] - 1 - q[0];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    if mirror.y {
        for p in coords.iter() {
            let mut q = *p;
            q[1] = size[1] - 1 - q[1];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    if mirror.z {
        for p in coords.iter() {
            let mut q = *p;
            q[2] = size[2] - 1 - q[2];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    coords.extend(additions);
}
