use crate::shared::i18n::I18n;
use serde::{Deserialize, Serialize};

pub type VoxelCoord = [i32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioMode {
    Modeling,
    Rig,
    Animation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Add,
    Erase,
    Paint,
    Fill,
    BoxAdd,
    BoxErase,
    Eyedropper,
}

impl ToolKind {
    pub fn label_key(self) -> &'static str {
        match self {
            ToolKind::Add => "tool.add.label",
            ToolKind::Erase => "tool.erase.label",
            ToolKind::Paint => "tool.paint.label",
            ToolKind::Fill => "tool.fill.label",
            ToolKind::BoxAdd => "tool.box_add.label",
            ToolKind::BoxErase => "tool.box_erase.label",
            ToolKind::Eyedropper => "tool.eyedropper.label",
        }
    }

    pub fn short_desc_key(self) -> &'static str {
        match self {
            ToolKind::Add => "tool.add.desc",
            ToolKind::Erase => "tool.erase.desc",
            ToolKind::Paint => "tool.paint.desc",
            ToolKind::Fill => "tool.fill.desc",
            ToolKind::BoxAdd => "tool.box_add.desc",
            ToolKind::BoxErase => "tool.box_erase.desc",
            ToolKind::Eyedropper => "tool.eyedropper.desc",
        }
    }

    pub fn label(self, i18n: &I18n) -> &str {
        i18n.t(self.label_key())
    }

    pub fn short_desc(self, i18n: &I18n) -> &str {
        i18n.t(self.short_desc_key())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MirrorAxes {
    pub x: bool,
    pub y: bool,
    pub z: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interpolation {
    Linear,
    EaseInOut,
    Step,
}

impl Interpolation {
    pub fn label_key(self) -> &'static str {
        match self {
            Interpolation::Linear => "interp.linear",
            Interpolation::EaseInOut => "interp.ease_in_out",
            Interpolation::Step => "interp.step",
        }
    }

    pub fn label(self, i18n: &I18n) -> &str {
        i18n.t(self.label_key())
    }
}
