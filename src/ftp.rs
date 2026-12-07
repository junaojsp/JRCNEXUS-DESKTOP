// Cliente FTP do JRCNEXUS Desktop (para MikroTik/RouterOS, que tem FTP e não SFTP).
// Protocolo de texto sobre TCP (std::net), modo passivo (PASV), transferência binária.
// Reaproveita os tipos de mensagem do módulo sftp (FtpCmd/FtpMsg/FtpEntry) para usar
// a mesma tela de Arquivos.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::sftp::{FtpCmd, FtpEntry, FtpMsg};

type BErr = Box<dyn std::error::Error>;

pub struct FtpSession {
    tx_cmd: Sender<FtpCmd>,
    rx: Receiver<FtpMsg>,
}

impl FtpSession {
    pub fn connect(host: String, port: u16, user: String, password: String) -> Self {
        let (tx_cmd, rx_cmd) = channel::<FtpCmd>();
        let (tx_out, rx) = channel::<FtpMsg>();

        thread::spawn(move || {
            if let Err(e) = run(&host, port, &user, &password, &tx_out, rx_cmd) {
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

struct Ftp {
    host: String,
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Ftp {
    fn send_cmd(&mut self, cmd: &str) -> Result<(), BErr> {
        self.writer.write_all(cmd.as_bytes())?;
        self.writer.write_all(b"\r\n")?;
        self.writer.flush()?;
        Ok(())
    }

    /// Lê uma resposta de controle (trata multi-linha: espera a linha "ddd <texto>").
    fn reply(&mut self) -> Result<(u16, String), BErr> {
        loop {
            let mut line = String::new();
            let n = self.reader.read_line(&mut line)?;
            if n == 0 {
                return Err("conexão FTP encerrada".into());
            }
            let t = line.trim_end().to_string();
            if t.len() >= 4 {
                let code_ok = t[..3].bytes().all(|b| b.is_ascii_digit());
                if code_ok && t.as_bytes()[3] == b' ' {
                    let code = t[..3].parse::<u16>().unwrap_or(0);
                    return Ok((code, t));
                }
            }
        }
    }

    /// Abre a conexão de dados em modo passivo (PASV) e devolve o socket.
    fn pasv(&mut self) -> Result<TcpStream, BErr> {
        self.send_cmd("PASV")?;
        let (code, text) = self.reply()?;
        if code != 227 {
            return Err(format!("PASV falhou: {text}").into());
        }
        // Extrai os 6 números entre parênteses: (h1,h2,h3,h4,p1,p2)
        let start = text.find('(').ok_or("PASV sem '('")?;
        let end = text.find(')').ok_or("PASV sem ')'")?;
        let nums: Vec<u16> = text[start + 1..end]
            .split(',')
            .filter_map(|s| s.trim().parse::<u16>().ok())
            .collect();
        if nums.len() != 6 {
            return Err("PASV com formato inesperado".into());
        }
        let data_port = nums[4] * 256 + nums[5];
        // Conecta no MESMO host do controle (evita IP interno/NAT errado do PASV).
        let data = TcpStream::connect((self.host.as_str(), data_port))?;
        data.set_read_timeout(Some(Duration::from_secs(30)))?;
        Ok(data)
    }

    fn pwd(&mut self) -> Result<String, BErr> {
        self.send_cmd("PWD")?;
        let (_code, text) = self.reply()?;
        if let (Some(a), Some(b)) = (text.find('"'), text.rfind('"')) {
            if b > a {
                return Ok(text[a + 1..b].to_string());
            }
        }
        Ok("/".to_string())
    }

    fn cwd(&mut self, path: &str) -> Result<(), BErr> {
        self.send_cmd(&format!("CWD {path}"))?;
        let (code, text) = self.reply()?;
        if code != 250 {
            return Err(format!("CWD falhou: {text}").into());
        }
        Ok(())
    }

    fn list(&mut self, path: &str) -> Result<(String, Vec<FtpEntry>), BErr> {
        if !path.is_empty() {
            self.cwd(path)?;
        }
        let real = self.pwd()?;
        let mut data = self.pasv()?;
        self.send_cmd("LIST")?;
        let (code, text) = self.reply()?; // 150
        if code >= 400 {
            return Err(format!("LIST falhou: {text}").into());
        }
        let mut listing = Vec::new();
        data.read_to_end(&mut listing)?;
        drop(data);
        let _ = self.reply()?; // 226

        let text = String::from_utf8_lossy(&listing);
        let mut entries: Vec<FtpEntry> = Vec::new();
        for line in text.lines() {
            if let Some(e) = parse_list_line(line) {
                entries.push(e);
            }
        }
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok((real, entries))
    }

    fn download(&mut self, remote: &str, local: &str) -> Result<(), BErr> {
        let mut data = self.pasv()?;
        self.send_cmd(&format!("RETR {remote}"))?;
        let (code, text) = self.reply()?; // 150
        if code >= 400 {
            return Err(format!("RETR falhou: {text}").into());
        }
        let mut file = std::fs::File::create(local)?;
        std::io::copy(&mut data, &mut file)?;
        drop(data);
        let _ = self.reply()?; // 226
        Ok(())
    }

    fn upload(&mut self, local: &str, remote: &str) -> Result<u64, BErr> {
        let bytes = std::fs::read(local)?;
        let total = bytes.len() as u64;
        let mut data = self.pasv()?;
        self.send_cmd(&format!("STOR {remote}"))?;
        let (code, text) = self.reply()?; // 150
        if code >= 400 {
            return Err(format!("STOR falhou: {text}").into());
        }
        data.write_all(&bytes)?;
        let _ = data.shutdown(std::net::Shutdown::Write);
        drop(data);
        let _ = self.reply()?; // 226
        Ok(total)
    }
}

fn run(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    tx: &Sender<FtpMsg>,
    rx_cmd: Receiver<FtpCmd>,
) -> Result<(), BErr> {
    let _ = tx.send(FtpMsg::Status(format!("Conectando (FTP) a {host}:{port}...")));
    let ctrl = TcpStream::connect((host, port))?;
    ctrl.set_read_timeout(Some(Duration::from_secs(30)))?;
    let reader = BufReader::new(ctrl.try_clone()?);
    let writer = ctrl;
    let mut ftp = Ftp { host: host.to_string(), reader, writer };

    let _ = ftp.reply()?; // 220 greeting
    ftp.send_cmd(&format!("USER {user}"))?;
    let _ = ftp.reply()?; // 331 (ou 230)
    ftp.send_cmd(&format!("PASS {password}"))?;
    let (code, text) = ftp.reply()?;
    if code != 230 {
        let _ = tx.send(FtpMsg::Error(format!("Login FTP falhou: {text}")));
        return Ok(());
    }
    ftp.send_cmd("TYPE I")?; // binário
    let _ = ftp.reply()?;

    let home = ftp.pwd().unwrap_or_else(|_| "/".to_string());
    let _ = tx.send(FtpMsg::Connected(home.clone()));
    match ftp.list("") {
        Ok((real, entries)) => {
            let _ = tx.send(FtpMsg::Listing { path: real, entries });
        }
        Err(e) => {
            let _ = tx.send(FtpMsg::Error(format!("Listar: {e}")));
        }
    }

    while let Ok(cmd) = rx_cmd.recv() {
        match cmd {
            FtpCmd::List(path) => match ftp.list(&path) {
                Ok((real, entries)) => {
                    let _ = tx.send(FtpMsg::Listing { path: real, entries });
                }
                Err(e) => {
                    let _ = tx.send(FtpMsg::Error(format!("Listar {path}: {e}")));
                }
            },
            FtpCmd::Download { remote, local } => {
                let _ = tx.send(FtpMsg::Status(format!("Baixando {remote}...")));
                match ftp.download(&remote, &local) {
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
                match ftp.upload(&local, &remote) {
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

    let _ = ftp.send_cmd("QUIT");
    Ok(())
}

/// Interpreta uma linha de LIST no estilo Unix (ls -l). Tolera 8 ou 9 campos
/// (RouterOS varia a data). Devolve None para "." e "..".
fn parse_list_line(line: &str) -> Option<FtpEntry> {
    let line = line.trim_end();
    if line.is_empty() || line.starts_with("total ") {
        return None;
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    let first = line.chars().next()?;
    let looks_perm = (first == 'd' || first == '-' || first == 'l') && parts[0].len() >= 10;
    if looks_perm && parts.len() >= 6 {
        let is_dir = first == 'd';
        // Nos formatos ls -l (8 ou 9 campos) o tamanho é o 5º campo e o nome é o último.
        let size = parts[4].parse::<u64>().unwrap_or(0);
        let name = (*parts.last().unwrap()).to_string();
        if name == "." || name == ".." || name.is_empty() {
            return None;
        }
        Some(FtpEntry { name, is_dir, size })
    } else {
        // Formato não reconhecido: usa a linha como nome (melhor do que sumir).
        Some(FtpEntry { name: line.to_string(), is_dir: false, size: 0 })
    }
}
