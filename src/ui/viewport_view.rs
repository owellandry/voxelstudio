use crate::domain::ports::viewport_renderer::RenderOverlayState;
use crate::domain::services::raycaster::{raycast_part, raycast_project_any_part, screen_to_ray};
use crate::domain::services::sculpt_ops::mirrored_coords;
use crate::infrastructure::gl_renderer::GlVoxelRenderer;
use crate::shared::components::draw_orientation_gizmo;
use crate::shared::types::{StudioMode, ToolKind};
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui_phosphor::regular as icons;
use glam::Mat4;
use std::sync::Arc;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
    app.camera.tick(ctx);

    let hud_grid = app.studio.i18n.t("viewport.hud_grid").to_string();
    let hud_edges = app.studio.i18n.t("viewport.hud_edges").to_string();
    let hud_bounds = app.studio.i18n.t("viewport.hud_bounds").to_string();
    let hud_isolate = app.studio.i18n.t("viewport.hud_isolate").to_string();
    let cam_34 = app.studio.i18n.t("viewport.cam_34").to_string();
    let cam_center_tip = app.studio.i18n.t("viewport.cam_center_tip").to_string();
    let part_locked_msg = app.studio.i18n.t("status.part_locked").to_string();

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let avail = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(avail, egui::Sense::click_and_drag());

            let aspect = avail.width().max(1.0) / avail.height().max(1.0);
            let near = (app.camera.distance * 0.001).max(0.01);
            let far = (app.camera.distance * 100.0).max(500.0);
            let proj = Mat4::perspective_rh(45.0f32.to_radians(), aspect, near, far);
            let view = app.camera.view_matrix();
            let view_proj = proj * view;
            let inv_vp = view_proj.inverse();

            let top_hud_rect = egui::Rect::from_min_size(
                avail.left_top() + egui::vec2(12.0, 10.0),
                egui::vec2(345.0, 32.0),
            );
            let gizmo_rect = egui::Rect::from_min_size(
                avail.right_top() + egui::vec2(-106.0, 10.0),
                egui::vec2(92.0, 92.0),
            );
            let cam_pill_rect = egui::Rect::from_min_size(
                avail.right_top() + egui::vec2(-114.0, 108.0),
                egui::vec2(102.0, 26.0),
            );

            let pointer_over_hud = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| {
                top_hud_rect.contains(p) || gizmo_rect.contains(p) || cam_pill_rect.contains(p)
            });
            let viewport_hovered = resp.hovered() && !pointer_over_hud;

            if viewport_hovered || resp.dragged() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.01 && viewport_hovered {
                    app.camera.zoom(scroll);
                }
            }

            let (right_down, middle_down, shift_down, alt_down, ctrl_down, delta) = ui.input(|i| {
                (
                    i.pointer.button_down(egui::PointerButton::Secondary),
                    i.pointer.button_down(egui::PointerButton::Middle),
                    i.modifiers.shift,
                    i.modifiers.alt,
                    i.modifiers.ctrl,
                    i.pointer.delta(),
                )
            });

            if (right_down || middle_down) && (resp.dragged() || viewport_hovered) {
                if delta.length_sq() > 0.0 {
                    if shift_down {
                        app.camera.pan(delta.x, delta.y);
                    } else {
                        app.camera.orbit(delta.x, delta.y);
                    }
                }
            }

            let pose_frame = (app.mode == StudioMode::Animation).then_some(app.anim.frame);

            app.hover_hit = None;
            if !pointer_over_hud {
                let pose_ref =
                    pose_frame.and_then(|f| app.studio.project.active_animation().map(|c| (c, f)));
                if let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos()) {
                    if avail.contains(pointer_pos) {
                        let local_x = pointer_pos.x - avail.min.x;
                        let local_y = pointer_pos.y - avail.min.y;
                        let (ray_origin, ray_dir) =
                            screen_to_ray(local_x, local_y, avail.width(), avail.height(), inv_vp);

                        if app.mode != StudioMode::Modeling
                            || alt_down
                            || app.studio.tool == ToolKind::Eyedropper
                            || ctrl_down
                        {
                            app.hover_hit = raycast_project_any_part(
                                &app.studio.project,
                                pose_ref,
                                ray_origin,
                                ray_dir,
                            );
                        } else if let Some(active) = app.studio.project.active_part() {
                            let mat = app.studio.project.part_world_matrix_cm(active.id, pose_ref);
                            app.hover_hit = raycast_part(
                                app.studio.project.active_part_idx,
                                active,
                                mat,
                                ray_origin,
                                ray_dir,
                                true,
                            );
                        }
                    }
                }
            }

            let (primary_pressed, primary_down, primary_released) = ui.input(|i| {
                (
                    i.pointer.button_pressed(egui::PointerButton::Primary),
                    i.pointer.button_down(egui::PointerButton::Primary),
                    i.pointer.button_released(egui::PointerButton::Primary),
                )
            });

            let effective_tool = if alt_down {
                ToolKind::Eyedropper
            } else if shift_down && app.studio.tool == ToolKind::Add {
                ToolKind::Erase
            } else {
                app.studio.tool
            };

            if primary_pressed && viewport_hovered {
                if app.studio.stroke_active || app.studio.box_drag_start.is_some() {
                    app.studio.reset_interaction_state();
                }
                if app.mode != StudioMode::Modeling || ctrl_down {
                    if let Some(hit) = app.hover_hit {
                        app.studio.project.active_part_idx = hit.part_idx;
                        app.sync_gpu_transforms_and_anim();
                        if let Some(p) = app.studio.project.active_part() {
                            let p_name = p.name.clone();
                            app.studio.status_msg = app
                                .studio
                                .i18n
                                .tf("status.part_selected", &[("name", &p_name)]);
                        }
                    }
                } else if effective_tool == ToolKind::Eyedropper {
                    if let Some(hit) = app.hover_hit {
                        if !hit.hit_floor {
                            if let Some(part) = app.studio.project.parts.get(hit.part_idx) {
                                let c = part.get(hit.hit_voxel);
                                if c != 0 {
                                    app.studio.selected_color = c;
                                    let c_str = c.to_string();
                                    app.studio.status_msg = app
                                        .studio
                                        .i18n
                                        .tf("status.color_picked", &[("color", &c_str)]);
                                }
                            }
                        }
                    }
                } else if let Some(part) = app.studio.project.active_part() {
                    if part.locked {
                        app.studio.status_msg = part_locked_msg.clone();
                    } else if matches!(effective_tool, ToolKind::BoxAdd | ToolKind::BoxErase) {
                        if let Some(hit) = app.hover_hit {
                            let anchor = if effective_tool == ToolKind::BoxAdd {
                                hit.place_voxel
                            } else {
                                hit.hit_voxel
                            };
                            app.studio.box_drag_start = Some((anchor, effective_tool));
                        }
                    } else if let Some(hit) = app.hover_hit {
                        app.studio.begin_gesture_named("stroke");
                        app.studio.stroke_active = true;
                        app.studio.stroke_touched.clear();
                        if let Some(id) = app.studio.apply_point_tool(effective_tool, hit) {
                            app.sync_gpu_part(id);
                        }
                    }
                }
            } else if primary_down
                && app.mode == StudioMode::Modeling
                && app.studio.stroke_active
                && viewport_hovered
            {
                if matches!(
                    effective_tool,
                    ToolKind::Add | ToolKind::Erase | ToolKind::Paint
                ) {
                    if let Some(hit) = app.hover_hit {
                        if let Some(id) = app.studio.apply_point_tool(effective_tool, hit) {
                            app.sync_gpu_part(id);
                        }
                    }
                }
            }

            if primary_released {
                if let Some((start, drag_tool)) = app.studio.box_drag_start.take() {
                    if app.mode == StudioMode::Modeling {
                        if let Some(hit) = app.hover_hit {
                            let end = if drag_tool == ToolKind::BoxAdd {
                                hit.place_voxel
                            } else {
                                hit.hit_voxel
                            };
                            let add = drag_tool == ToolKind::BoxAdd;
                            if let Some(id) = app.studio.apply_box_tool(start, end, add) {
                                app.sync_gpu_part(id);
                            }
                        }
                    }
                }
                app.studio.end_gesture_named("stroke");
                app.studio.stroke_active = false;
                app.studio.stroke_touched.clear();
            } else if !primary_down && app.studio.stroke_active {
                app.studio.end_gesture_named("stroke");
                app.studio.stroke_active = false;
                app.studio.stroke_touched.clear();
            }

            let hover_box = if app.mode == StudioMode::Modeling {
                let pose_ref =
                    pose_frame.and_then(|f| app.studio.project.active_animation().map(|c| (c, f)));
                app.hover_hit.and_then(|hit| {
                    let part = app.studio.project.parts.get(hit.part_idx)?;
                    let mat = app.studio.project.part_world_matrix_cm(part.id, pose_ref);
                    let (target, col) = match effective_tool {
                        ToolKind::Add | ToolKind::BoxAdd => {
                            (hit.place_voxel, [0.30, 0.92, 0.55, 0.95])
                        }
                        ToolKind::Erase | ToolKind::BoxErase => {
                            (hit.hit_voxel, [0.98, 0.35, 0.35, 0.95])
                        }
                        ToolKind::Paint | ToolKind::Fill => {
                            (hit.hit_voxel, [0.98, 0.85, 0.25, 0.95])
                        }
                        ToolKind::Eyedropper => (hit.hit_voxel, [0.45, 0.85, 1.0, 0.95]),
                    };
                    let coords = if hit.part_idx == app.studio.project.active_part_idx {
                        mirrored_coords(target, part.size, app.studio.mirror)
                    } else {
                        vec![target]
                    };
                    Some((mat, col, coords))
                })
            } else {
                None
            };

            let box_drag_preview = if app.mode == StudioMode::Modeling {
                let pose_ref =
                    pose_frame.and_then(|f| app.studio.project.active_animation().map(|c| (c, f)));
                app.studio.box_drag_start.and_then(|(start, drag_tool)| {
                    let hit = app.hover_hit?;
                    let part = app.studio.project.active_part()?;
                    let end = if drag_tool == ToolKind::BoxAdd {
                        hit.place_voxel
                    } else {
                        hit.hit_voxel
                    };
                    let col = if drag_tool == ToolKind::BoxAdd {
                        [0.35, 0.95, 0.60, 0.95]
                    } else {
                        [0.98, 0.38, 0.38, 0.95]
                    };
                    Some((
                        app.studio.project.part_world_matrix_cm(part.id, pose_ref),
                        start,
                        end,
                        col,
                    ))
                })
            } else {
                None
            };

            let cam_pos = app.camera.eye();
            {
                let mut gpu = app
                    .shared_gpu
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                gpu.view_proj = view_proj;
                gpu.camera_pos = cam_pos;
                gpu.overlay = RenderOverlayState {
                    show_grid: app.show_grid,
                    show_axes: app.show_axes,
                    show_voxel_edges: app.show_voxel_edges,
                    show_part_bounds: app.show_part_bounds,
                    focus_active_part: app.focus_active_part,
                    pose_frame,
                    hover_box,
                    box_drag_preview,
                };
            }

            let shared_gpu = Arc::clone(&app.shared_gpu);
            let cb = egui::PaintCallback {
                rect: avail,
                callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                    let gl = painter.gl();
                    let clip = info.clip_rect_in_pixels();
                    unsafe {
                        gl.enable(glow::SCISSOR_TEST);
                        gl.scissor(
                            clip.left_px,
                            clip.from_bottom_px,
                            clip.width_px,
                            clip.height_px,
                        );
                    }
                    let mut guard = shared_gpu
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let state = &mut *guard;
                    if state.renderer.is_none() {
                        state.renderer = GlVoxelRenderer::new(gl).ok();
                    }
                    let vp = state.view_proj;
                    let cp = state.camera_pos;
                    if let Some(r) = state.renderer.as_mut() {
                        r.paint(gl, &state.project_snapshot, vp, cp, &state.overlay);
                    }
                })),
            };
            ui.painter().add(cb);

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(top_hud_rect), |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(22, 26, 34, 215))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(64, 74, 92, 160),
                    ))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.toggle_value(
                                &mut app.show_grid,
                                format!("{} {hud_grid}", icons::GRID_FOUR),
                            );
                            ui.toggle_value(
                                &mut app.show_voxel_edges,
                                format!("{} {hud_edges}", icons::SQUARE),
                            );
                            ui.toggle_value(
                                &mut app.show_part_bounds,
                                format!("{} {hud_bounds}", icons::BOUNDING_BOX),
                            );
                            ui.toggle_value(
                                &mut app.focus_active_part,
                                format!("{} {hud_isolate}", icons::CUBE_FOCUS),
                            );
                        });
                    });
            });

            if let Some((target_yaw, target_pitch)) = draw_orientation_gizmo(ui, gizmo_rect, view) {
                let dist = app.camera.distance;
                let tgt = app.camera.target;
                app.camera.animate_to(tgt, target_yaw, target_pitch, dist);
            }

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(cam_pill_rect), |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(22, 26, 34, 215))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(64, 74, 92, 160),
                    ))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(&cam_34).clicked() {
                                app.camera.frame_project_at(
                                    &app.studio.project,
                                    0.55,
                                    0.28,
                                );
                            }
                            if ui
                                .small_button(icons::CROSSHAIR)
                                .on_hover_text(&cam_center_tip)
                                .clicked()
                            {
                                app.camera.frame_project(&app.studio.project);
                            }
                        });
                    });
            });
        });
}
