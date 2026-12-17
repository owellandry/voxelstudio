use crate::domain::entities::animation::AnimationClip;
use crate::shared::types::VoxelCoord;
use glam::{EulerRot, Mat4, Vec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;

pub const MAX_PART_SIZE: i32 = i16::MAX as i32 + 1;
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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
                shifted_voxels.insert([x + shift[0], y + shift[1], z + shift[2]], color);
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

    pub fn shift_voxels(&mut self, delta: [i32; 3]) {
        let mut next = HashMap::with_capacity(self.voxels.len());
        for (&[x, y, z], &c) in &self.voxels {
            let np = [x + delta[0], y + delta[1], z + delta[2]];
            if self.in_bounds(np) {
                next.insert(np, c);
            }
        }
        self.voxels = next;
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
                dirs.iter()
                    .all(|&[dx, dy, dz]| self.get([x + dx, y + dy, z + dz]) != 0)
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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
                    let target = [x / factor, y / factor, z / factor];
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
            if pid == child_id || self.is_descendant(pid, child_id) {
                return false;
            }
        }
        let old_world_frame = self.part_frame_matrix(child_id, None);
        let new_parent_frame = match new_parent {
            Some(pid) => self.part_frame_matrix(pid, None),
            None => Mat4::IDENTITY,
        };
        let local_mat = new_parent_frame.inverse() * old_world_frame;
        let (_, q, trans) = local_mat.to_scale_rotation_translation();
        let (ry, rx, rz) = q.to_euler(EulerRot::YXZ);

        if let Some(part) = self.parts.iter_mut().find(|p| p.id == child_id) {
            part.parent_id = new_parent;
            part.offset = [
                (trans.x * 100.0).round() / 100.0,
                (trans.y * 100.0).round() / 100.0,
                (trans.z * 100.0).round() / 100.0,
            ];
            part.rotation_deg = [
                (rx.to_degrees() * 10.0).round() / 10.0,
                (ry.to_degrees() * 10.0).round() / 10.0,
                (rz.to_degrees() * 10.0).round() / 10.0,
            ];
            true
        } else {
            false
        }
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
        copy.name = format!("{} (copia)", copy.name);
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
}
