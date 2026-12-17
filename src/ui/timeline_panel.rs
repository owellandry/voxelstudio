use crate::shared::theme::{ACCENT_AMBER, ACCENT_BLUE, BG_ELEVATED, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::{Interpolation, StudioMode};
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke};
use egui_phosphor::regular as icons;
use std::time::Instant;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
    if app.mode != StudioMode::Animation {
        return;
    }
    egui::TopBottomPanel::bottom("timeline_panel")
        .resizable(true)
        .default_height(215.0)
        .min_height(155.0)
        .max_height(360.0)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(22, 25, 32))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::same(8)),
        )
        .show(ctx, |ui| {
            let mut clip_changed = false;
            let mut new_clip = false;
            let mut dup_clip = false;
            let mut del_clip = false;

            ui.horizontal(|ui| {
                let curr_clip_name = app
                    .studio
                    .project
                    .active_animation()
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Sin clip".to_string());
                egui::ComboBox::from_id_salt("clip_selector")
                    .selected_text(format!("{} {}", icons::FILM_STRIP, curr_clip_name))
                    .width(155.0)
                    .show_ui(ui, |ui| {
                        for (i, c) in app.studio.project.animations.iter().enumerate() {
                            if ui
                                .selectable_label(i == app.studio.project.active_anim_idx, &c.name)
                                .clicked()
                            {
                                app.studio.project.active_anim_idx = i;
                                app.anim.stop();
                                clip_changed = true;
                            }
                        }
                    });

                if ui
                    .small_button(icons::PLUS)
                    .on_hover_text("Nuevo clip de animación")
                    .clicked()
                {
                    new_clip = true;
                }
                if ui
                    .small_button(icons::COPY)
                    .on_hover_text("Duplicar clip")
                    .clicked()
                {
                    dup_clip = true;
                }
                if app.studio.project.animations.len() > 1
                    && ui
                        .small_button(icons::TRASH)
                        .on_hover_text("Eliminar clip")
                        .clicked()
                {
                    del_clip = true;
                }

                ui.separator();

                if ui
                    .button(icons::SKIP_BACK)
                    .on_hover_text("Ir al frame 0")
                    .clicked()
                {
                    app.anim.stop();
                }
                let play_icon = if app.anim.playing {
                    icons::PAUSE
                } else {
                    icons::PLAY
                };
                let play_btn = egui::Button::new(RichText::new(play_icon).color(Color32::WHITE))
                    .fill(if app.anim.playing {
                        Color32::from_rgb(186, 112, 32)
                    } else {
                        Color32::from_rgb(52, 104, 196)
                    });
                if ui
                    .add(play_btn)
                    .on_hover_text("Reproducir / Pausa (Espacio)")
                    .clicked()
                {
                    app.anim.toggle_play();
                }
                if ui.button(icons::STOP).on_hover_text("Detener").clicked() {
                    app.anim.stop();
                }

                if let Some(clip) = app.studio.project.active_animation_mut() {
                    if ui
                        .toggle_value(&mut clip.looping, icons::REPEAT)
                        .on_hover_text("Bucle (Loop)")
                        .changed()
                    {
                        clip_changed = true;
                    }
                    ui.separator();

                    ui.label(
                        RichText::new(format!("F {}", app.anim.frame.round() as u32))
                            .strong()
                            .color(ACCENT_BLUE),
                    );
                    ui.label(RichText::new("/").color(TEXT_MUTED));
                    let mut dur_i = clip.duration as i32;
                    if ui
                        .add(egui::DragValue::new(&mut dur_i).range(4..=600).speed(1))
                        .on_hover_text("Duración total en frames")
                        .changed()
                    {
                        clip.duration = dur_i.max(4) as u32;
                        clip_changed = true;
                    }

                    ui.label(RichText::new("FPS:").small().color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::DragValue::new(&mut clip.fps)
                                .range(1.0..=60.0)
                                .speed(0.5),
                        )
                        .changed()
                    {
                        clip_changed = true;
                    }
                }

                ui.separator();

                if ui
                    .button(format!("{} Key (I)", icons::DIAMOND))
                    .on_hover_text("Insertar/actualizar keyframe de la parte activa")
                    .clicked()
                {
                    if app.anim.insert_active_keyframe(&mut app.studio) {
                        app.sync_gpu_transforms_and_anim();
                    }
                }

                let auto_btn = egui::Button::new(
                    RichText::new(format!("{} Auto", icons::RECORD))
                        .small()
                        .color(if app.anim.auto_key {
                            Color32::WHITE
                        } else {
                            TEXT_MUTED
                        }),
                )
                .fill(if app.anim.auto_key {
                    Color32::from_rgb(178, 42, 48)
                } else {
                    BG_ELEVATED
                });
                if ui
                    .add(auto_btn)
                    .on_hover_text("Auto-Key: guarda keyframe automáticamente al editar pose")
                    .clicked()
                {
                    app.anim.auto_key = !app.anim.auto_key;
                }

                if ui
                    .small_button(icons::TRASH)
                    .on_hover_text("Borrar keyframe en este frame (Supr)")
                    .clicked()
                {
                    if app.anim.delete_active_keyframe(&mut app.studio) {
                        app.sync_gpu_transforms_and_anim();
                    }
                }

                egui::ComboBox::from_id_salt("interp_combo")
                    .selected_text(app.anim.default_interp.label())
                    .width(74.0)
                    .show_ui(ui, |ui| {
                        for interp in [
                            Interpolation::EaseInOut,
                            Interpolation::Linear,
                            Interpolation::Step,
                        ] {
                            if ui
                                .selectable_label(app.anim.default_interp == interp, interp.label())
                                .clicked()
                            {
                                app.anim.default_interp = interp;
                                let frame = app.anim.current_frame_u32();
                                if let Some(pid) = app.studio.project.active_part().map(|p| p.id) {
                                    if let Some(clip) = app.studio.project.active_animation_mut() {
                                        if let Some(kf) = clip.track_mut(pid).keyframe_at_mut(frame)
                                        {
                                            kf.interp = interp;
                                            clip_changed = true;
                                        }
                                    }
                                }
                            }
                        }
                    });
            });

            if new_clip {
                app.studio.push_undo();
                let n = app.studio.project.animations.len() + 1;
                app.studio.project.add_animation(format!("Animación {n}"));
                app.anim.stop();
                clip_changed = true;
            }
            if dup_clip {
                if let Some(src) = app.studio.project.active_animation().cloned() {
                    app.studio.push_undo();
                    let id = app.studio.project.next_anim_id;
                    app.studio.project.next_anim_id += 1;
                    let mut copy = src;
                    copy.id = id;
                    copy.name = format!("{} (copia)", copy.name);
                    app.studio.project.animations.push(copy);
                    app.studio.project.active_anim_idx = app.studio.project.animations.len() - 1;
                    clip_changed = true;
                }
            }
            if del_clip && app.studio.project.animations.len() > 1 {
                app.studio.push_undo();
                app.studio
                    .project
                    .animations
                    .remove(app.studio.project.active_anim_idx);
                if app.studio.project.active_anim_idx >= app.studio.project.animations.len() {
                    app.studio.project.active_anim_idx = app.studio.project.animations.len() - 1;
                }
                app.anim.stop();
                clip_changed = true;
            }
            if clip_changed {
                app.sync_gpu_transforms_and_anim();
            }
            if app.anim.playing {
                app.anim.last_tick = app.anim.last_tick.or_else(|| Some(Instant::now()));
            }

            ui.add_space(4.0);

            let duration = app
                .studio
                .project
                .active_animation()
                .map(|c| c.duration.max(4))
                .unwrap_or(48);

            egui::ScrollArea::vertical().show(ui, |ui| {
                let row_h = 22.0;
                let ruler_h = 22.0;
                let label_w = 138.0;
                let total_h = ruler_h + row_h * app.studio.project.parts.len() as f32 + 6.0;
                let avail_w = ui.available_width().max(320.0);

                let (full_rect, resp) = ui.allocate_exact_size(
                    egui::vec2(avail_w, total_h),
                    egui::Sense::click_and_drag(),
                );
                let tracks_x0 = full_rect.min.x + label_w;
                let tracks_x1 = full_rect.max.x - 10.0;
                let tracks_w = (tracks_x1 - tracks_x0).max(40.0);

                let frame_to_x = |f: f32| -> f32 {
                    tracks_x0 + (f / duration as f32).clamp(0.0, 1.0) * tracks_w
                };
                let x_to_frame = |x: f32| -> f32 {
                    (((x - tracks_x0) / tracks_w).clamp(0.0, 1.0)) * duration as f32
                };

                let mut clicked_part_idx: Option<usize> = None;
                let mut clicked_kf_frame: Option<f32> = None;
                if resp.clicked() || resp.dragged() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        if p.x >= tracks_x0 - 6.0 {
                            if resp.clicked() && p.y > full_rect.min.y + ruler_h {
                                let row_idx =
                                    ((p.y - (full_rect.min.y + ruler_h)) / row_h).floor() as usize;
                                if let (Some(part), Some(clip)) = (
                                    app.studio.project.parts.get(row_idx),
                                    app.studio.project.active_animation(),
                                ) {
                                    clicked_part_idx = Some(row_idx);
                                    if let Some(track) = clip.track(part.id) {
                                        for kf in &track.keyframes {
                                            let kx = frame_to_x(kf.frame as f32);
                                            if (p.x - kx).abs() <= 7.0 {
                                                clicked_kf_frame = Some(kf.frame as f32);
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            app.anim.playing = false;
                            app.anim.frame =
                                clicked_kf_frame.unwrap_or_else(|| x_to_frame(p.x).round());
                        } else if resp.clicked() && p.y > full_rect.min.y + ruler_h {
                            let row_idx =
                                ((p.y - (full_rect.min.y + ruler_h)) / row_h).floor() as usize;
                            if row_idx < app.studio.project.parts.len() {
                                clicked_part_idx = Some(row_idx);
                            }
                        }
                    }
                }

                if let Some(idx) = clicked_part_idx {
                    app.studio.project.active_part_idx = idx;
                    app.sync_gpu_transforms_and_anim();
                }

                let painter = ui.painter();
                painter.rect_filled(
                    full_rect,
                    CornerRadius::same(6),
                    Color32::from_rgb(17, 20, 26),
                );

                let ruler_rect = Rect::from_min_max(
                    Pos2::new(tracks_x0, full_rect.min.y),
                    Pos2::new(full_rect.max.x, full_rect.min.y + ruler_h),
                );
                painter.rect_filled(
                    ruler_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgb(26, 30, 38),
                );

                let step = if duration <= 30 {
                    2
                } else if duration <= 80 {
                    5
                } else if duration <= 200 {
                    10
                } else {
                    20
                };
                for f in (0..=duration).step_by(step) {
                    let x = frame_to_x(f as f32);
                    painter.line_segment(
                        [
                            Pos2::new(x, full_rect.min.y + 13.0),
                            Pos2::new(x, full_rect.max.y),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(35, 40, 50)),
                    );
                    painter.text(
                        Pos2::new(x + 2.0, full_rect.min.y + 3.0),
                        egui::Align2::LEFT_TOP,
                        format!("{f}"),
                        FontId::proportional(10.0),
                        TEXT_MUTED,
                    );
                }

                for (idx, part) in app.studio.project.parts.iter().enumerate() {
                    let y0 = full_rect.min.y + ruler_h + idx as f32 * row_h;
                    let yc = y0 + row_h * 0.5;
                    let is_active = idx == app.studio.project.active_part_idx;

                    let row_rect = Rect::from_min_size(
                        Pos2::new(full_rect.min.x, y0),
                        egui::vec2(full_rect.width(), row_h),
                    );
                    if is_active {
                        painter.rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgb(32, 42, 60),
                        );
                    } else if idx % 2 == 1 {
                        painter.rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 4),
                        );
                    }

                    let indent = (app.studio.project.part_depth(part.id) as f32 * 8.0).min(24.0);
                    painter.text(
                        Pos2::new(full_rect.min.x + 8.0 + indent, yc),
                        egui::Align2::LEFT_CENTER,
                        &part.name,
                        FontId::proportional(11.5),
                        if is_active {
                            ACCENT_AMBER
                        } else {
                            Color32::from_rgb(200, 208, 222)
                        },
                    );

                    painter.line_segment(
                        [Pos2::new(tracks_x0, yc), Pos2::new(tracks_x1, yc)],
                        Stroke::new(1.0_f32, Color32::from_rgb(42, 48, 60)),
                    );

                    if let Some(clip) = app.studio.project.active_animation() {
                        if let Some(track) = clip.track(part.id) {
                            for kf in &track.keyframes {
                                let kx = frame_to_x(kf.frame as f32);
                                let r = 5.0;
                                let pts = vec![
                                    Pos2::new(kx, yc - r),
                                    Pos2::new(kx + r, yc),
                                    Pos2::new(kx, yc + r),
                                    Pos2::new(kx - r, yc),
                                ];
                                let col = match kf.interp {
                                    Interpolation::EaseInOut => ACCENT_AMBER,
                                    Interpolation::Linear => Color32::from_rgb(80, 205, 255),
                                    Interpolation::Step => Color32::from_rgb(190, 120, 255),
                                };
                                let is_curr = is_active && kf.frame == app.anim.current_frame_u32();
                                painter.add(egui::Shape::convex_polygon(
                                    pts,
                                    col,
                                    Stroke::new(
                                        if is_curr { 1.6_f32 } else { 0.8_f32 },
                                        if is_curr {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(18, 20, 26)
                                        },
                                    ),
                                ));
                            }
                        }
                    }
                }

                let px = frame_to_x(app.anim.frame);
                painter.line_segment(
                    [
                        Pos2::new(px, full_rect.min.y),
                        Pos2::new(px, full_rect.max.y),
                    ],
                    Stroke::new(2.0_f32, Color32::from_rgb(240, 82, 86)),
                );
                painter.circle_filled(
                    Pos2::new(px, full_rect.min.y + 6.0),
                    5.0,
                    Color32::from_rgb(240, 82, 86),
                );
            });
        });
}
