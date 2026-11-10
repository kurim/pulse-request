//! OAuth 2.0 token fetching for the client-credentials and password grants.
//! Tokens are cached in memory only (never written to the workspace) until shortly before expiry.
use crate::{
    vars::{substitute, Vars},
    Auth, Client, Error, OAuthGrant, Result,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Cache key -> (access token, expiry as unix seconds).
pub type TokenCache = Arc<Mutex<HashMap<String, (String, u64)>>>;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Turns `Auth::OAuth2` into `Auth::Bearer` (fetching or reusing a token); other auth is returned unchanged.
pub async fn resolve(
    client: &Client,
    auth: &Auth,
    vars: &Vars,
    cache: &TokenCache,
) -> Result<Auth> {
    let Auth::OAuth2 {
        grant,
        token_url,
        client_id,
        client_secret,
        scope,
        username,
        password,
    } = auth
    else {
        return Ok(auth.clone());
    };
    let s = |v: &str| substitute(v, vars);
    let mut form = vec![
        (
            "grant_type",
            match grant {
                OAuthGrant::ClientCredentials => "client_credentials".to_string(),
                OAuthGrant::Password => "password".to_string(),
            },
        ),
        ("client_id", s(client_id)),
        ("client_secret", s(client_secret)),
        ("scope", s(scope)),
    ];
    if *grant == OAuthGrant::Password {
        form.push(("username", s(username)));
        form.push(("password", s(password)));
    }
    form.retain(|(k, v)| !v.is_empty() || *k == "grant_type");
    let url = s(token_url);
    let key = format!("{url}|{form:?}");

    if let Some((t, exp)) = cache.lock().unwrap().get(&key) {
        if *exp > now() {
            return Ok(Auth::Bearer { token: t.clone() });
        }
    }
    let resp = client.post(&url).form(&form).send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        let snippet: String = body.chars().take(300).collect();
        return Err(Error::OAuth(format!("token endpoint {status}: {snippet}")));
    }
    let json: serde_json::Value = serde_json::from_str(&body)?;
    let token = json["access_token"]
        .as_str()
        .ok_or_else(|| Error::OAuth("response has no access_token".into()))?
        .to_string();
    // no expires_in: reuse for 5 minutes; 30 s safety margin otherwise
    let ttl = json["expires_in"]
        .as_u64()
        .map_or(300, |e| e.saturating_sub(30));
    cache
        .lock()
        .unwrap()
        .insert(key, (token.clone(), now() + ttl));
    Ok(Auth::Bearer { token })
}
