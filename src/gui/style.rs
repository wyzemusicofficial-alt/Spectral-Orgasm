use nih_plug_egui::egui;

// Layout Constants
pub const WINDOW_WIDTH: u32 = 1280;
pub const WINDOW_HEIGHT: u32 = 1080;
pub const BAND_SECTION_HEIGHT: f32 = 200.0;
pub const CROSSOVER_SECTION_HEIGHT: f32 = 360.0;
pub const WEB_MODE_COMB_HEIGHT: f32 = 110.0;
pub const SECTION_SPACING: f32 = 18.0;
pub const EQ_VIZ_HEIGHT: f32 = 260.0;

// Color Constants
pub const BG_PRIMARY: egui::Color32 = egui::Color32::from_rgb(10, 12, 16);
pub const BG_SECONDARY: egui::Color32 = egui::Color32::from_rgb(18, 22, 28);
pub const ACCENT_TITLE: egui::Color32 = egui::Color32::from_rgb(100, 200, 255);
pub const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(200, 210, 220);
pub const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(170, 180, 190);
pub const TEXT_TERTIARY: egui::Color32 = egui::Color32::from_rgb(110, 120, 140);

// Band Colors
pub const LOW_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(80, 160, 220);
pub const LOW_BAND_BG: egui::Color32 = egui::Color32::from_rgb(35, 70, 110);
pub const MID_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(180, 100, 220);
pub const MID_BAND_BG: egui::Color32 = egui::Color32::from_rgb(80, 45, 100);
pub const HIGH_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(220, 100, 100);
pub const HIGH_BAND_BG: egui::Color32 = egui::Color32::from_rgb(100, 45, 45);

// -----------------------------------------------------------------------------
// HELPER: Professional Styling
// -----------------------------------------------------------------------------
pub fn setup_custom_styles(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // 1. Text Styles
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(26.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(10.0, egui::FontFamily::Proportional),
        ),
    ]
    .into();

    // 2. Visuals & Interaction
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(25, 28, 35);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);

    // Better text selection colors for typing mode
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(80, 160, 220);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);

    ctx.set_style(style);
}
