// Transporte Telnet do JRCNEXUS Desktop, com login automático (usuário + senha).
// Telnet é texto puro sobre TCP; aqui tratamos a negociação IAC e enviamos as
// credenciais ao detectar os prompts de login/senha. Reaproveita TermMsg do ssh.rs.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::ssh::TermMsg;

pub struct TelnetSession {
    rx: Receiver<TermMsg>,
    tx_in: Sender<Vec<u8>>,
    closed: bool,
}

impl TelnetSession {
    pub fn connect(host: String, port: u16, user: String, password: String) -> Self {
        let (tx_out, rx) = channel::<TermMsg>();
        let (tx_in, rx_in) = channel::<Vec<u8>>();

        thread::spawn(move || match run(&host, port, &user, &password, &tx_out, &rx_in) {
            Ok(()) => {
                let _ = tx_out.send(TermMsg::Closed("Sessão encerrada.".into()));
            }
            Err(e) => {
                let _ = tx_out.send(TermMsg::Closed(format!("Erro: {e}")));
            }
        });

        Self { rx, tx_in, closed: false }
    }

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

    pub fn resize(&self, _cols: u16, _rows: u16) {
        // Telnet: sem NAWS por ora (OLT/switch usa CLI em linha).
    }
}

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const OPT_ECHO: u8 = 1;
const OPT_SGA: u8 = 3;

fn run(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    tx: &Sender<TermMsg>,
    rx_in: &Receiver<Vec<u8>>,
) -> std::io::Result<()> {
    let _ = tx.send(TermMsg::Info(format!("Conectando a {host}:{port}...")));
    let stream = TcpStream::connect((host, port))?;
    stream.set_read_timeout(Some(Duration::from_millis(80)))?;
    let mut reader = stream.try_clone()?;
    let mut writer = stream;
    let _ = tx.send(TermMsg::Info("Conectado.".into()));

    let mut buf = [0u8; 2048];
    let mut recent = String::new();
    let mut sent_user = false;
    let mut sent_pass = false;

    // Estado do parser IAC entre leituras.
    let mut st: u8 = 0; // 0 normal, 1 após IAC, 2 após DO/DONT/WILL/WONT, 3 em SB, 4 em SB após IAC
    let mut cmd: u8 = 0;

    loop {
        // Envia o que o usuário digitou.
        while let Ok(data) = rx_in.try_recv() {
            if writer.write_all(&data).is_err() {
                return Ok(());
            }
        }

        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let mut out: Vec<u8> = Vec::with_capacity(n);
                for &b in &buf[..n] {
                    match st {
                        0 => {
                            if b == IAC {
                                st = 1;
                            } else {
                                out.push(b);
                            }
                        }
                        1 => match b {
                            IAC => {
                                out.push(IAC);
                                st = 0;
                            }
                            DO | DONT | WILL | WONT => {
                                cmd = b;
                                st = 2;
                            }
                            SB => st = 3,
                            _ => st = 0,
                        },
                        2 => {
                            let resp: Option<[u8; 3]> = match cmd {
                                DO => {
                                    if b == OPT_SGA {
                                        Some([IAC, WILL, b])
                                    } else {
                                        Some([IAC, WONT, b])
                                    }
                                }
                                WILL => {
                                    if b == OPT_ECHO || b == OPT_SGA {
                                        Some([IAC, DO, b])
                                    } else {
                                        Some([IAC, DONT, b])
                                    }
                                }
                                _ => None,
                            };
                            if let Some(r) = resp {
                                let _ = writer.write_all(&r);
                            }
                            st = 0;
                        }
                        3 => {
                            if b == IAC {
                                st = 4;
                            }
                        }
                        _ => {
                            // st == 4
                            if b == SE {
                                st = 0;
                            } else {
                                st = 3;
                            }
                        }
                    }
                }

                if !out.is_empty() {
                    recent.push_str(&String::from_utf8_lossy(&out));
                    if recent.len() > 256 {
                        let cut = recent.len() - 256;
                        recent.drain(..cut);
                    }
                    let low = recent.to_lowercase();
                    if !sent_user
                        && !user.is_empty()
                        && (low.contains("ogin:") || low.contains("sername:") || low.contains("user:"))
                    {
                        let mut d = user.as_bytes().to_vec();
                        d.push(b'\r');
                        d.push(b'\n');
                        let _ = writer.write_all(&d);
                        sent_user = true;
                        recent.clear();
                    } else if sent_user
                        && !sent_pass
                        && !password.is_empty()
                        && (low.contains("assword:") || low.contains("senha"))
                    {
                        let mut d = password.as_bytes().to_vec();
                        d.push(b'\r');
                        d.push(b'\n');
                        let _ = writer.write_all(&d);
                        sent_pass = true;
                        recent.clear();
                    }
                    let _ = tx.send(TermMsg::Data(out));
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }

    Ok(())
}
