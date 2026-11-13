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
    let mut out = envs.to_vec();
    for env in &mut out {
        for v in env
            .variables
            .iter_mut()
            .filter(|v| v.kind == VarKind::Secret)
        {
            if !v.key.is_empty() {
                let name = format!("{}|{}|{}", dir.display(), env.name, v.key);
                if v.value.is_empty() {
                    let _ = entry(&name)?.delete_credential();
                } else {
                    put(&name, &v.value)?;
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
            if let Ok(p) = get(&format!("{}|{}|{}", dir.display(), env.name, v.key)) {
                v.value = p;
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
pub fn read_files(dir: &Path, vars: &mut [KeyValue]) -> Result<(), String> {
    for v in vars
        .iter_mut()
        .filter(|v| v.enabled && v.kind == VarKind::File)
    {
        v.value = std::fs::read(dir.join(&v.value))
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
        let out = store(Path::new("/w"), &[env], None).unwrap();
        assert_eq!(out[0].variables[0].value, "");
        assert_eq!(out[0].variables[1].value, "b");

        let d = std::env::temp_dir().join("pulse-secrets-test");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("k.pem"), "-----BEGIN-----").unwrap();
        let mut f = KeyValue::new("pem", "k.pem");
        f.kind = VarKind::File;
        let mut vars = vec![f.clone()];
        read_files(&d, &mut vars).unwrap();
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
            read_files(&d, &mut vars).unwrap();
            assert_eq!(vars[0].value, "-----BEGIN-----", "{name}");
        }
        f.value = "missing.pem".into();
        assert!(read_files(&d, &mut [f]).unwrap_err().contains("pem"));
    }
}
