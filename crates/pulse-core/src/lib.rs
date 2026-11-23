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
    #[error("http error: {0}")]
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

pub type Result<T> = std::result::Result<T, Error>;
