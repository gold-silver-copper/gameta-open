//! An airport's board and weather in plain words:
//! `cargo run -p skyfeeds --example board -- KSAN 120` (airport, seconds
//! to let the route lookups fill in).

use skyfeeds::{Config, Feeds, Source, board, geo::FT, geo::KT, lookup::Answer, words};

fn main() {
    let mut args = std::env::args().skip(1);
    let code = args.next().unwrap_or_else(|| "KSAN".into());
    let wait: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(120);
    let mut cfg = Config::from_env();
    cfg.sources = vec![
        Source::AdsbFi,
        Source::AdsbLol,
        Source::OpenSkyLocal,
        Source::Lookups,
        Source::Photos,
        Source::Airports,
        Source::Airlines,
        Source::Metars,
        Source::Tafs,
    ];
    let feeds = Feeds::start(cfg);
    feeds.wait_first(90.0);
    let Some(a) = feeds.airports().and_then(|a| a.get(&code).map(|x| x.pos)) else {
        eprintln!("no airport {code}");
        return;
    };
    feeds.set_view(a, 120.0);
    let mut b = None;
    for _ in 0..wait {
        b = feeds.board(&code, 200.0);
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let Some(b) = b else { return };
    println!(
        "{} {} (routes still pending: {})",
        b.code, b.name, b.pending
    );
    if let Some(m) = &b.metar {
        let cat = m.flight_category().unwrap_or("?");
        println!("  Now: {}", m.plain());
        println!("  {cat}: {}", words::category_meaning(cat));
    }
    if let Some(t) = &b.taf {
        for p in &t.periods {
            println!("  {}", p.plain());
        }
    }
    let line = |m: &board::Movement, other: Option<&str>| {
        format!(
            "  {:<9} {:<5} {:>4.0} km  {:>6} ft  {:>4.0} kt{}",
            m.label,
            other.unwrap_or(""),
            m.distance_m / 1000.0,
            words::thousands(m.alt_m / FT),
            m.speed.unwrap_or(0.0) / KT,
            m.eta_estimate_s
                .map(|s| format!("  {}", board::describe_eta(s)))
                .unwrap_or_default()
        )
    };
    println!("Arrivals ({}):", b.arrivals.len());
    for m in &b.arrivals {
        println!(
            "{}",
            line(m, m.route.as_ref().map(|r| r.origin.icao.as_str()))
        );
    }
    println!("Departures ({}):", b.departures.len());
    for m in &b.departures {
        println!(
            "{}",
            line(m, m.route.as_ref().map(|r| r.destination.icao.as_str()))
        );
    }
    println!("On the ground ({}):", b.on_ground.len());
    for m in &b.on_ground {
        println!(
            "{}",
            line(m, m.route.as_ref().map(|r| r.destination.icao.as_str()))
        );
    }
    if let Some(m) = b.arrivals.first().or(b.departures.first()) {
        for _ in 0..20 {
            if !matches!(feeds.photo(m.hex), Answer::Pending) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        match feeds.photo(m.hex) {
            Answer::Known(p) => println!(
                "Photo of {}: {} bytes, {}, {}",
                m.label,
                p.jpeg_bytes.len(),
                p.credit,
                p.link
            ),
            other => println!("Photo of {}: {other:?}", m.label),
        }
    }
}
