use crate::model::*;
use crate::vars::{resolve, Vars};
use crate::{Error, Result};
use reqwest::multipart;
use std::time::{Duration, Instant};

pub type Client = reqwest::Client;

/// Client with an in-memory cookie jar: Set-Cookie of one response is sent on later requests.
/// Build a new one to empty the jar.
pub fn client() -> Client {
    client_with_proxy("").expect("client")
}

/// Like [`client`], but routes through `proxy` (e.g. `http://host:8080`). Empty = system/env proxy.
pub fn client_with_proxy(proxy: &str) -> Result<Client> {
    let mut b = reqwest::Client::builder().cookie_store(true);
    if !proxy.trim().is_empty() {
        b = b.proxy(reqwest::Proxy::all(proxy.trim()).map_err(|e| Error::Url(e.to_string()))?);
    }
    b.build().map_err(|e| Error::Url(e.to_string()))
}

/// The URL that is sent: the (resolved) request URL plus its enabled params, percent-encoded.
pub fn final_url(req: &Request) -> Result<reqwest::Url> {
    let mut url = reqwest::Url::parse(&req.url).map_err(|e| Error::Url(e.to_string()))?;
    let params: Vec<_> = req.params.iter().filter(|p| p.enabled).collect();
    if !params.is_empty() {
        let mut q = url.query_pairs_mut();
        for p in params {
            q.append_pair(&p.key, &p.value);
        }
    }
    Ok(url)
}

/// The `application/x-www-form-urlencoded` body for the enabled fields.
pub fn urlencoded(fields: &[KeyValue]) -> String {
    // Encoded by hand: `rb.form()` would force its own Content-Type even when the user switched it off.
    let mut enc = reqwest::Url::parse("http://x").expect("static url");
    enc.query_pairs_mut().extend_pairs(
        fields
            .iter()
            .filter(|f| f.enabled)
            .map(|f| (&f.key, &f.value)),
    );
    enc.query().unwrap_or("").to_string()
}

/// Resolves variables and sends the request. Pass a shared `Client` to reuse connections.
pub async fn execute(client: &Client, req: &Request, vars: &Vars) -> Result<Response> {
    execute_in(client, req, vars, None).await
}

/// Like [`execute`]; with `root` set, a file for a binary body or form-data field that lies
/// outside `root` fails with [`Error::Outside`] (a shared collection must not silently upload
/// e.g. a private key).
pub async fn execute_in(
    client: &Client,
    req: &Request,
    vars: &Vars,
    root: Option<&std::path::Path>,
) -> Result<Response> {
    let req = resolve(req, vars);
    let inside = |p: &std::path::Path| match (root, p.canonicalize()) {
        (Some(r), Ok(a)) if r.canonicalize().is_ok_and(|r| !a.starts_with(r)) => {
            Err(Error::Outside(a.display().to_string()))
        }
        _ => Ok(()),
    };
    let url = final_url(&req)?;
    let method = reqwest::Method::from_bytes(req.method.as_str().as_bytes()).expect("valid method");
    let mut rb = client.request(method, url);
    // 0 = no timeout (reqwest has none by default)
    match req.timeout_secs.unwrap_or(60) {
        0 => {}
        s => rb = rb.timeout(Duration::from_secs(s)),
    }

    for h in req.headers.iter().filter(|h| h.enabled) {
        rb = rb.header(h.key.as_str(), h.value.as_str());
    }
    for (k, v) in applied_defaults(&req) {
        rb = rb.header(k, v);
    }

    rb = match &req.body {
        Body::None => rb,
        Body::FormData { fields } => {
            let mut form = multipart::Form::new();
            for f in fields.iter().filter(|f| f.enabled) {
                form = match &f.value {
                    FormValue::Text(t) => form.text(f.key.clone(), t.clone()),
                    FormValue::File(p) => {
                        inside(p)?;
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        form.part(
                            f.key.clone(),
                            multipart::Part::bytes(std::fs::read(p)?).file_name(name),
                        )
                    }
                };
            }
            rb.multipart(form)
        }
        Body::UrlEncoded { fields } => rb.body(urlencoded(fields)),
        Body::Raw { content, .. } => rb.body(content.clone()),
        Body::Binary { path } => {
            inside(path)?;
            rb.body(std::fs::read(path)?)
        }
        Body::Graphql { query, variables } => {
            let vars = if variables.trim().is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_str(variables)?
            };
            rb.body(serde_json::to_vec(
                &serde_json::json!({ "query": query, "variables": vars }),
            )?)
        }
    };

    let start = Instant::now();
    let resp = rb.send().await?;
    let status = resp.status();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect();
    let mut resp = resp;
    let (mut body, mut truncated) = (Vec::new(), false);
    while let Some(chunk) = resp.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BODY {
            body.truncate(MAX_BODY);
            truncated = true;
            break;
        }
    }
    Ok(Response {
        truncated,
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        headers,
        body,
        time_ms: start.elapsed().as_millis(),
    })
}

const CALCULATED: &str = "<calculated when request is sent>";

/// An auto-generated header PulseRequest adds unless the user switches it off or sets their own.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DefaultHeader {
    pub name: String,
    pub value: String,
    /// Always sent by the HTTP stack; shown for information, cannot be switched off.
    pub locked: bool,
}

/// The default headers for a request with this body, in display order.
pub fn default_headers(body: &Body) -> Vec<DefaultHeader> {
    let h = |name: &str, value: &str, locked| DefaultHeader {
        name: name.into(),
        value: value.into(),
        locked,
    };
    let mut v = vec![];
    match body {
        Body::None => {}
        _ => {
            let (ct, locked) = match body {
                Body::Raw { kind, .. } => (kind.content_type().to_string(), false),
                Body::UrlEncoded { .. } => ("application/x-www-form-urlencoded".into(), false),
                Body::Graphql { .. } => ("application/json".into(), false),
                Body::Binary { .. } => ("application/octet-stream".into(), false),
                _ => (format!("multipart/form-data; boundary={CALCULATED}"), true),
            };
            v.push(h("Content-Type", &ct, locked));
            v.push(h("Content-Length", CALCULATED, true));
        }
    }
    v.push(h("Host", CALCULATED, true));
    v.push(h(
        "User-Agent",
        concat!("PulseRequest/", env!("CARGO_PKG_VERSION")),
        false,
    ));
    v.push(h("Accept", "*/*", false));
    v.push(h("Connection", "keep-alive", false));
    v.push(h("Cache-Control", "no-cache", false));
    v
}

/// Defaults that are actually sent: not locked, not switched off, not overridden by an enabled user header.
pub fn applied_defaults(req: &Request) -> Vec<(String, String)> {
    default_headers(&req.body)
        .into_iter()
        .filter(|d| {
            !d.locked
                && !req
                    .disabled_defaults
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&d.name))
                && !req
                    .headers
                    .iter()
                    .any(|h| h.enabled && h.key.eq_ignore_ascii_case(&d.name))
        })
        .map(|d| (d.name, d.value))
        .collect()
}
