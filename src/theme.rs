// Tema claro (azul Nexus) do JRCNEXUS Desktop.
// Fundo azul claro, cards brancos com borda, acento azul. O terminal segue escuro
// (melhor leitura), com cor de texto própria.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

pub struct Palette;

impl Palette {
    pub const BG: Color32 = Color32::from_rgb(0xc7, 0xda, 0xf2); // fundo da área de conteúdo (azul claro)
    pub const PANEL: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // topo
    pub const SIDEBAR: Color32 = Color32::from_rgb(0xf4, 0xf8, 0xfe); // sidebar
    pub const CARD: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // cards brancos
    pub const CARD_HOVER: Color32 = Color32::from_rgb(0xee, 0xf5, 0xff);
    pub const BORDER: Color32 = Color32::from_rgb(0xcc, 0xdc, 0xef);
    pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7c, 0xf6); // azul Nexus
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xdc, 0xe9, 0xfd); // fundo claro de badge/chip
    pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xd7, 0xe6, 0xff); // realce de seleção
    pub const TEXT: Color32 = Color32::from_rgb(0x15, 0x23, 0x3a); // texto principal (navy)
    pub const MUTED: Color32 = Color32::from_rgb(0x5c, 0x6b, 0x85);
    pub const DIM: Color32 = Color32::from_rgb(0x9a, 0xa8, 0xbe);
    pub const GREEN: Color32 = Color32::from_rgb(0x1f, 0x9d, 0x57);
    pub const AMBER: Color32 = Color32::from_rgb(0xb7, 0x79, 0x1f);
    // Terminal (segue escuro)
    pub const TERM_BG: Color32 = Color32::from_rgb(0x0b, 0x0f, 0x17);
    pub const TERM_FG: Color32 = Color32::from_rgb(0xd8, 0xe2, 0xf0);
    pub const TERM_PROMPT: Color32 = Color32::from_rgb(0x4a, 0xd0, 0x8a);
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = Palette::PANEL;
    v.window_fill = Palette::PANEL;
    v.faint_bg_color = Palette::CARD;
    v.extreme_bg_color = Color32::WHITE;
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

/// Frame de card padrão.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(Palette::CARD)
        .stroke(Stroke::new(1.0, Palette::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

/// Frame de painel/área.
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
