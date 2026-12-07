// Cliente SFTP (v3) do JRCNEXUS Desktop, 100% Rust puro sobre o canal do makiko.
// Abre o subsistema "sftp" numa conexão SSH própria (separada do terminal) e fala
// o protocolo SFTP direto (listar diretório, baixar e enviar arquivo). Roda numa
// thread com runtime tokio; a UI conversa por canais (comandos entram, msgs voltam).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

type BErr = Box<dyn std::error::Error>;

/// Um item do diretório remoto.
pub struct FtpEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Comandos que a UI envia para a sessão SFTP.
pub enum FtpCmd {
    List(String),
    Download { remote: String, local: String },
    Upload { local: String, remote: String },
}

/// Mensagens que a sessão SFTP devolve para a UI.
pub enum FtpMsg {
    Connected(String), // diretório inicial (home)
    Listing { path: String, entries: Vec<FtpEntry> },
    Status(String),
    Error(String),
}

pub struct SftpSession {
    tx_cmd: UnboundedSender<FtpCmd>,
    rx: Receiver<FtpMsg>,
}

impl SftpSession {
    pub fn connect(host: String, port: u16, user: String, password: String) -> Self {
        let (tx_cmd, rx_cmd) = unbounded_channel::<FtpCmd>();
        let (tx_out, rx) = channel::<FtpMsg>();

        thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx_out.send(FtpMsg::Error(format!("Falha ao iniciar runtime: {e}")));
                    return;
                }
            };
            if let Err(e) = rt.block_on(run(host, port, user, password, tx_out.clone(), rx_cmd)) {
                let _ = tx_out.send(FtpMsg::Error(format!("{e}")));
            }
        });

        Self { tx_cmd, rx }
    }

    pub fn drain(&mut self) -> Vec<FtpMsg> {
        let mut v = Vec::new();
        while let Ok(m) = self.rx.try_recv() {
            v.push(m);
        }
        v
    }

    pub fn list(&self, path: String) {
        let _ = self.tx_cmd.send(FtpCmd::List(path));
    }

    pub fn download(&self, remote: String, local: String) {
        let _ = self.tx_cmd.send(FtpCmd::Download { remote, local });
    }

    pub fn upload(&self, local: String, remote: String) {
        let _ = self.tx_cmd.send(FtpCmd::Upload { local, remote });
    }
}

// ---- Driver do protocolo SFTP ----

const FXP_INIT: u8 = 1;
const FXP_VERSION: u8 = 2;
const FXP_OPEN: u8 = 3;
const FXP_CLOSE: u8 = 4;
const FXP_READ: u8 = 5;
const FXP_WRITE: u8 = 6;
const FXP_OPENDIR: u8 = 11;
const FXP_READDIR: u8 = 12;
const FXP_REALPATH: u8 = 16;
const FXP_STATUS: u8 = 101;
const FXP_HANDLE: u8 = 102;
const FXP_DATA: u8 = 103;
const FXP_NAME: u8 = 104;

// pflags do OPEN
const FXF_READ: u32 = 0x1;
const FXF_WRITE: u32 = 0x2;
const FXF_CREAT: u32 = 0x8;
const FXF_TRUNC: u32 = 0x10;

// Bloco de leitura/escrita. Mantido abaixo do tamanho máximo do canal SSH (32768),
// contando o cabeçalho do pacote SFTP, para a escrita não estourar e falhar.
const CHUNK: usize = 16384;

struct Sftp {
    session: makiko::Session,
    rx: makiko::SessionReceiver,
    buf: Vec<u8>,
    id: u32,
}

impl Sftp {
    fn next_id(&mut self) -> u32 {
        self.id = self.id.wrapping_add(1);
        self.id
    }

    async fn send(&self, typ: u8, payload: &[u8]) -> Result<(), BErr> {
        let mut pkt = Vec::with_capacity(5 + payload.len());
        put_u32(&mut pkt, (1 + payload.len()) as u32);
        pkt.push(typ);
        pkt.extend_from_slice(payload);
        self.session.send_stdin(bytes::Bytes::from(pkt)).await?;
        Ok(())
    }

    /// Lê um pacote SFTP completo (uint32 len + byte type + payload) do canal.
    async fn read_packet(&mut self) -> Result<(u8, Vec<u8>), BErr> {
        loop {
            if self.buf.len() >= 4 {
                let len = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
                if len == 0 {
                    return Err("pacote SFTP inválido (tamanho 0)".into());
                }
                if self.buf.len() >= 4 + len {
                    let typ = self.buf[4];
                    let payload = self.buf[5..4 + len].to_vec();
                    self.buf.drain(..4 + len);
                    return Ok((typ, payload));
                }
            }
            match self.rx.recv().await {
                Ok(Some(makiko::SessionEvent::StdoutData(d))) => self.buf.extend_from_slice(&d),
                Ok(Some(makiko::SessionEvent::StderrData(_))) => {}
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => return Err("conexão SFTP encerrada".into()),
            }
        }
    }

    async fn init(&mut self) -> Result<(), BErr> {
        let mut p = Vec::new();
        put_u32(&mut p, 3); // versão 3
        self.send(FXP_INIT, &p).await?;
        let (typ, _payload) = self.read_packet().await?;
        if typ != FXP_VERSION {
            return Err(format!("resposta inesperada no init SFTP (tipo {typ})").into());
        }
        Ok(())
    }

    async fn realpath(&mut self, path: &str) -> Result<String, BErr> {
        let id = self.next_id();
        let mut p = Vec::new();
        put_u32(&mut p, id);
        put_str(&mut p, path.as_bytes());
        self.send(FXP_REALPATH, &p).await?;
        let (typ, payload) = self.read_packet().await?;
        let mut c = Cur::new(&payload);
        let _id = c.u32()?;
        if typ == FXP_NAME {
            let _count = c.u32()?;
            let name = c.str_bytes()?;
            Ok(String::from_utf8_lossy(&name).to_string())
        } else {
            Err(format!("realpath falhou (tipo {typ})").into())
        }
    }

    async fn close(&mut self, handle: &[u8]) -> Result<(), BErr> {
        let id = self.next_id();
        let mut p = Vec::new();
        put_u32(&mut p, id);
        put_str(&mut p, handle);
        self.send(FXP_CLOSE, &p).await?;
        let _ = self.read_packet().await?; // status (ignorado)
        Ok(())
    }

    async fn list(&mut self, path: &str) -> Result<Vec<FtpEntry>, BErr> {
        // Abre o diretório.
        let id = self.next_id();
        let mut p = Vec::new();
        put_u32(&mut p, id);
        put_str(&mut p, path.as_bytes());
        self.send(FXP_OPENDIR, &p).await?;
        let (typ, payload) = self.read_packet().await?;
        if typ != FXP_HANDLE {
            let mut c = Cur::new(&payload);
            let _ = c.u32();
            let code = c.u32().unwrap_or(4);
            return Err(format!("abrir diretório falhou (status {code})").into());
        }
        let handle = {
            let mut c = Cur::new(&payload);
            let _id = c.u32()?;
            c.str_bytes()?
        };

        let mut entries: Vec<FtpEntry> = Vec::new();
        loop {
            let id = self.next_id();
            let mut p = Vec::new();
            put_u32(&mut p, id);
            put_str(&mut p, &handle);
            self.send(FXP_READDIR, &p).await?;
            let (typ, payload) = self.read_packet().await?;
            if typ != FXP_NAME {
                break; // FXP_STATUS (EOF) ou outro: terminou
            }
            let mut c = Cur::new(&payload);
            let _id = c.u32()?;
            let count = c.u32()?;
            for _ in 0..count {
                let fname = c.str_bytes()?;
                let longname = c.str_bytes()?;
                let (size, perms) = c.attrs()?;
                let name = String::from_utf8_lossy(&fname).to_string();
                if name == "." || name == ".." {
                    continue;
                }
                let is_dir = if perms != 0 {
                    (perms & 0o170000) == 0o040000
                } else {
                    longname.first() == Some(&b'd')
                };
                entries.push(FtpEntry { name, is_dir, size });
            }
        }
        let _ = self.close(&handle).await;

        // Pastas primeiro, depois por nome.
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    async fn download(&mut self, remote: &str, local: &str) -> Result<(), BErr> {
        let id = self.next_id();
        let mut p = Vec::new();
        put_u32(&mut p, id);
        put_str(&mut p, remote.as_bytes());
        put_u32(&mut p, FXF_READ);
        put_u32(&mut p, 0); // attrs vazios
        self.send(FXP_OPEN, &p).await?;
        let (typ, payload) = self.read_packet().await?;
        if typ != FXP_HANDLE {
            let mut c = Cur::new(&payload);
            let _ = c.u32();
            let code = c.u32().unwrap_or(4);
            return Err(format!("abrir arquivo falhou (status {code})").into());
        }
        let handle = {
            let mut c = Cur::new(&payload);
            let _id = c.u32()?;
            c.str_bytes()?
        };

        let mut file = std::fs::File::create(local)?;
        let mut offset: u64 = 0;
        loop {
            let id = self.next_id();
            let mut p = Vec::new();
            put_u32(&mut p, id);
            put_str(&mut p, &handle);
            put_u64(&mut p, offset);
            put_u32(&mut p, CHUNK as u32);
            self.send(FXP_READ, &p).await?;
            let (typ, payload) = self.read_packet().await?;
            if typ == FXP_DATA {
                let mut c = Cur::new(&payload);
                let _id = c.u32()?;
                let data = c.str_bytes()?;
                if data.is_empty() {
                    break;
                }
                use std::io::Write;
                file.write_all(&data)?;
                offset += data.len() as u64;
            } else {
                break; // FXP_STATUS (EOF) ou erro
            }
        }
        let _ = self.close(&handle).await;
        Ok(())
    }

    async fn upload(&mut self, local: &str, remote: &str) -> Result<u64, BErr> {
        let data = std::fs::read(local)?;
        let total = data.len() as u64;
        let id = self.next_id();
        let mut p = Vec::new();
        put_u32(&mut p, id);
        put_str(&mut p, remote.as_bytes());
        put_u32(&mut p, FXF_WRITE | FXF_CREAT | FXF_TRUNC);
        put_u32(&mut p, 0); // attrs vazios
        self.send(FXP_OPEN, &p).await?;
        let (typ, payload) = self.read_packet().await?;
        if typ != FXP_HANDLE {
            let mut c = Cur::new(&payload);
            let _ = c.u32();
            let code = c.u32().unwrap_or(4);
            return Err(format!("criar arquivo falhou (status {code})").into());
        }
        let handle = {
            let mut c = Cur::new(&payload);
            let _id = c.u32()?;
            c.str_bytes()?
        };

        let mut offset: u64 = 0;
        for chunk in data.chunks(CHUNK) {
            let id = self.next_id();
            let mut p = Vec::new();
            put_u32(&mut p, id);
            put_str(&mut p, &handle);
            put_u64(&mut p, offset);
            put_str(&mut p, chunk);
            self.send(FXP_WRITE, &p).await?;
            let (typ, payload) = self.read_packet().await?;
            if typ == FXP_STATUS {
                let mut c = Cur::new(&payload);
                let _id = c.u32()?;
                let code = c.u32()?;
                if code != 0 {
                    let _ = self.close(&handle).await;
                    return Err(format!("escrita falhou (status {code})").into());
                }
            }
            offset += chunk.len() as u64;
        }
        let _ = self.close(&handle).await;
        Ok(total)
    }
}

async fn run(
    host: String,
    port: u16,
    user: String,
    password: String,
    tx: Sender<FtpMsg>,
    mut rx_cmd: UnboundedReceiver<FtpCmd>,
) -> Result<(), BErr> {
    let _ = tx.send(FtpMsg::Status(format!("Conectando a {host}:{port}...")));

    let socket = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
    let config = makiko::ClientConfig::default();
    let (client, mut client_rx, client_fut) = makiko::Client::open(socket, config)?;

    tokio::spawn(async move {
        let _ = client_fut.await;
    });
    tokio::spawn(async move {
        loop {
            match client_rx.recv().await {
                Ok(Some(makiko::ClientEvent::ServerPubkey(_pubkey, accept))) => accept.accept(),
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }
    });

    match client.auth_password(user, password).await? {
        makiko::AuthPasswordResult::Success => {}
        _ => {
            let _ = tx.send(FtpMsg::Error("Autenticação falhou (usuário/senha).".into()));
            return Ok(());
        }
    }

    let (session, session_rx) = client.open_session(makiko::ChannelConfig::default()).await?;
    session.subsystem("sftp")?;

    let mut sftp = Sftp { session, rx: session_rx, buf: Vec::new(), id: 0 };
    sftp.init().await?;

    let home = sftp.realpath(".").await.unwrap_or_else(|_| "/".to_string());
    let _ = tx.send(FtpMsg::Connected(home.clone()));
    match sftp.list(&home).await {
        Ok(entries) => {
            let _ = tx.send(FtpMsg::Listing { path: home.clone(), entries });
        }
        Err(e) => {
            let _ = tx.send(FtpMsg::Error(format!("Listar {home}: {e}")));
        }
    }

    while let Some(cmd) = rx_cmd.recv().await {
        match cmd {
            FtpCmd::List(path) => match sftp.list(&path).await {
                Ok(entries) => {
                    let _ = tx.send(FtpMsg::Listing { path, entries });
                }
                Err(e) => {
                    let _ = tx.send(FtpMsg::Error(format!("Listar {path}: {e}")));
                }
            },
            FtpCmd::Download { remote, local } => {
                let _ = tx.send(FtpMsg::Status(format!("Baixando {remote}...")));
                match sftp.download(&remote, &local).await {
                    Ok(()) => {
                        let _ = tx.send(FtpMsg::Status(format!("Baixado para {local}")));
                    }
                    Err(e) => {
                        let _ = tx.send(FtpMsg::Error(format!("Baixar {remote}: {e}")));
                    }
                }
            }
            FtpCmd::Upload { local, remote } => {
                let _ = tx.send(FtpMsg::Status(format!("Enviando para {remote}...")));
                match sftp.upload(&local, &remote).await {
                    Ok(n) => {
                        let _ = tx.send(FtpMsg::Status(format!("Enviado: {remote} ({n} bytes)")));
                    }
                    Err(e) => {
                        let _ = tx.send(FtpMsg::Error(format!("Enviar {remote}: {e}")));
                    }
                }
            }
        }
    }

    Ok(())
}

// ---- Helpers de serialização ----

fn put_u32(v: &mut Vec<u8>, n: u32) {
    v.extend_from_slice(&n.to_be_bytes());
}
fn put_u64(v: &mut Vec<u8>, n: u64) {
    v.extend_from_slice(&n.to_be_bytes());
}
fn put_str(v: &mut Vec<u8>, s: &[u8]) {
    put_u32(v, s.len() as u32);
    v.extend_from_slice(s);
}

/// Cursor de leitura com checagem de limites (evita panics em pacote malformado).
struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> Cur<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    fn need(&self, n: usize) -> Result<(), String> {
        if self.p + n > self.d.len() {
            Err("pacote SFTP truncado".into())
        } else {
            Ok(())
        }
    }
    fn u32(&mut self) -> Result<u32, String> {
        self.need(4)?;
        let v = u32::from_be_bytes([self.d[self.p], self.d[self.p + 1], self.d[self.p + 2], self.d[self.p + 3]]);
        self.p += 4;
        Ok(v)
    }
    fn u64(&mut self) -> Result<u64, String> {
        self.need(8)?;
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.d[self.p..self.p + 8]);
        self.p += 8;
        Ok(u64::from_be_bytes(b))
    }
    fn str_bytes(&mut self) -> Result<Vec<u8>, String> {
        let n = self.u32()? as usize;
        self.need(n)?;
        let s = self.d[self.p..self.p + n].to_vec();
        self.p += n;
        Ok(s)
    }
    fn skip(&mut self, n: usize) -> Result<(), String> {
        self.need(n)?;
        self.p += n;
        Ok(())
    }
    /// Lê o bloco ATTRS e devolve (tamanho, permissões).
    fn attrs(&mut self) -> Result<(u64, u32), String> {
        let flags = self.u32()?;
        let mut size = 0u64;
        let mut perms = 0u32;
        if flags & 0x1 != 0 {
            size = self.u64()?;
        }
        if flags & 0x2 != 0 {
            self.skip(8)?; // uid, gid
        }
        if flags & 0x4 != 0 {
            perms = self.u32()?;
        }
        if flags & 0x8 != 0 {
            self.skip(8)?; // atime, mtime
        }
        if flags & 0x8000_0000 != 0 {
            let c = self.u32()?;
            for _ in 0..c {
                let _ = self.str_bytes()?;
                let _ = self.str_bytes()?;
            }
        }
        Ok((size, perms))
    }
}
