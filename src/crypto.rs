use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use rand::RngCore;

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

#[derive(Clone)]
pub struct AesKey {
    key: [u8; 16],
}

impl AesKey {
    pub fn from_str(value: &str) -> Result<Self, String> {
        let bytes = value.as_bytes();
        if bytes.len() != 16 {
            return Err(format!(
                "AES key must be exactly 16 bytes (got {})",
                bytes.len()
            ));
        }
        let mut key = [0u8; 16];
        key.copy_from_slice(bytes);
        Ok(Self { key })
    }

    pub fn encrypt(&self, payload: &str) -> Vec<u8> {
        let mut iv = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut iv);
        let cipher = Aes128CbcEnc::new(self.key.as_ref().into(), iv.as_ref().into());
        let encrypted = cipher.encrypt_padded_vec_mut::<Pkcs7>(payload.as_bytes());
        let mut out = Vec::with_capacity(16 + encrypted.len());
        out.extend_from_slice(&iv);
        out.extend_from_slice(&encrypted);
        out
    }

    pub fn encrypt_base64(&self, payload: &str) -> String {
        BASE64.encode(self.encrypt(payload))
    }

    pub fn decrypt(&self, payload: &[u8]) -> String {
        if payload.len() < 16 {
            return String::from_utf8_lossy(payload).to_string();
        }
        let (iv, data) = payload.split_at(16);
        let cipher = Aes128CbcDec::new(self.key.as_ref().into(), iv.into());
        match cipher.decrypt_padded_vec_mut::<Pkcs7>(data) {
            Ok(plain) => match String::from_utf8(plain) {
                Ok(text) => text,
                Err(error) => String::from_utf8_lossy(error.as_bytes()).to_string(),
            },
            Err(_) => String::from_utf8_lossy(payload).to_string(),
        }
    }

    pub fn decrypt_base64(&self, payload: &str) -> String {
        match BASE64.decode(payload) {
            Ok(bytes) => self.decrypt(&bytes),
            Err(_) => payload.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AesKey;

    #[test]
    fn roundtrip_matches_node_envelope() {
        let key = AesKey::from_str("paradigmapikey00").unwrap();
        let payload = r#"{"status":"OK","data":{"chart_id":"s/chase/invaded"}}"#;
        let encrypted = key.encrypt(payload);
        assert!(encrypted.len() > 16);
        assert_eq!(encrypted.len() % 16, 0);
        assert_eq!(key.decrypt(&encrypted), payload);
        let encoded = key.encrypt_base64(payload);
        assert_eq!(key.decrypt_base64(&encoded), payload);
    }

    #[test]
    fn decrypt_falls_back_to_plain_text() {
        let key = AesKey::from_str("paradigmbattle00").unwrap();
        assert_eq!(key.decrypt(b"short"), "short");
        assert_eq!(key.decrypt(b"not encrypted at all!"), "not encrypted at all!");
    }

    #[test]
    fn rejects_wrong_key_length() {
        assert!(AesKey::from_str("too-short").is_err());
    }
}