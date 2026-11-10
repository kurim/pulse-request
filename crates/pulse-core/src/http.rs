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

/// Resolves variables and sends the request. Pass a shared `Client` to reuse connections.
pub async fn execute(client: &Client, req: &Request, vars: &Vars) -> Result<Response> {
    let req = resolve(req, vars);
    let mut url = reqwest::Url::parse(&req.url).map_err(|e| Error::Url(e.to_string()))?;
    {
        let params: Vec<_> = req.params.iter().filter(|p| p.enabled).collect();
        if !params.is_empty() {
            let mut q = url.query_pairs_mut();
            for p in params {
                q.append_pair(&p.key, &p.value);
            }
        }
    }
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

    rb = match &req.body {
        Body::None => rb,
        Body::FormData { fields } => {
            let mut form = multipart::Form::new();
            for f in fields.iter().filter(|f| f.enabled) {
                form = match &f.value {
                    FormValue::Text(t) => form.text(f.key.clone(), t.clone()),
                    FormValue::File(p) => {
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
        Body::UrlEncoded { fields } => {
            let pairs: Vec<_> = fields
                .iter()
                .filter(|f| f.enabled)
                .map(|f| (&f.key, &f.value))
                .collect();
            rb.form(&pairs)
        }
        Body::Raw { kind, content } => rb
            .header_if_missing(&req, "content-type", kind.content_type())
            .body(content.clone()),
        Body::Binary { path } => rb.body(std::fs::read(path)?),
        Body::Graphql { query, variables } => {
            let vars = if variables.trim().is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_str(variables)?
            };
            rb.json(&serde_json::json!({ "query": query, "variables": vars }))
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
    let body = resp.bytes().await?.to_vec();
    Ok(Response {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        headers,
        body,
        time_ms: start.elapsed().as_millis(),
    })
}

/// Sets a default header only when the user has not set one themselves.
trait HeaderIfMissing: Sized {
    fn header_if_missing(self, req: &Request, name: &str, value: &str) -> Self;
}

impl HeaderIfMissing for reqwest::RequestBuilder {
    fn header_if_missing(self, req: &Request, name: &str, value: &str) -> Self {
        if req
            .headers
            .iter()
            .any(|h| h.enabled && h.key.eq_ignore_ascii_case(name))
        {
            self
        } else {
            self.header(name, value)
        }
    }
}
