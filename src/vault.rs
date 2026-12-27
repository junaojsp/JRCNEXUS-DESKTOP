// Cofre do JRCNEXUS Desktop via DPAPI do Windows.
// As conexões (com usuário/senha) são salvas em disco cifradas pela conta do Windows
// (CryptProtectData/CryptUnprotectData). Sem senha-mestra: abre sozinho na mesma conta.
// Usa FFI direto para crypt32/kernel32 (não depende de crates extras).

use serde::{Deserialize, Serialize};

use crate::model::{Connection, Snippet};

/// Versão do formato do cofre. Usada para migrações automáticas.
const SCHEMA_CURRENT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    schema: u32,
    connections: Vec<Connection>,
}

/// Caminho do cofre: %APPDATA%\JRCNEXUS\vault.bin (fallback: pasta atual).
pub fn vault_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    let dir = std::path::Path::new(&base).join("JRCNEXUS");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("vault.bin")
}

pub fn exists() -> bool {
    vault_path().exists()
}

/// Cifra (DPAPI) e grava as conexões.
pub fn save(conns: &[Connection]) -> Result<(), String> {
    let store = Store {
        schema: SCHEMA_CURRENT,
        connections: conns.to_vec(),
    };
    let plaintext = serde_json::to_vec(&store).map_err(|e| e.to_string())?;
    let ciphertext = protect(&plaintext)?;
    std::fs::write(vault_path(), ciphertext).map_err(|e| e.to_string())
}

/// Lê e decifra (DPAPI) as conexões.
pub fn load() -> Result<Vec<Connection>, String> {
    let ciphertext = std::fs::read(vault_path()).map_err(|e| e.to_string())?;
    let plaintext = unprotect(&ciphertext)?;
    let store: Store = serde_json::from_slice(&plaintext).map_err(|e| e.to_string())?;
    let mut connections = store.connections;
    if store.schema < SCHEMA_CURRENT {
        // Migração v1: conexões antigas nasciam marcadas como "PuTTY". Agora o padrão
        // é o terminal embutido do app, então viramos todas para "Direto" uma única
        // vez e regravamos (preservando usuário/senha). Quem precisar de PuTTY
        // (switches Huawei, roteadores) remarca na edição — e a escolha passa a valer.
        for c in connections.iter_mut() {
            c.via_putty = false;
        }
        let _ = save(&connections);
    }
    Ok(connections)
}

// ---- Exportar / importar configurações (JSON legível) ----
// Arquivo em texto claro para backup e para levar as conexões de uma máquina
// para outra (o cofre .bin é cifrado por conta do Windows e não migra sozinho).

/// Grava as conexões num arquivo JSON escolhido pelo usuário (inclui usuário/senha/chave).
pub fn export_to(path: &std::path::Path, conns: &[Connection]) -> Result<(), String> {
    let store = Store {
        schema: SCHEMA_CURRENT,
        connections: conns.to_vec(),
    };
    let json = serde_json::to_vec_pretty(&store).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Lê conexões de um arquivo JSON exportado (aceita o formato com cabeçalho ou uma lista pura).
pub fn import_from(path: &std::path::Path) -> Result<Vec<Connection>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if let Ok(store) = serde_json::from_slice::<Store>(&bytes) {
        return Ok(store.connections);
    }
    let list: Vec<Connection> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(list)
}

// ---- Snippets (comandos salvos) — JSON simples, não são segredo ----

fn snippets_path() -> std::path::PathBuf {
    vault_path().with_file_name("snippets.json")
}

pub fn load_snippets() -> Vec<Snippet> {
    match std::fs::read(snippets_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn save_snippets(snips: &[Snippet]) {
    if let Ok(json) = serde_json::to_vec_pretty(snips) {
        let _ = std::fs::write(snippets_path(), json);
    }
}

// ---- DPAPI via FFI direto (Windows) ----

#[cfg(windows)]
#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[cfg(windows)]
#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        p_data_in: *const DataBlob,
        sz_data_descr: *const u16,
        p_optional_entropy: *const DataBlob,
        pv_reserved: *const core::ffi::c_void,
        p_prompt_struct: *const core::ffi::c_void,
        dw_flags: u32,
        p_data_out: *mut DataBlob,
    ) -> i32;

    fn CryptUnprotectData(
        p_data_in: *const DataBlob,
        pp_sz_data_descr: *mut *mut u16,
        p_optional_entropy: *const DataBlob,
        pv_reserved: *const core::ffi::c_void,
        p_prompt_struct: *const core::ffi::c_void,
        dw_flags: u32,
        p_data_out: *mut DataBlob,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(h_mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
}

#[cfg(windows)]
fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let in_blob = DataBlob {
            cb_data: data.len() as u32,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut out_blob,
        );
        if ok == 0 {
            return Err("CryptProtectData falhou".to_string());
        }
        let out = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize).to_vec();
        LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        Ok(out)
    }
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let in_blob = DataBlob {
            cb_data: data.len() as u32,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut out_blob,
        );
        if ok == 0 {
            return Err("CryptUnprotectData falhou".to_string());
        }
        let out = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize).to_vec();
        LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        Ok(out)
    }
}

// Fora do Windows (ex.: só para compilar): sem cifra.
#[cfg(not(windows))]
fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}

#[cfg(not(windows))]
fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}
