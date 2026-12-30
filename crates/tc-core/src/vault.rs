use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use argon2::{Algorithm, Argon2, Params, Version};

const VAULT_MAGIC: &[u8; 4] = b"TCV1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

fn derive_key(passphrase: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; 32], String> {
    if passphrase.len() < 4 {
        return Err("Passphrase must be at least 4 characters.".into());
    }
    // Interactive-grade Argon2id parameters (19 MiB RAM, 2 iterations, 1 lane — OWASP recommended)
    let params =
        Params::new(19 * 1024, 2, 1, Some(32)).map_err(|e| format!("Argon2 params error: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| format!("Key derivation failed: {e}"))?;
    Ok(key)
}

/// Encrypts a serialized TaxCraft return with Argon2id + AES-256-GCM (authenticated encryption).
/// Binary layout: `b"TCV1"` (4) || `salt` (16) || `nonce` (12) || `ciphertext+tag`.
pub fn encrypt_return_vault(plaintext: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::getrandom(&mut salt).map_err(|e| format!("OS CSPRNG error: {e}"))?;
    getrandom::getrandom(&mut nonce_bytes).map_err(|e| format!("OS CSPRNG error: {e}"))?;

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| format!("Cipher init failed: {e}"))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| "AES-256-GCM encryption failed.".to_string())?;

    let mut out = Vec::with_capacity(4 + SALT_LEN + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(VAULT_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts and authenticates a `.tcreturn.enc` vault file.
/// Fails cleanly on wrong passphrase, corrupt header, or tampered ciphertext.
pub fn decrypt_return_vault(vault_bytes: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let header_len = 4 + SALT_LEN + NONCE_LEN;
    if vault_bytes.len() <= header_len + 16 || &vault_bytes[..4] != VAULT_MAGIC {
        return Err("Not a valid TaxCraft encrypted vault (.tcreturn.enc) file.".into());
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&vault_bytes[4..4 + SALT_LEN]);
    let nonce = Nonce::from_slice(&vault_bytes[4 + SALT_LEN..header_len]);
    let ciphertext = &vault_bytes[header_len..];

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| format!("Cipher init failed: {e}"))?;
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "Decryption failed — wrong passphrase or modified file.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_and_tamper_rejection() {
        let secret = br#"{"taxpayer_name":"Test Filer","wages_w2_cents":9500000}"#;
        let enc = encrypt_return_vault(secret, "correct-horse-battery").unwrap();
        assert_eq!(&enc[..4], b"TCV1");
        let dec = decrypt_return_vault(&enc, "correct-horse-battery").unwrap();
        assert_eq!(dec, secret);

        // Wrong passphrase must fail
        assert!(decrypt_return_vault(&enc, "wrong-passphrase").is_err());

        // Flipping a single bit in ciphertext must fail AEAD auth tag check
        let mut tampered = enc.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_return_vault(&tampered, "correct-horse-battery").is_err());
    }
}
