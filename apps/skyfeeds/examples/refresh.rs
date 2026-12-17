//! How often aircraft near home really get a new position: runs the
//! aircraft feeds for a while (seconds, first argument; default 600) and
//! prints, for aircraft within 60 km of San Diego, the median gap between
//! new reports and the median age of the shown report.
//!
//! `cargo run -p skyfeeds --example refresh -- 600`

use skyfeeds::{Config, Feeds, Source, geo, net::now};
use std::collections::HashMap;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

fn main() {
    let secs: f64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(600.0);
    let cfg = Config {
        sources: vec![
            Source::OpenSkyGlobal,
            Source::OpenSkyLocal,
            Source::AdsbLol,
            Source::AdsbFi,
        ],
        radius_nm: 60.0,
        ..Config::from_env()
    };
    let feeds = Feeds::start(cfg);
    let start = now();
    let mut last: HashMap<u32, f64> = HashMap::new();
    let mut gaps = Vec::new();
    let mut ages = Vec::new();
    while now() - start < secs {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let t = now();
        let traffic = feeds.traffic();
        for (hex, track) in &traffic.tracks {
            if geo::distance(track.now.pos, geo::SAN_DIEGO) > 60_000.0 {
                continue;
            }
            let seen = track.now.seen;
            if t - start > 30.0 {
                ages.push(t - seen);
            }
            match last.insert(*hex, seen) {
                Some(prev) if seen > prev => gaps.push(seen - prev),
                _ => {}
            }
        }
    }
    println!(
        "{:.0} s: {} new reports; median gap between reports {:.1} s; median age of the shown report {:.1} s",
        secs,
        gaps.len(),
        median(gaps),
        median(ages)
    );
    for s in feeds.status() {
        if s.state != skyfeeds::State::Off {
            println!(
                "{:<20} {:?} {} items; {}",
                s.source.name(),
                s.state,
                s.items,
                s.note
            );
        }
    }
}
