use crate::domain::entities::voxel::VoxelPart;
use crate::shared::types::{MirrorAxes, VoxelCoord};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Box,
    Sphere,
    Ellipsoid,
    Cylinder,
    Cone,
    Pyramid,
}

impl ShapeKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "box" | "cube" => Some(Self::Box),
            "sphere" => Some(Self::Sphere),
            "ellipsoid" => Some(Self::Ellipsoid),
            "cylinder" | "cyl" => Some(Self::Cylinder),
            "cone" => Some(Self::Cone),
            "pyramid" | "pyr" => Some(Self::Pyramid),
            _ => None,
        }
    }

    pub fn all() -> [&'static str; 6] {
        ["box", "sphere", "ellipsoid", "cylinder", "cone", "pyramid"]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "x" => Some(Self::X),
            "y" => Some(Self::Y),
            "z" => Some(Self::Z),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    fn perpendicular(self) -> [usize; 2] {
        match self {
            Axis::X => [1, 2],
            Axis::Y => [0, 2],
            Axis::Z => [0, 1],
        }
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

pub fn generate_coords(
    kind: ShapeKind,
    size: [i32; 3],
    center: [i32; 3],
    axis: Axis,
) -> HashSet<VoxelCoord> {
    let mut coords = HashSet::new();
    let size = [size[0].max(0), size[1].max(0), size[2].max(0)];

    match kind {
        ShapeKind::Box => {
            if size.iter().any(|s| *s == 0) {
                return coords;
            }
            let half = [
                i64::from(size[0] / 2),
                i64::from(size[1] / 2),
                i64::from(size[2] / 2),
            ];
            let min = [
                i64::from(center[0]) - half[0],
                i64::from(center[1]) - half[1],
                i64::from(center[2]) - half[2],
            ];
            let max = [
                min[0] + i64::from(size[0]) - 1,
                min[1] + i64::from(size[1]) - 1,
                min[2] + i64::from(size[2]) - 1,
            ];
            for x in min[0]..=max[0] {
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        if let (Ok(x), Ok(y), Ok(z)) = (i32::try_from(x), i32::try_from(y), i32::try_from(z)) {
                            coords.insert([x, y, z]);
                        }
                    }
                }
            }
        }
        ShapeKind::Sphere | ShapeKind::Ellipsoid => {
            let radii = [
                i64::from(size[0] / 2),
                i64::from(size[1] / 2),
                i64::from(size[2] / 2),
            ];
            let min = [
                i64::from(center[0]) - radii[0],
                i64::from(center[1]) - radii[1],
                i64::from(center[2]) - radii[2],
            ];
            let max = [
                i64::from(center[0]) + radii[0],
                i64::from(center[1]) + radii[1],
                i64::from(center[2]) + radii[2],
            ];
            for x in min[0]..=max[0] {
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        let (Ok(xi), Ok(yi), Ok(zi)) = (i32::try_from(x), i32::try_from(y), i32::try_from(z)) else {
                            continue;
                        };
                        let dx = (x - i64::from(center[0])) as f64 / radii[0].max(1) as f64;
                        let dy = (y - i64::from(center[1])) as f64 / radii[1].max(1) as f64;
                        let dz = (z - i64::from(center[2])) as f64 / radii[2].max(1) as f64;
                        let outside_radius = radii[0] == 0 && xi != center[0]
                            || radii[1] == 0 && yi != center[1]
                            || radii[2] == 0 && zi != center[2];
                        if !outside_radius && dx * dx + dy * dy + dz * dz <= 1.0 {
                            coords.insert([xi, yi, zi]);
                        }
                    }
                }
            }
        }
        ShapeKind::Cylinder | ShapeKind::Cone | ShapeKind::Pyramid => {
            let axis_idx = axis.index();
            let [a0, a1] = axis.perpendicular();
            let height = size[axis_idx];
            if height == 0 {
                return coords;
            }

            let (radius, half_a, half_b) = match kind {
                ShapeKind::Cylinder => {
                    let r = size[a0].min(size[a1]) / 2;
                    (r, 0, 0)
                }
                ShapeKind::Cone => {
                    let r = size[a0].min(size[a1]) / 2;
                    (r, 0, 0)
                }
                ShapeKind::Pyramid => (0, size[a0] / 2, size[a1] / 2),
                ShapeKind::Box | ShapeKind::Sphere | ShapeKind::Ellipsoid => unreachable!(),
            };

            let max_half = if kind == ShapeKind::Pyramid {
                half_a.max(half_b)
            } else {
                radius
            };
            let min_axis = center[axis_idx] - height / 2;
            let max_axis = min_axis + height - 1;
            let min_a = center[a0] - max_half;
            let max_a = center[a0] + max_half;
            let min_b = center[a1] - max_half;
            let max_b = center[a1] + max_half;

            for x in min_a..=max_a {
                for y in min_b..=max_b {
                    for axis_v in min_axis..=max_axis {
                        let mut point = [0i32; 3];
                        point[axis_idx] = axis_v;
                        point[a0] = x;
                        point[a1] = y;

                        let t = axis_v - min_axis;
                        let factor = if height > 1 {
                            1.0 - t as f32 / (height - 1) as f32
                        } else {
                            1.0
                        };
                        let include = match kind {
                            ShapeKind::Cylinder => {
                                let off0 = point[a0] - center[a0];
                                let off1 = point[a1] - center[a1];
                                off0 * off0 + off1 * off1 <= radius * radius
                            }
                            ShapeKind::Cone => {
                                let allowed = (radius as f32 * factor).floor() as i32;
                                let off0 = point[a0] - center[a0];
                                let off1 = point[a1] - center[a1];
                                off0 * off0 + off1 * off1 <= allowed * allowed
                            }
                            ShapeKind::Pyramid => {
                                let allowed_a = (half_a as f32 * factor).floor() as i32;
                                let allowed_b = (half_b as f32 * factor).floor() as i32;
                                let off0 = point[a0] - center[a0];
                                let off1 = point[a1] - center[a1];
                                off0.abs() <= allowed_a && off1.abs() <= allowed_b
                            }
                            ShapeKind::Box | ShapeKind::Sphere | ShapeKind::Ellipsoid => {
                                unreachable!()
                            }
                        };

                        if include {
                            coords.insert(point);
                        }
                    }
                }
            }
        }
    }

    coords
}

pub fn hollow_coords(coords: &mut HashSet<VoxelCoord>) {
    let interior: Vec<VoxelCoord> = coords
        .iter()
        .copied()
        .filter(|p| {
            DIRS.iter()
                .all(|d| coords.contains(&[p[0] + d[0], p[1] + d[1], p[2] + d[2]]))
        })
        .collect();
    for p in interior {
        coords.remove(&p);
    }
}

pub fn mirror_coords(coords: &mut HashSet<VoxelCoord>, center: [i32; 3], mirror: MirrorAxes) {
    if !(mirror.x || mirror.y || mirror.z) {
        return;
    }
    let mut additions = Vec::new();
    if mirror.x {
        for p in coords.iter() {
            let mut q = *p;
            q[0] = 2 * center[0] - q[0];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    if mirror.y {
        for p in coords.iter() {
            let mut q = *p;
            q[1] = 2 * center[1] - q[1];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    if mirror.z {
        for p in coords.iter() {
            let mut q = *p;
            q[2] = 2 * center[2] - q[2];
            if !coords.contains(&q) {
                additions.push(q);
            }
        }
    }
    coords.extend(additions);
}

pub fn apply_coords(part: &mut VoxelPart, coords: &HashSet<VoxelCoord>, color: u8) -> bool {
    if coords.is_empty() || color == 0 {
        return false;
    }
    let points: Vec<VoxelCoord> = coords.iter().copied().collect();
    let Some(shift) = part.grow_to_include(&points) else {
        return false;
    };
    let mut changed = false;
    for &p in coords {
        let shifted = [p[0] + shift[0], p[1] + shift[1], p[2] + shift[2]];
        if part.set(shifted, color) {
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_counts_and_bounds() {
        let coords = generate_coords(ShapeKind::Box, [4, 3, 2], [5, 6, 7], Axis::Y);
        assert_eq!(coords.len(), 24);
        assert!(coords.contains(&[3, 5, 6]));
        assert!(coords.contains(&[6, 6, 7]));
    }

    #[test]
    fn sphere_is_symmetric() {
        let coords = generate_coords(ShapeKind::Sphere, [9, 9, 9], [10, 10, 10], Axis::Y);
        assert!(coords.contains(&[10, 10, 10]));
        assert!(coords.contains(&[7, 10, 10]));
        assert!(!coords.contains(&[5, 10, 10]));
    }

    #[test]
    fn cylinder_axis_x_uses_correct_plane() {
        let coords = generate_coords(ShapeKind::Cylinder, [5, 9, 9], [0, 10, 10], Axis::X);
        assert!(coords.contains(&[0, 10, 10]));
        assert!(coords.contains(&[2, 10, 10]));
        assert!(!coords.contains(&[0, 1, 10]));
    }

    #[test]
    fn hollow_removes_only_interior() {
        let mut coords = generate_coords(ShapeKind::Box, [5, 5, 5], [0, 0, 0], Axis::Y);
        let before = coords.len();
        hollow_coords(&mut coords);
        assert!(coords.len() < before);
        assert!(!coords.contains(&[0, 0, 0]));
        assert!(coords.contains(&[2, 2, 2]));
        assert!(coords.contains(&[-2, -2, -2]));
    }

    #[test]
    fn mirror_extends_symmetrically() {
        let mut coords = generate_coords(ShapeKind::Box, [4, 3, 3], [10, 10, 10], Axis::Y);
        let before = coords.len();
        mirror_coords(
            &mut coords,
            [10, 10, 10],
            MirrorAxes {
                x: true,
                y: false,
                z: false,
            },
        );
        assert!(coords.len() > before);
        assert!(coords.contains(&[12, 10, 10]));
        assert!(coords.contains(&[8, 10, 10]));
    }
}
