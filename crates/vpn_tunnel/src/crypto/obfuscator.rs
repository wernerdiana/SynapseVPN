use bytes::{BufMut, Bytes, BytesMut};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use rand::RngCore;
use std::io;

const NONCE_LEN: usize = 12;

/// Боевой AEAD-шифратор на базе ChaCha20-Poly1305 (шифрование + контроль целостности Poly1305)
#[derive(Clone)]
pub struct Obfuscator {
    cipher: ChaCha20Poly1305,
}

impl Obfuscator {
    pub fn new(key: &[u8; 32]) -> Self {
        Self {
            cipher: ChaCha20Poly1305::new(key.into()),
        }
    }

    /// Удобный конструктор из парольной фразы или hex-строки (дополняет/обрезает до 32 байт)
    pub fn from_passphrase(pass: &str) -> Self {
        let mut key = [0u8; 32];
        let bytes = pass.as_bytes();
        let len = bytes.len().min(32);
        key[..len].copy_from_slice(&bytes[..len]);
        Self::new(&key)
    }

    /// Шифрует кадр: возвращает [12 байт случайного nonce][ciphertext + 16 байт MAC-тег]
    pub fn seal(&self, plaintext: &[u8]) -> io::Result<Bytes> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "ChaCha20 encryption failed"))?;

        let mut frame = BytesMut::with_capacity(NONCE_LEN + ciphertext.len());
        frame.put_slice(&nonce_bytes);
        frame.put_slice(&ciphertext);
        Ok(frame.freeze())
    }

    /// Проверяет Poly1305-тег и расшифровывает кадр
    pub fn open(&self, frame: &[u8]) -> io::Result<Vec<u8>> {
        if frame.len() < NONCE_LEN + 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Encrypted frame too short",
            ));
        }

        let (nonce_bytes, ciphertext) = frame.split_at(NONCE_LEN);
        let nonce = Nonce::from_slice(nonce_bytes);

        self.cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Auth tag mismatch / bad key"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chacha20_roundtrip() {
        let obs = Obfuscator::from_passphrase("synapse-secret-key-2026");
        let original = b"Secret tunnel payload";

        let sealed = obs.seal(original).unwrap();
        assert_ne!(original, &sealed[..]);

        let opened = obs.open(&sealed).unwrap();
        assert_eq!(original, &opened[..]);
    }
}
