use crate::domain::entities::voxel::VoxelPart;
use crate::shared::types::VoxelCoord;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct VoxelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub local_pos: [f32; 3],
    pub ao: f32,
}

pub struct PartMesh {
    pub vertices: Vec<VoxelVertex>,
    pub indices: Vec<u32>,
}

struct FaceDef {
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    ao_axes: [([i32; 3], [i32; 3]); 4],
}

const FACES: [FaceDef; 6] = [
    FaceDef {
        normal: [1, 0, 0],
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        ao_axes: [
            ([0, -1, 0], [0, 0, 1]),
            ([0, -1, 0], [0, 0, -1]),
            ([0, 1, 0], [0, 0, -1]),
            ([0, 1, 0], [0, 0, 1]),
        ],
    },
    FaceDef {
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        ao_axes: [
            ([0, -1, 0], [0, 0, -1]),
            ([0, -1, 0], [0, 0, 1]),
            ([0, 1, 0], [0, 0, 1]),
            ([0, 1, 0], [0, 0, -1]),
        ],
    },
    FaceDef {
        normal: [0, 1, 0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        ao_axes: [
            ([-1, 0, 0], [0, 0, 1]),
            ([1, 0, 0], [0, 0, 1]),
            ([1, 0, 0], [0, 0, -1]),
            ([-1, 0, 0], [0, 0, -1]),
        ],
    },
    FaceDef {
        normal: [0, -1, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        ao_axes: [
            ([-1, 0, 0], [0, 0, -1]),
            ([1, 0, 0], [0, 0, -1]),
            ([1, 0, 0], [0, 0, 1]),
            ([-1, 0, 0], [0, 0, 1]),
        ],
    },
    FaceDef {
        normal: [0, 0, 1],
        corners: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        ao_axes: [
            ([-1, 0, 0], [0, -1, 0]),
            ([1, 0, 0], [0, -1, 0]),
            ([1, 0, 0], [0, 1, 0]),
            ([-1, 0, 0], [0, 1, 0]),
        ],
    },
    FaceDef {
        normal: [0, 0, -1],
        corners: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        ao_axes: [
            ([1, 0, 0], [0, -1, 0]),
            ([-1, 0, 0], [0, -1, 0]),
            ([-1, 0, 0], [0, 1, 0]),
            ([1, 0, 0], [0, 1, 0]),
        ],
    },
];

#[inline]
fn vertex_ao(part: &VoxelPart, base: VoxelCoord, u: [i32; 3], v: [i32; 3]) -> f32 {
    let s1 = part.get([base[0] + u[0], base[1] + u[1], base[2] + u[2]]) != 0;
    let s2 = part.get([base[0] + v[0], base[1] + v[1], base[2] + v[2]]) != 0;
    let c = part.get([
        base[0] + u[0] + v[0],
        base[1] + u[1] + v[1],
        base[2] + u[2] + v[2],
    ]) != 0;
    let occ = if s1 && s2 {
        3
    } else {
        (s1 as u8) + (s2 as u8) + (c as u8)
    };
    match occ {
        0 => 1.0,
        1 => 0.85,
        2 => 0.70,
        _ => 0.54,
    }
}

pub fn build_part_mesh(part: &VoxelPart, palette: &[[u8; 4]]) -> PartMesh {
    let mut vertices = Vec::with_capacity((part.voxels.len().saturating_mul(8)).min(1_000_000));
    let mut indices = Vec::with_capacity((part.voxels.len().saturating_mul(12)).min(1_500_000));

    'voxels: for (&[x, y, z], &color_idx) in &part.voxels {
        if color_idx == 0 {
            continue;
        }
        let rgba = palette
            .get(color_idx as usize)
            .copied()
            .unwrap_or([255, 0, 255, 255]);
        let color = [
            rgba[0] as f32 / 255.0,
            rgba[1] as f32 / 255.0,
            rgba[2] as f32 / 255.0,
            rgba[3] as f32 / 255.0,
        ];

        for face in &FACES {
            let n = face.normal;
            let neighbor = [x + n[0], y + n[1], z + n[2]];
            if part.get(neighbor) != 0 {
                continue;
            }
            if vertices.len() + 4 > u32::MAX as usize || indices.len() + 6 > i32::MAX as usize {
                break 'voxels;
            }

            let normal_f = [n[0] as f32, n[1] as f32, n[2] as f32];
            let base_idx = vertices.len() as u32;
            let mut aos = [1.0f32; 4];

            for i in 0..4 {
                let c = face.corners[i];
                let lp = [x as f32 + c[0], y as f32 + c[1], z as f32 + c[2]];
                let (u, v) = face.ao_axes[i];
                let ao = vertex_ao(part, neighbor, u, v);
                aos[i] = ao;
                vertices.push(VoxelVertex {
                    position: lp,
                    normal: normal_f,
                    color,
                    local_pos: lp,
                    ao,
                });
            }

            if aos[0] + aos[2] > aos[1] + aos[3] {
                indices.extend_from_slice(&[
                    base_idx,
                    base_idx + 1,
                    base_idx + 2,
                    base_idx,
                    base_idx + 2,
                    base_idx + 3,
                ]);
            } else {
                indices.extend_from_slice(&[
                    base_idx + 1,
                    base_idx + 2,
                    base_idx + 3,
                    base_idx + 1,
                    base_idx + 3,
                    base_idx,
                ]);
            }
        }
    }

    PartMesh { vertices, indices }
}
