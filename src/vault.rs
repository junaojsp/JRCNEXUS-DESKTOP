// Cofre do JRCNEXUS Desktop via DPAPI do Windows.
// As conexões (com usuário/senha) são salvas em disco cifradas pela conta do Windows
// (CryptProtectData/CryptUnprotectData). Sem senha-mestra: abre sozinho na mesma conta.

use serde::{Deserialize, Serialize};

use crate::model::Connection;

#[derive(Serialize, Deserialize)]
struct Store {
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
    Ok(store.connections)
}

#[cfg(windows)]
fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
    use windows_sys::Win32::System::Memory::LocalFree;
    unsafe {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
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
        let out = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        Ok(out)
    }
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
    use windows_sys::Win32::System::Memory::LocalFree;
    unsafe {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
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
        let out = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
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
