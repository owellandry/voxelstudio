use crate::domain::entities::voxel::VOXEL_SIZES_CM;
use crate::routes::public::TemplateId;
use crate::shared::theme::{ACCENT_AMBER, ACCENT_BLUE, BG_ELEVATED, BORDER_SUBTLE, TEXT_MUTED};
use crate::shared::types::StudioMode;
use crate::ui::app::VoxelStudioApp;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as icons;

pub fn render(app: &mut VoxelStudioApp, ctx: &egui::Context) {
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
                                RichText::new(if app.studio.dirty {
                                    "VOXELSTUDIO *"
                                } else {
                                    "VOXELSTUDIO"
                                })
                                .strong()
                                .size(12.5)
                                .color(Color32::WHITE),
                            );
                        });
                    });

                ui.add_space(4.0);

                ui.menu_button("Archivo", |ui| {
                    if ui
                        .button(format!("{}  Plantilla Humanoide (.vxls)", icons::PERSON))
                        .clicked()
                    {
                        app.request_template(TemplateId::HumanoidVxls);
                        ui.close_menu();
                    }
                    if ui
                        .button(format!("{}  Nuevo Modelo Voxel Libre", icons::GRID_FOUR))
                        .clicked()
                    {
                        app.request_template(TemplateId::BlankScene);
                        ui.close_menu();
                    }
                    if ui
                        .button(format!("{}  Nuevo Objeto 16x16x16", icons::CUBE))
                        .clicked()
                    {
                        app.request_template(TemplateId::SmallProp);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(format!(
                            "{}  Abrir (.vxls / .vxst / .vox)...",
                            icons::FOLDER_OPEN
                        ))
                        .clicked()
                    {
                        ui.close_menu();
                        app.request_open_project();
                    }
                    if ui
                        .button(format!(
                            "{}  Guardar (.vxls comprimido)",
                            icons::FLOPPY_DISK
                        ))
                        .clicked()
                    {
                        ui.close_menu();
                        app.save_project_dialog(false);
                    }
                    if ui
                        .button(format!(
                            "{}  Guardar Como (.vxls / .vxst)...",
                            icons::FLOPPY_DISK
                        ))
                        .clicked()
                    {
                        ui.close_menu();
                        app.save_project_dialog(true);
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  Exportar OBJ + MTL...", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_obj_dialog();
                    }
                    if ui
                        .button(format!("{}  Exportar PLY con Colores...", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_ply_dialog();
                    }
                    if ui
                        .button(format!("{}  Exportar MagicaVoxel (.vox)...", icons::EXPORT))
                        .clicked()
                    {
                        ui.close_menu();
                        app.export_vox_dialog();
                    }
                });

                ui.menu_button("Edición", |ui| {
                    if ui
                        .add_enabled(
                            !app.studio.undo_stack.is_empty(),
                            egui::Button::new(format!(
                                "{}  Deshacer (Ctrl+Z)",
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
                            egui::Button::new(format!(
                                "{}  Rehacer (Ctrl+Y)",
                                icons::ARROW_CLOCKWISE
                            )),
                        )
                        .clicked()
                    {
                        app.redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}  Voltear Parte en X", icons::FLIP_HORIZONTAL))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = "La parte activa está bloqueada".to_string();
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
                        .button(format!("{}  Ahuecar Parte (Hollow)", icons::CUBE_FOCUS))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = "La parte activa está bloqueada".to_string();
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
                        .button(format!("{}  Vaciar Parte Activa", icons::TRASH))
                        .clicked()
                    {
                        if app.studio.project.active_part().is_some_and(|part| part.locked) {
                            app.studio.status_msg = "La parte activa está bloqueada".to_string();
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

                ui.menu_button("Vista", |ui| {
                    ui.checkbox(&mut app.show_grid, "Grilla del Piso (G)");
                    ui.checkbox(&mut app.show_axes, "Ejes X / Y / Z");
                    ui.checkbox(&mut app.show_voxel_edges, "Bordes de Vóxel");
                    ui.checkbox(&mut app.show_part_bounds, "Caja de Parte y Pivote");
                    ui.checkbox(&mut app.focus_active_part, "Atenuar Partes Inactivas");
                    ui.separator();
                    if ui.button("Vista 3/4").clicked() {
                        app.camera
                            .frame_project_at(&app.studio.project, 0.55, 0.28);
                        ui.close_menu();
                    }
                    if ui.button("Centrar Cámara (F)").clicked() {
                        app.camera.frame_project(&app.studio.project);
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
                                RichText::new(format!("1 {} Modelado", icons::PAINT_BRUSH))
                                    .small()
                                    .strong()
                                    .color(if is_mod { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_mod {
                                Color32::from_rgb(52, 104, 196)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui
                                .add(mod_btn)
                                .on_hover_text("Modo Modelado (Ctrl+1)")
                                .clicked()
                            {
                                app.switch_to_modeling();
                            }

                            let is_rig = app.mode == StudioMode::Rig;
                            let rig_btn = egui::Button::new(
                                RichText::new(format!("2 {} Rig", icons::ARROWS_OUT_CARDINAL))
                                    .small()
                                    .strong()
                                    .color(if is_rig { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_rig {
                                Color32::from_rgb(65, 112, 136)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui
                                .add(rig_btn)
                                .on_hover_text("Modo Rig: jerarquía y pivotes (Ctrl+2)")
                                .clicked()
                            {
                                app.switch_to_rig();
                            }

                            let is_anim = app.mode == StudioMode::Animation;
                            let anim_btn = egui::Button::new(
                                RichText::new(format!("3 {} Animación", icons::FILM_SLATE))
                                    .small()
                                    .strong()
                                    .color(if is_anim { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if is_anim {
                                Color32::from_rgb(186, 112, 32)
                            } else {
                                Color32::TRANSPARENT
                            });
                            if ui
                                .add(anim_btn)
                                .on_hover_text("Modo Animación (Ctrl+3)")
                                .clicked()
                            {
                                app.switch_to_animation();
                            }
                        });
                    });

                ui.separator();

                if ui
                    .button(icons::FOLDER_OPEN)
                    .on_hover_text("Abrir proyecto (.vxls / .vxst / .vox)")
                    .clicked()
                {
                    app.request_open_project();
                }
                if ui
                    .button(icons::FLOPPY_DISK)
                    .on_hover_text("Guardar proyecto (.vxls)")
                    .clicked()
                {
                    app.save_project_dialog(false);
                }
                if ui
                    .button(format!("{} OBJ", icons::EXPORT))
                    .on_hover_text("Exportar malla 3D (.obj + .mtl)")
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
                    .on_hover_text("Deshacer (Ctrl+Z)")
                    .clicked()
                {
                    app.undo();
                }
                if ui
                    .add_enabled(
                        !app.studio.redo_stack.is_empty(),
                        egui::Button::new(icons::ARROW_CLOCKWISE),
                    )
                    .on_hover_text("Rehacer (Ctrl+Y)")
                    .clicked()
                {
                    app.redo();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let current_voxel_size = app.studio.project.voxel_size_cm;
                    let mut selected_voxel_size = current_voxel_size;
                    let selected_label = if current_voxel_size == 0.25 {
                        "0.25 cm / voxel"
                    } else if current_voxel_size == 0.5 {
                        "0.5 cm / voxel"
                    } else {
                        "1 cm / voxel"
                    };
                    egui::ComboBox::from_id_salt("voxel_size_cm")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            for size_cm in VOXEL_SIZES_CM {
                                let label = if size_cm == 1.0 {
                                    "1 cm / voxel".to_string()
                                } else {
                                    format!("{size_cm:.2} cm / voxel")
                                };
                                ui.selectable_value(&mut selected_voxel_size, size_cm, label);
                            }
                        })
                        .response
                        .on_hover_text(
                            "Resolución física. Al cambiarla, la cuadrícula se subdivide o combina conservando el tamaño del modelo.",
                        );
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
                                RichText::new(format!(
                                    "{} {} vóxeles",
                                    icons::CUBE,
                                    app.studio.project.total_voxels()
                                ))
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
