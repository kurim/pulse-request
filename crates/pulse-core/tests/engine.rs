use pulse_core::vars::Vars;
use pulse_core::*;
use std::collections::HashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// One-shot HTTP server: returns the raw request it received via the join handle.
async fn serve(response: &'static str) -> (String, tokio::task::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let mut got = String::new();
        loop {
            let n = s.read(&mut buf).await.unwrap();
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
            // header end + (small) body present
            if let Some(i) = got.find("\r\n\r\n") {
                let cl = got
                    .to_lowercase()
                    .split("content-length: ")
                    .nth(1)
                    .and_then(|x| x.split("\r\n").next()?.parse::<usize>().ok())
                    .unwrap_or(0);
                if got.len() >= i + 4 + cl {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        s.write_all(response.as_bytes()).await.unwrap();
        got
    });
    (format!("http://{addr}"), h)
}

const OK: &str =
    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nX-Test: yes\r\nConnection: close\r\n\r\nhello";

#[tokio::test]
async fn get_with_variables_and_params() {
    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Get, "{{base}}/users");
    req.params.push(KeyValue::new("q", "a b"));
    req.headers
        .push(KeyValue::new("Authorization", "Bearer {{token}}"));
    let vars: HashMap<_, _> = [("base".into(), base), ("token".into(), "abc".into())].into();
    let resp = execute(&Client::new(), &req, &vars, None).await.unwrap();
    assert_eq!((resp.status, resp.text().as_str()), (200, "hello"));
    assert!(resp
        .headers
        .iter()
        .any(|(k, v)| k == "x-test" && v == "yes"));
    let raw = h.await.unwrap().to_lowercase();
    assert!(raw.starts_with("get /users?q=a+b "), "{raw}");
    assert!(raw.contains("authorization: bearer abc"));
}

#[tokio::test]
async fn post_json_sets_content_type() {
    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Post, base);
    req.body = Body::Raw {
        kind: RawKind::Json,
        content: r#"{"a":1}"#.into(),
    };
    execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .unwrap();
    let raw = h.await.unwrap().to_lowercase();
    assert!(raw.starts_with("post / "));
    assert!(raw.contains("content-type: application/json"));
    assert!(raw.ends_with(r#"{"a":1}"#));
}

#[tokio::test]
async fn urlencoded_skips_disabled() {
    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Put, base);
    let mut off = KeyValue::new("skip", "me");
    off.enabled = false;
    req.body = Body::UrlEncoded {
        fields: vec![KeyValue::new("a", "1 2"), off],
    };
    execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .unwrap();
    assert!(h.await.unwrap().ends_with("a=1+2"));
}

#[tokio::test]
async fn invalid_url_errors() {
    let req = Request::new("t", Method::Get, "{{unset}}/x");
    assert!(matches!(
        execute(&Client::new(), &req, &HashMap::new(), None).await,
        Err(Error::Url(_))
    ));
}

#[test]
fn storage_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut login = Request::new("Login / v2", Method::Post, "{{base}}/login");
    login.body = Body::Graphql {
        query: "{ me }".into(),
        variables: "{}".into(),
    };
    let c = Collection {
        name: "Demo".into(),
        scope: Scope::default(),
        items: vec![
            Item::Folder {
                name: "Auth".into(),
                items: vec![Item::Request(login)],
                scope: Scope {
                    description: "Login flows".into(),
                    auth: Auth::Bearer {
                        token: "{{t}}".into(),
                    },
                    variables: vec![KeyValue::new("x", "1")],
                    ..Scope::default()
                },
            },
            Item::Request(Request::new("Get", Method::Get, "x")),
            Item::Request(Request::new("Get", Method::Delete, "y")), // slug collision
        ],
    };
    storage::save_collection(dir.path(), &c).unwrap();
    let mut loaded = storage::load_collection(dir.path()).unwrap();
    // order is alphabetical on disk: compare as sets of debug strings
    let key = |i: &Item| format!("{i:?}");
    let (mut a, mut b) = (c.items.clone(), std::mem::take(&mut loaded.items));
    a.sort_by_key(key);
    b.sort_by_key(key);
    assert_eq!(a, b);

    // re-saving a smaller collection removes stale files
    let small = Collection {
        name: "Demo".into(),
        items: vec![],
        scope: Scope::default(),
    };
    storage::save_collection(dir.path(), &small).unwrap();
    assert_eq!(storage::load_collection(dir.path()).unwrap(), small);

    let env = Environment {
        name: "Dev".into(),
        variables: vec![KeyValue::new("base", "http://x")],
    };
    storage::save_environments(dir.path(), std::slice::from_ref(&env)).unwrap();
    assert_eq!(storage::load_environments(dir.path()).unwrap(), vec![env]);
}

#[test]
fn inherits_nearest_auth_scripts_and_vars() {
    let tok = |t: &str| Auth::Bearer { token: t.into() };
    let coll = Scope {
        auth: tok("coll"),
        pre_script: "a".into(),
        variables: vec![KeyValue::new("v", "coll"), KeyValue::new("w", "coll")],
        ..Scope::default()
    };
    let folder = Scope {
        pre_script: "b".into(),
        variables: vec![KeyValue::new("v", "folder")],
        ..Scope::default()
    };
    let mut r = Request::new("r", Method::Get, "x");
    r.auth = Auth::Inherit;
    let got = inherit_from(&mut r, &[coll.clone(), folder]);
    assert_eq!(r.auth, tok("coll")); // folder inherits too, so the collection's wins
    assert_eq!(got.pre, ["a", "b"]);
    assert_eq!(
        (got.vars["v"].as_str(), got.vars["w"].as_str()),
        ("folder", "coll")
    );

    let mut own = Request::new("r", Method::Get, "x");
    own.auth = tok("own");
    inherit_from(&mut own, &[coll]);
    assert_eq!(own.auth, tok("own"));
    let mut none = Request::new("r", Method::Get, "x");
    none.auth = Auth::Inherit;
    inherit_from(&mut none, &[]);
    assert_eq!(none.auth, Auth::None);
}

#[tokio::test]
async fn per_request_timeout_applies() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move {
        let _held = l.accept().await; // accept, never answer
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    });
    let mut req = Request::new("t", Method::Get, url);
    req.timeout_secs = Some(1);
    assert!(execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .is_err());
}

#[tokio::test]
async fn cookie_jar_keeps_cookies_between_requests() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let mut seen = vec![];
        for set in ["Set-Cookie: sid=abc\r\n", ""] {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = s.read(&mut buf).await.unwrap();
            seen.push(String::from_utf8_lossy(&buf[..n]).to_lowercase());
            let r =
                format!("HTTP/1.1 200 OK\r\n{set}Content-Length: 0\r\nConnection: close\r\n\r\n");
            s.write_all(r.as_bytes()).await.unwrap();
        }
        seen
    });
    let c = client();
    let req = Request::new("t", Method::Get, url);
    for _ in 0..2 {
        execute(&c, &req, &HashMap::new(), None).await.unwrap();
    }
    let seen = h.await.unwrap();
    assert!(
        !seen[0].contains("cookie:") && seen[1].contains("cookie: sid=abc"),
        "{seen:?}"
    );
}

#[tokio::test]
async fn form_data_uploads_a_file() {
    let f = std::env::temp_dir().join("pulse-upload-test.txt");
    std::fs::write(&f, "FILE-CONTENT").unwrap();
    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Post, base);
    req.body = Body::FormData {
        fields: vec![
            FormField {
                key: "note".into(),
                value: FormValue::Text("hi".into()),
                enabled: true,
            },
            FormField {
                key: "doc".into(),
                value: FormValue::File(f),
                enabled: true,
            },
        ],
    };
    execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .unwrap();
    let raw = h.await.unwrap();
    assert!(
        raw.contains(r#"name="doc"; filename="pulse-upload-test.txt""#),
        "{raw}"
    );
    assert!(raw.contains("FILE-CONTENT") && raw.contains("hi"));
}

#[tokio::test]
async fn oauth2_client_credentials_fetches_once_and_caches() {
    use pulse_core::oauth::{resolve, TokenCache};
    let body = r#"{"access_token":"tok123","expires_in":3600}"#;
    let resp: &'static str = Box::leak(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_boxed_str(),
    );
    let (base, h) = serve(resp).await; // answers exactly one connection
    let auth = Auth::OAuth2 {
        grant: OAuthGrant::ClientCredentials,
        token_url: format!("{base}/{{{{path}}}}"),
        client_id: "id".into(),
        client_secret: "sec".into(),
        scope: "read".into(),
        username: String::new(),
        password: String::new(),
        auth_url: String::new(),
        redirect_uri: String::new(),
    };
    let vars: Vars = HashMap::from([("path".to_string(), "token".to_string())]);
    let cache = TokenCache::default();
    let c = Client::new();
    let a = resolve(&c, &auth, &vars, &cache).await.unwrap();
    assert_eq!(
        a,
        Auth::Bearer {
            token: "tok123".into()
        }
    );
    let raw = h.await.unwrap();
    assert!(raw.starts_with("POST /token "), "{raw}");
    assert!(
        raw.contains("grant_type=client_credentials")
            && raw.contains("client_secret=sec")
            && raw.contains("scope=read")
    );
    assert!(!raw.contains("username="));
    // second call must come from the cache (the server is gone)
    let b = resolve(&c, &auth, &vars, &cache).await.unwrap();
    assert_eq!(a, b);
}

#[test]
fn failed_environment_write_keeps_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let env = |n: &str| Environment {
        name: n.into(),
        variables: vec![],
    };
    storage::save_environments(dir.path(), &[env("keep")]).unwrap();
    // a directory where "bad.json" should go makes that one write fail
    std::fs::create_dir(dir.path().join("environments/bad.json")).unwrap();
    assert!(storage::save_environments(dir.path(), &[env("good"), env("bad")]).is_err());
    assert!(dir.path().join("environments/keep.json").exists());
}

#[test]
fn proxy_url_is_validated() {
    assert!(client_with_proxy("").is_ok());
    assert!(client_with_proxy("http://127.0.0.1:8080").is_ok());
    assert!(client_with_proxy("not a url").is_err());
}

#[tokio::test]
async fn oauth2_authorization_code_with_pkce_and_refresh() {
    use pulse_core::oauth::{authorize_finish, resolve, wait_for_code, TokenCache};
    // token endpoint: first the code exchange (returns a refresh token and expires at once), then the refresh
    let first = r#"{"access_token":"a1","refresh_token":"r1","expires_in":1}"#;
    // no new refresh token here (as Google does): the old one must be kept
    let second = r#"{"access_token":"a2","expires_in":1}"#;
    let third = r#"{"access_token":"a3","expires_in":3600}"#;
    let tok = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", tok.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let mut seen = vec![];
        for body in [first, second, third] {
            let (mut s, _) = tok.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap();
            seen.push(String::from_utf8_lossy(&buf[..n]).into_owned());
            let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            s.write_all(r.as_bytes()).await.unwrap();
        }
        seen
    });
    let cb = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = cb.local_addr().unwrap().port();
    let auth = Auth::OAuth2 {
        grant: OAuthGrant::AuthorizationCode,
        token_url: format!("{base}/token"),
        client_id: "cid".into(),
        client_secret: String::new(),
        scope: "read write".into(),
        username: String::new(),
        password: String::new(),
        auth_url: "https://idp.example/authorize".into(),
        redirect_uri: format!("http://127.0.0.1:{port}/callback"),
    };
    let vars = Vars::new();
    let p = oauth::authorize_start(&auth, &vars).unwrap();
    assert_eq!(p.listen, format!("127.0.0.1:{port}"));
    assert!(
        p.url.contains("code_challenge_method=S256") && p.url.contains("scope=read%20write"),
        "{}",
        p.url
    );
    let state = p
        .url
        .split("state=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();
    // the "browser": a wrong state is rejected, the right one delivers the code
    let wrong = tokio::spawn(async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        s.write_all(b"GET /callback?code=zzz&state=bad HTTP/1.1\r\n\r\n")
            .await
            .unwrap();
    });
    assert!(wait_for_code(&cb, &p).await.is_err());
    wrong.await.unwrap();
    let ok = tokio::spawn(async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        s.write_all(format!("GET /callback?code=c%2Bd&state={state} HTTP/1.1\r\n\r\n").as_bytes())
            .await
            .unwrap();
    });
    let code = wait_for_code(&cb, &p).await.unwrap();
    ok.await.unwrap();
    assert_eq!(code, "c+d");

    let (c, cache) = (Client::new(), TokenCache::default());
    assert!(
        resolve(&c, &auth, &vars, &cache).await.is_err(),
        "no token before login"
    );
    authorize_finish(&c, &auth, &vars, &p, &code, &cache)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    // expires_in 1 s is below the 30 s margin, so the next resolve refreshes
    let a = resolve(&c, &auth, &vars, &cache).await.unwrap();
    assert_eq!(a, Auth::Bearer { token: "a2".into() });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let a = resolve(&c, &auth, &vars, &cache).await.unwrap();
    assert_eq!(a, Auth::Bearer { token: "a3".into() });
    let seen = h.await.unwrap();
    assert!(
        seen[0].contains("grant_type=authorization_code")
            && seen[0].contains("code_verifier=")
            && seen[0].contains("code=c%2Bd"),
        "{}",
        seen[0]
    );
    assert!(
        seen[1].contains("grant_type=refresh_token") && seen[1].contains("refresh_token=r1"),
        "{}",
        seen[1]
    );
    assert!(seen[2].contains("refresh_token=r1"), "{}", seen[2]);
}

#[tokio::test]
async fn default_headers_sent_and_can_be_switched_off() {
    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Post, format!("{base}/x"));
    req.body = Body::Raw {
        kind: RawKind::Json,
        content: "{}".into(),
    };
    req.disabled_defaults = vec!["user-agent".into(), "content-type".into()];
    execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .unwrap();
    let raw = h.await.unwrap().to_lowercase();
    assert!(
        raw.contains("accept: */*") && raw.contains("cache-control: no-cache"),
        "{raw}"
    );
    assert!(
        !raw.contains("user-agent") && !raw.contains("content-type"),
        "{raw}"
    );

    let (base, h) = serve(OK).await;
    let mut req = Request::new("t", Method::Post, format!("{base}/x"));
    req.body = Body::UrlEncoded {
        fields: vec![KeyValue::new("a", "b c")],
    };
    execute(&Client::new(), &req, &HashMap::new(), None)
        .await
        .unwrap();
    let raw = h.await.unwrap().to_lowercase();
    assert!(
        raw.contains("pulserequest/")
            && raw.contains("application/x-www-form-urlencoded")
            && raw.ends_with("a=b+c"),
        "{raw}"
    );
}

#[test]
fn console_url_and_body_match_what_is_sent() {
    let mut r = Request::new("r", Method::Get, "http://h/p");
    r.params = vec![KeyValue::new("x", "a&b c")];
    assert_eq!(
        http::final_url(&r).unwrap().as_str(),
        "http://h/p?x=a%26b+c"
    );
    assert_eq!(http::urlencoded(&r.params), "x=a%26b+c");
}

#[test]
fn single_request_save_touches_only_that_file() {
    let dir = tempfile::tempdir().unwrap();
    let req = |n: &str| Item::Request(Request::new(n, Method::Get, "http://x"));
    let mut c = Collection {
        name: "c".into(),
        scope: Scope::default(),
        items: vec![
            req("a"),
            Item::Folder {
                name: "f".into(),
                scope: Scope::default(),
                items: vec![req("b"), req("c")],
            },
        ],
    };
    storage::save_collection(dir.path(), &c).unwrap();
    let Item::Folder { items, .. } = &mut c.items[1] else {
        panic!()
    };
    let Item::Request(r) = &mut items[1] else {
        panic!()
    };
    r.url = "http://changed".into();
    let Item::Request(a) = &mut c.items[0] else {
        panic!()
    };
    a.url = "http://unsaved".into();
    storage::save_request_at(dir.path(), &c, &[1, 1]).unwrap();
    let back = storage::load_collection(dir.path()).unwrap();
    let Item::Request(a) = &back.items[0] else {
        panic!()
    };
    assert_eq!(a.url, "http://x"); // not written
    let Item::Folder { items, .. } = &back.items[1] else {
        panic!()
    };
    let Item::Request(r) = &items[1] else {
        panic!()
    };
    assert_eq!(r.url, "http://changed");
    assert_eq!(items.len(), 2);
}

#[tokio::test]
async fn body_files_outside_the_root_need_allow() {
    let root = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let f = other.path().join("secret.bin");
    std::fs::write(&f, "x").unwrap();
    let mut r = Request::new("r", Method::Post, "http://127.0.0.1:9/");
    r.body = Body::Binary { path: f };
    let c = client();
    let e = execute(&c, &r, &Vars::new(), Some(root.path()))
        .await
        .unwrap_err();
    assert!(e.to_string().starts_with("OUTSIDE:"), "{e}");
    // a workspace folder that cannot be resolved must not switch the check off
    let gone = root.path().join("unplugged");
    let e = execute(&c, &r, &Vars::new(), Some(&gone))
        .await
        .unwrap_err();
    assert!(e.to_string().starts_with("OUTSIDE:"), "{e}");
}

/// Serves `n` zero bytes once.
async fn serve_bytes(n: usize) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = [0u8; 4096];
        let _ = s.read(&mut buf).await;
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n");
        let _ = s.write_all(head.as_bytes()).await;
        let _ = s.write_all(&vec![0u8; n]).await;
    });
    url
}

#[tokio::test]
async fn response_body_is_capped_at_20_mb() {
    let c = client();
    let over = Request::new("r", Method::Get, serve_bytes(MAX_BODY + 10).await);
    let r = execute(&c, &over, &Vars::new(), None).await.unwrap();
    assert!(r.truncated && r.body.len() == MAX_BODY);
    let exact = Request::new("r", Method::Get, serve_bytes(MAX_BODY).await);
    let r = execute(&c, &exact, &Vars::new(), None).await.unwrap();
    assert!(!r.truncated && r.body.len() == MAX_BODY);
}
