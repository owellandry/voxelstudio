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

fn axis_span(center: i32, size: i32) -> (i32, i32) {
    if size <= 0 {
        return (center, center - 1);
    }
    let min = i64::from(center) - i64::from(size / 2);
    let max = min + i64::from(size) - 1;
    (
        min.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        max.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

/// Center of an integer span. Even sizes sit halfway between two voxels.
fn axis_origin(center: i32, size: i32) -> f64 {
    if size % 2 == 0 {
        f64::from(center) - 0.5
    } else {
        f64::from(center)
    }
}

fn reflect_axis(coord: i32, center: i32, even: bool) -> i32 {
    let coord = i64::from(coord);
    let center = i64::from(center);
    let reflected = if even {
        2 * center - 1 - coord
    } else {
        2 * center - coord
    };
    reflected.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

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
            if size.iter().any(|axis| *axis == 0) {
                return coords;
            }
            let (min_x, max_x) = axis_span(center[0], size[0]);
            let (min_y, max_y) = axis_span(center[1], size[1]);
            let (min_z, max_z) = axis_span(center[2], size[2]);
            let origin = [
                axis_origin(center[0], size[0]),
                axis_origin(center[1], size[1]),
                axis_origin(center[2], size[2]),
            ];
            let radii = [
                f64::from(size[0]) * 0.5,
                f64::from(size[1]) * 0.5,
                f64::from(size[2]) * 0.5,
            ];
            for x in min_x..=max_x {
                for y in min_y..=max_y {
                    for z in min_z..=max_z {
                        let dx = (f64::from(x) - origin[0]) / radii[0];
                        let dy = (f64::from(y) - origin[1]) / radii[1];
                        let dz = (f64::from(z) - origin[2]) / radii[2];
                        if dx * dx + dy * dy + dz * dz <= 1.0 {
                            coords.insert([x, y, z]);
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
            let (diameter_a, diameter_b) = match kind {
                ShapeKind::Pyramid => (size[a0], size[a1]),
                ShapeKind::Cylinder | ShapeKind::Cone => {
                    let diameter = size[a0].min(size[a1]);
                    (diameter, diameter)
                }
                ShapeKind::Box | ShapeKind::Sphere | ShapeKind::Ellipsoid => unreachable!(),
            };
            if diameter_a == 0 || diameter_b == 0 {
                return coords;
            }
            let (min_axis, max_axis) = axis_span(center[axis_idx], height);
            let (min_a, max_a) = axis_span(center[a0], diameter_a);
            let (min_b, max_b) = axis_span(center[a1], diameter_b);
            let origin_a = axis_origin(center[a0], diameter_a);
            let origin_b = axis_origin(center[a1], diameter_b);
            let radius_a = f64::from(diameter_a) * 0.5;
            let radius_b = f64::from(diameter_b) * 0.5;

            for x in min_a..=max_a {
                for y in min_b..=max_b {
                    for axis_v in min_axis..=max_axis {
                        let mut point = [0i32; 3];
                        point[axis_idx] = axis_v;
                        point[a0] = x;
                        point[a1] = y;
                        let t = axis_v - min_axis;
                        let factor = if height > 1 {
                            1.0 - f64::from(t) / f64::from(height - 1)
                        } else {
                            1.0
                        };
                        let off0 = f64::from(point[a0]) - origin_a;
                        let off1 = f64::from(point[a1]) - origin_b;
                        let include = match kind {
                            ShapeKind::Cylinder => {
                                let dx = off0 / radius_a;
                                let dy = off1 / radius_b;
                                dx * dx + dy * dy <= 1.0
                            }
                            ShapeKind::Cone => {
                                let allowed_a = radius_a * factor;
                                let allowed_b = radius_b * factor;
                                if allowed_a <= 0.0 || allowed_b <= 0.0 {
                                    off0.abs() <= 0.5 && off1.abs() <= 0.5
                                } else {
                                    let dx = off0 / allowed_a;
                                    let dy = off1 / allowed_b;
                                    dx * dx + dy * dy <= 1.0
                                }
                            }
                            ShapeKind::Pyramid => {
                                let allowed_a = radius_a * factor;
                                let allowed_b = radius_b * factor;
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

pub fn mirror_coords(
    coords: &mut HashSet<VoxelCoord>,
    center: [i32; 3],
    size: [i32; 3],
    mirror: MirrorAxes,
) {
    if !(mirror.x || mirror.y || mirror.z) {
        return;
    }
    let enabled = [mirror.x, mirror.y, mirror.z];
    let even = [size[0] % 2 == 0, size[1] % 2 == 0, size[2] % 2 == 0];
    for axis in 0..3 {
        if !enabled[axis] {
            continue;
        }
        let reflected: Vec<VoxelCoord> = coords
            .iter()
            .copied()
            .map(|mut point| {
                point[axis] = reflect_axis(point[axis], center[axis], even[axis]);
                point
            })
            .collect();
        coords.extend(reflected);
    }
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
            [4, 3, 3],
            MirrorAxes {
                x: true,
                y: false,
                z: false,
            },
        );
        assert_eq!(coords.len(), before);
        assert!(coords.contains(&[8, 10, 10]));
        assert!(!coords.contains(&[12, 10, 10]));
    }

    #[test]
    fn even_box_mirror_keeps_exact_volume() {
        let mut coords = generate_coords(ShapeKind::Box, [8, 8, 8], [0, 0, 0], Axis::Y);
        assert_eq!(coords.len(), 512);
        mirror_coords(
            &mut coords,
            [0, 0, 0],
            [8, 8, 8],
            MirrorAxes {
                x: true,
                y: false,
                z: false,
            },
        );
        assert_eq!(coords.len(), 512);
    }

    #[test]
    fn mirror_two_axes_includes_the_diagonal() {
        let mut coords = HashSet::new();
        coords.insert([2, 0, 3]);
        mirror_coords(
            &mut coords,
            [0, 0, 0],
            [8, 8, 8],
            MirrorAxes {
                x: true,
                y: false,
                z: true,
            },
        );
        assert_eq!(coords.len(), 4);
        assert!(coords.contains(&[-3, 0, -4]));
    }

    #[test]
    fn sphere_span_matches_requested_size() {
        let coords = generate_coords(ShapeKind::Sphere, [8, 8, 8], [0, 0, 0], Axis::Y);
        let mut min = [i32::MAX; 3];
        let mut max = [i32::MIN; 3];
        for point in &coords {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        for axis in 0..3 {
            assert_eq!(max[axis] - min[axis] + 1, 8);
        }
    }
}
