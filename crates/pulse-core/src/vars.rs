use crate::model::*;
use std::collections::HashMap;

pub type Vars = HashMap<String, String>;

/// Enabled environment variables as a lookup map.
pub fn from_environment(env: &Environment) -> Vars {
    env.variables
        .iter()
        .filter(|v| v.enabled)
        .map(|v| (v.key.clone(), v.value.clone()))
        .collect()
}

/// Replaces `{{name}}` with its value. Unknown names are left untouched.
/// Substituted values are not re-scanned, so no recursion.
pub fn substitute(input: &str, vars: &Vars) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}") {
            Some(end) => {
                let name = after[..end].trim();
                match vars.get(name) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..start + 2 + end + 2]),
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[start..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

fn kv(items: &[KeyValue], vars: &Vars) -> Vec<KeyValue> {
    items
        .iter()
        .map(|i| KeyValue {
            key: substitute(&i.key, vars),
            value: substitute(&i.value, vars),
            ..i.clone()
        })
        .collect()
}

/// Returns a copy of the request with all `{{variables}}` substituted.
pub fn resolve(req: &Request, vars: &Vars) -> Request {
    let body = match &req.body {
        Body::None => Body::None,
        Body::FormData { fields } => Body::FormData {
            fields: fields
                .iter()
                .map(|f| FormField {
                    key: substitute(&f.key, vars),
                    value: match &f.value {
                        FormValue::Text(t) => FormValue::Text(substitute(t, vars)),
                        FormValue::File(p) => {
                            FormValue::File(substitute(&p.to_string_lossy(), vars).into())
                        }
                    },
                    enabled: f.enabled,
                })
                .collect(),
        },
        Body::UrlEncoded { fields } => Body::UrlEncoded {
            fields: kv(fields, vars),
        },
        Body::Raw { kind, content } => Body::Raw {
            kind: *kind,
            content: substitute(content, vars),
        },
        Body::Binary { path } => Body::Binary {
            path: substitute(&path.to_string_lossy(), vars).into(),
        },
        Body::Graphql { query, variables } => Body::Graphql {
            query: substitute(query, vars),
            variables: substitute(variables, vars),
        },
    };
    Request {
        name: req.name.clone(),
        method: req.method,
        url: substitute(&req.url, vars),
        params: kv(&req.params, vars),
        headers: kv(&req.headers, vars),
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_known_and_keeps_unknown() {
        let vars: Vars = [("host".to_string(), "x.io".to_string())].into();
        assert_eq!(
            substitute("https://{{ host }}/{{path}}", &vars),
            "https://x.io/{{path}}"
        );
        assert_eq!(substitute("open {{brace", &vars), "open {{brace");
    }

    #[test]
    fn no_recursive_expansion() {
        let vars: Vars = [
            ("a".to_string(), "{{b}}".to_string()),
            ("b".to_string(), "X".to_string()),
        ]
        .into();
        assert_eq!(substitute("{{a}}", &vars), "{{b}}");
    }
}
