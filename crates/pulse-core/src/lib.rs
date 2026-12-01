//! PulseRequest core engine. UI-agnostic so a Tauri shell can depend on it.

pub mod http;
pub mod model;
pub mod oauth;
pub mod openapi;
pub mod postman;
pub mod storage;
pub mod vars;
pub mod vault;

pub use http::{
    applied_defaults, client, client_with_proxy, default_headers, execute, Client, DefaultHeader,
};
pub use model::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid URL: {0}")]
    Url(String),
    #[error("http error: {}", http_detail(.0))]
    Http(#[from] reqwest::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("openapi error: {0}")]
    OpenApi(String),
    /// A file outside the workspace folder; the UI asks before sending it.
    #[error("OUTSIDE:{0}")]
    Outside(String),
    #[error("oauth error: {0}")]
    OAuth(String),
    #[error("{0}")]
    Vault(String),
}

/// reqwest's own Display stops at "error sending request"; append the whole cause chain
/// (DNS, TLS, refused, ...) and a short hint so the user can see why it failed.
fn http_detail(e: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut out = e.to_string();
    let mut chain = String::new();
    let mut src = e.source();
    while let Some(s) = src {
        chain.push_str(&s.to_string().to_lowercase());
        chain.push(' ');
        out.push_str(&format!("\n  caused by: {s}"));
        src = s.source();
    }
    let hint = if e.is_timeout() {
        "Timeout: server did not answer in time."
    } else if chain.contains("certificate")
        || chain.contains("tls")
        || chain.contains("ssl")
        || chain.contains("handshake")
    {
        "TLS/certificate problem: a corporate proxy or antivirus may re-sign HTTPS with its own CA that is not trusted."
    } else if chain.contains("dns")
        || chain.contains("resolve")
        || chain.contains("no such host")
        || chain.contains("os error 11001")
    {
        "DNS: host name could not be resolved. Check the URL and your network."
    } else if chain.contains("refused") || chain.contains("10061") {
        "Connection refused: nothing is listening on that host/port."
    } else if chain.contains("proxy") {
        "Proxy problem: check the proxy in Settings (empty = system proxy)."
    } else if e.is_connect() {
        "Could not connect: check network, firewall, VPN and proxy."
    } else {
        ""
    };
    if !hint.is_empty() {
        out.push_str(&format!("\n  hint: {hint}"));
    }
    out
}

pub type Result<T> = std::result::Result<T, Error>;
