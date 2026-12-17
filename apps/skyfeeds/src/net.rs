//! Fetching and caching: one HTTP agent with the project's User-Agent, the
//! ways a fetch fails (a rate limit apart from the rest), and the cache in
//! the data root, whose file times also pace the polls across restarts.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// Names the project, not its user.
pub const USER_AGENT: &str = "skywatch/0.1 (open-source flight and weather viewer)";
/// The most any one answer may be.
const LIMIT: u64 = 64 << 20;

/// Why a fetch failed.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The source said "too many requests" (429): wait `retry` seconds if
    /// it said how long.
    RateLimited { retry: Option<f64> },
    /// The source refused (401/403): a block, or a key it wants.
    Refused(String),
    /// Any other HTTP status.
    Http(u16, String),
    /// No answer: DNS, connection, timeout.
    Net(String),
    /// An answer that doesn't read.
    Parse(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::RateLimited { retry: Some(s) } => write!(f, "rate limited (retry in {s:.0} s)"),
            Fail::RateLimited { retry: None } => write!(f, "rate limited"),
            Fail::Refused(w) => write!(f, "refused: {w}"),
            Fail::Http(c, w) => write!(f, "HTTP {c}: {w}"),
            Fail::Net(w) => write!(f, "offline: {w}"),
            Fail::Parse(w) => write!(f, "bad answer: {w}"),
        }
    }
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Parse(s)
    }
}

/// Unix seconds now.
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// One agent for every fetch, so connections (and their TLS sessions) to
/// a host are kept and reused between polls.
fn agent() -> &'static ureq::Agent {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(60)))
            .timeout_connect(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// Bytes received from each host since the start, for the profiler.
static RECEIVED: std::sync::Mutex<std::collections::BTreeMap<String, u64>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The host of `url` (`https://host/...` -> `host`).
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?']).next().unwrap_or(rest)
}

/// Counts `n` bytes received from `url`'s host.
pub fn count(url: &str, n: usize) {
    if let Ok(mut m) = RECEIVED.lock() {
        *m.entry(host(url).to_string()).or_default() += n as u64;
    }
}

/// Bytes received from each host since the start.
pub fn received() -> Vec<(String, u64)> {
    RECEIVED
        .lock()
        .map(|m| m.iter().map(|(h, n)| (h.clone(), *n)).collect())
        .unwrap_or_default()
}

/// The body of an answer, or why not.
fn answer(
    req: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    url: &str,
) -> Result<Vec<u8>, Fail> {
    let mut resp = req.map_err(|e| Fail::Net(format!("{url}: {e}")))?;
    let status = resp.status().as_u16();
    let header = |k: &str| {
        resp.headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<f64>().ok())
    };
    if status == 429 {
        let retry = header("x-rate-limit-retry-after-seconds").or(header("retry-after"));
        return Err(Fail::RateLimited { retry });
    }
    // The bytes on the wire: a compressed answer's length when it says it
    // (else, sent in chunks, its decoded length).
    let wire = resp
        .headers()
        .contains_key("content-encoding")
        .then(|| header("content-length"))
        .flatten();
    let body = resp.body_mut().with_config().limit(LIMIT).read_to_vec();
    if let Ok(b) = &body {
        count(url, wire.map_or(b.len(), |n| n as usize));
    }
    if status == 401 || status == 403 {
        let text = body
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .chars()
                    .take(200)
                    .collect::<String>()
            })
            .unwrap_or_default();
        return Err(Fail::Refused(format!(
            "{url}: {}",
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        )));
    }
    if !(200..300).contains(&status) {
        return Err(Fail::Http(status, url.to_string()));
    }
    body.map_err(|e| Fail::Net(format!("{url}: {e}")))
}

/// GETs `url` with extra `headers`.
pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>, Fail> {
    let mut r = agent().get(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    answer(r.call(), url)
}

/// GETs bytes `a..=b` of `url`.
pub fn get_range(url: &str, a: u64, b: u64) -> Result<Vec<u8>, Fail> {
    let bytes = get(url, &[("Range", &format!("bytes={a}-{b}"))])?;
    if bytes.len() as u64 != b - a + 1 {
        return Err(Fail::Parse(format!(
            "{url}: {} bytes for range {a}-{b}",
            bytes.len()
        )));
    }
    Ok(bytes)
}

/// POSTs a form to `url`.
pub fn post_form(url: &str, form: &[(&str, &str)]) -> Result<Vec<u8>, Fail> {
    answer(agent().post(url).send_form(form.iter().copied()), url)
}

/// A gzip file's contents (one member).
pub fn gunzip(b: &[u8]) -> Result<Vec<u8>, String> {
    if b.get(0..3) != Some(&[0x1f, 0x8b, 8]) {
        return Err("gzip: not gzip".into());
    }
    let flags = b.get(3).copied().unwrap_or(0);
    let mut at = 10;
    if flags & 4 != 0 {
        let n = b
            .get(at..at + 2)
            .and_then(|s| <[u8; 2]>::try_from(s).ok())
            .map(u16::from_le_bytes)
            .ok_or("gzip: short")?;
        let n = usize::from(n);
        at += 2 + n;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            let end = b
                .get(at..)
                .and_then(|s| s.iter().position(|&c| c == 0))
                .ok_or("gzip: short")?;
            at += end + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let body = b.get(at..).ok_or("gzip: short")?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(body, LIMIT as usize)
        .map_err(|e| format!("gzip: {e:?}"))
}

// ---------------------------------------------------------------- the cache

/// The data root: `DEMOS_DATA`, else the platform's data directory
/// (`~/.local/share/demos`, `~/Library/Application Support/demos`,
/// `%LOCALAPPDATA%\demos`), else `./demos-data`.
pub fn data_root() -> PathBuf {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(d) = env("DEMOS_DATA") {
        return d;
    }
    let base = if cfg!(target_os = "windows") {
        env("LOCALAPPDATA").or(env("APPDATA"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        env("XDG_DATA_HOME").or(env("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map_or_else(|| PathBuf::from("demos-data"), |b| b.join("demos"))
}

/// Files under one directory, each named for what it holds.
#[derive(Clone, Debug)]
pub struct Cache {
    pub dir: PathBuf,
}

impl Cache {
    /// The feeds' cache: `<data root>/skyfeeds`.
    pub fn default_dir() -> Cache {
        Cache {
            dir: data_root().join("skyfeeds"),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// A cached file and when it was written (Unix seconds).
    pub fn read(&self, name: &str) -> Option<(Vec<u8>, f64)> {
        let p = self.path(name);
        let at = modified(&p)?;
        Some((std::fs::read(&p).ok()?, at))
    }

    /// When `name` was written, if it was.
    pub fn written(&self, name: &str) -> Option<f64> {
        modified(&self.path(name))
    }

    /// Writes `name` whole or not at all.
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.path(name);
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let tmp = path.with_extension("part");
        std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// `name` if it is younger than `max_age` seconds, else fetched with
    /// `fetch` and stored: (bytes, when they were fetched).
    pub fn fresh(
        &self,
        name: &str,
        max_age: f64,
        fetch: impl FnOnce() -> Result<Vec<u8>, Fail>,
    ) -> Result<(Vec<u8>, f64), Fail> {
        if let Some((b, at)) = self.read(name)
            && now() - at < max_age
        {
            return Ok((b, at));
        }
        let b = fetch()?;
        if let Err(e) = self.write(name, &b) {
            eprintln!("skyfeeds: {e}");
        }
        Ok((b, now()))
    }
}

fn modified(p: &Path) -> Option<f64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    t.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gzip_reads() {
        let raw = b"hello, sky";
        let mut gz = vec![0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 3];
        gz.extend(b"name.txt\0");
        gz.extend(miniz_oxide::deflate::compress_to_vec(raw, 6));
        gz.extend([0; 8]);
        assert_eq!(gunzip(&gz).unwrap(), raw);
        assert!(gunzip(b"plain").is_err());
    }

    #[test]
    fn the_cache_is_fresh_then_refetched() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/skyfeeds-test/cache");
        let _ = std::fs::remove_dir_all(&dir);
        let c = Cache { dir: dir.clone() };
        let (b, _) = c.fresh("a", 60.0, || Ok(b"one".to_vec())).unwrap();
        assert_eq!(b, b"one");
        let (b, _) = c.fresh("a", 60.0, || Ok(b"two".to_vec())).unwrap();
        assert_eq!(b, b"one", "young enough: not fetched again");
        let (b, _) = c.fresh("a", -1.0, || Ok(b"two".to_vec())).unwrap();
        assert_eq!(b, b"two");
        let _ = std::fs::remove_dir_all(dir);
    }
}
