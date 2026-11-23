//! OAuth 2.0 token fetching: client-credentials, password and authorization-code (PKCE) grants.
//! Tokens are cached in memory only (never written to the workspace) until shortly before expiry.
use crate::{
    vars::{substitute, Vars},
    Auth, Client, Error, OAuthGrant, Result,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Cache key -> (access token, expiry as unix seconds, refresh token).
pub type TokenCache = Arc<Mutex<HashMap<String, (String, u64, Option<String>)>>>;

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
        ..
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
                OAuthGrant::AuthorizationCode => {
                    return code_token(client, auth, vars, cache).await
                }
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

    if let Some((t, exp, _)) = cache.lock().unwrap().get(&key) {
        if *exp > now() {
            return Ok(Auth::Bearer { token: t.clone() });
        }
    }
    let token = token_request(client, &url, &form, &key, cache).await?;
    Ok(Auth::Bearer { token })
}

/// POSTs to the token endpoint and caches the result (with its refresh token, if any) under `key`.
async fn token_request(
    client: &Client,
    url: &str,
    form: &[(&str, String)],
    key: &str,
    cache: &TokenCache,
) -> Result<String> {
    let resp = client.post(url).form(form).send().await?;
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
    let mut cache = cache.lock().unwrap();
    // many providers send a refresh token only once: keep the old one when the reply has none
    let refresh = json["refresh_token"]
        .as_str()
        .map(String::from)
        .or_else(|| cache.get(key).and_then(|e| e.2.clone()));
    cache.insert(key.to_string(), (token.clone(), now() + ttl, refresh));
    Ok(token)
}

// ---- authorization code + PKCE ---------------------------------------------------------------

struct Code {
    auth_url: String,
    token_url: String,
    client_id: String,
    client_secret: String,
    scope: String,
    redirect: String,
    key: String,
}

fn code_params(auth: &Auth, vars: &Vars) -> Result<Code> {
    let Auth::OAuth2 {
        token_url,
        client_id,
        client_secret,
        scope,
        auth_url,
        redirect_uri,
        ..
    } = auth
    else {
        return Err(Error::OAuth("not an OAuth 2.0 auth".into()));
    };
    let s = |v: &str| substitute(v, vars);
    let redirect = if redirect_uri.trim().is_empty() {
        "http://127.0.0.1:8765/callback".to_string()
    } else {
        s(redirect_uri)
    };
    let (token_url, client_id, scope) = (s(token_url), s(client_id), s(scope));
    Ok(Code {
        key: format!("{token_url}|code|{client_id}|{scope}"),
        auth_url: s(auth_url),
        token_url,
        client_id,
        client_secret: s(client_secret),
        scope,
        redirect,
    })
}

/// Uses the token fetched by "Get token" (or refreshes it); never opens a browser by itself.
async fn code_token(client: &Client, auth: &Auth, vars: &Vars, cache: &TokenCache) -> Result<Auth> {
    let c = code_params(auth, vars)?;
    let cached = cache.lock().unwrap().get(&c.key).cloned();
    match cached {
        Some((t, exp, _)) if exp > now() => Ok(Auth::Bearer { token: t }),
        Some((_, _, Some(refresh))) => {
            let mut form = vec![
                ("grant_type", "refresh_token".to_string()),
                ("refresh_token", refresh),
                ("client_id", c.client_id),
                ("client_secret", c.client_secret),
            ];
            form.retain(|(k, v)| !v.is_empty() || *k == "grant_type");
            let token = token_request(client, &c.token_url, &form, &c.key, cache).await?;
            Ok(Auth::Bearer { token })
        }
        _ => Err(Error::OAuth(
            "no token yet: click \"Get token\" in the Auth tab first".into(),
        )),
    }
}

fn random_b64(n: usize) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("os randomness");
    URL_SAFE_NO_PAD.encode(b)
}

fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Percent-decodes `s`; `plus_is_space` is for form-encoded text (`+` = space).
pub(crate) fn unpct(s: &str, plus_is_space: bool) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'+' if plus_is_space => out.push(b' '),
            b'%' => match s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(v) => {
                    out.push(v);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What the user has to do: open `url` in a browser; `listen` is the loopback address to bind.
pub struct Pending {
    pub url: String,
    pub listen: String,
    pub path: String,
    verifier: String,
    state: String,
}

pub fn authorize_start(auth: &Auth, vars: &Vars) -> Result<Pending> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};
    let c = code_params(auth, vars)?;
    if c.auth_url.is_empty() {
        return Err(Error::OAuth("Authorization URL is empty".into()));
    }
    let uri =
        reqwest::Url::parse(&c.redirect).map_err(|e| Error::OAuth(format!("redirect URI: {e}")))?;
    let host = uri.host_str().unwrap_or("127.0.0.1");
    if !matches!(host, "127.0.0.1" | "localhost") {
        return Err(Error::OAuth(
            "redirect URI must be http://127.0.0.1:<port>/<path>".into(),
        ));
    }
    let verifier = random_b64(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_b64(16);
    let sep = if c.auth_url.contains('?') { '&' } else { '?' };
    let mut url = format!(
        "{}{sep}response_type=code&client_id={}&redirect_uri={}&state={}&code_challenge={challenge}&code_challenge_method=S256",
        c.auth_url,
        pct(&c.client_id),
        pct(&c.redirect),
        pct(&state)
    );
    if !c.scope.is_empty() {
        url.push_str(&format!("&scope={}", pct(&c.scope)));
    }
    Ok(Pending {
        url,
        listen: format!("127.0.0.1:{}", uri.port_or_known_default().unwrap_or(80)),
        path: uri.path().to_string(),
        verifier,
        state,
    })
}

/// Waits (max 3 minutes) for the browser redirect on `listener`, checks `state`, returns the code.
pub async fn wait_for_code(listener: &tokio::net::TcpListener, p: &Pending) -> Result<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        let (mut sock, _) = tokio::time::timeout_at(end, listener.accept())
            .await
            .map_err(|_| Error::OAuth("timed out waiting for the login".into()))?
            .map_err(|e| Error::OAuth(e.to_string()))?;
        let mut buf = vec![0u8; 8192];
        let n = tokio::time::timeout(std::time::Duration::from_secs(5), sock.read(&mut buf))
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let target = req.split_whitespace().nth(1).unwrap_or("");
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let get = |k: &str| {
            query
                .split('&')
                .filter_map(|kv| kv.split_once('='))
                .find(|(n, _)| *n == k)
                .map(|(_, v)| unpct(v, true))
        };
        let reply = |status: &str, msg: &str| {
            let body =
                format!("<html><body style=\"font-family:sans-serif\"><p>{msg}</p></body></html>");
            format!("HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
        };
        // favicon requests etc.: answer and keep waiting
        if path != p.path || (get("code").is_none() && get("error").is_none()) {
            let r = reply("404 Not Found", "Not found");
            let _ = sock.write_all(r.as_bytes()).await;
            continue;
        }
        let (status, msg, result) = if let Some(e) = get("error") {
            let d = get("error_description").unwrap_or_default();
            (
                "400 Bad Request",
                "Login failed. You can close this tab.",
                Err(Error::OAuth(format!("{e} {d}"))),
            )
        } else if get("state").as_deref() != Some(p.state.as_str()) {
            (
                "400 Bad Request",
                "Invalid state. You can close this tab.",
                Err(Error::OAuth("state mismatch".into())),
            )
        } else {
            (
                "200 OK",
                "Done. You can close this tab and go back to PulseRequest.",
                Ok(get("code").unwrap_or_default()),
            )
        };
        let r = reply(status, msg);
        let _ = sock.write_all(r.as_bytes()).await;
        return result;
    }
}

/// Exchanges the code for a token and caches it for `resolve`.
pub async fn authorize_finish(
    client: &Client,
    auth: &Auth,
    vars: &Vars,
    p: &Pending,
    code: &str,
    cache: &TokenCache,
) -> Result<()> {
    let c = code_params(auth, vars)?;
    let mut form = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", c.redirect.clone()),
        ("code_verifier", p.verifier.clone()),
        ("client_id", c.client_id.clone()),
        ("client_secret", c.client_secret.clone()),
    ];
    form.retain(|(k, v)| !v.is_empty() || *k == "grant_type");
    token_request(client, &c.token_url, &form, &c.key, cache).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::unpct;

    #[test]
    fn unpct_survives_stray_percent() {
        assert_eq!(unpct("a%20b+c", true), "a b c");
        assert_eq!(unpct("a%20b+c", false), "a b+c");
        assert_eq!(unpct("100%é", true), "100%é");
        assert_eq!(unpct("x%4", true), "x%4");
    }
}
