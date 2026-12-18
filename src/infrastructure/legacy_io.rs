use crate::domain::entities::animation::AnimationClip;
use crate::domain::entities::voxel::{MAX_PART_SIZE, MAX_PROJECT_VOXELS, VoxelPart, VoxelProject};
use crate::domain::services::mesher::build_part_mesh;
use glam::{Mat3, Vec3};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn save_vxst(path: &Path, project: &VoxelProject) -> Result<(), String> {
    let json = serde_json::to_string_pretty(project)
        .map_err(|e| format!("Error serializando proyecto: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Error escribiendo archivo: {e}"))
}

pub fn load_vxst(path: &Path) -> Result<VoxelProject, String> {
    let data = fs::read_to_string(path).map_err(|e| format!("Error leyendo archivo: {e}"))?;
    let mut project: VoxelProject =
        serde_json::from_str(&data).map_err(|e| format!("Archivo .vxst inválido: {e}"))?;
    if project.palette.len() < 256 {
        let mut pal = VoxelProject::default_palette();
        for (i, c) in project.palette.iter().enumerate() {
            if i < 256 {
                pal[i] = *c;
            }
        }
        project.palette = pal;
    }
    if project.parts.is_empty() {
        project
            .parts
            .push(VoxelPart::new(1, "Modelo", [16, 16, 16]));
        project.active_part_idx = 0;
    } else if project.active_part_idx >= project.parts.len() {
        project.active_part_idx = 0;
    }
    let mut total_voxels = 0usize;
    for part in &mut project.parts {
        for axis in 0..3 {
            part.size[axis] = part.size[axis].clamp(1, MAX_PART_SIZE);
        }
        let size = part.size;
        part.voxels.retain(|pos, &mut c| {
            c != 0
                && pos[0] >= 0
                && pos[0] < size[0]
                && pos[1] >= 0
                && pos[1] < size[1]
                && pos[2] >= 0
                && pos[2] < size[2]
        });
        part.clamp_size_to_content();
        total_voxels = total_voxels.saturating_add(part.voxels.len());
        if total_voxels > MAX_PROJECT_VOXELS {
            return Err(format!(
                "El archivo .vxst supera el límite de {MAX_PROJECT_VOXELS} vóxeles"
            ));
        }
    }
    if project.animations.is_empty() {
        project
            .animations
            .push(AnimationClip::new(1, "Animación 1"));
        project.active_anim_idx = 0;
    } else if project.active_anim_idx >= project.animations.len() {
        project.active_anim_idx = 0;
    }
    Ok(project)
}

pub fn export_obj_mtl(obj_path: &Path, project: &VoxelProject) -> Result<(), String> {
    let mtl_path = obj_path.with_extension("mtl");
    let mtl_filename = mtl_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("palette.mtl");

    let mut used_colors = BTreeSet::new();
    for part in &project.parts {
        if !part.visible {
            continue;
        }
        for &c in part.voxels.values() {
            if c != 0 {
                used_colors.insert(c);
            }
        }
    }

    {
        let file = File::create(&mtl_path).map_err(|e| format!("Error creando .mtl: {e}"))?;
        let mut w = BufWriter::new(file);
        writeln!(w, "# VoxelStudio Material Palette").map_err(|e| e.to_string())?;
        for idx in &used_colors {
            let rgba = project.color_rgba(*idx);
            let r = rgba[0] as f32 / 255.0;
            let g = rgba[1] as f32 / 255.0;
            let b = rgba[2] as f32 / 255.0;
            writeln!(w, "newmtl color_{idx}").map_err(|e| e.to_string())?;
            writeln!(w, "Kd {r:.4} {g:.4} {b:.4}").map_err(|e| e.to_string())?;
            writeln!(w, "Ka 0.1000 0.1000 0.1000").map_err(|e| e.to_string())?;
            writeln!(w, "Ks 0.0500 0.0500 0.0500").map_err(|e| e.to_string())?;
            writeln!(w, "d 1.0").map_err(|e| e.to_string())?;
        }
    }

    let file = File::create(obj_path).map_err(|e| format!("Error creando .obj: {e}"))?;
    let mut w = BufWriter::new(file);
    writeln!(w, "# Exported from VoxelStudio").map_err(|e| e.to_string())?;
    writeln!(
        w,
        "# Units: meters (1 voxel = {} cm)",
        project.voxel_size_cm
    )
    .map_err(|e| e.to_string())?;
    writeln!(w, "mtllib {mtl_filename}").map_err(|e| e.to_string())?;
    // part_world_matrix_cm already converts local voxel coordinates to centimeters.
    // Convert those centimeters to meters exactly once for OBJ coordinates.
    let world_scale = 0.01;

    let mut v_offset: u32 = 1;
    let mut vn_offset: u32 = 1;

    for part in &project.parts {
        if !part.visible || part.voxels.is_empty() {
            continue;
        }
        let safe_name: String = part
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        writeln!(w, "o {safe_name}").map_err(|e| e.to_string())?;

        let mat = project.part_world_matrix_cm(part.id, None);
        let n_mat = Mat3::from_mat4(mat).inverse().transpose();
        let mesh = build_part_mesh(part, &project.palette);

        for v in &mesh.vertices {
            let wp = mat.transform_point3(Vec3::from(v.position)) * world_scale;
            let wn = (n_mat * Vec3::from(v.normal)).normalize_or_zero();
            writeln!(w, "v {:.4} {:.4} {:.4}", wp.x, wp.y, wp.z).map_err(|e| e.to_string())?;
            writeln!(w, "vn {:.4} {:.4} {:.4}", wn.x, wn.y, wn.z).map_err(|e| e.to_string())?;
        }

        let mut current_mat: Option<String> = None;
        for tri in mesh.indices.chunks_exact(3) {
            let v0 = &mesh.vertices[tri[0] as usize];
            let rgba = [
                (v0.color[0] * 255.0).round() as u8,
                (v0.color[1] * 255.0).round() as u8,
                (v0.color[2] * 255.0).round() as u8,
                (v0.color[3] * 255.0).round() as u8,
            ];
            let mat_idx = used_colors
                .iter()
                .copied()
                .find(|&idx| project.color_rgba(idx) == rgba)
                .unwrap_or(1);
            let mat_name = format!("color_{mat_idx}");
            if current_mat.as_deref() != Some(&mat_name) {
                writeln!(w, "usemtl {mat_name}").map_err(|e| e.to_string())?;
                current_mat = Some(mat_name);
            }
            let a = v_offset + tri[0];
            let b = v_offset + tri[1];
            let c = v_offset + tri[2];
            let na = vn_offset + tri[0];
            let nb = vn_offset + tri[1];
            let nc = vn_offset + tri[2];
            writeln!(w, "f {a}//{na} {b}//{nb} {c}//{nc}").map_err(|e| e.to_string())?;
        }

        let count = mesh.vertices.len() as u32;
        v_offset += count;
        vn_offset += count;
    }

    Ok(())
}

pub fn export_ply(ply_path: &Path, project: &VoxelProject) -> Result<(), String> {
    let mut all_verts: Vec<([f32; 3], [f32; 3], [u8; 3])> = Vec::new();
    let mut all_tris: Vec<[u32; 3]> = Vec::new();
    // part_world_matrix_cm already converts local voxel coordinates to centimeters.
    // Convert those centimeters to meters exactly once for PLY coordinates.
    let world_scale = 0.01;

    for part in &project.parts {
        if !part.visible || part.voxels.is_empty() {
            continue;
        }
        let mat = project.part_world_matrix_cm(part.id, None);
        let n_mat = Mat3::from_mat4(mat).inverse().transpose();
        let mesh = build_part_mesh(part, &project.palette);
        let base = all_verts.len() as u32;

        for v in &mesh.vertices {
            let wp = mat.transform_point3(Vec3::from(v.position)) * world_scale;
            let wn = (n_mat * Vec3::from(v.normal)).normalize_or_zero();
            let col = [
                (v.color[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (v.color[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (v.color[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            ];
            all_verts.push((wp.to_array(), wn.to_array(), col));
        }

        for tri in mesh.indices.chunks_exact(3) {
            all_tris.push([base + tri[0], base + tri[1], base + tri[2]]);
        }
    }

    let file = File::create(ply_path).map_err(|e| format!("Error creando .ply: {e}"))?;
    let mut w = BufWriter::new(file);
    writeln!(w, "ply").map_err(|e| e.to_string())?;
    writeln!(w, "format ascii 1.0").map_err(|e| e.to_string())?;
    writeln!(w, "comment Exported from VoxelStudio").map_err(|e| e.to_string())?;
    writeln!(
        w,
        "comment units: meters; 1 voxel = {} cm",
        project.voxel_size_cm
    )
    .map_err(|e| e.to_string())?;
    writeln!(w, "element vertex {}", all_verts.len()).map_err(|e| e.to_string())?;
    writeln!(w, "property float x").map_err(|e| e.to_string())?;
    writeln!(w, "property float y").map_err(|e| e.to_string())?;
    writeln!(w, "property float z").map_err(|e| e.to_string())?;
    writeln!(w, "property float nx").map_err(|e| e.to_string())?;
    writeln!(w, "property float ny").map_err(|e| e.to_string())?;
    writeln!(w, "property float nz").map_err(|e| e.to_string())?;
    writeln!(w, "property uchar red").map_err(|e| e.to_string())?;
    writeln!(w, "property uchar green").map_err(|e| e.to_string())?;
    writeln!(w, "property uchar blue").map_err(|e| e.to_string())?;
    writeln!(w, "element face {}", all_tris.len()).map_err(|e| e.to_string())?;
    writeln!(w, "property list uchar int vertex_indices").map_err(|e| e.to_string())?;
    writeln!(w, "end_header").map_err(|e| e.to_string())?;

    for (p, n, c) in &all_verts {
        writeln!(
            w,
            "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {} {} {}",
            p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2]
        )
        .map_err(|e| e.to_string())?;
    }
    for t in &all_tris {
        writeln!(w, "3 {} {} {}", t[0], t[1], t[2]).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn export_vox(vox_path: &Path, project: &VoxelProject) -> Result<(), String> {
    let mut world_voxels: Vec<([i32; 3], u8)> = Vec::new();
    let mut min_p = [i32::MAX; 3];
    let mut max_p = [i32::MIN; 3];

    for part in &project.parts {
        if !part.visible {
            continue;
        }
        let mat = project.part_world_matrix(part.id, None);
        for (&[x, y, z], &c) in &part.voxels {
            if c == 0 {
                continue;
            }
            let center = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
            let wp = mat.transform_point3(center);
            let ix = wp.x.floor() as i32;
            let iy = wp.y.floor() as i32;
            let iz = wp.z.floor() as i32;
            min_p[0] = min_p[0].min(ix);
            min_p[1] = min_p[1].min(iy);
            min_p[2] = min_p[2].min(iz);
            max_p[0] = max_p[0].max(ix);
            max_p[1] = max_p[1].max(iy);
            max_p[2] = max_p[2].max(iz);
            world_voxels.push(([ix, iy, iz], c));
        }
    }

    if world_voxels.is_empty() {
        return Err("No hay vóxeles visibles para exportar a .vox".to_string());
    }

    let span_x = i64::from(max_p[0]) - i64::from(min_p[0]) + 1;
    let span_y = i64::from(max_p[2]) - i64::from(min_p[2]) + 1;
    let span_z = i64::from(max_p[1]) - i64::from(min_p[1]) + 1;
    if span_x > 256 || span_y > 256 || span_z > 256 {
        return Err(format!(
            "El modelo excede el límite de 256×256×256 vóxeles de .vox ({span_x}×{span_y}×{span_z})"
        ));
    }
    let sx = span_x as u32;
    let sy = span_y as u32;
    let sz = span_z as u32;

    let mut vox_bytes: Vec<[u8; 4]> = Vec::with_capacity(world_voxels.len());
    for ([ix, iy, iz], c) in world_voxels {
        let vx = ix - min_p[0];
        let vy = iz - min_p[2];
        let vz = iy - min_p[1];
        if (0..256).contains(&vx) && (0..256).contains(&vy) && (0..256).contains(&vz) {
            vox_bytes.push([vx as u8, vy as u8, vz as u8, c]);
        }
    }

    let mut children = Vec::new();
    children.extend_from_slice(b"SIZE");
    children.extend_from_slice(&12u32.to_le_bytes());
    children.extend_from_slice(&0u32.to_le_bytes());
    children.extend_from_slice(&sx.to_le_bytes());
    children.extend_from_slice(&sy.to_le_bytes());
    children.extend_from_slice(&sz.to_le_bytes());

    let xyzi_size = 4 + (vox_bytes.len() as u32) * 4;
    children.extend_from_slice(b"XYZI");
    children.extend_from_slice(&xyzi_size.to_le_bytes());
    children.extend_from_slice(&0u32.to_le_bytes());
    children.extend_from_slice(&(vox_bytes.len() as u32).to_le_bytes());
    for vb in &vox_bytes {
        children.extend_from_slice(vb);
    }

    children.extend_from_slice(b"RGBA");
    children.extend_from_slice(&1024u32.to_le_bytes());
    children.extend_from_slice(&0u32.to_le_bytes());
    for i in 1..=255 {
        let c = project.palette.get(i).copied().unwrap_or([0, 0, 0, 255]);
        children.extend_from_slice(&c);
    }
    children.extend_from_slice(&[0, 0, 0, 0]);

    let mut out = Vec::with_capacity(20 + children.len());
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&150u32.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(children.len() as u32).to_le_bytes());
    out.extend_from_slice(&children);

    fs::write(vox_path, out).map_err(|e| format!("Error escribiendo .vox: {e}"))
}

pub fn import_vox(vox_path: &Path) -> Result<VoxelProject, String> {
    let data = fs::read(vox_path).map_err(|e| format!("Error leyendo .vox: {e}"))?;
    if data.len() < 20 || &data[0..4] != b"VOX " {
        return Err("El archivo no tiene cabecera VOX válida".to_string());
    }

    let mut palette = VoxelProject::default_palette();
    let mut parts: Vec<VoxelPart> = Vec::new();
    let mut pending_size: Option<[i32; 3]> = None;
    let mut nodes: HashMap<i32, VoxNode> = HashMap::new();
    let mut pos = 8usize;

    if pos + 12 <= data.len() && &data[pos..pos + 4] == b"MAIN" {
        pos += 12;
    }

    while pos + 12 <= data.len() {
        let id = &data[pos..pos + 4];
        let content_size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let _children_size =
            u32::from_le_bytes(data[pos + 8..pos + 12].try_into().unwrap()) as usize;
        pos += 12;
        if pos + content_size > data.len() {
            break;
        }
        let chunk = &data[pos..pos + content_size];

        if id == b"SIZE" && chunk.len() >= 12 {
            let vx = u32::from_le_bytes(chunk[0..4].try_into().unwrap()) as i32;
            let vy = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as i32;
            let vz = u32::from_le_bytes(chunk[8..12].try_into().unwrap()) as i32;
            pending_size = Some([vx.max(1), vz.max(1), vy.max(1)]);
        } else if id == b"XYZI" && chunk.len() >= 4 {
            let n = u32::from_le_bytes(chunk[0..4].try_into().unwrap()) as usize;
            let size = pending_size.take().unwrap_or([32, 32, 32]);
            let part_id = parts.len() as u64 + 1;
            let mut part = VoxelPart::new(part_id, format!("Parte {part_id}"), size);
            part.pivot = [size[0] as f32 * 0.5, 0.0, size[2] as f32 * 0.5];
            part.offset = [0.0, 0.0, 0.0];
            for i in 0..n {
                let off = 4 + i * 4;
                if off + 4 > chunk.len() {
                    break;
                }
                let vx = chunk[off] as i32;
                let vy = chunk[off + 1] as i32;
                let vz = chunk[off + 2] as i32;
                let color = chunk[off + 3];
                if color != 0 {
                    part.set([vx, vz, vy], color);
                }
            }
            parts.push(part);
        } else if id == b"RGBA" && chunk.len() >= 1024 {
            for i in 0..255 {
                let off = i * 4;
                palette[i + 1] = [
                    chunk[off],
                    chunk[off + 1],
                    chunk[off + 2],
                    chunk[off + 3].max(255),
                ];
            }
        } else if id == b"nTRN" {
            if let Some((node_id, node)) = parse_transform_node(chunk) {
                nodes.insert(node_id, node);
            }
        } else if id == b"nGRP" {
            if let Some((node_id, node)) = parse_group_node(chunk) {
                nodes.insert(node_id, node);
            }
        } else if id == b"nSHP" {
            if let Some((node_id, node)) = parse_shape_node(chunk) {
                nodes.insert(node_id, node);
            }
        }

        pos += content_size;
    }

    apply_vox_scene(&mut parts, &nodes);

    if parts.is_empty() {
        return Err("El archivo .vox no contiene modelos XYZI".to_string());
    }

    let name = vox_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Importado")
        .to_string();
    let next_part_id = parts.len() as u64 + 1;

    Ok(VoxelProject {
        name,
        voxel_size_cm: 1.0,
        parts,
        active_part_idx: 0,
        palette,
        next_part_id,
        animations: vec![AnimationClip::new(1, "Animación 1")],
        active_anim_idx: 0,
        next_anim_id: 2,
    })
}

enum VoxNode {
    Transform { child: i32, translation: [i32; 3] },
    Group { children: Vec<i32> },
    Shape { models: Vec<i32> },
}

fn parse_transform_node(chunk: &[u8]) -> Option<(i32, VoxNode)> {
    let mut pos = 0usize;
    let node_id = read_i32(chunk, &mut pos)?;
    let _attributes = read_dict(chunk, &mut pos)?;
    let child = read_i32(chunk, &mut pos)?;
    let _reserved = read_i32(chunk, &mut pos)?;
    let _layer = read_i32(chunk, &mut pos)?;
    let frames = read_i32(chunk, &mut pos)?;
    if frames < 0 {
        return None;
    }
    let mut translation = [0; 3];
    for frame in 0..frames {
        let attributes = read_dict(chunk, &mut pos)?;
        if frame == 0 {
            if let Some(value) = attributes.iter().find(|(key, _)| key == "_t").map(|(_, value)| value) {
                translation = parse_translation(value);
            }
        }
    }
    Some((
        node_id,
        VoxNode::Transform {
            child,
            translation,
        },
    ))
}

fn parse_group_node(chunk: &[u8]) -> Option<(i32, VoxNode)> {
    let mut pos = 0usize;
    let node_id = read_i32(chunk, &mut pos)?;
    let _attributes = read_dict(chunk, &mut pos)?;
    let count = read_i32(chunk, &mut pos)?;
    let remaining = chunk.len().saturating_sub(pos);
    if count < 0 || (count as usize) > remaining / 4 {
        return None;
    }
    let mut children = Vec::with_capacity(count as usize);
    for _ in 0..count {
        children.push(read_i32(chunk, &mut pos)?);
    }
    Some((node_id, VoxNode::Group { children }))
}

fn parse_shape_node(chunk: &[u8]) -> Option<(i32, VoxNode)> {
    let mut pos = 0usize;
    let node_id = read_i32(chunk, &mut pos)?;
    let _attributes = read_dict(chunk, &mut pos)?;
    let count = read_i32(chunk, &mut pos)?;
    let remaining = chunk.len().saturating_sub(pos);
    if count < 0 || (count as usize) > remaining / 8 {
        return None;
    }
    let mut models = Vec::with_capacity(count as usize);
    for _ in 0..count {
        models.push(read_i32(chunk, &mut pos)?);
        let _model_attributes = read_dict(chunk, &mut pos)?;
    }
    Some((node_id, VoxNode::Shape { models }))
}

fn read_i32(data: &[u8], pos: &mut usize) -> Option<i32> {
    let bytes: [u8; 4] = data.get(*pos..*pos + 4)?.try_into().ok()?;
    *pos += 4;
    Some(i32::from_le_bytes(bytes))
}

fn read_string(data: &[u8], pos: &mut usize) -> Option<String> {
    let len = read_i32(data, pos)?;
    if len < 0 {
        return None;
    }
    let len = len as usize;
    let bytes = data.get(*pos..*pos + len)?;
    *pos += len;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn read_dict(data: &[u8], pos: &mut usize) -> Option<Vec<(String, String)>> {
    let count = read_i32(data, pos)?;
    if !(0..=4096).contains(&count) {
        return None;
    }
    let mut pairs = Vec::with_capacity(count as usize);
    for _ in 0..count {
        pairs.push((read_string(data, pos)?, read_string(data, pos)?));
    }
    Some(pairs)
}

fn parse_translation(value: &str) -> [i32; 3] {
    let mut coords = [0; 3];
    for (axis, token) in value.split_whitespace().take(3).enumerate() {
        coords[axis] = token.parse().unwrap_or(0);
    }
    coords
}

fn apply_vox_scene(parts: &mut Vec<VoxelPart>, nodes: &HashMap<i32, VoxNode>) {
    if parts.is_empty() || !nodes.contains_key(&0) {
        return;
    }
    let mut placed = vec![false; parts.len()];
    let mut copies = Vec::new();
    let mut total_voxels: usize = parts.iter().map(|p| p.voxels.len()).sum();
    let mut instances = 0usize;
    place_vox_node(
        0,
        [0; 3],
        parts,
        nodes,
        &mut placed,
        &mut copies,
        &mut instances,
        &mut total_voxels,
        0,
    );
    parts.extend(copies);
    for (index, part) in parts.iter_mut().enumerate() {
        part.id = index as u64 + 1;
    }
}

fn place_vox_node(
    node_id: i32,
    origin: [i32; 3],
    parts: &mut [VoxelPart],
    nodes: &HashMap<i32, VoxNode>,
    placed: &mut [bool],
    copies: &mut Vec<VoxelPart>,
    instances: &mut usize,
    total_voxels: &mut usize,
    depth: u8,
) {
    if depth > 32 || *instances >= 4096 {
        return;
    }
    let step = match nodes.get(&node_id) {
        Some(VoxNode::Transform { child, translation }) => {
            Some(VoxStep::Transform(*child, *translation))
        }
        Some(VoxNode::Group { children }) => Some(VoxStep::Group(children.clone())),
        Some(VoxNode::Shape { models }) => Some(VoxStep::Shape(models.clone())),
        None => None,
    };
    let Some(step) = step else {
        return;
    };
    match step {
        VoxStep::Transform(child, translation) => {
            let next = [
                origin[0].saturating_add(translation[0]),
                origin[1].saturating_add(translation[1]),
                origin[2].saturating_add(translation[2]),
            ];
            place_vox_node(
                child,
                next,
                parts,
                nodes,
                placed,
                copies,
                instances,
                total_voxels,
                depth + 1,
            );
        }
        VoxStep::Group(children) => {
            for child in children {
                if *instances >= 4096 {
                    break;
                }
                place_vox_node(
                    child,
                    origin,
                    parts,
                    nodes,
                    placed,
                    copies,
                    instances,
                    total_voxels,
                    depth + 1,
                );
            }
        }
        VoxStep::Shape(models) => {
            for model in models {
                if *instances >= 4096 {
                    break;
                }
                let Some(index) = usize::try_from(model).ok() else {
                    continue;
                };
                if index >= parts.len() {
                    continue;
                }
                let offset = vox_translation_to_offset(origin, &parts[index]);
                if !placed[index] {
                    parts[index].offset = offset;
                    placed[index] = true;
                    *instances += 1;
                } else {
                    let extra = parts[index].voxels.len();
                    if total_voxels.saturating_add(extra) > MAX_PROJECT_VOXELS {
                        continue;
                    }
                    *total_voxels += extra;
                    *instances += 1;
                    let mut copy = parts[index].clone();
                    copy.offset = offset;
                    copies.push(copy);
                }
            }
        }
    }
}

enum VoxStep {
    Transform(i32, [i32; 3]),
    Group(Vec<i32>),
    Shape(Vec<i32>),
}

/// MagicaVoxel is Z-up. Imported voxels already swap Y/Z, so the translation does too.
/// `offset` places the model's corner, while the part pivot sits at the bottom center.
fn vox_translation_to_offset(vox_translation: [i32; 3], part: &VoxelPart) -> [f32; 3] {
    let studio = [
        vox_translation[0] as f32,
        vox_translation[2] as f32,
        vox_translation[1] as f32,
    ];
    [
        studio[0] + part.pivot[0],
        studio[1] + part.pivot[1],
        studio[2] + part.pivot[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn chunk(id: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(id);
        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(content);
        out
    }

    fn dict(pairs: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(pairs.len() as i32).to_le_bytes());
        for (key, value) in pairs {
            for text in [*key, *value] {
                out.extend_from_slice(&(text.len() as i32).to_le_bytes());
                out.extend_from_slice(text.as_bytes());
            }
        }
        out
    }

    fn i32s(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    #[test]
    fn import_places_models_from_scene_graph() {
        let size = chunk(b"SIZE", &i32s(&[1, 1, 1]));
        let mut xyzi = Vec::new();
        xyzi.extend_from_slice(&1u32.to_le_bytes());
        xyzi.extend_from_slice(&[0, 0, 0, 1]);
        let model = chunk(b"XYZI", &xyzi);
        let mut children = Vec::new();
        children.extend(size.clone());
        children.extend(model.clone());
        children.extend(size);
        children.extend(model);
        let root = {
            let mut content = i32s(&[0, 1, -1, -1, 1]);
            content.splice(4..4, dict(&[]));
            content.extend(dict(&[]));
            chunk(b"nTRN", &content)
        };
        let group = {
            let mut content = i32s(&[1]);
            content.extend(dict(&[]));
            content.extend(i32s(&[2, 2, 4]));
            chunk(b"nGRP", &content)
        };
        let left = {
            let mut content = i32s(&[2, 3, -1, -1, 1]);
            content.splice(4..4, dict(&[]));
            content.extend(dict(&[("_t", "0 0 0")]));
            chunk(b"nTRN", &content)
        };
        let left_shape = {
            let mut content = i32s(&[3]);
            content.extend(dict(&[]));
            content.extend(i32s(&[1, 0]));
            content.extend(dict(&[]));
            chunk(b"nSHP", &content)
        };
        let right = {
            let mut content = i32s(&[4, 5, -1, -1, 1]);
            content.splice(4..4, dict(&[]));
            content.extend(dict(&[("_t", "5 0 0")]));
            chunk(b"nTRN", &content)
        };
        let right_shape = {
            let mut content = i32s(&[5]);
            content.extend(dict(&[]));
            content.extend(i32s(&[1, 1]));
            content.extend(dict(&[]));
            chunk(b"nSHP", &content)
        };
        children.extend(root);
        children.extend(group);
        children.extend(left);
        children.extend(left_shape);
        children.extend(right);
        children.extend(right_shape);

        let mut file = Vec::new();
        file.extend_from_slice(b"VOX ");
        file.extend_from_slice(&150u32.to_le_bytes());
        file.extend_from_slice(b"MAIN");
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(&(children.len() as u32).to_le_bytes());
        file.extend(children);

        let path: PathBuf = std::env::temp_dir().join("voxelstudio-scene-test.vox");
        std::fs::write(&path, file).unwrap();
        let project = import_vox(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(project.parts.len(), 2);
        let dx = project.parts[1].offset[0] - project.parts[0].offset[0];
        assert!((dx - 5.0).abs() < 0.01, "dx = {dx}");
    }
}
