use crate::application::studio_service::StudioService;
use crate::shared::types::{Interpolation, StudioMode};
use std::time::Instant;

pub struct AnimationService {
    pub playing: bool,
    pub frame: f32,
    pub last_tick: Option<Instant>,
    pub auto_key: bool,
    pub default_interp: Interpolation,
}

impl Default for AnimationService {
    fn default() -> Self {
        Self {
            playing: false,
            frame: 0.0,
            last_tick: None,
            auto_key: true,
            default_interp: Interpolation::EaseInOut,
        }
    }
}

impl AnimationService {
    pub fn current_frame_u32(&self) -> u32 {
        self.frame.round().max(0.0) as u32
    }

    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.last_tick = Some(Instant::now());
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.frame = 0.0;
    }

    pub fn tick(&mut self, mode: StudioMode, studio: &StudioService) -> bool {
        if mode != StudioMode::Animation || !self.playing {
            self.last_tick = None;
            return false;
        }
        let now = Instant::now();
        let dt = self
            .last_tick
            .map(|prev| now.duration_since(prev).as_secs_f32())
            .unwrap_or(0.0)
            .min(0.1);
        self.last_tick = Some(now);

        if let Some(clip) = studio.project.active_animation() {
            let dur = clip.duration.max(1) as f32;
            self.frame += dt * clip.fps.max(1.0);
            if self.frame >= dur {
                if clip.looping {
                    self.frame %= dur;
                } else {
                    self.frame = dur;
                    self.playing = false;
                }
            }
        }
        true
    }

    pub fn insert_active_keyframe(&mut self, studio: &mut StudioService) -> bool {
        let Some(part) = studio.project.active_part().cloned() else {
            return false;
        };
        let frame = self.current_frame_u32();
        let frame_f = self.frame;
        let (off, rot) = if let Some(clip) = studio.project.active_animation() {
            clip.evaluate_part(&part, frame_f)
        } else {
            (part.offset, part.rotation_deg)
        };
        let interp = self.default_interp;
        studio.push_undo();
        if let Some(clip) = studio.project.active_animation_mut() {
            clip.set_part_keyframe(part.id, frame, off, rot, interp);
            let frame_str = frame.to_string();
            studio.status_msg = studio.i18n.tf(
                "status.keyframe_saved",
                &[("part", &part.name), ("frame", &frame_str)],
            );
            true
        } else {
            studio.cancel_undo();
            false
        }
    }

    pub fn delete_active_keyframe(&mut self, studio: &mut StudioService) -> bool {
        let Some(part_id) = studio.project.active_part().map(|p| p.id) else {
            return false;
        };
        let frame = self.current_frame_u32();
        studio.push_undo();
        let removed = studio
            .project
            .active_animation_mut()
            .is_some_and(|c| c.remove_part_keyframe(part_id, frame));
        if removed {
            let frame_str = frame.to_string();
            studio.status_msg = studio
                .i18n
                .tf("status.keyframe_removed", &[("frame", &frame_str)]);
            true
        } else {
            studio.cancel_undo();
            false
        }
    }
}
