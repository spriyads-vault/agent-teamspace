//! Keeps access keys encrypted in the database.

use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};
use teamspace_core::WorkspaceId;

const NONCE: usize = 24;

#[derive(Clone)]
pub struct Vault(XChaCha20Poly1305);

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("TEAMSPACE_SECRET_KEY must be 32 random bytes in base64. Make one with: openssl rand -base64 32")]
    Key,
    #[error("This saved key cannot be read. Was TEAMSPACE_SECRET_KEY changed?")]
    Broken,
}

impl Vault {
    /// # Errors
    /// [`VaultError::Key`] unless the key is 32 bytes in base64.
    pub fn new(key: &str) -> Result<Self, VaultError> {
        let bytes = STANDARD.decode(key.trim()).map_err(|_| VaultError::Key)?;
        XChaCha20Poly1305::new_from_slice(&bytes).map(Self).map_err(|_| VaultError::Key)
    }

    /// The company and kind are sealed in too, so a key copied to another
    /// company's row cannot be opened there.
    fn label(ws: WorkspaceId, kind: &str) -> Vec<u8> {
        [ws.0.as_bytes(), kind.as_bytes()].concat()
    }

    /// # Errors
    /// If encryption fails, which only happens for enormous input.
    pub fn seal(&self, ws: WorkspaceId, kind: &str, secret: &str) -> Result<Vec<u8>, VaultError> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let sealed = self
            .0
            .encrypt(&nonce, Payload { msg: secret.as_bytes(), aad: &Self::label(ws, kind) })
            .map_err(|_| VaultError::Broken)?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// # Errors
    /// [`VaultError::Broken`] if the key or the row does not match.
    pub fn open(&self, ws: WorkspaceId, kind: &str, sealed: &[u8]) -> Result<String, VaultError> {
        let (nonce, body) = sealed.split_at_checked(NONCE).ok_or(VaultError::Broken)?;
        let plain = self
            .0
            .decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad: &Self::label(ws, kind) })
            .map_err(|_| VaultError::Broken)?;
        String::from_utf8(plain).map_err(|_| VaultError::Broken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_company_and_kind_can_open_it() {
        let v = Vault::new(&STANDARD.encode([7u8; 32])).unwrap();
        let a: WorkspaceId = serde_json::from_str("\"00000000-0000-0000-0000-000000000001\"").unwrap();
        let b: WorkspaceId = serde_json::from_str("\"00000000-0000-0000-0000-000000000002\"").unwrap();
        let mut s = v.seal(a, "github", "secret").unwrap();
        assert!(!s.windows(6).any(|w| w == b"secret"));
        assert_ne!(s, v.seal(a, "github", "secret").unwrap());
        assert_eq!(v.open(a, "github", &s).unwrap(), "secret");
        assert!(v.open(b, "github", &s).is_err());
        assert!(v.open(a, "gitlab", &s).is_err());
        s[30] ^= 1;
        assert!(v.open(a, "github", &s).is_err());
        assert!(v.open(a, "github", b"short").is_err());
        assert!(Vault::new("too short").is_err());
    }
}
