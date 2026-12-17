use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::{VoxelPart, VoxelProject};
use crate::domain::services::generators::{
    Axis, ShapeKind, apply_coords, generate_coords, hollow_coords, mirror_coords,
};
use crate::domain::services::sculpt_ops::{
    MAX_BOX_VOXELS, apply_box, apply_brush, apply_flood_fill,
};
use crate::routes::public::TemplateId;
use crate::shared::types::{MirrorAxes, VoxelCoord};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::path::Path;

type ToolResult = Result<(Value, String), String>;

const MAX_READ_VOXELS: usize = 100_000;

pub fn all_tools() -> Vec<Value> {
    vec![
        tool_create_project_schema(),
        tool_generate_schema(),
        tool_edit_schema(),
        tool_add_part_schema(),
        tool_set_parent_schema(),
        tool_transform_part_schema(),
        tool_duplicate_part_schema(),
        tool_remove_part_schema(),
        tool_get_project_schema(),
        tool_export_schema(),
        tool_import_schema(),
        tool_undo_schema(),
        tool_redo_schema(),
    ]
}

fn tool_create_project_schema() -> Value {
    json!({
        "name": "voxel_create_project",
        "description": "Create a new project from a template: blank voxel canvas, a 16x16x16 prop, or the humanoid character template.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "template": {
                    "type": "string",
                    "enum": ["blank", "prop", "humanoid"],
                    "description": "blank: free 32x32x32 canvas; prop: 16x16x16 starting object; humanoid: anatomical character template with 6 parts and animations."
                },
                "name": {
                    "type": "string",
                    "description": "Optional project name."
                }
            },
            "required": ["template"],
            "additionalProperties": false
        }
    })
}

fn tool_generate_schema() -> Value {
    json!({
        "name": "voxel_generate",
        "description": "Generate a primitive voxel shape in a part, creating the part when it does not exist. Supports box, sphere, ellipsoid, cylinder, cone and pyramid, with optional hollow shells and mirror symmetry.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {
                    "type": "string",
                    "description": "Part name. Created when missing."
                },
                "shape": {
                    "type": "string",
                    "enum": ShapeKind::all().map(|s| s.to_string()).to_vec(),
                    "description": "Primitive to generate."
                },
                "size": {
                    "type": "array",
                    "items": {"type": "integer", "minimum": 1},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Extents in voxels. box: [width,height,depth]. sphere/ellipsoid: diameters. cylinder/cone: extents along the selected axis plus two diameters. pyramid: [base_width,height,base_depth] for axis y."
                },
                "center": {
                    "type": "array",
                    "items": {"type": "integer"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Center voxel. Defaults to the part center, or the middle of part_size/new 32 cube."
                },
                "color": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 255,
                    "description": "Palette index (1-255). 0 is empty and is not allowed here."
                },
                "axis": {
                    "type": "string",
                    "enum": ["x", "y", "z"],
                    "description": "Axis for cylinder, cone and pyramid. Default y."
                },
                "hollow": {
                    "type": "boolean",
                    "description": "Keep only the shell and remove interior voxels. Default false."
                },
                "part_size": {
                    "type": "array",
                    "items": {"type": "integer", "minimum": 1},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Optional size for a newly created part. If omitted, the shape bounds plus 2 voxels of padding are used."
                },
                "mirror": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "boolean"},
                        "y": {"type": "boolean"},
                        "z": {"type": "boolean"}
                    },
                    "additionalProperties": false,
                    "description": "Mirror the generated shape around its center on the given axes."
                }
            },
            "required": ["part", "shape", "size", "color"],
            "additionalProperties": false
        }
    })
}

fn tool_edit_schema() -> Value {
    json!({
        "name": "voxel_edit",
        "description": "Edit voxels in a part with set/clear/paint, flood fill, a 3D box, or a spherical brush. Coordinates are local part voxels, with the positive Y axis pointing up.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["set", "clear", "paint", "fill", "box", "brush"],
                    "description": "set: add/overwrite voxels; clear: remove voxels; paint: recolor existing voxels; fill: flood fill a connected region; box: fill/clear a 3D box (color 0 clears); brush: spherical brush (use mode add/paint/erase)."
                },
                "part": {"type": "string", "description": "Part name. Defaults to the active part."},
                "part_id": {"type": "integer", "description": "Part id. Overrides part when both identify the same part."},
                "coordinates": {
                    "type": "array",
                    "items": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "description": "Explicit local voxel coordinates. Used by set/clear/paint/fill."
                },
                "box": {
                    "type": "object",
                    "properties": {
                        "min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                        "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}
                    },
                    "required": ["min", "max"],
                    "additionalProperties": false,
                    "description": "Inclusive local voxel box for set/clear/box."
                },
                "center": {
                    "type": "array",
                    "items": {"type": "integer"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Center voxel for fill/brush."
                },
                "radius": {"type": "integer", "minimum": 1, "description": "Brush radius in voxels. Default 1."},
                "color": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 255,
                    "description": "Palette index. 0 clears/erases. Defaults to 1 for set/box/brush add and to 0 for clear."
                },
                "mode": {
                    "type": "string",
                    "enum": ["add", "paint", "erase"],
                    "description": "Brush mode. Default add."
                },
                "mirror": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "boolean"},
                        "y": {"type": "boolean"},
                        "z": {"type": "boolean"}
                    },
                    "additionalProperties": false,
                    "description": "Mirror edits around the part bounds on the given axes."
                }
            },
            "required": ["operation"],
            "additionalProperties": false
        }
    })
}

fn tool_add_part_schema() -> Value {
    json!({
        "name": "voxel_add_part",
        "description": "Add a new part to the current project.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "Part name. Suffixed automatically when it already exists."},
                "size": {"type": "array", "items": {"type": "integer", "minimum": 1}, "minItems": 3, "maxItems": 3, "description": "Voxel size. Default [32,32,32]."},
                "offset": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Local offset in world units. Default [0,0,0]."},
                "parent_id": {"type": "integer", "description": "Optional parent part id."}
            },
            "required": ["name"],
            "additionalProperties": false
        }
    })
}

fn tool_set_parent_schema() -> Value {
    json!({
        "name": "voxel_set_parent",
        "description": "Reparent a part, or make it a root part by setting parent_id to null.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Child part name."},
                "part_id": {"type": "integer", "description": "Child part id."},
                "parent_id": {"type": "integer", "description": "Parent part id, or omit/null for a root part."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

fn tool_transform_part_schema() -> Value {
    json!({
        "name": "voxel_transform_part",
        "description": "Set a part's local offset, rotation (degrees, XYZ), or pivot.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."},
                "offset": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                "rotation_deg": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Euler angles in degrees."},
                "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

fn tool_duplicate_part_schema() -> Value {
    json!({
        "name": "voxel_duplicate_part",
        "description": "Duplicate a part. The copy is offset 2 units on X and becomes active.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

fn tool_remove_part_schema() -> Value {
    json!({
        "name": "voxel_remove_part",
        "description": "Remove a part. Children are reparented to the root and animation tracks for the part are removed. At least one part must remain.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

fn tool_get_project_schema() -> Value {
    json!({
        "name": "voxel_get_project",
        "description": "Return project summary and optionally one part's voxels.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Optional part name to include in the response."},
                "part_id": {"type": "integer", "description": "Optional part id to include in the response."},
                "include_voxels": {"type": "boolean", "description": "Include voxel coordinates/colors for the selected part. Requires part or part_id."},
                "max_voxels": {"type": "integer", "minimum": 1, "maximum": 100000, "description": "Maximum voxels to return. Default 5000."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

fn tool_export_schema() -> Value {
    json!({
        "name": "voxel_export",
        "description": "Export the project to .vxst, .vxls, .vox, .obj (plus .mtl) or .ply.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Destination path. Format is inferred from the extension."}
            },
            "required": ["path"],
            "additionalProperties": false
        }
    })
}

fn tool_import_schema() -> Value {
    json!({
        "name": "voxel_import",
        "description": "Import a .vxst, .vxls or .vox file and replace the current project.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Source file path."}
            },
            "required": ["path"],
            "additionalProperties": false
        }
    })
}

fn tool_undo_schema() -> Value {
    json!({
        "name": "voxel_undo",
        "description": "Undo the last project modification.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
    })
}

fn tool_redo_schema() -> Value {
    json!({
        "name": "voxel_redo",
        "description": "Redo the last undone project modification.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
    })
}

pub fn call_tool(service: &mut StudioService, name: &str, args: &Map<String, Value>) -> ToolResult {
    match name {
        "voxel_create_project" => tool_create_project(service, args),
        "voxel_generate" => tool_generate(service, args),
        "voxel_edit" => tool_edit(service, args),
        "voxel_add_part" => tool_add_part(service, args),
        "voxel_set_parent" => tool_set_parent(service, args),
        "voxel_transform_part" => tool_transform_part(service, args),
        "voxel_duplicate_part" => tool_duplicate_part(service, args),
        "voxel_remove_part" => tool_remove_part(service, args),
        "voxel_get_project" => tool_get_project(service, args),
        "voxel_export" => tool_export(service, args),
        "voxel_import" => tool_import(service, args),
        "voxel_undo" => tool_undo(service, args),
        "voxel_redo" => tool_redo(service, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn ok(value: Value) -> ToolResult {
    let text = value
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("OK")
        .to_string();
    Ok((value, text))
}

fn req_string<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("'{key}' is required and must be a string"))
}

fn opt_string(args: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("'{key}' must be a string")),
    }
}

fn opt_i64(args: &Map<String, Value>, key: &str) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be an integer")),
        Some(_) => Err(format!("'{key}' must be an integer")),
    }
}

fn opt_u64(args: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be a non-negative integer")),
        Some(_) => Err(format!("'{key}' must be a non-negative integer")),
    }
}

fn opt_u8(args: &Map<String, Value>, key: &str) -> Result<Option<u8>, String> {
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

fn opt_bool(args: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("'{key}' must be a boolean")),
    }
}

fn parse_coord(value: &Value) -> Result<VoxelCoord, String> {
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

fn req_array3(args: &Map<String, Value>, key: &str) -> Result<[i32; 3], String> {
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

fn opt_array3(args: &Map<String, Value>, key: &str) -> Result<Option<[i32; 3]>, String> {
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

fn opt_f32_array3(args: &Map<String, Value>, key: &str) -> Result<Option<[f32; 3]>, String> {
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

fn opt_mirror(args: &Map<String, Value>) -> Result<MirrorAxes, String> {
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

fn parse_box(value: &Value) -> Result<([i32; 3], [i32; 3]), String> {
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

fn opt_coordinates(args: &Map<String, Value>) -> Result<Option<Vec<VoxelCoord>>, String> {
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

fn opt_box(args: &Map<String, Value>) -> Result<Option<([i32; 3], [i32; 3])>, String> {
    match args.get("box") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => parse_box(value).map(Some),
    }
}

fn resolve_part_index(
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

fn resolve_part_id(
    project: &VoxelProject,
    part: Option<&str>,
    part_id: Option<u64>,
) -> Result<u64, String> {
    let idx = resolve_part_index(project, part, part_id)?;
    Ok(project.parts[idx].id)
}

fn unique_project_name(project: &VoxelProject, base: &str) -> String {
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

fn is_descendant(project: &VoxelProject, ancestor: u64, mut current: u64) -> bool {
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

fn voxel_bounds(part: &VoxelPart) -> Option<([i32; 3], [i32; 3])> {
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

fn part_summary(part: &VoxelPart) -> Value {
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

fn project_summary(project: &VoxelProject) -> Value {
    let parts: Vec<Value> = project.parts.iter().map(part_summary).collect();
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
        "active_part_idx": project.active_part_idx,
        "active_part_id": project.parts.get(project.active_part_idx).map(|p| p.id),
        "total_voxels": project.total_voxels(),
        "parts": parts,
        "animations": animations,
        "palette_size": project.palette.len(),
    })
}

fn coords_bounds(coords: &HashSet<VoxelCoord>) -> Option<([i32; 3], [i32; 3])> {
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

fn size_for_coords(coords: &HashSet<VoxelCoord>, pad: i32) -> ([i32; 3], [i32; 3]) {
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

fn expand_mirror(coords: &mut HashSet<VoxelCoord>, size: [i32; 3], mirror: MirrorAxes) {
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

fn coords_from_args(
    coordinates: Option<&[VoxelCoord]>,
    box_arg: Option<([i32; 3], [i32; 3])>,
) -> Result<HashSet<VoxelCoord>, String> {
    let mut set = HashSet::new();
    if let Some(list) = coordinates {
        set.extend(list.iter().copied());
    }
    if let Some((min, max)) = box_arg {
        let (lo0, hi0) = (min[0].min(max[0]), max[0].max(min[0]));
        let (lo1, hi1) = (min[1].min(max[1]), max[1].max(min[1]));
        let (lo2, hi2) = (min[2].min(max[2]), max[2].max(min[2]));
        let volume = i64::from(hi0 - lo0 + 1) * i64::from(hi1 - lo1 + 1) * i64::from(hi2 - lo2 + 1);
        if volume > MAX_BOX_VOXELS {
            return Err(format!(
                "Box too large: {volume} voxels (max {MAX_BOX_VOXELS})"
            ));
        }
        for x in lo0..=hi0 {
            for y in lo1..=hi1 {
                for z in lo2..=hi2 {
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

fn tool_create_project(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let template = req_string(args, "template")?;
    let result = match template.to_ascii_lowercase().as_str() {
        "blank" | "empty" => service.load_template(TemplateId::BlankScene),
        "prop" | "object" => service.load_template(TemplateId::SmallProp),
        "humanoid" | "character" | "template" => service.load_template(TemplateId::HumanoidVxls),
        other => Err(format!("Unknown template: {other}")),
    };
    if let Err(err) = result {
        return Err(err);
    }
    if let Some(name) = opt_string(args, "name")? {
        if !name.trim().is_empty() {
            service.project.name = name.trim().to_string();
        }
    }
    let summary = project_summary(&service.project);
    ok(json!({
        "summary": format!("Project created: {}", summary["name"]),
        "project": summary,
    }))
}

fn build_coords(
    shape: ShapeKind,
    size: [i32; 3],
    center: [i32; 3],
    axis: Axis,
    hollow: bool,
    mirror: MirrorAxes,
) -> HashSet<VoxelCoord> {
    let mut coords = generate_coords(shape, size, center, axis);
    if hollow {
        hollow_coords(&mut coords);
    }
    if mirror.x || mirror.y || mirror.z {
        mirror_coords(&mut coords, center, mirror);
    }
    coords
}

fn tool_generate(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = req_string(args, "part")?.to_string();
    let shape = ShapeKind::parse(req_string(args, "shape")?)
        .ok_or_else(|| format!("Unknown shape. Use one of: {}", ShapeKind::all().join(", ")))?;
    let size = req_array3(args, "size")?;
    if size.iter().any(|v| *v <= 0) {
        return Err("'size' values must be positive".to_string());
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

    let shifted: HashSet<VoxelCoord> = if shift != [0; 3] {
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
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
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

fn tool_edit(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let operation = req_string(args, "operation")?.to_ascii_lowercase();
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let mirror = opt_mirror(args)?;
    let coordinates = opt_coordinates(args)?;
    let box_arg = opt_box(args)?;
    let color = opt_u8(args, "color")?;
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
            EditPlan::Box { min, max, color }
        }
        "brush" => {
            let center = center.ok_or_else(|| "'brush' requires 'center'".to_string())?;
            if radius < 1 {
                return Err("'radius' must be >= 1".to_string());
            }
            let radius = i32::try_from(radius).map_err(|_| "'radius' is too large".to_string())?;
            let (color, only_existing) = match mode.as_str() {
                "erase" => (0u8, false),
                "paint" => {
                    let color = color.unwrap_or(1);
                    if color == 0 {
                        return Err("'paint' brush requires a color between 1 and 255".to_string());
                    }
                    (color, true)
                }
                _ => {
                    let color = color.unwrap_or(1);
                    if color == 0 {
                        return Err("'add' brush requires a color between 1 and 255".to_string());
                    }
                    (color, false)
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

    service.push_undo();
    let part = service
        .project
        .parts
        .get_mut(idx)
        .ok_or_else(|| "Part disappeared".to_string())?;

    let (summary, changed) = match plan {
        EditPlan::Voxels {
            mut coords,
            color,
            mode,
        } => {
            expand_mirror(&mut coords, part.size, mirror);
            match mode {
                EditMode::Set => {
                    let changed = apply_coords(part, &coords, color);
                    (
                        format!("Set {} voxels in '{}'", coords.len(), part.name),
                        changed,
                    )
                }
                EditMode::Paint => {
                    let mut changed = false;
                    for &p in &coords {
                        if part.in_bounds(p) && part.get(p) != 0 && part.set(p, color) {
                            changed = true;
                        }
                    }
                    (
                        format!("Painted {} voxels in '{}'", changed as usize, part.name),
                        changed,
                    )
                }
                EditMode::Clear => {
                    let mut changed = false;
                    for &p in &coords {
                        if part.in_bounds(p) && part.set(p, 0) {
                            changed = true;
                        }
                    }
                    (
                        format!("Cleared {} voxels in '{}'", changed as usize, part.name),
                        changed,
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
        service.undo_stack.pop();
        return Err("Operation did not change any voxels".to_string());
    }
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": summary,
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

fn tool_add_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let base = req_string(args, "name")?.to_string();
    if base.trim().is_empty() {
        return Err("'name' cannot be empty".to_string());
    }
    let size = opt_array3(args, "size")?.unwrap_or([32, 32, 32]);
    if size.iter().any(|v| *v <= 0 || *v > i16::MAX as i32 + 1) {
        return Err(format!(
            "'size' must be between 1 and {}",
            i16::MAX as i32 + 1
        ));
    }
    let offset = opt_f32_array3(args, "offset")?.unwrap_or([0.0; 3]);
    let parent_id = opt_u64(args, "parent_id")?;
    if let Some(parent_id) = parent_id {
        if !service.project.parts.iter().any(|p| p.id == parent_id) {
            return Err(format!("Parent part not found: id {parent_id}"));
        }
    }

    service.push_undo();
    let name = unique_project_name(&service.project, base.trim());
    let id = service.project.next_part_id;
    service.project.next_part_id += 1;
    let mut part = VoxelPart::new(id, name, size);
    part.offset = offset;
    if let Some(parent_id) = parent_id {
        part.parent_id = Some(parent_id);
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

fn tool_set_parent(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let parent_id = opt_u64(args, "parent_id")?;
    let child = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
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
    service.push_undo();
    if !service.project.set_part_parent(child, parent_id) {
        return Err("Could not reparent part (cycle or missing parent)".to_string());
    }
    let child_part = service.project.part_by_id(child).cloned();
    ok(json!({
        "summary": format!("Set parent of part {child} to {}", parent_id.map(|p| p.to_string()).unwrap_or_else(|| "root".to_string())),
        "part": part_summary(child_part.as_ref().expect("child exists")),
        "project": project_summary(&service.project),
    }))
}

fn tool_transform_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let offset = opt_f32_array3(args, "offset")?;
    let rotation = opt_f32_array3(args, "rotation_deg")?;
    let pivot = opt_f32_array3(args, "pivot")?;
    if offset.is_none() && rotation.is_none() && pivot.is_none() {
        return Err("Provide at least one of offset, rotation_deg or pivot".to_string());
    }
    let idx = resolve_part_index(&service.project, part_name.as_deref(), part_id)?;
    service.push_undo();
    let part = service
        .project
        .parts
        .get_mut(idx)
        .ok_or_else(|| "Part not found".to_string())?;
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

fn tool_duplicate_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let id = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
    service.push_undo();
    let idx = service
        .project
        .duplicate_part(id)
        .ok_or_else(|| format!("Part not found: id {id}"))?;
    let part = service.project.parts[idx].clone();
    ok(json!({
        "summary": format!("Duplicated part as '{}'", part.name),
        "part": part_summary(&part),
        "project": project_summary(&service.project),
    }))
}

fn tool_remove_part(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let id = resolve_part_id(&service.project, part_name.as_deref(), part_id)?;
    if service.project.parts.len() <= 1 {
        return Err("A project must keep at least one part".to_string());
    }
    service.push_undo();
    if !service.project.remove_part(id) {
        return Err(format!("Part not found: id {id}"));
    }
    ok(json!({
        "summary": format!("Removed part {id}"),
        "project": project_summary(&service.project),
    }))
}

fn tool_get_project(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let part_name = opt_string(args, "part")?;
    let part_id = opt_u64(args, "part_id")?;
    let include_voxels = opt_bool(args, "include_voxels")?;
    let max_voxels = opt_i64(args, "max_voxels")?
        .unwrap_or(5000)
        .clamp(1, MAX_READ_VOXELS as i64) as usize;

    let mut result = json!({
        "summary": "Project loaded",
        "project": project_summary(&service.project),
    });

    let filter = match (part_name, part_id) {
        (Some(name), Some(id)) => {
            let by_name = service.project.parts.iter().position(|p| p.name == name);
            let by_id = service.project.parts.iter().position(|p| p.id == id);
            match (by_name, by_id) {
                (Some(i), Some(j)) if i == j => Some(i),
                _ => return Err("'part' and 'part_id' refer to different parts".to_string()),
            }
        }
        (Some(name), None) => Some(
            service
                .project
                .parts
                .iter()
                .position(|p| p.name == name)
                .ok_or_else(|| format!("Part not found: {name}"))?,
        ),
        (None, Some(id)) => Some(
            service
                .project
                .parts
                .iter()
                .position(|p| p.id == id)
                .ok_or_else(|| format!("Part not found: id {id}"))?,
        ),
        (None, None) => {
            if include_voxels {
                return Err("Specify 'part' or 'part_id' when include_voxels is true".to_string());
            }
            None
        }
    };

    if let Some(idx) = filter {
        let part = service.project.parts[idx].clone();
        let mut value = part_summary(&part);
        if include_voxels {
            let mut voxels: Vec<Value> = part
                .voxels
                .iter()
                .map(|(&pos, &color)| json!({"position": pos, "color": color}))
                .collect();
            voxels.sort_by(|a, b| {
                let ax = &a["position"];
                let bx = &b["position"];
                let ay = ax[1].as_i64().unwrap_or(0);
                let by = bx[1].as_i64().unwrap_or(0);
                let az = ax[2].as_i64().unwrap_or(0);
                let bz = bx[2].as_i64().unwrap_or(0);
                let ax0 = ax[0].as_i64().unwrap_or(0);
                let bx0 = bx[0].as_i64().unwrap_or(0);
                (ay, az, ax0).cmp(&(by, bz, bx0))
            });
            let total = voxels.len();
            let truncated = total > max_voxels;
            if truncated {
                voxels.truncate(max_voxels);
            }
            let obj = value
                .as_object_mut()
                .ok_or_else(|| "Internal part summary".to_string())?;
            obj.insert("voxels".to_string(), Value::Array(voxels));
            obj.insert("truncated".to_string(), Value::Bool(truncated));
            obj.insert("voxel_count".to_string(), Value::Number(total.into()));
        }
        result
            .as_object_mut()
            .ok_or_else(|| "Internal project result".to_string())?
            .insert("part".to_string(), value);
    }

    ok(result)
}

fn tool_export(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let path = req_string(args, "path")?.to_string();
    let path = Path::new(&path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let result = match ext.as_str() {
        "vxst" | "vxls" => service.save_project(path),
        "vox" => service.export_vox(path),
        "obj" => service.export_obj_mtl(path),
        "ply" => service.export_ply(path),
        _ => return Err(format!("Unsupported export format: .{ext}")),
    };
    if let Err(err) = result {
        return Err(err);
    }
    let sidecar = if ext == "obj" {
        Some(path.with_extension("mtl").to_string_lossy().into_owned())
    } else {
        None
    };
    let label = if ext == "obj" {
        "OBJ+MTL".to_string()
    } else {
        ext.to_uppercase()
    };
    ok(json!({
        "summary": format!("Exported {label} to {}", path.display()),
        "path": path.display().to_string(),
        "format": ext,
        "sidecar": sidecar,
        "project": project_summary(&service.project),
    }))
}

fn tool_import(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let path = req_string(args, "path")?;
    service
        .open_project(Path::new(path))
        .map_err(|err| format!("Import failed: {err}"))?;
    ok(json!({
        "summary": format!("Imported {}", path),
        "project": project_summary(&service.project),
    }))
}

fn tool_undo(service: &mut StudioService, _args: &Map<String, Value>) -> ToolResult {
    let done = service.undo();
    ok(json!({
        "summary": if done { "Undo applied" } else { "Nothing to undo" },
        "undone": done,
        "project": project_summary(&service.project),
    }))
}

fn tool_redo(service: &mut StudioService, _args: &Map<String, Value>) -> ToolResult {
    let done = service.redo();
    ok(json!({
        "summary": if done { "Redo applied" } else { "Nothing to redo" },
        "redone": done,
        "project": project_summary(&service.project),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repository_fs::FsProjectRepository;
    use crate::routes::public::PublicRoutes;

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
    fn coords_from_args_expands_box() {
        let set = coords_from_args(None, Some(([0, 0, 0], [1, 1, 1]))).unwrap();
        assert_eq!(set.len(), 8);
        assert!(set.contains(&[1, 1, 1]));
        assert!(set.contains(&[0, 1, 1]));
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
