// Tema escuro (índigo/roxo) do JRCNEXUS Desktop, próximo da referência (ManagerPro).
// Fundo navy escuro, cards escuros com borda sutil, acento roxo. O terminal segue
// escuro (melhor leitura), com cor de texto própria.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

pub struct Palette;

impl Palette {
    pub const BG: Color32 = Color32::from_rgb(0x0e, 0x0f, 0x1a); // fundo da área de conteúdo (navy escuro)
    pub const PANEL: Color32 = Color32::from_rgb(0x16, 0x18, 0x2b); // topo/painéis
    pub const SIDEBAR: Color32 = Color32::from_rgb(0x12, 0x13, 0x22); // sidebar
    pub const CARD: Color32 = Color32::from_rgb(0x18, 0x1a, 0x2e); // cards escuros
    pub const CARD_HOVER: Color32 = Color32::from_rgb(0x1e, 0x21, 0x3a);
    pub const BORDER: Color32 = Color32::from_rgb(0x2a, 0x2e, 0x48);
    pub const ACCENT: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6); // azul Nexus (em fundo escuro)
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x15, 0x28, 0x4a); // fundo escuro de badge/chip azul
    pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x14, 0x26, 0x42); // realce de seleção
    pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xf4); // texto principal (quase branco)
    pub const MUTED: Color32 = Color32::from_rgb(0x8b, 0x90, 0xac);
    pub const DIM: Color32 = Color32::from_rgb(0x56, 0x5b, 0x78);
    pub const GREEN: Color32 = Color32::from_rgb(0x35, 0xd0, 0x8a);
    pub const AMBER: Color32 = Color32::from_rgb(0xe0, 0xa4, 0x3a);
    // Chips/badges em fundo escuro
    pub const CHIP: Color32 = Color32::from_rgb(0x22, 0x26, 0x3c); // chip neutro (ex.: PuTTY)
    pub const AMBER_DARK: Color32 = Color32::from_rgb(0x3a, 0x30, 0x14); // chip âmbar (ex.: TELNET)
    // Terminal (segue escuro)
    pub const TERM_BG: Color32 = Color32::from_rgb(0x0a, 0x0b, 0x14);
    pub const TERM_FG: Color32 = Color32::from_rgb(0xd8, 0xe2, 0xf0);
    pub const TERM_PROMPT: Color32 = Color32::from_rgb(0x4a, 0xd0, 0x8a);
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Palette::PANEL;
    v.window_fill = Palette::PANEL;
    v.faint_bg_color = Palette::CARD;
    v.extreme_bg_color = Color32::from_rgb(0x10, 0x11, 0x24); // fundo de campos de texto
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

    // Cantos arredondados em botões/widgets (mais próximo da referência).
    let cr = CornerRadius::same(9);
    v.widgets.noninteractive.corner_radius = cr;
    v.widgets.inactive.corner_radius = cr;
    v.widgets.hovered.corner_radius = cr;
    v.widgets.active.corner_radius = cr;
    v.widgets.open.corner_radius = cr;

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
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
}

/// Frame escuro para janelas (Arquivos, Snippets, formulário) — garante o fundo do tema.
pub fn window_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Palette::PANEL)
        .stroke(Stroke::new(1.0, Palette::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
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
