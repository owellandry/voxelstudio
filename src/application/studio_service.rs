use crate::domain::entities::voxel::{MAX_PROJECT_VOXELS, VoxelProject};
use crate::domain::ports::project_repository::ProjectRepositoryPort;
use crate::domain::services::raycaster::RaycastHit;
use crate::domain::services::sculpt_ops::{
    MAX_BOX_VOXELS, apply_box, apply_brush, apply_brush_collect, apply_flood_fill,
    estimate_box_voxels,
};
use crate::routes::public::{PublicRoutes, TemplateId};
use crate::shared::i18n::I18n;
use crate::shared::types::{MirrorAxes, ToolKind, VoxelCoord};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

struct PendingCancel {
    redo: Vec<VoxelProject>,
    dirty: bool,
}

pub struct StudioService {
    pub project: VoxelProject,
    pub current_file: Option<PathBuf>,
    pub dirty: bool,
    pub undo_stack: Vec<VoxelProject>,
    pub redo_stack: Vec<VoxelProject>,
    pub tool: ToolKind,
    pub brush_size: i32,
    pub selected_color: u8,
    pub mirror: MirrorAxes,
    pub box_drag_start: Option<(VoxelCoord, ToolKind)>,
    pub stroke_active: bool,
    pub stroke_touched: HashSet<VoxelCoord>,
    pub status_msg: String,
    pub i18n: I18n,
    pub public_routes: PublicRoutes,
    gesture_before: Option<VoxelProject>,
    gesture_owner: Option<&'static str>,
    pending_cancel: Option<PendingCancel>,
    repo: Box<dyn ProjectRepositoryPort>,
}

impl StudioService {
    pub fn new(public_routes: PublicRoutes, repo: Box<dyn ProjectRepositoryPort>) -> Self {
        let project = VoxelProject::new_blank_scene();
        let i18n = I18n::load();
        let status_msg = i18n.t("status.ready_blank").to_string();

        Self {
            project,
            current_file: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            tool: ToolKind::Add,
            brush_size: 1,
            selected_color: 35,
            mirror: MirrorAxes::default(),
            box_drag_start: None,
            stroke_active: false,
            stroke_touched: HashSet::new(),
            status_msg,
            i18n,
            public_routes,
            gesture_before: None,
            gesture_owner: None,
            pending_cancel: None,
            repo,
        }
    }

    fn max_undo_entries(&self) -> usize {
        let total = self.project.total_voxels();
        if total > 500_000 {
            10
        } else if total > 100_000 {
            25
        } else {
            60
        }
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.project.clone());
        let cap = self.max_undo_entries();
        while self.undo_stack.len() > cap {
            self.undo_stack.remove(0);
        }
        self.pending_cancel = Some(PendingCancel {
            redo: std::mem::take(&mut self.redo_stack),
            dirty: self.dirty,
        });
        self.dirty = true;
    }

    /// Drops the undo entry created by the last `push_undo` and restores redo.
    pub fn cancel_undo(&mut self) {
        self.undo_stack.pop();
        self.restore_pending_cancel();
    }

    /// Restores the project and the redo stack from the last `push_undo`.
    pub fn rollback_undo(&mut self) {
        if let Some(previous) = self.undo_stack.pop() {
            self.project = previous;
        }
        self.restore_pending_cancel();
    }

    fn restore_pending_cancel(&mut self) {
        if let Some(saved) = self.pending_cancel.take() {
            self.redo_stack = saved.redo;
            self.dirty = saved.dirty;
        }
    }

    pub fn gesture_is_idle(&self) -> bool {
        self.gesture_owner.is_none()
    }

    /// Snapshots the project once for a continuous edit such as a drag.
    pub fn begin_gesture_named(&mut self, owner: &'static str) {
        if self.gesture_owner.is_some() {
            return;
        }
        self.gesture_before = Some(self.project.clone());
        self.gesture_owner = Some(owner);
    }

    /// Commits one undo step when the gesture changed the project.
    pub fn end_gesture_named(&mut self, owner: &'static str) -> bool {
        if self.gesture_owner != Some(owner) {
            return false;
        }
        self.gesture_owner = None;
        let Some(before) = self.gesture_before.take() else {
            return false;
        };
        if self.project == before {
            return false;
        }
        let current = std::mem::replace(&mut self.project, before);
        self.push_undo();
        self.project = current;
        true
    }

    pub fn reset_interaction_state(&mut self) {
        self.end_gesture_named("stroke");
        self.box_drag_start = None;
        self.stroke_active = false;
        self.stroke_touched.clear();
    }

    pub fn undo(&mut self) -> bool {
        self.gesture_before = None;
        self.gesture_owner = None;
        self.pending_cancel = None;
        self.box_drag_start = None;
        self.stroke_active = false;
        self.stroke_touched.clear();
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.project.clone());
            let cap = self.max_undo_entries();
            while self.redo_stack.len() > cap {
                self.redo_stack.remove(0);
            }
            self.project = prev;
            self.status_msg = self.i18n.t("status.undo_applied").to_string();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        self.gesture_before = None;
        self.gesture_owner = None;
        self.pending_cancel = None;
        self.box_drag_start = None;
        self.stroke_active = false;
        self.stroke_touched.clear();
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.project.clone());
            let cap = self.max_undo_entries();
            while self.undo_stack.len() > cap {
                self.undo_stack.remove(0);
            }
            self.project = next;
            self.status_msg = self.i18n.t("status.redo_applied").to_string();
            true
        } else {
            false
        }
    }

    pub fn replace_project(&mut self, project: VoxelProject, file: Option<PathBuf>, msg: String) {
        self.project = project;
        self.current_file = file;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.gesture_before = None;
        self.gesture_owner = None;
        self.pending_cancel = None;
        self.box_drag_start = None;
        self.stroke_active = false;
        self.stroke_touched.clear();
        self.status_msg = msg;
    }

    pub fn load_template(&mut self, id: TemplateId) -> Result<(), String> {
        match id {
            TemplateId::HumanoidVxls => {
                if self.public_routes.humanoid_template.exists() {
                    let p = self.repo.load_vxls(&self.public_routes.humanoid_template)?;
                    let path_str = self.public_routes.humanoid_template.display().to_string();
                    let msg = self.i18n.tf("status.template_imported", &[("path", &path_str)]);
                    self.replace_project(p, None, msg);
                } else {
                    let msg = self.i18n.t("status.template_humanoid").to_string();
                    self.replace_project(VoxelProject::new_humanoid(), None, msg);
                }
                Ok(())
            }
            TemplateId::BlankScene => {
                let msg = self.i18n.t("status.template_blank").to_string();
                self.replace_project(VoxelProject::new_blank_scene(), None, msg);
                Ok(())
            }
            TemplateId::SmallProp => {
                let msg = self.i18n.t("status.template_prop").to_string();
                self.replace_project(VoxelProject::new_prop(), None, msg);
                Ok(())
            }
        }
    }

    pub fn open_project(&mut self, path: &Path) -> Result<(), String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let proj = match ext.as_str() {
            "vxls" => self.repo.load_vxls(path)?,
            "vxst" => self.repo.load_vxst(path)?,
            "vox" => self.repo.import_vox(path)?,
            _ => return Err(self.i18n.tf("error.unsupported_ext", &[("ext", &ext)])),
        };
        let file = if ext == "vxls" || ext == "vxst" {
            Some(path.to_path_buf())
        } else {
            None
        };
        let path_str = path.display().to_string();
        let msg = self.i18n.tf("status.opened", &[("path", &path_str)]);
        self.replace_project(proj, file, msg);
        Ok(())
    }

    pub fn save_project(&mut self, path: &Path) -> Result<(), String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let path_str = path.display().to_string();
        if ext == "vxst" {
            self.repo.save_vxst(path, &self.project)?;
            self.status_msg = self.i18n.tf("status.saved_vxst", &[("path", &path_str)]);
        } else {
            self.repo.save_vxls(path, &self.project)?;
            self.status_msg = self.i18n.tf("status.saved_vxls", &[("path", &path_str)]);
        }
        self.current_file = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    pub fn export_obj_mtl(&mut self, path: &Path) -> Result<(), String> {
        self.repo.export_obj_mtl(path, &self.project)?;
        let path_str = path.display().to_string();
        self.status_msg = self.i18n.tf("status.exported_obj", &[("path", &path_str)]);
        Ok(())
    }

    pub fn export_ply(&mut self, path: &Path) -> Result<(), String> {
        self.repo.export_ply(path, &self.project)?;
        let path_str = path.display().to_string();
        self.status_msg = self.i18n.tf("status.exported_ply", &[("path", &path_str)]);
        Ok(())
    }

    pub fn export_vox(&mut self, path: &Path) -> Result<(), String> {
        self.repo.export_vox(path, &self.project)?;
        let path_str = path.display().to_string();
        self.status_msg = self.i18n.tf("status.exported_vox", &[("path", &path_str)]);
        Ok(())
    }

    /// Returns `Some(modified_part_id)` if geometry changed.
    pub fn apply_point_tool(&mut self, tool: ToolKind, hit: RaycastHit) -> Option<u64> {
        if hit.part_idx != self.project.active_part_idx {
            return None;
        }
        let brush_size = self.brush_size;
        let selected_color = self.selected_color;
        let mirror = self.mirror;

        let remaining_budget = self.project.remaining_voxel_budget();
        let active_idx = self.project.active_part_idx;
        let Some(part) = self.project.parts.get_mut(active_idx) else {
            return None;
        };
        if part.locked {
            return None;
        }

        match tool {
            ToolKind::Add => {
                if !hit.hit_floor && self.stroke_touched.contains(&hit.hit_voxel) {
                    return None;
                }
                let r = (brush_size - 1).clamp(0, 63);
                let max_brush_add = ((2 * r + 1) as usize).pow(3) * 8;
                if remaining_budget == 0 || (remaining_budget < max_brush_add && r > 1) {
                    let max_str = MAX_PROJECT_VOXELS.to_string();
                    self.status_msg = self
                        .i18n
                        .tf("status.global_limit_reached", &[("max", &max_str)]);
                    return None;
                }
                let target = hit.place_voxel;
                let before_size = part.size;
                let (changed, shift, touched) =
                    apply_brush_collect(part, target, selected_color, brush_size, false, mirror);
                if changed {
                    let part_id = part.id;
                    let expanded = part.size != before_size;
                    if shift != [0; 3] && !self.stroke_touched.is_empty() {
                        self.stroke_touched = self
                            .stroke_touched
                            .iter()
                            .filter_map(|&p| {
                                Some([
                                    p[0].checked_add(shift[0])?,
                                    p[1].checked_add(shift[1])?,
                                    p[2].checked_add(shift[2])?,
                                ])
                            })
                            .collect();
                    }
                    self.stroke_touched.extend(touched);
                    if expanded {
                        self.status_msg = self.i18n.t("status.auto_expanded").to_string();
                    }
                    return Some(part_id);
                }
                None
            }
            ToolKind::Erase => {
                if hit.hit_floor {
                    return None;
                }
                if apply_brush(part, hit.hit_voxel, 0, brush_size, false, mirror) {
                    Some(part.id)
                } else {
                    None
                }
            }
            ToolKind::Paint => {
                if hit.hit_floor {
                    return None;
                }
                if apply_brush(
                    part,
                    hit.hit_voxel,
                    selected_color,
                    brush_size,
                    true,
                    mirror,
                ) {
                    Some(part.id)
                } else {
                    None
                }
            }
            ToolKind::Fill => {
                if hit.hit_floor {
                    return None;
                }
                if apply_flood_fill(part, hit.hit_voxel, selected_color, mirror) {
                    Some(part.id)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn apply_box_tool(&mut self, start: VoxelCoord, end: VoxelCoord, add: bool) -> Option<u64> {
        let color = if add { self.selected_color } else { 0 };
        let mirror = self.mirror;
        if add {
            let estimate = estimate_box_voxels(start, end, mirror);
            if estimate <= 0 || estimate > MAX_BOX_VOXELS {
                let max_str = MAX_BOX_VOXELS.to_string();
                self.status_msg = self
                    .i18n
                    .tf("status.box_limit_exceeded", &[("max", &max_str)]);
                return None;
            }
            if !self.project.can_add_voxels(estimate as usize) {
                let max_str = MAX_PROJECT_VOXELS.to_string();
                self.status_msg = self
                    .i18n
                    .tf("status.box_global_limit", &[("max", &max_str)]);
                return None;
            }
        }
        self.push_undo();
        let Some(part) = self.project.active_part_mut() else {
            self.rollback_undo();
            return None;
        };
        let before_size = part.size;
        if !part.locked && apply_box(part, start, end, color, mirror) {
            let part_id = part.id;
            if part.size != before_size {
                self.status_msg = self.i18n.t("status.auto_expanded").to_string();
            }
            Some(part_id)
        } else {
            self.rollback_undo();
            None
        }
    }
}
