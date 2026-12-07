// Camada de SSH real do JRCNEXUS Desktop, com makiko (SSH 100% Rust puro, RustCrypto).
// Não exige NASM/CMake no Windows. A conexão roda numa thread com runtime tokio;
// a UI fala por canais std::mpsc: entrada (teclas) vai pela tx_in, saída volta em TermMsg.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

pub enum TermMsg {
    Data(Vec<u8>),
    Info(String),
    Closed(String),
}

pub struct SshSession {
    rx: Receiver<TermMsg>,
    tx_in: Sender<Vec<u8>>,
    tx_resize: Sender<(u16, u16)>,
    closed: bool,
}

impl SshSession {
    pub fn connect(host: String, port: u16, user: String, password: String) -> Self {
        let (tx_out, rx) = channel::<TermMsg>();
        let (tx_in, rx_in) = channel::<Vec<u8>>();
        let (tx_resize, rx_resize) = channel::<(u16, u16)>();

        thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx_out.send(TermMsg::Closed(format!("Falha ao iniciar runtime: {e}")));
                    return;
                }
            };
            let result = rt.block_on(run(host, port, user, password, tx_out.clone(), rx_in, rx_resize));
            if let Err(e) = result {
                let _ = tx_out.send(TermMsg::Closed(format!("Erro: {e}")));
            }
        });

        Self { rx, tx_in, tx_resize, closed: false }
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.tx_resize.send((cols, rows));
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

async fn run(
    host: String,
    port: u16,
    user: String,
    password: String,
    tx: Sender<TermMsg>,
    rx_in: Receiver<Vec<u8>>,
    rx_resize: Receiver<(u16, u16)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = tx.send(TermMsg::Info(format!("Conectando a {host}:{port}...")));

    let socket = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
    let config = makiko::ClientConfig::default();
    let (client, mut client_rx, client_fut) = makiko::Client::open(socket, config)?;

    // Dirige a conexão em segundo plano.
    tokio::spawn(async move {
        let _ = client_fut.await;
    });

    // Aceita a host key do servidor (protótipo: aceita qualquer uma).
    tokio::spawn(async move {
        loop {
            match client_rx.recv().await {
                Ok(Some(makiko::ClientEvent::ServerPubkey(_pubkey, accept))) => {
                    accept.accept();
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }
    });

    // Autenticação por senha.
    match client.auth_password(user, password).await? {
        makiko::AuthPasswordResult::Success => {}
        _ => {
            let _ = tx.send(TermMsg::Closed("Autenticação falhou (usuário/senha).".into()));
            return Ok(());
        }
    }
    let _ = tx.send(TermMsg::Info("Autenticado. Abrindo shell...".into()));

    // Abre sessão, PTY e shell.
    let (session, mut session_rx) = client.open_session(makiko::ChannelConfig::default()).await?;
    let pty = makiko::PtyRequest {
        term: "xterm".into(),
        width: 120,
        height: 34,
        width_px: 0,
        height_px: 0,
        modes: makiko::PtyTerminalModes::new(),
    };
    session.request_pty(&pty)?;
    session.shell()?;
    let _ = tx.send(TermMsg::Info("Conectado.".into()));

    let session = std::sync::Arc::new(session);

    // Tarefa dedicada: lê a saída do servidor e manda pra UI num fluxo contínuo,
    // sem depender do ciclo de digitação (evita travar).
    let tx_read = tx.clone();
    tokio::spawn(async move {
        loop {
            match session_rx.recv().await {
                Ok(Some(makiko::SessionEvent::StdoutData(d))) => {
                    let _ = tx_read.send(TermMsg::Data(d.to_vec()));
                }
                Ok(Some(makiko::SessionEvent::StderrData(d))) => {
                    let _ = tx_read.send(TermMsg::Data(d.to_vec()));
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => {
                    let _ = tx_read.send(TermMsg::Closed("Sessão encerrada.".into()));
                    break;
                }
            }
        }
    });

    // Loop principal: envia teclas e redimensionamentos.
    loop {
        while let Ok((cols, rows)) = rx_resize.try_recv() {
            let _ = session.window_change(&makiko::WindowChange {
                width: cols as u32,
                height: rows as u32,
                width_px: 0,
                height_px: 0,
            });
        }
        match rx_in.try_recv() {
            Ok(data) => {
                if session.send_stdin(bytes::Bytes::from(data)).await.is_err() {
                    break;
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                tokio::time::sleep(Duration::from_millis(8)).await;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
        }
    }

    Ok(())
}
