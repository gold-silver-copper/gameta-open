//! `sources.lock`: what is pinned, and what `fetch` found when it pinned it.

use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lock {
    #[serde(rename = "source")]
    pub sources: Vec<Entry>,
}

/// One pinned file. The first five fields are written by hand; `fetch` fills
/// in the rest.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    /// `openstax:chemistry-2e:m68824`, `openstax:chemistry-2e` (a collection),
    /// `enwiki:Nernst_equation`, `wikidata:Q751124`, `nist:codata-2022`,
    /// `licence:enwiki` (a licence statement), `map:enwiki-links`.
    pub key: String,
    pub url: String,
    /// The commit or revision id the URL pins.
    pub revision: String,
    /// The file, under `corpus/`.
    pub file: String,
    /// The key of the entry the licence is read from (itself if empty).
    #[serde(default)]
    pub licence_from: String,
    #[serde(default)]
    pub retrieved: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub licence_url: String,
    #[serde(default)]
    pub credit: String,
    /// Written by hand: a Wikidata item pinned only for the walk that gives
    /// concepts their fields, or for statements a lens reads as data (a
    /// nuclide's mass and half-life). Its statements are read; it is never a
    /// concept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ancestor: bool,
}

impl Lock {
    pub fn read(root: &Path) -> Result<Lock> {
        let text = std::fs::read_to_string(root.join("sources.lock")).map_err(|e| format!("sources.lock: {e}"))?;
        toml::from_str(&text).map_err(|e| format!("sources.lock: {e}"))
    }

    pub fn write(&self, root: &Path) -> Result<()> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(root.join("sources.lock"), text).map_err(|e| format!("sources.lock: {e}"))
    }

    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.sources.iter().find(|e| e.key == key)
    }
}

impl Entry {
    /// The pinned file's text, refused if it is not what was pinned.
    pub fn text(&self, root: &Path) -> Result<String> {
        let path = root.join("corpus").join(&self.file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if sha256(&bytes) != self.sha256 {
            return Err(format!("{}: not the pinned file (SHA-256 differs)", self.file));
        }
        String::from_utf8(bytes).map_err(|e| format!("{}: {e}", self.file))
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Today in UTC as `2026-11-28`.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
