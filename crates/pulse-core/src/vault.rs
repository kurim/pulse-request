//! Protection for secrets stored in the workspace JSON files. The key comes from a master
//! password (Argon2id) or is a random key the app keeps in the OS keychain (`keychain` mode, no
//! prompt). Secret fields (auth credentials, secret environment
//! variables) are stored as `enc:v1:<base64>` (ChaCha20-Poly1305). Everything else stays plain
//! text so the workspace remains readable and git-friendly.
use crate::{Auth, Collection, Environment, Error, Item, Result, Scope, VarKind};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, Key, KeyInit, Nonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

const PREFIX: &str = "enc:v1:";
const FILE: &str = "vault.json";
const CHECK: &str = "pulse-vault";

pub struct Vault(ChaCha20Poly1305);

/// Salt and check value of a password-derived key; stored next to data encrypted with it
/// (in `vault.json` and in password-protected exports).
#[derive(Serialize, Deserialize)]
pub struct Crypt {
    salt: String,
    check: String,
}

#[derive(Serialize, Deserialize)]
struct VaultFile {
    #[serde(default)]
    salt: String,
    /// Key lives in the OS keychain instead of being derived from a password.
    #[serde(default)]
    keychain: bool,
    /// Known text encrypted with the key; decrypting it proves the password is right.
    check: String,
}

fn derive(password: &str, salt: &[u8]) -> Result<([u8; 32], Vault)> {
    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| Error::Vault(e.to_string()))?;
    Ok((key, Vault(ChaCha20Poly1305::new(Key::from_slice(&key)))))
}

pub fn exists(dir: &Path) -> bool {
    dir.join(FILE).exists()
}

/// True if the vault's key is kept in the OS keychain (no password needed).
pub fn is_keychain(dir: &Path) -> bool {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<VaultFile>(&b).ok())
        .is_some_and(|f| f.keychain)
}

/// A fresh random 32-byte key for keychain mode.
pub fn random_key() -> Result<[u8; 32]> {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|e| Error::Vault(e.to_string()))?;
    Ok(k)
}

impl Vault {
    /// Creates `vault.json` (new random salt) and returns the unlocked vault.
    pub fn create(dir: &Path, password: &str) -> Result<Vault> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| Error::Vault(e.to_string()))?;
        let (_, v) = derive(password, &salt)?;
        v.write(dir, B64.encode(salt), false)?;
        Ok(v)
    }

    /// Creates `vault.json` for a keychain vault that uses the given random key.
    pub fn create_with_key(dir: &Path, key: &[u8; 32]) -> Result<Vault> {
        let v = Vault(ChaCha20Poly1305::new(Key::from_slice(key)));
        v.write(dir, String::new(), true)?;
        Ok(v)
    }

    pub fn unlock_with_key(dir: &Path, key: &[u8; 32]) -> Result<Vault> {
        let f: VaultFile = serde_json::from_slice(&std::fs::read(dir.join(FILE))?)?;
        let v = Vault(ChaCha20Poly1305::new(Key::from_slice(key)));
        match v.open(&f.check) {
            Some(c) if c == CHECK => Ok(v),
            _ => Err(Error::Vault("wrong key".into())),
        }
    }

    fn write(&self, dir: &Path, salt: String, keychain: bool) -> Result<()> {
        let f = VaultFile {
            salt,
            keychain,
            check: self.seal(CHECK),
        };
        std::fs::create_dir_all(dir)?;
        crate::storage::write_atomic(
            &dir.join(FILE),
            (serde_json::to_string_pretty(&f)? + "\n").as_bytes(),
        )
    }

    pub fn unlock(dir: &Path, password: &str) -> Result<Vault> {
        let f: VaultFile = serde_json::from_slice(&std::fs::read(dir.join(FILE))?)?;
        Vault::from_crypt(
            password,
            &Crypt {
                salt: f.salt,
                check: f.check,
            },
        )
    }

    /// A vault for a one-off password (export); the returned `Crypt` is needed to open it again.
    pub fn with_password(password: &str) -> Result<(Vault, Crypt)> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| Error::Vault(e.to_string()))?;
        let (_, v) = derive(password, &salt)?;
        let c = Crypt {
            salt: B64.encode(salt),
            check: v.seal(CHECK),
        };
        Ok((v, c))
    }

    pub fn from_crypt(password: &str, c: &Crypt) -> Result<Vault> {
        let salt = B64
            .decode(&c.salt)
            .map_err(|e| Error::Vault(e.to_string()))?;
        let (_, v) = derive(password, &salt)?;
        match v.open(&c.check) {
            Some(x) if x == CHECK => Ok(v),
            _ => Err(Error::Vault("wrong password".into())),
        }
    }

    /// The nonce is derived from the plaintext, so saving an unchanged secret yields identical
    /// bytes (no git churn). Equal plaintexts give equal ciphertexts; nothing else leaks.
    pub fn seal(&self, plain: &str) -> String {
        if plain.is_empty() {
            return plain.into();
        }
        let n = Sha256::digest([plain.as_bytes(), b"nonce"].concat());
        let nonce = Nonce::from_slice(&n[..12]);
        let ct = self.0.encrypt(nonce, plain.as_bytes()).expect("encrypt");
        format!("{PREFIX}{}", B64.encode([&n[..12], &ct].concat()))
    }

    /// Plain text; values without the prefix (not yet encrypted) pass through unchanged.
    /// `None` if the value is encrypted but cannot be decrypted.
    pub fn open(&self, s: &str) -> Option<String> {
        let Some(b) = s.strip_prefix(PREFIX) else {
            return Some(s.into());
        };
        let b = B64.decode(b).ok().filter(|b| b.len() > 12)?;
        let p = self.0.decrypt(Nonce::from_slice(&b[..12]), &b[12..]).ok()?;
        String::from_utf8(p).ok()
    }

    fn auth(&self, a: &mut Auth, f: fn(&Vault, &str) -> String) {
        match a {
            Auth::Bearer { token } => *token = f(self, token),
            Auth::Basic { password, .. } => *password = f(self, password),
            Auth::ApiKey { value, .. } => *value = f(self, value),
            Auth::OAuth2 {
                client_secret,
                password,
                ..
            } => {
                *client_secret = f(self, client_secret);
                *password = f(self, password);
            }
            Auth::None | Auth::Inherit => {}
        }
    }

    fn scope(&self, s: &mut Scope, f: fn(&Vault, &str) -> String) {
        self.auth(&mut s.auth, f);
    }

    fn items(&self, items: &mut [Item], f: fn(&Vault, &str) -> String) {
        for i in items {
            match i {
                Item::Request(r) => self.auth(&mut r.auth, f),
                Item::Folder { items, scope, .. } => {
                    self.scope(scope, f);
                    self.items(items, f);
                }
            }
        }
    }

    fn collection(&self, c: &mut Collection, f: fn(&Vault, &str) -> String) {
        self.scope(&mut c.scope, f);
        self.items(&mut c.items, f);
    }

    /// Copy with credentials encrypted, for writing to disk.
    pub fn seal_collection(&self, c: &Collection) -> Collection {
        let mut c = c.clone();
        self.collection(&mut c, Vault::seal);
        c
    }

    /// Decrypts in place; undecryptable values become empty rather than leaking ciphertext into requests.
    pub fn open_collection(&self, c: &mut Collection) {
        self.collection(c, |v, s| v.open(s).unwrap_or_default());
    }

    /// Copy with all credentials emptied, for exports without a password.
    pub fn strip_collection(c: &Collection) -> Collection {
        let mut c = c.clone();
        let v = Vault(ChaCha20Poly1305::new(Key::from_slice(&[0; 32])));
        v.collection(&mut c, |_, _| String::new());
        c
    }

    pub fn seal_environments(&self, envs: &[Environment]) -> Vec<Environment> {
        let mut envs = envs.to_vec();
        for v in envs
            .iter_mut()
            .flat_map(|e| &mut e.variables)
            .filter(|v| v.kind == VarKind::Secret)
        {
            v.value = self.seal(&v.value);
        }
        envs
    }

    pub fn open_environments(&self, envs: &mut [Environment]) {
        for v in envs
            .iter_mut()
            .flat_map(|e| &mut e.variables)
            .filter(|v| v.kind == VarKind::Secret)
        {
            v.value = self.open(&v.value).unwrap_or_default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyValue, Method, Request};

    #[test]
    fn secret_that_looks_encrypted_survives() {
        let (v, _) = Vault::with_password("pw").unwrap();
        let s = v.seal("enc:v1:hello");
        assert_ne!(s, "enc:v1:hello");
        assert_eq!(v.open(&s).as_deref(), Some("enc:v1:hello"));
    }

    #[test]
    fn keychain_vault_needs_the_right_key() {
        let d = tempfile::tempdir().unwrap();
        let k = random_key().unwrap();
        let v = Vault::create_with_key(d.path(), &k).unwrap();
        assert!(exists(d.path()) && is_keychain(d.path()));
        assert!(Vault::unlock_with_key(d.path(), &random_key().unwrap()).is_err());
        let v2 = Vault::unlock_with_key(d.path(), &k).unwrap();
        assert_eq!(v2.open(&v.seal("x")).as_deref(), Some("x"));
        Vault::create(d.path(), "pw").unwrap();
        assert!(!is_keychain(d.path()));
    }

    #[test]
    fn export_password_roundtrip_and_strip() {
        let (v, c) = Vault::with_password("pw").unwrap();
        assert!(Vault::from_crypt("nope", &c).is_err());
        let v2 = Vault::from_crypt("pw", &c).unwrap();
        assert_eq!(v2.open(&v.seal("x")).as_deref(), Some("x"));

        let mut r = Request::new("a", Method::Get, "http://x");
        r.auth = Auth::Bearer {
            token: "TOKEN".into(),
        };
        let col = Collection {
            name: "c".into(),
            scope: Scope::default(),
            items: vec![Item::Request(r)],
        };
        let Item::Request(sr) = &Vault::strip_collection(&col).items[0] else {
            panic!()
        };
        assert_eq!(sr.auth, Auth::Bearer { token: "".into() });
    }

    #[test]
    fn secrets_are_encrypted_on_disk_and_need_the_right_password() {
        let d = tempfile::tempdir().unwrap();
        let v = Vault::create(d.path(), "pw").unwrap();
        assert!(Vault::unlock(d.path(), "other").is_err());
        let v2 = Vault::unlock(d.path(), "pw").unwrap();

        let mut r = Request::new("a", Method::Get, "http://x");
        r.auth = Auth::Bearer {
            token: "TOKEN".into(),
        };
        let c = Collection {
            name: "c".into(),
            scope: Scope::default(),
            items: vec![Item::Request(r)],
        };
        let sealed = v.seal_collection(&c);
        let Item::Request(sr) = &sealed.items[0] else {
            panic!()
        };
        let Auth::Bearer { token } = &sr.auth else {
            panic!()
        };
        assert!(token.starts_with(PREFIX) && !token.contains("TOKEN"));
        assert_eq!(*token, v.seal("TOKEN")); // stable between saves
        let mut back = sealed;
        v2.open_collection(&mut back);
        assert_eq!(back, c);

        let mut s = KeyValue::new("pem", "SECRET");
        s.kind = VarKind::Secret;
        let env = Environment {
            name: "e".into(),
            variables: vec![s, KeyValue::new("a", "plain")],
        };
        let mut e = v.seal_environments(std::slice::from_ref(&env));
        assert!(e[0].variables[0].value.starts_with(PREFIX));
        assert_eq!(e[0].variables[1].value, "plain");
        v2.open_environments(&mut e);
        assert_eq!(e[0], env);
    }
}
