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
    let resp = execute(&Client::new(), &req, &vars).await.unwrap();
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
    execute(&Client::new(), &req, &HashMap::new())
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
    execute(&Client::new(), &req, &HashMap::new())
        .await
        .unwrap();
    assert!(h.await.unwrap().ends_with("a=1+2"));
}

#[tokio::test]
async fn invalid_url_errors() {
    let req = Request::new("t", Method::Get, "{{unset}}/x");
    assert!(matches!(
        execute(&Client::new(), &req, &HashMap::new()).await,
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
        items: vec![
            Item::Folder {
                name: "Auth".into(),
                items: vec![Item::Request(login)],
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
    };
    storage::save_collection(dir.path(), &small).unwrap();
    assert_eq!(storage::load_collection(dir.path()).unwrap(), small);

    let env = Environment {
        name: "Dev".into(),
        variables: vec![KeyValue::new("base", "http://x")],
    };
    storage::save_environment(dir.path(), &env).unwrap();
    assert_eq!(storage::load_environments(dir.path()).unwrap(), vec![env]);
}
