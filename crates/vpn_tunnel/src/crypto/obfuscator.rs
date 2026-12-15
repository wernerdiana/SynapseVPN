use bytes::{Bytes, BytesMut, BufMut};

/// Простой обфускатор трафика на основе XOR-маскирования (для базовой защиты от DPI)
#[derive(Debug, Clone)]
pub struct Obfuscator {
    key: u8,
}

impl Obfuscator {
    pub fn new(key: u8) -> Self {
        Self { key }
    }

    /// Маскирует исходящие данные
    pub fn obfuscate(&self, data: &[u8]) -> Bytes {
        let mut masked = BytesMut::with_capacity(data.len());
        for &byte in data {
            masked.put_u8(byte ^ self.key);
        }
        masked.freeze()
    }

    /// Снимает маску с входящих данных (XOR симметричен)
    pub fn deobfuscate(&self, data: &[u8]) -> Bytes {
        self.obfuscate(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_obfuscation_roundtrip() {
        let obs = Obfuscator::new(0x5A);
        let original = b"Hello SynapseVPN!";
        
        let obfuscated = obs.obfuscate(original);
        assert_ne!(original, &obfuscated[..]);

        let recovered = obs.deobfuscate(&obfuscated);
        assert_eq!(original, &recovered[..]);
    }
}