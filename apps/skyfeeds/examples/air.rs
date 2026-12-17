//! The aviation sources through `Feeds`, as the app sees them: waits, then
//! prints what each holds round San Diego.
//! `DEMOS_DATA=/some/dir cargo run -p skyfeeds --example air -- [SECONDS]`

use skyfeeds::air::world::Query;
use skyfeeds::geo::{FT, SAN_DIEGO};
use skyfeeds::lookup::Answer;
use skyfeeds::{Config, Feeds, Source};
use std::time::Duration;

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(90);
    let mut sources = vec![
        Source::AdsbFi,
        Source::Airports,
        Source::Airlines,
        Source::Metars,
        Source::Lookups,
    ];
    sources.extend([
        Source::WorldWatch,
        Source::NasStatus,
        Source::Tfrs,
        Source::FaaAirspace,
        Source::OpenAip,
        Source::Navigation,
        Source::PilotReports,
        Source::Registry,
        Source::AircraftTypes,
        Source::StaticRoutes,
        Source::HouseLog,
    ]);
    let feeds = Feeds::start(Config {
        sources,
        radius_nm: 60.0,
        ..Config::from_env()
    });
    feeds.set_view(SAN_DIEGO, 60.0);
    // Ask the on-demand questions early so they are answered by the end.
    let _ = feeds.world_search("UAL1");
    let _ = feeds.world_query(Query::Type("A388".into()));
    let t0 = skyfeeds::net::now();
    let mut asked = Vec::new();
    while skyfeeds::net::now() - t0 < secs as f64 {
        std::thread::sleep(Duration::from_secs(5));
        let traffic = feeds.traffic();
        for t in traffic.tracks.values().take(400) {
            if skyfeeds::air::registry::n_number(t.now.hex).is_some()
                && asked.len() < 3
                && !asked.contains(&t.now.hex)
                && skyfeeds::geo::distance(SAN_DIEGO, t.now.pos) < 60_000.0
            {
                asked.push(t.now.hex);
            }
        }
        for h in &asked {
            let _ = feeds.registration(*h);
        }
        let _ = feeds.world_search("UAL1");
        if let Some(cs) = traffic.tracks.values().find_map(|t| t.now.callsign.clone()) {
            let _ = feeds.route_hexdb(&cs);
        }
    }
    println!("== status");
    for s in feeds.status() {
        if s.state != skyfeeds::State::Off {
            println!(
                "{:<28} {:?} {} items, {}",
                s.source.name(),
                s.state,
                s.items,
                s.note
            );
        }
    }
    let w = feeds.world_watch();
    println!(
        "== world: {} emergencies, {} military, {} LADD, {} PIA, {} rare",
        w.emergencies.len(),
        w.military.len(),
        w.ladd.len(),
        w.pia.len(),
        w.rare.len()
    );
    for a in w.emergencies.iter().take(3) {
        println!("   emergency: {} squawk {:?}", a.label(), a.squawk);
    }
    for a in w.rare.iter().take(5) {
        println!(
            "   rare: {} {:?} at {:.1},{:.1}",
            a.label(),
            a.type_code,
            a.pos.lat,
            a.pos.lon
        );
    }
    let s = feeds.world_search("UAL1");
    println!(
        "== search UAL1: pending {}, {:?}",
        s.pending,
        s.found.iter().map(|a| a.label()).collect::<Vec<_>>()
    );
    println!("== NAS status");
    for a in feeds.nas_status().map(|v| v.to_vec()).unwrap_or_default() {
        println!("   {}: {:?}", a.airport, a.plain(skyfeeds::net::now()));
    }
    println!("   why late at KSAN: {:?}", feeds.why_late("KSAN"));
    if let Some(t) = feeds.tfrs() {
        println!(
            "== {} TFRs; e.g. {:?}",
            t.len(),
            t.iter()
                .find(|x| x.state.as_deref() == Some("CALIFORNIA"))
                .map(|x| x.plain())
        );
    }
    println!(
        "== airspace: {} FAA volumes, {} OpenAIP",
        feeds.faa_airspace().map_or(0, |v| v.len()),
        feeds.openaip_airspace().map_or(0, |v| v.len())
    );
    for a in feeds.airspace_at(SAN_DIEGO, 2_000.0 * FT, 20.0) {
        println!("   over home at 2,000 ft: {}", a.plain());
    }
    println!(
        "== navigation: {} airway segments, {} waypoints, {} beacons",
        feeds.airways().map_or(0, |v| v.len()),
        feeds.waypoints().map_or(0, |v| v.len()),
        feeds.navaids().map_or(0, |v| v.len())
    );
    for f in feeds.frequencies("SAN").iter().take(4) {
        println!("   SAN {}", f.plain());
    }
    let near = feeds.reports_near(SAN_DIEGO, 300.0, 3.0 * 3600.0);
    println!("== {} pilot reports within 300 km in 3 h", near.len());
    for r in near.iter().take(3) {
        println!("   {}", r.plain(skyfeeds::net::now()));
    }
    println!("== registry");
    for h in &asked {
        match feeds.registration(*h) {
            Answer::Known(r) => println!("   {h:06x}: {}", r.plain()),
            a => println!("   {h:06x}: {a:?}"),
        }
    }
    let traffic = feeds.traffic();
    println!("== phases (aircraft within 60 km)");
    for t in traffic
        .tracks
        .values()
        .filter(|t| skyfeeds::geo::distance(SAN_DIEGO, t.now.pos) < 60_000.0)
        .take(8)
    {
        let ty = t.now.type_code.clone().unwrap_or_default();
        let what = feeds.type_info(&ty).map(|i| i.plain()).unwrap_or_default();
        if let Some(r) = feeds.flight_phase(t.now.hex) {
            println!("   {} ({ty}): {} | {what}", t.now.label(), r.plain());
        }
    }
    println!("== KSAN runways: {:?}", feeds.active_runways("KSAN"));
    if let Some(cs) = traffic.tracks.values().find_map(|t| t.now.callsign.clone()) {
        println!("== hexdb {cs}: {:?}", feeds.route_hexdb(&cs));
    }
    println!(
        "== SWA flies SAN-OAK: {:?}",
        feeds.airline_flies("SWA1234", "KSAN", "KOAK")
    );
    let log = feeds.house_log();
    println!(
        "== house log: {} passes, {} under way, by type {:?}",
        log.passes.len(),
        log.open().count(),
        log.by_type().into_iter().take(5).collect::<Vec<_>>()
    );
}
