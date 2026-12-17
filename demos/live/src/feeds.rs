//! The live feeds, streamed: background threads poll each feed as often as
//! its terms allow and publish what they get into one shared [`State`],
//! which the pictures read without ever waiting on the network.
//!
//! - Aircraft: the OpenSky Network's state vectors, anonymously about
//!   every 15 minutes (its daily credit limit for a global request), or
//!   with OAuth client credentials from `OPENSKY_CLIENT_ID` and
//!   `OPENSKY_CLIENT_SECRET` in the environment about every 90 seconds.
//! - Earthquakes of the past day: USGS, every minute.
//! - Fires of the past day: NASA FIRMS (MODIS), every 30 minutes.
//! - The ISS: its position from wheretheiss.at every 5 seconds, its
//!   elements from CelesTrak every 2 hours (CelesTrak's asked-for limit).
//!
//! Until a feed answers, and whenever it fails or is rate limited, its
//! data is the recorded snapshot committed in `live/snapshot/`, and the
//! screen says so. `LIVE_RECORDED=1` plays the snapshot without polling.
//!
//! Times are seconds from the run's origin (the moment the demo loaded).
//! The snapshot is the same feeds in a compact CSV, deflated; the ignored
//! test `record_snapshot` writes a new one from the live feeds.

use std::sync::{Arc, RwLock, Weak};
use std::time::Duration;

const AGENT: &str = "demoscene-demo/0.1";
const LIMIT: u64 = 32 << 20;

pub const OPENSKY: &str = "https://opensky-network.org/api/states/all";
const OPENSKY_TOKEN: &str = "https://auth.opensky-network.org/auth/realms/opensky-network/protocol/openid-connect/token";
pub const USGS: &str = "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson";
pub const FIRMS: &str = "https://firms.modaps.eosdis.nasa.gov/data/active_fire/modis-c6.1/csv/MODIS_C6_1_Global_24h.csv";
pub const CELESTRAK: &str = "https://celestrak.org/NORAD/elements/gp.php?CATNR=25544&FORMAT=TLE";
pub const WHERE_ISS: &str = "https://api.wheretheiss.at/v1/satellites/25544";

/// How often each feed is asked, seconds.
pub const EVERY_OPENSKY_ANON: f64 = 900.0;
pub const EVERY_OPENSKY_AUTH: f64 = 90.0;
pub const EVERY_USGS: f64 = 60.0;
pub const EVERY_FIRMS: f64 = 1800.0;
pub const EVERY_TLE: f64 = 7200.0;
pub const EVERY_ISS: f64 = 5.0;

/// An aircraft in the air at its last report.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    /// Its ICAO 24-bit address (empty in the snapshot).
    pub id: String,
    pub callsign: String,
    pub lat: f32,
    pub lon: f32,
    /// Barometric altitude, metres.
    pub alt: f32,
    /// Ground speed, metres a second.
    pub speed: f32,
    /// True track, degrees clockwise from north.
    pub track: f32,
    /// When the position was reported, seconds from the origin.
    pub dt: f32,
}

/// An earthquake.
#[derive(Clone, Debug, PartialEq)]
pub struct Quake {
    pub id: String,
    pub lat: f32,
    pub lon: f32,
    pub depth_km: f32,
    pub mag: f32,
    /// When it struck, seconds from the origin (negative: before).
    pub dt: f32,
    pub place: String,
}

/// A fire detection: where, and its radiative power (MW).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub lat: f32,
    pub lon: f32,
    pub frp: f32,
}

/// The ISS where wheretheiss.at last saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IssFix {
    pub unix: f64,
    pub lat: f64,
    pub lon: f64,
    pub alt_km: f64,
}

/// One feed's data and where it came from.
#[derive(Clone, Debug)]
pub struct Feed<T> {
    pub data: T,
    /// Live (else the recorded snapshot's).
    pub live: bool,
    /// When the data was last refreshed (Unix seconds; for the snapshot,
    /// when it was recorded).
    pub updated: f64,
    /// Why the last try failed, if it did ("RATE LIMITED").
    pub trouble: Option<String>,
    /// The poller has tried at least once.
    pub tried: bool,
}

impl<T> Feed<T> {
    fn recorded(data: T, at: f64) -> Feed<T> {
        Feed {
            data,
            live: false,
            updated: at,
            trouble: None,
            tried: false,
        }
    }
}

/// Everything known of the world now.
#[derive(Clone, Debug)]
pub struct State {
    /// Bumped on every change.
    pub version: u64,
    /// The run's origin, Unix seconds: every time is from it.
    pub origin: f64,
    /// When the snapshot was recorded.
    pub recorded: f64,
    pub flights: Feed<Vec<Flight>>,
    /// The aircraft as the report before this one had them (for the easing
    /// from one report to the next), and when this report arrived (seconds
    /// from the origin; none for the first).
    pub previous: Vec<Flight>,
    pub refreshed: Option<f64>,
    pub quakes: Feed<Vec<Quake>>,
    /// When each quake was first seen (seconds from the origin; quakes in
    /// the first answer count as seen at minus infinity).
    pub seen: std::collections::HashMap<String, f64>,
    pub fires: Feed<Vec<Fire>>,
    pub tle: Feed<[String; 2]>,
    pub iss: Option<IssFix>,
    pub iss_updated: f64,
}

pub type Shared = Arc<RwLock<State>>;

// ---------------------------------------------------------------- fetching

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(40)))
        .timeout_connect(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// The body of `req`'s answer, or why not (a 429 as "RATE LIMITED" and
/// the seconds to wait, when the server says).
fn answer(req: Result<ureq::http::Response<ureq::Body>, ureq::Error>, url: &str) -> Result<Vec<u8>, (String, Option<f64>)> {
    let mut resp = req.map_err(|e| (format!("{url}: {e}"), None))?;
    let status = resp.status().as_u16();
    if status == 429 {
        let wait = resp
            .headers()
            .get("x-rate-limit-retry-after-seconds")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<f64>().ok());
        return Err(("RATE LIMITED".into(), wait));
    }
    if !(200..300).contains(&status) {
        return Err((format!("{url}: HTTP {status}"), None));
    }
    resp.body_mut().with_config().limit(LIMIT).read_to_vec().map_err(|e| (format!("{url}: {e}"), None))
}

fn fetch(url: &str) -> Result<Vec<u8>, (String, Option<f64>)> {
    answer(agent().get(url).header("User-Agent", AGENT).call(), url)
}

pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// OpenSky's state vectors: (the answer's time, the airborne aircraft
/// with a position), times from `origin`.
pub fn parse_opensky(bytes: &[u8], origin: f64) -> Result<(f64, Vec<Flight>), String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("opensky: {e}"))?;
    let time = v.get("time").and_then(serde_json::Value::as_f64).ok_or("opensky: no time")?;
    let states = v.get("states").and_then(serde_json::Value::as_array).ok_or("opensky: no states")?;
    let mut out = Vec::new();
    for s in states {
        let Some(s) = s.as_array() else { continue };
        let f = |i: usize| s.get(i).and_then(serde_json::Value::as_f64);
        let text = |i: usize| s.get(i).and_then(serde_json::Value::as_str).unwrap_or("").trim().to_string();
        let on_ground = s.get(8).and_then(serde_json::Value::as_bool).unwrap_or(true);
        let (Some(lon), Some(lat)) = (f(5), f(6)) else { continue };
        if on_ground {
            continue;
        }
        let at = f(3).or(f(4)).unwrap_or(time);
        out.push(Flight {
            id: text(0),
            callsign: text(1),
            lat: lat as f32,
            lon: lon as f32,
            alt: f(7).or(f(13)).unwrap_or(0.0).max(0.0) as f32,
            speed: f(9).unwrap_or(0.0) as f32,
            track: f(10).unwrap_or(0.0) as f32,
            dt: (at - origin) as f32,
        });
    }
    if out.is_empty() {
        return Err("opensky: no aircraft".into());
    }
    Ok((time, out))
}

/// USGS's GeoJSON feed, times from `origin`.
pub fn parse_usgs(bytes: &[u8], origin: f64) -> Result<Vec<Quake>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("usgs: {e}"))?;
    let features = v.get("features").and_then(serde_json::Value::as_array).ok_or("usgs: no features")?;
    let mut out = Vec::new();
    for f in features {
        let p = f.get("properties");
        let c = f.pointer("/geometry/coordinates").and_then(serde_json::Value::as_array);
        let get = |i: usize| c.and_then(|c| c.get(i)).and_then(serde_json::Value::as_f64);
        let (Some(lon), Some(lat)) = (get(0), get(1)) else { continue };
        let Some(mag) = p.and_then(|p| p.get("mag")).and_then(serde_json::Value::as_f64) else { continue };
        let Some(ms) = p.and_then(|p| p.get("time")).and_then(serde_json::Value::as_f64) else { continue };
        let place = p.and_then(|p| p.get("place")).and_then(serde_json::Value::as_str).unwrap_or("");
        out.push(Quake {
            id: f.get("id").and_then(serde_json::Value::as_str).unwrap_or("").to_string(),
            lat: lat as f32,
            lon: lon as f32,
            depth_km: get(2).unwrap_or(0.0) as f32,
            mag: mag as f32,
            dt: (ms / 1000.0 - origin) as f32,
            place: clean(place),
        });
    }
    out.sort_by(|a, b| a.dt.total_cmp(&b.dt));
    Ok(out)
}

/// FIRMS's CSV: latitude, longitude and FRP by the header's names.
pub fn parse_firms(bytes: &[u8]) -> Result<Vec<Fire>, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("firms: {e}"))?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().ok_or("firms: empty")?.split(',').collect();
    let col = |name: &str| head.iter().position(|h| h.trim() == name).ok_or(format!("firms: no {name} column"));
    let (la, lo, fr) = (col("latitude")?, col("longitude")?, col("frp")?);
    let mut out = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let num = |i: usize| f.get(i).and_then(|s| s.trim().parse::<f32>().ok());
        if let (Some(lat), Some(lon), Some(frp)) = (num(la), num(lo), num(fr)) {
            out.push(Fire { lat, lon, frp });
        }
    }
    if out.is_empty() {
        return Err("firms: no fires".into());
    }
    Ok(out)
}

/// A TLE answer: its two element lines.
pub fn parse_tle(bytes: &[u8]) -> Result<[String; 2], String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("tle: {e}"))?;
    let l1 = text.lines().find(|l| l.starts_with("1 ")).ok_or("tle: no line 1")?;
    let l2 = text.lines().find(|l| l.starts_with("2 ")).ok_or("tle: no line 2")?;
    let tle = [l1.trim_end().to_string(), l2.trim_end().to_string()];
    crate::orbit::Orbit::new(&tle)?;
    Ok(tle)
}

/// wheretheiss.at's answer.
pub fn parse_iss(bytes: &[u8]) -> Result<IssFix, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("iss: {e}"))?;
    let f = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).ok_or(format!("iss: no {k}"));
    Ok(IssFix {
        unix: f("timestamp")?,
        lat: f("latitude")?,
        lon: f("longitude")?,
        alt_km: f("altitude")?,
    })
}

/// Text the dot-matrix font can draw: upper case, the rest dropped.
pub fn clean(s: &str) -> String {
    s.chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_alphanumeric() || " .,:-/+%".contains(*c))
        .collect()
}

// ---------------------------------------------------------------- the snapshot

const SNAP_META: &[u8] = include_bytes!("../snapshot/meta.txt");
const SNAP_FLIGHTS: &[u8] = include_bytes!("../snapshot/flights.csv.z");
const SNAP_QUAKES: &[u8] = include_bytes!("../snapshot/quakes.csv.z");
const SNAP_FIRES: &[u8] = include_bytes!("../snapshot/fires.csv.z");
const SNAP_TLE: &[u8] = include_bytes!("../snapshot/iss.tle");

fn inflate(bytes: &[u8]) -> Result<String, String> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(bytes).map_err(|e| format!("snapshot: {e:?}"))?;
    String::from_utf8(raw).map_err(|e| format!("snapshot: {e}"))
}

fn num(f: &[&str], i: usize) -> Result<f32, String> {
    f.get(i)
        .ok_or(format!("snapshot: short row {f:?}"))?
        .parse::<f32>()
        .map_err(|e| format!("snapshot: {f:?}: {e}"))
}

/// The recorded snapshot: when it was recorded, and its feeds with times
/// from `origin`.
pub struct Snapshot {
    pub time: f64,
    pub flights: Vec<Flight>,
    pub quakes: Vec<Quake>,
    pub fires: Vec<Fire>,
    pub tle: [String; 2],
}

pub fn snapshot(origin: f64) -> Result<Snapshot, String> {
    let meta = std::str::from_utf8(SNAP_META).map_err(|e| format!("snapshot: {e}"))?;
    let time = meta
        .lines()
        .find_map(|l| l.strip_prefix("time "))
        .ok_or("snapshot: no time")?
        .trim()
        .parse::<f64>()
        .map_err(|e| format!("snapshot time: {e}"))?;
    let shift = (time - origin) as f32;
    let mut flights = Vec::new();
    for l in inflate(SNAP_FLIGHTS)?.lines() {
        let f: Vec<&str> = l.split(',').collect();
        flights.push(Flight {
            id: String::new(),
            callsign: f.first().copied().unwrap_or("").to_string(),
            lat: num(&f, 1)?,
            lon: num(&f, 2)?,
            alt: num(&f, 3)?,
            speed: num(&f, 4)?,
            track: num(&f, 5)?,
            dt: num(&f, 6)? + shift,
        });
    }
    let mut quakes = Vec::new();
    for l in inflate(SNAP_QUAKES)?.lines() {
        let f: Vec<&str> = l.split(',').collect();
        let dt = num(&f, 4)?;
        quakes.push(Quake {
            id: format!("snapshot {dt}"),
            lat: num(&f, 0)?,
            lon: num(&f, 1)?,
            depth_km: num(&f, 2)?,
            mag: num(&f, 3)?,
            dt: dt + shift,
            place: f.get(5..).map(|p| p.join(",")).unwrap_or_default(),
        });
    }
    let mut fires = Vec::new();
    for l in inflate(SNAP_FIRES)?.lines() {
        let f: Vec<&str> = l.split(',').collect();
        fires.push(Fire {
            lat: num(&f, 0)?,
            lon: num(&f, 1)?,
            frp: num(&f, 2)?,
        });
    }
    Ok(Snapshot {
        time,
        flights,
        quakes,
        fires,
        tle: parse_tle(SNAP_TLE)?,
    })
}

/// A snapshot as files: (file name, contents), its times from its own
/// moment.
#[cfg(test)]
pub fn snapshot_files(s: &Snapshot) -> Vec<(&'static str, Vec<u8>)> {
    let deflate = |s: String| miniz_oxide::deflate::compress_to_vec_zlib(s.as_bytes(), 10);
    let mut fl = String::new();
    for x in &s.flights {
        fl += &format!("{},{:.3},{:.3},{:.0},{:.0},{:.0},{:.0}\n", clean(&x.callsign).replace(',', ""), x.lat, x.lon, x.alt, x.speed, x.track, x.dt);
    }
    let mut q = String::new();
    for x in &s.quakes {
        q += &format!("{:.3},{:.3},{:.1},{:.2},{:.0},{}\n", x.lat, x.lon, x.depth_km, x.mag, x.dt, x.place);
    }
    let mut fi = String::new();
    for x in &s.fires {
        fi += &format!("{:.3},{:.3},{:.1}\n", x.lat, x.lon, x.frp);
    }
    vec![
        ("meta.txt", format!("time {:.0}\n", s.time).into_bytes()),
        ("flights.csv.z", deflate(fl)),
        ("quakes.csv.z", deflate(q)),
        ("fires.csv.z", deflate(fi)),
        ("iss.tle", format!("{}\n{}\n", s.tle[0], s.tle[1]).into_bytes()),
    ]
}

// ---------------------------------------------------------------- the state and its pollers

impl State {
    /// The snapshot, recorded, at `origin`.
    pub fn recorded(origin: f64) -> Result<State, String> {
        let s = snapshot(origin)?;
        Ok(State {
            version: 0,
            origin,
            recorded: s.time,
            flights: Feed::recorded(s.flights, s.time),
            previous: Vec::new(),
            refreshed: None,
            quakes: Feed::recorded(s.quakes, s.time),
            seen: std::collections::HashMap::new(),
            fires: Feed::recorded(s.fires, s.time),
            tle: Feed::recorded(s.tle, s.time),
            iss: None,
            iss_updated: 0.0,
        })
    }

    /// A new aircraft report: the last one kept for the easing (the
    /// snapshot's, having no addresses, fade out as the live ones fade in).
    pub fn set_flights(&mut self, flights: Vec<Flight>, at: f64) {
        self.previous = std::mem::take(&mut self.flights.data);
        self.refreshed = Some(at - self.origin);
        self.flights = Feed {
            data: flights,
            live: true,
            updated: at,
            trouble: None,
            tried: true,
        };
        self.version += 1;
    }

    /// A new list of the day's quakes: the ones not seen before marked
    /// with when they came.
    pub fn set_quakes(&mut self, quakes: Vec<Quake>, at: f64) {
        let first = !self.quakes.live;
        let when = if first { f64::NEG_INFINITY } else { at - self.origin };
        for q in &quakes {
            self.seen.entry(q.id.clone()).or_insert(when);
        }
        self.quakes = Feed {
            data: quakes,
            live: true,
            updated: at,
            trouble: None,
            tried: true,
        };
        self.version += 1;
    }
}

/// Does what's polled still matter (the demo still holds the state)?
fn alive(w: &Weak<RwLock<State>>) -> bool {
    w.strong_count() > 0
}

/// Sleeps `secs`, a second at a time, while the state is held.
fn wait(w: &Weak<RwLock<State>>, secs: f64) -> bool {
    let mut left = secs;
    while left > 0.0 {
        if !alive(w) {
            return false;
        }
        std::thread::sleep(Duration::from_secs_f64(left.min(1.0)));
        left -= 1.0;
    }
    alive(w)
}

fn with(w: &Weak<RwLock<State>>, f: impl FnOnce(&mut State)) {
    if let Some(s) = w.upgrade()
        && let Ok(mut g) = s.write()
    {
        f(&mut g);
    }
}

/// Marks feed `pick` of the state as failed for `why`.
fn trouble<T>(w: &Weak<RwLock<State>>, why: &str, pick: impl FnOnce(&mut State) -> &mut Feed<T>) {
    eprintln!("live: {why}");
    with(w, |s| {
        let f = pick(s);
        f.trouble = Some(if why == "RATE LIMITED" { why.to_string() } else { "OFFLINE".to_string() });
        f.tried = true;
        s.version += 1;
    });
}

/// An OAuth token for OpenSky's client credentials, and when it expires.
fn opensky_token(id: &str, secret: &str) -> Result<(String, f64), String> {
    let r = agent()
        .post(OPENSKY_TOKEN)
        .header("User-Agent", AGENT)
        .send_form([("grant_type", "client_credentials"), ("client_id", id), ("client_secret", secret)]);
    let body = answer(r, OPENSKY_TOKEN).map_err(|e| e.0)?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("opensky token: {e}"))?;
    let token = v.get("access_token").and_then(serde_json::Value::as_str).ok_or("opensky token: none")?;
    let life = v.get("expires_in").and_then(serde_json::Value::as_f64).unwrap_or(1800.0);
    Ok((token.to_string(), now() + life - 60.0))
}

fn poll_opensky(w: Weak<RwLock<State>>, origin: f64) {
    let creds = match (std::env::var("OPENSKY_CLIENT_ID"), std::env::var("OPENSKY_CLIENT_SECRET")) {
        (Ok(id), Ok(secret)) if !id.is_empty() && !secret.is_empty() => Some((id, secret)),
        _ => None,
    };
    let every = if creds.is_some() { EVERY_OPENSKY_AUTH } else { EVERY_OPENSKY_ANON };
    let mut token: Option<(String, f64)> = None;
    loop {
        let mut req = agent().get(OPENSKY).header("User-Agent", AGENT);
        if let Some((id, secret)) = &creds {
            if token.as_ref().is_none_or(|t| t.1 < now()) {
                token = opensky_token(id, secret).map_err(|e| eprintln!("live: {e}")).ok();
            }
            if let Some((t, _)) = &token {
                req = req.header("Authorization", &format!("Bearer {t}"));
            }
        }
        let mut next = every;
        match answer(req.call(), OPENSKY).and_then(|b| parse_opensky(&b, origin).map_err(|e| (e, None))) {
            Ok((time, flights)) => with(&w, |s| s.set_flights(flights, time)),
            Err((why, retry)) => {
                trouble(&w, &why, |s| &mut s.flights);
                next = retry.unwrap_or(every).clamp(60.0, 3600.0);
            }
        }
        if !wait(&w, next) {
            return;
        }
    }
}

/// Polls `url` every `every` seconds, handing each answer to `put`.
fn poll<T>(w: Weak<RwLock<State>>, url: &'static str, every: f64, parse: impl Fn(&[u8]) -> Result<T, String>, put: impl Fn(&mut State, T, f64), pick: fn(&mut State) -> &mut Feed<T>) {
    loop {
        let mut next = every;
        match fetch(url).and_then(|b| parse(&b).map_err(|e| (e, None))) {
            Ok(v) => with(&w, |s| put(s, v, now())),
            Err((why, retry)) => {
                trouble(&w, &why, pick);
                next = retry.unwrap_or(every).clamp(every, 3600.0);
            }
        }
        if !wait(&w, next) {
            return;
        }
    }
}

fn live<T>(f: &mut Feed<T>, data: T, at: f64) {
    *f = Feed {
        data,
        live: true,
        updated: at,
        trouble: None,
        tried: true,
    };
}

fn poll_iss(w: Weak<RwLock<State>>) {
    loop {
        match fetch(WHERE_ISS).and_then(|b| parse_iss(&b).map_err(|e| (e, None))) {
            Ok(fix) => with(&w, |s| {
                s.iss = Some(fix);
                s.iss_updated = now();
            }),
            Err((why, _)) => eprintln!("live: {why}"),
        }
        if !wait(&w, EVERY_ISS) {
            return;
        }
    }
}

/// The state, starting from the snapshot, with its pollers running (none
/// with `LIVE_RECORDED` set). They stop once nothing holds the state.
pub fn start() -> Result<Shared, String> {
    let origin = now();
    let state = Arc::new(RwLock::new(State::recorded(origin)?));
    if std::env::var_os("LIVE_RECORDED").is_some() {
        eprintln!("live: LIVE_RECORDED is set: playing the recorded snapshot");
        if let Ok(mut s) = state.write() {
            s.flights.tried = true;
            s.quakes.tried = true;
            s.fires.tried = true;
            s.tle.tried = true;
        }
        return Ok(state);
    }
    let spawn = |name: &str, f: Box<dyn FnOnce() + Send>| {
        if let Err(e) = std::thread::Builder::new().name(format!("live {name}")).spawn(f) {
            eprintln!("live: cannot poll {name}: {e}");
        }
    };
    let w = Arc::downgrade(&state);
    let o = origin;
    let w1 = w.clone();
    spawn("aircraft", Box::new(move || poll_opensky(w1, o)));
    let w2 = w.clone();
    spawn(
        "quakes",
        Box::new(move || poll(w2, USGS, EVERY_USGS, move |b| parse_usgs(b, o), |s, v, at| s.set_quakes(v, at), |s| &mut s.quakes)),
    );
    let w3 = w.clone();
    spawn(
        "fires",
        Box::new(move || {
            poll(
                w3,
                FIRMS,
                EVERY_FIRMS,
                parse_firms,
                |s, v, at| {
                    live(&mut s.fires, v, at);
                    s.version += 1;
                },
                |s| &mut s.fires,
            )
        }),
    );
    let w4 = w.clone();
    spawn(
        "elements",
        Box::new(move || {
            poll(
                w4,
                CELESTRAK,
                EVERY_TLE,
                parse_tle,
                |s, v, at| {
                    live(&mut s.tle, v, at);
                    s.version += 1;
                },
                |s| &mut s.tle,
            )
        }),
    );
    spawn("iss", Box::new(move || poll_iss(w)));
    Ok(state)
}

/// Waits up to `secs` for every feed's first try.
pub fn first_round(state: &Shared, secs: f64) {
    let t0 = now();
    while now() - t0 < secs {
        let done = state
            .read()
            .map(|s| s.flights.tried && s.quakes.tried && s.fires.tried && s.tle.tried)
            .unwrap_or(true);
        if done {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The committed snapshot decodes, and is a real busy moment.
    #[test]
    fn the_snapshot_plays() {
        let s = snapshot(0.0).unwrap();
        assert!(s.flights.len() > 1000, "{} flights", s.flights.len());
        assert!(!s.quakes.is_empty() && s.fires.len() > 100);
        let t = s.time as f32;
        assert!(s.quakes.iter().all(|q| q.dt - t <= 60.0 && q.dt - t > -2.0 * 86400.0));
        assert!(s.time > 1.7e9);
    }

    #[test]
    fn feeds_parse() {
        let os = br#"{"time":100,"states":[["a","BAW1  ","UK",99,99,-0.5,51.5,10000.0,false,230.0,90.0,0,null,10100.0,"1",false,0],["b","X","UK",99,99,1.0,2.0,0.0,true,0,0,0,null,0,"1",false,0],["c","Y","UK",null,99,null,null,null,false,0,0,0,null,0,"1",false,0]]}"#;
        let (t, f) = parse_opensky(os, 90.0).unwrap();
        assert_eq!(t, 100.0);
        assert_eq!(f.len(), 1, "on the ground and unplaced are dropped");
        assert_eq!((f[0].id.as_str(), f[0].callsign.as_str(), f[0].dt), ("a", "BAW1", 9.0));
        let us = br#"{"features":[{"id":"q1","properties":{"mag":4.5,"time":50000,"place":"10 km N of Caf\u00e9"},"geometry":{"coordinates":[10.0,20.0,5.0]}}]}"#;
        let q = parse_usgs(us, 100.0).unwrap();
        assert_eq!((q[0].mag, q[0].dt, q[0].place.as_str(), q[0].id.as_str()), (4.5, -50.0, "10 KM N OF CAF", "q1"));
        let fi = parse_firms(b"latitude,longitude,brightness,frp\n1.5,2.5,300,12.5\nbad\n").unwrap();
        assert_eq!(fi, vec![Fire { lat: 1.5, lon: 2.5, frp: 12.5 }]);
        let iss = parse_iss(br#"{"latitude":-32.2,"longitude":73.8,"altitude":433.2,"timestamp":1794699762}"#).unwrap();
        assert_eq!((iss.lat, iss.alt_km), (-32.2, 433.2));
    }

    /// A refresh keeps the report before it to ease from (not the
    /// snapshot's), and a quake list marks only the new ones as new.
    #[test]
    fn refreshes_keep_what_came_before() {
        let mut s = State::recorded(1000.0).unwrap();
        let plane = |lat: f32| Flight {
            id: "a".into(),
            callsign: "X".into(),
            lat,
            lon: 0.0,
            alt: 1.0,
            speed: 1.0,
            track: 0.0,
            dt: 0.0,
        };
        s.set_flights(vec![plane(1.0)], 1010.0);
        assert!(s.previous.len() > 1000 && s.previous.iter().all(|f| f.id.is_empty()), "the snapshot's, to fade out");
        assert!(s.refreshed == Some(10.0) && s.flights.live);
        s.set_flights(vec![plane(2.0)], 1100.0);
        assert_eq!(s.previous, vec![plane(1.0)]);
        assert_eq!(s.refreshed, Some(100.0));
        let q = |id: &str| Quake {
            id: id.into(),
            lat: 0.0,
            lon: 0.0,
            depth_km: 1.0,
            mag: 3.0,
            dt: 0.0,
            place: String::new(),
        };
        s.set_quakes(vec![q("a")], 1010.0);
        s.set_quakes(vec![q("a"), q("b")], 1070.0);
        assert_eq!(s.seen.get("a"), Some(&f64::NEG_INFINITY));
        assert_eq!(s.seen.get("b"), Some(&70.0));
    }

    /// Writes a new snapshot from the live feeds (run by hand:
    /// `cargo test -p live record_snapshot -- --ignored`).
    #[test]
    #[ignore]
    fn record_snapshot() {
        let origin = now();
        let (time, flights) = parse_opensky(&fetch(OPENSKY).unwrap(), origin).unwrap();
        let shift = (time - origin) as f32;
        let s = Snapshot {
            time,
            flights: flights
                .into_iter()
                .map(|mut x| {
                    x.dt -= shift;
                    x
                })
                .collect(),
            quakes: parse_usgs(&fetch(USGS).unwrap(), time).unwrap(),
            fires: parse_firms(&fetch(FIRMS).unwrap()).unwrap(),
            tle: parse_tle(&fetch(CELESTRAK).unwrap()).unwrap(),
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("snapshot");
        for (name, bytes) in snapshot_files(&s) {
            std::fs::write(dir.join(name), bytes).unwrap();
        }
    }
}
