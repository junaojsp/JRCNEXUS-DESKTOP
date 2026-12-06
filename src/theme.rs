// Tema escuro do JRCNEXUS Desktop, no mesmo espírito visual do ManagerPro:
// fundo quase preto com viés azul, acento indigo, cantos arredondados e badges.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

pub struct Palette;

impl Palette {
    pub const BG: Color32 = Color32::from_rgb(0x12, 0x17, 0x20); // fundo da área de conteúdo
    pub const PANEL: Color32 = Color32::from_rgb(0x0e, 0x13, 0x1b); // topo/sidebar
    pub const SIDEBAR: Color32 = Color32::from_rgb(0x0c, 0x10, 0x18);
    pub const CARD: Color32 = Color32::from_rgb(0x1c, 0x25, 0x33); // cards mais claros que o fundo
    pub const CARD_HOVER: Color32 = Color32::from_rgb(0x23, 0x2e, 0x40);
    pub const BORDER: Color32 = Color32::from_rgb(0x30, 0x3d, 0x52); // borda visível
    pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7c, 0xf6); // azul Nexus
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x12, 0x2a, 0x4d); // fundo de badge/realce
    pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(0x1b, 0x3a, 0x66, 0xcc);
    pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe9, 0xef);
    pub const MUTED: Color32 = Color32::from_rgb(0x8b, 0x94, 0xa7);
    pub const DIM: Color32 = Color32::from_rgb(0x5c, 0x66, 0x75);
    pub const GREEN: Color32 = Color32::from_rgb(0x3f, 0xb9, 0x50);
    pub const AMBER: Color32 = Color32::from_rgb(0xd2, 0x9a, 0x2a);
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Palette::PANEL;
    v.window_fill = Palette::PANEL;
    v.faint_bg_color = Palette::CARD;
    v.extreme_bg_color = Palette::BG;
    v.override_text_color = Some(Palette::TEXT);

    v.widgets.noninteractive.bg_fill = Palette::PANEL;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Palette::MUTED);

    v.widgets.inactive.bg_fill = Palette::CARD;
    v.widgets.inactive.weak_bg_fill = Palette::CARD;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Palette::TEXT);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Palette::BORDER);

    v.widgets.hovered.bg_fill = Palette::CARD_HOVER;
    v.widgets.hovered.weak_bg_fill = Palette::CARD_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Palette::ACCENT);

    v.widgets.active.bg_fill = Palette::ACCENT;
    v.widgets.active.weak_bg_fill = Palette::ACCENT;

    v.selection.bg_fill = Palette::ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, Palette::ACCENT);

    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style(style);
}

/// Frame de card padrao.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(Palette::CARD)
        .stroke(Stroke::new(1.0, Palette::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

/// Frame de painel/area.
pub fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(Palette::PANEL)
        .stroke(Stroke::new(1.0, Palette::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

/// Desenha um badge colorido (ex.: SSH, TELNET, PuTTY).
pub fn badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.0).color(fg).strong());
        });
}
