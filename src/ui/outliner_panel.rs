use crate::domain::entities::voxel::MAX_PART_SIZE;
use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::VoxelProject;
use crate::shared::components::{axis_int_xyz_row, axis_xyz_row, studio_card, DragCommit};
use crate::shared::theme::{ACCENT_AMBER, ACCENT_BLUE, BG_PANEL, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::StudioMode;
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as icons;
use glam::Vec3;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
    egui::SidePanel::right("outliner_panel")
        .default_width(282.0)
        .resizable(true)
        .frame(
            egui::Frame::NONE
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::same(10)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let voxel_size_cm = app.studio.project.voxel_size_cm;
                studio_card(ui, icons::STACK, "Capas / Partes (Opcional)", |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .button(format!("{} Capa", icons::PLUS))
                            .on_hover_text("Añadir otra capa voxel")
                            .clicked()
                        {
                            app.studio.push_undo();
                            let n = app.studio.project.parts.len() + 1;
                            let idx = app.studio.project.add_part(
                                format!("Capa {n}"),
                                [32, 32, 32],
                                [0.0, 0.0, 0.0],
                            );
                            let id = app.studio.project.parts[idx].id;
                            app.sync_gpu_part(id);
                            app.studio.status_msg = "Nueva capa voxel libre añadida".to_string();
                        }
                        if ui.button(format!("{} Duplicar", icons::COPY)).clicked() {
                            app.studio.push_undo();
                            if let Some(idx) = app.studio.project.duplicate_active_part() {
                                let id = app.studio.project.parts[idx].id;
                                app.sync_gpu_part(id);
                                app.studio.status_msg = "Parte duplicada".to_string();
                            } else {
                                app.studio.rollback_undo();
                            }
                        }
                        let can_del = app.studio.project.parts.len() > 1;
                        if ui
                            .add_enabled(can_del, egui::Button::new(icons::TRASH))
                            .on_hover_text("Eliminar parte activa")
                            .clicked()
                        {
                            app.studio.push_undo();
                            app.studio.project.remove_active_part();
                            app.sync_gpu_all();
                            app.studio.status_msg = "Parte eliminada".to_string();
                        }
                    });

                    ui.add_space(6.0);
                    let mut vis_changed = false;
                    let mut toggle_visible: Option<usize> = None;
                    let mut toggle_locked: Option<usize> = None;
                    let mut selected_idx = app.studio.project.active_part_idx;
                    let depths: Vec<usize> = app
                        .studio
                        .project
                        .parts
                        .iter()
                        .map(|p| app.studio.project.part_depth(p.id))
                        .collect();

                    for (idx, part) in app.studio.project.parts.iter_mut().enumerate() {
                        let is_active = idx == selected_idx;
                        let depth = depths[idx];
                        let row_bg = if is_active {
                            Color32::from_rgb(38, 54, 82)
                        } else {
                            Color32::from_rgb(25, 28, 35)
                        };
                        let row_stroke = if is_active {
                            Stroke::new(1.0_f32, ACCENT_BLUE)
                        } else {
                            Stroke::new(1.0_f32, Color32::from_rgb(38, 43, 54))
                        };

                        egui::Frame::NONE
                            .fill(row_bg)
                            .stroke(row_stroke)
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if depth > 0 {
                                        ui.add_space((depth as f32 * 12.0).min(36.0));
                                        ui.label(
                                            RichText::new(icons::CARET_RIGHT)
                                                .small()
                                                .color(TEXT_MUTED),
                                        );
                                    }

                                    let eye_icon = if part.visible {
                                        RichText::new(icons::EYE)
                                            .color(Color32::from_rgb(185, 210, 250))
                                    } else {
                                        RichText::new(icons::EYE_SLASH).color(TEXT_MUTED)
                                    };
                                    if ui
                                        .add(egui::Button::new(eye_icon).frame(false))
                                        .on_hover_text("Mostrar / Ocultar")
                                        .clicked()
                                    {
                                        toggle_visible = Some(idx);
                                        vis_changed = true;
                                    }

                                    let lock_icon = if part.locked {
                                        RichText::new(icons::LOCK).color(ACCENT_AMBER)
                                    } else {
                                        RichText::new(icons::LOCK_OPEN).color(TEXT_MUTED)
                                    };
                                    if ui
                                        .add(egui::Button::new(lock_icon).frame(false))
                                        .on_hover_text("Bloquear edición")
                                        .clicked()
                                    {
                                        toggle_locked = Some(idx);
                                    }

                                    let name_text =
                                        RichText::new(&part.name).strong().color(if is_active {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(205, 212, 224)
                                        });
                                    if ui.add(egui::Button::new(name_text).frame(false)).clicked() {
                                        selected_idx = idx;
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{}", part.voxels.len()))
                                                    .small()
                                                    .color(TEXT_MUTED),
                                            );
                                        },
                                    );
                                });
                            });
                    }

                    if selected_idx != app.studio.project.active_part_idx {
                        app.studio.project.active_part_idx = selected_idx;
                        app.studio.box_drag_start = None;
                        app.sync_gpu_transforms_and_anim();
                    }
                    if let Some(idx) = toggle_visible {
                        let next = !app.studio.project.parts[idx].visible;
                        latch_value(
                            &mut app.studio,
                            "visibility",
                            true,
                            true,
                            !next,
                            next,
                            move |project, value| project.parts[idx].visible = value,
                        );
                    }
                    if let Some(idx) = toggle_locked {
                        let next = !app.studio.project.parts[idx].locked;
                        latch_value(
                            &mut app.studio,
                            "lock",
                            true,
                            true,
                            !next,
                            next,
                            move |project, value| project.parts[idx].locked = value,
                        );
                    }
                    if vis_changed {
                        app.sync_gpu_transforms_and_anim();
                    }
                });

                ui.add_space(8.0);

                let mut transform_changed = false;
                let mut mesh_dirty_id: Option<u64> = None;
                let mut focus_target: Option<Vec3> = None;
                let mut new_parent_req: Option<(u64, Option<u64>)> = None;
                let mut anim_pose_edit: Option<(u64, [f32; 3], [f32; 3])> = None;
                let mut anim_edit = DragCommit::default();
                let mut name_pair: Option<(String, String)> = None;
                let mut name_edit = DragCommit::default();
                let mut offset_pair: Option<([f32; 3], [f32; 3])> = None;
                let mut offset_edit = DragCommit::default();
                let mut rotation_pair: Option<([f32; 3], [f32; 3])> = None;
                let mut rotation_edit = DragCommit::default();
                let mut pivot_pair: Option<([f32; 3], [f32; 3])> = None;
                let mut pivot_edit = DragCommit::default();
                let mut size_pair: Option<([i32; 3], [i32; 3])> = None;
                let mut size_edit = DragCommit::default();
                let mut reset_rotation = false;
                let mut center_pivot = false;
                let mut shift_req: Option<[i32; 3]> = None;
                let mut volume_clamped = false;

                let card_title = match app.mode {
                    StudioMode::Modeling => "Transformación Base",
                    StudioMode::Rig => "Configurar Rig",
                    StudioMode::Animation => "Pose Animada (Frame Actual)",
                };

                let pose_override = (app.mode == StudioMode::Animation)
                    .then_some(app.anim.frame)
                    .and_then(|f| app.studio.project.active_animation().map(|c| (c, f)));

                let active_info = app.studio.project.active_part().map(|p| {
                    let center = app.studio.project.part_world_center(p.id, pose_override);
                    let (eval_off, eval_rot) = app.studio.project.part_local_pose(p, pose_override);
                    (p.id, p.parent_id, center, eval_off, eval_rot)
                });

                let parent_options: Vec<(Option<u64>, String)> =
                    if let Some((aid, ..)) = active_info {
                        let mut opts = vec![(None, "(Ninguno — Raíz)".to_string())];
                        for p in &app.studio.project.parts {
                            if p.id != aid && !app.studio.project.is_descendant(p.id, aid) {
                                opts.push((Some(p.id), p.name.clone()));
                            }
                        }
                        opts
                    } else {
                        Vec::new()
                    };

                studio_card(ui, icons::ARROWS_OUT_CARDINAL, card_title, |ui| {
                    if let Some((part_id, curr_parent, part_center, mut anim_off, mut anim_rot)) =
                        active_info
                    {
                        if app.mode == StudioMode::Rig {
                            let curr_parent_label = parent_options
                                .iter()
                                .find(|(id, _)| *id == curr_parent)
                                .map(|(_, name)| name.as_str())
                                .unwrap_or("(Ninguno — Raíz)");

                            ui.label(
                                RichText::new(
                                    "Selecciona una parte en el viewport y asígnale su padre.",
                                )
                                .small()
                                .color(TEXT_MUTED),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(icons::LINK).small().color(TEXT_MUTED));
                                ui.label(RichText::new("Padre:").small().color(TEXT_MUTED));
                                egui::ComboBox::from_id_salt("parent_combo")
                                    .selected_text(curr_parent_label)
                                    .width(155.0)
                                    .show_ui(ui, |ui| {
                                        for (opt_id, opt_name) in &parent_options {
                                            if ui
                                                .selectable_label(*opt_id == curr_parent, opt_name)
                                                .clicked()
                                                && *opt_id != curr_parent
                                            {
                                                new_parent_req = Some((part_id, *opt_id));
                                            }
                                        }
                                    });
                            });
                        }

                        if let Some(part) = app.studio.project.active_part_mut() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Parte:").small().color(TEXT_MUTED));
                                let before_name = part.name.clone();
                                let name_response = ui.add(
                                    egui::TextEdit::singleline(&mut part.name).desired_width(135.0),
                                );
                                name_edit = crate::shared::components::drag_commit(&name_response);
                                if name_edit.started {
                                    name_pair = Some((before_name, part.name.clone()));
                                }
                                if ui
                                    .button(icons::CROSSHAIR)
                                    .on_hover_text("Enfocar cámara en esta parte")
                                    .clicked()
                                {
                                    focus_target = Some(part_center);
                                }
                            });

                            ui.add_space(4.0);

                            if app.mode == StudioMode::Animation {
                                anim_edit |= axis_xyz_row(
                                    ui,
                                    "Posición Local Animada (voxeles)",
                                    &mut anim_off,
                                    0.1,
                                    None,
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Rotación / Pose (°)")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Reset 0°").clicked() {
                                                anim_rot = [0.0, 0.0, 0.0];
                                                anim_edit.changed = true;
                                                anim_edit.started = true;
                                                anim_edit.finished = true;
                                            }
                                        },
                                    );
                                });
                                anim_edit |=
                                    axis_xyz_row(ui, "", &mut anim_rot, 1.0, Some(-180.0..=180.0));

                                if anim_edit.changed {
                                    anim_pose_edit = Some((part_id, anim_off, anim_rot));
                                }
                            } else {
                                let before_offset = part.offset;
                                offset_edit = axis_xyz_row(
                                    ui,
                                    "Posición Local (Offset en voxeles)",
                                    &mut part.offset,
                                    0.1,
                                    None,
                                );
                                if offset_edit.started {
                                    offset_pair = Some((before_offset, part.offset));
                                }
                                transform_changed |= offset_edit.changed;

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Rotación Base (°)")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Reset").clicked() {
                                                reset_rotation = true;
                                            }
                                        },
                                    );
                                });
                                let before_rotation = part.rotation_deg;
                                rotation_edit = axis_xyz_row(
                                    ui,
                                    "",
                                    &mut part.rotation_deg,
                                    1.0,
                                    Some(-180.0..=180.0),
                                );
                                if rotation_edit.started {
                                    rotation_pair = Some((before_rotation, part.rotation_deg));
                                }
                                transform_changed |= rotation_edit.changed;

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Pivote Local (voxeles)")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Centrar").clicked() {
                                                center_pivot = true;
                                            }
                                        },
                                    );
                                });
                                let before_pivot = part.pivot;
                                pivot_edit = axis_xyz_row(ui, "", &mut part.pivot, 0.2, None);
                                if pivot_edit.started {
                                    pivot_pair = Some((before_pivot, part.pivot));
                                }
                                transform_changed |= pivot_edit.changed;

                                if app.mode == StudioMode::Modeling {
                                    ui.add_space(4.0);
                                    let before_size = part.size;
                                    size_edit = axis_int_xyz_row(
                                        ui,
                                        "Volumen (Vóxeles)",
                                        &mut part.size,
                                        1..=MAX_PART_SIZE,
                                    );
                                    if part.clamp_size_to_content() {
                                        volume_clamped = true;
                                    }
                                    if size_edit.started {
                                        size_pair = Some((before_size, part.size));
                                    }
                                    transform_changed |= size_edit.changed;
                                    ui.label(
                                        RichText::new(format!(
                                            "Tamaño físico: {:.2} × {:.2} × {:.2} cm",
                                            part.size[0] as f32 * voxel_size_cm,
                                            part.size[1] as f32 * voxel_size_cm,
                                            part.size[2] as f32 * voxel_size_cm,
                                        ))
                                        .small()
                                        .color(TEXT_MUTED),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "El área crece al colocar cubos fuera del borde.",
                                        )
                                        .small()
                                        .color(TEXT_MUTED),
                                    );

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Desplazar Vóxeles")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        for (lbl, delta) in [
                                            ("-X", [-1, 0, 0]),
                                            ("+X", [1, 0, 0]),
                                            ("-Y", [0, -1, 0]),
                                            ("+Y", [0, 1, 0]),
                                            ("-Z", [0, 0, -1]),
                                            ("+Z", [0, 0, 1]),
                                        ] {
                                            if ui.small_button(lbl).clicked() {
                                                shift_req = Some(delta);
                                                mesh_dirty_id = Some(part.id);
                                            }
                                        }
                                    });
                                }
                            }
                        }
                    }
                });

                let part_idx = app.studio.project.active_part_idx;
                if let Some((before, after)) = name_pair {
                    latch_value(
                        &mut app.studio,
                        "part-name",
                        name_edit.started,
                        name_edit.finished,
                        before,
                        after,
                        move |project, value| project.parts[part_idx].name = value,
                    );
                }
                if let Some((before, after)) = offset_pair {
                    latch_value(
                        &mut app.studio,
                        "offset",
                        offset_edit.started,
                        offset_edit.finished,
                        before,
                        after,
                        move |project, value| project.parts[part_idx].offset = value,
                    );
                }
                if let Some((before, after)) = rotation_pair {
                    latch_value(
                        &mut app.studio,
                        "rotation",
                        rotation_edit.started,
                        rotation_edit.finished,
                        before,
                        after,
                        move |project, value| project.parts[part_idx].rotation_deg = value,
                    );
                }
                if let Some((before, after)) = pivot_pair {
                    latch_value(
                        &mut app.studio,
                        "pivot",
                        pivot_edit.started,
                        pivot_edit.finished,
                        before,
                        after,
                        move |project, value| project.parts[part_idx].pivot = value,
                    );
                }
                if let Some((before, after)) = size_pair {
                    latch_value(
                        &mut app.studio,
                        "volume",
                        size_edit.started,
                        size_edit.finished,
                        before,
                        after,
                        move |project, value| project.parts[part_idx].size = value,
                    );
                }
                if volume_clamped {
                    app.studio.status_msg =
                        "El volumen no puede ser menor que los vóxeles existentes".to_string();
                }
                if reset_rotation && app.studio.project.parts[part_idx].rotation_deg != [0.0; 3] {
                    if app.studio.gesture_is_idle() {
                        app.studio.begin_gesture_named("reset-rotation");
                    }
                    app.studio.project.parts[part_idx].rotation_deg = [0.0; 3];
                    app.studio.end_gesture_named("reset-rotation");
                    transform_changed = true;
                }
                if center_pivot {
                    let centered = [
                        app.studio.project.parts[part_idx].size[0] as f32 * 0.5,
                        app.studio.project.parts[part_idx].size[1] as f32 * 0.5,
                        app.studio.project.parts[part_idx].size[2] as f32 * 0.5,
                    ];
                    if app.studio.project.parts[part_idx].pivot != centered {
                        if app.studio.gesture_is_idle() {
                            app.studio.begin_gesture_named("center-pivot");
                        }
                        app.studio.project.parts[part_idx].pivot = centered;
                        app.studio.end_gesture_named("center-pivot");
                        transform_changed = true;
                    }
                }
                if let Some(delta) = shift_req {
                    if app.studio.project.parts[part_idx].locked {
                        app.studio.status_msg = "La parte activa está bloqueada".to_string();
                        mesh_dirty_id = None;
                    } else if app.studio.gesture_is_idle() {
                        app.studio.begin_gesture_named("shift");
                        let moved = app.studio.project.parts[part_idx].shift_voxels(delta);
                        let committed = app.studio.end_gesture_named("shift");
                        if !moved {
                            app.studio.status_msg =
                                "El desplazamiento no cabe en el tamaño máximo".to_string();
                            mesh_dirty_id = None;
                        } else if !committed {
                            mesh_dirty_id = None;
                        }
                    }
                }
                if let Some((cid, pid)) = new_parent_req {
                    app.studio.begin_gesture_named("parent");
                    let updated = app.studio.project.set_part_parent(cid, pid);
                    app.studio.end_gesture_named("parent");
                    if updated {
                        app.sync_gpu_transforms_and_anim();
                        app.studio.status_msg = "Jerarquía actualizada".to_string();
                    }
                }
                if anim_edit.started {
                    app.studio.begin_gesture_named("pose");
                }
                if let Some((pid, off, rot)) = anim_pose_edit {
                    let frame = app.anim.current_frame_u32();
                    let interp = app.anim.default_interp;
                    if let Some(clip) = app.studio.project.active_animation_mut() {
                        let has_kf = clip.track(pid).is_some_and(|t| t.has_keyframe(frame));
                        if app.anim.auto_key || has_kf {
                            clip.set_part_keyframe(pid, frame, off, rot, interp);
                            app.sync_gpu_transforms_and_anim();
                        }
                    }
                }
                if anim_edit.finished {
                    app.studio.end_gesture_named("pose");
                }
                if let Some(t) = focus_target {
                    app.camera
                        .animate_to(t, app.camera.yaw, app.camera.pitch, 24.0);
                }
                if let Some(id) = mesh_dirty_id {
                    app.sync_gpu_part(id);
                } else if transform_changed {
                    app.sync_gpu_transforms_and_anim();
                }
            });
        });
}

fn latch_value<T: Clone>(
    studio: &mut StudioService,
    owner: &'static str,
    started: bool,
    finished: bool,
    before: T,
    after: T,
    write: impl Fn(&mut VoxelProject, T),
) {
    if started && studio.gesture_is_idle() {
        write(&mut studio.project, before);
        studio.begin_gesture_named(owner);
        write(&mut studio.project, after);
    }
    if finished {
        studio.end_gesture_named(owner);
    }
}
