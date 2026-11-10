//! Git-friendly on-disk layout:
//! ```text
//! <dir>/collection.json          {"name": ...}
//! <dir>/<folder>/folder.json     {"name": ...}
//! <dir>/<folder>/<slug>.request.json
//! <dir>/environments/<slug>.json
//! ```
//! Order inside a folder is alphabetical by file name (shortcut: no explicit ordering yet).
use crate::model::*;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const REQ_EXT: &str = ".request.json";
const ENV_DIR: &str = "environments";

#[derive(Serialize, Deserialize)]
struct Meta {
    name: String,
    #[serde(default)]
    scope: Scope,
}

fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-');
    if s.is_empty() {
        "unnamed".into()
    } else {
        s.to_string()
    }
}

fn unique(taken: &mut Vec<String>, base: String) -> String {
    let mut candidate = base.clone();
    let mut n = 2;
    while taken.contains(&candidate.to_lowercase()) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    taken.push(candidate.to_lowercase());
    candidate
}

fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    let mut s = serde_json::to_string_pretty(v)?;
    s.push('\n');
    fs::write(path, s)?;
    Ok(())
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

pub fn save_collection(dir: &Path, c: &Collection) -> Result<()> {
    fs::create_dir_all(dir)?;
    write_json(
        &dir.join("collection.json"),
        &Meta {
            name: c.name.clone(),
            scope: c.scope.clone(),
        },
    )?;
    write_items(dir, &c.items)
}

fn write_items(dir: &Path, items: &[Item]) -> Result<()> {
    // Remove stale files from a previous save so renames/deletes are reflected.
    for entry in fs::read_dir(dir)? {
        let p = entry?.path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if p.is_dir() && name != ENV_DIR && p.join("folder.json").exists() {
            fs::remove_dir_all(&p)?;
        } else if name.ends_with(REQ_EXT) {
            fs::remove_file(&p)?;
        }
    }
    let mut taken = vec![ENV_DIR.to_string()];
    for item in items {
        match item {
            Item::Request(r) => {
                let base = unique(&mut taken, slug(&r.name));
                write_json(&dir.join(format!("{base}{REQ_EXT}")), r)?;
            }
            Item::Folder { name, items, scope } => {
                let sub = dir.join(unique(&mut taken, slug(name)));
                fs::create_dir_all(&sub)?;
                write_json(
                    &sub.join("folder.json"),
                    &Meta {
                        name: name.clone(),
                        scope: scope.clone(),
                    },
                )?;
                write_items(&sub, items)?;
            }
        }
    }
    Ok(())
}

pub fn load_collection(dir: &Path) -> Result<Collection> {
    let meta: Meta = read_json(&dir.join("collection.json"))?;
    Ok(Collection {
        name: meta.name,
        items: read_items(dir)?,
        scope: meta.scope,
    })
}

fn read_items(dir: &Path) -> Result<Vec<Item>> {
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.path())
        .collect();
    paths.sort();
    let mut items = vec![];
    for p in paths {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if p.is_dir() && p.join("folder.json").exists() {
            let meta: Meta = read_json(&p.join("folder.json"))?;
            items.push(Item::Folder {
                name: meta.name,
                items: read_items(&p)?,
                scope: meta.scope,
            });
        } else if name.ends_with(REQ_EXT) {
            items.push(Item::Request(read_json(&p)?));
        }
    }
    Ok(items)
}

pub fn save_environment(dir: &Path, env: &Environment) -> Result<()> {
    let d = dir.join(ENV_DIR);
    fs::create_dir_all(&d)?;
    write_json(&d.join(format!("{}.json", slug(&env.name))), env)
}

/// Replaces all stored environments with `envs` (so deleted ones disappear from disk).
pub fn save_environments(dir: &Path, envs: &[Environment]) -> Result<()> {
    let d = dir.join(ENV_DIR);
    if d.exists() {
        for e in fs::read_dir(&d)? {
            let p = e?.path();
            if p.extension().is_some_and(|x| x == "json") {
                fs::remove_file(p)?;
            }
        }
    }
    let mut taken = vec![];
    for env in envs {
        fs::create_dir_all(&d)?;
        let file = unique(&mut taken, slug(&env.name));
        write_json(&d.join(format!("{file}.json")), env)?;
    }
    Ok(())
}

pub fn load_environments(dir: &Path) -> Result<Vec<Environment>> {
    let d = dir.join(ENV_DIR);
    if !d.exists() {
        return Ok(vec![]);
    }
    let mut paths: Vec<_> = fs::read_dir(d)?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.path())
        .collect();
    paths.sort();
    paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| read_json(p))
        .collect()
}
