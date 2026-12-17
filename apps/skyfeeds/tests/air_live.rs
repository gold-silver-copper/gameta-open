//! One live check per aviation source, run by hand (they use the
//! network): `cargo test -p skyfeeds --test air_live -- --ignored
//! --test-threads 1 --nocapture`.

#![allow(clippy::panic)]

use skyfeeds::air::*;
use skyfeeds::geo::{LatLon, SAN_DIEGO};
use skyfeeds::net;

const UA: &str =
    "skywatch/0.1 (open-source flight and weather viewer) (+https://github.com/gold-silver-copper/gameta-open)";

fn get(url: &str) -> Vec<u8> {
    let r = if url.contains("tfr.faa.gov") || url.contains("nasstatus.faa.gov") {
        get_platform_tls(url, UA)
    } else {
        net::get(url, &[("User-Agent", UA)])
    };
    match r {
        Ok(b) => b,
        Err(e) => panic!("{url}: {e}"),
    }
}

fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(1200));
}

#[test]
#[ignore]
fn world_queries() {
    for q in [
        world::Query::Military,
        world::Query::Squawk("7700".into()),
        world::Query::Callsign("UAL1".into()),
        world::Query::Ladd,
        world::Query::Type("A388".into()),
    ] {
        let (_, url) = q.url();
        let (_, list) = world::parse(&q, &get(&url)).unwrap();
        println!("{q:?}: {} aircraft", list.len());
        if matches!(q, world::Query::Military | world::Query::Ladd) {
            assert!(!list.is_empty());
        }
        pause();
    }
}

#[test]
#[ignore]
fn nas_status() {
    let v = nas::parse(&get(nas::EVENTS)).unwrap();
    println!("{} airports with events", v.len());
    for s in v.iter().take(6) {
        println!("  {}: {:?}", s.airport, s.plain(net::now()));
    }
}

#[test]
#[ignore]
fn tfrs() {
    let list = tfr::parse_list(&get(tfr::LIST)).unwrap();
    println!("{} TFRs", list.len());
    assert!(!list.is_empty());
    for l in list.iter().take(3) {
        let t = tfr::parse_detail(&get(&l.detail_url()), l).unwrap();
        println!("  {}: {} ({} areas)", t.id, t.plain(), t.areas.len());
        assert!(!t.areas.is_empty());
        pause();
    }
}

#[test]
#[ignore]
fn faa_airspace_and_navigation() {
    let tile = *airspace::tiles(SAN_DIEGO, 10.0).first().unwrap();
    let class = airspace::parse_class(&get(&airspace::class_url(tile))).unwrap();
    let b = class
        .iter()
        .filter(|a| a.kind == airspace::Kind::Class('B'))
        .count();
    println!(
        "{} class B/C/D volumes ({b} San Diego Class B shelves)",
        class.len()
    );
    assert!(b >= 10);
    let sua = airspace::parse_sua(&get(&airspace::sua_url(tile))).unwrap();
    println!(
        "{} special-use areas, e.g. {:?}",
        sua.len(),
        sua.first().map(airspace::Airspace::plain)
    );
    let ways = nav::parse_airways(&get(&nav::airways_url(tile))).unwrap();
    let pts = nav::parse_waypoints(&get(&nav::waypoints_url(tile))).unwrap();
    println!("{} airway segments, {} waypoints", ways.len(), pts.len());
    assert!(!ways.is_empty() && !pts.is_empty());
}

#[test]
#[ignore]
fn openaip() {
    let Some(key) = std::env::var("OPENAIP_API_KEY")
        .ok()
        .filter(|k| !k.is_empty())
    else {
        println!("no OPENAIP_API_KEY: not checked");
        return;
    };
    let tile = *airspace::tiles(LatLon::new(51.5, -0.1), 10.0)
        .first()
        .unwrap();
    let b = net::get(
        &airspace::openaip_url(tile, 1),
        &[("User-Agent", UA), ("x-openaip-api-key", &key)],
    )
    .unwrap();
    let (v, more) = airspace::parse_openaip(&b).unwrap();
    println!("{} airspaces round London (more: {more})", v.len());
    assert!(!v.is_empty());
}

#[test]
#[ignore]
fn navaids_and_frequencies() {
    let n = nav::parse_navaids(&get(nav::NAVAIDS)).unwrap();
    let f = nav::parse_frequencies(&get(nav::FREQUENCIES)).unwrap();
    println!("{} navaids, {} airports with frequencies", n.len(), f.len());
    println!(
        "near home: {:?}",
        nav::near(&n, SAN_DIEGO, 30_000.0)
            .iter()
            .map(|x| x.0.plain())
            .collect::<Vec<_>>()
    );
    assert!(f.get("KSAN").is_some_and(|v| !v.is_empty()));
}

#[test]
#[ignore]
fn pilot_reports() {
    let r = reports::parse_reports(&net::gunzip(&get(reports::REPORTS)).unwrap()).unwrap();
    let c = reports::parse_cwas(&get(reports::CWA)).unwrap();
    println!("{} reports, {} CWAs", r.len(), c.len());
    for x in r.iter().filter(|x| x.turbulence.is_some()).take(3) {
        println!("  {}", x.plain(net::now()));
    }
    assert!(r.len() > 10);
}

#[test]
#[ignore]
fn registry() {
    let h = [("User-Agent", UA)];
    // N100 (0xA004B3) and N160AN.
    for n in ["N100", "N160AN"] {
        let file = registry::master_file(n).unwrap();
        let mut reads = 0;
        let mut inner = registry::http_reader(&file, &h);
        let mut read = |a: u64, b: u64| {
            reads += 1;
            inner(a, b)
        };
        let row = registry::find_sorted(&mut read, &format!("{:<5}", n.trim_start_matches('N')))
            .unwrap()
            .unwrap();
        let (model, _) = registry::codes(&row);
        let models = registry::models_file();
        let m = registry::find_sorted(
            &mut registry::http_reader(&models, &h),
            &format!("{:<7}", model.unwrap()),
        )
        .unwrap();
        let r = registry::parse(&row, m.as_deref(), None).unwrap();
        println!("{} ({reads} reads): {}", n, r.plain());
        assert_eq!(r.n_number, n);
    }
}

#[test]
#[ignore]
fn aircraft_types() {
    let icao = types::parse_icao(&types::fetch_icao(UA).unwrap()).unwrap();
    let faa = types::parse_faa(&get(types::FAA)).unwrap();
    println!("{} ICAO types, {} FAA types", icao.len(), faa.len());
    let mut b = icao.get("B738").cloned().unwrap();
    b.fill(faa.get("B738").unwrap());
    println!("  {}", b.plain());
    assert!(icao.len() > 2000 && faa.len() > 200);
}

#[test]
#[ignore]
fn routes() {
    let r = routes::parse_routes(&get(routes::ROUTES)).unwrap();
    println!(
        "{} airport pairs; WN flew SAN-OAK: {}",
        r.len(),
        r.flies(&["WN"], &["SAN"], &["OAK"])
    );
    let h = routes::parse_hexdb(&get(&format!("{}/UAL1", routes::HEXDB))).unwrap();
    println!("hexdb UAL1: {h:?}");
    assert!(r.len() > 10_000);
}
