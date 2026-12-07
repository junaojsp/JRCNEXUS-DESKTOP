// Modelo de dados do JRCNEXUS Desktop.
// Campos espelham o formulário de conexão do ManagerPro (nome, grupo, fabricante/modelo,
// destino, usuário, autenticação, senha, chave SSH, favorito).
// v1: dados em memória. Persistência local (criptografada) entra na próxima camada.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    Ssh,
    Telnet,
    Serial,
}

impl Protocol {
    pub fn label(&self) -> &'static str {
        match self {
            Protocol::Ssh => "SSH",
            Protocol::Telnet => "TELNET",
            Protocol::Serial => "SERIAL",
        }
    }
}

/// Comando salvo para enviar à sessão com um clique.
#[derive(Clone, Serialize, Deserialize)]
pub struct Snippet {
    pub name: String,
    pub cmd: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    SenhaOuChave,
    Senha,
    Chave,
}

impl AuthMethod {
    pub fn label(&self) -> &'static str {
        match self {
            AuthMethod::SenhaOuChave => "Senha ou chave avulsa",
            AuthMethod::Senha => "Somente senha",
            AuthMethod::Chave => "Somente chave",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Connection {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: Protocol,
    pub user: String,
    pub password: String,
    pub auth: AuthMethod,
    pub ssh_key: String,
    pub via_putty: bool, // "Acessar através de": PuTTY vs direto
    pub group: String,
    pub fabricante: String,
    pub modelo: String,
    pub favorite: bool,
    pub record: bool, // gravar sessões em arquivo
}

impl Connection {
    pub fn new(name: &str, host: &str, port: u16, protocol: Protocol, via_putty: bool) -> Self {
        Self {
            name: name.to_string(),
            host: host.to_string(),
            port,
            protocol,
            user: String::new(),
            password: String::new(),
            auth: AuthMethod::SenhaOuChave,
            ssh_key: String::new(),
            via_putty,
            group: if via_putty { "PuTTY".to_string() } else { String::new() },
            fabricante: String::new(),
            modelo: String::new(),
            favorite: false,
            record: false,
        }
    }

    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Equipamentos de exemplo (infraestrutura da JR CONECT).
pub fn seed() -> Vec<Connection> {
    use Protocol::*;
    vec![
        Connection::new("DNS2", "138.204.112.12", 22, Ssh, true),
        Connection::new("FIBERHOME", "172.30.50.2", 23, Telnet, true),
        Connection::new("FLOWBIX", "138.204.112.23", 22, Ssh, true),
        Connection::new("IXCSOFT", "138.204.112.14", 22, Ssh, true),
        Connection::new("JRC-DNS1", "138.204.112.11", 22, Ssh, true),
        Connection::new("JRC-DNS2", "138.204.112.12", 22, Ssh, true),
        Connection::new("JRC-SHIELD", "138.204.112.22", 22, Ssh, true),
        Connection::new("JRCNEXUS", "138.204.112.25", 22, Ssh, true),
        Connection::new("NE8000", "138.204.112.5", 22, Ssh, true),
        Connection::new("OPA SUITE", "138.204.112.20", 22, Ssh, true),
        Connection::new("PABX", "pabx.jrconect.com", 22, Ssh, true),
        Connection::new("PROXMOX SERVER B", "200.11.123.64", 22, Ssh, true),
        Connection::new("RD-SERVER", "138.204.112.19", 22, Ssh, true),
        Connection::new("SPEEDTEST", "138.204.112.21", 22, Ssh, true),
        Connection::new("SVPROXMOX01", "172.31.50.10", 22, Ssh, true),
        Connection::new("SVPROXMOX02", "172.31.50.20", 22, Ssh, true),
        Connection::new("SW-2730", "10.250.0.2", 22, Ssh, false),
        Connection::new("WIKI", "138.204.112.26", 22, Ssh, false),
        Connection::new("WIKISERVER", "138.204.112.26", 22, Ssh, true),
        Connection::new("ZABBIX", "flowbix.jrconect.com", 22, Ssh, true),
    ]
}
