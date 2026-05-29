# 0008 - Cross-Platform Keychain

## 1. Current Status

| Platform | Implementation | Status |
|----------|---------------|--------|
| macOS | `security-framework` | Production-ready |
| Windows | `windows` crate (DPAPI) | Stub — returns error |
| Linux | (none) | Stub — returns error |

## 2. Three-Tier Fallback Strategy

```text
macOS:   security-framework (macOS Keychain)     ← Already implemented

Windows: DPAPI via windows crate                  ← Primary
         (CryptProtectData / CryptUnprotectData)

Linux:   1st choice → libsecret (D-Bus Secret Service)
         2nd choice → Encrypted file fallback (AES-256-GCM + ring)
```

## 3. Code Restructure

```
crates/keychain/
├── Cargo.toml
├── src/
│   ├── lib.rs         ← PlatformKeychain struct + trait impl (dispatches)
│   ├── macos.rs       ← #[cfg(target_os = "macos")]
│   ├── windows.rs     ← #[cfg(windows)]
│   └── linux.rs       ← #[cfg(target_os = "linux")]
```

```toml
# Cargo.toml cfg dependencies

[target.'cfg(target_os = "macos")'.dependencies]
security-framework = "3"

[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_Security_Cryptography",
    "Win32_Storage_FileSystem"
]}

[target.'cfg(target_os = "linux")'.dependencies]
secret-service = { version = "4", optional = true }
ring = "0.17"
```

## 4. Platform Implementations

### 4.1 Windows — DPAPI

```rust
#[cfg(windows)]
async fn store(&self, key_ref: &str, secret: SecretString) -> Result<()> {
    use windows::Win32::Security::Cryptography::CryptProtectData;

    let data = secret.expose_secret().as_bytes().to_vec();
    let blob = CryptProtectData(data, &self.service_name, None, None, None, 0)?;

    let path = self.keychain_dir().join(key_ref);
    std::fs::create_dir_all(self.keychain_dir())?;
    std::fs::write(&path, &blob)?;

    // Set restrictive permissions
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // ACL handled by parent directory permissions
    }
    Ok(())
}

#[cfg(windows)]
async fn resolve(&self, key_ref: &str) -> Result<SecretString> {
    use windows::Win32::Security::Cryptography::CryptUnprotectData;

    let path = self.keychain_dir().join(key_ref);
    let blob = std::fs::read(&path)?;
    let data = CryptUnprotectData(&blob, None, None, None, None, 0)?;

    let s = String::from_utf8(data)
        .map_err(|e| CoreError::Storage(format!("keychain value not UTF-8: {e}")))?;
    Ok(SecretString::new(s.into_boxed_str()))
}
```

**Storage location:** `%APPDATA%\TokenFleet\keychain\{key_ref}`

### 4.2 Linux — libsecret (Desktop)

```rust
#[cfg(target_os = "linux")]
async fn store_via_libsecret(&self, key_ref: &str, secret: SecretString) -> Result<()> {
    use secret_service::SecretService;
    use secret_service::EncryptionType;

    let ss = SecretService::connect(EncryptionType::Dh)
        .map_err(|e| CoreError::Storage(format!("libsecret connect: {e}")))?;

    let collection = ss.get_default_collection()
        .map_err(|e| CoreError::Storage(format!("libsecret collection: {e}")))?;

    collection.create_item(
        &format!("TokenFleet:{}", key_ref),
        vec![("service", &self.service_name)],
        secret.expose_secret().as_bytes(),
        false,  // not replaceable
        "text/plain",
    ).map_err(|e| CoreError::Storage(format!("libsecret store: {e}")))?;

    Ok(())
}
```

### 4.3 Linux — Encrypted File Fallback

```rust
#[cfg(target_os = "linux")]
async fn store_via_encrypted_file(&self, key_ref: &str, secret: SecretString) -> Result<()> {
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
    use ring::rand::SystemRandom;

    let machine_key = derive_machine_key()?;  // PBKDF2 from /etc/machine-id
    let unbound_key = UnboundKey::new(&AES_256_GCM, &machine_key)
        .map_err(|_| CoreError::Storage("key derivation failed".into()))?;
    let key = LessSafeKey::new(unbound_key);

    let mut nonce_bytes = [0u8; 12];
    SystemRandom::new().fill(&mut nonce_bytes)
        .map_err(|_| CoreError::Storage("random failed".into()))?;

    let mut data = secret.expose_secret().as_bytes().to_vec();
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce_bytes), Aad::empty(), &mut data)
        .map_err(|_| CoreError::Storage("encryption failed".into()))?;

    // Format: [12-byte nonce][ciphertext+tag]
    let mut final_data = nonce_bytes.to_vec();
    final_data.extend_from_slice(&data);

    let path = self.keychain_dir().join(key_ref);
    std::fs::create_dir_all(self.keychain_dir())?;
    std::fs::write(&path, &final_data)?;

    // Unix permissions
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }

    Ok(())
}

fn derive_machine_key() -> Result<[u8; 32]> {
    use ring::pbkdf2;

    let hostname = hostname::get()
        .unwrap_or_else(|_| std::ffi::OsString::from("localhost"));
    let machine_id = std::fs::read_to_string("/etc/machine-id")
        .unwrap_or_default();

    let salt = format!("tokenfleet-keychain:{}:{}", hostname.to_string_lossy(), machine_id);
    let mut key = [0u8; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        std::num::NonZeroU32::new(100_000).unwrap(),
        salt.as_bytes(),
        machine_id.as_bytes(),
        &mut key,
    );
    Ok(key)
}
```

**Storage location:** `~/.local/share/tokenfleet/keychain/{key_ref}`

## 5. Fallback Logic (Linux)

```rust
#[cfg(target_os = "linux")]
async fn store(&self, key_ref: &str, secret: SecretString) -> Result<()> {
    // 1. Try libsecret first (GNOME/KDE desktop environments)
    if let Ok(()) = self.store_via_libsecret(key_ref, secret.clone()).await {
        return Ok(());
    }
    // 2. Fallback to encrypted file
    self.store_via_encrypted_file(key_ref, secret).await
}
```

## 6. Security Considerations

| Concern | Mitigation |
|---------|-----------|
| Encrypted file permissions | `chmod 0600` on Unix; ACL on Windows |
| Machine key derivation | PBKDF2 with `/etc/machine-id` + `hostname` salt |
| Key zeroization | `SecretString` with `zeroize` on drop |
| D-Bus dependency on Linux | Optional; encrypted file always available as fallback |
| Windows DPAPI binding | Data bound to current user + machine (built into DPAPI) |
| Non-desktop Linux (WSL/CI) | Encrypted file works everywhere |

## 7. Implementation Priority

| Priority | Platform | Effort | Rationale |
|----------|----------|--------|-----------|
| **1** | Windows DPAPI | 1-2 days | Blocks Windows release; largest user base |
| **2** | Linux encrypted file | 1 day | Covers WSL/CI/headless; no system deps |
| **3** | Linux libsecret | 1 day | Desktop Linux polish (GNOME/KDE) |

### Storage Directories

| Platform | Path |
|----------|------|
| macOS | macOS Keychain (no filesystem path) |
| Windows | `%APPDATA%\TokenFleet\keychain\` |
| Linux | `~/.local/share/tokenfleet/keychain/` |
