use crate::domain::entities::animation::AnimationClip;
use crate::shared::types::VoxelCoord;
use glam::{EulerRot, Mat4, Vec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;

pub const MAX_PART_SIZE: i32 = i16::MAX as i32 + 1;
pub const MAX_PROJECT_VOXELS: usize = 4_000_000;
pub const VOXEL_SIZES_CM: [f32; 3] = [0.25, 0.5, 1.0];

fn default_next_anim_id() -> u64 {
    2
}

fn default_voxel_size_cm() -> f32 {
    1.0
}

mod voxel_map_serde {
    use super::*;

    #[derive(Serialize, Deserialize)]
    struct VoxelEntry {
        p: [i32; 3],
        c: u8,
    }

    pub fn serialize<S>(map: &HashMap<VoxelCoord, u8>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut entries: Vec<VoxelEntry> = map.iter().map(|(&p, &c)| VoxelEntry { p, c }).collect();
        entries.sort_unstable_by_key(|e| (e.p[1], e.p[2], e.p[0]));
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<HashMap<VoxelCoord, u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<VoxelEntry>::deserialize(deserializer)?;
        let mut map = HashMap::with_capacity(entries.len());
        for e in entries {
            if e.c != 0 {
                map.insert(e.p, e.c);
            }
        }
        Ok(map)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoxelPart {
    pub id: u64,
    #[serde(default)]
    pub parent_id: Option<u64>,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub size: [i32; 3],
    pub offset: [f32; 3],
    pub pivot: [f32; 3],
    pub rotation_deg: [f32; 3],
    #[serde(with = "voxel_map_serde")]
    pub voxels: HashMap<VoxelCoord, u8>,
}

impl VoxelPart {
    pub fn new(id: u64, name: impl Into<String>, size: [i32; 3]) -> Self {
        let pivot = [size[0] as f32 * 0.5, 0.0, size[2] as f32 * 0.5];
        Self {
            id,
            parent_id: None,
            name: name.into(),
            visible: true,
            locked: false,
            size,
            offset: [0.0, 0.0, 0.0],
            pivot,
            rotation_deg: [0.0, 0.0, 0.0],
            voxels: HashMap::new(),
        }
    }

    pub fn in_bounds(&self, pos: VoxelCoord) -> bool {
        pos[0] >= 0
            && pos[0] < self.size[0]
            && pos[1] >= 0
            && pos[1] < self.size[1]
            && pos[2] >= 0
            && pos[2] < self.size[2]
    }

    /// Smallest volume that still contains every stored voxel.
    pub fn min_size_for_content(&self) -> [i32; 3] {
        let mut min_size = [1; 3];
        for pos in self.voxels.keys() {
            for axis in 0..3 {
                min_size[axis] = min_size[axis].max(pos[axis].saturating_add(1));
            }
        }
        min_size
    }

    /// Raises any axis that would leave stored voxels outside the volume.
    /// Returns whether `size` changed.
    pub fn clamp_size_to_content(&mut self) -> bool {
        let min_size = self.min_size_for_content();
        let mut changed = false;
        for axis in 0..3 {
            let clamped = self.size[axis].clamp(min_size[axis], MAX_PART_SIZE);
            if clamped != self.size[axis] {
                self.size[axis] = clamped;
                changed = true;
            }
        }
        changed
    }

    /// Expands this part to include the requested coordinates without moving
    /// existing voxels in world space. Returns the coordinate shift applied.
    pub fn grow_to_include(&mut self, points: &[VoxelCoord]) -> Option<[i32; 3]> {
        if points.is_empty() {
            return Some([0; 3]);
        }

        let mut min = [i32::MAX; 3];
        let mut max = [i32::MIN; 3];
        for point in points {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }

        let shift = [
            min[0].saturating_neg().max(0),
            min[1].saturating_neg().max(0),
            min[2].saturating_neg().max(0),
        ];
        let mut new_size = self.size;
        for axis in 0..3 {
            let shifted_max = max[axis].checked_add(shift[axis])?;
            let needed = shifted_max.checked_add(1)?;
            new_size[axis] = self.size[axis].checked_add(shift[axis])?.max(needed);
            if new_size[axis] < 1 || new_size[axis] > MAX_PART_SIZE {
                return None;
            }
        }

        if shift != [0; 3] {
            let mut shifted_voxels = HashMap::with_capacity(self.voxels.len());
            for (&[x, y, z], &color) in &self.voxels {
                let nx = x.checked_add(shift[0])?;
                let ny = y.checked_add(shift[1])?;
                let nz = z.checked_add(shift[2])?;
                if nx < 0 || ny < 0 || nz < 0 || nx >= MAX_PART_SIZE || ny >= MAX_PART_SIZE || nz >= MAX_PART_SIZE {
                    return None;
                }
                shifted_voxels.insert([nx, ny, nz], color);
            }
            self.voxels = shifted_voxels;
            for axis in 0..3 {
                self.pivot[axis] += shift[axis] as f32;
            }
        }
        self.size = new_size;
        Some(shift)
    }

    pub fn get(&self, pos: VoxelCoord) -> u8 {
        *self.voxels.get(&pos).unwrap_or(&0)
    }

    pub fn set(&mut self, pos: VoxelCoord, color: u8) -> bool {
        if !self.in_bounds(pos) {
            return false;
        }
        if color == 0 {
            self.voxels.remove(&pos).is_some()
        } else {
            let prev = self.voxels.insert(pos, color);
            prev != Some(color)
        }
    }

    pub fn fill_box(&mut self, min: VoxelCoord, max: VoxelCoord, color: u8) {
        if self.size.iter().any(|&s| s <= 0) {
            return;
        }
        let x0 = min[0].min(max[0]).max(0);
        let y0 = min[1].min(max[1]).max(0);
        let z0 = min[2].min(max[2]).max(0);
        let x1 = min[0].max(max[0]).min(self.size[0] - 1);
        let y1 = min[1].max(max[1]).min(self.size[1] - 1);
        let z1 = min[2].max(max[2]).min(self.size[2] - 1);

        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    self.set([x, y, z], color);
                }
            }
        }
    }

    /// Shifts every voxel by `delta`, growing the volume so nothing is
    /// discarded. Returns `false` when the shifted content does not fit in the
    /// maximum part size (the part is left untouched).
    pub fn shift_voxels(&mut self, delta: [i32; 3]) -> bool {
        if delta == [0; 3] || self.voxels.is_empty() {
            return true;
        }
        let mut min = [i32::MAX; 3];
        let mut max = [i32::MIN; 3];
        let mut shifted = Vec::with_capacity(self.voxels.len());
        for (&pos, &color) in &self.voxels {
            let mut next = [0; 3];
            for axis in 0..3 {
                let Some(value) = pos[axis].checked_add(delta[axis]) else {
                    return false;
                };
                next[axis] = value;
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
            shifted.push((next, color));
        }

        let origin = [
            min[0].min(0).saturating_neg(),
            min[1].min(0).saturating_neg(),
            min[2].min(0).saturating_neg(),
        ];
        let mut new_size = [0; 3];
        for axis in 0..3 {
            let Some(stored_max) = max[axis].checked_add(origin[axis]) else {
                return false;
            };
            let Some(needed) = stored_max.checked_add(1) else {
                return false;
            };
            let Some(grown) = self.size[axis].checked_add(origin[axis]) else {
                return false;
            };
            let size = grown.max(needed);
            if size > MAX_PART_SIZE {
                return false;
            }
            new_size[axis] = size;
        }

        let mut next = HashMap::with_capacity(shifted.len());
        for (pos, color) in shifted {
            next.insert(
                [
                    pos[0] + origin[0],
                    pos[1] + origin[1],
                    pos[2] + origin[2],
                ],
                color,
            );
        }
        if origin != [0; 3] {
            for axis in 0..3 {
                self.pivot[axis] += origin[axis] as f32;
            }
        }
        self.size = new_size;
        self.voxels = next;
        true
    }

    pub fn flip_x(&mut self) {
        let sx = self.size[0];
        let mut next = HashMap::with_capacity(self.voxels.len());
        for (&[x, y, z], &c) in &self.voxels {
            next.insert([sx - 1 - x, y, z], c);
        }
        self.voxels = next;
    }

    pub fn hollow(&mut self) {
        let dirs = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        let interior: Vec<VoxelCoord> = self
            .voxels
            .keys()
            .copied()
            .filter(|&[x, y, z]| {
                dirs.iter().all(|&[dx, dy, dz]| {
                    let (Some(nx), Some(ny), Some(nz)) =
                        (x.checked_add(dx), y.checked_add(dy), z.checked_add(dz))
                    else {
                        return false;
                    };
                    self.get([nx, ny, nz]) != 0
                })
            })
            .collect();
        for p in interior {
            self.voxels.remove(&p);
        }
    }

    pub fn local_frame_matrix(offset: [f32; 3], rotation_deg: [f32; 3]) -> Mat4 {
        let rx = rotation_deg[0].to_radians();
        let ry = rotation_deg[1].to_radians();
        let rz = rotation_deg[2].to_radians();
        Mat4::from_translation(Vec3::from(offset)) * Mat4::from_euler(EulerRot::YXZ, ry, rx, rz)
    }

    #[cfg(test)]
    pub fn model_matrix(&self) -> Mat4 {
        Self::local_frame_matrix(self.offset, self.rotation_deg)
            * Mat4::from_translation(-Vec3::from(self.pivot))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoxelProject {
    pub name: String,
    #[serde(default = "default_voxel_size_cm")]
    pub voxel_size_cm: f32,
    pub parts: Vec<VoxelPart>,
    pub active_part_idx: usize,
    pub palette: Vec<[u8; 4]>,
    pub next_part_id: u64,
    #[serde(default)]
    pub animations: Vec<AnimationClip>,
    #[serde(default)]
    pub active_anim_idx: usize,
    #[serde(default = "default_next_anim_id")]
    pub next_anim_id: u64,
}

impl VoxelProject {
    fn voxel_size_resample_plan(
        &self,
        size_cm: f32,
    ) -> Result<(f32, i32, bool, Vec<[i32; 3]>), String> {
        if !VOXEL_SIZES_CM.contains(&size_cm) {
            return Err("Voxel size must be 0.25, 0.5 or 1.0 cm".to_string());
        }
        if !VOXEL_SIZES_CM.contains(&self.voxel_size_cm) {
            return Err("Current project has an unsupported voxel size".to_string());
        }

        let ratio = self.voxel_size_cm / size_cm;
        if ratio == 1.0 {
            return Ok((ratio, 1, true, self.parts.iter().map(|p| p.size).collect()));
        }

        let subdivide = ratio > 1.0;
        let factor = (if subdivide { ratio } else { 1.0 / ratio }).round() as i32;
        if factor <= 1 {
            return Err("Could not calculate voxel resolution change".to_string());
        }

        let mut part_sizes = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            let mut size = [0; 3];
            for axis in 0..3 {
                size[axis] = if subdivide {
                    part.size[axis]
                        .checked_mul(factor)
                        .ok_or_else(|| "Resampled part exceeds the supported size".to_string())?
                } else {
                    part.size[axis]
                        .checked_add(factor - 1)
                        .ok_or_else(|| "Resampled part exceeds the supported size".to_string())?
                        / factor
                };
                if size[axis] < 1 || size[axis] > MAX_PART_SIZE {
                    return Err(format!(
                        "Resampled part exceeds the supported dimension of {MAX_PART_SIZE} voxels"
                    ));
                }
            }
            part_sizes.push(size);
        }

        if subdivide {
            let multiplier = (factor as usize).pow(3);
            let projected_voxels = self
                .total_voxels()
                .checked_mul(multiplier)
                .ok_or_else(|| "Resampling would create too many voxels".to_string())?;
            if projected_voxels > 2_000_000 {
                return Err(format!(
                    "Resampling would create {projected_voxels} voxels; the limit is 2000000"
                ));
            }
        }

        Ok((ratio, factor, subdivide, part_sizes))
    }

    pub fn can_set_voxel_size_cm(&self, size_cm: f32) -> Result<(), String> {
        self.voxel_size_resample_plan(size_cm).map(|_| ())
    }

    /// Changes voxel resolution while preserving the model's physical size.
    /// Finer settings subdivide voxels; coarser settings merge them by majority color.
    pub fn set_voxel_size_cm(&mut self, size_cm: f32) -> Result<bool, String> {
        let (ratio, factor, subdivide, part_sizes) = self.voxel_size_resample_plan(size_cm)?;
        if ratio == 1.0 {
            return Ok(false);
        }

        for (part, new_size) in self.parts.iter_mut().zip(part_sizes) {
            if subdivide {
                let mut voxels =
                    HashMap::with_capacity(part.voxels.len() * (factor as usize).pow(3));
                for (&[x, y, z], &color) in &part.voxels {
                    for dx in 0..factor {
                        for dy in 0..factor {
                            for dz in 0..factor {
                                voxels.insert(
                                    [x * factor + dx, y * factor + dy, z * factor + dz],
                                    color,
                                );
                            }
                        }
                    }
                }
                part.voxels = voxels;
            } else {
                let mut color_counts: HashMap<VoxelCoord, HashMap<u8, usize>> = HashMap::new();
                for (&[x, y, z], &color) in &part.voxels {
                    let target = [x.div_euclid(factor), y.div_euclid(factor), z.div_euclid(factor)];
                    *color_counts
                        .entry(target)
                        .or_default()
                        .entry(color)
                        .or_default() += 1;
                }
                part.voxels = color_counts
                    .into_iter()
                    .filter_map(|(pos, counts)| {
                        counts
                            .into_iter()
                            .max_by(|(color_a, count_a), (color_b, count_b)| {
                                count_a.cmp(count_b).then_with(|| color_b.cmp(color_a))
                            })
                            .map(|(color, _)| (pos, color))
                    })
                    .collect();
            }

            part.size = new_size;
            for value in &mut part.offset {
                *value *= ratio;
            }
            for value in &mut part.pivot {
                *value *= ratio;
            }
        }

        for clip in &mut self.animations {
            for track in &mut clip.tracks {
                for keyframe in &mut track.keyframes {
                    for value in &mut keyframe.offset {
                        *value *= ratio;
                    }
                }
            }
        }

        self.voxel_size_cm = size_cm;
        Ok(true)
    }

    pub fn default_palette() -> Vec<[u8; 4]> {
        let mut pal = vec![[0, 0, 0, 0]; 256];
        let swatches: [[u8; 4]; 64] = [
            [255, 255, 255, 255],
            [226, 232, 240, 255],
            [176, 186, 200, 255],
            [125, 137, 154, 255],
            [82, 92, 108, 255],
            [48, 54, 66, 255],
            [28, 32, 40, 255],
            [14, 16, 22, 255],
            [255, 224, 196, 255],
            [244, 196, 160, 255],
            [224, 164, 120, 255],
            [194, 126, 84, 255],
            [148, 88, 56, 255],
            [102, 58, 36, 255],
            [68, 38, 24, 255],
            [42, 24, 16, 255],
            [255, 107, 107, 255],
            [232, 65, 65, 255],
            [178, 34, 44, 255],
            [255, 154, 72, 255],
            [230, 114, 34, 255],
            [255, 214, 78, 255],
            [235, 174, 32, 255],
            [176, 122, 24, 255],
            [168, 230, 106, 255],
            [106, 206, 86, 255],
            [56, 168, 76, 255],
            [32, 116, 62, 255],
            [22, 76, 48, 255],
            [132, 196, 168, 255],
            [62, 158, 138, 255],
            [36, 104, 96, 255],
            [128, 236, 255, 255],
            [56, 196, 244, 255],
            [42, 138, 224, 255],
            [36, 92, 186, 255],
            [28, 56, 132, 255],
            [18, 34, 82, 255],
            [116, 156, 216, 255],
            [72, 102, 158, 255],
            [196, 152, 255, 255],
            [156, 96, 242, 255],
            [114, 54, 192, 255],
            [74, 34, 128, 255],
            [255, 168, 214, 255],
            [244, 98, 174, 255],
            [194, 48, 124, 255],
            [128, 28, 82, 255],
            [216, 224, 238, 255],
            [160, 174, 198, 255],
            [102, 118, 146, 255],
            [62, 74, 98, 255],
            [198, 156, 109, 255],
            [166, 124, 82, 255],
            [118, 82, 52, 255],
            [78, 52, 34, 255],
            [0, 255, 213, 255],
            [57, 255, 110, 255],
            [255, 240, 56, 255],
            [255, 72, 196, 255],
            [112, 168, 255, 255],
            [255, 92, 56, 255],
            [180, 255, 255, 255],
            [255, 235, 175, 255],
        ];
        for (i, c) in swatches.iter().enumerate() {
            pal[i + 1] = *c;
        }
        pal
    }

    pub fn active_part(&self) -> Option<&VoxelPart> {
        self.parts.get(self.active_part_idx)
    }

    pub fn active_part_mut(&mut self) -> Option<&mut VoxelPart> {
        self.parts.get_mut(self.active_part_idx)
    }

    pub fn part_by_id(&self, id: u64) -> Option<&VoxelPart> {
        self.parts.iter().find(|p| p.id == id)
    }

    pub fn active_animation(&self) -> Option<&AnimationClip> {
        self.animations.get(self.active_anim_idx)
    }

    pub fn active_animation_mut(&mut self) -> Option<&mut AnimationClip> {
        self.animations.get_mut(self.active_anim_idx)
    }

    pub fn add_animation(&mut self, name: impl Into<String>) -> usize {
        let id = self.next_anim_id;
        self.next_anim_id += 1;
        self.animations.push(AnimationClip::new(id, name));
        self.active_anim_idx = self.animations.len() - 1;
        self.active_anim_idx
    }

    pub fn is_descendant(&self, candidate: u64, ancestor: u64) -> bool {
        let mut curr = Some(candidate);
        for _ in 0..32 {
            let Some(id) = curr else {
                return false;
            };
            if id == ancestor {
                return true;
            }
            curr = self.part_by_id(id).and_then(|p| p.parent_id);
        }
        false
    }

    pub fn part_depth(&self, part_id: u64) -> usize {
        let mut depth = 0usize;
        let mut curr = self.part_by_id(part_id).and_then(|p| p.parent_id);
        while let Some(pid) = curr {
            if depth >= 16 {
                break;
            }
            depth += 1;
            curr = self.part_by_id(pid).and_then(|p| p.parent_id);
        }
        depth
    }

    pub fn part_local_pose(
        &self,
        part: &VoxelPart,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> ([f32; 3], [f32; 3]) {
        if let Some((clip, frame_f)) = pose_override {
            clip.evaluate_part(part, frame_f)
        } else {
            (part.offset, part.rotation_deg)
        }
    }

    pub fn part_frame_matrix(
        &self,
        part_id: u64,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> Mat4 {
        let mut chain = Vec::with_capacity(8);
        let mut curr_id = Some(part_id);
        for _ in 0..32 {
            let Some(id) = curr_id else {
                break;
            };
            if let Some(p) = self.part_by_id(id) {
                chain.push(p);
                curr_id = p.parent_id;
            } else {
                break;
            }
        }
        let mut mat = Mat4::IDENTITY;
        for p in chain.into_iter().rev() {
            let (off, rot) = self.part_local_pose(p, pose_override);
            mat *= VoxelPart::local_frame_matrix(off, rot);
        }
        mat
    }

    pub fn part_world_matrix(
        &self,
        part_id: u64,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> Mat4 {
        let Some(part) = self.part_by_id(part_id) else {
            return Mat4::IDENTITY;
        };
        self.part_frame_matrix(part_id, pose_override)
            * Mat4::from_translation(-Vec3::from(part.pivot))
    }

    /// Part transform in physical centimeters. Local voxel coordinates remain integers.
    pub fn part_world_matrix_cm(
        &self,
        part_id: u64,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> Mat4 {
        Mat4::from_scale(Vec3::splat(self.voxel_size_cm))
            * self.part_world_matrix(part_id, pose_override)
    }

    pub fn part_frame_matrix_cm(
        &self,
        part_id: u64,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> Mat4 {
        Mat4::from_scale(Vec3::splat(self.voxel_size_cm))
            * self.part_frame_matrix(part_id, pose_override)
    }

    pub fn part_world_center(
        &self,
        part_id: u64,
        pose_override: Option<(&AnimationClip, f32)>,
    ) -> Vec3 {
        let Some(part) = self.part_by_id(part_id) else {
            return Vec3::ZERO;
        };
        let local_center = Vec3::new(
            part.size[0] as f32 * 0.5,
            part.size[1] as f32 * 0.5,
            part.size[2] as f32 * 0.5,
        );
        self.part_world_matrix_cm(part_id, pose_override)
            .transform_point3(local_center)
    }

    pub fn set_part_parent(&mut self, child_id: u64, new_parent: Option<u64>) -> bool {
        if let Some(pid) = new_parent {
            if pid == child_id || self.is_descendant(pid, child_id) || self.part_by_id(pid).is_none()
            {
                return false;
            }
        }
        let Some(current_parent) = self.part_by_id(child_id).map(|part| part.parent_id) else {
            return false;
        };
        if current_parent == new_parent {
            return true;
        }

        let old_parent_frame = match current_parent {
            Some(pid) => self.part_frame_matrix(pid, None),
            None => Mat4::IDENTITY,
        };
        let new_parent_frame = match new_parent {
            Some(pid) => self.part_frame_matrix(pid, None),
            None => Mat4::IDENTITY,
        };
        let inverse_new = new_parent_frame.inverse();
        let (rest_offset, rest_rotation) =
            decompose_local_frame(inverse_new * self.part_frame_matrix(child_id, None));

        let mut keyframe_updates = Vec::new();
        for (clip_index, clip) in self.animations.iter().enumerate() {
            let Some(track) = clip.tracks.iter().find(|track| track.part_id == child_id) else {
                continue;
            };
            for (key_index, key) in track.keyframes.iter().enumerate() {
                let world = old_parent_frame
                    * VoxelPart::local_frame_matrix(key.offset, key.rotation_deg);
                let (offset, rotation) = decompose_local_frame(inverse_new * world);
                keyframe_updates.push((clip_index, key_index, offset, rotation));
            }
        }

        let Some(part) = self.parts.iter_mut().find(|part| part.id == child_id) else {
            return false;
        };
        part.parent_id = new_parent;
        part.offset = rest_offset;
        part.rotation_deg = rest_rotation;

        for (clip_index, key_index, offset, rotation) in keyframe_updates {
            if let Some(key) = self.animations[clip_index]
                .tracks
                .iter_mut()
                .find(|track| track.part_id == child_id)
                .and_then(|track| track.keyframes.get_mut(key_index))
            {
                key.offset = offset;
                key.rotation_deg = rotation;
            }
        }
        true
    }

    pub fn add_part(&mut self, name: impl Into<String>, size: [i32; 3], offset: [f32; 3]) -> usize {
        let id = self.next_part_id;
        self.next_part_id += 1;
        let mut part = VoxelPart::new(id, name, size);
        part.offset = offset;
        self.parts.push(part);
        self.active_part_idx = self.parts.len() - 1;
        self.active_part_idx
    }

    pub fn duplicate_active_part(&mut self) -> Option<usize> {
        let id = self.parts.get(self.active_part_idx)?.id;
        self.duplicate_part(id)
    }

    pub fn duplicate_part(&mut self, part_id: u64) -> Option<usize> {
        let src = self.parts.iter().find(|p| p.id == part_id)?.clone();
        let id = self.next_part_id;
        self.next_part_id += 1;
        let mut copy = src;
        copy.id = id;
        copy.name = unique_duplicate_name(&self.parts, &copy.name);
        copy.offset[0] += 2.0;
        self.parts.push(copy);
        self.active_part_idx = self.parts.len() - 1;
        Some(self.active_part_idx)
    }

    pub fn remove_active_part(&mut self) -> bool {
        let Some(id) = self.parts.get(self.active_part_idx).map(|p| p.id) else {
            return false;
        };
        self.remove_part(id)
    }

    pub fn remove_part(&mut self, part_id: u64) -> bool {
        let Some(idx) = self.parts.iter().position(|p| p.id == part_id) else {
            return false;
        };
        if self.parts.len() <= 1 {
            return false;
        }
        let removed_id = self.parts[idx].id;
        let child_ids: Vec<u64> = self
            .parts
            .iter()
            .filter(|p| p.parent_id == Some(removed_id))
            .map(|p| p.id)
            .collect();
        for cid in child_ids {
            self.set_part_parent(cid, None);
        }
        self.parts.remove(idx);
        for clip in &mut self.animations {
            clip.tracks.retain(|t| t.part_id != removed_id);
        }
        if self.active_part_idx == idx {
            self.active_part_idx = self.parts.len() - 1;
        } else if self.active_part_idx > idx {
            self.active_part_idx -= 1;
        }
        true
    }

    pub fn color_rgba(&self, index: u8) -> [u8; 4] {
        self.palette
            .get(index as usize)
            .copied()
            .unwrap_or([255, 0, 255, 255])
    }

    pub fn total_voxels(&self) -> usize {
        self.parts.iter().map(|p| p.voxels.len()).sum()
    }

    pub fn remaining_voxel_budget(&self) -> usize {
        MAX_PROJECT_VOXELS.saturating_sub(self.total_voxels())
    }

    pub fn can_add_voxels(&self, extra: usize) -> bool {
        self.total_voxels().saturating_add(extra) <= MAX_PROJECT_VOXELS
    }

    pub fn scene_bounds_cm(&self) -> Option<(Vec3, Vec3)> {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        let mut any = false;
        for part in &self.parts {
            if !part.visible {
                continue;
            }
            let mat = self.part_world_matrix_cm(part.id, None);
            for x in [0.0, part.size[0] as f32] {
                for y in [0.0, part.size[1] as f32] {
                    for z in [0.0, part.size[2] as f32] {
                        let w = mat.transform_point3(Vec3::new(x, y, z));
                        min = min.min(w);
                        max = max.max(w);
                        any = true;
                    }
                }
            }
        }
        if any { Some((min, max)) } else { None }
    }

    pub fn scene_center(&self) -> Vec3 {
        self.scene_bounds_cm()
            .map(|(min, max)| (min + max) * 0.5)
            .unwrap_or(Vec3::new(0.0, 8.0, 0.0))
    }

    pub fn new_blank_scene() -> Self {
        let palette = Self::default_palette();
        let mut base = VoxelPart::new(1, "Modelo", [32, 32, 32]);
        base.pivot = [16.0, 0.0, 16.0];
        base.offset = [0.0, 0.0, 0.0];
        Self {
            name: "Modelo Voxel Libre".to_string(),
            voxel_size_cm: default_voxel_size_cm(),
            parts: vec![base],
            active_part_idx: 0,
            palette,
            next_part_id: 2,
            animations: vec![AnimationClip::new(1, "Animación 1")],
            active_anim_idx: 0,
            next_anim_id: 2,
        }
    }

    pub fn new_prop() -> Self {
        let palette = Self::default_palette();
        let mut prop = VoxelPart::new(1, "Objeto", [16, 16, 16]);
        prop.pivot = [8.0, 0.0, 8.0];
        prop.offset = [0.0, 0.0, 0.0];
        prop.fill_box([6, 0, 6], [9, 3, 9], 20);
        Self {
            name: "Objeto 16x16x16".to_string(),
            voxel_size_cm: default_voxel_size_cm(),
            parts: vec![prop],
            active_part_idx: 0,
            palette,
            next_part_id: 2,
            animations: vec![AnimationClip::new(1, "Animación 1")],
            active_anim_idx: 0,
            next_anim_id: 2,
        }
    }

    pub fn new_humanoid() -> Self {
        use crate::domain::entities::animation::PartKeyframe;
        use crate::shared::types::Interpolation;

        let palette = Self::default_palette();

        let mut torso = VoxelPart::new(1, "Torso", [10, 12, 6]);
        torso.pivot = [5.0, 0.0, 3.0];
        torso.offset = [0.0, 12.0, 0.0];
        torso.fill_box([1, 0, 1], [8, 11, 4], 35);
        torso.fill_box([1, 0, 1], [8, 1, 4], 14);

        let mut head = VoxelPart::new(2, "Cabeza", [8, 8, 8]);
        head.parent_id = Some(1);
        head.pivot = [4.0, 0.0, 4.0];
        head.offset = [0.0, 12.0, 0.0];
        head.fill_box([0, 0, 0], [7, 7, 7], 10);
        head.fill_box([0, 6, 0], [7, 7, 7], 14);
        head.fill_box([0, 3, 0], [7, 6, 1], 14);
        head.set([2, 3, 7], 7);
        head.set([5, 3, 7], 7);

        let mut arm_l = VoxelPart::new(3, "Brazo Izq", [11, 4, 4]);
        arm_l.parent_id = Some(1);
        arm_l.pivot = [0.0, 2.0, 2.0];
        arm_l.offset = [4.0, 10.0, 0.0];
        arm_l.fill_box([0, 0, 0], [7, 3, 3], 35);
        arm_l.fill_box([8, 0, 0], [10, 3, 3], 10);

        let mut arm_r = VoxelPart::new(4, "Brazo Der", [11, 4, 4]);
        arm_r.parent_id = Some(1);
        arm_r.pivot = [11.0, 2.0, 2.0];
        arm_r.offset = [-4.0, 10.0, 0.0];
        arm_r.fill_box([3, 0, 0], [10, 3, 3], 35);
        arm_r.fill_box([0, 0, 0], [2, 3, 3], 10);

        let mut leg_l = VoxelPart::new(5, "Pierna Izq", [4, 12, 4]);
        leg_l.parent_id = Some(1);
        leg_l.pivot = [2.0, 12.0, 2.0];
        leg_l.offset = [2.0, 0.0, 0.0];
        leg_l.fill_box([0, 3, 0], [3, 11, 3], 37);
        leg_l.fill_box([0, 0, 0], [3, 2, 3], 14);

        let mut leg_r = VoxelPart::new(6, "Pierna Der", [4, 12, 4]);
        leg_r.parent_id = Some(1);
        leg_r.pivot = [2.0, 12.0, 2.0];
        leg_r.offset = [-2.0, 0.0, 0.0];
        leg_r.fill_box([0, 3, 0], [3, 11, 3], 37);
        leg_r.fill_box([0, 0, 0], [3, 2, 3], 14);

        let mut clip = AnimationClip::new(1, "Idle");
        clip.duration = 48;
        clip.track_mut(2).upsert_keyframe(PartKeyframe {
            frame: 0,
            offset: [0.0, 12.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            interp: Interpolation::EaseInOut,
        });
        clip.track_mut(2).upsert_keyframe(PartKeyframe {
            frame: 24,
            offset: [0.0, 12.4, 0.0],
            rotation_deg: [0.0, 8.0, 0.0],
            interp: Interpolation::EaseInOut,
        });
        clip.track_mut(2).upsert_keyframe(PartKeyframe {
            frame: 48,
            offset: [0.0, 12.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            interp: Interpolation::EaseInOut,
        });

        Self {
            name: "Humanoide T-Pose".to_string(),
            voxel_size_cm: default_voxel_size_cm(),
            parts: vec![torso, head, arm_l, arm_r, leg_l, leg_r],
            active_part_idx: 0,
            palette,
            next_part_id: 7,
            animations: vec![clip],
            active_anim_idx: 0,
            next_anim_id: 2,
        }
    }
}

fn decompose_local_frame(matrix: Mat4) -> ([f32; 3], [f32; 3]) {
    let (_, rotation, translation) = matrix.to_scale_rotation_translation();
    let (yaw, pitch, roll) = rotation.to_euler(EulerRot::YXZ);
    (
        [
            (translation.x * 100.0).round() / 100.0,
            (translation.y * 100.0).round() / 100.0,
            (translation.z * 100.0).round() / 100.0,
        ],
        [
            (pitch.to_degrees() * 10.0).round() / 10.0,
            (yaw.to_degrees() * 10.0).round() / 10.0,
            (roll.to_degrees() * 10.0).round() / 10.0,
        ],
    )
}

fn unique_duplicate_name(parts: &[VoxelPart], source_name: &str) -> String {
    let base = format!("{source_name} (copia)");
    if !parts.iter().any(|part| part.name == base) {
        return base;
    }
    let mut index = 2u32;
    loop {
        let candidate = format!("{source_name} (copia {index})");
        if !parts.iter().any(|part| part.name == candidate) {
            return candidate;
        }
        index = index.saturating_add(1);
        if index == u32::MAX {
            return format!("{source_name} (copia {})", parts.len() + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::types::Interpolation;

    #[test]
    fn shift_roundtrip_preserves_voxels() {
        let mut part = VoxelPart::new(1, "Pieza", [4, 4, 4]);
        part.set([0, 0, 0], 3);
        part.set([1, 2, 3], 5);
        assert!(part.shift_voxels([1, 0, 0]));
        assert!(part.shift_voxels([-1, 0, 0]));
        assert_eq!(part.get([0, 0, 0]), 3);
        assert_eq!(part.get([1, 2, 3]), 5);
        assert!(part.voxels.keys().all(|pos| part.in_bounds(*pos)));
    }

    #[test]
    fn shift_negative_from_origin_stays_inside() {
        let mut part = VoxelPart::new(1, "Pieza", [4, 4, 4]);
        part.set([0, 1, 0], 7);
        assert!(part.shift_voxels([-1, 0, 0]));
        assert_eq!(part.voxels.len(), 1);
        assert!(part.voxels.keys().all(|pos| part.in_bounds(*pos)));
        assert_eq!(part.get([0, 1, 0]), 7);
    }

    #[test]
    fn volume_cannot_shrink_below_content() {
        let mut part = VoxelPart::new(1, "Pieza", [8, 8, 8]);
        part.set([5, 1, 2], 4);
        part.size = [2, 2, 2];
        assert!(part.clamp_size_to_content());
        assert!(part.voxels.keys().all(|pos| part.in_bounds(*pos)));
        assert_eq!(part.size, [6, 2, 3]);
    }

    #[test]
    fn duplicate_names_stay_unique() {
        let mut project = VoxelProject::new_blank_scene();
        let id = project.parts[0].id;
        let first = project.duplicate_part(id).unwrap();
        let second = project.duplicate_part(id).unwrap();
        assert_ne!(
            project.parts[first].name,
            project.parts[second].name
        );
    }

    #[test]
    fn reparent_keeps_keyframe_world_pose() {
        let mut project = VoxelProject::new_blank_scene();
        let root = project.parts[0].id;
        let parent = project.add_part("Padre", [4, 4, 4], [10.0, 0.0, 0.0]);
        let parent_id = project.parts[parent].id;
        let child = project.add_part("Hijo", [4, 4, 4], [0.0, 3.0, 0.0]);
        let child_id = project.parts[child].id;
        assert!(project.set_part_parent(child_id, Some(parent_id)));
        project.animations[0].set_part_keyframe(
            child_id,
            10,
            [0.0, 3.0, 2.0],
            [0.0, 20.0, 0.0],
            Interpolation::Linear,
        );
        let before = project.part_world_matrix(child_id, Some((&project.animations[0], 10.0)));
        assert!(project.set_part_parent(child_id, Some(root)));
        let after = project.part_world_matrix(child_id, Some((&project.animations[0], 10.0)));
        let max_delta = (before - after)
            .to_cols_array()
            .into_iter()
            .map(f32::abs)
            .fold(0.0, f32::max);
        assert!(max_delta < 0.05, "world pose changed by {max_delta}");
    }
}
