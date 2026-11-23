//! Git-friendly on-disk layout:
//! ```text
//! <dir>/collection.json          {"name": ...}
//! <dir>/<folder>/folder.json     {"name": ...}
//! <dir>/<folder>/<slug>.request.json
//! <dir>/environments/<slug>.json
//! ```
//! <dir>/order.json              entry names in display order (missing = alphabetical)
use crate::model::*;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const REQ_EXT: &str = ".request.json";
const ENV_DIR: &str = "environments";
const ORDER_FILE: &str = "order.json";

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

/// Skips the write when the file already holds the same bytes, so unchanged items stay untouched.
fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    let mut s = serde_json::to_string_pretty(v)?;
    s.push('\n');
    if fs::read(path).is_ok_and(|old| old == s.as_bytes()) {
        return Ok(());
    }
    write_atomic(path, s.as_bytes())
}

/// Writes next to the target and renames over it, so a crash never leaves a half-written file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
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
    write_items(dir, &c.items, None)
}

/// Writes only the request at `path` (index path through the tree); everything else on disk is
/// left untouched, so a single edit does not read every request file.
pub fn save_request_at(dir: &Path, c: &Collection, path: &[usize]) -> Result<()> {
    write_items(dir, &c.items, Some(path))
}

/// `only`: write just the item at that index path (names of all siblings are still computed).
fn write_items(dir: &Path, items: &[Item], only: Option<&[usize]>) -> Result<()> {
    let mut taken = vec![ENV_DIR.to_string()];
    let mut keep = std::collections::HashSet::new();
    let mut order = vec![];
    for (i, item) in items.iter().enumerate() {
        let active = only.is_none_or(|o| o.first() == Some(&i));
        match item {
            Item::Request(r) => {
                let file = format!("{}{REQ_EXT}", unique(&mut taken, slug(&r.name)));
                if active {
                    write_json(&dir.join(&file), r)?;
                }
                order.push(file.clone());
                keep.insert(file);
            }
            Item::Folder { name, items, scope } => {
                let base = unique(&mut taken, slug(name));
                let sub = dir.join(&base);
                if active {
                    fs::create_dir_all(&sub)?;
                    write_json(
                        &sub.join("folder.json"),
                        &Meta {
                            name: name.clone(),
                            scope: scope.clone(),
                        },
                    )?;
                    write_items(&sub, items, only.map(|o| &o[1..]))?;
                }
                order.push(base.clone());
                keep.insert(base);
            }
        }
    }
    write_json(&dir.join(ORDER_FILE), &order)?;
    // Remove only what is no longer part of the tree (renames/deletes).
    for entry in fs::read_dir(dir)? {
        let p = entry?.path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if keep.contains(&name) {
            continue;
        }
        if p.is_dir() && name != ENV_DIR && p.join("folder.json").exists() {
            fs::remove_dir_all(&p)?;
        } else if name.ends_with(REQ_EXT) {
            fs::remove_file(&p)?;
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
    // Stable sort: entries missing from order.json keep their alphabetical place after the listed ones.
    let order: Vec<String> = read_json(&dir.join(ORDER_FILE)).unwrap_or_default();
    let rank = |p: &std::path::PathBuf| {
        order
            .iter()
            .position(|n| p.file_name().is_some_and(|f| f == n.as_str()))
            .unwrap_or(usize::MAX)
    };
    paths.sort_by_key(rank);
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

/// Replaces all stored environments with `envs`. New files are written first and only then are
/// stale ones removed, so a failed write never loses the existing environments.
pub fn save_environments(dir: &Path, envs: &[Environment]) -> Result<()> {
    let d = dir.join(ENV_DIR);
    fs::create_dir_all(&d)?;
    let mut taken = vec![];
    for env in envs {
        let file = unique(&mut taken, slug(&env.name));
        write_json(&d.join(format!("{file}.json")), env)?;
    }
    for e in fs::read_dir(&d)? {
        let p = e?.path();
        let keep = p
            .file_stem()
            .is_some_and(|s| taken.contains(&s.to_string_lossy().to_lowercase()));
        if p.extension().is_some_and(|x| x == "json") && !keep {
            fs::remove_file(p)?;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resave_keeps_unchanged_files_and_drops_stale_ones() {
        let d = tempfile::tempdir().unwrap();
        let req = |n: &str| Item::Request(Request::new(n, Method::Get, "http://x"));
        let mut c = Collection {
            name: "c".into(),
            items: vec![req("a"), req("b")],
            scope: Scope::default(),
        };
        save_collection(d.path(), &c).unwrap();
        let a = d.path().join("a.request.json");
        let before = fs::metadata(&a).unwrap().modified().unwrap();
        c.items[1] = req("renamed");
        save_collection(d.path(), &c).unwrap();
        assert_eq!(fs::metadata(&a).unwrap().modified().unwrap(), before);
        assert!(!d.path().join("b.request.json").exists());
        assert_eq!(load_collection(d.path()).unwrap(), c);
    }

    #[test]
    fn order_survives_reload() {
        let d = tempfile::tempdir().unwrap();
        let req = |n: &str| Item::Request(Request::new(n, Method::Get, "http://x"));
        let c = Collection {
            name: "c".into(),
            items: vec![req("old"), req("a"), req("b")],
            scope: Scope::default(),
        };
        save_collection(d.path(), &c).unwrap();
        assert_eq!(load_collection(d.path()).unwrap(), c);
    }
}
