use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct EncryptedStoreEnvelope {
    pub _encrypted: bool,
    pub version: u32,
    pub algorithm: String,
    pub salt: String,
    pub iv: String,
    pub tag: String,
    pub data: String,
}

pub fn derive_key(device_key: &str, salt: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(device_key.as_bytes());
    hasher.update(salt);
    hasher.update(b"baileys-j2me-chat-store-v1");
    let result = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&result);
    key
}

pub fn encrypt_chats_store(json_val: &serde_json::Value, device_key: &str) -> Result<String, String> {
    let plain_str = serde_json::to_string(json_val).map_err(|e| e.to_string())?;

    // Dynamic 16-byte salt
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| e.to_string())?;

    // Dynamic 12-byte IV / Nonce
    let mut iv = [0u8; 12];
    getrandom::fill(&mut iv).map_err(|e| e.to_string())?;

    let key = derive_key(device_key, &salt);
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let nonce = Nonce::from(iv);

    let mut ciphertext_and_tag = cipher
        .encrypt(&nonce, plain_str.as_bytes())
        .map_err(|e| e.to_string())?;

    if ciphertext_and_tag.len() < 16 {
        return Err("Ciphertext too short".to_string());
    }

    let tag_bytes = ciphertext_and_tag.split_off(ciphertext_and_tag.len() - 16);
    use base64::Engine;
    let b64_data = base64::engine::general_purpose::STANDARD.encode(&ciphertext_and_tag);

    let envelope = EncryptedStoreEnvelope {
        _encrypted: true,
        version: 1,
        algorithm: "aes-256-gcm".to_string(),
        salt: hex::encode(salt),
        iv: hex::encode(iv),
        tag: hex::encode(tag_bytes),
        data: b64_data,
    };

    serde_json::to_string_pretty(&envelope).map_err(|e| e.to_string())
}

pub fn decrypt_chats_store(content: &str, device_key: &str) -> Result<serde_json::Value, String> {
    // Check if it's an encrypted envelope
    if let Ok(envelope) = serde_json::from_str::<EncryptedStoreEnvelope>(content) {
        if envelope._encrypted {
            if device_key.is_empty() {
                return Err("Device key required to open encrypted chat store".to_string());
            }

            let salt = hex::decode(&envelope.salt).map_err(|e| format!("Invalid salt: {}", e))?;
            let iv_vec = hex::decode(&envelope.iv).map_err(|e| format!("Invalid iv: {}", e))?;
            if iv_vec.len() != 12 {
                return Err("Invalid IV length".to_string());
            }
            let mut iv = [0u8; 12];
            iv.copy_from_slice(&iv_vec);

            let tag = hex::decode(&envelope.tag).map_err(|e| format!("Invalid tag: {}", e))?;

            use base64::Engine;
            let mut combined = base64::engine::general_purpose::STANDARD
                .decode(&envelope.data)
                .map_err(|e| format!("Invalid base64: {}", e))?;
            combined.extend_from_slice(&tag);

            let key = derive_key(device_key, &salt);
            let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
            let nonce = Nonce::from(iv);

            let decrypted_bytes = cipher
                .decrypt(&nonce, combined.as_slice())
                .map_err(|_| "Decryption failed: unauthorized device key or corrupted data".to_string())?;

            let val: serde_json::Value = serde_json::from_slice(&decrypted_bytes)
                .map_err(|e| format!("Invalid decrypted JSON: {}", e))?;
            return Ok(val);
        }
    }

    // Fallback: legacy unencrypted JSON (for seamless migration)
    serde_json::from_str::<serde_json::Value>(content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let original = serde_json::json!({
            "chats": [{"jid": "123@s.whatsapp.net", "name": "Alice"}],
            "messages": {"123@s.whatsapp.net": [{"id": "m1", "text": "Secret message"}]}
        });
        let key = "my_super_secret_device_key_1234567890";

        let encrypted = encrypt_chats_store(&original, key).expect("encryption failed");
        assert!(encrypted.contains("\"_encrypted\": true"));
        assert!(!encrypted.contains("Secret message"));

        // Correct key decrypts
        let decrypted = decrypt_chats_store(&encrypted, key).expect("decryption failed");
        assert_eq!(decrypted, original);

        // Wrong key fails
        let wrong_key_result = decrypt_chats_store(&encrypted, "wrong_device_key");
        assert!(wrong_key_result.is_err());

        // Empty key fails
        let empty_key_result = decrypt_chats_store(&encrypted, "");
        assert!(empty_key_result.is_err());
    }

    #[test]
    fn test_node_encrypted_interop() {
        let node_sample = r#"{
  "_encrypted": true,
  "version": 1,
  "algorithm": "aes-256-gcm",
  "salt": "5d8f3b1e49be4851a9d3016a28aadebb",
  "iv": "bd72565e6d13c7c1faf71bef",
  "tag": "542f394d7a569c1b866ccd0747086013",
  "data": "OlVP/IS3Wpe/o8X8OR7frYgpEXSg9UqbVcIdq/8FjNF9gjNmvBk3/8UsNzY1J1XAlqErzSgEJfXGxos0XH2vK1EAkox0u20OnyXSpKkd9h7XKhYAD6syuJrhjP9CyAEn2h8PtBNDAJOwyKV2B0nJT+9Yisq4WNFcxlc/bvnegS3tZ7EcHXQIlQ7XdgLn55xGFIfer939E+L+qYnwWfU4jek54N2aVOPNKJI5koJNtGkblKSE44Pi8jxQqx/HwOWwbkbbDRs9/vM1GNs66Rl4BWKdnbCmCSzlb/PzBVqrbm9hDFZUcDgLAgDqSTRltY5bjaCtcM/em+VxWQTMXiKuIcKhA/XJhVi+MyA="
}"#;
        let key = "test_cross_key_abcdef123456";
        let decrypted = decrypt_chats_store(node_sample, key).expect("Rust failed to decrypt Node's encrypted store");
        let chat_name = decrypted["chats"][0]["name"].as_str().unwrap();
        assert_eq!(chat_name, "Cross Test");
        let msg_text = decrypted["messages"]["5511888888888@s.whatsapp.net"][0]["text"].as_str().unwrap();
        assert_eq!(msg_text, "Hello from Node!");
    }
}
