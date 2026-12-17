//! `SKYWATCH_PROFILE=1`: every 10 s a line in the log says where the time
//! went, so the numbers can be read again on any machine:
//!
//! - frames a second, and the CPU milliseconds each stage of a frame took
//!   (the average and the slowest);
//! - the GPU milliseconds of the scene and of the post passes (timestamps,
//!   where the GPU keeps them);
//! - the process's CPU use and its busiest threads, its resident memory;
//! - the bytes a minute each host sent;
//! - draw calls a frame, and the main thread's allocations a frame (counted
//!   only inside a frame, by a thread-local counting allocator);
//! - the first frame and the first aircraft, from the process's start.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Profiling is on (scopes record only then).
static ON: AtomicBool = AtomicBool::new(false);
/// Named scopes' milliseconds in this window: name, sum, most, count.
static SCOPES: Mutex<Vec<(String, f64, f64, u32)>> = Mutex::new(Vec::new());

/// Adds `ms` to the scope `name` (a time measured elsewhere, such as an
/// engine layer's prepare), while profiling.
pub fn record(name: &str, ms: f64) {
    record_in("", name, ms);
}

/// [`record`] under `prefix` and `name` joined (no allocation but the
/// first time a name is seen, and that one not counted).
pub fn record_in(prefix: &str, name: &str, ms: f64) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let is = |s: &str| {
        s.len() == prefix.len() + name.len() && s.starts_with(prefix) && s.ends_with(name)
    };
    if let Ok(mut v) = SCOPES.lock() {
        match v.iter_mut().find(|s| is(&s.0)) {
            Some(s) => {
                s.1 += ms;
                s.2 = s.2.max(ms);
                s.3 += 1;
            }
            None => allocation_counter::opt_out(|| v.push((format!("{prefix}{name}"), ms, ms, 1))),
        }
    }
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Times the code until the guard drops, under `name`, while profiling
/// (finer than a frame's stages: a part of the paint, a layer's feed).
pub fn scope(name: &'static str) -> Scope {
    Scope {
        name,
        at: ON.load(Ordering::Relaxed).then(Instant::now),
    }
}

pub struct Scope {
    name: &'static str,
    at: Option<Instant>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        let Some(at) = self.at else { return };
        record(self.name, at.elapsed().as_secs_f64() * 1000.0);
    }
}

/// How often a line is written.
const EVERY_S: f64 = 10.0;

/// The ticks of the process's CPU clocks a second (Linux's `USER_HZ`).
const TICKS: f64 = 100.0;

#[derive(Default)]
pub struct Profile {
    on: bool,
    /// When this window of frames began.
    at: Option<Instant>,
    frames: u32,
    /// Each stage: its name, milliseconds in all and the most in a frame,
    /// allocations and bytes allocated in all.
    stages: Vec<(&'static str, f64, f64, u64, u64)>,
    /// The scene's and the post passes' GPU milliseconds, summed, and how
    /// many frames had them.
    gpu: [f64; 2],
    gpu_n: u32,
    /// The process's CPU seconds and each thread's, by name, at the window's
    /// start.
    cpu: f64,
    threads: Vec<(String, f64)>,
    /// Bytes from each host at the window's start (the engine's downloads
    /// as one host).
    net: Vec<(String, u64)>,
    first_frame: bool,
    first_aircraft: bool,
    /// Draw calls, allocations and bytes allocated in this window.
    draws: u64,
    allocs: u64,
    alloc_bytes: u64,
    /// The slowest frame's CPU milliseconds (all stages), and how many
    /// frames took over 8 and over 16 ms.
    slowest: f64,
    over: [u32; 2],
    /// This frame's CPU milliseconds so far.
    frame_ms: f64,
}

impl Profile {
    /// On when `SKYWATCH_PROFILE` is set (and not `0`).
    pub fn from_env() -> Profile {
        let on = std::env::var("SKYWATCH_PROFILE").is_ok_and(|v| !v.is_empty() && v != "0");
        ON.store(on, Ordering::Relaxed);
        Profile {
            on,
            ..Profile::default()
        }
    }

    /// A frame's stages start now.
    pub fn begin(&mut self) {
        self.frame_ms = 0.0;
    }

    /// Runs a frame's work, counting its allocations on this thread while
    /// profiling (the stages within count their own too).
    pub fn measure(&mut self, work: impl FnOnce(&mut Profile)) {
        if !self.on {
            work(self);
            return;
        }
        let mut me = std::mem::take(self);
        let info = allocation_counter::measure(|| work(&mut me));
        *self = me;
        self.allocs += info.count_total;
        self.alloc_bytes += info.bytes_total;
    }

    /// Runs the stage `name` of a frame, timing it and counting its
    /// allocations while profiling.
    pub fn stage<R>(&mut self, name: &'static str, mut work: impl FnMut() -> R) -> R {
        if !self.on {
            return work();
        }
        let at = Instant::now();
        let mut out = None;
        let info = allocation_counter::measure(|| out = Some(work()));
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        self.frame_ms += ms;
        match self.stages.iter_mut().find(|s| s.0 == name) {
            Some(s) => {
                s.1 += ms;
                s.2 = s.2.max(ms);
                s.3 += info.count_total;
                s.4 += info.bytes_total;
            }
            None => self
                .stages
                .push((name, ms, ms, info.count_total, info.bytes_total)),
        }
        // `measure` ran the work, so `out` holds its result.
        out.unwrap_or_else(work)
    }

    /// A frame ended: `gpu` is a recent frame's [scene, post] GPU time,
    /// `aircraft` how many planes are tracked, `quality` the level now.
    pub fn end(&mut self, gpu: Option<[f32; 2]>, aircraft: usize, quality: &str) {
        if !self.on {
            return;
        }
        if !self.first_frame {
            self.first_frame = true;
            eprintln!("profile: first frame at {:.2} s", process_age_s());
        }
        if !self.first_aircraft && aircraft > 0 {
            self.first_aircraft = true;
            eprintln!(
                "profile: first aircraft ({aircraft}) at {:.2} s",
                process_age_s()
            );
        }
        let now = Instant::now();
        let Some(at) = self.at else {
            self.restart(now);
            return;
        };
        self.frames += 1;
        self.draws += u64::from(engine::gfx::take_draws());
        self.slowest = self.slowest.max(self.frame_ms);
        if self.frame_ms > 8.0 {
            self.over[0] += 1;
        }
        if self.frame_ms > 16.0 {
            self.over[1] += 1;
        }
        if let Some([s, p]) = gpu {
            self.gpu[0] += f64::from(s);
            self.gpu[1] += f64::from(p);
            self.gpu_n += 1;
        }
        let secs = now.duration_since(at).as_secs_f64();
        if secs < EVERY_S {
            return;
        }
        let n = f64::from(self.frames.max(1));
        let stages = self
            .stages
            .iter()
            .map(|(name, sum, max, allocs, bytes)| {
                format!(
                    "{name} {:.2} ({max:.1}, {:.0} allocs {:.0} KB)",
                    sum / n,
                    *allocs as f64 / n,
                    *bytes as f64 / n / 1024.0
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let total: f64 = self.stages.iter().map(|s| s.1).sum::<f64>() / n;
        let gpu = if self.gpu_n > 0 {
            let g = f64::from(self.gpu_n);
            format!("scene {:.2}, post {:.2}", self.gpu[0] / g, self.gpu[1] / g)
        } else {
            "no timestamps".into()
        };
        let cpu = process_cpu_s();
        let threads = thread_cpu_s();
        let mut busy: Vec<(String, f64)> = threads
            .iter()
            .map(|(name, s)| {
                let was = self
                    .threads
                    .iter()
                    .find(|t| &t.0 == name)
                    .map_or(0.0, |t| t.1);
                (name.clone(), (s - was) / secs * 100.0)
            })
            .filter(|t| t.1 >= 0.5)
            .collect();
        busy.sort_by(|a, b| b.1.total_cmp(&a.1));
        let busy = busy
            .iter()
            .take(5)
            .map(|(name, pc)| format!("{name} {pc:.0}%"))
            .collect::<Vec<_>>()
            .join(", ");
        let net = received();
        let mut per_min: Vec<(String, f64)> = net
            .iter()
            .map(|(h, b)| {
                let was = self.net.iter().find(|n| &n.0 == h).map_or(0, |n| n.1);
                (
                    h.clone(),
                    b.saturating_sub(was) as f64 / 1024.0 / secs * 60.0,
                )
            })
            .filter(|n| n.1 >= 0.1)
            .collect();
        per_min.sort_by(|a, b| b.1.total_cmp(&a.1));
        let net_total: f64 = per_min.iter().map(|n| n.1).sum();
        let net = per_min
            .iter()
            .take(8)
            .map(|(h, kb)| format!("{h} {kb:.0}"))
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "profile: {:.1} fps, quality {quality}, {aircraft} aircraft | cpu ms/frame {total:.2} \
             (slowest {:.1}, {} over 8 ms, {} over 16 ms): {stages} | draws/frame {:.0} | \
             allocs/frame {:.0} ({:.0} KB) | gpu ms {gpu} | process {:.0}% cpu ({busy}) | \
             rss {:.0} MB | net {net_total:.0} KB/min ({net})",
            n / secs,
            self.slowest,
            self.over[0],
            self.over[1],
            self.draws as f64 / n,
            self.allocs as f64 / n,
            self.alloc_bytes as f64 / n / 1024.0,
            (cpu - self.cpu) / secs * 100.0,
            rss_mb().unwrap_or(0.0),
        );
        let scopes = SCOPES
            .lock()
            .map(|mut v| {
                let mut v = std::mem::take(&mut *v);
                v.sort_by(|a, b| b.1.total_cmp(&a.1));
                v.iter()
                    .filter(|s| s.2 >= 0.05)
                    .map(|(name, sum, max, _)| format!("{name} {:.2} ({max:.1})", sum / n))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if !scopes.is_empty() {
            eprintln!("profile: within, ms/frame (slowest): {scopes}");
        }
        self.restart(now);
    }

    fn restart(&mut self, now: Instant) {
        self.at = Some(now);
        self.frames = 0;
        self.stages.clear();
        self.draws = 0;
        self.allocs = 0;
        self.alloc_bytes = 0;
        self.slowest = 0.0;
        self.over = [0; 2];
        engine::gfx::take_draws();
        self.gpu = [0.0; 2];
        self.gpu_n = 0;
        self.cpu = process_cpu_s();
        self.threads = thread_cpu_s();
        self.net = received();
        if let Ok(mut v) = SCOPES.lock() {
            v.clear();
        }
    }
}

/// Bytes from each host since the start: the feeds' hosts and the engine's
/// downloads.
fn received() -> Vec<(String, u64)> {
    let mut v = skyfeeds::net::received();
    v.push(("engine downloads".into(), engine::data::received()));
    v
}

/// The process's resident memory, MB (Linux; none elsewhere).
pub fn rss_mb() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = s.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / 1e6)
}

/// The fields of a `/proc/.../stat` line after its `(name)`, and the name.
fn stat_fields(s: &str) -> Option<(&str, Vec<&str>)> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let name = s.get(open + 1..close)?;
    let rest = s.get(close + 1..)?;
    Some((name, rest.split_whitespace().collect()))
}

/// User and system CPU seconds of a stat line's fields.
fn cpu_of(f: &[&str]) -> Option<f64> {
    // After the name: state is field 3, utime 14, stime 15.
    let u: f64 = f.get(11)?.parse().ok()?;
    let s: f64 = f.get(12)?.parse().ok()?;
    Some((u + s) / TICKS)
}

fn process_cpu_s() -> f64 {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| {
            let (_, f) = stat_fields(&s)?;
            cpu_of(&f)
        })
        .unwrap_or(0.0)
}

/// Seconds since the process started (Linux; 0 elsewhere).
fn process_age_s() -> f64 {
    let start = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| {
            let (_, f) = stat_fields(&s)?;
            // starttime is field 22.
            f.get(19)?.parse::<f64>().ok()
        });
    let up = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok());
    match (start, up) {
        (Some(s), Some(u)) => u - s / TICKS,
        _ => 0.0,
    }
}

/// Each thread name's CPU seconds (threads of one name summed).
fn thread_cpu_s() -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return out;
    };
    for e in dir.flatten() {
        let Ok(s) = std::fs::read_to_string(e.path().join("stat")) else {
            continue;
        };
        let Some((name, f)) = stat_fields(&s) else {
            continue;
        };
        let Some(c) = cpu_of(&f) else {
            continue;
        };
        match out.iter_mut().find(|t| t.0 == name) {
            Some(t) => t.1 += c,
            None => out.push((name.to_string(), c)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stat_line_reads_with_spaces_in_its_name() {
        let line = "42 (load sky (2)) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 9 0 1234 0 0";
        let read = stat_fields(line);
        assert_eq!(read.as_ref().map(|r| r.0), Some("load sky (2)"));
        let f = read.map(|r| r.1).unwrap_or_default();
        assert_eq!(cpu_of(&f), Some(3.0));
        assert_eq!(f.get(19).copied(), Some("1234"));
    }
}
