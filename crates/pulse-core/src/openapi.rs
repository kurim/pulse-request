//! OpenAPI 3.0 / 3.1 import and export (JSON and YAML) <-> the internal collection model.
//!
//! shortcut: only local `#/...` `$ref`s are resolved (no remote files); `allOf`/`oneOf`
//! examples take the first branch; export emits OpenAPI 3.0.3 without response schemas.
use crate::model::*;
use crate::{Error, Result};
use serde_json::{json, Map, Value};

const METHODS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];
const BASE: &str = "baseUrl";

pub struct Imported {
    pub collection: Collection,
    /// Holds `baseUrl` (first server) and `token` etc. when the spec uses auth.
    pub environment: Environment,
}

fn bad(msg: impl Into<String>) -> Error {
    Error::OpenApi(msg.into())
}

/// Parses JSON or YAML (YAML is a superset, so one parser covers both).
fn parse(text: &str) -> Result<Value> {
    serde_yaml_ng::from_str(text).map_err(|e| bad(e.to_string()))
}

/// Follows a local `$ref` (depth-limited against cycles).
fn deref<'a>(root: &'a Value, mut v: &'a Value) -> &'a Value {
    for _ in 0..16 {
        match v.get("$ref").and_then(Value::as_str) {
            Some(r) => match r.strip_prefix('#').and_then(|p| root.pointer(p)) {
                Some(t) => v = t,
                None => return v,
            },
            None => return v,
        }
    }
    v
}

/// Builds an example value for a schema: `example` > `default` > `enum[0]` > by type.
fn example(root: &Value, schema: &Value, depth: u8) -> Value {
    let s = deref(root, schema);
    if let Some(e) = s.get("example").or_else(|| s.get("default")) {
        return e.clone();
    }
    if let Some(e) = s.get("enum").and_then(|e| e.get(0)) {
        return e.clone();
    }
    if depth == 0 {
        return Value::Null;
    }
    for k in ["allOf", "oneOf", "anyOf"] {
        if let Some(first) = s.get(k).and_then(|a| a.get(0)) {
            return example(root, first, depth - 1);
        }
    }
    match s.get("type").and_then(Value::as_str) {
        Some("object") | None if s.get("properties").is_some() => {
            let props = s["properties"].as_object().cloned().unwrap_or_default();
            Value::Object(
                props
                    .iter()
                    .map(|(k, v)| (k.clone(), example(root, v, depth - 1)))
                    .collect(),
            )
        }
        Some("object") => json!({}),
        Some("array") => json!([example(root, &s["items"], depth - 1)]),
        Some("integer") => json!(0),
        Some("number") => json!(0.0),
        Some("boolean") => json!(false),
        Some("string") => json!(match s.get("format").and_then(Value::as_str) {
            Some("date-time") => "2024-01-01T00:00:00Z",
            Some("date") => "2024-01-01",
            _ => "string",
        }),
        _ => Value::Null,
    }
}

fn kv(name: &str, p: &Value, root: &Value) -> KeyValue {
    let mut v = KeyValue::new(
        name,
        match example(root, &p["schema"], 3) {
            Value::String(s) => s,
            Value::Null => String::new(),
            o => o.to_string(),
        },
    );
    // Optional parameters are listed but off, like Postman does.
    v.enabled = p.get("required").and_then(Value::as_bool).unwrap_or(false);
    v.description = p
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .into();
    v
}

fn body_from(root: &Value, rb: &Value) -> Body {
    let content = match deref(root, rb).get("content").and_then(Value::as_object) {
        Some(c) => c,
        None => return Body::None,
    };
    let find = |pred: fn(&str) -> bool| content.iter().find(|(k, _)| pred(k));
    if let Some((_, m)) = find(|k| k.contains("json")) {
        let ex = m
            .get("example")
            .cloned()
            .unwrap_or_else(|| example(root, &m["schema"], 4));
        return Body::Raw {
            kind: RawKind::Json,
            content: serde_json::to_string_pretty(&ex).unwrap_or_default(),
        };
    }
    let fields = |m: &Value| -> Vec<(String, String)> {
        let s = deref(root, &m["schema"]);
        s["properties"]
            .as_object()
            .map(|p| {
                p.iter()
                    .map(|(k, v)| {
                        let e = match example(root, v, 2) {
                            Value::String(s) => s,
                            Value::Null => String::new(),
                            o => o.to_string(),
                        };
                        (k.clone(), e)
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    if let Some((_, m)) = find(|k| k.contains("x-www-form-urlencoded")) {
        return Body::UrlEncoded {
            fields: fields(m)
                .into_iter()
                .map(|(k, v)| KeyValue::new(k, v))
                .collect(),
        };
    }
    if let Some((_, m)) = find(|k| k.contains("multipart")) {
        return Body::FormData {
            fields: fields(m)
                .into_iter()
                .map(|(key, v)| FormField {
                    key,
                    value: FormValue::Text(v),
                    enabled: true,
                })
                .collect(),
        };
    }
    if let Some((k, _)) = content.iter().next() {
        // xml / text / anything else: keep the media type, empty content to fill in
        return Body::Raw {
            kind: if k.contains("xml") {
                RawKind::Xml
            } else {
                RawKind::Text
            },
            content: String::new(),
        };
    }
    Body::None
}

/// First global security requirement -> Auth (+ the env variable it references).
fn auth_from(root: &Value, op: &Value, env: &mut Vec<KeyValue>) -> Auth {
    let sec = op.get("security").or_else(|| root.get("security"));
    let name = sec
        .and_then(|s| s.get(0))
        .and_then(Value::as_object)
        .and_then(|o| o.keys().next());
    let Some(scheme) = name.and_then(|n| root.pointer(&format!("/components/securitySchemes/{n}")))
    else {
        return Auth::None;
    };
    let scheme = deref(root, scheme);
    let mut var = |k: &str| {
        if !env.iter().any(|e| e.key == k) {
            env.push(KeyValue::new(k, ""));
        }
        format!("{{{{{k}}}}}")
    };
    match (
        scheme["type"].as_str(),
        scheme["scheme"].as_str().map(str::to_lowercase).as_deref(),
    ) {
        (Some("http"), Some("bearer")) | (Some("oauth2"), _) | (Some("openIdConnect"), _) => {
            Auth::Bearer {
                token: var("token"),
            }
        }
        (Some("http"), Some("basic")) => Auth::Basic {
            username: var("username"),
            password: var("password"),
        },
        (Some("apiKey"), _) => Auth::ApiKey {
            key: scheme["name"].as_str().unwrap_or("api_key").into(),
            value: var("apiKey"),
            in_header: scheme["in"].as_str() != Some("query"),
        },
        _ => Auth::None,
    }
}

/// `info` block -> Markdown-ish text for the collection overview.
fn describe(root: &Value) -> String {
    let info = &root["info"];
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
    let contact: Vec<String> = ["name", "url", "email"]
        .iter()
        .filter_map(|k| text(&info["contact"][k]))
        .collect();
    [
        text(&info["description"]),
        text(&info["version"]).map(|v| format!("Version: {v}")),
        (!contact.is_empty()).then(|| format!("Kontakt: {}", contact.join(", "))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\n\n")
}

pub fn import(text: &str) -> Result<Imported> {
    let root = parse(text)?;
    if root
        .get("openapi")
        .and_then(Value::as_str)
        .is_none_or(|v| !v.starts_with('3'))
    {
        return Err(bad("not an OpenAPI 3.x document (missing `openapi: 3.x`)"));
    }
    let paths = root
        .get("paths")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("missing `paths`"))?;

    let base_url = root
        .pointer("/servers/0/url")
        .and_then(Value::as_str)
        .unwrap_or("http://localhost")
        .trim_end_matches('/');
    let mut env = vec![KeyValue::new(BASE, base_url)];
    // global `security` becomes the collection's auth; operations without their own inherit it
    let collection_auth = auth_from(&root, &Value::Null, &mut env);
    let mut root_items: Vec<Item> = vec![];
    // folder name -> requests, in first-seen order
    let mut folders: Vec<(String, Vec<Item>)> = vec![];

    for (path, item) in paths {
        let item = deref(&root, item);
        for m in METHODS {
            let Some(op) = item.get(m) else { continue };
            let method = match m {
                "get" => Method::Get,
                "post" => Method::Post,
                "put" => Method::Put,
                "patch" => Method::Patch,
                "delete" => Method::Delete,
                "head" => Method::Head,
                _ => Method::Options,
            };
            let name = op["summary"]
                .as_str()
                .or_else(|| op["operationId"].as_str())
                .map(String::from)
                .unwrap_or_else(|| format!("{} {path}", m.to_uppercase()));
            // `{id}` -> `{{id}}` so path parameters become variables.
            let url = format!(
                "{{{{{BASE}}}}}{}",
                path.replace('{', "{{").replace('}', "}}")
            );
            let mut req = Request::new(name, method, url);
            // path-level parameters first; operation-level ones override by name+in
            let mut plist: Vec<&Value> = vec![];
            for src in [item.get("parameters"), op.get("parameters")] {
                for p in src.and_then(Value::as_array).into_iter().flatten() {
                    let p = deref(&root, p);
                    plist.retain(|q| (&q["name"], &q["in"]) != (&p["name"], &p["in"]));
                    plist.push(p);
                }
            }
            for p in plist {
                let name = p["name"].as_str().unwrap_or_default();
                match p["in"].as_str() {
                    Some("query") => req.params.push(kv(name, p, &root)),
                    Some("header") => req.headers.push(kv(name, p, &root)),
                    // seed the variable so the URL works once the env is selected
                    Some("path") if !env.iter().any(|e| e.key == name) => {
                        env.push(kv(name, p, &root))
                    }
                    _ => {}
                }
            }
            if let Some(rb) = op.get("requestBody") {
                req.body = body_from(&root, rb);
            }
            req.auth = if op.get("security").is_some() {
                auth_from(&root, op, &mut env)
            } else {
                Auth::Inherit
            };
            req.description = op["description"].as_str().unwrap_or_default().into();
            let target = match op["tags"].get(0).and_then(Value::as_str) {
                Some(t) => match folders.iter_mut().find(|(n, _)| n == t) {
                    Some((_, v)) => v,
                    None => {
                        folders.push((t.into(), vec![]));
                        &mut folders.last_mut().unwrap().1
                    }
                },
                None => &mut root_items,
            };
            target.push(Item::Request(req));
        }
    }
    let mut items: Vec<Item> = folders
        .into_iter()
        .map(|(name, items)| Item::Folder {
            name,
            items,
            scope: Scope::default(),
        })
        .collect();
    items.extend(root_items);
    let title = root
        .pointer("/info/title")
        .and_then(Value::as_str)
        .unwrap_or("OpenAPI");
    Ok(Imported {
        collection: Collection {
            name: title.into(),
            items,
            scope: Scope {
                description: describe(&root),
                auth: collection_auth,
                // also a collection variable, so requests work without a selected environment
                variables: vec![KeyValue::new(BASE, base_url)],
                ..Scope::default()
            },
        },
        environment: Environment {
            name: title.into(),
            variables: env,
        },
    })
}

// ---- export ------------------------------------------------------------------

/// `{{baseUrl}}/users/{{id}}?x=1` -> (`/users/{id}`, Some(server)).
fn split_url(url: &str) -> (String, Option<String>) {
    let url = url.split(['?', '#']).next().unwrap_or("");
    let (server, path) = if let Some(rest) = url.strip_prefix(&format!("{{{{{BASE}}}}}")) {
        (None, rest.to_string())
    } else if let Some(i) = url.find("://") {
        let after = &url[i + 3..];
        let slash = after.find('/').unwrap_or(after.len());
        (
            Some(url[..i + 3 + slash].to_string()),
            after[slash..].to_string(),
        )
    } else {
        (None, url.to_string())
    };
    let path = path.replace("{{", "{").replace("}}", "}");
    (
        if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        },
        server,
    )
}

fn schema_of(v: &Value) -> Value {
    match v {
        Value::Object(o) => json!({
            "type": "object",
            "properties": o.iter().map(|(k, v)| (k.clone(), schema_of(v))).collect::<Map<_, _>>(),
        }),
        Value::Array(a) => {
            json!({ "type": "array", "items": a.first().map(schema_of).unwrap_or(json!({})) })
        }
        Value::Bool(_) => json!({"type": "boolean"}),
        Value::Number(n) if n.is_i64() => json!({"type": "integer"}),
        Value::Number(_) => json!({"type": "number"}),
        _ => json!({"type": "string"}),
    }
}

/// Requests with their folder tag and the auth they inherit (nearest folder that sets one, else the root's).
type Walked<'a> = (Option<&'a str>, &'a Request, &'a Auth);

fn walk<'a>(
    items: &'a [Item],
    tag: Option<&'a str>,
    inherited: &'a Auth,
    out: &mut Vec<Walked<'a>>,
) {
    for it in items {
        match it {
            Item::Request(r) => out.push((tag, r, inherited)),
            // nested folders collapse to their top-most-below-root name's own name
            Item::Folder { name, items, scope } => {
                let a = if scope.auth == Auth::Inherit {
                    inherited
                } else {
                    &scope.auth
                };
                walk(items, Some(name), a, out)
            }
        }
    }
}

/// Builds an OpenAPI 3.0.3 document. `base_url` (usually the env's `baseUrl`) becomes `servers[0]`.
pub fn export(c: &Collection, base_url: Option<&str>) -> Value {
    let mut reqs = vec![];
    walk(&c.items, None, &c.scope.auth, &mut reqs);
    let mut paths = Map::new();
    let mut schemes = Map::new();
    let mut server = base_url.map(String::from);
    let mut ids: Vec<String> = vec![];

    for (tag, r, inherited) in reqs {
        let (path, srv) = split_url(&r.url);
        server = server.or(srv);
        let mut op = Map::new();
        op.insert("summary".into(), json!(r.name));
        if !r.description.is_empty() {
            op.insert("description".into(), json!(r.description));
        }
        let mut id: String = r.name.chars().filter(|c| c.is_alphanumeric()).collect();
        while ids.contains(&id) || id.is_empty() {
            id.push('_');
        }
        ids.push(id.clone());
        op.insert("operationId".into(), json!(id));
        if let Some(t) = tag {
            op.insert("tags".into(), json!([t]));
        }
        let mut params: Vec<Value> = vec![];
        for (loc, rows) in [("query", &r.params), ("header", &r.headers)] {
            for p in rows.iter().filter(|p| !p.key.is_empty()) {
                if loc == "header" && p.key.eq_ignore_ascii_case("authorization") {
                    continue; // modelled via securitySchemes
                }
                let mut o = json!({
                    "name": p.key, "in": loc, "required": p.enabled,
                    "schema": {"type": "string"}, "example": p.value,
                });
                if !p.description.is_empty() {
                    o["description"] = json!(p.description);
                }
                params.push(o);
            }
        }
        for seg in path.split('/') {
            if let Some(n) = seg.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                params.push(json!({"name": n, "in": "path", "required": true, "schema": {"type": "string"}}));
            }
        }
        if !params.is_empty() {
            op.insert("parameters".into(), Value::Array(params));
        }
        let content = match &r.body {
            Body::Raw {
                kind: RawKind::Json,
                content,
            } => {
                let ex: Value = serde_json::from_str(content).unwrap_or(Value::Null);
                Some((
                    "application/json",
                    json!({"schema": schema_of(&ex), "example": ex}),
                ))
            }
            Body::Raw { kind, content } => Some((
                kind.content_type(),
                json!({"schema": {"type": "string"}, "example": content}),
            )),
            Body::UrlEncoded { fields } => Some((
                "application/x-www-form-urlencoded",
                json!({"schema": {"type": "object", "properties":
                    fields.iter().map(|f| (f.key.clone(), json!({"type": "string"}))).collect::<Map<_, _>>()}}),
            )),
            Body::FormData { fields } => Some((
                "multipart/form-data",
                json!({"schema": {"type": "object", "properties":
                    fields.iter().map(|f| (f.key.clone(), match f.value {
                        FormValue::File(_) => json!({"type": "string", "format": "binary"}),
                        FormValue::Text(_) => json!({"type": "string"}),
                    })).collect::<Map<_, _>>()}}),
            )),
            Body::Binary { .. } => Some((
                "application/octet-stream",
                json!({"schema": {"type": "string", "format": "binary"}}),
            )),
            Body::Graphql { query, variables } => Some((
                "application/json",
                json!({"schema": {"type": "object"}, "example": {"query": query, "variables": variables}}),
            )),
            Body::None => None,
        };
        if let Some((mt, m)) = content {
            op.insert("requestBody".into(), json!({"content": {mt: m}}));
        }
        let auth = match &r.auth {
            Auth::Inherit => inherited,
            a => a,
        };
        let (scheme_name, scheme) = match auth {
            Auth::Bearer { .. } => (
                "bearerAuth",
                Some(json!({"type": "http", "scheme": "bearer"})),
            ),
            Auth::Basic { .. } => (
                "basicAuth",
                Some(json!({"type": "http", "scheme": "basic"})),
            ),
            Auth::ApiKey { key, in_header, .. } => (
                "apiKeyAuth",
                Some(
                    json!({"type": "apiKey", "name": key, "in": if *in_header {"header"} else {"query"}}),
                ),
            ),
            Auth::OAuth2 { .. } => (
                "bearerAuth",
                Some(json!({"type": "http", "scheme": "bearer"})),
            ),
            Auth::None | Auth::Inherit => ("", None),
        };
        if let Some(s) = scheme {
            schemes.insert(scheme_name.into(), s);
            op.insert("security".into(), json!([{ scheme_name: [] }]));
        }
        op.insert(
            "responses".into(),
            json!({"default": {"description": "Response"}}),
        );
        let item = paths.entry(path).or_insert_with(|| json!({}));
        item[r.method.as_str().to_lowercase()] = Value::Object(op);
    }

    let mut doc = json!({
        "openapi": "3.0.3",
        "info": {"title": c.name, "version": "1.0.0", "description": c.scope.description},
        "paths": paths,
    });
    if let Some(s) = server {
        doc["servers"] = json!([{ "url": s }]);
    }
    if !schemes.is_empty() {
        doc["components"] = json!({ "securitySchemes": schemes });
    }
    doc
}

pub fn export_string(c: &Collection, base_url: Option<&str>, yaml: bool) -> Result<String> {
    let doc = export(c, base_url);
    if yaml {
        serde_yaml_ng::to_string(&doc).map_err(|e| bad(e.to_string()))
    } else {
        Ok(serde_json::to_string_pretty(&doc)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = r##"
openapi: 3.1.0
info: {title: Pets, version: "1"}
servers: [{url: "https://api.example.com/v1/"}]
security: [{bearer: []}]
components:
  securitySchemes:
    bearer: {type: http, scheme: bearer}
  schemas:
    Pet:
      type: object
      properties:
        name: {type: string, example: Rex}
        tags: {type: array, items: {type: string}}
paths:
  /pets:
    get:
      tags: [pets]
      summary: List pets
      description: Returns all pets.
      parameters:
        - {name: limit, in: query, schema: {type: integer, default: 10}}
    post:
      tags: [pets]
      operationId: addPet
      requestBody:
        content:
          application/json:
            schema: {$ref: "#/components/schemas/Pet"}
  /pets/{id}:
    parameters:
      - {name: id, in: path, required: true, schema: {type: string, example: "42"}}
    delete:
      summary: Remove
"##;

    #[test]
    fn imports_yaml() {
        let i = import(SPEC).unwrap();
        assert_eq!(i.collection.name, "Pets");
        assert_eq!(
            i.environment.variables[0].value,
            "https://api.example.com/v1"
        );
        assert!(i
            .environment
            .variables
            .iter()
            .any(|v| v.key == "id" && v.value == "42"));
        let Item::Folder { name, items, .. } = &i.collection.items[0] else {
            panic!()
        };
        assert_eq!(name, "pets");
        let Item::Request(list) = &items[0] else {
            panic!()
        };
        assert_eq!(list.url, "{{baseUrl}}/pets");
        assert_eq!(list.description, "Returns all pets.");
        assert!(!list.params[0].enabled && list.params[0].value == "10");
        assert_eq!(list.auth, Auth::Inherit);
        assert!(matches!(i.collection.scope.auth, Auth::Bearer { .. }));
        assert_eq!(i.collection.scope.variables[0].key, "baseUrl");
        assert!(i.collection.scope.description.contains("Version: 1"));
        let Item::Request(add) = &items[1] else {
            panic!()
        };
        let Body::Raw { content, .. } = &add.body else {
            panic!()
        };
        assert!(content.contains("\"name\": \"Rex\"") && content.contains("\"tags\""));
        let Item::Request(del) = &i.collection.items[1] else {
            panic!()
        };
        assert_eq!(del.url, "{{baseUrl}}/pets/{{id}}");
    }

    #[test]
    fn export_roundtrips_through_import() {
        let i = import(SPEC).unwrap();
        for yaml in [true, false] {
            let text = export_string(&i.collection, Some("https://api.example.com"), yaml).unwrap();
            let back = import(&text).unwrap();
            let mut a = vec![];
            let mut b = vec![];
            walk(&i.collection.items, None, &i.collection.scope.auth, &mut a);
            walk(
                &back.collection.items,
                None,
                &back.collection.scope.auth,
                &mut b,
            );
            assert_eq!(a.len(), b.len());
            for ((_, x, _), (_, y, _)) in a.iter().zip(&b) {
                assert_eq!((x.method, &x.url), (y.method, &y.url));
            }
            assert_eq!(
                back.environment.variables[0].value,
                "https://api.example.com"
            );
        }
    }

    #[test]
    fn export_uses_folder_auth() {
        let i = import(SPEC).unwrap();
        let mut c = i.collection;
        c.scope.auth = Auth::None;
        let Item::Folder { scope, .. } = &mut c.items[0] else {
            panic!("expected a folder")
        };
        scope.auth = Auth::Basic {
            username: "u".into(),
            password: "p".into(),
        };
        let doc = export(&c, None);
        assert!(
            doc["components"]["securitySchemes"]["basicAuth"].is_object(),
            "{doc}"
        );
        assert_eq!(
            doc["paths"]["/pets"]["get"]["security"],
            json!([{"basicAuth": []}])
        );
    }

    #[test]
    fn rejects_swagger_2() {
        assert!(import("swagger: '2.0'\npaths: {}").is_err());
    }
}
