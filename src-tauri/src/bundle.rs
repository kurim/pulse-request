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

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::{Auth, Item, KeyValue, Method, Request, VarKind};

    fn sample() -> (Collection, Vec<Environment>) {
        let mut r = Request::new("r", Method::Get, "http://x");
        r.auth = Auth::Bearer {
            token: "TOKEN-123".into(),
        };
        let mut c = Collection {
            name: "c".into(),
            items: vec![Item::Request(r)],
            scope: Default::default(),
        };
        c.scope.auth = Auth::Basic {
            username: "u".into(),
            password: "PASSWORD-456".into(),
        };
        let var = |key: &str, value: &str, kind| KeyValue {
            key: key.into(),
            value: value.into(),
            enabled: true,
            description: String::new(),
            kind,
        };
        let env = Environment {
            name: "e".into(),
            variables: vec![
                var("s", "SECRET-789", VarKind::Secret),
                var("t", "plain", VarKind::Text),
            ],
        };
        (c, vec![env])
    }

    #[test]
    fn export_without_password_leaks_no_credentials() {
        let (c, e) = sample();
        let out = bundle_export(c, e, None).unwrap().to_string();
        for s in ["TOKEN-123", "PASSWORD-456", "SECRET-789"] {
            assert!(!out.contains(s), "{s} leaked");
        }
        assert!(out.contains("plain"));
    }

    #[test]
    fn export_with_password_round_trips() {
        let (c, e) = sample();
        let b = bundle_export(c.clone(), e.clone(), Some("pw".into())).unwrap();
        let s = b.to_string();
        for x in ["TOKEN-123", "PASSWORD-456", "SECRET-789"] {
            assert!(!s.contains(x), "{x} in plain text");
        }
        assert!(bundle_import(b.clone(), "wrong".into()).is_err());
        let back = bundle_import(b, "pw".into()).unwrap();
        assert_eq!(back["collection"], serde_json::to_value(&c).unwrap());
        assert_eq!(back["environments"], serde_json::to_value(&e).unwrap());
    }
}
