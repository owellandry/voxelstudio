use crate::domain::entities::voxel::VoxelPart;
use crate::shared::types::Interpolation;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartKeyframe {
    pub frame: u32,
    pub offset: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub interp: Interpolation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartTrack {
    pub part_id: u64,
    pub keyframes: Vec<PartKeyframe>,
}

impl PartTrack {
    pub fn new(part_id: u64) -> Self {
        Self {
            part_id,
            keyframes: Vec::new(),
        }
    }

    pub fn upsert_keyframe(&mut self, kf: PartKeyframe) {
        if let Some(existing) = self.keyframes.iter_mut().find(|k| k.frame == kf.frame) {
            *existing = kf;
        } else {
            self.keyframes.push(kf);
            self.keyframes.sort_by_key(|k| k.frame);
        }
    }

    pub fn remove_keyframe(&mut self, frame: u32) -> bool {
        let len_before = self.keyframes.len();
        self.keyframes.retain(|k| k.frame != frame);
        self.keyframes.len() != len_before
    }

    pub fn has_keyframe(&self, frame: u32) -> bool {
        self.keyframes.iter().any(|k| k.frame == frame)
    }

    pub fn keyframe_at_mut(&mut self, frame: u32) -> Option<&mut PartKeyframe> {
        self.keyframes.iter_mut().find(|k| k.frame == frame)
    }

    pub fn evaluate(&self, frame_f: f32, rest: &VoxelPart) -> ([f32; 3], [f32; 3]) {
        if self.keyframes.is_empty() {
            return (rest.offset, rest.rotation_deg);
        }
        if self.keyframes.len() == 1 || frame_f <= self.keyframes[0].frame as f32 {
            let k = &self.keyframes[0];
            return (k.offset, k.rotation_deg);
        }
        let last = self.keyframes.last().unwrap();
        if frame_f >= last.frame as f32 {
            return (last.offset, last.rotation_deg);
        }

        let idx = self
            .keyframes
            .partition_point(|k| (k.frame as f32) <= frame_f);
        let a = &self.keyframes[idx.saturating_sub(1)];
        let b = &self.keyframes[idx];

        let span = (b.frame - a.frame).max(1) as f32;
        let raw_t = ((frame_f - a.frame as f32) / span).clamp(0.0, 1.0);

        let t = match a.interp {
            Interpolation::Step => 0.0,
            Interpolation::Linear => raw_t,
            Interpolation::EaseInOut => raw_t * raw_t * (3.0 - 2.0 * raw_t),
        };

        if t <= 0.0 {
            return (a.offset, a.rotation_deg);
        }
        if t >= 1.0 {
            return (b.offset, b.rotation_deg);
        }

        let pos = Vec3::from(a.offset).lerp(Vec3::from(b.offset), t);
        let qa = euler_deg_to_quat(a.rotation_deg);
        let qb = euler_deg_to_quat(b.rotation_deg);
        let q = qa.slerp(qb, t);
        let rot_deg = quat_to_euler_deg(q);

        (pos.to_array(), rot_deg)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationClip {
    pub id: u64,
    pub name: String,
    pub fps: f32,
    pub duration: u32,
    pub looping: bool,
    pub tracks: Vec<PartTrack>,
}

impl AnimationClip {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            fps: 24.0,
            duration: 48,
            looping: true,
            tracks: Vec::new(),
        }
    }

    pub fn track(&self, part_id: u64) -> Option<&PartTrack> {
        self.tracks.iter().find(|t| t.part_id == part_id)
    }

    pub fn track_mut(&mut self, part_id: u64) -> &mut PartTrack {
        if let Some(pos) = self.tracks.iter().position(|t| t.part_id == part_id) {
            &mut self.tracks[pos]
        } else {
            self.tracks.push(PartTrack::new(part_id));
            self.tracks.last_mut().unwrap()
        }
    }

    pub fn evaluate_part(&self, part: &VoxelPart, frame_f: f32) -> ([f32; 3], [f32; 3]) {
        if let Some(track) = self.track(part.id) {
            track.evaluate(frame_f, part)
        } else {
            (part.offset, part.rotation_deg)
        }
    }

    pub fn set_part_keyframe(
        &mut self,
        part_id: u64,
        frame: u32,
        offset: [f32; 3],
        rotation_deg: [f32; 3],
        interp: Interpolation,
    ) {
        let track = self.track_mut(part_id);
        track.upsert_keyframe(PartKeyframe {
            frame,
            offset,
            rotation_deg,
            interp,
        });
    }

    pub fn remove_part_keyframe(&mut self, part_id: u64, frame: u32) -> bool {
        if let Some(track) = self.tracks.iter_mut().find(|t| t.part_id == part_id) {
            track.remove_keyframe(frame)
        } else {
            false
        }
    }
}

#[inline]
pub fn euler_deg_to_quat(deg: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        deg[1].to_radians(),
        deg[0].to_radians(),
        deg[2].to_radians(),
    )
}

#[inline]
pub fn quat_to_euler_deg(q: Quat) -> [f32; 3] {
    let (ry, rx, rz) = q.to_euler(EulerRot::YXZ);
    [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()]
}
