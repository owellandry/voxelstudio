use crate::shared::types::VoxelCoord;
use glam::Mat4;

pub struct RenderOverlayState {
    pub show_grid: bool,
    pub show_axes: bool,
    pub show_voxel_edges: bool,
    pub show_part_bounds: bool,
    pub focus_active_part: bool,
    pub pose_frame: Option<f32>,
    pub hover_box: Option<(Mat4, [f32; 4], Vec<VoxelCoord>)>,
    pub box_drag_preview: Option<(Mat4, VoxelCoord, VoxelCoord, [f32; 4])>,
}
