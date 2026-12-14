//! Script engine: runs pre-request / after-response JavaScript with a Postman-style `pm.*` API.
//! QuickJS has no file or network access; scripts only see the state passed in `ScriptState`.

use pulse_core::{KeyValue, Request, Response};
use rquickjs::{Context, Ctx, Exception, Function, Runtime};
use rsa::{
    pkcs1::DecodeRsaPrivateKey,
    pkcs1v15::SigningKey,
    pkcs8::DecodePrivateKey,
    signature::{SignatureEncoding, Signer},
    PrivateKey,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.js");
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_RANDOM: usize = 1 << 20;

#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("script error: {0}")]
    Script(String),
    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogLine {
    pub level: String,
    pub message: String,
}

/// One `pm.test` result; a failed assertion records the message instead of aborting the script.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub error: String,
}

/// State a script can read and change. Pass `response` for after-response scripts.
#[derive(Debug, Clone, Default)]
pub struct ScriptState {
    pub environment: HashMap<String, String>,
    /// pm.globals (workspace-wide).
    pub globals: HashMap<String, String>,
    /// pm.collectionVariables (root scope of the collection).
    pub collection: HashMap<String, String>,
    /// Variables of all collection/folder scopes, read-only for pm.variables.
    pub scope: HashMap<String, String>,
    pub variables: HashMap<String, String>,
    pub url: String,
    pub method: String,
    pub headers: Vec<KeyValue>,
    /// Query parameters of the request (incl. disabled ones; scripts may change them).
    pub params: Vec<KeyValue>,
    pub response: Option<Response>,
}

impl ScriptState {
    pub fn new(req: &Request, environment: HashMap<String, String>) -> Self {
        Self {
            environment,
            globals: HashMap::new(),
            collection: HashMap::new(),
            scope: HashMap::new(),
            variables: HashMap::new(),
            url: req.url.clone(),
            method: req.method.as_str().to_string(),
            headers: req.headers.clone(),
            params: req.params.clone(),
            response: None,
        }
    }

    /// Copies the script's header, param and URL changes back onto the request.
    pub fn apply_to(&self, req: &mut Request) {
        req.url = self.url.clone();
        req.headers = self.headers.clone();
        req.params = self.params.clone();
    }
}

#[derive(Debug, Clone)]
pub struct ScriptOutput {
    pub state: ScriptState,
    pub logs: Vec<LogLine>,
    pub tests: Vec<TestResult>,
}

#[derive(Deserialize)]
struct Hdr {
    key: String,
    value: String,
}

#[derive(Deserialize)]
struct Prm {
    key: String,
    value: String,
    #[serde(default)]
    disabled: bool,
}

#[derive(Deserialize)]
struct Out {
    environment: HashMap<String, String>,
    globals: HashMap<String, String>,
    collection: HashMap<String, String>,
    variables: HashMap<String, String>,
    headers: Vec<Hdr>,
    params: Vec<Prm>,
    url: String,
    logs: Vec<LogLine>,
    tests: Vec<TestResult>,
}

fn throw<T>(ctx: &Ctx<'_>, msg: impl AsRef<str>) -> rquickjs::Result<T> {
    Err(Exception::throw_message(ctx, msg.as_ref()))
}

fn random(ctx: &Ctx<'_>, n: usize) -> rquickjs::Result<Vec<u8>> {
    if n > MAX_RANDOM {
        return throw(ctx, "random length too large");
    }
    let mut b = vec![0u8; n];
    if getrandom::fill(&mut b).is_err() {
        return throw(ctx, "no OS randomness");
    }
    Ok(b)
}

fn rsa_sign(pem: &str, data: &str) -> Result<String, String> {
    use base64::Engine;
    // Keys pasted/saved by Windows tools may carry NUL padding, a BOM or stray CRs.
    let pem = pem.replace(['\0', '\r'], "");
    let pem = pem.trim_start_matches('\u{feff}').trim();
    let Some(rest) = pem.trim_start_matches('-').strip_prefix("BEGIN ") else {
        let head: String = pem.chars().take(20).collect();
        return Err(format!(
            "key is not PEM text (starts with '{head}'); a file variable must have type \"file\" and be enabled"
        ));
    };
    // Be lenient about hand-edited files: any number of dashes around BEGIN/END, odd line widths.
    let label = rest.lines().next().unwrap_or("").trim_matches('-').trim();
    let body: String = rest
        .lines()
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with('-'))
        .flat_map(|l| l.split_whitespace())
        .collect();
    let wrapped: Vec<&str> = body
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    let pem = format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        wrapped.join("\n")
    );
    let pem = pem.as_str();
    let key = PrivateKey::from_pkcs8_pem(pem)
        .or_else(|_| PrivateKey::from_pkcs1_pem(pem))
        .map_err(|e| format!("invalid RSA private key (PKCS#8 or PKCS#1 PEM expected): {e}"))?;
    let sig = SigningKey::<Sha256>::new(key).sign(data.as_bytes());
    Ok(base64::engine::general_purpose::STANDARD.encode(sig.to_bytes()))
}

fn install_native(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    use base64::Engine;
    let n = rquickjs::Object::new(ctx.clone())?;
    n.set(
        "randomHex",
        Function::new(ctx.clone(), |c: Ctx<'_>, len: usize| {
            Ok::<_, rquickjs::Error>(
                random(&c, len)?
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>(),
            )
        })?,
    )?;
    n.set(
        "randomBytes",
        Function::new(ctx.clone(), |c: Ctx<'_>, len: usize| random(&c, len))?,
    )?;
    n.set(
        "sha256",
        Function::new(ctx.clone(), |s: String| {
            Sha256::digest(s)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        })?,
    )?;
    n.set(
        "sha256Base64",
        Function::new(ctx.clone(), |s: String| {
            base64::engine::general_purpose::STANDARD.encode(Sha256::digest(s))
        })?,
    )?;
    n.set(
        "base64",
        Function::new(ctx.clone(), |s: String| {
            base64::engine::general_purpose::STANDARD.encode(s)
        })?,
    )?;
    n.set(
        "rsaSignSha256",
        Function::new(
            ctx.clone(),
            |c: Ctx<'_>, pem: String, data: String| match rsa_sign(&pem, &data) {
                Ok(s) => Ok(s),
                Err(e) => throw(&c, e),
            },
        )?,
    )?;
    ctx.globals().set("__native", n)
}

fn js_err(ctx: &Ctx<'_>, e: rquickjs::Error) -> ScriptError {
    ScriptError::Script(rquickjs::CaughtError::from_error(ctx, e).to_string())
}

/// Runs `script` against `state`. Fails on JS exceptions, timeout (5 s) or memory limit (64 MiB).
pub fn run(script: &str, state: ScriptState) -> Result<ScriptOutput, ScriptError> {
    let internal = |e: rquickjs::Error| ScriptError::Internal(e.to_string());
    let rt = Runtime::new().map_err(internal)?;
    rt.set_memory_limit(MEMORY_LIMIT);
    let deadline = Instant::now() + TIMEOUT;
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() > deadline)));
    let context = Context::full(&rt).map_err(internal)?;

    let init = serde_json::json!({
        "environment": state.environment,
        "globals": state.globals,
        "collection": state.collection,
        "scope": state.scope,
        "variables": state.variables,
        "url": state.url,
        "method": state.method,
        "headers": state.headers.iter().map(|h| serde_json::json!({"key": h.key, "value": h.value})).collect::<Vec<_>>(),
        "params": state.params.iter().map(|p| serde_json::json!({"key": p.key, "value": p.value, "disabled": !p.enabled})).collect::<Vec<_>>(),
        "response": state.response.as_ref().map(|r| serde_json::json!({
            "status": r.status, "status_text": r.status_text, "headers": r.headers,
            "body": r.text(), "time_ms": r.time_ms as u64,
        })),
    })
    .to_string();

    let out: String = context.with(|ctx| {
        install_native(&ctx).map_err(|e| js_err(&ctx, e))?;
        ctx.globals()
            .set("__init", init)
            .map_err(|e| js_err(&ctx, e))?;
        ctx.eval::<(), _>(PRELUDE).map_err(|e| js_err(&ctx, e))?;
        // Run the user script in a function scope so its locals can't touch the prelude.
        let wrapped = format!("(function(pm, console){{\n{script}\n}})(pm, console);");
        ctx.eval::<(), _>(wrapped).map_err(|e| js_err(&ctx, e))?;
        ctx.eval::<String, _>("__state()")
            .map_err(|e| js_err(&ctx, e))
    })?;

    let o: Out = serde_json::from_str(&out).map_err(|e| ScriptError::Internal(e.to_string()))?;
    Ok(ScriptOutput {
        state: ScriptState {
            environment: o.environment,
            globals: o.globals,
            collection: o.collection,
            scope: state.scope,
            variables: o.variables,
            url: o.url,
            method: state.method,
            headers: o
                .headers
                .into_iter()
                .map(|h| KeyValue::new(h.key, h.value))
                .collect(),
            params: o
                .params
                .into_iter()
                .map(|p| {
                    let mut k = KeyValue::new(p.key, p.value);
                    k.enabled = !p.disabled;
                    k
                })
                .collect(),
            response: state.response,
        },
        logs: o.logs,
        tests: o.tests,
    })
}

#[cfg(test)]
mod tests;
