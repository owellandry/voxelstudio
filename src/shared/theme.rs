use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub const BG_PANEL: Color32 = Color32::from_rgb(24, 27, 34);
pub const BG_CARD: Color32 = Color32::from_rgb(31, 35, 44);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(41, 46, 58);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(46, 53, 66);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(76, 140, 255);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 176, 65);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(148, 158, 176);

pub fn apply_studio_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(7.0, 6.0);
    style.spacing.button_padding = egui::vec2(9.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(10);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(17, 19, 24);
    visuals.faint_bg_color = Color32::from_rgb(28, 32, 40);

    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);
    visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(218, 224, 235));

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 43, 54);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(52, 60, 74));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(225, 230, 240));

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(50, 57, 72);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(92, 128, 196));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = Color32::from_rgb(58, 108, 196);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = Color32::from_rgb(52, 102, 188);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BLUE);

    style.visuals = visuals;
    ctx.set_style(style);
}
