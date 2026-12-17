//! Generación procedural de geometría voxel.
//!
//! Todas las operaciones respetan el mismo contrato que `sculpt_ops`:
//! - amplían el lienzo automáticamente cuando se colocan vóxeles fuera de él,
//! - aplican simetría espejo antes de escribir,
//! - respetan el límite `MAX_BOX_VOXELS` por operación.

use crate::domain::entities::voxel::VoxelPart;
use crate::domain::services::sculpt_ops::{
    MAX_BOX_VOXELS, apply_brush, estimate_box_voxels, mirrored_coords,
};
use crate::shared::types::{MirrorAxes, VoxelCoord};

/// Aplica una forma definida por un predicado dentro de una caja de límites.
fn commit_shape<F>(
    part: &mut VoxelPart,
    min: VoxelCoord,
    max: VoxelCoord,
    color: u8,
    mirror: MirrorAxes,
    contains: F,
) -> bool
where
    F: Fn(VoxelCoord) -> bool,
{
    let volume = estimate_box_voxels(min, max, mirror);
    if volume <= 0 || volume > MAX_BOX_VOXELS {
        return false;
    }

    let old_size = part.size;
    let mut bounds_points = Vec::with_capacity(64);
    for x in [min[0], max[0]] {
        for y in [min[1], max[1]] {
            for z in [min[2], max[2]] {
                let corner = [x, y, z];
                bounds_points.push(corner);
                bounds_points.extend(mirrored_coords(corner, old_size, mirror));
            }
        }
    }

    let shift = if color != 0 {
        match part.grow_to_include(&bounds_points) {
            Some(shift) => shift,
            None => return false,
        }
    } else {
        [0; 3]
    };

    // Al borrar no queremos iterar sobre una caja infinita fuera del lienzo.
    let (x0, y0, z0) = if color == 0 {
        (
            min[0].max(0),
            min[1].max(0),
            min[2].max(0),
        )
    } else {
        (min[0], min[1], min[2])
    };
    let (x1, y1, z1) = if color == 0 {
        (
            max[0].min(part.size[0] - 1),
            max[1].min(part.size[1] - 1),
            max[2].min(part.size[2] - 1),
        )
    } else {
        (max[0], max[1], max[2])
    };

    let mut changed = false;
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let local = [x, y, z];
                if !contains(local) {
                    continue;
                }
                for mp in mirrored_coords(local, old_size, mirror) {
                    let target = [mp[0] + shift[0], mp[1] + shift[1], mp[2] + shift[2]];
                    if part.set(target, color) {
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

/// Esfera rellena o cascara (grosor de 1 vóxel).
pub fn fill_sphere(
    part: &mut VoxelPart,
    center: VoxelCoord,
    radius: i32,
    color: u8,
    hollow: bool,
    mirror: MirrorAxes,
) -> bool {
    let r = radius.max(0);
    let r2 = (r as i64) * (r as i64);
    let inner2 = if hollow {
        let inner = r.saturating_sub(1) as i64;
        inner * inner
    } else {
        -1
    };
    let min = [
        center[0].saturating_sub(r),
        center[1].saturating_sub(r),
        center[2].saturating_sub(r),
    ];
    let max = [
        center[0].saturating_add(r),
        center[1].saturating_add(r),
        center[2].saturating_add(r),
    ];

    commit_shape(part, min, max, color, mirror, |p| {
        let dx = (p[0] - center[0]) as i64;
        let dy = (p[1] - center[1]) as i64;
        let dz = (p[2] - center[2]) as i64;
        let d2 = dx * dx + dy * dy + dz * dz;
        d2 <= r2 && d2 > inner2
    })
}

/// Cilindro hueco o relleno. `axis`: 0 = X, 1 = Y, 2 = Z.
pub fn fill_cylinder(
    part: &mut VoxelPart,
    base: VoxelCoord,
    axis: usize,
    length: i32,
    radius: i32,
    color: u8,
    hollow: bool,
    mirror: MirrorAxes,
) -> bool {
    if axis > 2 || length <= 0 {
        return false;
    }
    let r = radius.max(0);
    let r2 = (r as i64) * (r as i64);
    let inner2 = if hollow {
        let inner = r.saturating_sub(1) as i64;
        inner * inner
    } else {
        -1
    };
    let perp: Vec<usize> = [0, 1, 2].into_iter().filter(|&a| a != axis).collect();

    let mut min = base;
    let mut max = base;
    min[axis] = base[axis];
    max[axis] = base[axis].saturating_add(length - 1);
    for &a in &perp {
        min[a] = base[a].saturating_sub(r);
        max[a] = base[a].saturating_add(r);
    }

    commit_shape(part, min, max, color, mirror, |p| {
        let along = p[axis] - base[axis];
        if along < 0 || along >= length {
            return false;
        }
        let d0 = p[perp[0]] - base[perp[0]];
        let d1 = p[perp[1]] - base[perp[1]];
        let d2 = (d0 as i64) * (d0 as i64) + (d1 as i64) * (d1 as i64);
        d2 <= r2 && d2 > inner2
    })
}

/// Línea 3D (Bresenham por interpolación) con pincel de grosor `thickness`.
pub fn draw_line(
    part: &mut VoxelPart,
    from: VoxelCoord,
    to: VoxelCoord,
    color: u8,
    thickness: i32,
    mirror: MirrorAxes,
) -> bool {
    let steps = (0..3)
        .map(|i| (to[i] - from[i]).abs())
        .max()
        .unwrap_or(0);
    let brush = thickness.max(1);
    let mut changed = false;
    for i in 0..=steps {
        let t = if steps == 0 {
            0.0
        } else {
            i as f64 / steps as f64
        };
        let p = [
            (from[0] as f64 + (to[0] - from[0]) as f64 * t).round() as i32,
            (from[1] as f64 + (to[1] - from[1]) as f64 * t).round() as i32,
            (from[2] as f64 + (to[2] - from[2]) as f64 * t).round() as i32,
        ];
        if apply_brush(part, p, color, brush, false, mirror) {
            changed = true;
        }
    }
    changed
}

/// Pirámide cuadrada escalonada. `axis`: dirección de crecimiento (0 = X, 1 = Y, 2 = Z).
pub fn fill_pyramid(
    part: &mut VoxelPart,
    base: VoxelCoord,
    base_size: i32,
    height: i32,
    axis: usize,
    color: u8,
    mirror: MirrorAxes,
) -> bool {
    if axis > 2 || height <= 0 {
        return false;
    }
    let half = base_size.max(1) / 2;
    let perp: Vec<usize> = [0, 1, 2].into_iter().filter(|&a| a != axis).collect();

    let mut min = base;
    let mut max = base;
    max[axis] = base[axis].saturating_add(height - 1);
    for &a in &perp {
        min[a] = base[a].saturating_sub(half);
        max[a] = base[a].saturating_add(half);
    }

    commit_shape(part, min, max, color, mirror, |p| {
        let level = p[axis] - base[axis];
        if level < 0 || level >= height {
            return false;
        }
        let factor = (height - level) as f32 / height as f32;
        let level_half = (half as f32 * factor).round() as i32;
        (p[perp[0]] - base[perp[0]]).abs() <= level_half
            && (p[perp[1]] - base[perp[1]]).abs() <= level_half
    })
}

/// Voltea la geometría de la parte a lo largo de un eje. `axis`: 0 = X, 1 = Y, 2 = Z.
pub fn flip_axis(part: &mut VoxelPart, axis: usize) -> bool {
    if axis > 2 {
        return false;
    }
    let size = part.size[axis];
    let flipped = part
        .voxels
        .iter()
        .map(|(&p, &color)| {
            let mut q = p;
            q[axis] = size - 1 - p[axis];
            (q, color)
        })
        .collect();
    part.voxels = flipped;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::types::MirrorAxes;

    fn part() -> VoxelPart {
        VoxelPart::new(1, "Gen", [32, 32, 32])
    }

    #[test]
    fn sphere_is_centered_and_grows_canvas() {
        let mut p = part();
        assert!(fill_sphere(
            &mut p,
            [15, 15, 15],
            3,
            7,
            false,
            MirrorAxes::default()
        ));
        assert_eq!(p.get([15, 15, 15]), 7);
        assert_eq!(p.get([18, 15, 15]), 7);
        assert_eq!(p.get([19, 15, 15]), 0);
        assert!(p.voxels.len() > 100);
    }

    #[test]
    fn hollow_sphere_only_keeps_the_shell() {
        let mut p = part();
        assert!(fill_sphere(
            &mut p,
            [10, 10, 10],
            4,
            9,
            true,
            MirrorAxes::default()
        ));
        assert_eq!(p.get([10, 10, 10]), 0);
        assert_eq!(p.get([13, 10, 10]), 0);
        assert_eq!(p.get([14, 10, 10]), 9);
    }

    #[test]
    fn cylinder_and_line_reach_their_targets() {
        let mut p = part();
        assert!(fill_cylinder(
            &mut p,
            [8, 8, 8],
            1,
            10,
            2,
            11,
            false,
            MirrorAxes::default()
        ));
        assert_eq!(p.get([8, 8, 8]), 11);
        assert_eq!(p.get([8, 17, 8]), 11);

        assert!(draw_line(
            &mut p,
            [2, 20, 2],
            [12, 20, 2],
            13,
            1,
            MirrorAxes::default()
        ));
        for x in 2..=12 {
            assert_eq!(p.get([x, 20, 2]), 13);
        }
    }

    #[test]
    fn pyramid_tapers_and_flip_axis_works() {
        let mut p = part();
        assert!(fill_pyramid(
            &mut p,
            [16, 4, 16],
            9,
            5,
            1,
            5,
            MirrorAxes::default()
        ));
        assert_ne!(p.get([12, 4, 16]), 0);
        assert_ne!(p.get([16, 8, 16]), 0);
        assert!(flip_axis(&mut p, 0));
        let before = p.get([12, 4, 16]);
        assert_eq!(before, p.get([32 - 1 - 12, 4, 16]));
    }
}
