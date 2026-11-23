//! `.pulse.json` bundles: export (optionally password-encrypted) and import of encrypted ones.
use pulse_core::{Collection, Environment};

/// A `.pulse.json` bundle. Without a password credentials (auth, secret variables) are removed;
/// with one they are kept, encrypted with a key derived from it.
#[tauri::command]
pub fn bundle_export(
    collection: Collection,
    environments: Vec<Environment>,
    password: Option<String>,
) -> Result<serde_json::Value, String> {
    use pulse_core::vault::Vault;
    let mut b = serde_json::json!({ "pulserequest": 1 });
    let (c, e) = match password.filter(|p| !p.is_empty()) {
        Some(p) => {
            let (v, crypt) = Vault::with_password(&p).map_err(|e| e.to_string())?;
            b["crypt"] = serde_json::to_value(crypt).map_err(|e| e.to_string())?;
            (
                v.seal_collection(&collection),
                v.seal_environments(&environments),
            )
        }
        None => {
            let mut e = environments;
            e.iter_mut()
                .flat_map(|e| &mut e.variables)
                .filter(|v| v.kind == pulse_core::VarKind::Secret)
                .for_each(|v| v.value.clear());
            (Vault::strip_collection(&collection), e)
        }
    };
    b["collection"] = serde_json::to_value(c).map_err(|e| e.to_string())?;
    b["environments"] = serde_json::to_value(e).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Decrypts the `crypt` part of a password-protected bundle; "wrong password" if it does not fit.
#[tauri::command]
pub fn bundle_import(
    mut bundle: serde_json::Value,
    password: String,
) -> Result<serde_json::Value, String> {
    use pulse_core::vault::{Crypt, Vault};
    let crypt: Crypt = serde_json::from_value(bundle["crypt"].take()).map_err(|e| e.to_string())?;
    let v = Vault::from_crypt(&password, &crypt).map_err(|e| e.to_string())?;
    let mut c: Collection =
        serde_json::from_value(bundle["collection"].take()).map_err(|e| e.to_string())?;
    let mut e: Vec<Environment> =
        serde_json::from_value(bundle["environments"].take()).unwrap_or_default();
    v.open_collection(&mut c);
    v.open_environments(&mut e);
    Ok(serde_json::json!({ "collection": c, "environments": e }))
}
