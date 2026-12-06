// UI principal do JRCNEXUS Desktop.
// Telas: Conexoes (grade de equipamentos) e Terminal (sessao). Sem conta/login.

use eframe::egui::{self, Color32, RichText};

use crate::model::{self, Connection, Protocol};
use crate::theme::{self, Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Conexoes,
    Favoritos,
    Areas,
    Snippets,
    Fabricantes,
    ChavesSsh,
    ConsoleSerial,
    Ia,
}

impl Nav {
    fn title(&self) -> &'static str {
        match self {
            Nav::Conexoes => "Conexoes",
            Nav::Favoritos => "Favoritos",
            Nav::Areas => "Areas de trabalho",
            Nav::Snippets => "Snippets",
            Nav::Fabricantes => "Fabricantes e modelos",
            Nav::ChavesSsh => "Chaves SSH",
            Nav::ConsoleSerial => "Console serial",
            Nav::Ia => "Assistente de IA",
        }
    }
}

pub struct JrcNexusApp {
    connections: Vec<Connection>,
    nav: Nav,
    proto_filter: Option<Protocol>,
    search: String,
    open: Option<usize>, // conexao aberta na tela de terminal
    server_mode: bool,   // false = Local
}

impl JrcNexusApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            connections: model::seed(),
            nav: Nav::Conexoes,
            proto_filter: None,
            search: String::new(),
            open: None,
            server_mode: false,
        }
    }

    fn matches_filter(&self, c: &Connection) -> bool {
        if let Some(p) = self.proto_filter {
            if c.protocol != p {
                return false;
            }
        }
        if !self.search.trim().is_empty() {
            let q = self.search.to_lowercase();
            if !c.name.to_lowercase().contains(&q)
                && !c.host.to_lowercase().contains(&q)
                && !c.group.to_lowercase().contains(&q)
            {
                return false;
            }
        }
        true
    }
}

impl eframe::App for JrcNexusApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        top_bar(self, ctx);
        side_bar(self, ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Palette::BG).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                if let Some(idx) = self.open {
                    terminal_view(self, ui, idx);
                } else {
                    match self.nav {
                        Nav::Conexoes => connections_view(self, ui),
                        other => placeholder_view(ui, other.title()),
                    }
                }
            });
    }
}

fn top_bar(app: &mut JrcNexusApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("topbar")
        .exact_height(56.0)
        .frame(egui::Frame::new().fill(Palette::PANEL).inner_margin(egui::Margin::symmetric(16, 8)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("JRCNEXUS").size(18.0).strong().color(Palette::TEXT));
                ui.label(RichText::new("DESKTOP").size(18.0).color(Palette::ACCENT).strong());

                // Centro: alternador Local / Servidor
                ui.add_space(24.0);
                let (mut local, mut server) = (!app.server_mode, app.server_mode);
                if ui.selectable_label(local, "  Local  ").clicked() {
                    app.server_mode = false;
                    local = true;
                    server = false;
                }
                if ui.selectable_label(server, "  Servidor  ").clicked() {
                    app.server_mode = true;
                    server = true;
                    local = false;
                }
                let _ = (local, server);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.button(RichText::new("Configuracoes").color(Palette::MUTED));
                });
            });
        });
}

fn side_bar(app: &mut JrcNexusApp, ctx: &egui::Context) {
    egui::SidePanel::left("nav")
        .resizable(false)
        .exact_width(230.0)
        .frame(egui::Frame::new().fill(Palette::SIDEBAR).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            ui.add_space(4.0);
            let items = [
                (Nav::Conexoes, "Conexoes"),
                (Nav::Favoritos, "Favoritos"),
                (Nav::Areas, "Areas de trabalho"),
                (Nav::Snippets, "Snippets"),
                (Nav::Fabricantes, "Fabricantes e modelos"),
                (Nav::ChavesSsh, "Chaves SSH"),
                (Nav::ConsoleSerial, "Console serial"),
                (Nav::Ia, "Assistente de IA"),
            ];
            for (nav, label) in items {
                let selected = app.nav == nav && app.open.is_none();
                let resp = ui.add_sized(
                    [ui.available_width(), 34.0],
                    egui::SelectableLabel::new(selected, RichText::new(label).size(14.0)),
                );
                if resp.clicked() {
                    app.nav = nav;
                    app.open = None;
                }
            }
        });
}

fn connections_view(app: &mut JrcNexusApp, ui: &mut egui::Ui) {
    // Cabecalho
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Conexoes").size(26.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let _ = ui.button(RichText::new("Serial").color(Palette::TEXT));
            if ui
                .add(egui::Button::new(RichText::new("+ Nova conexao").color(Color32::WHITE)).fill(Palette::ACCENT))
                .clicked()
            {
                // proxima camada: abrir formulario de cadastro
            }
            let _ = ui.button(RichText::new("Selecionar").color(Palette::MUTED));
        });
    });

    ui.add_space(10.0);

    // Filtro por protocolo
    let total = app.connections.len();
    let ssh = app.connections.iter().filter(|c| c.protocol == Protocol::Ssh).count();
    let telnet = app.connections.iter().filter(|c| c.protocol == Protocol::Telnet).count();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Protocolo").color(Palette::MUTED).size(13.0));
        if ui.selectable_label(app.proto_filter.is_none(), format!("Todos {total}")).clicked() {
            app.proto_filter = None;
        }
        if ui
            .selectable_label(app.proto_filter == Some(Protocol::Ssh), format!("SSH {ssh}"))
            .clicked()
        {
            app.proto_filter = Some(Protocol::Ssh);
        }
        if ui
            .selectable_label(app.proto_filter == Some(Protocol::Telnet), format!("TELNET {telnet}"))
            .clicked()
        {
            app.proto_filter = Some(Protocol::Telnet);
        }
    });

    ui.add_space(8.0);

    // Busca
    theme::panel().show(ui, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.search)
                .hint_text("Buscar por nome, endereco ou grupo")
                .desired_width(f32::INFINITY)
                .frame(false),
        );
    });

    ui.add_space(14.0);
    ui.label(RichText::new("Equipamentos").size(15.0).strong());
    ui.add_space(8.0);

    // Grade de cards
    let filtered: Vec<usize> = (0..app.connections.len())
        .filter(|&i| app.matches_filter(&app.connections[i]))
        .collect();

    let mut to_open: Option<usize> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let card_w = 288.0;
        ui.horizontal_wrapped(|ui| {
            for &i in &filtered {
                let c = app.connections[i].clone();
                let resp = ui
                    .allocate_ui(egui::vec2(card_w, 76.0), |ui| {
                        theme::card().show(ui, |ui| {
                            ui.set_min_width(card_w - 24.0);
                            ui.set_max_width(card_w - 24.0);
                            ui.horizontal(|ui| {
                                // icone de terminal
                                egui::Frame::new()
                                    .fill(Palette::BG)
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(">_").monospace().color(Palette::ACCENT).size(16.0));
                                    });
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&c.name).strong().size(14.0).color(Palette::TEXT));
                                    ui.label(
                                        RichText::new(c.endpoint()).monospace().size(12.0).color(Palette::MUTED),
                                    );
                                    ui.add_space(2.0);
                                    ui.horizontal(|ui| {
                                        match c.protocol {
                                            Protocol::Telnet => theme::badge(
                                                ui,
                                                "TELNET",
                                                Palette::AMBER,
                                                Color32::from_rgb(0x2a, 0x22, 0x10),
                                            ),
                                            _ => theme::badge(
                                                ui,
                                                c.protocol.label(),
                                                Palette::ACCENT,
                                                Color32::from_rgb(0x1b, 0x1a, 0x33),
                                            ),
                                        }
                                        if c.putty {
                                            theme::badge(ui, "PuTTY", Palette::MUTED, Palette::BG);
                                        }
                                    });
                                });
                            });
                        });
                    })
                    .response;

                if resp.interact(egui::Sense::click()).clicked() {
                    to_open = Some(i);
                }
            }
        });
    });

    if let Some(i) = to_open {
        app.open = Some(i);
    }
}

fn terminal_view(app: &mut JrcNexusApp, ui: &mut egui::Ui, idx: usize) {
    let c = app.connections[idx].clone();

    // Barra da sessao
    theme::panel().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("●").color(Palette::GREEN));
            ui.label(RichText::new("Conectada").color(Palette::GREEN).size(13.0));
            ui.add_space(12.0);
            ui.label(RichText::new(&c.name).strong().size(16.0));
            theme::badge(ui, c.protocol.label(), Palette::ACCENT, Color32::from_rgb(0x1b, 0x1a, 0x33));
            ui.label(RichText::new(c.endpoint()).monospace().size(12.0).color(Palette::MUTED));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("Encerrar").color(Palette::AMBER)).clicked() {
                    app.open = None;
                }
                let _ = ui.button(RichText::new("Exportar sessao").color(Palette::MUTED));
                let _ = ui.button(RichText::new("Copiar tela").color(Palette::MUTED));
                let _ = ui.button(RichText::new("Snippets").color(Palette::MUTED));
                let _ = ui.button(RichText::new("Arquivos").color(Palette::MUTED));
            });
        });
    });

    ui.add_space(10.0);

    // Area do terminal (mock navegavel; SSH/telnet/serial reais entram na proxima camada)
    egui::Frame::new()
        .fill(Palette::BG)
        .stroke(egui::Stroke::new(1.0, Palette::BORDER))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.label(RichText::new(banner(&c)).monospace().size(13.0).color(Palette::TEXT));
            });
        });
}

fn banner(c: &Connection) -> String {
    format!(
        "Trying {host}...\n\
         Connected to {host}.\n\
         \n\
         Welcome to JRCNEXUS Desktop ({proto})\n\
         * Sessao: {name}  {endpoint}\n\
         \n\
         [ Protótipo navegável — o canal {proto} real entra na próxima camada ]\n\
         \n\
         root@{name_lower}:~# ",
        host = c.host,
        proto = c.protocol.label(),
        name = c.name,
        endpoint = c.endpoint(),
        name_lower = c.name.to_lowercase().replace(' ', "-"),
    )
}

fn placeholder_view(ui: &mut egui::Ui, title: &str) {
    ui.heading(RichText::new(title).size(26.0).strong());
    ui.add_space(12.0);
    theme::panel().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new(">_").monospace().size(32.0).color(Palette::ACCENT));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{title} — em construção")).size(15.0).color(Palette::MUTED));
            ui.label(
                RichText::new("Esta seção entra nas próximas camadas do projeto.")
                    .size(13.0)
                    .color(Palette::DIM),
            );
            ui.add_space(24.0);
        });
    });
}
