use super::*;
use pulse_core::Method;

fn state() -> ScriptState {
    let req = Request::new("t", Method::Get, "https://x.test/a");
    let mut env = HashMap::new();
    env.insert("TOKEN".into(), "abc".into());
    ScriptState::new(&req, env)
}

#[test]
fn environment_variables_and_logs() {
    let o = run(
        r#"pm.environment.set("N", 5); pm.variables.set("v", pm.environment.get("TOKEN") + "!");
           pm.environment.unset("TOKEN"); console.log("hi", {a: 1});"#,
        state(),
    )
    .unwrap();
    assert_eq!(o.state.environment.get("N").unwrap(), "5");
    assert!(!o.state.environment.contains_key("TOKEN"));
    assert_eq!(o.state.variables.get("v").unwrap(), "abc!");
    assert_eq!(o.logs[0].message, r#"hi {"a":1}"#);
}

#[test]
fn headers_set_add_remove_case_insensitive() {
    let mut s = state();
    s.headers.push(KeyValue::new("X-Old", "1"));
    let o = run(
        r#"pm.request.headers.set("x-old", "2"); pm.request.headers.add({key: "A", value: "b"});
           pm.request.headers.add("A", "c");
           pm.request.headers.upsert({key: "X-Up", value: "1"}); pm.request.headers.upsert({key: "x-up", value: "2"}); pm.request.headers.remove("nope");"#,
        s,
    )
    .unwrap();
    let h: Vec<_> = o
        .state
        .headers
        .iter()
        .map(|h| (h.key.as_str(), h.value.as_str()))
        .collect();
    assert_eq!(h, [("x-old", "2"), ("A", "b"), ("A", "c"), ("x-up", "2")]);
}

#[test]
fn response_json_and_text() {
    let mut s = state();
    s.response = Some(Response {
        status: 200,
        status_text: "OK".into(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: br#"{"token":"t1"}"#.to_vec(),
        truncated: false,
        time_ms: 12,
    });
    let o = run(
        r#"pm.environment.set("t", pm.response.json().token + pm.response.code + pm.response.headers.get("content-type"));"#,
        s,
    )
    .unwrap();
    assert_eq!(o.state.environment["t"], "t1200application/json");
}

#[test]
fn no_response_in_pre_request() {
    let o = run(r#"pm.variables.set("r", typeof pm.response)"#, state()).unwrap();
    assert_eq!(o.state.variables["r"], "undefined");
}

#[test]
fn crypto_basics() {
    let o = run(
        r#"pm.variables.set("h", pm.crypto.randomHex(16)); pm.variables.set("b", pm.crypto.randomBytes(4).length);
           pm.variables.set("s", pm.crypto.sha256("abc"));"#,
        state(),
    )
    .unwrap();
    assert_eq!(o.state.variables["h"].len(), 32);
    assert_eq!(o.state.variables["b"], "4");
    assert_eq!(
        o.state.variables["s"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn rsa_sign_verifies() {
    use base64::Engine;
    use rsa::{
        pkcs1v15::{Signature, VerifyingKey},
        pkcs8::EncodePrivateKey,
        signature::Verifier,
    };
    let key = RsaPrivateKey::new(&mut rand::thread_rng(), 1024).unwrap();
    let pem = key.to_pkcs8_pem(Default::default()).unwrap().to_string();
    let mut s = state();
    // NUL padding and a BOM (Windows file leftovers) must not break the key
    s.environment.insert(
        "PRIVATE_KEY".into(),
        format!(
            "\u{feff}{}\0\0\n",
            // only four dashes, as in a hand-edited key file
            pem.replace("-----", "----")
                .replace("\r\n", "\n")
                .replace('\n', "\r\n")
        ),
    );
    let o = run(
        r#"const sig = pm.crypto.rsaSignSha256(pm.environment.get("PRIVATE_KEY"), "payload");
           pm.request.headers.set("X-Signature", sig);"#,
        s,
    )
    .unwrap();
    let raw = base64::engine::general_purpose::STANDARD
        .decode(&o.state.headers[0].value)
        .unwrap();
    VerifyingKey::<Sha256>::new(key.to_public_key())
        .verify(b"payload", &Signature::try_from(raw.as_slice()).unwrap())
        .unwrap();
}

#[test]
fn errors_and_limits() {
    let e = run("throw new Error('boom')", state()).unwrap_err();
    assert!(e.to_string().contains("boom"), "{e}");
    let e = run(r#"pm.crypto.rsaSignSha256("bad", "x")"#, state()).unwrap_err();
    assert!(e.to_string().contains("not PEM text"), "{e}");
    assert!(run("while(true){}", state()).is_err());
}

#[test]
fn pm_test_and_expect_record_results() {
    let mut s = state();
    s.response = Some(Response {
        status: 200,
        status_text: "OK".into(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: br#"{"a":[1,2],"n":5}"#.to_vec(),
        truncated: false,
        time_ms: 3,
    });
    let o = run(
        r#"pm.test("ok", () => { pm.response.to.have.status(200); pm.expect(pm.response.json().a).to.have.length(2);
             pm.expect(pm.response.json()).to.have.property("n", 5); pm.expect(5).to.be.above(1).and.not.equal(4); });
           pm.test("bad", () => pm.expect(1).to.equal(2));
           pm.test("throws", () => { throw new Error("boom"); });"#,
        s,
    )
    .unwrap();
    let r: Vec<_> = o
        .tests
        .iter()
        .map(|t| (t.name.as_str(), t.passed))
        .collect();
    assert_eq!(r, [("ok", true), ("bad", false), ("throws", false)]);
    assert_eq!(o.tests[1].error, "expected 1 to equal 2");
    assert_eq!(o.tests[2].error, "boom");
}

#[test]
fn globals_collection_and_scope_variables() {
    let mut s = state();
    s.globals.insert("g".into(), "G".into());
    s.collection.insert("c".into(), "C".into());
    s.scope.insert("f".into(), "F".into());
    s.scope.insert("c".into(), "shadowed".into());
    let o = run(
        r#"pm.globals.set("g2", pm.globals.get("g") + 1); pm.collectionVariables.set("c2", "x");
           pm.variables.set("l", [pm.variables.get("g"), pm.variables.get("c"), pm.variables.get("f"),
             pm.variables.get("TOKEN"), pm.variables.get("c2"), String(pm.variables.has("nope"))].join(","));"#,
        s,
    )
    .unwrap();
    assert_eq!(o.state.globals["g2"], "G1");
    assert_eq!(o.state.collection["c2"], "x");
    assert_eq!(o.state.variables["l"], "G,C,F,abc,x,false");
}

#[test]
fn non_pem_key_error_names_the_problem() {
    let mut s = state();
    s.environment.insert("K".into(), r"C:\tools\ucs.pem".into());
    let e = run(
        r#"pm.crypto.rsaSignSha256(pm.environment.get("K"), "x")"#,
        s,
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("not PEM text") && e.contains(r"C:\tools"), "{e}");
}

#[test]
fn legacy_postman_api_and_pr_alias() {
    let mut s = state();
    s.response = Some(Response {
        status: 200,
        status_text: "OK".into(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: br#"{"result":{"seed":"abc"}}"#.to_vec(),
        truncated: false,
        time_ms: 3,
    });
    s.url = "https://api.example.com:8443/path?q=1".into();
    let o = run(
        r#"var jsonData = JSON.parse(responseBody);
           var url = pm.request.url.toString();
           var baseUrl = url.match(/(http[s]?:\/\/[^/]+)/)[1];
           pm.setEnvironmentVariable("ASUS-Token", jsonData.result.seed);
           postman.setGlobalVariable("g", "1");
           pr.environment.set("baseUrl", baseUrl);
           tests["status is 200"] = responseCode.code === 200;
           tests["bad"] = false;
           environment["direct"] = responseHeaders["Content-Type"];"#,
        s,
    )
    .unwrap();
    let e = &o.state.environment;
    assert_eq!(e["ASUS-Token"], "abc");
    assert_eq!(e["baseUrl"], "https://api.example.com:8443");
    assert_eq!(e["direct"], "application/json");
    assert_eq!(o.state.globals["g"], "1");
    let t: Vec<_> = o
        .tests
        .iter()
        .map(|t| (t.name.as_str(), t.passed))
        .collect();
    assert_eq!(t, [("status is 200", true), ("bad", false)]);
}

#[test]
fn user_scripts_may_redeclare_legacy_names() {
    let o = run(
        r#"const request = pm.request; let tests = 1; const environment = {a: 1}; var responseBody = "x"; const postman = 2;
           pm.environment.set("ok", String(tests + environment.a));"#,
        state(),
    );
    assert_eq!(o.unwrap().state.environment["ok"], "2");
}

#[test]
fn url_query_all_and_btoa() {
    let mut s = state();
    s.url = "https://h.example/p?a=1&b=x%20y".into();
    s.params = vec![KeyValue::new("c", "3"), {
        let mut k = KeyValue::new("off", "9");
        k.enabled = false;
        k
    }];
    let o = run(
        r#"var enc = [];
           pm.request.url.query.all().forEach(function (p) { enc.push(p.key + "=" + p.value); });
           pm.environment.set("q", btoa(enc.join("&")));
           pm.environment.set("back", atob(btoa("héllo")));
           pm.environment.set("b", pm.request.url.query.get("b"));
           pm.environment.set("s", pm.request.url + "");"#,
        s,
    )
    .unwrap();
    let e = &o.state.environment;
    assert_eq!(e["q"], "YT0xJmI9eCB5JmM9MyZvZmY9OQ==");
    assert_eq!(e["back"], "h\u{e9}llo");
    assert_eq!(e["b"], "x y");
    assert_eq!(e["s"], "https://h.example/p?a=1&b=x%20y");
}

#[test]
fn query_includes_disabled_and_is_writable() {
    let mut s = state();
    s.params = vec![KeyValue::new("a", "1"), {
        let mut k = KeyValue::new("off", "9");
        k.enabled = false;
        k
    }];
    let o = run(
        r#"var q = pm.request.url.query;
           pm.environment.set("n", q.all().map(function (p) { return p.key + (p.disabled ? "!" : ""); }).join(","));
           q.add({ key: "n", value: "2" }); q.upsert({ key: "a", value: "5" }); q.remove("off");"#,
        s,
    )
    .unwrap();
    assert_eq!(o.state.environment["n"], "a,off!");
    let p: Vec<_> = o
        .state
        .params
        .iter()
        .map(|p| (p.key.as_str(), p.value.as_str(), p.enabled))
        .collect();
    assert_eq!(p, [("a", "5", true), ("n", "2", true)]);
}
