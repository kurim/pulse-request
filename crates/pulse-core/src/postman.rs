//! Postman Collection v2.1 import (JSON). Scripts are taken over as-is: they run on the
//! pm.* API of pulse-script (no pm.test/expect yet), descriptions become row descriptions.
use crate::model::*;
use crate::oauth::unpct;
use crate::{Error, Result};
use serde_json::Value;

pub struct Imported {
    pub collection: Collection,
    /// Always `None` since collection variables moved into the collection scope.
    pub environment: Option<Environment>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Descriptions are either a string or `{content: ...}`.
fn desc(v: &Value) -> String {
    v.as_str()
        .or_else(|| v["content"].as_str())
        .unwrap_or_default()
        .into()
}

fn row(v: &Value) -> KeyValue {
    KeyValue {
        key: s(&v["key"]),
        value: s(&v["value"]),
        enabled: !v["disabled"].as_bool().unwrap_or(false),
        description: desc(&v["description"]),
        kind: VarKind::Text,
    }
}

fn rows(v: &Value) -> Vec<KeyValue> {
    v.as_array()
        .map(|a| a.iter().map(row).collect())
        .unwrap_or_default()
}

/// `exec` is an array of lines or one string.
fn script(events: &Value, listen: &str) -> String {
    events
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["listen"] == listen)
        .map(|e| match &e["script"]["exec"] {
            Value::Array(l) => l.iter().map(s).collect::<Vec<_>>().join("\n"),
            o => s(o),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn auth(a: &Value) -> Auth {
    let get = |kind: &str, key: &str| {
        a[kind]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["key"] == key)
            .map(|x| s(&x["value"]))
            .unwrap_or_default()
    };
    match a["type"].as_str() {
        Some("bearer") => Auth::Bearer {
            token: get("bearer", "token"),
        },
        Some("basic") => Auth::Basic {
            username: get("basic", "username"),
            password: get("basic", "password"),
        },
        Some("apikey") => Auth::ApiKey {
            key: get("apikey", "key"),
            value: get("apikey", "value"),
            in_header: get("apikey", "in") != "query",
        },
        Some("oauth2") => {
            let grant = match get("oauth2", "grant_type").as_str() {
                "password_credentials" | "password" => OAuthGrant::Password,
                "authorization_code" | "authorization_code_with_pkce" => {
                    OAuthGrant::AuthorizationCode
                }
                _ => OAuthGrant::ClientCredentials,
            };
            Auth::OAuth2 {
                grant,
                token_url: get("oauth2", "accessTokenUrl"),
                client_id: get("oauth2", "clientId"),
                client_secret: get("oauth2", "clientSecret"),
                scope: get("oauth2", "scope"),
                username: get("oauth2", "username"),
                password: get("oauth2", "password"),
                auth_url: get("oauth2", "authUrl"),
                redirect_uri: get("oauth2", "redirect_uri"),
            }
        }
        // `noauth` is explicit; a missing `auth` means "inherit"
        Some("noauth") => Auth::None,
        _ => Auth::Inherit,
    }
}

/// Description, auth, scripts and variables of a collection or folder.
fn scope(v: &Value) -> Scope {
    Scope {
        description: desc(&v["description"]),
        auth: auth(&v["auth"]),
        pre_script: script(&v["event"], "prerequest"),
        post_script: script(&v["event"], "test"),
        variables: rows(&v["variable"]),
        environment: None,
    }
}

fn body(b: &Value) -> Body {
    match b["mode"].as_str() {
        Some("raw") => Body::Raw {
            kind: match b["options"]["raw"]["language"].as_str() {
                Some("json") => RawKind::Json,
                Some("xml") => RawKind::Xml,
                _ => RawKind::Text,
            },
            content: s(&b["raw"]),
        },
        Some("urlencoded") => Body::UrlEncoded {
            fields: rows(&b["urlencoded"]),
        },
        Some("formdata") => Body::FormData {
            fields: b["formdata"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|f| FormField {
                    key: s(&f["key"]),
                    value: if f["type"] == "file" {
                        FormValue::File(s(&f["src"]).into())
                    } else {
                        FormValue::Text(s(&f["value"]))
                    },
                    enabled: !f["disabled"].as_bool().unwrap_or(false),
                })
                .collect(),
        },
        Some("graphql") => Body::Graphql {
            query: s(&b["graphql"]["query"]),
            variables: s(&b["graphql"]["variables"]),
        },
        _ => Body::None,
    }
}

fn request(item: &Value) -> Request {
    let r = &item["request"];
    // `request` may be just a URL string
    let url = if r.is_string() { &r["x"] } else { &r["url"] };
    let raw = r
        .as_str()
        .or_else(|| url.as_str())
        .map(String::from)
        .unwrap_or_else(|| s(&url["raw"]));
    let (base, query) = match raw.split_once('?') {
        Some((b, q)) => (b.to_string(), q.to_string()),
        None => (raw, String::new()),
    };
    let method = match s(&r["method"]).to_uppercase().as_str() {
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "PATCH" => Method::Patch,
        "DELETE" => Method::Delete,
        "HEAD" => Method::Head,
        "OPTIONS" => Method::Options,
        _ => Method::Get,
    };
    let mut req = Request::new(s(&item["name"]), method, base);
    // The query lives in `params`; fall back to parsing the raw string.
    req.params = if url["query"].is_array() {
        rows(&url["query"])
    } else {
        query
            .split('&')
            .filter_map(|p| p.split_once('=').or((!p.is_empty()).then_some((p, ""))))
            .map(|(k, v)| KeyValue::new(unpct(k, false), unpct(v, false)))
            .collect()
    };
    req.headers = rows(&r["header"]);
    req.body = body(&r["body"]);
    req.auth = auth(&r["auth"]);
    req.description = desc(&r["description"]);
    if req.description.is_empty() {
        req.description = desc(&item["description"]);
    }
    req.pre_script = script(&item["event"], "prerequest");
    req.post_script = script(&item["event"], "test");
    req
}

fn items(list: &Value) -> Vec<Item> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            if i["item"].is_array() {
                Item::Folder {
                    name: s(&i["name"]),
                    items: items(&i["item"]),
                    scope: scope(i),
                }
            } else {
                Item::Request(request(i))
            }
        })
        .collect()
}

pub fn is_postman(v: &Value) -> bool {
    v["item"].is_array() && v["openapi"].is_null()
}

pub fn import(text: &str) -> Result<Imported> {
    let v: Value = serde_json::from_str(text)?;
    if !is_postman(&v) {
        return Err(Error::OpenApi("not a Postman collection".into()));
    }
    let name = s(&v["info"]["name"]);
    let mut scope = scope(&v);
    if scope.description.is_empty() {
        scope.description = desc(&v["info"]["description"]);
    }
    Ok(Imported {
        // collection variables live in the collection's scope now
        environment: None,
        collection: Collection {
            name,
            items: items(&v["item"]),
            scope,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_url_query_is_percent_decoded() {
        let i = import(
            r#"{"info":{"name":"P","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "item":[{"name":"r","request":{"method":"GET","url":"https://x/y?q=a%20b&p=1+2"}}]}"#,
        )
        .unwrap();
        let Item::Request(r) = &i.collection.items[0] else {
            panic!()
        };
        assert_eq!(
            (r.params[0].value.as_str(), r.params[1].value.as_str()),
            ("a b", "1+2")
        );
    }

    #[test]
    fn imports_oauth2_auth() {
        let i = import(
            r#"{"info":{"name":"O","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "auth":{"type":"oauth2","oauth2":[{"key":"grant_type","value":"authorization_code_with_pkce"},
              {"key":"accessTokenUrl","value":"https://i/token"},{"key":"authUrl","value":"https://i/auth"},
              {"key":"clientId","value":"cid"},{"key":"scope","value":"read"}]},
            "item":[]}"#,
        )
        .unwrap();
        match i.collection.scope.auth {
            Auth::OAuth2 {
                grant,
                token_url,
                auth_url,
                client_id,
                scope,
                ..
            } => {
                assert_eq!(grant, OAuthGrant::AuthorizationCode);
                assert_eq!(
                    (token_url.as_str(), auth_url.as_str()),
                    ("https://i/token", "https://i/auth")
                );
                assert_eq!((client_id.as_str(), scope.as_str()), ("cid", "read"));
            }
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn imports_v21() {
        let i = import(
            r#"{"info":{"description":"Coll doc","name":"Demo","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "variable":[{"key":"baseUrl","value":"https://x.io"}],
            "item":[{"name":"Users","item":[{"name":"Create","request":{"method":"POST","description":"Makes one",
              "header":[{"key":"X-A","value":"1","description":"hdr"}],
              "url":{"raw":"{{baseUrl}}/u?a=1","query":[{"key":"a","value":"1","disabled":true}]},
              "body":{"mode":"raw","raw":"{}","options":{"raw":{"language":"json"}}},
              "auth":{"type":"bearer","bearer":[{"key":"token","value":"{{t}}"}]}},
              "event":[{"listen":"prerequest","script":{"exec":["pm.environment.set('a','b');"]}}]}]},
              {"name":"Ping","request":"https://x.io/ping"}]}"#,
        )
        .unwrap();
        assert!(i.environment.is_none());
        assert_eq!(i.collection.scope.variables[0].key, "baseUrl");
        assert_eq!(i.collection.scope.description, "Coll doc");
        let Item::Folder { items, .. } = &i.collection.items[0] else {
            panic!()
        };
        let Item::Request(r) = &items[0] else {
            panic!()
        };
        assert_eq!((r.method, r.url.as_str()), (Method::Post, "{{baseUrl}}/u"));
        assert_eq!(r.description, "Makes one");
        assert!(!r.params[0].enabled && r.headers[0].description == "hdr");
        assert!(matches!(r.auth, Auth::Bearer { .. }) && r.pre_script.contains("pm.environment"));
        let Item::Request(p) = &i.collection.items[1] else {
            panic!()
        };
        assert_eq!(p.url, "https://x.io/ping");
        assert_eq!(p.auth, Auth::Inherit);
    }
}
