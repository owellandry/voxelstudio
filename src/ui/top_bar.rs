use crate::domain::entities::voxel::VOXEL_SIZES_CM;
use crate::routes::public::TemplateId;
use crate::shared::theme::{ACCENT_AMBER, ACCENT_BLUE, BG_ELEVATED, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::StudioMode;
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as icons;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
    let brand_txt = app
        .studio
        .i18n
        .t(if app.studio.dirty {
            "app.brand_dirty"
        } else {
            "app.brand"
        })
        .to_string();
    let menu_file = app.studio.i18n.t("menu.file").to_string();
    let menu_edit = app.studio.i18n.t("menu.edit").to_string();
    let menu_view = app.studio.i18n.t("menu.view").to_string();
    let menu_settings = app.studio.i18n.t("menu.settings").to_string();

    let tpl_humanoid = app.studio.i18n.t("file.template_humanoid").to_string();
    let tpl_blank = app.studio.i18n.t("file.template_blank").to_string();
    let tpl_prop = app.studio.i18n.t("file.template_prop").to_string();
    let file_open = app.studio.i18n.t("file.open").to_string();
    let file_save = app.studio.i18n.t("file.save").to_string();
    let file_save_as = app.studio.i18n.t("file.save_as").to_string();
    let file_export_obj = app.studio.i18n.t("file.export_obj").to_string();
    let file_export_ply = app.studio.i18n.t("file.export_ply").to_string();
    let file_export_vox = app.studio.i18n.t("file.export_vox").to_string();

    let edit_undo = app.studio.i18n.t("edit.undo").to_string();
    let edit_redo = app.studio.i18n.t("edit.redo").to_string();
    let edit_flip_x = app.studio.i18n.t("edit.flip_x").to_string();
    let edit_hollow = app.studio.i18n.t("edit.hollow").to_string();
    let edit_clear = app.studio.i18n.t("edit.clear_part").to_string();
    let part_locked_msg = app.studio.i18n.t("status.part_locked").to_string();

    let view_grid = app.studio.i18n.t("view.grid").to_string();
    let view_axes = app.studio.i18n.t("view.axes").to_string();
    let view_edges = app.studio.i18n.t("view.voxel_edges").to_string();
    let view_bounds = app.studio.i18n.t("view.part_bounds").to_string();
    let view_focus = app.studio.i18n.t("view.focus_active").to_string();
    let view_34 = app.studio.i18n.t("view.view_34").to_string();
    let view_center = app.studio.i18n.t("view.center_camera").to_string();

    let settings_quick_lang = app.studio.i18n.t("settings.menu_quick_lang").to_string();
    let settings_reload = app.studio.i18n.t("settings.menu_reload").to_string();
    let settings_prefs = app.studio.i18n.t("settings.menu_language_prefs").to_string();
    let languages = app.studio.i18n.languages.clone();
    let current_lang = app.studio.i18n.current_lang.clone();

    let mode_modeling = app.studio.i18n.t("mode.modeling").to_string();
    let mode_modeling_tip = app.studio.i18n.t("mode.modeling_tip").to_string();
    let mode_rig = app.studio.i18n.t("mode.rig").to_string();
    let mode_rig_tip = app.studio.i18n.t("mode.rig_tip").to_string();
    let mode_anim = app.studio.i18n.t("mode.animation").to_string();
    let mode_anim_tip = app.studio.i18n.t("mode.animation_tip").to_string();

    let open_tip = app.studio.i18n.t("topbar.open_tip").to_string();
    let save_tip = app.studio.i18n.t("topbar.save_tip").to_string();
    let export_obj_btn = app.studio.i18n.t("topbar.export_obj_btn").to_string();
    let export_obj_tip = app.studio.i18n.t("topbar.export_obj_tip").to_string();
    let undo_tip = app.studio.i18n.t("topbar.undo_tip").to_string();
    let redo_tip = app.studio.i18n.t("topbar.redo_tip").to_string();
    let voxel_size_1cm = app.studio.i18n.t("topbar.voxel_size_1cm").to_string();
    let voxel_size_tip = app.studio.i18n.t("topbar.voxel_size_tip").to_string();
    let total_voxels_str = app.studio.project.total_voxels().to_string();
    let voxels_count_lbl = app
        .studio
        .i18n
        .tf("topbar.voxels_count", &[("count", &total_voxels_str)]);

    egui::TopBottomPanel::top("top_bar")
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(20, 23, 29))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(10, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(38, 68, 122))
                    .stroke(Stroke::new(1.0_f32, ACCENT_BLUE))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(RichText::new(icons::CUBE).color(Color32::WHITE).size(14.0));
                            ui.label(
                                RichText::new(&brand_txt)
                                    .strong()
                                    .size(12.5)
                                    .color(Color32::WHITE),
                            );
                        });
                    });

                ui.add_space(4.0);

                ui.menu_button(&menu_file, |ui| {
                    if ui
                        .button(format!("{}  {tpl_humanoid}", icons::PERSON))
                        .clicked()
                    {
                        app.request_template(TemplateId::HumanoidVxls);
                        ui.close_menu();
                    }
                    if ui
                        .button(format!("{}  {tpl_blank}", icons::GRID_FOUR))
                        .clicked()
                    {
                        app.request_template(TemplateId::BlankScene);
                        ui.close_menu();
                    }
                    if ui.button(format!("{}  {tpl_prop}", icons::CUBE)).clicked() {
                        app.request_template(TemplateId::SmallProp);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  {file_open}", icons::FOLDER_OPEN))
                        .clicked()
                    {
                        ui.close_menu();
                        app.request_open_project();
                    }
                    if ui
                        .button(format!("{}  {file_save}", icons::FLOPPY_DISK))
                        .clicked()
                    {
                        ui.close_menu();
                        app.save_project_dialog(false);
                    }
                    if ui
                        .button(format!("{}  {file_save_as}", icons::FLOPPY_DISK))
                        .clicked()
                    {
                        ui.close_menu();
                        app.save_project_dialog(true);
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  {file_export_obj}", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_obj_dialog();
                    }
                    if ui
                        .button(format!("{}  {file_export_ply}", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_ply_dialog();
                    }
                    if ui
                        .button(format!("{}  {file_export_vox}", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_vox_dialog();
                    }
                });

                ui.menu_button(&menu_edit, |ui| {
                    if ui
                        .add_enabled(
                            !app.studio.undo_stack.is_empty(),
                            egui::Button::new(format!(
                                "{}  {edit_undo}",
                                icons::ARROW_COUNTER_CLOCKWISE
                            )),
                        )
                        .clicked()
                    {
                        app.undo();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            !app.studio.redo_stack.is_empty(),
                            egui::Button::new(format!("{}  {edit_redo}", icons::ARROW_CLOCKWISE)),
                        )
                        .clicked()
                    {
                        app.redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  {edit_flip_x}", icons::FLIP_HORIZONTAL))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = part_locked_msg.clone();
                        } else if app.studio.project.active_part().is_some() {
                            app.studio.push_undo();
                            if let Some(p) = app.studio.project.active_part_mut() {
                                p.flip_x();
                                let id = p.id;
                                app.sync_gpu_part(id);
                            }
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button(format!("{}  {edit_hollow}", icons::CUBE_FOCUS))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = part_locked_msg.clone();
                        } else if app.studio.project.active_part().is_some() {
                            app.studio.push_undo();
                            if let Some(p) = app.studio.project.active_part_mut() {
                                p.hollow();
                                let id = p.id;
                                app.sync_gpu_part(id);
                            }
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button(format!("{}  {edit_clear}", icons::TRASH))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = part_locked_msg.clone();
                        } else if app.studio.project.active_part().is_some() {
                            app.studio.push_undo();
                            if let Some(p) = app.studio.project.active_part_mut() {
                                p.voxels.clear();
                                let id = p.id;
                                app.sync_gpu_part(id);
                            }
                        }
                        ui.close_menu();
                    }
                });

                ui.menu_button(&menu_view, |ui| {
                    ui.checkbox(&mut app.show_grid, &view_grid);
                    ui.checkbox(&mut app.show_axes, &view_axes);
                    ui.checkbox(&mut app.show_voxel_edges, &view_edges);
                    ui.checkbox(&mut app.show_part_bounds, &view_bounds);
                    ui.checkbox(&mut app.focus_active_part, &view_focus);
                    ui.separator();
                    if ui.button(&view_34).clicked() {
                        app.camera
                            .frame_project_at(&app.studio.project, 0.55, 0.28);
                        ui.close_menu();
                    }
                    if ui.button(&view_center).clicked() {
                        app.camera.frame_project(&app.studio.project);
                        ui.close_menu();
                    }
                });

                ui.menu_button(&menu_settings, |ui| {
                    ui.menu_button(format!("{}  {settings_quick_lang}", icons::GLOBE), |ui| {
                        for lang in &languages {
                            let label = format!("{} ({})", lang.native_name, lang.code);
                            if ui
                                .selectable_label(lang.code == current_lang, label)
                                .clicked()
                            {
                                app.change_language(&lang.code);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui
                        .button(format!("{}  {settings_reload}", icons::ARROWS_CLOCKWISE))
                        .clicked()
                    {
                        app.reload_translations();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  {settings_prefs}", icons::GEAR))
                        .clicked()
                    {
                        app.settings_feedback = None;
                        app.settings_open = true;
                        ui.close_menu();
                    }
                });

                ui.separator();

                egui::Frame::NONE
                    .fill(Color32::from_rgb(28, 32, 40))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(3, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let is_mod = app.mode == StudioMode::Modeling;
                            let mod_btn = egui::Button::new(
                                RichText::new(format!("1 {} {mode_modeling}", icons::PAINT_BRUSH))
                                    .small()
                                    .strong()
                                    .color(if is_mod { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_mod {
                                Color32::from_rgb(52, 104, 196)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui.add(mod_btn).on_hover_text(&mode_modeling_tip).clicked() {
                                app.switch_to_modeling();
                            }

                            let is_rig = app.mode == StudioMode::Rig;
                            let rig_btn = egui::Button::new(
                                RichText::new(format!(
                                    "2 {} {mode_rig}",
                                    icons::ARROWS_OUT_CARDINAL
                                ))
                                .small()
                                .strong()
                                .color(if is_rig { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_rig {
                                Color32::from_rgb(65, 112, 136)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui.add(rig_btn).on_hover_text(&mode_rig_tip).clicked() {
                                app.switch_to_rig();
                            }

                            let is_anim = app.mode == StudioMode::Animation;
                            let anim_btn = egui::Button::new(
                                RichText::new(format!("3 {} {mode_anim}", icons::FILM_SLATE))
                                    .small()
                                    .strong()
                                    .color(if is_anim { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_anim {
                                Color32::from_rgb(186, 112, 32)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui.add(anim_btn).on_hover_text(&mode_anim_tip).clicked() {
                                app.switch_to_animation();
                            }
                        });
                    });

                ui.separator();

                if ui
                    .button(icons::FOLDER_OPEN)
                    .on_hover_text(&open_tip)
                    .clicked()
                {
                    app.request_open_project();
                }
                if ui
                    .button(icons::FLOPPY_DISK)
                    .on_hover_text(&save_tip)
                    .clicked()
                {
                    app.save_project_dialog(false);
                }
                if ui
                    .button(format!("{} {export_obj_btn}", icons::EXPORT))
                    .on_hover_text(&export_obj_tip)
                    .clicked()
                {
                    app.export_obj_dialog();
                }

                ui.separator();
                if ui
                    .add_enabled(
                        !app.studio.undo_stack.is_empty(),
                        egui::Button::new(icons::ARROW_COUNTER_CLOCKWISE),
                    )
                    .on_hover_text(&undo_tip)
                    .clicked()
                {
                    app.undo();
                }
                if ui
                    .add_enabled(
                        !app.studio.redo_stack.is_empty(),
                        egui::Button::new(icons::ARROW_CLOCKWISE),
                    )
                    .on_hover_text(&redo_tip)
                    .clicked()
                {
                    app.redo();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let current_voxel_size = app.studio.project.voxel_size_cm;
                    let mut selected_voxel_size = current_voxel_size;
                    let selected_label = if current_voxel_size == 1.0 {
                        voxel_size_1cm.clone()
                    } else {
                        let size_str = format!("{current_voxel_size:.2}");
                        app.studio
                            .i18n
                            .tf("topbar.voxel_size_fmt", &[("size", &size_str)])
                    };
                    egui::ComboBox::from_id_salt("voxel_size_cm")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            for size_cm in VOXEL_SIZES_CM {
                                let label = if size_cm == 1.0 {
                                    voxel_size_1cm.clone()
                                } else {
                                    let size_str = format!("{size_cm:.2}");
                                    app.studio
                                        .i18n
                                        .tf("topbar.voxel_size_fmt", &[("size", &size_str)])
                                };
                                ui.selectable_value(&mut selected_voxel_size, size_cm, label);
                            }
                        })
                        .response
                        .on_hover_text(&voxel_size_tip);
                    if selected_voxel_size != current_voxel_size {
                        match app.studio.project.can_set_voxel_size_cm(selected_voxel_size) {
                            Ok(()) => {
                                app.studio.push_undo();
                                if let Err(error) = app
                                    .studio
                                    .project
                                    .set_voxel_size_cm(selected_voxel_size)
                                {
                                    app.studio.rollback_undo();
                                    app.studio.status_msg = error;
                                } else {
                                    app.sync_gpu_all();
                                    app.camera.frame_project(&app.studio.project);
                                }
                            }
                            Err(error) => app.studio.status_msg = error,
                        }
                    }

                    egui::Frame::NONE
                        .fill(BG_ELEVATED)
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} {voxels_count_lbl}", icons::CUBE))
                                    .small()
                                    .color(Color32::from_rgb(195, 206, 224)),
                            );
                        });

                    if let Some(p) = app.studio.project.active_part() {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(48, 38, 22))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(148, 102, 32)))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{} {}", icons::STACK, p.name))
                                        .small()
                                        .strong()
                                        .color(ACCENT_AMBER),
                                );
                            });
                    }
                });
            });
        });
}
