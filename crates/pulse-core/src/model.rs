use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl Method {
    pub fn as_str(&self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
            Method::Head => "HEAD",
            Method::Options => "OPTIONS",
        }
    }
}

fn yes() -> bool {
    true
}

/// Table row used for params, headers, form bodies and environment variables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Only used by environment variables; everything else stays `Text`.
    #[serde(default, skip_serializing_if = "VarKind::is_text")]
    pub kind: VarKind,
}

/// `File`: `value` is a path whose content is read when a request is sent.
/// `Secret`: `value` lives in the OS keychain, never in the workspace files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarKind {
    #[default]
    Text,
    File,
    Secret,
}

impl VarKind {
    fn is_text(&self) -> bool {
        *self == VarKind::Text
    }
}

impl KeyValue {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
            description: String::new(),
            kind: VarKind::Text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum FormValue {
    Text(String),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormField {
    pub key: String,
    pub value: FormValue,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RawKind {
    Text,
    Json,
    Xml,
}

impl RawKind {
    pub fn content_type(&self) -> &'static str {
        match self {
            RawKind::Text => "text/plain",
            RawKind::Json => "application/json",
            RawKind::Xml => "application/xml",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    #[default]
    None,
    FormData {
        fields: Vec<FormField>,
    },
    UrlEncoded {
        fields: Vec<KeyValue>,
    },
    Raw {
        kind: RawKind,
        content: String,
    },
    Binary {
        path: PathBuf,
    },
    Graphql {
        query: String,
        #[serde(default)]
        variables: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Auth {
    #[default]
    None,
    /// Use the nearest folder/collection auth that is not `Inherit`.
    Inherit,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        /// `true`: send as header, `false`: as query parameter.
        in_header: bool,
    },
    /// Fetches a token from `token_url` when a request is sent; sent as a Bearer token.
    #[serde(rename = "oauth2")]
    OAuth2 {
        grant: OAuthGrant,
        token_url: String,
        client_id: String,
        client_secret: String,
        scope: String,
        /// Only for the password grant.
        username: String,
        password: String,
        /// Authorization-code grant only: where the user logs in, and the loopback redirect URI.
        #[serde(default)]
        auth_url: String,
        #[serde(default)]
        redirect_uri: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OAuthGrant {
    ClientCredentials,
    Password,
    AuthorizationCode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub name: String,
    pub method: Method,
    pub url: String,
    #[serde(default)]
    pub params: Vec<KeyValue>,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub body: Body,
    #[serde(default)]
    pub auth: Auth,
    /// JavaScript run before sending.
    #[serde(default)]
    pub pre_script: String,
    /// JavaScript run after the response arrived.
    #[serde(default)]
    pub post_script: String,
    /// Free-text documentation (imported from OpenAPI / Postman).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Request timeout in seconds; `None` = 60 s default, `0` = no timeout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    /// Lowercase names of auto-generated default headers (see `http::default_headers`) the user switched off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_defaults: Vec<String>,
}

impl Request {
    pub fn new(name: impl Into<String>, method: Method, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            method,
            url: url.into(),
            params: vec![],
            headers: vec![],
            body: Body::None,
            auth: Auth::None,
            pre_script: String::new(),
            post_script: String::new(),
            description: String::new(),
            timeout_secs: None,
            disabled_defaults: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // shortcut: requests dominate the tree, boxing buys nothing
pub enum Item {
    Folder {
        name: String,
        items: Vec<Item>,
        #[serde(default)]
        scope: Scope,
    },
    Request(Request),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    pub items: Vec<Item>,
    #[serde(default)]
    pub scope: Scope,
}

/// Settings a collection or folder passes down to everything below it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default)]
    pub description: String,
    #[serde(default = "inherit")]
    pub auth: Auth,
    #[serde(default)]
    pub pre_script: String,
    #[serde(default)]
    pub post_script: String,
    /// Lower precedence than the active environment.
    #[serde(default)]
    pub variables: Vec<KeyValue>,
    /// Name of the environment to activate automatically when working below this node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
}

fn inherit() -> Auth {
    Auth::Inherit
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            description: String::new(),
            auth: Auth::Inherit,
            pre_script: String::new(),
            post_script: String::new(),
            variables: vec![],
            environment: None,
        }
    }
}

/// What a request inherits from its collection and folders.
#[derive(Debug, Default)]
pub struct Inherited {
    /// Scripts to run before the request's own one, outermost first.
    pub pre: Vec<String>,
    pub post: Vec<String>,
    pub vars: HashMap<String, String>,
}

/// Applies `scopes` (collection first, innermost folder last) to `req`: resolves
/// `Auth::Inherit` and collects inherited scripts and variables.
pub fn inherit_from(req: &mut Request, scopes: &[Scope]) -> Inherited {
    if req.auth == Auth::Inherit {
        req.auth = scopes
            .iter()
            .rev()
            .map(|s| &s.auth)
            .find(|a| **a != Auth::Inherit)
            .cloned()
            .unwrap_or_default();
    }
    let mut out = Inherited::default();
    for s in scopes {
        if !s.pre_script.trim().is_empty() {
            out.pre.push(s.pre_script.clone());
        }
        if !s.post_script.trim().is_empty() {
            out.post.push(s.post_script.clone());
        }
        out.vars.extend(
            s.variables
                .iter()
                .filter(|v| v.enabled)
                .map(|v| (v.key.clone(), v.value.clone())),
        );
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    pub variables: Vec<KeyValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The body was cut at [`MAX_BODY`] bytes.
    pub truncated: bool,
    pub time_ms: u128,
}

/// Larger responses are cut here so one big download cannot exhaust memory.
pub const MAX_BODY: usize = 20 * 1024 * 1024;

impl Response {
    pub fn size(&self) -> usize {
        self.body.len()
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}
