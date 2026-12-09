use crate::error::{LuminaError, Result};
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::RngCore;
use scrypt::{scrypt, Params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

pub const VAULT_MAGIC: &[u8; 4] = b"LMV1";
const DEK_AAD: &[u8] = b"lumina-vault-dek-v1";
const DEFAULT_SCRYPT_N: u32 = 1 << 14;
const DEFAULT_SCRYPT_R: u32 = 8;
const DEFAULT_SCRYPT_P: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeyFile {
    kdf: String,
    n: u32,
    r: u32,
    p: u32,
    cipher: String,
    salt_b64: String,
    nonce_b64: String,
    wrapped_dek_b64: String,
}

/// 100% binary-compatible with Python LockedVaultEngine (LMV1 + Scrypt + AES-256-GCM).
pub struct LockedVaultEngine {
    vault_dir: PathBuf,
    keyfile_path: PathBuf,
    dek: Option<Zeroizing<[u8; 32]>>,
    last_activity: Option<Instant>,
}

impl LockedVaultEngine {
    pub fn new(vault_dir: impl AsRef<Path>) -> Result<Self> {
        let vault_dir = vault_dir.as_ref().to_path_buf();
        fs::create_dir_all(&vault_dir)?;
        let keyfile_path = vault_dir.join("keyfile.json");
        Ok(Self {
            vault_dir,
            keyfile_path,
            dek: None,
            last_activity: None,
        })
    }

    pub fn vault_dir(&self) -> &Path {
        &self.vault_dir
    }

    pub fn is_initialized(&self) -> bool {
        self.keyfile_path.exists()
    }

    pub fn is_unlocked(&self) -> bool {
        self.dek.is_some()
    }

    pub fn touch_activity(&mut self) {
        if self.dek.is_some() {
            self.last_activity = Some(Instant::now());
        }
    }

    pub fn check_auto_lock(&mut self, timeout_minutes: u32) -> bool {
        if timeout_minutes == 0 || !self.is_unlocked() {
            return false;
        }
        if let Some(last) = self.last_activity {
            if last.elapsed() >= Duration::from_secs(u64::from(timeout_minutes) * 60) {
                self.lock();
                return true;
            }
        }
        false
    }

    pub fn lock(&mut self) {
        // Zeroizing<[u8; 32]> wipes the DEK from RAM on drop
        self.dek = None;
        self.last_activity = None;
    }

    fn derive_kek(password: &str, salt: &[u8], n: u32, r: u32, p: u32) -> Result<Zeroizing<[u8; 32]>> {
        if n == 0 || !n.is_power_of_two() {
            return Err(LuminaError::InvalidInput("Invalid scrypt N parameter".into()));
        }
        let log_n = n.trailing_zeros() as u8;
        let params = Params::new(log_n, r, p, 32)
            .map_err(|e| LuminaError::InvalidInput(format!("Scrypt params error: {e}")))?;
        let mut kek = Zeroizing::new([0u8; 32]);
        scrypt(password.as_bytes(), salt, &params, kek.as_mut())
            .map_err(|e| LuminaError::Platform(format!("Scrypt KDF error: {e}")))?;
        Ok(kek)
    }

    fn write_keyfile(&self, password: &str, dek: &[u8; 32]) -> Result<()> {
        let mut salt = [0u8; 16];
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut salt);
        rand::thread_rng().fill_bytes(&mut nonce);

        let kek = Self::derive_kek(password, &salt, DEFAULT_SCRYPT_N, DEFAULT_SCRYPT_R, DEFAULT_SCRYPT_P)?;
        let cipher = Aes256Gcm::new_from_slice(kek.as_ref())
            .map_err(|_| LuminaError::Platform("Invalid KEK length".into()))?;
        let wrapped = cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: dek.as_slice(), aad: DEK_AAD })
            .map_err(|_| LuminaError::Platform("Failed to wrap DEK".into()))?;

        let kf = KeyFile {
            kdf: "scrypt".into(),
            n: DEFAULT_SCRYPT_N,
            r: DEFAULT_SCRYPT_R,
            p: DEFAULT_SCRYPT_P,
            cipher: "AES-256-GCM".into(),
            salt_b64: B64.encode(salt),
            nonce_b64: B64.encode(nonce),
            wrapped_dek_b64: B64.encode(wrapped),
        };
        let tmp = self.keyfile_path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&kf)?)?;
        fs::rename(&tmp, &self.keyfile_path)?;
        Ok(())
    }

    pub fn setup_password(&mut self, password: &str) -> Result<()> {
        if password.len() < 4 {
            return Err(LuminaError::InvalidInput("Vault password must be at least 4 characters".into()));
        }
        let mut dek = Zeroizing::new([0u8; 32]);
        rand::thread_rng().fill_bytes(dek.as_mut());
        self.write_keyfile(password, &dek)?;
        self.dek = Some(dek);
        self.touch_activity();
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> Result<bool> {
        if !self.is_initialized() {
            return Ok(false);
        }
        let raw = fs::read_to_string(&self.keyfile_path)?;
        let kf: KeyFile = serde_json::from_str(&raw)?;
        let salt = B64.decode(&kf.salt_b64).map_err(|e| LuminaError::InvalidInput(e.to_string()))?;
        let nonce = B64.decode(&kf.nonce_b64).map_err(|e| LuminaError::InvalidInput(e.to_string()))?;
        let wrapped = B64.decode(&kf.wrapped_dek_b64).map_err(|e| LuminaError::InvalidInput(e.to_string()))?;
        if nonce.len() != 12 {
            return Err(LuminaError::InvalidInput("Invalid keyfile nonce length".into()));
        }

        let kek = Self::derive_kek(password, &salt, kf.n, kf.r, kf.p)?;
        let cipher = Aes256Gcm::new_from_slice(kek.as_ref())
            .map_err(|_| LuminaError::Platform("Invalid KEK".into()))?;
        match cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &wrapped, aad: DEK_AAD }) {
            Ok(plain) if plain.len() == 32 => {
                let mut dek = Zeroizing::new([0u8; 32]);
                dek.copy_from_slice(&plain);
                self.dek = Some(dek);
                self.touch_activity();
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn change_password(&mut self, current_password: &str, new_password: &str) -> Result<()> {
        if new_password.len() < 4 {
            return Err(LuminaError::InvalidInput("New password must be at least 4 characters".into()));
        }
        if !self.unlock(current_password)? {
            return Err(LuminaError::InvalidInput("Current vault password is incorrect".into()));
        }
        let dek = *self.require_key()?;
        self.write_keyfile(new_password, &dek)?;
        self.touch_activity();
        Ok(())
    }

    fn require_key(&self) -> Result<&[u8; 32]> {
        self.dek
            .as_deref()
            .ok_or_else(|| LuminaError::InvalidInput("Locked Folder is locked".into()))
    }

    pub fn encrypt_blob(&mut self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let dek = *self.require_key()?;
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce);
        let cipher = Aes256Gcm::new_from_slice(&dek)
            .map_err(|_| LuminaError::Platform("Invalid DEK".into()))?;
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: plaintext, aad })
            .map_err(|_| LuminaError::Platform("AES-GCM encryption failed".into()))?;
        let mut out = Vec::with_capacity(4 + 12 + ct.len());
        out.extend_from_slice(VAULT_MAGIC);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        self.touch_activity();
        Ok(out)
    }

    pub fn decrypt_blob(&mut self, raw: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let dek = *self.require_key()?;
        if raw.len() < 4 + 12 + 16 || &raw[..4] != VAULT_MAGIC {
            return Err(LuminaError::InvalidInput("Corrupted or invalid LMV1 vault blob".into()));
        }
        let nonce = &raw[4..16];
        let ct = &raw[16..];
        let cipher = Aes256Gcm::new_from_slice(&dek)
            .map_err(|_| LuminaError::Platform("Invalid DEK".into()))?;
        let plain = cipher
            .decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad })
            .map_err(|_| LuminaError::InvalidInput("Vault decryption authentication failed".into()))?;
        self.touch_activity();
        Ok(plain)
    }
    pub fn encrypt_raw(&mut self, plaintext: &[u8], aad: &[u8]) -> Result<([u8; 12], Vec<u8>)> {
        let dek = *self.require_key()?;
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce);
        let cipher = Aes256Gcm::new_from_slice(&dek)
            .map_err(|_| LuminaError::Platform("Invalid DEK".into()))?;
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: plaintext, aad })
            .map_err(|_| LuminaError::Platform("AES-GCM encrypt_raw failed".into()))?;
        self.touch_activity();
        Ok((nonce, ct))
    }

    pub fn decrypt_raw(&mut self, nonce: &[u8], ct: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let dek = *self.require_key()?;
        if nonce.len() != 12 {
            return Err(LuminaError::InvalidInput("Invalid 12-byte nonce".into()));
        }
        let cipher = Aes256Gcm::new_from_slice(&dek)
            .map_err(|_| LuminaError::Platform("Invalid DEK".into()))?;
        let plain = cipher
            .decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad })
            .map_err(|_| LuminaError::InvalidInput("Vault metadata decryption failed".into()))?;
        self.touch_activity();
        Ok(plain)
    }
}