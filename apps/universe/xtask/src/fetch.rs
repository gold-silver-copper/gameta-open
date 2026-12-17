//! `cargo xtask fetch`: downloads every pinned file of `sources.lock` into
//! `corpus/` with `curl`, one request at a time, and records what it got:
//! the day, SHA-256, size, licence (read from the source's own licence
//! statement) and credit line. The only command that uses the network.

use crate::Result;
use crate::build::at;
use crate::lock::{Entry, Lock, sha256, today};
use crate::{wiki, xml};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const USER_AGENT: &str = "atlas-study-pack/0.1 (offline non-commercial study app; cargo xtask fetch)";
const MAX_BYTES: &str = "20000000";
pub const LINK_MAP: &str = "map:enwiki-links";

pub fn run(root: &Path) -> Result<()> {
    let mut lock = Lock::read(root)?;
    for e in lock.sources.iter_mut().filter(|e| e.key != LINK_MAP && !pinned(root, e)) {
        println!("fetch {}", e.url);
        let bytes = curl(&[&e.url])?;
        save(root, e, &bytes)?;
    }
    lock.write(root)?;
    link_map(root, &mut lock)?;
    let pinned = lock.clone();
    for e in &mut lock.sources {
        licence(root, &pinned, e)?;
    }
    lock.write(root)?;
    println!("pinned {} files", lock.sources.len());
    Ok(())
}

/// True if the pinned copy is already there.
fn pinned(root: &Path, e: &Entry) -> bool {
    let have = std::fs::read(root.join("corpus").join(&e.file));
    have.is_ok_and(|b| !e.sha256.is_empty() && sha256(&b) == e.sha256)
}

/// Writes a fetched file and records what was fetched.
fn save(root: &Path, e: &mut Entry, bytes: &[u8]) -> Result<()> {
    let path = root.join("corpus").join(&e.file);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|x| x.to_string())?;
    }
    std::fs::write(&path, bytes).map_err(|x| format!("{}: {x}", path.display()))?;
    e.sha256 = sha256(bytes);
    e.bytes = bytes.len() as u64;
    e.retrieved = today();
    Ok(())
}

fn curl(args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--location"])
        .args(["--retry", "4", "--retry-delay", "10"])
        .args(["--max-filesize", MAX_BYTES, "--user-agent", USER_AGENT])
        .args(args)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    std::thread::sleep(std::time::Duration::from_millis(1000));
    if !out.status.success() {
        return Err(format!("curl {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(out.stdout)
}

/// Each title the pinned articles link (and the articles themselves),
/// through its redirects, to its Wikidata item: `{"title": {"target": ..,
/// "item": "Q.."}}`, pinned in `corpus/` so the build needs no network.
fn link_map(root: &Path, lock: &mut Lock) -> Result<()> {
    let Some(map) = lock.get(LINK_MAP).cloned() else {
        return Ok(());
    };
    if pinned(root, &map) {
        return Ok(());
    }
    let mut titles = std::collections::BTreeSet::new();
    for e in lock.sources.iter().filter(|e| e.key.starts_with("enwiki:")) {
        let doc = xml::parse(&e.text(root)?)?;
        titles.insert(wiki::title(&doc));
        titles.extend(wiki::link_titles(&doc));
    }
    let titles: Vec<String> = titles.into_iter().collect();
    let mut out: BTreeMap<String, Value> = BTreeMap::new();
    for batch in titles.chunks(50) {
        let joined = format!("titles={}", batch.join("|"));
        let body = curl(&["--get", "--data-urlencode", &joined, &map.url])?;
        let v: Value = serde_json::from_slice(&body).map_err(|e| format!("{LINK_MAP}: {e}"))?;
        let q = &at(&v, "/query");
        let hop = |list: &str, t: &str| -> Option<String> {
            at(q, &format!("/{list}")).as_array()?.iter().find_map(|p| {
                (at(p, "/from").as_str() == Some(t)).then(|| at(p, "/to").as_str().map(str::to_string))?
            })
        };
        for t in batch {
            let norm = hop("normalized", t).unwrap_or_else(|| t.clone());
            let target = hop("redirects", &norm).unwrap_or(norm);
            let item = at(q, "/pages").as_object().and_then(|pages| {
                pages.values().find_map(|p| {
                    (at(p, "/title").as_str() == Some(target.as_str()))
                        .then(|| at(p, "/pageprops/wikibase_item").clone())
                })
            });
            out.insert(t.clone(), serde_json::json!({"target": target, "item": item.unwrap_or(Value::Null)}));
        }
    }
    let bytes = serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?;
    match lock.sources.iter_mut().find(|e| e.key == LINK_MAP) {
        Some(e) => save(root, e, &bytes)?,
        None => return Err(format!("{LINK_MAP}: not in sources.lock")),
    }
    Ok(())
}

/// Reads the licence from the entry the source names (its collection file,
/// the wiki's own statement of rights, NIST's copyright page, the NNDC's ENSDF page).
fn licence(root: &Path, lock: &Lock, e: &mut Entry) -> Result<()> {
    if e.key.starts_with("licence:") {
        return Ok(());
    }
    let from = if e.licence_from.is_empty() {
        e.clone()
    } else {
        lock.get(&e.licence_from).cloned().ok_or_else(|| format!("{}: no licence entry {}", e.key, e.licence_from))?
    };
    let text = from.text(root)?;
    let (name, url) = if from.key.starts_with("openstax:") {
        let doc = xml::parse(&text)?;
        let all = doc.descendants();
        let l = all.iter().find(|x| x.name == "license").ok_or_else(|| format!("{}: no <md:license>", from.key))?;
        let title = all.iter().find(|x| x.name == "title").map(|t| t.text());
        e.credit = format!("OpenStax, {}", title.unwrap_or_default());
        (l.text(), l.attr("url").unwrap_or_default().to_string())
    } else if from.key == "licence:nist" {
        if !text.contains("Standard Reference Data Act") {
            return Err("licence:nist: the page no longer states the SRD terms".into());
        }
        e.credit = "NIST".into();
        (
            "NIST Standard Reference Data, copyright U.S. Secretary of Commerce (15 U.S.C. § 290e)".to_string(),
            from.url.clone(),
        )
    } else if from.key == "licence:nndc" {
        // The NNDC states no licence; the owner approved its evaluated data as free to use (2026-12-08).
        if !text.contains("US Nuclear Data Program") {
            return Err("licence:nndc: the page no longer names the US Nuclear Data Program".into());
        }
        e.credit = "National Nuclear Data Center, Brookhaven National Laboratory (ENSDF)".into();
        (
            "ENSDF, evaluated by the US Nuclear Data Program and disseminated free by the NNDC".to_string(),
            from.url.clone(),
        )
    } else if from.key.starts_with("licence:arxiv-") {
        // The paper's arXiv page links the licence it was given under.
        let by = "creativecommons.org/licenses/by/4.0/";
        if !text.contains(by) {
            return Err(format!("{}: the page no longer links CC BY 4.0", from.key));
        }
        let meta = |name: &str| -> Vec<String> {
            text.split(&format!("<meta name=\"{name}\" content=\""))
                .skip(1)
                .filter_map(|t| t.split('"').next())
                .map(html_unescape)
                .collect()
        };
        let authors: Vec<String> =
            meta("citation_author").iter().map(|a| a.split(',').next().unwrap_or_default().to_string()).collect();
        let id = from.key.trim_start_matches("licence:arxiv-");
        e.credit = format!("{}, {} (arXiv:{id})", authors.join(", "), meta("citation_title").join(" "));
        ("Creative Commons Attribution 4.0 International".to_string(), format!("http://{by}"))
    } else {
        let v: Value = serde_json::from_str(&text).map_err(|x| format!("{}: {x}", from.key))?;
        let r = &at(&v, "/query/rightsinfo");
        let said = at(r, "/text").as_str().unwrap_or_default().to_string();
        let name = match said.find("Creative Commons CC0 License") {
            Some(_) => "Creative Commons CC0 License".to_string(),
            None => said,
        };
        e.credit = if e.key.starts_with("wikidata:") {
            "Wikidata contributors".into()
        } else {
            "Wikipedia contributors".into()
        };
        (name, at(r, "/url").as_str().unwrap_or_default().to_string())
    };
    if name.trim().is_empty() || url.is_empty() {
        return Err(format!("{}: no licence found in {}", e.key, from.key));
    }
    e.licence = name.trim().to_string();
    e.licence_url = url;
    Ok(())
}

/// The five entities HTML escapes in an attribute.
fn html_unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
