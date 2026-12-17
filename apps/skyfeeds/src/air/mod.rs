//! Aviation beyond the aircraft positions: the whole world's emergencies,
//! military, privacy-listed and rare aircraft and world-wide search
//! ([`world`]); why flights are late (FAA NAS status, [`nas`]); temporary
//! flight restrictions ([`tfr`]); airspace as 3D shells ([`airspace`]);
//! airways, waypoints, beacons and frequencies ([`nav`]); pilot reports
//! and weather advisories ([`reports`]); the FAA registry ([`registry`]);
//! what each type is ([`types`]); who flies where ([`routes`]); what each
//! aircraft is doing ([`phase`]); and the house log ([`log`]).
//!
//! Each source polls on its own thread like the rest of the feeds, and
//! shows in [`crate::Feeds::status`] under its own [`crate::Source`].

pub mod airspace;
pub mod log;
pub mod nas;
pub mod nav;
pub mod parse;
pub mod phase;
pub mod registry;
pub mod reports;
pub mod routes;
pub mod tfr;
pub mod types;
pub mod world;

use crate::geo::{self, LatLon};
use crate::lookup::Answer;
use crate::net::{self, Fail, now};
use crate::{Feeds, Got, Hub, Slot, Source, run};
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

/// How often each aviation source is asked, seconds (the house log looks
/// at the traffic this often too).
pub fn every(s: Source) -> Option<f64> {
    Some(match s {
        Source::WorldWatch => world::EVERY,
        Source::NasStatus => nas::EVERY,
        Source::Tfrs => tfr::EVERY,
        Source::FaaAirspace | Source::OpenAip | Source::Navigation => 60.0,
        Source::PilotReports => reports::EVERY,
        Source::Registry | Source::StaticRoutes => 2.0,
        Source::AircraftTypes => types::EVERY,
        Source::HouseLog => 5.0,
        _ => return None,
    })
}

/// Questions asked on demand and their answers, kept a while.
struct Asks<K, T> {
    answers: HashMap<K, (f64, Option<Arc<T>>)>,
    queue: VecDeque<K>,
}

impl<K: Clone + Eq + Hash, T> Default for Asks<K, T> {
    fn default() -> Self {
        Asks {
            answers: HashMap::new(),
            queue: VecDeque::new(),
        }
    }
}

impl<K: Clone + Eq + Hash, T> Asks<K, T> {
    fn get(&mut self, k: K, now: f64, life: f64, miss_life: f64) -> Answer<T> {
        match self.answers.get(&k) {
            Some((t, Some(v))) if now - t < life => Answer::Known(v.clone()),
            Some((t, None)) if now - t < miss_life => Answer::Unknown,
            _ => {
                if !self.queue.contains(&k) {
                    self.queue.push_front(k);
                    self.queue.truncate(32);
                }
                Answer::Pending
            }
        }
    }

    /// Records an answer; past [`MAX_ASKED`] the oldest are forgotten
    /// (asked again if they come back).
    fn answer(&mut self, k: K, now: f64, v: Option<T>) {
        self.answers.insert(k, (now, v.map(Arc::new)));
        crate::lookup::keep_newest(&mut self.answers, MAX_ASKED);
    }
}

/// The most answers an [`Asks`] keeps.
const MAX_ASKED: usize = 4096;

/// A hexdb.io route.
#[derive(Clone, Debug, PartialEq)]
pub struct HexdbRoute {
    pub origin: String,
    pub destination: String,
    /// When hexdb last saw the flight on it, Unix seconds.
    pub seen: Option<f64>,
}

/// The aviation sources' state on the hub.
pub(crate) struct Air {
    world: Mutex<world::World>,
    nas: Slot<Vec<nas::AirportStatus>>,
    tfrs: Slot<Vec<tfr::Tfr>>,
    faa_airspace: Slot<Vec<airspace::Airspace>>,
    openaip: Slot<Vec<airspace::Airspace>>,
    airways: Slot<Vec<nav::Airway>>,
    waypoints: Slot<Vec<nav::Waypoint>>,
    navaids: Slot<Vec<nav::Navaid>>,
    frequencies: Slot<HashMap<String, Vec<nav::Frequency>>>,
    reports: Slot<Vec<reports::Report>>,
    cwas: Slot<Vec<reports::Cwa>>,
    registry: Mutex<Asks<u32, registry::Registration>>,
    types: Slot<HashMap<String, types::TypeInfo>>,
    routes: Slot<routes::Routes>,
    hexdb: Mutex<Asks<String, HexdbRoute>>,
    log: Mutex<log::HouseLog>,
}

impl Air {
    pub(crate) fn new() -> Air {
        Air {
            world: Mutex::new(world::World::default()),
            nas: Slot::new(),
            tfrs: Slot::new(),
            faa_airspace: Slot::new(),
            openaip: Slot::new(),
            airways: Slot::new(),
            waypoints: Slot::new(),
            navaids: Slot::new(),
            frequencies: Slot::new(),
            reports: Slot::new(),
            cwas: Slot::new(),
            registry: Mutex::new(Asks::default()),
            types: Slot::new(),
            routes: Slot::new(),
            hexdb: Mutex::new(Asks::default()),
            log: Mutex::new(log::HouseLog::default()),
        }
    }
}

/// The User-Agent: the project, and the contact the settings carry.
fn agent(hub: &Hub) -> String {
    let c = hub.cfg.contact.as_deref().unwrap_or(crate::photo::CONTACT);
    format!("{} (+{c})", net::USER_AGENT)
}

fn get(hub: &Hub, url: &str) -> Result<Vec<u8>, Fail> {
    let ua = agent(hub);
    net::get(url, &[("User-Agent", ua.as_str())])
}

/// GETs `url` through the platform's TLS library: the FAA's TFR and NAS
/// status servers (behind Akamai) refuse rustls' handshake, while the
/// same request over OpenSSL is answered.
pub fn get_platform_tls(url: &str, ua: &str) -> Result<Vec<u8>, Fail> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .user_agent(ua)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut r = agent
        .get(url)
        .call()
        .map_err(|e| Fail::Net(format!("{url}: {e}")))?;
    let status = r.status().as_u16();
    match status {
        429 => Err(Fail::RateLimited { retry: None }),
        401 | 403 => Err(Fail::Refused(url.to_string())),
        s if !(200..300).contains(&s) => Err(Fail::Http(s, url.to_string())),
        _ => r
            .body_mut()
            .with_config()
            .limit(32 << 20)
            .read_to_vec()
            .map_err(|e| Fail::Net(format!("{url}: {e}"))),
    }
}

fn get_faa(hub: &Hub, url: &str) -> Result<Vec<u8>, Fail> {
    get_platform_tls(url, &agent(hub))
}

fn got(items: usize, updated: f64) -> Result<Got, Fail> {
    Ok(Got { items, updated })
}

/// Starts every aviation poller.
pub(crate) fn start(w: &Weak<Hub>, hub: &Hub) {
    if let Some((b, _)) = hub.cfg.cache.read(log::FILE)
        && let Ok(mut l) = hub.air.log.lock()
    {
        *l = log::HouseLog::load(&String::from_utf8_lossy(&b));
    }
    start_world(w, hub);
    start_status(w);
    start_tiles(w);
    start_lookups(w);
    start_house_log(w);
}

// ---------------------------------------------------------------- world

fn start_world(w: &Weak<Hub>, hub: &Hub) {
    let ledger = Mutex::new(crate::Ledger::load(&hub.cfg.cache, "adsblol-world"));
    run(
        w.clone(),
        Source::WorldWatch,
        world::EVERY,
        move |hub: &Hub| {
            let t = now();
            let spent = ledger.lock().map(|mut l| l.day(t)).unwrap_or(f64::INFINITY);
            let lol_ok = spent + 1.0 <= world::LOL_DAILY * 0.95;
            let q = hub
                .air
                .world
                .lock()
                .ok()
                .and_then(|mut w| w.next(t, |s| s == world::Service::AdsbFi || lol_ok));
            let count = |hub: &Hub| hub.air.world.lock().map(|w| w.len()).unwrap_or(0);
            let Some(q) = q else {
                return got(count(hub), t);
            };
            let (service, url) = q.url();
            let ua = agent(hub);
            let h = [("User-Agent", ua.as_str())];
            let answer = match service {
                world::Service::AdsbFi => {
                    world::adsbfi_turn();
                    net::get(&url, &h)
                }
                world::Service::AdsbLol => {
                    let key = hub.cfg.adsblol_key.clone();
                    let mut hs: Vec<(&str, &str)> = h.to_vec();
                    if let Some(k) = key.as_deref() {
                        hs.push(("x-api-key", k));
                    }
                    crate::metered(hub, &ledger, world::LOL_DAILY * 0.95, 1.0, &url, &hs)
                }
            };
            let parsed = answer.and_then(|b| Ok(world::parse(&q, &b)?));
            match parsed {
                Ok((time, list)) => {
                    let hold = world::standing()
                        .iter()
                        .find(|(s, _)| *s == q)
                        .map_or(300.0, |(_, e)| e * 2.5 + 60.0)
                        .min(3600.0);
                    hub.merge(&list, hold);
                    if let Ok(mut w) = hub.air.world.lock() {
                        w.answer(q, now(), Some(list));
                    }
                    got(count(hub), time)
                }
                Err(e) => {
                    if let Ok(mut w) = hub.air.world.lock() {
                        w.answer(q, now(), None);
                    }
                    Err(e)
                }
            }
        },
    );
}

// ---------------------------------------------------------------- status

fn start_status(w: &Weak<Hub>) {
    run(w.clone(), Source::NasStatus, nas::EVERY, |hub: &Hub| {
        crate::cached(
            hub,
            Source::NasStatus,
            "air/nas-events.json",
            nas::EVERY - 1.0,
            || get_faa(hub, nas::EVENTS),
            nas::parse,
            |hub, v, _| {
                let n = v.len();
                hub.air.nas.set(v);
                n
            },
        )
    });
    run(w.clone(), Source::Tfrs, tfr::EVERY, |hub: &Hub| {
        let cache = &hub.cfg.cache;
        let (list, at) =
            hub.fresh_or_old(Source::Tfrs, "air/tfr/list.json", tfr::EVERY - 1.0, || {
                get_faa(hub, tfr::LIST)
            })?;
        let list = tfr::parse_list(&list)?;
        let mut out = Vec::new();
        let mut last = None;
        for l in &list {
            let name = format!("air/tfr/{}.xml", l.id.replace('/', "_"));
            let fetched = cache.written(&name).is_none();
            match cache.fresh(&name, f64::INFINITY, || get_faa(hub, &l.detail_url())) {
                Ok((b, _)) => match tfr::parse_detail(&b, l) {
                    Ok(t) => out.push(t),
                    Err(e) => eprintln!("skyfeeds: {e}"),
                },
                Err(e) => last = Some(e),
            }
            if fetched {
                std::thread::sleep(Duration::from_millis(300));
            }
        }
        prune(cache, "air/tfr", |f| {
            f == "list.json"
                || list
                    .iter()
                    .any(|l| f == format!("{}.xml", l.id.replace('/', "_")))
        });
        if out.is_empty()
            && let Some(e) = last
        {
            return Err(e);
        }
        let n = out.len();
        hub.air.tfrs.set(out);
        got(n, at)
    });
    run(
        w.clone(),
        Source::PilotReports,
        reports::EVERY,
        |hub: &Hub| {
            let cache = &hub.cfg.cache;
            let (b, at) =
                cache.fresh("air/aircraftreports.csv.gz", reports::EVERY - 1.0, || {
                    get(hub, reports::REPORTS)
                })?;
            let list = reports::parse_reports(&net::gunzip(&b)?)?;
            let n = list.len();
            hub.air.reports.set(list);
            match cache.fresh("air/cwa.json", reports::EVERY - 1.0, || {
                get(hub, reports::CWA)
            }) {
                Ok((c, _)) => hub.air.cwas.set(reports::parse_cwas(&c)?),
                Err(e) => eprintln!("skyfeeds: cwa: {e}"),
            }
            got(n, at)
        },
    );
}

/// Removes the files in `dir` that `keep` doesn't keep.
fn prune(cache: &net::Cache, dir: &str, keep: impl Fn(&str) -> bool) {
    if let Ok(rd) = std::fs::read_dir(cache.path(dir)) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !keep(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

// ---------------------------------------------------------------- tiles

/// Every page of an ADDS query for a tile, each cached a cycle.
fn adds_pages(hub: &Hub, name: &str, url: &str) -> Result<Vec<Vec<u8>>, Fail> {
    let mut out = Vec::new();
    for page in 0..20 {
        let file = format!("{name}-{page}.json");
        let offset = if page == 0 {
            String::new()
        } else {
            format!("&resultOffset={}", page * 1000)
        };
        let fetched = hub.cfg.cache.written(&file).is_none();
        let (b, _) = hub.cfg.cache.fresh(&file, airspace::EVERY, || {
            get(hub, &format!("{url}{offset}"))
        })?;
        let more = parse::more(&b);
        out.push(b);
        if fetched {
            std::thread::sleep(Duration::from_millis(300));
        }
        if !more {
            break;
        }
    }
    Ok(out)
}

/// The tiles round the view, and whether they changed since `last`.
fn view_tiles(hub: &Hub, last: &mut Vec<(i32, i32)>) -> (Vec<(i32, i32)>, bool) {
    let v = hub.view();
    let t = airspace::tiles(v.centre, v.radius_nm.min(150.0));
    let changed = *last != t;
    last.clone_from(&t);
    (t, changed)
}

fn dedup<T>(v: &mut Vec<T>, id: impl Fn(&T) -> String) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(id(x)));
}

fn start_tiles(w: &Weak<Hub>) {
    let mut last = Vec::new();
    let mut whole = false;
    run(w.clone(), Source::FaaAirspace, 60.0, move |hub: &Hub| {
        let (tiles, changed) = view_tiles(hub, &mut last);
        if !changed && whole {
            return got(hub.air.faa_airspace.get().map_or(0, |v| v.len()), now());
        }
        let mut all = Vec::new();
        let mut fail = None;
        for t in &tiles {
            let n = format!("air/airspace/{}_{}", t.0, t.1);
            let parts = adds_pages(hub, &format!("{n}-class"), &airspace::class_url(*t))
                .and_then(|p| {
                    p.iter()
                        .map(|b| Ok(airspace::parse_class(b)?))
                        .collect::<Result<Vec<_>, Fail>>()
                })
                .and_then(|mut c| {
                    let s = adds_pages(hub, &format!("{n}-sua"), &airspace::sua_url(*t))?;
                    for b in &s {
                        c.push(airspace::parse_sua(b)?);
                    }
                    Ok(c)
                });
            match parts {
                Ok(p) => all.extend(p.into_iter().flatten()),
                Err(e) => fail = Some(e),
            }
        }
        dedup(&mut all, |a| a.id.clone());
        whole = fail.is_none();
        let n = all.len();
        hub.air.faa_airspace.set(all);
        match fail {
            Some(e) if n == 0 => Err(e),
            _ => got(n, now()),
        }
    });
    let mut last = Vec::new();
    let mut whole = false;
    run(w.clone(), Source::OpenAip, 60.0, move |hub: &Hub| {
        let Some(key) = hub.cfg.openaip_key.clone() else {
            return Err(Fail::Refused("no OPENAIP_API_KEY".into()));
        };
        let (tiles, changed) = view_tiles(hub, &mut last);
        if !changed && whole {
            return got(hub.air.openaip.get().map_or(0, |v| v.len()), now());
        }
        let ua = agent(hub);
        let mut all = Vec::new();
        let mut fail = None;
        'tiles: for t in &tiles {
            for page in 1..=10 {
                let name = format!("air/openaip/{}_{}-{page}.json", t.0, t.1);
                let got = hub.cfg.cache.fresh(&name, airspace::EVERY, || {
                    net::get(
                        &airspace::openaip_url(*t, page),
                        &[
                            ("User-Agent", ua.as_str()),
                            ("x-openaip-api-key", key.as_str()),
                        ],
                    )
                });
                match got.and_then(|(b, _)| Ok(airspace::parse_openaip(&b)?)) {
                    Ok((v, more)) => {
                        all.extend(v);
                        if !more {
                            break;
                        }
                    }
                    Err(e) => {
                        fail = Some(e);
                        break 'tiles;
                    }
                }
            }
        }
        dedup(&mut all, |a| a.id.clone());
        whole = fail.is_none();
        let n = all.len();
        hub.air.openaip.set(all);
        match fail {
            Some(e) if n == 0 => Err(e),
            _ => got(n, now()),
        }
    });
    let mut last = Vec::new();
    let mut whole = false;
    run(w.clone(), Source::Navigation, 60.0, move |hub: &Hub| {
        let world_files = (|| -> Result<(), Fail> {
            let have = hub.air.navaids.get().is_some();
            if !have || hub.out_of_date("air/navaids.csv", nav::EVERY) {
                let (b, at) =
                    hub.fresh_or_old(Source::Navigation, "air/navaids.csv", nav::EVERY, || {
                        get(hub, nav::NAVAIDS)
                    })?;
                if !have || now() - at < 60.0 {
                    hub.air.navaids.set(nav::parse_navaids(&b)?);
                }
            }
            let have = hub.air.frequencies.get().is_some();
            if !have || hub.out_of_date("air/frequencies.csv", nav::EVERY) {
                let (b, at) = hub.fresh_or_old(
                    Source::Navigation,
                    "air/frequencies.csv",
                    nav::EVERY,
                    || get(hub, nav::FREQUENCIES),
                )?;
                if !have || now() - at < 60.0 {
                    hub.air.frequencies.set(nav::parse_frequencies(&b)?);
                }
            }
            Ok(())
        })();
        let (tiles, changed) = view_tiles(hub, &mut last);
        let mut fail = world_files.err();
        if changed || !whole {
            let mut ways = Vec::new();
            let mut points = Vec::new();
            let mut tile_fail = None;
            for t in &tiles {
                let n = format!("air/nav/{}_{}", t.0, t.1);
                let r = (|| -> Result<(), Fail> {
                    for b in adds_pages(hub, &format!("{n}-airways"), &nav::airways_url(*t))? {
                        ways.extend(nav::parse_airways(&b)?);
                    }
                    for b in adds_pages(hub, &format!("{n}-points"), &nav::waypoints_url(*t))? {
                        points.extend(nav::parse_waypoints(&b)?);
                    }
                    Ok(())
                })();
                if let Err(e) = r {
                    tile_fail = Some(e);
                }
            }
            dedup(&mut points, |p| {
                format!("{}{:.4}{:.4}", p.ident, p.pos.lat, p.pos.lon)
            });
            whole = tile_fail.is_none();
            fail = fail.or(tile_fail);
            hub.air.airways.set(ways);
            hub.air.waypoints.set(points);
        }
        let n = hub.air.navaids.get().map_or(0, |v| v.len())
            + hub.air.waypoints.get().map_or(0, |v| v.len());
        match fail {
            Some(e) if n == 0 => Err(e),
            _ => got(n, now()),
        }
    });
}

// ---------------------------------------------------------------- lookups

fn start_lookups(w: &Weak<Hub>) {
    run(w.clone(), Source::Registry, 2.0, |hub: &Hub| {
        let t = now();
        let count = |hub: &Hub| {
            hub.air
                .registry
                .lock()
                .map(|r| r.answers.len())
                .unwrap_or(0)
        };
        let Some(hex) = hub
            .air
            .registry
            .lock()
            .ok()
            .and_then(|mut r| r.queue.pop_front())
        else {
            return got(count(hub), t);
        };
        let answer = registration(hub, hex)?;
        if let Ok(mut r) = hub.air.registry.lock() {
            r.answer(hex, now(), answer);
        }
        got(count(hub), now())
    });
    run(
        w.clone(),
        Source::AircraftTypes,
        types::EVERY,
        |hub: &Hub| {
            let cache = &hub.cfg.cache;
            let ua = agent(hub);
            let (icao, at) = hub.fresh_or_old(
                Source::AircraftTypes,
                "air/icao-types.json",
                types::EVERY,
                || types::fetch_icao(&ua),
            )?;
            let mut all = types::parse_icao(&icao)?;
            match cache
                .fresh("air/faa-types.xlsx", types::EVERY, || get(hub, types::FAA))
                .map_err(|e| e.to_string())
                .and_then(|(b, _)| types::parse_faa(&b))
            {
                Ok(faa) => {
                    for (k, f) in faa {
                        all.entry(k)
                            .or_insert_with(|| types::TypeInfo {
                                designator: f.designator.clone(),
                                ..types::TypeInfo::default()
                            })
                            .fill(&f);
                    }
                }
                Err(e) => eprintln!("skyfeeds: faa types: {e}"),
            }
            let n = all.len();
            hub.air.types.set(all);
            got(n, at)
        },
    );
    run(w.clone(), Source::StaticRoutes, 2.0, |hub: &Hub| {
        let have = hub.air.routes.get().is_some();
        if !have || hub.out_of_date("air/routes.dat", routes::EVERY) {
            let (b, at) = hub.fresh_or_old(
                Source::StaticRoutes,
                "air/routes.dat",
                routes::EVERY,
                || get(hub, routes::ROUTES),
            )?;
            if !have || now() - at < 60.0 {
                hub.air.routes.set(routes::parse_routes(&b)?);
            }
        }
        let n = hub.air.routes.get().map_or(0, |r| r.len());
        let Some(cs) = hub
            .air
            .hexdb
            .lock()
            .ok()
            .and_then(|mut h| h.queue.pop_front())
        else {
            return got(n, now());
        };
        let route = match get(hub, &format!("{}/{cs}", routes::HEXDB)) {
            Ok(b) => routes::parse_hexdb(&b)?,
            Err(Fail::Http(404, _)) => None,
            Err(e) => return Err(e),
        };
        if let Ok(mut h) = hub.air.hexdb.lock() {
            h.answer(
                cs,
                now(),
                route.map(|(origin, destination, seen)| HexdbRoute {
                    origin,
                    destination,
                    seen,
                }),
            );
        }
        got(n, now())
    });
}

/// Looks `hex` up in the registry mirror (cached a month; a miss a week).
fn registration(hub: &Hub, hex: u32) -> Result<Option<registry::Registration>, Fail> {
    let Some(n) = registry::n_number(hex) else {
        return Ok(None);
    };
    let cache = &hub.cfg.cache;
    let name = format!("air/registry/{n}.txt");
    if let Some((b, at)) = cache.read(&name) {
        let life = if b.is_empty() {
            registry::MISS_LIFE
        } else {
            registry::LIFE
        };
        if now() - at < life {
            return Ok(rows(&b));
        }
    }
    let ua = agent(hub);
    let h = [("User-Agent", ua.as_str())];
    let target = format!("{:<5}", n.trim_start_matches('N'));
    let Some(file) = registry::master_file(&n) else {
        return Ok(None);
    };
    let found = registry::find_sorted(&mut registry::http_reader(&file, &h), &target)?;
    let text = match found {
        None => String::new(),
        Some(master) => {
            let (model, engine) = registry::codes(&master);
            let model = match model {
                Some(m) => registry::find_sorted(
                    &mut registry::http_reader(&registry::models_file(), &h),
                    &format!("{m:<7}"),
                )?,
                None => None,
            };
            let engines = cache
                .fresh("air/registry/ENGINE.txt", registry::LIFE, || {
                    get(hub, &registry::engines_file())
                })
                .map(|(b, _)| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let engine = engine.and_then(|e| registry::engine_row(&engines, &e));
            format!(
                "{master}\n{}\n{}\n",
                model.unwrap_or_default(),
                engine.unwrap_or_default()
            )
        }
    };
    if let Err(e) = cache.write(&name, text.as_bytes()) {
        eprintln!("skyfeeds: {e}");
    }
    Ok(rows(text.as_bytes()))
}

fn rows(b: &[u8]) -> Option<registry::Registration> {
    let t = String::from_utf8_lossy(b);
    let mut l = t.lines();
    let master = l.next().filter(|m| !m.is_empty())?;
    let model = l.next().filter(|m| !m.is_empty());
    let engine = l.next().filter(|m| !m.is_empty());
    registry::parse(master, model, engine)
}

// ---------------------------------------------------------------- house log

fn start_house_log(w: &Weak<Hub>) {
    run(w.clone(), Source::HouseLog, 5.0, |hub: &Hub| {
        let t = now();
        let traffic = hub.traffic.read().map(|g| g.clone()).unwrap_or_default();
        let home = hub.view().home;
        let radius = hub.cfg.house_radius_km * 1000.0;
        let (ended, n) = match hub.air.log.lock() {
            Ok(mut l) => {
                let e = l.observe(&traffic, home, radius, t);
                (e, l.passes.len())
            }
            Err(_) => (Vec::new(), 0),
        };
        if !ended.is_empty() {
            let path = hub.cfg.cache.path(log::FILE);
            if let Some(d) = path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            use std::io::Write;
            let text: String = ended.iter().map(log::Pass::line).collect();
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .and_then(|mut f| f.write_all(text.as_bytes()))
                .map_err(|e| Fail::Net(format!("{}: {e}", path.display())))?;
        }
        got(n, t)
    });
}

// ---------------------------------------------------------------- the feeds

impl Feeds {
    /// What the standing world-wide questions found: emergencies,
    /// military, LADD, PIA and rare types, the whole world over.
    pub fn world_watch(&self) -> world::Watch {
        self.hub
            .air
            .world
            .lock()
            .map(|w| w.watch())
            .unwrap_or_default()
    }

    /// Searches the whole world for `text` (a callsign, hex,
    /// registration, type designator or squawk): call it each frame the
    /// results are shown; it fills in over a few seconds (`pending`).
    pub fn world_search(&self, text: &str) -> world::Search {
        self.hub
            .air
            .world
            .lock()
            .map(|mut w| w.search(text, now()))
            .unwrap_or_default()
    }

    /// One world-wide question (asked if missing or a minute old).
    pub fn world_query(&self, q: world::Query) -> Option<world::Found> {
        self.hub
            .air
            .world
            .lock()
            .ok()
            .and_then(|mut w| w.ask(q, now()))
    }

    /// Every US airport with something to say (FAA NAS status).
    pub fn nas_status(&self) -> Option<Arc<Vec<nas::AirportStatus>>> {
        self.hub.air.nas.get()
    }

    /// The FAA status of the airport `code` ("SAN" or "KSAN"); none when
    /// all is normal there (or it isn't a US airport).
    pub fn airport_status(&self, code: &str) -> Option<nas::AirportStatus> {
        nas::find(&self.nas_status()?, code).cloned()
    }

    /// Why flights to or from `code` are late, in plain words (empty: no
    /// delays reported).
    pub fn why_late(&self, code: &str) -> Vec<String> {
        self.airport_status(code)
            .filter(nas::AirportStatus::delayed)
            .map(|s| s.plain(now()))
            .unwrap_or_default()
    }

    /// Every temporary flight restriction in the US.
    pub fn tfrs(&self) -> Option<Arc<Vec<tfr::Tfr>>> {
        self.hub.air.tfrs.get()
    }

    /// The FAA's Class B, C, D and special-use airspace round the view.
    pub fn faa_airspace(&self) -> Option<Arc<Vec<airspace::Airspace>>> {
        self.hub.air.faa_airspace.get()
    }

    /// OpenAIP's airspace round the view, outside the US (needs a key).
    pub fn openaip_airspace(&self) -> Option<Arc<Vec<airspace::Airspace>>> {
        self.hub.air.openaip.get()
    }

    /// The airspace `p` at `alt_m` (metres above sea level, over ground
    /// `ground_m`) is in: what is that plane in, what is over my house.
    pub fn airspace_at(&self, p: LatLon, alt_m: f64, ground_m: f64) -> Vec<airspace::Airspace> {
        [self.faa_airspace(), self.openaip_airspace()]
            .into_iter()
            .flatten()
            .flat_map(|v| {
                v.iter()
                    .filter(|a| a.contains(p, alt_m, ground_m))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// US airways round the view.
    pub fn airways(&self) -> Option<Arc<Vec<nav::Airway>>> {
        self.hub.air.airways.get()
    }

    /// US named waypoints round the view.
    pub fn waypoints(&self) -> Option<Arc<Vec<nav::Waypoint>>> {
        self.hub.air.waypoints.get()
    }

    /// Every radio beacon in the world.
    pub fn navaids(&self) -> Option<Arc<Vec<nav::Navaid>>> {
        self.hub.air.navaids.get()
    }

    /// The radio frequencies of the airport `code` (its ident, "KSAN";
    /// IATA and ICAO codes looked up in the airports).
    pub fn frequencies(&self, code: &str) -> Vec<nav::Frequency> {
        let Some(f) = self.hub.air.frequencies.get() else {
            return Vec::new();
        };
        let ident = self
            .airports()
            .and_then(|a| a.get(code).map(|a| a.ident.clone()))
            .unwrap_or_else(|| code.trim().to_uppercase());
        f.get(&ident).cloned().unwrap_or_default()
    }

    /// Pilot and airliner reports of the last hours, the whole world.
    pub fn pilot_reports(&self) -> Option<Arc<Vec<reports::Report>>> {
        self.hub.air.reports.get()
    }

    /// The reports within `radius_km` of `p` in the last `max_age`
    /// seconds, newest first.
    pub fn reports_near(&self, p: LatLon, radius_km: f64, max_age: f64) -> Vec<reports::Report> {
        let t = now();
        let mut v: Vec<reports::Report> = self
            .pilot_reports()
            .map(|r| {
                r.iter()
                    .filter(|x| {
                        t - x.time <= max_age && geo::distance(p, x.pos) <= radius_km * 1000.0
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.time.total_cmp(&a.time));
        v
    }

    /// The US centre weather advisories.
    pub fn cwas(&self) -> Option<Arc<Vec<reports::Cwa>>> {
        self.hub.air.cwas.get()
    }

    /// The FAA registration of a US aircraft (looked up in the
    /// background; `Unknown` for non-US addresses).
    pub fn registration(&self, hex: u32) -> Answer<registry::Registration> {
        if registry::n_number(hex).is_none() {
            return Answer::Unknown;
        }
        self.hub
            .air
            .registry
            .lock()
            .map(|mut r| r.get(hex, now(), f64::INFINITY, f64::INFINITY))
            .unwrap_or(Answer::Pending)
    }

    /// What the type `designator` ("B738") is: ICAO's facts and the FAA's
    /// measurements.
    pub fn type_info(&self, designator: &str) -> Option<types::TypeInfo> {
        self.hub
            .air
            .types
            .get()?
            .get(&designator.trim().to_uppercase())
            .cloned()
    }

    /// OpenFlights' routes.
    pub fn static_routes(&self) -> Option<Arc<routes::Routes>> {
        self.hub.air.routes.get()
    }

    /// Whether `callsign`'s airline flew `from` to `to` (airport codes of
    /// any kind) in OpenFlights' list; none until the lists are in.
    pub fn airline_flies(&self, callsign: &str, from: &str, to: &str) -> Option<bool> {
        let routes = self.static_routes()?;
        let airports = self.airports()?;
        let airline = self.airline(callsign)?;
        let codes = |c: &str| -> Vec<String> {
            airports
                .get(c)
                .map(|a| {
                    [a.iata.clone(), a.icao.clone(), Some(a.ident.clone())]
                        .into_iter()
                        .flatten()
                        .collect()
                })
                .unwrap_or_else(|| vec![c.to_uppercase()])
        };
        let (f, t) = (codes(from), codes(to));
        let a: Vec<&str> = [airline.iata.as_deref(), Some(airline.icao.as_str())]
            .into_iter()
            .flatten()
            .collect();
        let fs: Vec<&str> = f.iter().map(String::as_str).collect();
        let ts: Vec<&str> = t.iter().map(String::as_str).collect();
        Some(routes.flies(&a, &fs, &ts))
    }

    /// hexdb.io's route for `callsign` (a second opinion; asked in the
    /// background).
    pub fn route_hexdb(&self, callsign: &str) -> Answer<HexdbRoute> {
        let c = callsign.trim().to_uppercase();
        if c.is_empty() || !c.chars().all(|x| x.is_ascii_alphanumeric()) {
            return Answer::Unknown;
        }
        self.hub
            .air
            .hexdb
            .lock()
            .map(|mut h| {
                h.get(
                    c,
                    now(),
                    crate::lookup::ROUTE_LIFE,
                    crate::lookup::MISS_LIFE,
                )
            })
            .unwrap_or(Answer::Pending)
    }

    /// What `hex` is doing now (phase, go-around, circling, diverting),
    /// read from its trail; the destination from its looked-up route.
    pub fn flight_phase(&self, hex: u32) -> Option<phase::Reading> {
        let t = now();
        let traffic = self.traffic();
        let track = traffic.get(hex)?;
        let airports = self.airports();
        let near: Vec<&crate::reference::Airport> = airports
            .as_ref()
            .map(|a| phase::candidates(a, &track.now))
            .unwrap_or_default();
        let dest = track
            .now
            .callsign
            .as_deref()
            .and_then(|c| self.route(c).known().cloned())
            .and_then(|r| airports.as_ref()?.get(&r.destination.icao).cloned());
        Some(phase::analyse(track, &near, dest.as_ref(), t))
    }

    /// The runways airport `code` is using: from the last half hour's
    /// landings and take-offs, else facing its reported wind.
    pub fn active_runways(&self, code: &str) -> Vec<phase::RunwayUse> {
        let Some(airports) = self.airports() else {
            return Vec::new();
        };
        let Some(a) = airports.get(code) else {
            return Vec::new();
        };
        let wind = self
            .nearest_metar(a.pos)
            .filter(|(_, d)| *d < 20_000.0)
            .and_then(|(m, _)| m.wind_dir.zip(m.wind_kt));
        phase::active_runways(a, &self.traffic(), now(), wind)
    }

    /// The house log so far (passes written and under way).
    pub fn house_log(&self) -> log::HouseLog {
        self.hub
            .air
            .log
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Registry and route answers stay within [`MAX_ASKED`], newest kept.
    #[test]
    fn asks_are_bounded() {
        let mut a: Asks<u32, u32> = Asks::default();
        for i in 0..(MAX_ASKED as u32 + 100) {
            a.answer(i, f64::from(i), Some(i));
        }
        assert_eq!(a.answers.len(), MAX_ASKED);
        let newest = MAX_ASKED as u32 + 99;
        assert!(a.get(newest, f64::from(newest), 1e9, 1e9).known().is_some());
        assert_eq!(a.get(0, f64::from(newest), 1e9, 1e9), Answer::Pending);
    }
}
