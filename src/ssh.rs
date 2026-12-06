// Camada de SSH real do JRCNEXUS Desktop, com russh (Rust puro).
// A conexão roda numa thread própria (runtime tokio current-thread). A UI fala com ela
// por canais std::mpsc: entrada (teclas) vai pela tx_in; saída (bytes do servidor) volta em TermMsg.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

pub enum TermMsg {
    Data(String),
    Info(String),
    Closed(String),
}

pub struct SshSession {
    rx: Receiver<TermMsg>,
    tx_in: Sender<Vec<u8>>,
    closed: bool,
}

impl SshSession {
    pub fn connect(host: String, port: u16, user: String, password: String) -> Self {
        let (tx_out, rx) = channel::<TermMsg>();
        let (tx_in, rx_in) = channel::<Vec<u8>>();

        thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx_out.send(TermMsg::Closed(format!("Falha ao iniciar runtime: {e}")));
                    return;
                }
            };
            match rt.block_on(run(host, port, user, password, tx_out.clone(), rx_in)) {
                Ok(()) => {
                    let _ = tx_out.send(TermMsg::Closed("Sessão encerrada.".into()));
                }
                Err(e) => {
                    let _ = tx_out.send(TermMsg::Closed(format!("Erro: {e}")));
                }
            }
        });

        Self { rx, tx_in, closed: false }
    }

    /// Consome todas as mensagens pendentes (chamado a cada frame pela UI).
    pub fn drain(&mut self) -> Vec<TermMsg> {
        let mut v = Vec::new();
        while let Ok(m) = self.rx.try_recv() {
            if matches!(m, TermMsg::Closed(_)) {
                self.closed = true;
            }
            v.push(m);
        }
        v
    }

    pub fn send_input(&self, data: &[u8]) {
        let _ = self.tx_in.send(data.to_vec());
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

struct Handler;

impl russh::client::Handler for Handler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh::keys::ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        // Protótipo: aceita qualquer host key.
        // TODO: validar fingerprint confiável (cofre, como o ManagerPro).
        Ok(true)
    }
}

async fn run(
    host: String,
    port: u16,
    user: String,
    password: String,
    tx: Sender<TermMsg>,
    rx_in: Receiver<Vec<u8>>,
) -> Result<(), russh::Error> {
    use russh::client;
    use std::sync::Arc;

    let _ = tx.send(TermMsg::Info(format!("Conectando a {host}:{port}...")));
    let config = Arc::new(client::Config::default());
    let mut session = client::connect(config, (host.as_str(), port), Handler).await?;

    let auth = session.authenticate_password(user, password).await?;
    if !auth.success() {
        let _ = tx.send(TermMsg::Closed("Autenticação falhou (usuário/senha).".into()));
        return Ok(());
    }
    let _ = tx.send(TermMsg::Info("Autenticado. Abrindo shell...".into()));

    let mut channel = session.channel_open_session().await?;
    channel.request_pty(false, "xterm-256color", 120, 40, 0, 0, &[]).await?;
    channel.request_shell(true).await?;
    let _ = tx.send(TermMsg::Info("Conectado.".into()));

    loop {
        // Envia o que o usuário digitou desde o último ciclo.
        while let Ok(bytes) = rx_in.try_recv() {
            channel.data(&bytes[..]).await?;
        }

        tokio::select! {
            msg = channel.wait() => {
                match msg {
                    Some(russh::ChannelMsg::Data { ref data }) => {
                        let _ = tx.send(TermMsg::Data(strip_ansi(&String::from_utf8_lossy(data))));
                    }
                    Some(russh::ChannelMsg::ExtendedData { ref data, .. }) => {
                        let _ = tx.send(TermMsg::Data(strip_ansi(&String::from_utf8_lossy(data))));
                    }
                    Some(russh::ChannelMsg::Close) | None => break,
                    _ => {}
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(25)) => {}
        }
    }

    Ok(())
}

/// Remove sequências ANSI (cores, cursor) para exibição em texto simples.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    while let Some(&c2) = chars.peek() {
                        chars.next();
                        if ('@'..='~').contains(&c2) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(&c2) = chars.peek() {
                        chars.next();
                        if c2 == '\u{07}' {
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            },
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}
