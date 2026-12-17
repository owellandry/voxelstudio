use crate::shared::theme::{ACCENT_BLUE, BG_CARD, BORDER_SUBTLE, TEXT_MUTED};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use glam::{Mat4, Vec3};

pub fn studio_card(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).color(ACCENT_BLUE).size(15.0));
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(13.0)
                        .color(Color32::from_rgb(232, 237, 246)),
                );
            });
            ui.add_space(4.0);
            add_contents(ui);
        });
}

#[derive(Clone, Copy, Default)]
pub struct DragCommit {
    pub changed: bool,
    pub started: bool,
    pub finished: bool,
}

impl std::ops::BitOrAssign for DragCommit {
    fn bitor_assign(&mut self, rhs: Self) {
        self.changed |= rhs.changed;
        self.started |= rhs.started;
        self.finished |= rhs.finished;
    }
}

pub fn drag_commit(response: &egui::Response) -> DragCommit {
    DragCommit {
        changed: response.changed(),
        started: response.drag_started() || (response.changed() && !response.dragged()),
        finished: response.drag_stopped() || response.lost_focus(),
    }
}

pub fn axis_xyz_row(
    ui: &mut egui::Ui,
    label: &str,
    values: &mut [f32; 3],
    speed: f64,
    range: Option<std::ops::RangeInclusive<f32>>,
) -> DragCommit {
    let mut commit = DragCommit::default();
    if !label.is_empty() {
        ui.label(RichText::new(label).small().color(TEXT_MUTED));
    }
    ui.columns(3, |cols| {
        let specs = [
            ("X", Color32::from_rgb(218, 72, 76)),
            ("Y", Color32::from_rgb(72, 186, 104)),
            ("Z", Color32::from_rgb(76, 140, 255)),
        ];
        for i in 0..3 {
            cols[i].horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                egui::Frame::NONE
                    .fill(specs[i].1)
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(specs[i].0)
                                .strong()
                                .size(11.0)
                                .color(Color32::WHITE),
                        );
                    });
                let mut dv = egui::DragValue::new(&mut values[i]).speed(speed);
                if let Some(r) = &range {
                    dv = dv.range(r.clone());
                }
                let response = ui.add_sized([ui.available_width(), 20.0], dv);
                commit |= drag_commit(&response);
            });
        }
    });
    commit
}

pub fn axis_int_xyz_row(
    ui: &mut egui::Ui,
    label: &str,
    values: &mut [i32; 3],
    range: std::ops::RangeInclusive<i32>,
) -> DragCommit {
    let mut commit = DragCommit::default();
    ui.label(RichText::new(label).small().color(TEXT_MUTED));
    ui.columns(3, |cols| {
        let specs = [
            ("W", Color32::from_rgb(218, 72, 76)),
            ("H", Color32::from_rgb(72, 186, 104)),
            ("D", Color32::from_rgb(76, 140, 255)),
        ];
        for i in 0..3 {
            cols[i].horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                egui::Frame::NONE
                    .fill(specs[i].1)
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(specs[i].0)
                                .strong()
                                .size(11.0)
                                .color(Color32::WHITE),
                        );
                    });
                let dv = egui::DragValue::new(&mut values[i]).range(range.clone());
                let response = ui.add_sized([ui.available_width(), 20.0], dv);
                commit |= drag_commit(&response);
            });
        }
    });
    commit
}

pub fn tool_rail_button(
    ui: &mut egui::Ui,
    icon: &str,
    shortcut: &str,
    tooltip: &str,
    selected: bool,
) -> bool {
    let size = Vec2::splat(40.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();

    let bg = if selected {
        Color32::from_rgb(52, 104, 196)
    } else if hovered {
        Color32::from_rgb(48, 55, 70)
    } else {
        Color32::from_rgb(33, 38, 48)
    };
    let stroke = if selected {
        Stroke::new(1.5_f32, Color32::from_rgb(122, 174, 255))
    } else if hovered {
        Stroke::new(1.0_f32, Color32::from_rgb(86, 98, 122))
    } else {
        Stroke::new(1.0_f32, BORDER_SUBTLE)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(7), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        stroke,
        egui::StrokeKind::Inside,
    );

    painter.text(
        rect.center() - egui::vec2(0.0, 2.0),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(19.0),
        if selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(218, 224, 236)
        },
    );

    painter.text(
        rect.right_bottom() - egui::vec2(4.0, 2.0),
        egui::Align2::RIGHT_BOTTOM,
        shortcut,
        FontId::proportional(9.5),
        if selected {
            Color32::from_rgb(215, 232, 255)
        } else {
            TEXT_MUTED
        },
    );

    resp.on_hover_text(tooltip).clicked()
}

pub fn draw_orientation_gizmo(
    ui: &mut egui::Ui,
    gizmo_rect: Rect,
    view_matrix: Mat4,
) -> Option<(f32, f32)> {
    let resp = ui.allocate_rect(gizmo_rect, egui::Sense::click());
    let center = gizmo_rect.center();
    let radius = gizmo_rect.width().min(gizmo_rect.height()) * 0.36;
    let painter = ui.painter();

    let bg_alpha = if resp.hovered() { 185 } else { 125 };
    painter.circle_filled(
        center,
        radius + 13.0,
        Color32::from_rgba_unmultiplied(20, 24, 31, bg_alpha),
    );
    painter.circle_stroke(
        center,
        radius + 13.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(64, 74, 92, 130)),
    );

    struct AxisHandle {
        dir: Vec3,
        label: &'static str,
        color: Color32,
        positive: bool,
        target_yaw: f32,
        target_pitch: f32,
    }

    let handles = [
        AxisHandle {
            dir: Vec3::X,
            label: "X",
            color: Color32::from_rgb(236, 78, 84),
            positive: true,
            target_yaw: std::f32::consts::FRAC_PI_2,
            target_pitch: 0.04,
        },
        AxisHandle {
            dir: -Vec3::X,
            label: "-X",
            color: Color32::from_rgb(160, 56, 62),
            positive: false,
            target_yaw: -std::f32::consts::FRAC_PI_2,
            target_pitch: 0.04,
        },
        AxisHandle {
            dir: Vec3::Y,
            label: "Y",
            color: Color32::from_rgb(80, 212, 114),
            positive: true,
            target_yaw: 0.0,
            target_pitch: 1.48,
        },
        AxisHandle {
            dir: -Vec3::Y,
            label: "-Y",
            color: Color32::from_rgb(56, 140, 78),
            positive: false,
            target_yaw: 0.0,
            target_pitch: -1.48,
        },
        AxisHandle {
            dir: Vec3::Z,
            label: "Z",
            color: Color32::from_rgb(78, 152, 255),
            positive: true,
            target_yaw: 0.0,
            target_pitch: 0.06,
        },
        AxisHandle {
            dir: -Vec3::Z,
            label: "-Z",
            color: Color32::from_rgb(52, 102, 178),
            positive: false,
            target_yaw: std::f32::consts::PI,
            target_pitch: 0.06,
        },
    ];

    let mut projected: Vec<(usize, Pos2, f32)> = handles
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let v = view_matrix.transform_vector3(h.dir);
            let pos = Pos2::new(center.x + v.x * radius, center.y - v.y * radius);
            (i, pos, v.z)
        })
        .collect();

    projected.sort_by(|a, b| a.2.total_cmp(&b.2));

    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    let mut clicked_view = None;

    for (idx, pos, z) in &projected {
        let h = &handles[*idx];
        let depth_alpha = ((z + 1.0) * 0.5).clamp(0.35, 1.0);
        let r_dot = if h.positive { 9.5 } else { 6.5 };

        if h.positive {
            let line_col = Color32::from_rgba_unmultiplied(
                h.color.r(),
                h.color.g(),
                h.color.b(),
                (215.0 * depth_alpha) as u8,
            );
            painter.line_segment([center, *pos], Stroke::new(2.0_f32, line_col));
        }

        let is_hover = hover_pos.is_some_and(|hp| hp.distance(*pos) <= r_dot + 3.0);
        let fill = if is_hover {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(
                h.color.r(),
                h.color.g(),
                h.color.b(),
                (245.0 * depth_alpha) as u8,
            )
        };
        painter.circle_filled(*pos, if is_hover { r_dot + 1.5 } else { r_dot }, fill);

        if h.positive {
            painter.text(
                *pos,
                egui::Align2::CENTER_CENTER,
                h.label,
                FontId::proportional(10.0),
                if is_hover {
                    Color32::BLACK
                } else {
                    Color32::from_rgb(15, 18, 24)
                },
            );
        }

        if resp.clicked() && is_hover {
            clicked_view = Some((h.target_yaw, h.target_pitch));
        }
    }

    clicked_view
}
