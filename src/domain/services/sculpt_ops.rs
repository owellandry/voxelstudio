use crate::domain::entities::voxel::VoxelPart;
use crate::shared::types::{MirrorAxes, VoxelCoord};
use std::collections::{HashSet, VecDeque};

pub const MAX_BOX_VOXELS: i64 = 1_000_000;
pub const MAX_BRUSH_RADIUS: i32 = 64;

pub fn estimate_box_voxels(a: VoxelCoord, b: VoxelCoord, mirror: MirrorAxes) -> i64 {
    let spans = [
        (a[0].max(b[0]) as i64 - a[0].min(b[0]) as i64 + 1),
        (a[1].max(b[1]) as i64 - a[1].min(b[1]) as i64 + 1),
        (a[2].max(b[2]) as i64 - a[2].min(b[2]) as i64 + 1),
    ];
    let volume = spans[0].saturating_mul(spans[1]).saturating_mul(spans[2]);
    let mirrored_axes = mirror.x as u32 + mirror.y as u32 + mirror.z as u32;
    volume.saturating_mul(1_i64 << mirrored_axes)
}

pub fn mirrored_coords_stack(
    pos: VoxelCoord,
    size: [i32; 3],
    mirror: MirrorAxes,
) -> ([VoxelCoord; 8], usize) {
    let mut coords = [[0; 3]; 8];
    coords[0] = pos;
    let mut len = 1usize;

    let axes = [mirror.x, mirror.y, mirror.z];
    for axis in 0..3 {
        if !axes[axis] {
            continue;
        }
        let current_len = len;
        for i in 0..current_len {
            let mut p = coords[i];
            let reflected = i64::from(size[axis]) - 1 - i64::from(p[axis]);
            let Ok(rv) = i32::try_from(reflected) else {
                continue;
            };
            p[axis] = rv;
            if !coords[..len].contains(&p) {
                coords[len] = p;
                len += 1;
            }
        }
    }
    (coords, len)
}

pub fn mirrored_coords(pos: VoxelCoord, size: [i32; 3], mirror: MirrorAxes) -> Vec<VoxelCoord> {
    let (coords, len) = mirrored_coords_stack(pos, size, mirror);
    coords[..len].to_vec()
}

pub fn apply_brush(
    part: &mut VoxelPart,
    center: VoxelCoord,
    color: u8,
    radius: i32,
    only_existing: bool,
    mirror: MirrorAxes,
) -> bool {
    apply_brush_collect(part, center, color, radius, only_existing, mirror).0
}

pub fn apply_brush_collect(
    part: &mut VoxelPart,
    center: VoxelCoord,
    color: u8,
    radius: i32,
    only_existing: bool,
    mirror: MirrorAxes,
) -> (bool, [i32; 3], Vec<VoxelCoord>) {
    if part.size.iter().any(|&s| s <= 0) {
        return (false, [0; 3], Vec::new());
    }
    let r = (radius - 1).clamp(0, MAX_BRUSH_RADIUS - 1);
    let r64 = i64::from(r);
    let max_dist_sq = r64 * r64 + 1;

    let mut targets: Vec<VoxelCoord> = if r <= 4 {
        let mut list = Vec::new();
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    let dx64 = i64::from(dx);
                    let dy64 = i64::from(dy);
                    let dz64 = i64::from(dz);
                    if r > 0 && dx64 * dx64 + dy64 * dy64 + dz64 * dz64 > max_dist_sq {
                        continue;
                    }
                    let p = [
                        center[0].saturating_add(dx),
                        center[1].saturating_add(dy),
                        center[2].saturating_add(dz),
                    ];
                    let (mirrored, len) = mirrored_coords_stack(p, part.size, mirror);
                    list.extend_from_slice(&mirrored[..len]);
                }
            }
        }
        list.sort_unstable();
        list.dedup();
        list
    } else {
        let mut set = HashSet::new();
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    let dx64 = i64::from(dx);
                    let dy64 = i64::from(dy);
                    let dz64 = i64::from(dz);
                    if dx64 * dx64 + dy64 * dy64 + dz64 * dz64 > max_dist_sq {
                        continue;
                    }
                    let p = [
                        center[0].saturating_add(dx),
                        center[1].saturating_add(dy),
                        center[2].saturating_add(dz),
                    ];
                    let (mirrored, len) = mirrored_coords_stack(p, part.size, mirror);
                    for &mp in &mirrored[..len] {
                        set.insert(mp);
                        if set.len() > MAX_BOX_VOXELS as usize {
                            return (false, [0; 3], Vec::new());
                        }
                    }
                }
            }
        }
        set.into_iter().collect()
    };

    let shift = if color != 0 && !only_existing {
        let Some(shift) = part.grow_to_include(&targets) else {
            return (false, [0; 3], Vec::new());
        };
        shift
    } else {
        [0; 3]
    };

    let mut changed = false;
    let mut touched = Vec::with_capacity(targets.len());
    for target in targets.drain(..) {
        let (Some(px), Some(py), Some(pz)) = (
            target[0].checked_add(shift[0]),
            target[1].checked_add(shift[1]),
            target[2].checked_add(shift[2]),
        ) else {
            continue;
        };
        let p = [px, py, pz];
        if !part.in_bounds(p) || (only_existing && part.get(p) == 0) {
            continue;
        }
        if part.set(p, color) {
            changed = true;
            touched.push(p);
        }
    }
    (changed, shift, touched)
}

pub fn apply_box(
    part: &mut VoxelPart,
    a: VoxelCoord,
    b: VoxelCoord,
    color: u8,
    mirror: MirrorAxes,
) -> bool {
    if part.size.iter().any(|&s| s <= 0) {
        return false;
    }
    if color == 0 {
        let x0 = a[0].min(b[0]).max(0);
        let y0 = a[1].min(b[1]).max(0);
        let z0 = a[2].min(b[2]).max(0);
        let x1 = a[0].max(b[0]).min(part.size[0] - 1);
        let y1 = a[1].max(b[1]).min(part.size[1] - 1);
        let z1 = a[2].max(b[2]).min(part.size[2] - 1);
        if x0 > x1 || y0 > y1 || z0 > z1 {
            return false;
        }
        let to_remove: Vec<VoxelCoord> = part
            .voxels
            .keys()
            .copied()
            .filter(|&pos| {
                let (mirrored, len) = mirrored_coords_stack(pos, part.size, mirror);
                mirrored[..len].iter().any(|&p| {
                    p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1 && p[2] >= z0 && p[2] <= z1
                })
            })
            .collect();
        let mut changed = false;
        for pos in to_remove {
            if part.set(pos, 0) {
                changed = true;
            }
        }
        return changed;
    }

    let mut a = a;
    let mut b = b;
    let min = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
    let max = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
    let volume = estimate_box_voxels(a, b, mirror);
    if volume <= 0 || volume > MAX_BOX_VOXELS {
        return false;
    }

    // A mirrored box reaches its extrema at the eight corners. Include
    // those before growing so symmetry remains centered on the old volume.
    let mut bounds_points = Vec::with_capacity(64);
    for x in [min[0], max[0]] {
        for y in [min[1], max[1]] {
            for z in [min[2], max[2]] {
                let corner = [x, y, z];
                let (mirrored, len) = mirrored_coords_stack(corner, part.size, mirror);
                bounds_points.extend_from_slice(&mirrored[..len]);
            }
        }
    }
    let Some(shift) = part.grow_to_include(&bounds_points) else {
        return false;
    };
    for axis in 0..3 {
        let (Some(na), Some(nb)) = (a[axis].checked_add(shift[axis]), b[axis].checked_add(shift[axis])) else {
            return false;
        };
        a[axis] = na;
        b[axis] = nb;
    }

    let x0 = a[0].min(b[0]);
    let y0 = a[1].min(b[1]);
    let z0 = a[2].min(b[2]);
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    let z1 = a[2].max(b[2]);

    let mut changed = false;
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let (mirrored, len) = mirrored_coords_stack([x, y, z], part.size, mirror);
                for &mp in &mirrored[..len] {
                    if part.set(mp, color) {
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

pub fn apply_flood_fill(
    part: &mut VoxelPart,
    start: VoxelCoord,
    new_color: u8,
    mirror: MirrorAxes,
) -> bool {
    if !part.in_bounds(start) {
        return false;
    }
    let target_color = part.get(start);
    if target_color == 0 || target_color == new_color {
        return false;
    }

    let mut changed = false;
    let seeds = mirrored_coords(start, part.size, mirror);
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();

    for s in seeds {
        if part.in_bounds(s) && part.get(s) == target_color && visited.insert(s) {
            queue.push_back(s);
        }
    }

    const DIRS: [[i32; 3]; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];

    let max_flood = 20_000usize;
    let mut count = 0usize;

    while let Some(curr) = queue.pop_front() {
        if count >= max_flood {
            break;
        }
        count += 1;
        if part.set(curr, new_color) {
            changed = true;
        }
        for d in DIRS {
            let np = [curr[0] + d[0], curr[1] + d[1], curr[2] + d[2]];
            if part.in_bounds(np) && part.get(np) == target_color && visited.insert(np) {
                queue.push_back(np);
            }
        }
    }

    changed
}
