use crate::application::animation_service::AnimationService;
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::VoxelProject;
use crate::domain::ports::viewport_renderer::RenderOverlayState;
use crate::domain::services::raycaster::RaycastHit;
use crate::infrastructure::gl_renderer::GlVoxelRenderer;
use crate::routes::KernelBootContext;
use crate::routes::public::TemplateId;
use crate::shared::theme::{self, ACCENT_BLUE, BG_ELEVATED, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::{StudioMode, ToolKind};
use crate::ui::{outliner_panel, timeline_panel, tools_panel, top_bar, viewport_view};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use glam::{Mat4, Vec3};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
struct CameraGoal {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    goal: Option<CameraGoal>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 14.0, 0.0),
            yaw: 0.55,
            pitch: 0.28,
            distance: 46.0,
            goal: None,
        }
    }
}

impl OrbitCamera {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();
        let offset = Vec3::new(
            self.distance * cp * sy,
            self.distance * sp,
            self.distance * cp * cy,
        );
        self.target + offset
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.goal = None;
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.52, 1.52);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.goal = None;
        let eye = self.eye();
        let forward = (self.target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let scale = self.distance * 0.0014;
        self.target -= right * (dx * scale);
        self.target += up * (dy * scale);
    }

    pub fn zoom(&mut self, scroll_delta: f32) {
        self.goal = None;
        let factor = (1.0 - scroll_delta * 0.0012).clamp(0.75, 1.35);
        self.distance = (self.distance * factor).clamp(0.5, 100_000.0);
    }

    pub fn animate_to(&mut self, target: Vec3, yaw: f32, pitch: f32, distance: f32) {
        self.goal = Some(CameraGoal {
            target,
            yaw,
            pitch,
            distance,
        });
    }

    pub fn frame_project(&mut self, project: &VoxelProject) {
        self.frame_project_at(project, self.yaw, self.pitch);
    }

    pub fn frame_project_at(&mut self, project: &VoxelProject, yaw: f32, pitch: f32) {
        let distance = project
            .scene_bounds_cm()
            .map(|(min, max)| {
                let extent = max - min;
                extent.x.max(extent.y).max(extent.z) * 1.4
            })
            .unwrap_or(44.0)
            .max(5.0);
        self.animate_to(project.scene_center(), yaw, pitch, distance);
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        let Some(goal) = self.goal else {
            return;
        };
        let t = 0.20;
        self.target = self.target.lerp(goal.target, t);

        let mut dyaw = (goal.yaw - self.yaw) % std::f32::consts::TAU;
        if dyaw > std::f32::consts::PI {
            dyaw -= std::f32::consts::TAU;
        } else if dyaw < -std::f32::consts::PI {
            dyaw += std::f32::consts::TAU;
        }
        self.yaw += dyaw * t;
        self.pitch += (goal.pitch - self.pitch) * t;
        self.distance += (goal.distance - self.distance) * t;

        if self.target.distance(goal.target) < 0.02
            && dyaw.abs() < 0.003
            && (goal.pitch - self.pitch).abs() < 0.003
            && (goal.distance - self.distance).abs() < 0.05
        {
            self.target = goal.target;
            self.yaw = goal.yaw;
            self.pitch = goal.pitch;
            self.distance = goal.distance;
            self.goal = None;
        } else {
            ctx.request_repaint();
        }
    }
}

pub struct SharedGpuState {
    pub renderer: Option<GlVoxelRenderer>,
    pub project_snapshot: VoxelProject,
    pub view_proj: Mat4,
    pub camera_pos: Vec3,
    pub overlay: RenderOverlayState,
}

pub struct VoxelStudioApp {
    pub studio: StudioService,
    pub anim: AnimationService,
    pub camera: OrbitCamera,
    pub mode: StudioMode,
    pub show_grid: bool,
    pub show_axes: bool,
    pub show_voxel_edges: bool,
    pub show_part_bounds: bool,
    pub focus_active_part: bool,
    pub hover_hit: Option<RaycastHit>,
    pub settings_open: bool,
    pub new_lang_code: String,
    pub new_lang_name: String,
    pub new_lang_base: String,
    pub settings_feedback: Option<(bool, String)>,
    oem102_was_down: bool,
    unsaved_prompt: Option<UnsavedAction>,
    allow_close: bool,
    pub shared_gpu: Arc<Mutex<SharedGpuState>>,
}

#[derive(Clone, Copy)]
enum UnsavedAction {
    Close,
    Open,
    Template(TemplateId),
}

impl VoxelStudioApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        boot: KernelBootContext,
        initial_project: Option<std::path::PathBuf>,
    ) -> Self {
        theme::apply_studio_theme(&cc.egui_ctx);

        let studio = StudioService::new(boot.public_routes, boot.repository);
        let renderer = cc.gl.as_ref().and_then(|gl| GlVoxelRenderer::new(gl).ok());

        let mut camera = OrbitCamera::default();
        camera.target = studio.project.scene_center();

        let shared_gpu = Arc::new(Mutex::new(SharedGpuState {
            renderer,
            project_snapshot: studio.project.clone(),
            view_proj: Mat4::IDENTITY,
            camera_pos: camera.eye(),
            overlay: RenderOverlayState {
                show_grid: true,
                show_axes: true,
                show_voxel_edges: true,
                show_part_bounds: false,
                focus_active_part: false,
                pose_frame: None,
                hover_box: None,
                box_drag_preview: None,
            },
        }));

        let initial_base = studio.i18n.current_lang.clone();
        let mut app = Self {
            studio,
            anim: AnimationService::default(),
            camera,
            mode: StudioMode::Modeling,
            show_grid: true,
            show_axes: true,
            show_voxel_edges: true,
            show_part_bounds: false,
            focus_active_part: false,
            hover_hit: None,
            settings_open: false,
            new_lang_code: String::new(),
            new_lang_name: String::new(),
            new_lang_base: initial_base,
            settings_feedback: None,
            oem102_was_down: false,
            unsaved_prompt: None,
            allow_close: false,
            shared_gpu,
        };
        if let Some(path) = initial_project {
            if let Err(error) = app.studio.open_project(&path) {
                app.studio.status_msg = error;
            } else {
                app.camera.frame_project(&app.studio.project);
                app.sync_gpu_all();
            }
        }
        app
    }

    pub fn sync_gpu_part(&mut self, part_id: u64) {
        let mut gpu = self
            .shared_gpu
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        gpu.project_snapshot = self.studio.project.clone();
        if let Some(r) = gpu.renderer.as_mut() {
            r.mark_part_dirty(part_id);
        }
    }

    pub fn sync_gpu_all(&mut self) {
        let mut gpu = self
            .shared_gpu
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        gpu.project_snapshot = self.studio.project.clone();
        if let Some(r) = gpu.renderer.as_mut() {
            r.mark_all_dirty();
        }
    }

    pub fn sync_gpu_transforms_and_anim(&mut self) {
        let mut gpu = self
            .shared_gpu
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (dst, src) in gpu
            .project_snapshot
            .parts
            .iter_mut()
            .zip(self.studio.project.parts.iter())
        {
            dst.parent_id = src.parent_id;
            dst.visible = src.visible;
            dst.offset = src.offset;
            dst.pivot = src.pivot;
            dst.rotation_deg = src.rotation_deg;
            dst.size = src.size;
        }
        gpu.project_snapshot.active_part_idx = self.studio.project.active_part_idx;
        gpu.project_snapshot.animations = self.studio.project.animations.clone();
        gpu.project_snapshot.active_anim_idx = self.studio.project.active_anim_idx;
        gpu.project_snapshot.voxel_size_cm = self.studio.project.voxel_size_cm;
    }

    pub fn change_language(&mut self, code: &str) {
        if self.studio.i18n.set_language(code) {
            let lang_label = self.studio.i18n.current_language_label();
            self.studio.status_msg = self
                .studio
                .i18n
                .tf("status.language_changed", &[("lang", &lang_label)]);
        }
    }

    pub fn reload_translations(&mut self) {
        self.studio.i18n.reload();
        let lang_label = self.studio.i18n.current_language_label();
        let msg = self
            .studio
            .i18n
            .tf("status.translations_reloaded", &[("lang", &lang_label)]);
        self.studio.status_msg = msg.clone();
        self.settings_feedback = Some((true, msg));
    }

    pub fn undo(&mut self) {
        if self.studio.undo() {
            self.sync_gpu_all();
        }
    }

    pub fn redo(&mut self) {
        if self.studio.redo() {
            self.sync_gpu_all();
        }
    }

    pub fn request_template(&mut self, id: TemplateId) {
        if self.studio.dirty {
            self.unsaved_prompt = Some(UnsavedAction::Template(id));
        } else {
            self.load_template(id);
        }
    }

    pub fn request_open_project(&mut self) {
        if self.studio.dirty {
            self.unsaved_prompt = Some(UnsavedAction::Open);
        } else {
            self.open_project_dialog();
        }
    }

    pub fn load_template(&mut self, id: TemplateId) {
        match self.studio.load_template(id) {
            Ok(()) => {
                self.anim.stop();
                self.hover_hit = None;
                self.camera.frame_project(&self.studio.project);
                self.sync_gpu_all();
            }
            Err(e) => self.studio.status_msg = e,
        }
    }

    pub fn open_project_dialog(&mut self) {
        let filter_label = self.studio.i18n.t("file.filter_all").to_string();
        let mut dlg = rfd::FileDialog::new().add_filter(&filter_label, &["vxls", "vxst", "vox"]);
        if self.studio.public_routes.templates_dir.exists() {
            dlg = dlg.set_directory(&self.studio.public_routes.templates_dir);
        }
        if let Some(path) = dlg.pick_file() {
            match self.studio.open_project(&path) {
                Ok(()) => {
                    self.anim.stop();
                    self.hover_hit = None;
                    self.camera.frame_project(&self.studio.project);
                    self.sync_gpu_all();
                }
                Err(e) => self.studio.status_msg = e,
            }
        }
    }

    pub fn save_project_dialog(&mut self, save_as: bool) {
        let existing = if !save_as {
            self.studio.current_file.clone()
        } else {
            None
        };
        if let Some(path) = existing {
            if let Err(e) = self.studio.save_project(&path) {
                self.studio.status_msg = e;
            }
        } else {
            let vxls_label = self.studio.i18n.t("file.filter_vxls").to_string();
            let vxst_label = self.studio.i18n.t("file.filter_vxst").to_string();
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(&vxls_label, &["vxls"])
                .add_filter(&vxst_label, &["vxst"])
                .set_file_name(&format!(
                    "{}.vxls",
                    self.studio.public_routes.default_export_name
                ))
                .save_file()
            {
                if let Err(e) = self.studio.save_project(&path) {
                    self.studio.status_msg = e;
                }
            }
        }
    }

    pub fn export_obj_dialog(&mut self) {
        let label = self.studio.i18n.t("file.filter_obj").to_string();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(&label, &["obj"])
            .set_file_name(&format!(
                "{}.obj",
                self.studio.public_routes.default_export_name
            ))
            .save_file()
        {
            if let Err(e) = self.studio.export_obj_mtl(&path) {
                self.studio.status_msg = e;
            }
        }
    }

    pub fn export_ply_dialog(&mut self) {
        let label = self.studio.i18n.t("file.filter_ply").to_string();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(&label, &["ply"])
            .set_file_name(&format!(
                "{}.ply",
                self.studio.public_routes.default_export_name
            ))
            .save_file()
        {
            if let Err(e) = self.studio.export_ply(&path) {
                self.studio.status_msg = e;
            }
        }
    }

    pub fn export_vox_dialog(&mut self) {
        let label = self.studio.i18n.t("file.filter_vox").to_string();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(&label, &["vox"])
            .set_file_name(&format!(
                "{}.vox",
                self.studio.public_routes.default_export_name
            ))
            .save_file()
        {
            if let Err(e) = self.studio.export_vox(&path) {
                self.studio.status_msg = e;
            }
        }
    }

    pub fn switch_to_modeling(&mut self) {
        if self.mode != StudioMode::Modeling {
            self.studio.reset_interaction_state();
            self.mode = StudioMode::Modeling;
            self.anim.playing = false;
            self.studio.status_msg = self.studio.i18n.t("status.mode_modeling").to_string();
        }
    }

    pub fn switch_to_rig(&mut self) {
        if self.mode != StudioMode::Rig {
            self.studio.reset_interaction_state();
            self.mode = StudioMode::Rig;
            self.anim.playing = false;
            self.anim.last_tick = None;
            self.show_part_bounds = true;
            self.studio.status_msg = self.studio.i18n.t("status.mode_rig").to_string();
        }
    }

    pub fn switch_to_animation(&mut self) {
        if self.mode != StudioMode::Animation {
            self.studio.reset_interaction_state();
            self.mode = StudioMode::Animation;
            if self.studio.project.animations.is_empty() {
                let default_clip_name = self
                    .studio
                    .i18n
                    .tf("timeline.default_clip_name", &[("n", "1")]);
                self.studio.project.add_animation(default_clip_name);
                self.sync_gpu_transforms_and_anim();
            }
            self.studio.status_msg = self.studio.i18n.t("status.mode_animation").to_string();
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut to_modeling = false;
        let mut to_rig = false;
        let mut to_animation = false;
        let (focused, ctrl_down, shift_down) = ctx.input(|i| {
            if i.modifiers.ctrl {
                if i.key_pressed(egui::Key::Num1) {
                    to_modeling = true;
                } else if i.key_pressed(egui::Key::Num2) {
                    to_rig = true;
                } else if i.key_pressed(egui::Key::Num3) {
                    to_animation = true;
                }
            }
            if i.modifiers.ctrl && i.modifiers.shift {
                if i.key_pressed(egui::Key::Comma) {
                    to_modeling = true;
                } else if i.key_pressed(egui::Key::Period) {
                    to_animation = true;
                }
            }
            (i.focused, i.modifiers.ctrl, i.modifiers.shift)
        });

        #[cfg(target_os = "windows")]
        {
            unsafe extern "system" {
                fn GetAsyncKeyState(vkey: i32) -> i16;
            }
            let oem102_down = focused && unsafe { GetAsyncKeyState(0xE2) } < 0;
            if oem102_down && !self.oem102_was_down && ctrl_down {
                if shift_down {
                    to_animation = true;
                } else {
                    to_modeling = true;
                }
            }
            self.oem102_was_down = oem102_down;
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (focused, ctrl_down, shift_down);

        if to_modeling {
            self.switch_to_modeling();
        } else if to_rig {
            self.switch_to_rig();
        } else if to_animation {
            self.switch_to_animation();
        }

        if ctx.wants_keyboard_input() {
            return;
        }

        let mut next_tool: Option<ToolKind> = None;
        let mut do_undo = false;
        let mut do_redo = false;
        let mut toggle_play = false;
        let mut insert_kf = false;
        let mut delete_kf = false;
        let mut step_frame: i32 = 0;

        ctx.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                if i.modifiers.shift {
                    do_redo = true;
                } else {
                    do_undo = true;
                }
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) {
                do_redo = true;
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num1) {
                next_tool = Some(ToolKind::Add);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num2) {
                next_tool = Some(ToolKind::Erase);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num3) {
                next_tool = Some(ToolKind::Paint);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num4) {
                next_tool = Some(ToolKind::Fill);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num5) {
                next_tool = Some(ToolKind::BoxAdd);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num6) {
                next_tool = Some(ToolKind::BoxErase);
            } else if !i.modifiers.ctrl && i.key_pressed(egui::Key::Num7) {
                next_tool = Some(ToolKind::Eyedropper);
            } else if i.key_pressed(egui::Key::X) {
                self.studio.mirror.x = !self.studio.mirror.x;
            } else if i.key_pressed(egui::Key::Y) {
                self.studio.mirror.y = !self.studio.mirror.y;
            } else if i.key_pressed(egui::Key::Z) && !i.modifiers.ctrl {
                self.studio.mirror.z = !self.studio.mirror.z;
            } else if i.key_pressed(egui::Key::G) {
                self.show_grid = !self.show_grid;
            } else if i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::Home) {
                self.camera.frame_project(&self.studio.project);
            } else if self.mode == StudioMode::Animation && i.key_pressed(egui::Key::Space) {
                toggle_play = true;
            } else if self.mode == StudioMode::Animation && i.key_pressed(egui::Key::I) {
                insert_kf = true;
            } else if self.mode == StudioMode::Animation
                && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
            {
                delete_kf = true;
            } else if self.mode == StudioMode::Animation && i.key_pressed(egui::Key::ArrowLeft) {
                step_frame = -1;
            } else if self.mode == StudioMode::Animation && i.key_pressed(egui::Key::ArrowRight) {
                step_frame = 1;
            }
        });

        if do_undo {
            self.undo();
        } else if do_redo {
            self.redo();
        }
        if let Some(tool) = next_tool {
            if self.studio.tool != tool {
                self.studio.reset_interaction_state();
                self.studio.tool = tool;
            }
        }
        if toggle_play {
            self.anim.toggle_play();
        }
        if insert_kf && self.anim.insert_active_keyframe(&mut self.studio) {
            self.sync_gpu_transforms_and_anim();
        }
        if delete_kf && self.anim.delete_active_keyframe(&mut self.studio) {
            self.sync_gpu_transforms_and_anim();
        }
        if step_frame != 0 {
            self.anim.playing = false;
            let max_f = self
                .studio
                .project
                .active_animation()
                .map(|c| c.duration as f32)
                .unwrap_or(48.0);
            self.anim.frame = (self.anim.frame + step_frame as f32).clamp(0.0, max_f);
        }
    }

    fn render_bottom_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(20, 23, 29))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.studio.status_msg)
                            .small()
                            .color(TEXT_MUTED),
                    );
                    if let Some(hit) = self.hover_hit {
                        ui.separator();
                        let p = if self.studio.tool == ToolKind::Add
                            || self.studio.tool == ToolKind::BoxAdd
                        {
                            hit.place_voxel
                        } else {
                            hit.hit_voxel
                        };
                        let face_lbl = match hit.face_normal {
                            [1, 0, 0] => "+X",
                            [-1, 0, 0] => "-X",
                            [0, 1, 0] => "+Y",
                            [0, -1, 0] => "-Y",
                            [0, 0, 1] => "+Z",
                            [0, 0, -1] => "-Z",
                            _ => "",
                        };
                        ui.label(
                            RichText::new(format!(
                                "XYZ ({}, {}, {})  {}",
                                p[0], p[1], p[2], face_lbl
                            ))
                            .small()
                            .strong()
                            .color(Color32::from_rgb(130, 198, 255)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let hint_key = match self.mode {
                            StudioMode::Modeling => "bottombar.hint_modeling",
                            StudioMode::Rig => "bottombar.hint_rig",
                            StudioMode::Animation => "bottombar.hint_animation",
                        };
                        ui.label(
                            RichText::new(self.studio.i18n.t(hint_key))
                                .small()
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });
    }
}

impl eframe::App for VoxelStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.anim.tick(self.mode, &self.studio) {
            ctx.request_repaint();
        }
        self.sync_window_title(ctx);
        self.handle_close_request(ctx);
        self.handle_shortcuts(ctx);
        top_bar::render(self, ctx);
        tools_panel::render(self, ctx);
        outliner_panel::render(self, ctx);
        self.render_bottom_bar(ctx);
        timeline_panel::render(self, ctx);
        viewport_view::render(self, ctx);
        self.show_unsaved_prompt(ctx);
        self.show_settings_modal(ctx);
    }
}

impl VoxelStudioApp {
    fn sync_window_title(&self, ctx: &egui::Context) {
        let dirty = if self.studio.dirty { "*" } else { "" };
        let title = self.studio.i18n.tf(
            "app.window_title_project",
            &[("name", &self.studio.project.name), ("dirty", dirty)],
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested && self.studio.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.unsaved_prompt = Some(UnsavedAction::Close);
        }
    }

    fn show_unsaved_prompt(&mut self, ctx: &egui::Context) {
        if self.unsaved_prompt.is_none() {
            return;
        }
        let mut save = false;
        let mut discard = false;
        let mut cancel = false;
        let title = self.studio.i18n.t("dialog.unsaved_title").to_string();
        let body = self.studio.i18n.t("dialog.unsaved_body").to_string();
        let save_lbl = self.studio.i18n.t("dialog.save").to_string();
        let discard_lbl = self.studio.i18n.t("dialog.discard").to_string();
        let cancel_lbl = self.studio.i18n.t("dialog.cancel").to_string();

        egui::Modal::new(egui::Id::new("unsaved_changes")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading(&title);
            ui.label(&body);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(&save_lbl).clicked() {
                    save = true;
                }
                if ui.button(&discard_lbl).clicked() {
                    discard = true;
                }
                if ui.button(&cancel_lbl).clicked() {
                    cancel = true;
                }
            });
        });
        if cancel {
            self.unsaved_prompt = None;
        } else if save {
            if self.save_current_or_ask() {
                self.proceed_unsaved(ctx);
            }
        } else if discard {
            self.proceed_unsaved(ctx);
        }
    }

    fn show_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut close_modal = false;
        let mut selected_lang: Option<String> = None;
        let mut reload_clicked = false;
        let mut create_lang_clicked = false;

        let title = self.studio.i18n.t("settings.title").to_string();
        let lang_section = self.studio.i18n.t("settings.language_section").to_string();
        let active_lang_lbl = self.studio.i18n.t("settings.active_language").to_string();
        let translate_folder_lbl = self.studio.i18n.t("settings.translate_folder").to_string();
        let reload_lbl = self.studio.i18n.t("settings.reload_btn").to_string();
        let add_section = self
            .studio
            .i18n
            .t("settings.add_language_section")
            .to_string();
        let new_code_lbl = self.studio.i18n.t("settings.new_code_label").to_string();
        let new_name_lbl = self.studio.i18n.t("settings.new_name_label").to_string();
        let base_lang_lbl = self.studio.i18n.t("settings.base_lang_label").to_string();
        let create_btn_lbl = self.studio.i18n.t("settings.create_lang_btn").to_string();
        let add_help = self.studio.i18n.t("settings.add_help").to_string();
        let viewport_section = self
            .studio
            .i18n
            .t("settings.viewport_section")
            .to_string();
        let grid_lbl = self.studio.i18n.t("view.grid").to_string();
        let axes_lbl = self.studio.i18n.t("view.axes").to_string();
        let edges_lbl = self.studio.i18n.t("view.voxel_edges").to_string();
        let bounds_lbl = self.studio.i18n.t("view.part_bounds").to_string();
        let focus_lbl = self.studio.i18n.t("view.focus_active").to_string();
        let close_lbl = self.studio.i18n.t("dialog.close").to_string();

        let current_lang = self.studio.i18n.current_lang.clone();
        let current_lang_label = self.studio.i18n.current_language_label();
        let languages = self.studio.i18n.languages.clone();
        let translate_path = self.studio.i18n.translate_dir.display().to_string();

        egui::Modal::new(egui::Id::new("studio_settings_modal")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.heading(&title);
            ui.add_space(6.0);

            egui::Frame::NONE
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(RichText::new(&lang_section).strong().color(ACCENT_BLUE));
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label(&active_lang_lbl);
                        egui::ComboBox::from_id_salt("settings_lang_combo")
                            .selected_text(&current_lang_label)
                            .width(210.0)
                            .show_ui(ui, |ui| {
                                for lang in &languages {
                                    let label = format!("{} ({})", lang.native_name, lang.code);
                                    if ui
                                        .selectable_label(lang.code == current_lang, label)
                                        .clicked()
                                    {
                                        selected_lang = Some(lang.code.clone());
                                    }
                                }
                            });
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&translate_folder_lbl).small().color(TEXT_MUTED));
                        ui.label(RichText::new(&translate_path).small());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(&reload_lbl).clicked() {
                                reload_clicked = true;
                            }
                        });
                    });
                });

            ui.add_space(8.0);

            egui::Frame::NONE
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(RichText::new(&add_section).strong().color(ACCENT_BLUE));
                    ui.label(RichText::new(&add_help).small().color(TEXT_MUTED));
                    ui.add_space(6.0);

                    egui::Grid::new("add_lang_grid")
                        .num_columns(2)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(&new_code_lbl);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_lang_code)
                                    .desired_width(170.0),
                            );
                            ui.end_row();

                            ui.label(&new_name_lbl);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_lang_name)
                                    .desired_width(170.0),
                            );
                            ui.end_row();

                            ui.label(&base_lang_lbl);
                            egui::ComboBox::from_id_salt("settings_base_lang_combo")
                                .selected_text(&self.new_lang_base)
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    for lang in &languages {
                                        let label = format!("{} ({})", lang.native_name, lang.code);
                                        ui.selectable_value(
                                            &mut self.new_lang_base,
                                            lang.code.clone(),
                                            label,
                                        );
                                    }
                                });
                            ui.end_row();
                        });

                    ui.add_space(6.0);
                    if ui.button(&create_btn_lbl).clicked() {
                        create_lang_clicked = true;
                    }
                    if let Some((ok, msg)) = &self.settings_feedback {
                        ui.add_space(4.0);
                        ui.label(RichText::new(msg).small().color(if *ok {
                            Color32::from_rgb(110, 214, 138)
                        } else {
                            Color32::from_rgb(240, 102, 102)
                        }));
                    }
                });

            ui.add_space(8.0);

            egui::Frame::NONE
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(RichText::new(&viewport_section).strong().color(ACCENT_BLUE));
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.show_grid, &grid_lbl);
                    ui.checkbox(&mut self.show_axes, &axes_lbl);
                    ui.checkbox(&mut self.show_voxel_edges, &edges_lbl);
                    ui.checkbox(&mut self.show_part_bounds, &bounds_lbl);
                    ui.checkbox(&mut self.focus_active_part, &focus_lbl);
                });

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(&close_lbl).clicked() {
                    close_modal = true;
                }
            });
        });

        if let Some(code) = selected_lang {
            self.change_language(&code);
            let lang_label = self.studio.i18n.current_language_label();
            let msg = self
                .studio
                .i18n
                .tf("status.language_changed", &[("lang", &lang_label)]);
            self.settings_feedback = Some((true, msg));
        }
        if reload_clicked {
            self.reload_translations();
        }
        if create_lang_clicked {
            let code = self.new_lang_code.clone();
            let name = self.new_lang_name.clone();
            let base = self.new_lang_base.clone();
            match self.studio.i18n.create_language(&code, &name, &base) {
                Ok(created_code) => {
                    let msg = self
                        .studio
                        .i18n
                        .tf("status.language_created", &[("code", &created_code)]);
                    self.studio.status_msg = msg.clone();
                    self.settings_feedback = Some((true, msg));
                    self.new_lang_code.clear();
                    self.new_lang_name.clear();
                }
                Err(err) => {
                    self.settings_feedback = Some((false, err));
                }
            }
        }
        if close_modal {
            self.settings_open = false;
        }
    }

    fn save_current_or_ask(&mut self) -> bool {
        if let Some(path) = self.studio.current_file.clone() {
            return match self.studio.save_project(&path) {
                Ok(()) => true,
                Err(error) => {
                    self.studio.status_msg = error;
                    false
                }
            };
        }
        let vxls_label = self.studio.i18n.t("file.filter_vxls").to_string();
        let Some(path) = rfd::FileDialog::new()
            .add_filter(&vxls_label, &["vxls"])
            .set_file_name(&format!(
                "{}.vxls",
                self.studio.public_routes.default_export_name
            ))
            .save_file()
        else {
            return false;
        };
        match self.studio.save_project(&path) {
            Ok(()) => true,
            Err(error) => {
                self.studio.status_msg = error;
                false
            }
        }
    }

    fn proceed_unsaved(&mut self, ctx: &egui::Context) {
        let Some(action) = self.unsaved_prompt.take() else {
            return;
        };
        match action {
            UnsavedAction::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            UnsavedAction::Open => self.open_project_dialog(),
            UnsavedAction::Template(id) => self.load_template(id),
        }
    }
}
