//! File and secret environment variables.
//! Secrets live in the OS keychain (Windows Credential Manager, macOS Keychain, Linux keyutils),
//! never in the workspace files. File variables are read when a request is sent.
use pulse_core::{vault::Vault, Environment, KeyValue, VarKind};
use std::path::Path;

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("PulseRequest", name).map_err(|e| format!("Schlüsselbund: {e}"))
}

// Windows Credential Manager rejects values over ~1280 chars (a PEM is longer), so a long
// secret is split: the main entry holds "chunks:N", the pieces live under "<name>#i".
const CHUNK: usize = 500;
const MARK: &str = "chunks:";
pub const OUTSIDE: &str = "OUTSIDE:";

fn split(value: &str) -> Vec<String> {
    let c: Vec<char> = value.chars().collect();
    c.chunks(CHUNK).map(|p| p.iter().collect()).collect()
}

fn put(name: &str, value: &str) -> Result<(), String> {
    let set = |n: &str, v: &str| {
        entry(n)?
            .set_password(v)
            .map_err(|e| format!("Schlüsselbund: {e}"))
    };
    let parts = split(value);
    set(name, &format!("{MARK}{}", parts.len()))?;
    parts
        .iter()
        .enumerate()
        .try_for_each(|(i, p)| set(&format!("{name}#{i}"), p))
}

fn get(name: &str) -> Result<String, String> {
    let main = entry(name)?.get_password().map_err(|e| e.to_string())?;
    let Some(n) = main
        .strip_prefix(MARK)
        .and_then(|n| n.parse::<usize>().ok())
    else {
        return Ok(main); // value stored before chunking was added
    };
    (0..n)
        .map(|i| {
            entry(&format!("{name}#{i}"))?
                .get_password()
                .map_err(|e| e.to_string())
        })
        .collect()
}

/// Removes the entry and all its chunks; missing entries are fine.
fn del(name: &str) {
    let Ok(e) = entry(name) else { return };
    if let Some(n) = e
        .get_password()
        .ok()
        .and_then(|m| m.strip_prefix(MARK)?.parse::<usize>().ok())
    {
        (0..n).for_each(|i| {
            if let Ok(c) = entry(&format!("{name}#{i}")) {
                let _ = c.delete_credential();
            }
        });
    }
    let _ = e.delete_credential();
}

/// Random id kept in the workspace folder (`.pulse-id`), so keychain entries survive moving or
/// renaming the folder. Falls back to the path if the id cannot be stored.
fn workspace_id(dir: &Path) -> String {
    let f = dir.join(".pulse-id");
    if let Ok(id) = std::fs::read_to_string(&f) {
        if !id.trim().is_empty() {
            return id.trim().into();
        }
    }
    let mut b = [0u8; 16];
    let id = match getrandom::fill(&mut b) {
        Ok(()) => b.iter().map(|x| format!("{x:02x}")).collect::<String>(),
        Err(_) => return dir.display().to_string(),
    };
    match std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&f, &id)) {
        Ok(()) => id,
        Err(_) => dir.display().to_string(),
    }
}

fn del_all(dir: &Path, env: &str, key: &str) {
    del(&name(dir, env, key));
    del(&legacy(dir, env, key));
}

fn name(dir: &Path, env: &str, key: &str) -> String {
    format!("{}|{env}|{key}", workspace_id(dir))
}

/// Entry name used before workspace ids existed.
fn legacy(dir: &Path, env: &str, key: &str) -> String {
    format!("{}|{env}|{key}", dir.display())
}

/// The vault's random key from the OS keychain (Windows Credential Manager); created if asked.
pub fn vault_key(dir: &Path, create: bool) -> Result<[u8; 32], String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    let err = |e: keyring::Error| format!("Schlüsselbund: {e}");
    let new = entry(&format!("vault-key|{}", workspace_id(dir)))?;
    let old = entry(&format!("vault-key|{}", dir.display()))?;
    let got = match new.get_password() {
        Err(keyring::Error::NoEntry) => match old.get_password() {
            Ok(p) => {
                new.set_password(&p).map_err(err)?; // migrate from the path-based name
                let _ = old.delete_credential();
                Ok(p)
            }
            e => e,
        },
        r => r,
    };
    match got {
        Ok(p) => B64
            .decode(p)
            .ok()
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .ok_or_else(|| "Schlüsselbund: ungültiger Schlüssel".to_string()),
        Err(keyring::Error::NoEntry) if create => {
            let k = pulse_core::vault::random_key().map_err(|e| e.to_string())?;
            new.set_password(&B64.encode(k)).map_err(err)?;
            Ok(k)
        }
        Err(keyring::Error::NoEntry) => Err(
            "Der Schlüssel im Windows-Schlüsselspeicher fehlt (anderer Benutzer oder Rechner?). Die verschlüsselten Zugangsdaten sind ohne ihn nicht lesbar."
                .into(),
        ),
        Err(e) => Err(err(e)),
    }
}

/// Deletes the keychain entries of every secret in `envs` (after they moved into the vault).
pub fn purge(dir: &Path, envs: &[Environment]) {
    for env in envs {
        for v in env.variables.iter().filter(|v| v.kind == VarKind::Secret) {
            del_all(dir, &env.name, &v.key);
        }
    }
}

/// Moves secret values into the keychain and returns copies safe to write to disk.
/// Fails (instead of falling back to plain text) if the keychain is unavailable.
/// With a password vault the values are encrypted into the JSON instead (no keychain).
pub fn store(
    dir: &Path,
    envs: &[Environment],
    vault: Option<&Vault>,
) -> Result<Vec<Environment>, String> {
    if let Some(v) = vault {
        return Ok(v.seal_environments(envs));
    }
    // entries of renamed or deleted environments and variables must not stay behind
    let old = pulse_core::storage::load_environments(dir).unwrap_or_default();
    for env in &old {
        for v in env.variables.iter().filter(|v| v.kind == VarKind::Secret) {
            let kept = envs.iter().any(|e| {
                e.name == env.name
                    && e.variables
                        .iter()
                        .any(|n| n.kind == VarKind::Secret && n.key == v.key)
            });
            if !kept {
                del_all(dir, &env.name, &v.key);
            }
        }
    }
    let mut out = envs.to_vec();
    for env in &mut out {
        for v in env
            .variables
            .iter_mut()
            .filter(|v| v.kind == VarKind::Secret)
        {
            if !v.key.is_empty() {
                if v.value.is_empty() {
                    del_all(dir, &env.name, &v.key);
                } else {
                    put(&name(dir, &env.name, &v.key), &v.value)?;
                    del(&legacy(dir, &env.name, &v.key));
                }
            }
            v.value.clear();
        }
    }
    Ok(out)
}

/// Fills secret values back in from the keychain (missing ones stay empty).
pub fn fill(dir: &Path, envs: &mut [Environment], vault: Option<&Vault>) {
    if let Some(v) = vault {
        v.open_environments(envs);
    }
    for env in envs {
        for v in env
            .variables
            .iter_mut()
            .filter(|v| v.kind == VarKind::Secret && v.value.is_empty())
        {
            if let Ok(p) =
                get(&name(dir, &env.name, &v.key)).or_else(|_| get(&legacy(dir, &env.name, &v.key)))
            {
                v.value = p; // a legacy entry moves to the id-based name on the next save
            }
        }
    }
}

/// Text of a file as UTF-8, UTF-8 with BOM or UTF-16 (what PowerShell's `>` writes, with or
/// without BOM); a UTF-16 PEM would otherwise fail with "NUL byte".
fn decode_text(b: &[u8]) -> Result<String, String> {
    let utf16 = |le: bool, b: &[u8]| {
        let u: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if le {
                    u16::from_le_bytes(*c)
                } else {
                    u16::from_be_bytes(*c)
                }
            })
            .collect();
        String::from_utf16(&u).map_err(|e| e.to_string())
    };
    match b {
        [0xFF, 0xFE, r @ ..] => utf16(true, r),
        [0xFE, 0xFF, r @ ..] => utf16(false, r),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8(r.to_vec()).map_err(|e| e.to_string()),
        [a, 0, ..] if *a != 0 => utf16(true, b),
        [0, a, ..] if *a != 0 => utf16(false, b),
        _ => String::from_utf8(b.to_vec()).map_err(|e| e.to_string()),
    }
}

/// Replaces the path of every enabled file variable with the file's content (relative paths
/// are relative to the workspace folder).
/// Unless `allow_outside`, a path leading out of the workspace folder (absolute, or `..`) fails
/// with `OUTSIDE:<path>` so the UI can ask first: a shared collection must not silently send
/// e.g. a private key to another host.
pub fn read_files(dir: &Path, vars: &mut [KeyValue], allow_outside: bool) -> Result<(), String> {
    for v in vars
        .iter_mut()
        .filter(|v| v.enabled && v.kind == VarKind::File)
    {
        let path = dir.join(&v.value);
        if !allow_outside {
            // an unresolvable workspace folder (e.g. unplugged drive) counts as outside
            if let Ok(p) = path.canonicalize() {
                if dir.canonicalize().map_or(true, |d| !p.starts_with(&d)) {
                    return Err(format!("{OUTSIDE}{}", p.display()));
                }
            }
        }
        v.value = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| decode_text(&b))
            .map_err(|e| {
                format!(
                    "Variable „{}“: Datei „{}“ nicht lesbar: {e}",
                    v.key, v.value
                )
            })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_values_split_into_small_chunks() {
        let pem = "äöü-----BEGIN-----\n".repeat(200);
        let parts = split(&pem);
        assert!(parts.len() > 1 && parts.iter().all(|p| p.chars().count() <= CHUNK));
        assert_eq!(parts.concat(), pem);
    }

    #[test]
    fn secrets_are_blanked_and_files_read() {
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
        let mut s = KeyValue::new("pem", "TOPSECRET");
        s.kind = VarKind::Secret;
        let env = Environment {
            name: "e".into(),
            variables: vec![s, KeyValue::new("a", "b")],
        };
        let out = store(&std::env::temp_dir().join("pulse-secrets-ws"), &[env], None).unwrap();
        assert_eq!(out[0].variables[0].value, "");
        assert_eq!(out[0].variables[1].value, "b");

        let d = std::env::temp_dir().join("pulse-secrets-test");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("k.pem"), "-----BEGIN-----").unwrap();
        let mut f = KeyValue::new("pem", "k.pem");
        f.kind = VarKind::File;
        let mut vars = vec![f.clone()];
        read_files(&d, &mut vars, false).unwrap();
        assert_eq!(vars[0].value, "-----BEGIN-----");
        let u16: Vec<u8> = "-----BEGIN-----"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        for (name, bytes) in [
            ("bom.pem", [&[0xFF, 0xFE][..], &u16].concat()),
            ("nobom.pem", u16),
        ] {
            std::fs::write(d.join(name), bytes).unwrap();
            let mut g = f.clone();
            g.value = name.into();
            let mut vars = vec![g];
            read_files(&d, &mut vars, false).unwrap();
            assert_eq!(vars[0].value, "-----BEGIN-----", "{name}");
        }
        let mut out = f.clone();
        out.value = d.join("k.pem").to_string_lossy().into_owned();
        let sub = d.join("w");
        std::fs::create_dir_all(&sub).unwrap();
        assert!(read_files(&sub, &mut [out.clone()], false)
            .unwrap_err()
            .starts_with(OUTSIDE));
        assert!(read_files(&d.join("unplugged"), &mut [out.clone()], false)
            .unwrap_err()
            .starts_with(OUTSIDE));
        read_files(&sub, &mut [out], true).unwrap();
        f.value = "missing.pem".into();
        assert!(read_files(&d, &mut [f], false).unwrap_err().contains("pem"));
    }
}
