use super::helpers::{
    MAX_READ_VOXELS, ToolResult, ok, opt_bool, opt_i64, opt_string, opt_u64, part_summary,
    project_summary, resolve_color_value,
};
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::VOXEL_SIZES_CM;
use crate::routes::public::TemplateId;
use serde_json::{Map, Value, json};
use std::path::Path;

pub fn tool_create_project(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let template = super::helpers::req_string(args, "template")?;
    let voxel_size_cm = super::helpers::opt_f32(args, "voxel_size_cm")?.unwrap_or(0.25);
    if !VOXEL_SIZES_CM.contains(&voxel_size_cm) {
        return Err("'voxel_size_cm' must be 0.25, 0.5 or 1.0".to_string());
    }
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
    service.project.can_set_voxel_size_cm(voxel_size_cm)?;
    service.project.set_voxel_size_cm(voxel_size_cm)?;
    let summary = project_summary(&service.project);
    ok(json!({
        "summary": format!("Project created: {}", summary["name"]),
        "project": summary,
    }))
}

pub fn tool_get_palette(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let mut registered = Vec::new();
    if let Some(list) = args.get("register_colors").and_then(Value::as_array) {
        for item in list {
            let idx = resolve_color_value(&mut service.project, item)?;
            if idx != 0 {
                let rgba = service.project.color_rgba(idx);
                registered.push(json!({
                    "input": item,
                    "index": idx,
                    "hex": format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]),
                    "rgba": rgba,
                }));
            }
        }
    }

    let mut colors = Vec::new();
    let mut free_slots = 0usize;
    for idx in 1u8..=255 {
        let rgba = service.project.palette[idx as usize];
        if rgba == [0, 0, 0, 0] {
            free_slots += 1;
            continue;
        }
        colors.push(json!({
            "index": idx,
            "hex": format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]),
            "rgba": rgba,
            "group": palette_group_label(idx),
        }));
    }

    ok(json!({
        "summary": format!("{} palette colors available ({} free slots for #rrggbb hex colors)", colors.len(), free_slots),
        "color_count": colors.len(),
        "free_slots": free_slots,
        "registered": registered,
        "colors": colors,
    }))
}

fn palette_group_label(idx: u8) -> &'static str {
    match idx {
        1..=8 => "grayscale_base",
        9..=16 => "skin_wood_leather",
        17..=24 => "red_rust_terracotta",
        25..=32 => "olive_moss_foliage",
        33..=40 => "blue_slate_denim",
        41..=48 => "ochre_amber_sand",
        49..=56 => "neutral_steel_cloth",
        57..=64 => "purple_neon_accent",
        _ => "custom",
    }
}

pub fn tool_set_voxel_size(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let size_cm = super::helpers::opt_f32(args, "voxel_size_cm")?
        .ok_or_else(|| "'voxel_size_cm' is required".to_string())?;
    if !VOXEL_SIZES_CM.contains(&size_cm) {
        return Err("'voxel_size_cm' must be 0.25, 0.5 or 1.0".to_string());
    }
    if service.project.voxel_size_cm != size_cm {
        service.project.can_set_voxel_size_cm(size_cm)?;
        service.push_undo();
        if let Err(error) = service.project.set_voxel_size_cm(size_cm) {
            service.rollback_undo();
            return Err(error);
        }
    }
    ok(json!({
        "summary": format!("Voxel size set to {size_cm} cm"),
        "voxel_size_cm": size_cm,
        "project": project_summary(&service.project),
    }))
}

pub fn tool_get_project(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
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

pub fn tool_export(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let path = super::helpers::req_string(args, "path")?.to_string();
    let path = Path::new(&path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "vox" | "obj" | "ply")
        && !service
            .project
            .parts
            .iter()
            .any(|part| part.visible && !part.voxels.is_empty())
    {
        return Err(format!(
            "Cannot export .{ext}: the project has no visible voxels. Generate the model, confirm total_voxels is greater than 0 with voxel_get_project, then export again."
        ));
    }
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

pub fn tool_import(service: &mut StudioService, args: &Map<String, Value>) -> ToolResult {
    let path = super::helpers::req_string(args, "path")?;
    service
        .open_project(Path::new(path))
        .map_err(|err| format!("Import failed: {err}"))?;
    ok(json!({
        "summary": format!("Imported {}", path),
        "project": project_summary(&service.project),
    }))
}
