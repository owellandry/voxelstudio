use crate::shared::components::{studio_card, tool_rail_button};
use crate::shared::theme::{ACCENT_BLUE, BG_PANEL, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::{StudioMode, ToolKind};
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as icons;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
    if app.mode != StudioMode::Modeling {
        return;
    }
    let panel_title = app.studio.i18n.t("tools.panel_title").to_string();
    let brush_title = app.studio.i18n.t("tools.brush_symmetry_title").to_string();
    let size_label = app.studio.i18n.t("tools.size_label").to_string();
    let mirror_label = app.studio.i18n.t("tools.mirror_label").to_string();
    let palette_title = app.studio.i18n.t("tools.palette_title").to_string();

    let tool_specs = [
        (ToolKind::Add, icons::CUBE, "1"),
        (ToolKind::Erase, icons::ERASER, "2"),
        (ToolKind::Paint, icons::PAINT_BRUSH, "3"),
        (ToolKind::Fill, icons::PAINT_BUCKET, "4"),
        (ToolKind::BoxAdd, icons::BOUNDING_BOX, "5"),
        (ToolKind::BoxErase, icons::SELECTION, "6"),
        (ToolKind::Eyedropper, icons::EYEDROPPER, "7"),
    ];
    let tool_tips: Vec<String> = tool_specs
        .iter()
        .map(|(t, _, _)| {
            format!(
                "{}\n{}",
                t.label(&app.studio.i18n),
                t.short_desc(&app.studio.i18n)
            )
        })
        .collect();
    let active_tool_label = app.studio.tool.label(&app.studio.i18n).to_string();
    let active_tool_desc = app.studio.tool.short_desc(&app.studio.i18n).to_string();
    let selected_idx_str = app.studio.selected_color.to_string();
    let swatch_label = app
        .studio
        .i18n
        .tf("tools.swatch_label", &[("idx", &selected_idx_str)]);

    egui::SidePanel::left("tools_panel")
        .default_width(236.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::same(10)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                studio_card(ui, icons::PAINT_BRUSH, &panel_title, |ui| {
                    egui::Grid::new("tool_grid")
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            for (idx, (t, icon, key)) in tool_specs.iter().enumerate() {
                                if tool_rail_button(
                                    ui,
                                    icon,
                                    key,
                                    &tool_tips[idx],
                                    app.studio.tool == *t,
                                ) {
                                    if app.studio.tool != *t {
                                        app.studio.reset_interaction_state();
                                        app.studio.tool = *t;
                                    } else {
                                        app.studio.box_drag_start = None;
                                    }
                                }
                                if (idx + 1) % 4 == 0 {
                                    ui.end_row();
                                }
                            }
                        });

                    ui.add_space(4.0);
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(24, 28, 36))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&active_tool_label)
                                    .strong()
                                    .small()
                                    .color(ACCENT_BLUE),
                            );
                            ui.label(RichText::new(&active_tool_desc).small().color(TEXT_MUTED));
                        });
                });

                ui.add_space(8.0);

                studio_card(ui, icons::SLIDERS, &brush_title, |ui| {
                    ui.label(RichText::new(&size_label).small().color(TEXT_MUTED));
                    ui.columns(3, |cols| {
                        for (i, (r, lbl)) in [(1, "1×1"), (2, "3×3"), (3, "5×5")].iter().enumerate()
                        {
                            let sel = app.studio.brush_size == *r;
                            let btn = egui::Button::new(*lbl)
                                .min_size(egui::vec2(cols[i].available_width(), 24.0))
                                .selected(sel);
                            if cols[i].add(btn).clicked() {
                                app.studio.brush_size = *r;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(RichText::new(&mirror_label).small().color(TEXT_MUTED));
                    ui.columns(3, |cols| {
                        let specs = [
                            (
                                "X",
                                Color32::from_rgb(200, 62, 68),
                                &mut app.studio.mirror.x,
                            ),
                            (
                                "Y",
                                Color32::from_rgb(60, 168, 92),
                                &mut app.studio.mirror.y,
                            ),
                            (
                                "Z",
                                Color32::from_rgb(64, 126, 232),
                                &mut app.studio.mirror.z,
                            ),
                        ];
                        for (i, (lbl, col, flag)) in specs.into_iter().enumerate() {
                            let active = *flag;
                            let mut btn = egui::Button::new(
                                RichText::new(format!("{} {}", icons::FLIP_HORIZONTAL, lbl))
                                    .strong()
                                    .color(if active { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .min_size(egui::vec2(cols[i].available_width(), 26.0));
                            if active {
                                btn = btn.fill(col);
                            }
                            if cols[i].add(btn).clicked() {
                                *flag = !*flag;
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                studio_card(ui, icons::PALETTE, &palette_title, |ui| {
                    let color_index = app.studio.selected_color as usize;
                    let before_rgba = app.studio.project.color_rgba(app.studio.selected_color);
                    let mut rgba = before_rgba;
                    let mut srgba =
                        Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
                    ui.horizontal(|ui| {
                        let color_response = ui.color_edit_button_srgba(&mut srgba);
                        if color_response.changed() {
                            rgba = [srgba.r(), srgba.g(), srgba.b(), 255];
                            if app.studio.gesture_is_idle() {
                                app.studio.project.palette[color_index] = before_rgba;
                                app.studio.begin_gesture_named("palette");
                            }
                            app.studio.project.palette[color_index] = rgba;
                            app.sync_gpu_all();
                        }
                        if !ui.input(|i| i.pointer.any_down()) && !color_response.changed() {
                            app.studio.end_gesture_named("palette");
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(&swatch_label).strong().small());
                            ui.label(
                                RichText::new(format!(
                                    "#{:02X}{:02X}{:02X}",
                                    rgba[0], rgba[1], rgba[2]
                                ))
                                .small()
                                .color(TEXT_MUTED),
                            );
                        });
                    });

                    ui.add_space(6.0);

                    let cols = 8;
                    let swatch_size = egui::vec2(21.5, 21.5);
                    egui::Grid::new("palette_grid")
                        .spacing([3.0, 3.0])
                        .show(ui, |ui| {
                            for idx in 1u8..=64 {
                                let c = app.studio.project.color_rgba(idx);
                                let fill = Color32::from_rgb(c[0], c[1], c[2]);
                                let is_sel = app.studio.selected_color == idx;

                                let (rect, resp) =
                                    ui.allocate_exact_size(swatch_size, egui::Sense::click());
                                ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                                if is_sel {
                                    ui.painter().rect_stroke(
                                        rect.expand(1.5),
                                        CornerRadius::same(5),
                                        Stroke::new(2.0_f32, Color32::WHITE),
                                        egui::StrokeKind::Outside,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(4),
                                        Stroke::new(1.5_f32, Color32::from_rgb(200, 215, 240)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if resp.clicked() {
                                    app.studio.selected_color = idx;
                                }
                                if idx % cols == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });
            });
        });
}
