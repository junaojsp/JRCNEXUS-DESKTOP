// UI principal do JRCNEXUS Desktop.
// Telas: Conexões (grade de equipamentos) e Terminal (sessão digitável). Sem conta/login.

use eframe::egui::{self, Color32, RichText, Sense};

use crate::ftp::FtpSession;
use crate::model::{self, AuthMethod, Connection, Protocol, Snippet};
use crate::sftp::{FtpEntry, FtpMsg, SftpSession};
use crate::ssh::{SshSession, TermMsg};
use crate::telnet::TelnetSession;
use crate::term::Term;
use crate::theme::{self, Palette};
use crate::vault;

/// Sessão ativa do terminal embutido: SSH (makiko) ou Telnet (TCP com auto-login).
enum Session {
    Ssh(SshSession),
    Telnet(TelnetSession),
}

impl Session {
    fn drain(&mut self) -> Vec<TermMsg> {
        match self {
            Session::Ssh(s) => s.drain(),
            Session::Telnet(t) => t.drain(),
        }
    }
    fn send_input(&self, data: &[u8]) {
        match self {
            Session::Ssh(s) => s.send_input(data),
            Session::Telnet(t) => t.send_input(data),
        }
    }
    fn is_closed(&self) -> bool {
        match self {
            Session::Ssh(s) => s.is_closed(),
            Session::Telnet(t) => t.is_closed(),
        }
    }
    fn resize(&self, cols: u16, rows: u16) {
        match self {
            Session::Ssh(s) => s.resize(cols, rows),
            Session::Telnet(t) => t.resize(cols, rows),
        }
    }
}

/// Estado do formulário de Nova conexão / Editar conexão.
struct ConnForm {
    editing: Option<usize>, // None = nova conexão
    name: String,
    group: String,
    fabricante: String,
    modelo: String,
    favorite: bool,
    protocol: Protocol,
    host: String,
    port: String,
    user: String,
    via_putty: bool,
    auth: AuthMethod,
    password: String,
    ssh_key: String,
    record: bool,
}

impl ConnForm {
    fn nova() -> Self {
        Self {
            editing: None,
            name: String::new(),
            group: String::new(),
            fabricante: String::new(),
            modelo: String::new(),
            favorite: false,
            protocol: Protocol::Ssh,
            host: String::new(),
            port: "22".to_string(),
            user: String::new(),
            via_putty: false,
            auth: AuthMethod::SenhaOuChave,
            password: String::new(),
            ssh_key: String::new(),
            record: false,
        }
    }

    fn editar(idx: usize, c: &Connection) -> Self {
        Self {
            editing: Some(idx),
            name: c.name.clone(),
            group: c.group.clone(),
            fabricante: c.fabricante.clone(),
            modelo: c.modelo.clone(),
            favorite: c.favorite,
            protocol: c.protocol,
            host: c.host.clone(),
            port: c.port.to_string(),
            user: c.user.clone(),
            via_putty: c.via_putty,
            auth: c.auth,
            password: c.password.clone(),
            ssh_key: c.ssh_key.clone(),
            record: c.record,
        }
    }

    fn to_connection(&self) -> Connection {
        Connection {
            name: self.name.trim().to_string(),
            host: self.host.trim().to_string(),
            port: self.port.trim().parse().unwrap_or(22),
            protocol: self.protocol,
            user: self.user.trim().to_string(),
            password: self.password.clone(),
            auth: self.auth,
            ssh_key: self.ssh_key.clone(),
            via_putty: self.via_putty,
            group: self.group.trim().to_string(),
            fabricante: self.fabricante.trim().to_string(),
            modelo: self.modelo.trim().to_string(),
            favorite: self.favorite,
            record: self.record,
        }
    }
}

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
            Nav::Conexoes => "Conexões",
            Nav::Favoritos => "Favoritos",
            Nav::Areas => "Áreas de trabalho",
            Nav::Snippets => "Snippets",
            Nav::Fabricantes => "Fabricantes e modelos",
            Nav::ChavesSsh => "Chaves SSH",
            Nav::ConsoleSerial => "Console serial",
            Nav::Ia => "Assistente de IA",
        }
    }
}

enum GIcon {
    Grid,
    Folder,
}

/// Sessão de transferência de arquivos: SFTP (SSH) ou FTP (MikroTik/Telnet).
enum FileSession {
    Sftp(SftpSession),
    Ftp(FtpSession),
}

impl FileSession {
    fn drain(&mut self) -> Vec<FtpMsg> {
        match self {
            FileSession::Sftp(s) => s.drain(),
            FileSession::Ftp(f) => f.drain(),
        }
    }
    fn list(&self, path: String) {
        match self {
            FileSession::Sftp(s) => s.list(path),
            FileSession::Ftp(f) => f.list(path),
        }
    }
    fn download(&self, remote: String, local: String) {
        match self {
            FileSession::Sftp(s) => s.download(remote, local),
            FileSession::Ftp(f) => f.download(remote, local),
        }
    }
    fn upload(&self, local: String, remote: String) {
        match self {
            FileSession::Sftp(s) => s.upload(local, remote),
            FileSession::Ftp(f) => f.upload(local, remote),
        }
    }
}

/// Estado da janela "Arquivos" (SFTP em SSH, FTP em MikroTik/Telnet).
struct FileBrowser {
    session: FileSession,
    title: String,
    endpoint: String,
    path: String,       // diretório atual (confirmado)
    path_edit: String,  // campo editável de caminho
    entries: Vec<FtpEntry>,
    status: String,
    local_file: Option<std::path::PathBuf>,
    remote_dir: String,  // destino do envio (vazio = pasta atual)
    remote_name: String, // nome remoto (vazio = nome original)
}

impl FileBrowser {
    fn new(c: &Connection) -> Self {
        // SSH → SFTP (porta da conexão). Telnet/MikroTik → FTP (porta 21).
        let session = match c.protocol {
            Protocol::Telnet => FileSession::Ftp(FtpSession::connect(
                c.host.clone(),
                21,
                c.user.clone(),
                c.password.clone(),
            )),
            _ => FileSession::Sftp(SftpSession::connect(
                c.host.clone(),
                c.port,
                c.user.clone(),
                c.password.clone(),
            )),
        };
        Self {
            session,
            title: c.name.clone(),
            endpoint: c.endpoint(),
            path: "/".to_string(),
            path_edit: "/".to_string(),
            entries: Vec::new(),
            status: "Conectando...".to_string(),
            local_file: None,
            remote_dir: String::new(),
            remote_name: String::new(),
        }
    }
}

/// Junta diretório + nome num caminho POSIX remoto.
fn remote_join(dir: &str, name: &str) -> String {
    let d = dir.trim_end_matches('/');
    if d.is_empty() {
        format!("/{name}")
    } else {
        format!("{d}/{name}")
    }
}

/// Diretório pai de um caminho POSIX.
fn remote_parent(path: &str) -> String {
    let p = path.trim_end_matches('/');
    match p.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(i) => p[..i].to_string(),
    }
}

pub struct JrcNexusApp {
    connections: Vec<Connection>,
    nav: Nav,
    proto_filter: Option<Protocol>,
    only_putty: bool,
    only_favorites: bool,
    search: String,
    open: Option<usize>, // conexão aberta na tela de terminal
    server_mode: bool,   // false = Local
    term: Term,
    session: Option<Session>,
    form: Option<ConnForm>,
    focus_term: bool,
    // Snippets (comandos salvos) e estado do painel.
    snippets: Vec<Snippet>,
    show_snippets: bool,
    snip_name: String,
    snip_cmd: String,
    // Mensagem rápida na barra da sessão (ex.: "Sessão exportada").
    flash: String,
    // Janela de Arquivos (SFTP), aberta sob demanda.
    files: Option<FileBrowser>,
    // Status online de cada host:porta (preenchido por uma thread de ping em 2º plano).
    status: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, bool>>>,
    // Menu lateral visível (pode ser recolhido em telas estreitas).
    sidebar_open: bool,
    // Aviso rápido na tela de Conexões (ex.: "Exportado: 20 conexões").
    notice: String,
}

const TERM_COLS: usize = 120;
const TERM_ROWS: usize = 34;

impl JrcNexusApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        // Carrega o cofre (DPAPI); se não existir ainda, parte dos equipamentos de exemplo.
        let connections = if vault::exists() {
            vault::load().unwrap_or_else(|_| model::seed())
        } else {
            model::seed()
        };

        // Thread de ping: marca cada host como online/offline (bolinha de status).
        let status: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, bool>>> =
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
        {
            let status = status.clone();
            let ctx = cc.egui_ctx.clone();
            let targets: Vec<(String, u16)> =
                connections.iter().map(|c| (c.host.clone(), c.port)).collect();
            std::thread::spawn(move || {
                use std::net::ToSocketAddrs;
                loop {
                    for (host, port) in &targets {
                        let ok = (host.as_str(), *port)
                            .to_socket_addrs()
                            .ok()
                            .and_then(|mut it| it.next())
                            .map(|addr| {
                                std::net::TcpStream::connect_timeout(
                                    &addr,
                                    std::time::Duration::from_secs(2),
                                )
                                .is_ok()
                            })
                            .unwrap_or(false);
                        if let Ok(mut m) = status.lock() {
                            m.insert(format!("{host}:{port}"), ok);
                        }
                    }
                    ctx.request_repaint();
                    std::thread::sleep(std::time::Duration::from_secs(20));
                }
            });
        }

        Self {
            connections,
            status,
            nav: Nav::Conexoes,
            proto_filter: None,
            only_putty: false,
            only_favorites: false,
            search: String::new(),
            open: None,
            server_mode: false,
            term: Term::new(TERM_COLS, TERM_ROWS),
            session: None,
            form: None,
            focus_term: false,
            snippets: vault::load_snippets(),
            show_snippets: false,
            snip_name: String::new(),
            snip_cmd: String::new(),
            flash: String::new(),
            files: None,
            sidebar_open: true,
            notice: String::new(),
        }
    }

    fn matches_filter(&self, c: &Connection) -> bool {
        if let Some(p) = self.proto_filter {
            if c.protocol != p {
                return false;
            }
        }
        if self.only_putty && !c.via_putty {
            return false;
        }
        if self.only_favorites && !c.favorite {
            return false;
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

    fn open_session(&mut self, idx: usize) {
        let c = self.connections[idx].clone();

        // Preferência do usuário: abrir tudo pelo PuTTY externo. O terminal embutido
        // fica apenas como fallback, caso o PuTTY não seja encontrado na máquina.
        if launch_putty(&c) {
            return;
        }

        // Fallback: terminal embutido (dentro do app), com auto-login.
        self.open = Some(idx);
        self.focus_term = true;
        self.session = None;
        self.term = Term::new(TERM_COLS, TERM_ROWS);

        match c.protocol {
            Protocol::Telnet => {
                self.session = Some(Session::Telnet(TelnetSession::connect(
                    c.host.clone(),
                    c.port,
                    c.user.clone(),
                    c.password.clone(),
                )));
            }
            Protocol::Ssh if !c.user.trim().is_empty() => {
                self.session = Some(Session::Ssh(SshSession::connect(
                    c.host.clone(),
                    c.port,
                    c.user.clone(),
                    c.password.clone(),
                )));
            }
            _ => {
                self.term.feed_str(&banner_echo(&c));
            }
        }
    }

    fn close_session(&mut self) {
        self.open = None;
        self.session = None; // encerra a thread da sessão
        self.term = Term::new(TERM_COLS, TERM_ROWS);
    }

    fn drain_ssh(&mut self, ctx: &egui::Context) {
        let msgs = self.session.as_mut().map(|s| s.drain()).unwrap_or_default();
        for m in msgs {
            match m {
                TermMsg::Data(d) => self.term.feed(&d),
                TermMsg::Info(i) => self.term.feed_str(&format!("[ {i} ]\r\n")),
                TermMsg::Closed(c) => {
                    self.term.feed_str(&format!("\r\n[ {c} ]\r\n"));
                    // Fallback automático: se a autenticação SSH embutida falhar
                    // (equipamentos de cripto legada: MikroTik, Huawei, roteadores),
                    // abre a mesma conexão no PuTTY, que negocia esses métodos.
                    let low = c.to_lowercase();
                    if low.contains("authentication") || low.contains("auten") {
                        if let Some(idx) = self.open {
                            let conn = self.connections[idx].clone();
                            if conn.protocol == Protocol::Ssh && !conn.via_putty && launch_putty(&conn) {
                                self.term.feed_str(
                                    "\r\n[ Autenticação legada detectada — abrindo no PuTTY. \
                                     Dica: marque \"Acessar via: PuTTY\" nesta conexão para ir direto. ]\r\n",
                                );
                            }
                        }
                    }
                }
            }
        }
        // Responde consultas do terminal (cursor/atributos) pro servidor não travar esperando.
        let replies = self.term.take_replies();
        if !replies.is_empty() {
            if let Some(s) = &self.session {
                s.send_input(&replies);
            }
        }
        // Mantém a tela do terminal repintando (entrada responsiva, saída em streaming).
        if self.open.is_some() {
            ctx.request_repaint();
        }
    }

    /// Processa mensagens da sessão SFTP (chamado a cada frame quando a janela está aberta).
    fn drain_files(&mut self, ctx: &egui::Context) {
        let msgs = self.files.as_mut().map(|f| f.session.drain()).unwrap_or_default();
        if let Some(fb) = &mut self.files {
            for m in msgs {
                match m {
                    FtpMsg::Connected(home) => {
                        fb.path = home.clone();
                        fb.path_edit = home;
                        fb.status = "Conectado.".to_string();
                    }
                    FtpMsg::Listing { path, entries } => {
                        fb.status = format!("{} itens", entries.len());
                        fb.path = path.clone();
                        fb.path_edit = path;
                        fb.entries = entries;
                    }
                    FtpMsg::Status(s) => fb.status = s,
                    FtpMsg::Error(e) => fb.status = format!("Erro: {e}"),
                }
            }
            ctx.request_repaint();
        }
    }

    fn remove_connection(&mut self, idx: usize) {
        if idx >= self.connections.len() {
            return;
        }
        self.connections.remove(idx);
        match self.open {
            Some(o) if o == idx => self.open = None,
            Some(o) if o > idx => self.open = Some(o - 1),
            _ => {}
        }
        self.persist();
    }

    /// Move uma conexão para cima (dir=-1) ou para baixo (dir=+1) na ordem e persiste.
    fn move_connection(&mut self, idx: usize, dir: i32) {
        let target = idx as i32 + dir;
        if target < 0 || target as usize >= self.connections.len() {
            return;
        }
        let target = target as usize;
        self.connections.swap(idx, target);
        // Mantém a sessão aberta (se houver) apontando para o mesmo equipamento.
        match self.open {
            Some(o) if o == idx => self.open = Some(target),
            Some(o) if o == target => self.open = Some(idx),
            _ => {}
        }
        self.persist();
    }

    /// Salva as conexões no cofre (DPAPI).
    fn persist(&self) {
        let _ = vault::save(&self.connections);
    }

    /// Exporta todas as conexões para um arquivo JSON (backup / migrar de máquina).
    fn export_config(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("jrcnexus-conexoes.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            // Exporta SOMENTE os dados das conexões — sem senha e sem chave SSH.
            let sanitized: Vec<Connection> = self
                .connections
                .iter()
                .map(|c| {
                    let mut c = c.clone();
                    c.password.clear();
                    c.ssh_key.clear();
                    c
                })
                .collect();
            self.notice = match vault::export_to(&path, &sanitized) {
                Ok(()) => format!("Exportado: {} conexões (sem senhas)", sanitized.len()),
                Err(e) => format!("Falha ao exportar: {e}"),
            };
        }
    }

    /// Importa conexões de um JSON e junta às atuais (duplicadas por nome+host+porta são ignoradas).
    fn import_config(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
            self.notice = match vault::import_from(&path) {
                Ok(incoming) => {
                    let mut added = 0usize;
                    let mut updated = 0usize;
                    for c in incoming {
                        // Mesma conexão (nome+host+porta) é ATUALIZADA com os dados do
                        // arquivo — inclusive usuário/senha/chave. Assim, importar por
                        // cima das conexões de exemplo traz as senhas salvas.
                        if let Some(e) = self
                            .connections
                            .iter_mut()
                            .find(|e| e.name == c.name && e.host == c.host && e.port == c.port)
                        {
                            // Atualiza os dados, mas NÃO apaga senha/chave já salvas aqui
                            // quando o arquivo vem sem elas (export "somente conexões").
                            let mut c = c;
                            if c.password.is_empty() {
                                c.password = e.password.clone();
                            }
                            if c.ssh_key.is_empty() {
                                c.ssh_key = e.ssh_key.clone();
                            }
                            *e = c;
                            updated += 1;
                        } else {
                            self.connections.push(c);
                            added += 1;
                        }
                    }
                    self.persist();
                    format!("Importado: {added} nova(s), {updated} atualizada(s)")
                }
                Err(e) => format!("Arquivo inválido: {e}"),
            };
        }
    }
}

impl eframe::App for JrcNexusApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_ssh(ctx);
        self.drain_files(ctx);
        top_bar(self, ctx);
        if self.sidebar_open {
            side_bar(self, ctx);
        }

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

        form_window(self, ctx);
        files_window(self, ctx);
    }
}

enum FormAction {
    Cancel,
    Save,
    SaveConnect,
}

fn labeled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([100.0, 22.0], egui::Label::new(RichText::new(label).size(13.0).color(Palette::MUTED)));
        add(ui);
    });
    ui.add_space(6.0);
}

fn form_window(app: &mut JrcNexusApp, ctx: &egui::Context) {
    let mut form = match app.form.take() {
        Some(f) => f,
        None => return,
    };
    let title = if form.editing.is_some() { "Editar conexão" } else { "Nova conexão" };
    let mut action: Option<FormAction> = None;

    let mut open = true;
    let screen = ctx.screen_rect();
    egui::Window::new(RichText::new(title).size(16.0).strong())
        .open(&mut open)
        .frame(theme::window_frame())
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(screen.center())
        .default_width(620.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(screen.height() * 0.6)
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        {
                            let ui = &mut cols[0];
                            ui.label(RichText::new("IDENTIFICAÇÃO").size(11.0).strong().color(Palette::MUTED));
                            ui.add_space(8.0);
                            labeled(ui, "Nome", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("Ex. Roteador do POP").desired_width(150.0));
                            });
                            labeled(ui, "Grupo", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.group).hint_text("Opcional").desired_width(150.0));
                            });
                            labeled(ui, "Fabricante", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.fabricante).hint_text("Sem fabricante").desired_width(150.0));
                            });
                            labeled(ui, "Modelo", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.modelo).hint_text("Sem modelo").desired_width(150.0));
                            });
                            ui.add_space(2.0);
                            ui.checkbox(&mut form.favorite, "Adicionar aos favoritos");
                        }
                        {
                            let ui = &mut cols[1];
                            ui.label(RichText::new("PROTOCOLO").size(11.0).strong().color(Palette::MUTED));
                            ui.add_space(8.0);
                            labeled(ui, "Protocolo", |ui| {
                                let prev = form.protocol;
                                egui::ComboBox::from_id_salt("f_proto")
                                    .selected_text(form.protocol.label())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut form.protocol, Protocol::Ssh, "SSH");
                                        ui.selectable_value(&mut form.protocol, Protocol::Telnet, "TELNET");
                                        ui.selectable_value(&mut form.protocol, Protocol::Serial, "SERIAL");
                                    });
                                // Ao trocar o protocolo, ajusta a porta padrão (22 SSH / 23 Telnet),
                                // sem sobrescrever uma porta que o usuário tenha customizado.
                                if form.protocol != prev {
                                    let novo = default_port(form.protocol);
                                    if !novo.is_empty()
                                        && (form.port.trim().is_empty()
                                            || form.port.trim() == default_port(prev))
                                    {
                                        form.port = novo.to_string();
                                    }
                                }
                            });
                            labeled(ui, "Destino", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.host).hint_text("IP ou hostname").desired_width(110.0));
                                ui.add(egui::TextEdit::singleline(&mut form.port).hint_text("22").desired_width(40.0));
                            });
                            labeled(ui, "Usuário", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.user).hint_text("Usuário remoto").desired_width(150.0));
                            });
                            labeled(ui, "Acessar via", |ui| {
                                egui::ComboBox::from_id_salt("f_via")
                                    .selected_text(if form.via_putty { "PuTTY" } else { "Direto" })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut form.via_putty, false, "Direto deste computador");
                                        ui.selectable_value(&mut form.via_putty, true, "PuTTY");
                                    });
                            });
                            labeled(ui, "Autenticação", |ui| {
                                egui::ComboBox::from_id_salt("f_auth")
                                    .selected_text(form.auth.label())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut form.auth, AuthMethod::SenhaOuChave, AuthMethod::SenhaOuChave.label());
                                        ui.selectable_value(&mut form.auth, AuthMethod::Senha, AuthMethod::Senha.label());
                                        ui.selectable_value(&mut form.auth, AuthMethod::Chave, AuthMethod::Chave.label());
                                    });
                            });
                            labeled(ui, "Senha", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.password).password(true).hint_text("Opcional").desired_width(150.0));
                            });
                            labeled(ui, "Chave SSH", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.ssh_key).hint_text("Caminho da chave").desired_width(150.0));
                            });
                            ui.add_space(2.0);
                            ui.checkbox(&mut form.record, "Gravar sessões em arquivo");
                        }
                    });
                });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Cancelar").clicked() {
                    action = Some(FormAction::Cancel);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Salvar conexão").color(Color32::WHITE)).fill(Palette::ACCENT))
                        .clicked()
                    {
                        action = Some(FormAction::Save);
                    }
                    if ui.button("Salvar e conectar").clicked() {
                        action = Some(FormAction::SaveConnect);
                    }
                });
            });
        });

    if !open && action.is_none() {
        action = Some(FormAction::Cancel);
    }

    let mut keep_open = true;
    match action {
        Some(FormAction::Cancel) => keep_open = false,
        Some(a @ (FormAction::Save | FormAction::SaveConnect)) => {
            let conn = form.to_connection();
            let idx = match form.editing {
                Some(i) if i < app.connections.len() => {
                    app.connections[i] = conn;
                    i
                }
                _ => {
                    app.connections.push(conn);
                    app.connections.len() - 1
                }
            };
            keep_open = false;
            app.persist();
            if matches!(a, FormAction::SaveConnect) {
                app.open_session(idx);
            }
        }
        None => {}
    }
    if keep_open {
        app.form = Some(form);
    }
}

fn top_bar(app: &mut JrcNexusApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("topbar")
        .exact_height(56.0)
        .frame(egui::Frame::new().fill(Palette::PANEL).inner_margin(egui::Margin::symmetric(18, 8)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                if icon_btn(ui, icon_menu)
                    .on_hover_text("Mostrar/ocultar menu")
                    .clicked()
                {
                    app.sidebar_open = !app.sidebar_open;
                }
                ui.add_space(10.0);
                let (lr, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
                ui.painter().rect(
                    lr,
                    egui::CornerRadius::same(8),
                    Palette::ACCENT_DARK,
                    egui::Stroke::new(1.0, Palette::ACCENT),
                    egui::StrokeKind::Inside,
                );
                draw_logo(ui.painter(), lr.shrink(5.0), Palette::ACCENT);
                ui.add_space(9.0);
                ui.label(RichText::new("JRCNEXUS").size(18.0).strong().color(Palette::TEXT));
                ui.label(RichText::new("DESKTOP").size(18.0).color(Palette::ACCENT).strong());

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if bar_btn(ui, "Importar") {
                        app.import_config();
                    }
                    ui.add_space(8.0);
                    if bar_btn(ui, "Exportar") {
                        app.export_config();
                    }
                });
            });
        });
}

/// Botão pequeno da barra superior (contorno), ex.: Exportar / Importar.
fn bar_btn(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).color(Palette::TEXT).size(13.0))
            .fill(Palette::CARD)
            .stroke(egui::Stroke::new(1.0, Palette::BORDER))
            .min_size(egui::vec2(0.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

/// Ícone de menu (três traços) para recolher/abrir a barra lateral.
fn icon_menu(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    let r = rect.shrink(2.0);
    let s = egui::Stroke::new(1.8, c);
    for yf in [0.18f32, 0.5, 0.82] {
        let y = r.top() + r.height() * yf;
        p.line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], s);
    }
}

fn side_bar(app: &mut JrcNexusApp, ctx: &egui::Context) {
    egui::SidePanel::left("nav")
        .resizable(false)
        .exact_width(230.0)
        .frame(egui::Frame::new().fill(Palette::SIDEBAR).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            ui.add_space(6.0);
            let on_conns = app.open.is_none() && !app.only_favorites;
            if nav_item(ui, "Conexões", on_conns).clicked() {
                app.nav = Nav::Conexoes;
                app.open = None;
                app.only_favorites = false;
            }
            ui.add_space(4.0);
            let on_fav = app.open.is_none() && app.only_favorites;
            if nav_item(ui, "Favoritos", on_fav).clicked() {
                app.nav = Nav::Conexoes;
                app.open = None;
                app.only_favorites = true;
            }
            ui.add_space(4.0);
            if nav_item(ui, "Console serial", false).clicked() {
                let mut f = ConnForm::nova();
                f.protocol = Protocol::Serial;
                f.port = String::new();
                app.form = Some(f);
            }
        });
}

fn connections_view(app: &mut JrcNexusApp, ui: &mut egui::Ui) {
    // Ações coletadas na grade (aplicadas depois de desenhar).
    let mut to_open: Option<usize> = None;
    let mut to_delete: Option<usize> = None;
    let mut to_edit: Option<usize> = None;
    let mut to_move: Option<(usize, i32)> = None;
    let mut to_fav: Option<usize> = None;

    // Página inteira rolável: em telas menores (ou com escala do Windows em
    // 125%/150%) o conteúdo não fica mais cortado — rola tudo junto.
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
    // Cabeçalho
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.heading(RichText::new("Conexões").size(26.0).strong().color(Palette::TEXT));
            ui.label(
                RichText::new(format!("{} equipamentos", app.connections.len()))
                    .size(13.0)
                    .color(Palette::MUTED),
            );
            if !app.notice.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(&app.notice).size(12.0).color(Palette::GREEN));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("+ Nova conexão").color(Color32::WHITE).strong())
                        .fill(Palette::ACCENT)
                        .min_size(egui::vec2(0.0, 34.0)),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.form = Some(ConnForm::nova());
            }
            ui.add(
                egui::Button::new(RichText::new("Selecionar").color(Palette::TEXT))
                    .fill(Palette::CARD)
                    .stroke(egui::Stroke::new(1.0, Palette::BORDER))
                    .min_size(egui::vec2(96.0, 34.0)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        });
    });

    ui.add_space(10.0);

    // Filtro por protocolo
    let total = app.connections.len();
    let ssh = app.connections.iter().filter(|c| c.protocol == Protocol::Ssh).count();
    let telnet = app.connections.iter().filter(|c| c.protocol == Protocol::Telnet).count();
    ui.horizontal_wrapped(|ui| {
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
        ui.horizontal(|ui| {
            action_icon(ui, icon_search);
            ui.add(
                egui::TextEdit::singleline(&mut app.search)
                    .hint_text("Buscar por nome, endereço ou grupo")
                    .desired_width(f32::INFINITY)
                    .frame(false),
            );
        });
    });

    ui.add_space(14.0);

    // Grupos
    ui.label(RichText::new("Grupos").size(15.0).strong());
    ui.add_space(6.0);
    let putty_count = app.connections.iter().filter(|c| c.via_putty).count();
    ui.horizontal_wrapped(|ui| {
        if group_card(ui, GIcon::Grid, "Todos", &format!("{total} equipamentos"), !app.only_putty) {
            app.only_putty = false;
        }
        if group_card(ui, GIcon::Folder, "PuTTY", &format!("{putty_count} equipamentos"), app.only_putty) {
            app.only_putty = true;
        }
    });

    ui.add_space(14.0);
    let filtered: Vec<usize> = (0..app.connections.len())
        .filter(|&i| app.matches_filter(&app.connections[i]))
        .collect();
    ui.label(RichText::new(format!("Equipamentos  {}", filtered.len())).size(15.0).strong());
    ui.add_space(8.0);

    // Grade de cards (uniforme, preenchendo a linha por igual)
    {
        let gap = 12.0;
        let target = 300.0;
        let avail = ui.available_width();
        let cols = (((avail + gap) / (target + gap)).floor() as usize).max(1);
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let card_h = 150.0;

        ui.spacing_mut().item_spacing.y = 0.0;
        for (ri, chunk) in filtered.chunks(cols).enumerate() {
            if ri > 0 {
                ui.add_space(gap);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (k, &i) in chunk.iter().enumerate() {
                    let c = app.connections[i].clone();
                    let online = app
                        .status
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&format!("{}:{}", c.host, c.port)).copied());
                    let (del, edit, clicked, mv, fav) =
                        draw_card(ui, &c, card_w, card_h, online);
                    if del {
                        to_delete = Some(i);
                    } else if edit {
                        to_edit = Some(i);
                    } else if mv != 0 {
                        to_move = Some((i, mv));
                    } else if fav {
                        to_fav = Some(i);
                    } else if clicked {
                        to_open = Some(i);
                    }
                    if k + 1 < chunk.len() {
                        ui.add_space(gap);
                    }
                }
            });
        }
    }
    }); // fim da página rolável

    if let Some(i) = to_delete {
        app.remove_connection(i);
    } else if let Some(i) = to_edit {
        app.form = Some(ConnForm::editar(i, &app.connections[i]));
    } else if let Some((i, dir)) = to_move {
        app.move_connection(i, dir);
    } else if let Some(i) = to_fav {
        app.connections[i].favorite = !app.connections[i].favorite;
        app.persist();
    } else if let Some(i) = to_open {
        app.open_session(i);
    }
}

/// Desenha um card. Retorna (excluir, editar, abrir, mover: -1=subir, +1=descer).
fn draw_card(
    ui: &mut egui::Ui,
    c: &Connection,
    w: f32,
    h: f32,
    online: Option<bool>,
) -> (bool, bool, bool, i32, bool) {
    // Hover do card inteiro (clareia o fundo + realça a borda), detectado antes de desenhar.
    let hovered =
        ui.rect_contains_pointer(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(w, h)));
    let card_bg = if hovered { Palette::CARD_HOVER } else { Palette::CARD };
    let card_border = if hovered { Palette::ACCENT } else { Palette::BORDER };
    let frame = egui::Frame::new()
        .fill(card_bg)
        .stroke(egui::Stroke::new(1.0, card_border))
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(14));
    let out = ui.allocate_ui(egui::vec2(w, h), |ui| {
        let inner = frame.show(ui, |ui| {
            ui.set_min_size(egui::vec2(w - 28.0, h - 28.0));
            let mut del = false;
            let mut edit = false;
            let mut mv = 0i32;
            let mut connect = false;
            let mut fav = false;

            ui.vertical(|ui| {
                // Linha 1: avatar colorido + nome/endereço
                ui.horizontal(|ui| {
                    let fab = c.fabricante.trim();
                    let (ini, col) = if fab.is_empty() {
                        vendor_look(&c.name)
                    } else {
                        vendor_look(fab)
                    };
                    let tint = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 40);
                    let edge = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 115);
                    egui::Frame::new()
                        .fill(tint)
                        .stroke(egui::Stroke::new(1.0, edge))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 9))
                        .show(ui, |ui| {
                            ui.label(RichText::new(ini).monospace().strong().color(col).size(15.0));
                        });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                            let dcol = match online {
                                Some(true) => Palette::GREEN,
                                _ => Palette::DIM,
                            };
                            ui.painter().circle_filled(dot.center(), 4.0, dcol);
                            ui.add_space(6.0);
                            ui.label(RichText::new(&c.name).strong().size(15.0).color(Palette::TEXT));
                            // Estrela de favorito (canto superior direito)
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (sr, sresp) =
                                        ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
                                    let scol = if c.favorite { Palette::AMBER } else { Palette::DIM };
                                    paint_star(ui.painter(), sr.center(), 8.0, scol);
                                    if sresp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if sresp.clicked() {
                                        fav = true;
                                    }
                                },
                            );
                        });
                        ui.label(RichText::new(c.endpoint()).monospace().size(12.0).color(Palette::MUTED));
                    });
                });

                ui.add_space(8.0);
                // Badges de protocolo / acesso
                ui.horizontal(|ui| {
                    match c.protocol {
                        Protocol::Telnet => {
                            theme::badge(ui, "TELNET", Palette::AMBER, Palette::AMBER_DARK)
                        }
                        _ => theme::badge(ui, c.protocol.label(), Palette::ACCENT, Palette::ACCENT_DARK),
                    }
                    if c.via_putty {
                        theme::badge(ui, "PuTTY", Palette::MUTED, Palette::CHIP);
                    }
                });

                ui.add_space(10.0);
                // Linha 2: Conectar (largo) + Editar + menu "..."
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let actions_w = 90.0; // editar + menu + espaços
                    let connect_w = (ui.available_width() - actions_w).max(100.0);
                    if connect_btn(ui, connect_w) {
                        connect = true;
                    }
                    if icon_btn(ui, icon_pencil).on_hover_text("Editar").clicked() {
                        edit = true;
                    }
                    ui.scope(|ui| {
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = Palette::CARD_HOVER;
                        ui.visuals_mut().widgets.inactive.bg_fill = Palette::CARD_HOVER;
                        ui.visuals_mut().widgets.inactive.bg_stroke =
                            egui::Stroke::new(1.0, Palette::BORDER);
                        ui.visuals_mut().widgets.hovered.bg_stroke =
                            egui::Stroke::new(1.0, Palette::ACCENT);
                        ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
                        ui.menu_button(
                            RichText::new("•••").size(14.0).strong().color(Palette::MUTED),
                            |ui| {
                                ui.set_min_width(150.0);
                                if ui.button("Subir").clicked() {
                                    mv = -1;
                                }
                                if ui.button("Descer").clicked() {
                                    mv = 1;
                                }
                                ui.separator();
                                if ui
                                    .button(RichText::new("Remover").color(Palette::AMBER))
                                    .clicked()
                                {
                                    del = true;
                                }
                            },
                        );
                    });
                });
            });
            (del, edit, mv, connect, fav)
        });
        inner.inner
    });

    // Abrir é pelo botão "Conectar" (o hover do card já está no frame acima).
    let (del, edit, mv, connect, fav) = out.inner;
    (del, edit, connect, mv, fav)
}

fn group_card(ui: &mut egui::Ui, icon: GIcon, title: &str, subtitle: &str, selected: bool) -> bool {
    let border = if selected { Palette::ACCENT } else { Palette::BORDER };
    let out = ui.allocate_ui(egui::vec2(200.0, 56.0), |ui| {
        egui::Frame::new()
            .fill(Palette::CARD)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(176.0);
                ui.set_max_width(176.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
                    match icon {
                        GIcon::Grid => icon_grid(ui.painter(), r, Palette::ACCENT),
                        GIcon::Folder => icon_folder(ui.painter(), r, Palette::ACCENT),
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).strong().size(13.0).color(Palette::TEXT));
                        ui.label(RichText::new(subtitle).size(11.0).color(Palette::MUTED));
                    });
                });
            });
    });
    let resp = out.response.interact(Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn terminal_view(app: &mut JrcNexusApp, ui: &mut egui::Ui, idx: usize) {
    let c = app.connections[idx].clone();
    let has_ssh = app.session.is_some();
    let connected = app.session.as_ref().map(|s| !s.is_closed()).unwrap_or(false);
    let (dot, status, status_color) = if !has_ssh {
        ("○", "Eco local", Palette::MUTED)
    } else if connected {
        ("●", "Conectada", Palette::GREEN)
    } else {
        ("●", "Desconectada", Palette::AMBER)
    };

    // Barra da sessão
    theme::panel().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(dot).color(status_color));
            ui.label(RichText::new(status).color(status_color).size(13.0));
            ui.add_space(12.0);
            ui.label(RichText::new(&c.name).strong().size(16.0));
            theme::badge(ui, c.protocol.label(), Palette::ACCENT, Palette::ACCENT_DARK);
            ui.label(RichText::new(c.endpoint()).monospace().size(12.0).color(Palette::MUTED));
            if !app.flash.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new(&app.flash).size(12.0).color(Palette::GREEN));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(RichText::new("Encerrar").color(Palette::AMBER))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    app.close_session();
                }
                if ui
                    .button(RichText::new("Exportar sessão").color(Palette::MUTED))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    match export_session(&app.term.text(), &c.name) {
                        Ok(path) => app.flash = format!("Sessão salva em {}", path.display()),
                        Err(e) => app.flash = format!("Falha ao exportar: {e}"),
                    }
                }
                if ui
                    .button(RichText::new("Copiar tela").color(Palette::MUTED))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    ui.ctx().copy_text(app.term.text());
                    app.flash = "Tela copiada".to_string();
                }
                if ui
                    .button(RichText::new("Snippets").color(Palette::MUTED))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    app.show_snippets = !app.show_snippets;
                }
                let can_files = matches!(c.protocol, Protocol::Ssh | Protocol::Telnet);
                let arq = ui.add_enabled(
                    can_files,
                    egui::Button::new(RichText::new("Arquivos").color(if can_files {
                        Palette::MUTED
                    } else {
                        Palette::DIM
                    })),
                );
                if arq
                    .on_hover_text(match c.protocol {
                        Protocol::Ssh => "Transferência de arquivos (SFTP)",
                        Protocol::Telnet => "Transferência de arquivos (FTP)",
                        _ => "Disponível em SSH e Telnet",
                    })
                    .clicked()
                {
                    app.files = Some(FileBrowser::new(&c));
                }
            });
        });
    });

    if app.open.is_none() {
        return; // sessão foi encerrada no botão acima
    }

    // Painel de snippets (comandos salvos). Retorna o comando a enviar, se houver.
    if let Some(cmd) = snippets_window(app, ui.ctx()) {
        let mut bytes = cmd.into_bytes();
        bytes.push(b'\r');
        if let Some(s) = &app.session {
            s.send_input(&bytes);
        }
    }

    ui.add_space(10.0);

    // Ajusta o tamanho do terminal à área disponível (e avisa o servidor).
    let font = egui::FontId::monospace(13.0);
    let char_w = ui.fonts(|f| f.glyph_width(&font, 'M')).max(1.0);
    let line_h = ui.fonts(|f| f.row_height(&font)).max(1.0);
    let avail = ui.available_size();
    let cols = (((avail.x - 36.0) / char_w).floor() as i32).max(20) as usize;
    let rows = (((avail.y - 36.0) / line_h).floor() as i32).max(6) as usize;
    if (cols, rows) != app.term.size() {
        app.term.resize(cols, rows);
        if let Some(s) = &app.session {
            s.resize(cols as u16, rows as u16);
        }
    }

    // Captura de teclado crua (estilo PuTTY), só quando não há formulário nem
    // o painel de snippets aberto (senão o que você digita neles iria pra sessão).
    if app.form.is_none() && !app.show_snippets {
        let mut keys: Vec<u8> = Vec::new();
        ui.input(|i| {
            for ev in &i.events {
                match ev {
                    egui::Event::Text(t) => keys.extend_from_slice(t.as_bytes()),
                    egui::Event::Paste(t) => keys.extend_from_slice(t.as_bytes()),
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        if let Some(b) = key_to_bytes(*key, modifiers) {
                            keys.extend_from_slice(&b);
                        }
                    }
                    _ => {}
                }
            }
        });
        if !keys.is_empty() {
            if let Some(s) = &app.session {
                s.send_input(&keys);
            } else {
                // Eco local: mostra o que foi digitado.
                let mut echo = Vec::with_capacity(keys.len() + 8);
                for b in &keys {
                    if *b == b'\r' {
                        echo.extend_from_slice(b"\r\n");
                    } else {
                        echo.push(*b);
                    }
                }
                app.term.feed(&echo);
            }
        }
    }

    // Área do terminal — desenha a grade de tela do emulador.
    let frame_out = egui::Frame::new()
        .fill(Palette::TERM_BG)
        .stroke(egui::Stroke::new(1.0, Palette::BORDER))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.label(term_layout(&app.term));
                });
        });

    // O terminal é um widget focável que "tranca" o Tab e as setas, para o egui não
    // mover o foco da janela ao pressioná-las.
    let term_id = egui::Id::new("jrcnexus_terminal");
    let resp = ui.interact(frame_out.response.rect, term_id, egui::Sense::click());
    if app.focus_term {
        resp.request_focus();
        app.focus_term = false;
    }
    if resp.clicked() {
        resp.request_focus();
    }
    if resp.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                term_id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: false,
                },
            );
        });
    }
}

/// Mapeia teclas especiais para os bytes que o terminal espera (setas, Enter, Esc, Ctrl+letra).
fn key_to_bytes(key: egui::Key, m: &egui::Modifiers) -> Option<Vec<u8>> {
    use egui::Key;
    let v = match key {
        Key::Enter => vec![b'\r'],
        Key::Backspace => vec![0x7f],
        Key::Tab => vec![b'\t'],
        Key::Escape => vec![0x1b],
        Key::ArrowUp => b"\x1b[A".to_vec(),
        Key::ArrowDown => b"\x1b[B".to_vec(),
        Key::ArrowRight => b"\x1b[C".to_vec(),
        Key::ArrowLeft => b"\x1b[D".to_vec(),
        Key::Home => b"\x1b[H".to_vec(),
        Key::End => b"\x1b[F".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        _ => {
            if m.ctrl {
                let ch = key.name().chars().next().unwrap_or(' ');
                if ch.is_ascii_alphabetic() {
                    return Some(vec![(ch.to_ascii_uppercase() as u8) & 0x1f]);
                }
            }
            return None;
        }
    };
    Some(v)
}

/// Abre a conexão no PuTTY externo, já logado com o usuário/senha do card.
/// Tenta o PuTTY do PATH e os caminhos padrão de instalação no Windows.
fn launch_putty(c: &Connection) -> bool {
    use std::process::Command;
    let candidates = [
        "putty",
        r"C:\Program Files\PuTTY\putty.exe",
        r"C:\Program Files (x86)\PuTTY\putty.exe",
    ];
    for exe in candidates {
        let mut cmd = Command::new(exe);
        match c.protocol {
            Protocol::Ssh => {
                let target = if c.user.trim().is_empty() {
                    c.host.clone()
                } else {
                    format!("{}@{}", c.user.trim(), c.host)
                };
                cmd.arg("-ssh").arg(target).arg("-P").arg(c.port.to_string());
                if !c.password.is_empty() {
                    cmd.arg("-pw").arg(&c.password);
                }
            }
            Protocol::Telnet => {
                cmd.arg("-telnet");
                if !c.user.trim().is_empty() {
                    cmd.arg("-l").arg(c.user.trim()); // auto-preenche o usuário (Telnet não aceita senha por CLI)
                }
                cmd.arg("-P").arg(c.port.to_string()).arg(&c.host);
            }
            Protocol::Serial => {
                cmd.arg("-serial").arg(&c.host);
            }
        }
        if cmd.spawn().is_ok() {
            return true;
        }
    }
    false
}

/// Monta o conteúdo do terminal como texto colorido (uma seção por trecho de cor).
fn term_layout(term: &Term) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    use egui::FontId;

    let font = FontId::monospace(13.0);
    let default_fg = Palette::TERM_FG;
    let mut job = LayoutJob::default();

    for (li, line) in term.runs().iter().enumerate() {
        if li > 0 {
            job.append(
                "\n",
                0.0,
                TextFormat { font_id: font.clone(), color: default_fg, ..Default::default() },
            );
        }
        for run in line {
            let mut color = run
                .fg
                .map(|(r, g, b)| Color32::from_rgb(r, g, b))
                .unwrap_or(default_fg);
            // Negrito sem fonte bold: clareia a cor (padrão clássico "bold = bright").
            if run.bold {
                color = brighten(color);
            }
            let mut fmt = TextFormat { font_id: font.clone(), color, ..Default::default() };
            if let Some((r, g, b)) = run.bg {
                fmt.background = Color32::from_rgb(r, g, b);
            }
            job.append(&run.text, 0.0, fmt);
        }
    }
    job
}

/// Clareia uma cor (move ~40% em direção ao branco) para simular negrito.
fn brighten(c: Color32) -> Color32 {
    let up = |v: u8| (v as u16 + (255 - v as u16) * 2 / 5) as u8;
    Color32::from_rgb(up(c.r()), up(c.g()), up(c.b()))
}

/// Pasta onde as sessões exportadas são salvas: Documentos\JRCNEXUS (fallback: cofre).
fn export_dir() -> std::path::PathBuf {
    if let Ok(up) = std::env::var("USERPROFILE") {
        let dir = std::path::Path::new(&up).join("Documents").join("JRCNEXUS");
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    vault::vault_path().with_file_name("")
}

/// Salva o texto da sessão num .txt e devolve o caminho.
fn export_session(text: &str, host: &str) -> std::io::Result<std::path::PathBuf> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe: String = host
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let path = export_dir().join(format!("sessao_{safe}_{ts}.txt"));
    std::fs::write(&path, text)?;
    Ok(path)
}

/// Janela de snippets (comandos salvos). Devolve o comando a enviar, se algum foi clicado.
fn snippets_window(app: &mut JrcNexusApp, ctx: &egui::Context) -> Option<String> {
    if !app.show_snippets {
        return None;
    }
    let mut send: Option<String> = None;
    let mut open = true;
    egui::Window::new(RichText::new("Snippets").size(16.0).strong())
        .open(&mut open)
        .frame(theme::window_frame())
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("Comandos salvos — clique em Enviar para mandar na sessão.").size(12.0).color(Palette::MUTED));
            ui.add_space(6.0);

            // Cadastro de novo snippet.
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.snip_name).hint_text("nome").desired_width(120.0));
                ui.add(egui::TextEdit::singleline(&mut app.snip_cmd).hint_text("comando (ex.: htop)").desired_width(200.0));
                if ui.button(RichText::new("Salvar").color(Color32::WHITE)).clicked()
                    && !app.snip_cmd.trim().is_empty()
                {
                    let name = if app.snip_name.trim().is_empty() {
                        app.snip_cmd.clone()
                    } else {
                        app.snip_name.clone()
                    };
                    app.snippets.push(Snippet { name, cmd: app.snip_cmd.clone() });
                    app.snip_name.clear();
                    app.snip_cmd.clear();
                    vault::save_snippets(&app.snippets);
                }
            });

            ui.separator();

            if app.snippets.is_empty() {
                ui.label(RichText::new("Nenhum snippet ainda.").size(12.0).color(Palette::MUTED));
            }
            let mut del: Option<usize> = None;
            for (i, s) in app.snippets.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Enviar").color(Palette::ACCENT)).clicked() {
                        send = Some(s.cmd.clone());
                    }
                    ui.label(RichText::new(&s.name).strong().size(13.0));
                    ui.label(RichText::new(&s.cmd).monospace().size(11.0).color(Palette::MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(RichText::new("remover").size(11.0).color(Palette::AMBER)).clicked() {
                            del = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = del {
                app.snippets.remove(i);
                vault::save_snippets(&app.snippets);
            }
        });
    app.show_snippets = open;
    send
}

/// Tamanho legível (B/KB/MB/GB).
fn human_size(n: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 3 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// Botão compacto e visível (azul) para a tela de Arquivos.
fn fbtn(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Palette::ACCENT).size(12.0))
            .fill(Palette::ACCENT_DARK)
            .stroke(egui::Stroke::new(1.0, Palette::ACCENT)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Janela "Transferência de arquivos": envio à esquerda, navegador à direita.
fn files_window(app: &mut JrcNexusApp, ctx: &egui::Context) {
    if app.files.is_none() {
        return;
    }
    let mut open = true;
    let mut close = false;
    let mut do_list: Option<String> = None;
    let mut do_download: Option<(String, String)> = None; // (remoto, nome)
    let mut do_upload = false;
    let mut pick_file = false;

    let screen = ctx.screen_rect();
    {
        let fb = app.files.as_mut().unwrap();
        egui::Window::new(RichText::new("Transferência de arquivos").size(16.0).strong())
            .open(&mut open)
            .frame(theme::window_frame())
            .collapsible(false)
            .resizable(true)
            .default_width(780.0)
            .default_height(520.0)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("{} · {}", fb.title, fb.endpoint))
                        .size(12.0)
                        .color(Palette::MUTED),
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    // ---- Esquerda: enviar arquivo ----
                    {
                        let ui = &mut cols[0];
                        ui.label(RichText::new("ENVIAR ARQUIVO").size(11.0).strong().color(Palette::MUTED));
                        ui.add_space(6.0);
                        if fbtn(ui, "Escolher arquivo...").clicked() {
                            pick_file = true;
                        }
                        let sel = fb
                            .local_file
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Nenhum arquivo selecionado".to_string());
                        ui.label(RichText::new(sel).size(12.0).color(Palette::MUTED));
                        ui.add_space(10.0);
                        ui.label(RichText::new("Diretório remoto").size(12.0));
                        let hint_dir = fb.path.clone();
                        ui.add(
                            egui::TextEdit::singleline(&mut fb.remote_dir)
                                .hint_text(hint_dir)
                                .desired_width(230.0),
                        );
                        ui.label(RichText::new("Vazio = pasta atual").size(10.0).color(Palette::DIM));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Nome remoto").size(12.0));
                        ui.add(
                            egui::TextEdit::singleline(&mut fb.remote_name)
                                .hint_text("Usar o nome original")
                                .desired_width(230.0),
                        );
                        ui.add_space(10.0);
                        let can_send = fb.local_file.is_some();
                        if ui
                            .add_enabled(
                                can_send,
                                egui::Button::new(RichText::new("Enviar arquivo").color(Color32::WHITE))
                                    .fill(Palette::ACCENT),
                            )
                            .clicked()
                        {
                            do_upload = true;
                        }
                    }
                    // ---- Direita: navegador de diretório ----
                    {
                        let ui = &mut cols[1];
                        ui.label(RichText::new("DIRETÓRIO ATUAL").size(11.0).strong().color(Palette::MUTED));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut fb.path_edit).desired_width(180.0));
                            if fbtn(ui, "Ir").clicked() {
                                do_list = Some(fb.path_edit.clone());
                            }
                            if fbtn(ui, "Subir").clicked() {
                                do_list = Some(remote_parent(&fb.path));
                            }
                            if fbtn(ui, "Atualizar").clicked() {
                                do_list = Some(fb.path.clone());
                            }
                        });
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical()
                            .max_height(360.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for e in &fb.entries {
                                    ui.horizontal(|ui| {
                                        let (txt, col) = if e.is_dir {
                                            (format!("{}/", e.name), Palette::ACCENT)
                                        } else {
                                            (e.name.clone(), Palette::TEXT)
                                        };
                                        ui.label(RichText::new(txt).monospace().size(12.0).color(col));
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if e.is_dir {
                                                    if fbtn(ui, "Abrir").clicked() {
                                                        do_list = Some(remote_join(&fb.path, &e.name));
                                                    }
                                                } else {
                                                    if fbtn(ui, "Baixar").clicked() {
                                                        do_download = Some((
                                                            remote_join(&fb.path, &e.name),
                                                            e.name.clone(),
                                                        ));
                                                    }
                                                    ui.label(
                                                        RichText::new(human_size(e.size))
                                                            .size(11.0)
                                                            .color(Palette::MUTED),
                                                    );
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let scol = if fb.status.starts_with("Erro") {
                                Palette::AMBER
                            } else if fb.status.starts_with("Enviado")
                                || fb.status.starts_with("Baixado")
                            {
                                Palette::GREEN
                            } else {
                                Palette::MUTED
                            };
                            ui.label(RichText::new(&fb.status).size(12.0).strong().color(scol));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if fbtn(ui, "Fechar").clicked() {
                                    close = true;
                                }
                            });
                        });
                    }
                });
            });
    }

    // Aplica as ações fora do empréstimo da janela.
    if pick_file {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            if let Some(fb) = &mut app.files {
                fb.local_file = Some(path);
            }
        }
    }
    if let Some(path) = do_list {
        if let Some(fb) = &app.files {
            fb.session.list(path);
        }
    }
    if let Some((remote, name)) = do_download {
        if let Some(save) = rfd::FileDialog::new().set_file_name(name.as_str()).save_file() {
            if let Some(fb) = &mut app.files {
                fb.session.download(remote, save.to_string_lossy().to_string());
                fb.status = "Baixando...".to_string();
            }
        }
    }
    if do_upload {
        if let Some(fb) = &mut app.files {
            if let Some(local) = fb.local_file.clone() {
                let fname = local
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "arquivo".to_string());
                let name = if fb.remote_name.trim().is_empty() {
                    fname
                } else {
                    fb.remote_name.trim().to_string()
                };
                let dir = if fb.remote_dir.trim().is_empty() {
                    fb.path.clone()
                } else {
                    fb.remote_dir.trim().to_string()
                };
                let remote = remote_join(&dir, &name);
                fb.session.upload(local.to_string_lossy().to_string(), remote);
                fb.status = "Enviando...".to_string();
                // Não atualiza a lista automaticamente aqui: assim a mensagem de
                // resultado ("Enviado: ..." ou "Erro: ...") fica visível. Use "Atualizar".
            }
        }
    }
    if close || !open {
        app.files = None;
    }
}

/// Porta padrão por protocolo (SSH 22, Telnet 23; Serial não usa porta TCP).
fn default_port(p: Protocol) -> &'static str {
    match p {
        Protocol::Ssh => "22",
        Protocol::Telnet => "23",
        Protocol::Serial => "",
    }
}

fn banner_echo(c: &Connection) -> String {
    format!(
        "[ {} {} — modo eco local (sem conexão real) ]\n\n\
         Para conectar de verdade: abra o lápis do card, preencha Usuário e Senha, \
         deixe o protocolo em SSH e use \"Salvar e conectar\".\n\n",
        c.protocol.label(),
        c.endpoint()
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

// ---- Ícones desenhados (sem depender de fontes/emoji) ----

fn action_icon(ui: &mut egui::Ui, draw: impl Fn(&egui::Painter, egui::Rect, Color32)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
    let c = if resp.hovered() { Palette::ACCENT } else { Palette::DIM };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw(ui.painter(), rect, c);
    resp
}

/// Indicador do fabricante no card: iniciais + cor (igual ao vendor_color/vendor_initials do ManagerPro).
fn vendor_look(f: &str) -> (String, Color32) {
    let name = f.trim();
    let mut initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase();
    if initials.chars().count() < 2 {
        initials = name.chars().take(2).collect::<String>().to_uppercase();
    }
    let palette = [
        Color32::from_rgb(0x2f, 0x7c, 0xf6),
        Color32::from_rgb(0x16, 0xa3, 0x4a),
        Color32::from_rgb(0xd9, 0x6a, 0x16),
        Color32::from_rgb(0x7c, 0x3a, 0xed),
        Color32::from_rgb(0xdc, 0x26, 0x26),
        Color32::from_rgb(0x0d, 0x94, 0x88),
        Color32::from_rgb(0xdb, 0x27, 0x77),
    ];
    let mut h: u32 = 0;
    for b in name.bytes() {
        h = h.wrapping_mul(131).wrapping_add(b as u32);
    }
    (initials, palette[(h as usize) % palette.len()])
}

fn icon_pencil(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    // Lápis preenchido na diagonal, com a ponta embaixo-esquerda.
    let r = rect.shrink(3.0);
    let tip = egui::pos2(r.left(), r.bottom());
    let end = egui::pos2(r.right(), r.top());
    let dir = (end - tip).normalized();
    let perp = egui::vec2(-dir.y, dir.x) * 2.3;
    let b = tip + dir * 5.0; // base, logo após a ponta
    let e = end - dir * 3.5; // antes da borracha
    // corpo
    p.add(egui::Shape::convex_polygon(
        vec![b + perp, e + perp, e - perp, b - perp],
        c,
        egui::Stroke::NONE,
    ));
    // ponta
    p.add(egui::Shape::convex_polygon(vec![tip, b + perp, b - perp], c, egui::Stroke::NONE));
    // borracha
    p.add(egui::Shape::convex_polygon(
        vec![e + perp, end + perp, end - perp, e - perp],
        c,
        egui::Stroke::new(1.0, c),
    ));
}

fn icon_trash(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    // Lixeira: alça, tampa, corpo em trapézio e ranhuras.
    let r = rect.shrink(3.0);
    let s = egui::Stroke::new(1.5, c);
    let cx = r.center().x;
    let lid = r.top() + 4.0;
    // alça
    p.line_segment([egui::pos2(cx - 3.0, r.top() + 1.0), egui::pos2(cx + 3.0, r.top() + 1.0)], s);
    p.line_segment([egui::pos2(cx - 3.0, r.top() + 1.0), egui::pos2(cx - 3.0, lid)], s);
    p.line_segment([egui::pos2(cx + 3.0, r.top() + 1.0), egui::pos2(cx + 3.0, lid)], s);
    // tampa
    p.line_segment([egui::pos2(r.left(), lid), egui::pos2(r.right(), lid)], s);
    // corpo (trapézio)
    let bl = egui::pos2(r.left() + 1.5, lid);
    let br = egui::pos2(r.right() - 1.5, lid);
    let fbl = egui::pos2(r.left() + 3.0, r.bottom());
    let fbr = egui::pos2(r.right() - 3.0, r.bottom());
    p.line_segment([bl, fbl], s);
    p.line_segment([br, fbr], s);
    p.line_segment([fbl, fbr], s);
    // ranhuras
    p.line_segment([egui::pos2(cx, lid + 3.0), egui::pos2(cx, r.bottom() - 2.0)], s);
    p.line_segment([egui::pos2(cx - 3.5, lid + 3.0), egui::pos2(cx - 4.0, r.bottom() - 2.0)], s);
    p.line_segment([egui::pos2(cx + 3.5, lid + 3.0), egui::pos2(cx + 4.0, r.bottom() - 2.0)], s);
}

fn icon_up(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    // Chevron apontando para cima (subir na ordem).
    let r = rect.shrink(4.0);
    let s = egui::Stroke::new(1.8, c);
    let cx = r.center().x;
    p.line_segment([egui::pos2(r.left(), r.bottom()), egui::pos2(cx, r.top())], s);
    p.line_segment([egui::pos2(cx, r.top()), egui::pos2(r.right(), r.bottom())], s);
}

fn icon_down(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    // Chevron apontando para baixo (descer na ordem).
    let r = rect.shrink(4.0);
    let s = egui::Stroke::new(1.8, c);
    let cx = r.center().x;
    p.line_segment([egui::pos2(r.left(), r.top()), egui::pos2(cx, r.bottom())], s);
    p.line_segment([egui::pos2(cx, r.bottom()), egui::pos2(r.right(), r.top())], s);
}

/// Desenha uma estrela (contorno) — favorito.
fn paint_star(p: &egui::Painter, center: egui::Pos2, r: f32, color: Color32) {
    let r_in = r * 0.42;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 5.0;
        let rad = if i % 2 == 0 { r } else { r_in };
        pts.push(egui::pos2(center.x + rad * a.cos(), center.y + rad * a.sin()));
    }
    p.add(egui::Shape::Path(egui::epaint::PathShape::closed_line(
        pts,
        egui::Stroke::new(1.6, color),
    )));
}

/// Marca "nexus": nó central ligado a 3 nós — logo do JRCNEXUS.
fn draw_logo(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    let cen = rect.center();
    let rad = rect.width().min(rect.height()) * 0.42;
    let base = -std::f32::consts::FRAC_PI_2;
    for k in 0..3 {
        let a = base + k as f32 * std::f32::consts::TAU / 3.0;
        let n = egui::pos2(cen.x + rad * a.cos(), cen.y + rad * a.sin());
        p.line_segment([cen, n], egui::Stroke::new(1.6, c));
        p.circle_filled(n, 2.2, c);
    }
    p.circle_filled(cen, 3.0, c);
}

/// Item da barra lateral (ativo = fundo azul-escuro + borda azul).
fn nav_item(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
    let hov = resp.hovered();
    let bg = if active {
        Palette::ACCENT_DARK
    } else if hov {
        Palette::CARD
    } else {
        Color32::TRANSPARENT
    };
    let border = if active { Palette::ACCENT } else { Color32::TRANSPARENT };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(10),
        bg,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let txt = if active {
        Color32::from_rgb(0xcf, 0xe0, 0xff)
    } else {
        Palette::MUTED
    };
    ui.painter().text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        txt,
    );
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Botão "Conectar" largo (azul-escuro + borda, vira azul sólido no hover).
fn connect_btn(ui: &mut egui::Ui, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), Sense::click());
    let hov = resp.hovered();
    let (bg, txt) = if hov {
        (Palette::ACCENT, Color32::WHITE)
    } else {
        (Palette::ACCENT_DARK, Color32::from_rgb(0xbc, 0xd4, 0xff))
    };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(9),
        bg,
        egui::Stroke::new(1.0, Palette::ACCENT),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Conectar",
        egui::FontId::proportional(13.5),
        txt,
    );
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Botão de ícone com fundo e borda (visível), usado nos cards (editar / menu).
fn icon_btn(ui: &mut egui::Ui, draw: fn(&egui::Painter, egui::Rect, Color32)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 32.0), Sense::click());
    let hov = resp.hovered();
    let bg = if hov { Palette::PANEL } else { Palette::CARD_HOVER };
    let border = if hov { Palette::ACCENT } else { Palette::BORDER };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(8),
        bg,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let col = if hov { Palette::TEXT } else { Palette::MUTED };
    draw(ui.painter(), rect.shrink(7.0), col);
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn icon_search(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    // Lupa: círculo + cabo.
    let r = rect.shrink(4.0);
    let cen = egui::pos2(r.left() + r.width() * 0.42, r.top() + r.height() * 0.42);
    let rad = r.width() * 0.26;
    p.circle_stroke(cen, rad, egui::Stroke::new(1.6, c));
    let a = egui::pos2(cen.x + rad * 0.72, cen.y + rad * 0.72);
    let b = egui::pos2(r.right(), r.bottom());
    p.line_segment([a, b], egui::Stroke::new(1.8, c));
}

fn icon_grid(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    let r = rect.shrink(3.0);
    let g = 2.0;
    let w = (r.width() - g) / 2.0;
    let h = (r.height() - g) / 2.0;
    for (ix, iy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let x = r.left() + ix as f32 * (w + g);
        let y = r.top() + iy as f32 * (h + g);
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)), egui::CornerRadius::same(1), c);
    }
}

fn icon_folder(p: &egui::Painter, rect: egui::Rect, c: Color32) {
    let r = rect.shrink(3.0);
    let s = egui::Stroke::new(1.6, c);
    let top = r.top() + 4.0;
    p.rect_stroke(
        egui::Rect::from_min_max(egui::pos2(r.left(), top), egui::pos2(r.right(), r.bottom())),
        egui::CornerRadius::same(2),
        s,
        egui::StrokeKind::Inside,
    );
    // aba
    p.line_segment([egui::pos2(r.left(), top), egui::pos2(r.left() + 3.0, r.top())], s);
    p.line_segment([egui::pos2(r.left() + 3.0, r.top()), egui::pos2(r.left() + 8.0, r.top())], s);
    p.line_segment([egui::pos2(r.left() + 8.0, r.top()), egui::pos2(r.left() + 10.0, top)], s);
}
