//! Tauri shell: thin IPC layer over pulse-core (HTTP, storage) and pulse-script.
mod secrets;
use pulse_core::{
    inherit_from, storage, vars, Client, Collection, Environment, Item, KeyValue, Request, Scope,
};
use pulse_script::{LogLine, ScriptState, TestResult};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};
use tokio::task::AbortHandle;

struct App {
    client: Mutex<Client>,
    proxy: Mutex<String>,
    /// OAuth2 access tokens, memory only.
    tokens: pulse_core::oauth::TokenCache,
    dir: PathBuf,
    running: Mutex<HashMap<String, AbortHandle>>,
    /// Last saved collection, so single-request saves need no full tree from the UI.
    mirror: Mutex<Option<Collection>>,
    /// Set once the workspace password was entered; secrets are encrypted on disk while present.
    vault: Mutex<Option<pulse_core::vault::Vault>>,
}

#[derive(Serialize)]
struct Workspace {
    path: String,
    collection: Collection,
    environments: Vec<Environment>,
}

#[derive(Serialize)]
struct SendResult {
    status: u16,
    status_text: String,
    headers: Vec<(String, String)>,
    body: String,
    size: usize,
    time_ms: u64,
    logs: Vec<LogLine>,
    tests: Vec<TestResult>,
    /// What was sent (variables resolved), for the console.
    sent: Sent,
    /// Environment after the scripts ran (pm.environment.set persists here).
    environment: HashMap<String, String>,
    /// pm.globals / pm.collectionVariables after the scripts ran.
    globals: HashMap<String, String>,
    collection_variables: HashMap<String, String>,
}

#[derive(Serialize)]
struct Sent {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: String,
}

/// Request as the console shows it: variables resolved, enabled params appended, body as text.
fn sent(req: &Request, vars: &HashMap<String, String>) -> Sent {
    use pulse_core::{Body, FormValue};
    let r = vars::resolve(req, vars);
    let mut url = r.url.clone();
    let q: Vec<_> = r.params.iter().filter(|p| p.enabled).collect();
    if !q.is_empty() {
        let join = if url.contains('?') { '&' } else { '?' };
        let q: Vec<_> = q.iter().map(|p| format!("{}={}", p.key, p.value)).collect();
        url = format!("{url}{join}{}", q.join("&"));
    }
    let pairs = |f: &[KeyValue]| {
        f.iter()
            .filter(|f| f.enabled)
            .map(|f| format!("{}={}", f.key, f.value))
            .collect::<Vec<_>>()
    };
    let body = match &r.body {
        Body::None => String::new(),
        Body::Raw { content, .. } => content.clone(),
        Body::UrlEncoded { fields } => pairs(fields).join("&"),
        Body::FormData { fields } => fields
            .iter()
            .filter(|f| f.enabled)
            .map(|f| match &f.value {
                FormValue::Text(t) => format!("{}: {t}", f.key),
                FormValue::File(p) => format!("{}: <Datei {}>", f.key, p.display()),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Body::Binary { path } => format!("<Datei {}>", path.display()),
        Body::Graphql { query, variables } => format!("{query}\n{variables}"),
    };
    Sent {
        method: r.method.as_str().into(),
        url,
        headers: r
            .headers
            .iter()
            .filter(|h| h.enabled)
            .map(|h| (h.key.clone(), h.value.clone()))
            .chain(pulse_core::applied_defaults(&r))
            .collect(),
        body,
    }
}

#[tauri::command]
fn load_workspace(app: State<'_, App>) -> Result<Workspace, String> {
    let dir = &app.dir;
    let vault = app.vault.lock().unwrap();
    if vault.is_none() && pulse_core::vault::exists(dir) {
        return Err("locked".into());
    }
    let (collection, environments) = match storage::load_collection(dir) {
        Ok(mut c) => (
            {
                if let Some(v) = vault.as_ref() {
                    v.open_collection(&mut c);
                }
                c
            },
            {
                let mut e = storage::load_environments(dir).map_err(|e| e.to_string())?;
                secrets::fill(dir, &mut e, vault.as_ref());
                e
            },
        ),
        Err(_) if !dir.join("collection.json").exists() => {
            let (c, e) = (
                Collection {
                    name: "Collection".into(),
                    scope: Scope::default(),
                    items: vec![],
                },
                vec![],
            );
            storage::save_collection(dir, &c).map_err(|e| e.to_string())?;
            storage::save_environments(dir, &e).map_err(|e| e.to_string())?;
            (c, e)
        }
        Err(e) => return Err(e.to_string()),
    };
    *app.mirror.lock().unwrap() = Some(collection.clone());
    Ok(Workspace {
        path: dir.display().to_string(),
        collection,
        environments,
    })
}

#[derive(Serialize)]
struct Imported {
    collection: Collection,
    environment: Option<Environment>,
}

#[tauri::command]
fn import_spec(text: String) -> Result<Imported, String> {
    // Postman collections and OpenAPI specs are told apart by their shape.
    if let Ok(p) = pulse_core::postman::import(&text) {
        return Ok(Imported {
            collection: p.collection,
            environment: p.environment,
        });
    }
    let i = pulse_core::openapi::import(&text).map_err(|e| e.to_string())?;
    Ok(Imported {
        collection: i.collection,
        environment: Some(i.environment),
    })
}

#[tauri::command]
fn export_openapi(
    collection: Collection,
    base_url: Option<String>,
    yaml: bool,
) -> Result<String, String> {
    pulse_core::openapi::export_string(&collection, base_url.as_deref(), yaml)
        .map_err(|e| e.to_string())
}

/// A `.pulse.json` bundle. Without a password credentials (auth, secret variables) are removed;
/// with one they are kept, encrypted with a key derived from it.
#[tauri::command]
fn bundle_export(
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
fn bundle_import(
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

/// Native "save as" dialog + write; WebView2 ignores blob-URL downloads. Returns the chosen path (None = cancelled).
#[tauri::command]
async fn save_file(
    app: tauri::AppHandle,
    name: String,
    text: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// Native "open" dialog for file variables and form-data files. Returns the path (None = cancelled).
#[tauri::command]
async fn pick_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app.dialog().file().blocking_pick_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
fn clear_cookies(app: State<'_, App>) {
    let proxy = app.proxy.lock().unwrap().clone();
    *app.client.lock().unwrap() =
        pulse_core::client_with_proxy(&proxy).unwrap_or_else(|_| pulse_core::client());
}

/// Empty = system/env proxy. Rebuilding the client also empties the cookie jar.
#[tauri::command]
fn set_proxy(app: State<'_, App>, url: String) -> Result<(), String> {
    let c = pulse_core::client_with_proxy(&url).map_err(|e| e.to_string())?;
    *app.client.lock().unwrap() = c;
    *app.proxy.lock().unwrap() = url;
    Ok(())
}

/// Writes the collection, with credentials encrypted when a password is set.
fn write_collection(app: &App, c: &Collection) -> Result<(), String> {
    let vault = app.vault.lock().unwrap();
    let r = match vault.as_ref() {
        Some(v) => storage::save_collection(&app.dir, &v.seal_collection(c)),
        None => storage::save_collection(&app.dir, c),
    };
    r.map_err(|e| e.to_string())
}

/// The vault's random key from the OS keychain (Windows Credential Manager); created if asked.
fn keychain_key(dir: &std::path::Path, create: bool) -> Result<[u8; 32], String> {
    let e = keyring::Entry::new("PulseRequest", &format!("vault-key|{}", dir.display()))
        .map_err(|e| format!("Schlüsselbund: {e}"))?;
    match e.get_password() {
        Ok(p) => {
            use base64::{engine::general_purpose::STANDARD as B64, Engine};
            B64.decode(p)
                .ok()
                .and_then(|b| <[u8; 32]>::try_from(b).ok())
                .ok_or_else(|| "Schlüsselbund: ungültiger Schlüssel".to_string())
        }
        Err(keyring::Error::NoEntry) if create => {
            use base64::{engine::general_purpose::STANDARD as B64, Engine};
            let k = pulse_core::vault::random_key().map_err(|e| e.to_string())?;
            e.set_password(&B64.encode(k))
                .map_err(|e| format!("Schlüsselbund: {e}"))?;
            Ok(k)
        }
        Err(keyring::Error::NoEntry) => Err(
            "Der Schlüssel im Windows-Schlüsselspeicher fehlt (anderer Benutzer oder Rechner?). Die verschlüsselten Zugangsdaten sind ohne ihn nicht lesbar."
                .into(),
        ),
        Err(e) => Err(format!("Schlüsselbund: {e}")),
    }
}

/// "none" (nothing protected yet), "locked" (master password needed) or "unlocked".
/// A keychain vault is unlocked here without a prompt.
#[tauri::command]
fn vault_status(app: State<'_, App>) -> Result<&'static str, String> {
    let mut vault = app.vault.lock().unwrap();
    if vault.is_some() {
        return Ok("unlocked");
    }
    if !pulse_core::vault::exists(&app.dir) {
        return Ok("none");
    }
    if !pulse_core::vault::is_keychain(&app.dir) {
        return Ok("locked");
    }
    let k = keychain_key(&app.dir, false)?;
    *vault =
        Some(pulse_core::vault::Vault::unlock_with_key(&app.dir, &k).map_err(|e| e.to_string())?);
    Ok("unlocked")
}

/// "keychain", "password" or "none".
#[tauri::command]
fn vault_mode(app: State<'_, App>) -> &'static str {
    match (
        pulse_core::vault::exists(&app.dir),
        pulse_core::vault::is_keychain(&app.dir),
    ) {
        (false, _) => "none",
        (true, true) => "keychain",
        (true, false) => "password",
    }
}

#[tauri::command]
fn vault_unlock(app: State<'_, App>, password: String) -> Result<(), String> {
    let v = pulse_core::vault::Vault::unlock(&app.dir, &password).map_err(|e| e.to_string())?;
    *app.vault.lock().unwrap() = Some(v);
    Ok(())
}

/// Replaces the vault (none, keychain or password) and re-saves the workspace with the new
/// key, so existing credentials are re-encrypted. `make` runs after everything was read.
fn rekey(
    app: &App,
    make: impl FnOnce() -> Result<pulse_core::vault::Vault, String>,
) -> Result<(), String> {
    let mut guard = app.vault.lock().unwrap();
    // Read everything (secrets from the keychain, or decrypted with the current vault) first.
    let old = storage::load_collection(&app.dir).ok().map(|mut c| {
        let mut e = storage::load_environments(&app.dir).unwrap_or_default();
        if let Some(v) = guard.as_ref() {
            v.open_collection(&mut c);
        }
        secrets::fill(&app.dir, &mut e, guard.as_ref());
        (c, e)
    });
    let v = make()?;
    if let Some((c, e)) = old {
        storage::save_collection(&app.dir, &v.seal_collection(&c)).map_err(|e| e.to_string())?;
        storage::save_environments(&app.dir, &v.seal_environments(&e))
            .map_err(|e| e.to_string())?;
    }
    *guard = Some(v);
    Ok(())
}

/// Sets a master password (first time, or switching from the keychain key).
#[tauri::command]
fn vault_enable(app: State<'_, App>, password: String) -> Result<(), String> {
    if password.is_empty() {
        return Err("empty password".into());
    }
    if pulse_core::vault::exists(&app.dir) && !pulse_core::vault::is_keychain(&app.dir) {
        return Err("password already set".into());
    }
    rekey(&app, || {
        pulse_core::vault::Vault::create(&app.dir, &password).map_err(|e| e.to_string())
    })
}

/// Protects the credentials with a random key in the OS keychain: no password prompt.
/// Used for the first start and when switching away from a master password (must be unlocked).
#[tauri::command]
fn vault_use_keychain(app: State<'_, App>) -> Result<(), String> {
    if pulse_core::vault::is_keychain(&app.dir) {
        return Ok(());
    }
    if pulse_core::vault::exists(&app.dir) && app.vault.lock().unwrap().is_none() {
        return Err("locked".into());
    }
    rekey(&app, || {
        let k = keychain_key(&app.dir, true)?;
        pulse_core::vault::Vault::create_with_key(&app.dir, &k).map_err(|e| e.to_string())
    })
}

#[tauri::command]
fn save_collection(app: State<'_, App>, collection: Collection) -> Result<(), String> {
    let mut mirror = app.mirror.lock().unwrap();
    write_collection(&app, &collection)?;
    *mirror = Some(collection);
    Ok(())
}

/// Saves one edited request; only its file (and a rename) is touched on disk.
#[tauri::command]
fn save_request(app: State<'_, App>, path: Vec<usize>, request: Request) -> Result<(), String> {
    let mut guard = app.mirror.lock().unwrap();
    let c = guard.as_mut().ok_or("workspace not loaded")?;
    let mut items = &mut c.items;
    for (n, i) in path.iter().enumerate() {
        let last = n + 1 == path.len();
        match items.get_mut(*i) {
            Some(Item::Request(r)) if last => {
                *r = request;
                return write_collection(&app, c);
            }
            Some(Item::Folder { items: sub, .. }) if !last => items = sub,
            _ => break,
        }
    }
    Err("request path out of date".into())
}

#[tauri::command]
fn save_environments(app: State<'_, App>, environments: Vec<Environment>) -> Result<(), String> {
    let safe = secrets::store(&app.dir, &environments, app.vault.lock().unwrap().as_ref())?;
    storage::save_environments(&app.dir, &safe).map_err(|e| e.to_string())
}

/// Runs one script off the async runtime (QuickJS is synchronous).
async fn script(
    code: String,
    state: ScriptState,
    what: &str,
) -> Result<pulse_script::ScriptOutput, String> {
    tauri::async_runtime::spawn_blocking(move || pulse_script::run(&code, state))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{what}: {e}"))
}

/// `{{name}}` in script source is replaced by the variable's value (text substitution, so use it inside quotes: `"{{baseUrl}}"`).
fn script_vars_in(
    code: &str,
    globals: &HashMap<String, String>,
    scope: &HashMap<String, String>,
    collection: &HashMap<String, String>,
    environment: &HashMap<String, String>,
    local: &HashMap<String, String>,
) -> String {
    let mut all = globals.clone();
    all.extend(
        [scope, collection, environment, local]
            .into_iter()
            .flat_map(|m| m.clone()),
    );
    vars::substitute(code, &all)
}

/// Collection/folder scripts, then the request's own: pre-request -> HTTP -> after-response.
async fn flow(
    client: Client,
    tokens: pulse_core::oauth::TokenCache,
    mut req: Request,
    env: Vec<KeyValue>,
    globals: Vec<KeyValue>,
    scopes: Vec<Scope>,
) -> Result<SendResult, String> {
    let inherited = inherit_from(&mut req, &scopes);
    let mut environment = vars::from_environment(&Environment {
        name: String::new(),
        variables: env,
    });
    let as_map = |v: &[KeyValue]| {
        vars::from_environment(&Environment {
            name: String::new(),
            variables: v.to_vec(),
        })
    };
    let mut globals = as_map(&globals);
    // Root scope = pm.collectionVariables; `inherited.vars` (all scopes) feeds pm.variables.
    let mut collection = scopes
        .first()
        .map(|s| as_map(&s.variables))
        .unwrap_or_default();
    let mut script_vars = HashMap::new();
    let mut logs = vec![];
    let mut tests = vec![];

    let pre = [inherited.pre, vec![req.pre_script.clone()]].concat();
    for code in pre.into_iter().filter(|c| !c.trim().is_empty()) {
        let code = script_vars_in(
            &code,
            &globals,
            &inherited.vars,
            &collection,
            &environment,
            &script_vars,
        );
        let mut state = ScriptState::new(&req, environment.clone());
        state.variables = script_vars;
        state.globals = globals;
        state.collection = collection;
        state.scope = inherited.vars.clone();
        let out = script(code, state, "Pre-request script").await?;
        out.state.apply_to(&mut req);
        environment = out.state.environment;
        globals = out.state.globals;
        collection = out.state.collection;
        script_vars = out.state.variables;
        logs.extend(out.logs);
        tests.extend(out.tests);
    }

    let mut all: HashMap<String, String> = globals.clone();
    all.extend(inherited.vars.clone());
    all.extend(collection.clone());
    all.extend(environment.clone());
    all.extend(script_vars.clone());
    req.auth = pulse_core::oauth::resolve(&client, &req.auth, &all, &tokens)
        .await
        .map_err(|e| e.to_string())?;
    let sent = sent(&req, &all);
    let resp = pulse_core::execute(&client, &req, &all)
        .await
        .map_err(|e| e.to_string())?;

    let post = [inherited.post, vec![req.post_script.clone()]].concat();
    for code in post.into_iter().filter(|c| !c.trim().is_empty()) {
        let code = script_vars_in(
            &code,
            &globals,
            &inherited.vars,
            &collection,
            &environment,
            &script_vars,
        );
        let mut state = ScriptState::new(&req, environment);
        state.variables = script_vars.clone();
        state.globals = globals;
        state.collection = collection;
        state.scope = inherited.vars.clone();
        state.response = Some(resp.clone());
        let out = script(code, state, "After-response script").await?;
        environment = out.state.environment;
        globals = out.state.globals;
        collection = out.state.collection;
        logs.extend(out.logs);
        tests.extend(out.tests);
    }

    Ok(SendResult {
        status: resp.status,
        status_text: resp.status_text.clone(),
        headers: resp.headers.clone(),
        size: resp.size(),
        body: resp.text(),
        time_ms: resp.time_ms as u64,
        logs,
        tests,
        sent,
        environment,
        globals,
        collection_variables: collection,
    })
}

#[tauri::command]
async fn send_request(
    app: State<'_, App>,
    id: String,
    request: Request,
    mut environment: Vec<KeyValue>,
    mut globals: Vec<KeyValue>,
    scopes: Vec<Scope>,
) -> Result<SendResult, String> {
    secrets::read_files(&app.dir, &mut environment)?;
    secrets::read_files(&app.dir, &mut globals)?;
    let task = tauri::async_runtime::spawn(flow(
        app.client.lock().unwrap().clone(),
        app.tokens.clone(),
        request,
        environment,
        globals,
        scopes,
    ));
    app.running
        .lock()
        .unwrap()
        .insert(id.clone(), task.inner().abort_handle());
    let res = task.await;
    app.running.lock().unwrap().remove(&id);
    res.map_err(|_| "Abgebrochen".to_string())?
}

fn open_browser(url: &str) -> std::io::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut c = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    c.spawn().map(|_| ())
}

/// "Get token" for the OAuth authorization-code grant: opens the browser, waits for the loopback
/// redirect and caches the token for later requests.
#[tauri::command]
async fn oauth_authorize(
    app: State<'_, App>,
    auth: pulse_core::Auth,
    environment: Vec<KeyValue>,
    globals: Vec<KeyValue>,
    scopes: Vec<Scope>,
) -> Result<(), String> {
    let as_map = |v: &[KeyValue]| {
        vars::from_environment(&Environment {
            name: String::new(),
            variables: v.to_vec(),
        })
    };
    let mut all = as_map(&globals);
    for s in &scopes {
        all.extend(as_map(&s.variables));
    }
    all.extend(as_map(&environment));
    let p = pulse_core::oauth::authorize_start(&auth, &all).map_err(|e| e.to_string())?;
    let listener = tokio::net::TcpListener::bind(&p.listen)
        .await
        .map_err(|e| format!("cannot listen on {} for the redirect: {e}", p.listen))?;
    open_browser(&p.url).map_err(|e| format!("cannot open the browser: {e}"))?;
    let code = pulse_core::oauth::wait_for_code(&listener, &p)
        .await
        .map_err(|e| e.to_string())?;
    let client = app.client.lock().unwrap().clone();
    pulse_core::oauth::authorize_finish(&client, &auth, &all, &p, &code, &app.tokens)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_request(app: State<'_, App>, id: String) {
    if let Some(h) = app.running.lock().unwrap().remove(&id) {
        h.abort();
    }
}

/// Frontend is ready: show the main window and drop the splash window.
#[tauri::command]
fn app_ready(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
    }
    if let Some(w) = app.get_webview_window("splash") {
        let _ = w.close();
    }
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &t)?;
        } else {
            std::fs::copy(e.path(), t)?;
        }
    }
    Ok(())
}

/// Identifier changed from dev.pulserequest.desktop to de.kurim.pulserequest: copy the old data
/// (workspace in %APPDATA%, WebView/localStorage in %LOCALAPPDATA%) once. The old folders stay.
/// Must run before the WebView starts, hence before the Tauri builder.
fn migrate_identifier() {
    for var in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from) else {
            continue;
        };
        let (old, new) = (
            base.join("dev.pulserequest.desktop"),
            base.join("de.kurim.pulserequest"),
        );
        if old.exists() && !new.exists() {
            let _ = copy_dir(&old, &new);
        }
    }
}

pub fn run() {
    #[cfg(windows)]
    migrate_identifier();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        // Position/size/maximized of the main window only. Not VISIBLE (app_ready shows it after load),
        // not DECORATIONS (custom title bar), never the splash.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .with_denylist(&["splash"])
                .build(),
        )
        .setup(|app| {
            // PULSE_WORKSPACE lets you point the app at a git checkout of a collection.
            let data = app.path().app_data_dir()?;
            // The identifier used to end in `.app`; move the old workspace over once.
            let old = data
                .with_file_name("dev.pulserequest.app")
                .join("workspace");
            if !data.join("workspace").exists() && old.exists() {
                std::fs::create_dir_all(&data)?;
                let _ = std::fs::rename(&old, data.join("workspace"));
            }
            let dir = std::env::var_os("PULSE_WORKSPACE")
                .map(PathBuf::from)
                .unwrap_or(data.join("workspace"));
            app.manage(App {
                client: Mutex::new(pulse_core::client()),
                proxy: Mutex::default(),
                tokens: Default::default(),
                dir,
                running: Mutex::default(),
                mirror: Mutex::default(),
                vault: Mutex::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_ready,
            load_workspace,
            vault_status,
            vault_mode,
            vault_unlock,
            vault_enable,
            vault_use_keychain,
            bundle_export,
            bundle_import,
            save_collection,
            save_request,
            save_environments,
            import_spec,
            export_openapi,
            save_file,
            pick_file,
            clear_cookies,
            set_proxy,
            oauth_authorize,
            send_request,
            cancel_request,
            default_headers
        ])
        .run(tauri::generate_context!())
        .expect("error while running PulseRequest");
}

/// Auto-generated headers for the Headers tab.
#[tauri::command]
fn default_headers(body: pulse_core::Body) -> Vec<pulse_core::DefaultHeader> {
    pulse_core::default_headers(&body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::Method;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn script_source_gets_variables() {
        let m = |k: &str, v: &str| HashMap::from([(k.to_string(), v.to_string())]);
        let e = m("base", "https://h");
        let out = script_vars_in(
            "var u = \"{{base}}/x\"; \"{{nope}}\"",
            &m("base", "g"),
            &HashMap::new(),
            &HashMap::new(),
            &e,
            &HashMap::new(),
        );
        assert_eq!(out, "var u = \"https://h/x\"; \"{{nope}}\"");
    }

    #[tokio::test]
    async fn scripts_wrap_the_request() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0; 4096];
            let n = s.read(&mut buf).await.unwrap();
            let head = String::from_utf8_lossy(&buf[..n]).to_lowercase();
            let body = format!(
                "{{\"got\":{}}}",
                head.contains("x-a: from-env") && head.contains("authorization: bearer tok")
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).await.unwrap();
        });
        let mut req = Request::new("t", Method::Get, format!("http://127.0.0.1:{port}/"));
        req.pre_script = "pm.request.headers.set('X-A', pm.environment.get('a'));".into();
        req.post_script = "pm.environment.set('seen', String(pm.response.json().got));".into();
        let scopes = vec![Scope {
            auth: pulse_core::Auth::Bearer {
                token: "tok".into(),
            },
            pre_script: "pm.environment.set('order', 'collection');".into(),
            ..Scope::default()
        }];
        req.auth = pulse_core::Auth::Inherit;
        let out = flow(
            Client::new(),
            Default::default(),
            req,
            vec![KeyValue::new("a", "from-env")],
            vec![KeyValue::new("g", "glob")],
            scopes,
        )
        .await
        .unwrap();
        server.await.unwrap();
        assert_eq!(out.status, 200);
        assert_eq!(out.environment["seen"], "true");
        assert_eq!(out.environment["order"], "collection");
    }
}
