use crate::domain::entities::animation::{AnimationClip, PartKeyframe, PartTrack};
use crate::domain::entities::voxel::{MAX_PART_SIZE, MAX_PROJECT_VOXELS, VoxelPart, VoxelProject};
use crate::shared::types::Interpolation;
use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

const VXLS_MAGIC: &[u8; 4] = b"VXLS";
const VXLS_VERSION: u16 = 2;
const MAX_VXLS_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_VXLS_PALETTE_LEN: usize = 256;
const MAX_VXLS_PARTS: usize = 4_096;
const MAX_VXLS_RUNS_PER_PART: usize = 4_000_000;
const MAX_VXLS_ANIMATIONS: usize = 4_096;
const MAX_VXLS_TRACKS_PER_ANIM: usize = 4_096;
const MAX_VXLS_KEYFRAMES_PER_TRACK: usize = 100_000;

fn write_str(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize) as u16;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&bytes[..len as usize]);
}

fn read_str(cur: &mut Cursor<&[u8]>) -> Result<String, String> {
    let len = read_u16(cur)? as usize;
    let mut bytes = vec![0u8; len];
    cur.read_exact(&mut bytes)
        .map_err(|e| format!("Error leyendo texto .vxls: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("UTF-8 inválido en .vxls: {e}"))
}

fn read_u8(cur: &mut Cursor<&[u8]>) -> Result<u8, String> {
    let mut b = [0u8; 1];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(b[0])
}

fn read_u16(cur: &mut Cursor<&[u8]>) -> Result<u16, String> {
    let mut b = [0u8; 2];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u16::from_le_bytes(b))
}

fn read_i16(cur: &mut Cursor<&[u8]>) -> Result<i16, String> {
    let mut b = [0u8; 2];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(i16::from_le_bytes(b))
}

fn read_u32(cur: &mut Cursor<&[u8]>) -> Result<u32, String> {
    let mut b = [0u8; 4];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_le_bytes(b))
}

fn read_i32(cur: &mut Cursor<&[u8]>) -> Result<i32, String> {
    let mut b = [0u8; 4];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(i32::from_le_bytes(b))
}

fn read_u64(cur: &mut Cursor<&[u8]>) -> Result<u64, String> {
    let mut b = [0u8; 8];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u64::from_le_bytes(b))
}

fn read_f32(cur: &mut Cursor<&[u8]>) -> Result<f32, String> {
    let mut b = [0u8; 4];
    cur.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(f32::from_le_bytes(b))
}

fn write_f32_3(buf: &mut Vec<u8>, v: [f32; 3]) {
    for f in v {
        buf.extend_from_slice(&f.to_le_bytes());
    }
}

fn read_f32_3(cur: &mut Cursor<&[u8]>) -> Result<[f32; 3], String> {
    Ok([read_f32(cur)?, read_f32(cur)?, read_f32(cur)?])
}

pub fn encode_vxls(project: &VoxelProject) -> Result<Vec<u8>, String> {
    let mut raw = Vec::with_capacity(4096);

    write_str(&mut raw, &project.name);
    raw.extend_from_slice(&project.next_part_id.to_le_bytes());
    raw.extend_from_slice(&(project.active_part_idx as u32).to_le_bytes());
    raw.extend_from_slice(&project.next_anim_id.to_le_bytes());
    raw.extend_from_slice(&(project.active_anim_idx as u32).to_le_bytes());
    raw.extend_from_slice(&project.voxel_size_cm.to_le_bytes());

    let pal_len = project.palette.len().min(256) as u16;
    raw.extend_from_slice(&pal_len.to_le_bytes());
    for rgba in &project.palette[..pal_len as usize] {
        raw.extend_from_slice(rgba);
    }

    raw.extend_from_slice(&(project.parts.len() as u32).to_le_bytes());
    for part in &project.parts {
        raw.extend_from_slice(&part.id.to_le_bytes());
        match part.parent_id {
            Some(pid) => {
                raw.push(1);
                raw.extend_from_slice(&pid.to_le_bytes());
            }
            None => raw.push(0),
        }
        write_str(&mut raw, &part.name);
        let flags = (part.visible as u8) | ((part.locked as u8) << 1);
        raw.push(flags);
        for s in part.size {
            raw.extend_from_slice(&s.to_le_bytes());
        }
        write_f32_3(&mut raw, part.offset);
        write_f32_3(&mut raw, part.pivot);
        write_f32_3(&mut raw, part.rotation_deg);

        // Sort voxels by (y, z, x) and RLE-encode along +X
        let mut sorted: Vec<([i32; 3], u8)> = part
            .voxels
            .iter()
            .filter(|&(_, &c)| c != 0)
            .map(|(&p, &c)| (p, c))
            .collect();
        sorted.sort_unstable_by_key(|(p, _)| (p[1], p[2], p[0]));

        let mut runs: Vec<(i16, i16, i16, u8, u8)> = Vec::new();
        for (p, c) in sorted {
            let (Ok(px), Ok(py), Ok(pz)) = (
                i16::try_from(p[0]),
                i16::try_from(p[1]),
                i16::try_from(p[2]),
            ) else {
                continue;
            };
            if let Some(last) = runs.last_mut() {
                let next_x = last.0 as i32 + last.4 as i32;
                if last.1 as i32 == p[1]
                    && last.2 as i32 == p[2]
                    && next_x == p[0]
                    && last.3 == c
                    && last.4 < u8::MAX
                {
                    last.4 += 1;
                    continue;
                }
            }
            runs.push((px, py, pz, c, 1));
        }

        raw.extend_from_slice(&(runs.len() as u32).to_le_bytes());
        for (x, y, z, c, len) in runs {
            raw.extend_from_slice(&x.to_le_bytes());
            raw.extend_from_slice(&y.to_le_bytes());
            raw.extend_from_slice(&z.to_le_bytes());
            raw.push(c);
            raw.push(len);
        }
    }

    raw.extend_from_slice(&(project.animations.len() as u32).to_le_bytes());
    for clip in &project.animations {
        raw.extend_from_slice(&clip.id.to_le_bytes());
        write_str(&mut raw, &clip.name);
        raw.extend_from_slice(&clip.fps.to_le_bytes());
        raw.extend_from_slice(&clip.duration.to_le_bytes());
        raw.push(clip.looping as u8);

        raw.extend_from_slice(&(clip.tracks.len() as u32).to_le_bytes());
        for track in &clip.tracks {
            raw.extend_from_slice(&track.part_id.to_le_bytes());
            raw.extend_from_slice(&(track.keyframes.len() as u32).to_le_bytes());
            for kf in &track.keyframes {
                raw.extend_from_slice(&kf.frame.to_le_bytes());
                write_f32_3(&mut raw, kf.offset);
                write_f32_3(&mut raw, kf.rotation_deg);
                let interp_b = match kf.interp {
                    Interpolation::Linear => 0u8,
                    Interpolation::EaseInOut => 1u8,
                    Interpolation::Step => 2u8,
                };
                raw.push(interp_b);
            }
        }
    }

    let mut out = Vec::with_capacity(6 + raw.len() / 3);
    out.extend_from_slice(VXLS_MAGIC);
    out.extend_from_slice(&VXLS_VERSION.to_le_bytes());

    let mut encoder = DeflateEncoder::new(out, Compression::best());
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Error comprimiendo .vxls: {e}"))?;
    encoder
        .finish()
        .map_err(|e| format!("Error finalizando compresión .vxls: {e}"))
}

pub fn decode_vxls(bytes: &[u8]) -> Result<VoxelProject, String> {
    if bytes.len() < 6 || &bytes[0..4] != VXLS_MAGIC {
        return Err("Cabecera .vxls inválida".to_string());
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != 1 && version != VXLS_VERSION {
        return Err(format!("Versión .vxls no soportada: {version}"));
    }

    let decoder = DeflateDecoder::new(&bytes[6..]);
    let mut raw = Vec::new();
    decoder
        .take(MAX_VXLS_DECOMPRESSED_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("Error descomprimiendo .vxls: {e}"))?;
    if raw.len() as u64 > MAX_VXLS_DECOMPRESSED_BYTES {
        return Err("Archivo .vxls demasiado grande al descomprimir".to_string());
    }

    let mut cur = Cursor::new(raw.as_slice());

    let name = read_str(&mut cur)?;
    let next_part_id = read_u64(&mut cur)?;
    let mut active_part_idx = read_u32(&mut cur)? as usize;
    let next_anim_id = read_u64(&mut cur)?;
    let mut active_anim_idx = read_u32(&mut cur)? as usize;
    let voxel_size_cm = if version >= 2 {
        read_f32(&mut cur)?
    } else {
        1.0
    };

    let pal_len = read_u16(&mut cur)? as usize;
    if pal_len > MAX_VXLS_PALETTE_LEN {
        return Err(format!("Paleta .vxls demasiado grande: {pal_len}"));
    }
    let mut palette = VoxelProject::default_palette();
    for i in 0..pal_len {
        let mut rgba = [0u8; 4];
        cur.read_exact(&mut rgba).map_err(|e| e.to_string())?;
        if i < palette.len() {
            palette[i] = rgba;
        }
    }

    let parts_len = read_u32(&mut cur)? as usize;
    if parts_len > MAX_VXLS_PARTS {
        return Err(format!("Demasiadas partes en .vxls: {parts_len}"));
    }
    let mut parts = Vec::with_capacity(parts_len);
    let mut total_decoded_voxels = 0usize;
    for _ in 0..parts_len {
        let id = read_u64(&mut cur)?;
        let parent_id = if read_u8(&mut cur)? != 0 {
            Some(read_u64(&mut cur)?)
        } else {
            None
        };
        let p_name = read_str(&mut cur)?;
        let flags = read_u8(&mut cur)?;
        let visible = (flags & 1) != 0;
        let locked = (flags & 2) != 0;
        let size = [
            read_i32(&mut cur)?,
            read_i32(&mut cur)?,
            read_i32(&mut cur)?,
        ];
        if size.iter().any(|&s| !(1..=MAX_PART_SIZE).contains(&s)) {
            return Err(format!("Tamaño de parte inválido en .vxls: {size:?}"));
        }
        let offset = read_f32_3(&mut cur)?;
        let pivot = read_f32_3(&mut cur)?;
        let rotation_deg = read_f32_3(&mut cur)?;

        let run_count = read_u32(&mut cur)? as usize;
        if run_count > MAX_VXLS_RUNS_PER_PART {
            return Err(format!("Demasiados runs de vóxeles en .vxls: {run_count}"));
        }
        let mut voxels = HashMap::new();
        for _ in 0..run_count {
            let x = read_i16(&mut cur)? as i32;
            let y = read_i16(&mut cur)? as i32;
            let z = read_i16(&mut cur)? as i32;
            let c = read_u8(&mut cur)?;
            let run_len = read_u8(&mut cur)? as i32;
            if c == 0 || run_len == 0 {
                continue;
            }
            for dx in 0..run_len {
                let px = x + dx;
                if px < 0 || px >= size[0] || y < 0 || y >= size[1] || z < 0 || z >= size[2] {
                    continue;
                }
                if voxels.insert([px, y, z], c).is_none() {
                    total_decoded_voxels += 1;
                    if total_decoded_voxels > MAX_PROJECT_VOXELS {
                        return Err(format!(
                            "El archivo .vxls supera el límite de {MAX_PROJECT_VOXELS} vóxeles"
                        ));
                    }
                }
            }
        }

        parts.push(VoxelPart {
            id,
            parent_id,
            name: p_name,
            visible,
            locked,
            size,
            offset,
            pivot,
            rotation_deg,
            voxels,
        });
    }

    let anim_len = read_u32(&mut cur)? as usize;
    if anim_len > MAX_VXLS_ANIMATIONS {
        return Err(format!("Demasiadas animaciones en .vxls: {anim_len}"));
    }
    let mut animations = Vec::with_capacity(anim_len);
    for _ in 0..anim_len {
        let id = read_u64(&mut cur)?;
        let a_name = read_str(&mut cur)?;
        let fps = read_f32(&mut cur)?;
        let duration = read_u32(&mut cur)?;
        let looping = read_u8(&mut cur)? != 0;

        let tracks_len = read_u32(&mut cur)? as usize;
        if tracks_len > MAX_VXLS_TRACKS_PER_ANIM {
            return Err(format!("Demasiadas pistas en .vxls: {tracks_len}"));
        }
        let mut tracks = Vec::with_capacity(tracks_len);
        for _ in 0..tracks_len {
            let part_id = read_u64(&mut cur)?;
            let kfs_len = read_u32(&mut cur)? as usize;
            if kfs_len > MAX_VXLS_KEYFRAMES_PER_TRACK {
                return Err(format!("Demasiados keyframes en .vxls: {kfs_len}"));
            }
            let mut keyframes = Vec::with_capacity(kfs_len);
            for _ in 0..kfs_len {
                let frame = read_u32(&mut cur)?;
                let offset = read_f32_3(&mut cur)?;
                let rotation_deg = read_f32_3(&mut cur)?;
                let interp = match read_u8(&mut cur)? {
                    0 => Interpolation::Linear,
                    2 => Interpolation::Step,
                    _ => Interpolation::EaseInOut,
                };
                keyframes.push(PartKeyframe {
                    frame,
                    offset,
                    rotation_deg,
                    interp,
                });
            }
            tracks.push(PartTrack { part_id, keyframes });
        }

        animations.push(AnimationClip {
            id,
            name: a_name,
            fps,
            duration,
            looping,
            tracks,
        });
    }

    if parts.is_empty() {
        parts.push(VoxelPart::new(1, "Modelo", [16, 16, 16]));
    }
    if active_part_idx >= parts.len() {
        active_part_idx = 0;
    }
    if animations.is_empty() {
        animations.push(AnimationClip::new(1, "Animación 1"));
    }
    if active_anim_idx >= animations.len() {
        active_anim_idx = 0;
    }

    Ok(VoxelProject {
        name,
        voxel_size_cm,
        parts,
        active_part_idx,
        palette,
        next_part_id,
        animations,
        active_anim_idx,
        next_anim_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_corrupt_vxls_with_huge_parts_len() {
        let mut raw = Vec::new();
        write_str(&mut raw, "bad");
        raw.extend_from_slice(&2u64.to_le_bytes()); // next_part_id
        raw.extend_from_slice(&0u32.to_le_bytes()); // active_part_idx
        raw.extend_from_slice(&2u64.to_le_bytes()); // next_anim_id
        raw.extend_from_slice(&0u32.to_le_bytes()); // active_anim_idx
        raw.extend_from_slice(&1.0f32.to_le_bytes()); // voxel_size_cm
        raw.extend_from_slice(&0u16.to_le_bytes()); // pal_len
        raw.extend_from_slice(&u32::MAX.to_le_bytes()); // parts_len

        let mut out = Vec::new();
        out.extend_from_slice(VXLS_MAGIC);
        out.extend_from_slice(&VXLS_VERSION.to_le_bytes());
        let mut encoder = DeflateEncoder::new(out, Compression::default());
        encoder.write_all(&raw).unwrap();
        let encoded = encoder.finish().unwrap();

        assert!(decode_vxls(&encoded).is_err());
    }
}
