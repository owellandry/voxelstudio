use crate::domain::entities::animation::AnimationClip;
use crate::domain::entities::voxel::{VoxelPart, VoxelProject};
use crate::shared::types::VoxelCoord;
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Copy, Debug)]
pub struct RaycastHit {
    pub part_idx: usize,
    pub hit_voxel: VoxelCoord,
    pub place_voxel: VoxelCoord,
    pub face_normal: [i32; 3],
    pub distance: f32,
    pub hit_floor: bool,
}

pub fn screen_to_ray(
    cursor_x: f32,
    cursor_y: f32,
    viewport_width: f32,
    viewport_height: f32,
    inv_view_proj: Mat4,
) -> (Vec3, Vec3) {
    let ndc_x = (2.0 * cursor_x / viewport_width.max(1.0)) - 1.0;
    let ndc_y = 1.0 - (2.0 * cursor_y / viewport_height.max(1.0));

    let near_clip = Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
    let far_clip = Vec4::new(ndc_x, ndc_y, 1.0, 1.0);

    let mut near_world = inv_view_proj * near_clip;
    let mut far_world = inv_view_proj * far_clip;
    if near_world.w.abs() > 1e-6 {
        near_world /= near_world.w;
    }
    if far_world.w.abs() > 1e-6 {
        far_world /= far_world.w;
    }

    let origin = near_world.truncate();
    let dir = (far_world.truncate() - origin).normalize_or_zero();
    (origin, dir)
}

fn intersect_aabb(origin: Vec3, dir: Vec3, max_b: Vec3) -> Option<(f32, f32, [i32; 3])> {
    let mut tmin = 0.0f32;
    let mut tmax = 1e6f32;
    let mut entry_normal = [0i32; 3];

    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let bmax = max_b[axis];
        if d.abs() < 1e-8 {
            if o < 0.0 || o > bmax {
                return None;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (0.0 - o) * inv_d;
            let mut t2 = (bmax - o) * inv_d;
            let mut n = [0i32; 3];
            n[axis] = if d > 0.0 { -1 } else { 1 };
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                n[axis] = -n[axis];
            }
            if t1 > tmin {
                tmin = t1;
                entry_normal = n;
            }
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }

    if tmax < 0.0 {
        None
    } else {
        Some((tmin, tmax, entry_normal))
    }
}

pub fn raycast_part(
    part_idx: usize,
    part: &VoxelPart,
    model: Mat4,
    world_origin: Vec3,
    world_dir: Vec3,
    allow_floor: bool,
) -> Option<RaycastHit> {
    if !part.visible || part.size.iter().any(|&s| s <= 0) {
        return None;
    }

    let inv_model = model.inverse();
    let local_origin = inv_model.transform_point3(world_origin);
    let local_dir = inv_model.transform_vector3(world_dir);
    let dir_len = local_dir.length();
    if dir_len < 1e-7 {
        return None;
    }
    let dir = local_dir / dir_len;

    let max_b = Vec3::new(
        part.size[0] as f32,
        part.size[1] as f32,
        part.size[2] as f32,
    );

    if let Some((t_enter, t_exit, entry_normal)) = intersect_aabb(local_origin, dir, max_b) {
        let t_start = if t_enter > 0.0 { t_enter + 1e-4 } else { 0.0 };
        let start_pos = local_origin + dir * t_start;

        let mut ix = (start_pos.x.floor() as i32).clamp(0, part.size[0] - 1);
        let mut iy = (start_pos.y.floor() as i32).clamp(0, part.size[1] - 1);
        let mut iz = (start_pos.z.floor() as i32).clamp(0, part.size[2] - 1);

        let step_x = if dir.x > 0.0 {
            1
        } else if dir.x < 0.0 {
            -1
        } else {
            0
        };
        let step_y = if dir.y > 0.0 {
            1
        } else if dir.y < 0.0 {
            -1
        } else {
            0
        };
        let step_z = if dir.z > 0.0 {
            1
        } else if dir.z < 0.0 {
            -1
        } else {
            0
        };

        let t_delta_x = if step_x != 0 {
            (1.0 / dir.x).abs()
        } else {
            f32::MAX
        };
        let t_delta_y = if step_y != 0 {
            (1.0 / dir.y).abs()
        } else {
            f32::MAX
        };
        let t_delta_z = if step_z != 0 {
            (1.0 / dir.z).abs()
        } else {
            f32::MAX
        };

        let mut t_max_x = if step_x > 0 {
            t_start + ((ix + 1) as f32 - start_pos.x) * t_delta_x
        } else if step_x < 0 {
            t_start + (start_pos.x - ix as f32) * t_delta_x
        } else {
            f32::MAX
        };

        let mut t_max_y = if step_y > 0 {
            t_start + ((iy + 1) as f32 - start_pos.y) * t_delta_y
        } else if step_y < 0 {
            t_start + (start_pos.y - iy as f32) * t_delta_y
        } else {
            f32::MAX
        };

        let mut t_max_z = if step_z > 0 {
            t_start + ((iz + 1) as f32 - start_pos.z) * t_delta_z
        } else if step_z < 0 {
            t_start + (start_pos.z - iz as f32) * t_delta_z
        } else {
            f32::MAX
        };

        let mut normal = entry_normal;
        let mut t_curr = t_start;
        let max_steps = part.size[0]
            .saturating_add(part.size[1])
            .saturating_add(part.size[2])
            .saturating_add(8)
            .max(0) as usize;

        for _ in 0..max_steps {
            if !part.in_bounds([ix, iy, iz]) || t_curr > t_exit + 1e-3 {
                break;
            }
            if part.get([ix, iy, iz]) != 0 {
                let hit_voxel = [ix, iy, iz];
                let place_voxel = [ix + normal[0], iy + normal[1], iz + normal[2]];
                return Some(RaycastHit {
                    part_idx,
                    hit_voxel,
                    place_voxel,
                    face_normal: normal,
                    distance: t_curr,
                    hit_floor: false,
                });
            }

            if t_max_x < t_max_y && t_max_x < t_max_z {
                t_curr = t_max_x;
                t_max_x += t_delta_x;
                ix += step_x;
                normal = [-step_x, 0, 0];
            } else if t_max_y < t_max_z {
                t_curr = t_max_y;
                t_max_y += t_delta_y;
                iy += step_y;
                normal = [0, -step_y, 0];
            } else {
                t_curr = t_max_z;
                t_max_z += t_delta_z;
                iz += step_z;
                normal = [0, 0, -step_z];
            }
        }
    }

    if allow_floor && dir.y.abs() > 1e-5 {
        let t_floor = -local_origin.y / dir.y;
        if t_floor > 0.0 {
            let p = local_origin + dir * t_floor;
            let fx = p.x.floor() as i32;
            let fz = p.z.floor() as i32;
            let storage_limit = i16::MAX as i32 + 1;
            if (-storage_limit..storage_limit).contains(&fx)
                && (-storage_limit..storage_limit).contains(&fz)
            {
                return Some(RaycastHit {
                    part_idx,
                    hit_voxel: [fx, 0, fz],
                    place_voxel: [fx, 0, fz],
                    face_normal: [0, 1, 0],
                    distance: t_floor,
                    hit_floor: true,
                });
            }
        }
    }

    None
}

pub fn raycast_project_any_part(
    project: &VoxelProject,
    pose: Option<(&AnimationClip, f32)>,
    world_origin: Vec3,
    world_dir: Vec3,
) -> Option<RaycastHit> {
    let mut best: Option<RaycastHit> = None;
    for (idx, part) in project.parts.iter().enumerate() {
        let model = project.part_world_matrix_cm(part.id, pose);
        if let Some(hit) = raycast_part(idx, part, model, world_origin, world_dir, false) {
            if best.map_or(true, |b| hit.distance < b.distance) {
                best = Some(hit);
            }
        }
    }
    best
}
