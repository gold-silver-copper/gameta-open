//! The download cache's size limit (settings, "Download cache"): when the
//! data directory holds more, files are removed on a thread, expired
//! copies first, then map tiles not used for longest, then other downloads
//! not used for longest. What the viewer made is never removed: the house
//! log, the lookups already answered, the feeds' daily quotas (the
//! settings live elsewhere, in the config directory).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A file in the cache.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: PathBuf,
    pub bytes: u64,
    /// When it was last read or written, Unix seconds.
    pub used: f64,
    pub kind: Kind,
}

/// What a file is, in the order files are removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A feed's copy untouched for a month (its feed has moved on), or a
    /// download cut off half-way.
    Expired,
    /// One tile of a map (`z_x_y.ext`).
    Tile,
    /// Any other download.
    Other,
    /// The viewer's own: never removed.
    Kept,
}

/// A feed's copy is expired after this long untouched, seconds.
const EXPIRED_S: f64 = 30.0 * 86_400.0;

/// What `rel` (a path under the data directory) is, last used at `used`.
pub fn kind(rel: &Path, used: f64, now: f64) -> Kind {
    let name = rel
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let in_dir = |d: &str| rel.components().any(|c| c.as_os_str() == d);
    if name.starts_with("house-log") || name.starts_with("lookups") || in_dir("quota") {
        return Kind::Kept;
    }
    if name.ends_with(".part") && now - used > 86_400.0 {
        return Kind::Expired;
    }
    let stem = name.split('.').next().unwrap_or("");
    let parts: Vec<&str> = stem.split('_').collect();
    if parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Kind::Tile;
    }
    if in_dir("skyfeeds") && now - used > EXPIRED_S {
        return Kind::Expired;
    }
    Kind::Other
}

/// The files to remove so the rest fit in `limit` bytes: by kind (expired,
/// tiles, others), the least recently used first; never a kept one.
pub fn to_remove(files: &[File], limit: u64) -> Vec<&File> {
    let total: u64 = files.iter().map(|f| f.bytes).sum();
    let mut over = total.saturating_sub(limit);
    let mut order: Vec<&File> = files.iter().filter(|f| f.kind != Kind::Kept).collect();
    order.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.used.total_cmp(&b.used)));
    let mut out = Vec::new();
    for f in order {
        if over == 0 {
            break;
        }
        over = over.saturating_sub(f.bytes);
        out.push(f);
    }
    out
}

/// Every file under `root`, with its kind.
fn list(root: &Path, now: f64) -> Vec<File> {
    let mut out = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            let path = e.path();
            if meta.is_dir() {
                dirs.push(path);
                continue;
            }
            let secs = |t: std::io::Result<std::time::SystemTime>| {
                t.ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0.0, |d| d.as_secs_f64())
            };
            let used = secs(meta.accessed()).max(secs(meta.modified()));
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push(File {
                kind: kind(&rel, used, now),
                path,
                bytes: meta.len(),
                used,
            });
        }
    }
    out
}

/// Brings `root` under `limit` bytes (0: no limit); returns the bytes it
/// holds after.
pub fn prune(root: &Path, limit: u64) -> u64 {
    let now = skyfeeds::net::now();
    let files = list(root, now);
    let total: u64 = files.iter().map(|f| f.bytes).sum();
    if limit == 0 || total <= limit {
        return total;
    }
    let mut freed = 0;
    let mut n = 0;
    for f in to_remove(&files, limit) {
        if std::fs::remove_file(&f.path).is_ok() {
            freed += f.bytes;
            n += 1;
        }
    }
    eprintln!(
        "skywatch: the download cache held {:.0} MB, over its {:.0} MB: removed {n} files ({:.0} MB)",
        total as f64 / 1e6,
        limit as f64 / 1e6,
        freed as f64 / 1e6
    );
    total - freed
}

/// Keeps the data directory under the limit `limit_mb` holds (megabytes, 0
/// for none) on a thread: at the start and every 30 minutes; `used` is the
/// size it found last.
pub fn keep_under(limit_mb: Arc<AtomicU64>, used: Arc<AtomicU64>) {
    let root = engine::assets::data_root();
    let spawned = std::thread::Builder::new()
        .name("skywatch cache".into())
        .spawn(move || {
            loop {
                let limit = limit_mb.load(Ordering::Relaxed) * 1_000_000;
                used.store(prune(&root, limit), Ordering::Relaxed);
                // A changed limit is acted on within a minute.
                for _ in 0..30 {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    if limit_mb.load(Ordering::Relaxed) * 1_000_000 != limit {
                        break;
                    }
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("skywatch: no cache limit: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(path: &str, mb: u64, used: f64, now: f64) -> File {
        File {
            path: PathBuf::from(path),
            bytes: mb * 1_000_000,
            used,
            kind: kind(Path::new(path), used, now),
        }
    }

    /// Files sort into their kinds; the viewer's own are kept whatever
    /// their age.
    #[test]
    fn kinds() {
        let now = 100.0 * 86_400.0;
        let old = now - 60.0 * 86_400.0;
        assert_eq!(
            kind(Path::new("terrarium/13_1409_3307.png"), now, now),
            Kind::Tile
        );
        assert_eq!(kind(Path::new("s2/12_704_1653.jpg"), old, now), Kind::Tile);
        assert_eq!(
            kind(Path::new("skyfeeds/smoke/2026-09-01.kml"), old, now),
            Kind::Expired
        );
        assert_eq!(
            kind(Path::new("skyfeeds/smoke/2026-11-15.kml"), now, now),
            Kind::Other
        );
        assert_eq!(
            kind(Path::new("blue_marble_3840.jpg"), old, now),
            Kind::Other
        );
        assert_eq!(kind(Path::new("x/a.part"), old, now), Kind::Expired);
        for kept in [
            "skyfeeds/house-log.jsonl",
            "skyfeeds/lookups.jsonl",
            "skyfeeds/quota/opensky-states.txt",
        ] {
            assert_eq!(kind(Path::new(kept), old, now), Kind::Kept, "{kept}");
        }
    }

    /// Expired copies go first, then tiles least recently used first, then
    /// other downloads; only as many as bring it under the limit; the
    /// viewer's own never, even when nothing else is left.
    #[test]
    fn what_goes_first_and_what_never_goes() {
        let now = 100.0 * 86_400.0;
        let day = 86_400.0;
        let files = vec![
            f("skyfeeds/house-log.jsonl", 50, 0.0, now),
            f("skyfeeds/lookups.jsonl", 50, 0.0, now),
            f("blue_marble_3840.jpg", 100, now - 2.0 * day, now),
            f("terrarium/4_1_1.png", 100, now - 3.0 * day, now),
            f("terrarium/13_9_9.png", 100, now - 9.0 * day, now),
            f("skyfeeds/nws/old.json", 100, now - 40.0 * day, now),
        ];
        let names = |v: Vec<&File>| -> Vec<String> {
            v.iter().map(|f| f.path.display().to_string()).collect()
        };
        assert!(to_remove(&files, 500_000_000).is_empty(), "under the limit");
        assert_eq!(
            names(to_remove(&files, 400_000_000)),
            ["skyfeeds/nws/old.json"]
        );
        assert_eq!(
            names(to_remove(&files, 300_000_000)),
            ["skyfeeds/nws/old.json", "terrarium/13_9_9.png"]
        );
        let all = names(to_remove(&files, 0));
        assert_eq!(
            all,
            [
                "skyfeeds/nws/old.json",
                "terrarium/13_9_9.png",
                "terrarium/4_1_1.png",
                "blue_marble_3840.jpg"
            ]
        );
        assert!(
            !all.iter()
                .any(|p| p.contains("house-log") || p.contains("lookups"))
        );
    }

    /// On disk: a directory over its limit loses its oldest tile, keeps its
    /// house log.
    #[test]
    fn prunes_a_directory() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("skywatch-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("skyfeeds"))?;
        std::fs::create_dir_all(root.join("tiles"))?;
        std::fs::write(root.join("skyfeeds/house-log.jsonl"), vec![0u8; 3000])?;
        let old = root.join("tiles/1_0_0.png");
        std::fs::write(&old, vec![0u8; 2000])?;
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(5 * 86_400);
        let fh = std::fs::File::options().write(true).open(&old)?;
        fh.set_times(std::fs::FileTimes::new().set_accessed(t).set_modified(t))?;
        drop(fh);
        std::fs::write(root.join("tiles/1_1_0.png"), vec![0u8; 2000])?;
        let left = prune(&root, 6000);
        assert_eq!(left, 5000);
        assert!(!old.exists() && root.join("tiles/1_1_0.png").exists());
        assert!(root.join("skyfeeds/house-log.jsonl").exists());
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
