//! The weather, earth and space sources running as the app runs them:
//! `cargo run -p skyfeeds --example earth -- [seconds]` (default 90).
//! Only those sources (and CelesTrak, for the passes) are started.

use skyfeeds::geo::{LatLon, SAN_DIEGO};
use skyfeeds::lookup::Answer;
use skyfeeds::*;

fn main() {
    let secs: f64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(90.0);
    let first = Source::ALL
        .iter()
        .position(|s| *s == Source::NwsAlerts)
        .unwrap_or(0);
    let mut sources: Vec<Source> = Source::ALL.iter().skip(first).copied().collect();
    sources.push(Source::Satellites);
    let feeds = Feeds::start(Config {
        sources,
        ..Config::from_env()
    });
    let destination = LatLon::new(40.64, -73.78); // JFK
    let below_plane = LatLon::new(32.64, -117.08);
    let t0 = net::now();
    while net::now() - t0 < secs {
        // What the app asks every frame.
        let _ = feeds.weather_at(destination);
        let _ = feeds.air_at(SAN_DIEGO);
        let _ = feeds.nws_forecast(SAN_DIEGO);
        let _ = feeds.landmarks(below_plane);
        if let Answer::Known(l) = feeds.landmarks(below_plane)
            && let Some(first) = l.first()
        {
            let _ = feeds.wiki_summary(&first.title);
        }
        let _ = feeds.satellite_view();
        let _ = feeds.hrrr();
        let _ = feeds.mrms();
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let t = net::now();
    for s in feeds
        .status()
        .iter()
        .filter(|s| s.source >= Source::Satellites)
    {
        println!(
            "{:<22} {:?} items {} {}",
            s.source.name(),
            s.state,
            s.items,
            s.note
        );
    }
    println!();
    if let Some(a) = feeds.weather_alerts() {
        println!(
            "alerts: {}; first: {:?}",
            a.len(),
            a.first().map(|a| a.plain())
        );
        println!(
            "  with areas: {}",
            a.iter().filter(|a| !a.areas.is_empty()).count()
        );
    }
    println!(
        "alerts at home: {:?}",
        feeds
            .alerts_at(SAN_DIEGO)
            .iter()
            .map(|a| &a.event)
            .collect::<Vec<_>>()
    );
    if let Answer::Known(f) = feeds.nws_forecast(SAN_DIEGO) {
        println!(
            "nws {:?}: {}",
            f.point.place,
            f.periods.first().map(|p| p.detailed.as_str()).unwrap_or("")
        );
    }
    if let Answer::Known(w) = feeds.weather_at(destination) {
        println!(
            "JFK: {}, local time {} ({})",
            w.plain(),
            w.local_clock(t),
            w.time_zone
        );
    }
    if let Answer::Known(a) = feeds.air_at(SAN_DIEGO) {
        println!("San Diego {:?}", a.plain());
    }
    println!("below the plane: {:?}", feeds.below(below_plane));
    if let Answer::Known(l) = feeds.landmarks(below_plane) {
        println!(
            "landmarks: {:?}",
            l.iter().take(4).map(|l| &l.title).collect::<Vec<_>>()
        );
        if let Some(first) = l.first()
            && let Answer::Known(s) = feeds.wiki_summary(&first.title)
        {
            println!("  {}: {}", s.title, s.extract);
        }
    }
    println!(
        "storms: {:?}",
        feeds
            .storms()
            .map(|s| s.iter().map(|s| s.plain()).collect::<Vec<_>>())
    );
    println!(
        "smoke: {:?} plumes, {:?} HMS fires, {:?} perimeters",
        feeds.smoke().map(|s| s.len()),
        feeds.hms_fires().map(|s| s.len()),
        feeds.wildfires().map(|s| s.len())
    );
    for (b, d) in feeds.buoys_near(SAN_DIEGO, 40.0).iter().take(3) {
        println!("buoy {} {:.0} km: {}", b.id, d / 1000.0, b.plain());
    }
    if let Some(td) = feeds.tides() {
        println!(
            "tides {}: {:?}; next {:?}",
            td.name,
            td.level,
            td.tides
                .iter()
                .find(|x| x.time > t)
                .map(|x| (astro::clock(x.time), x.high, x.feet))
        );
    }
    println!(
        "ash: {:?}",
        feeds
            .volcanic_ash()
            .map(|a| a.iter().map(|a| a.plain()).take(3).collect::<Vec<_>>())
    );
    println!(
        "volcanoes this week: {:?}",
        feeds.volcanoes().map(|v| v.len())
    );
    if let Some(v) = feeds.satellite_view() {
        println!(
            "satellite view: {} {} at {} ({:.0} min old), {}x{}",
            v.satellite,
            v.layer,
            satview::iso(v.time),
            (t - v.time) / 60.0,
            v.image.width,
            v.image.height
        );
    }
    if let Some(s) = feeds.space_weather() {
        println!(
            "space: Kp now {:?}; {:?}",
            s.kp_now.as_ref().map(|k| space::kp_words(k.kp)),
            s.scales.as_ref().map(|s| s.words())
        );
    }
    if let Some(a) = feeds.aurora() {
        println!(
            "aurora: peak {:.0}%, San Diego {:.0}%",
            a.peak() * 100.0,
            a.chance(32.7, -117.2) * 100.0
        );
    }
    if let Some(l) = feeds.launches() {
        for x in launches::near(&l, SAN_DIEGO, 600.0).iter().take(2) {
            println!(
                "launch: {} | {}",
                x.describe(),
                x.visibility(SAN_DIEGO).hint
            );
        }
    }
    if let Some(p) = feeds.passes() {
        println!("visible passes in 48 h: {}", p.len());
        for x in p.iter().take(3) {
            println!("  {}", x.describe());
        }
    }
    for s in feeds.planets(t).iter().filter(|s| s.visible_now) {
        println!("planet: {}", s.describe());
    }
    if let Some(h) = feeds.hrrr() {
        let (u, v) = h
            .wind(hrrr::Level::Hpa250, SAN_DIEGO.lat, SAN_DIEGO.lon)
            .unwrap_or_default();
        println!(
            "hrrr {}: 250 hPa wind {:.0} kt; cloud {:?}%; visibility {:?} m",
            astro::clock(h.time),
            (u * u + v * v).sqrt() / 0.514_444,
            h.cloud_cover(SAN_DIEGO.lat, SAN_DIEGO.lon),
            h.visibility_m(SAN_DIEGO.lat, SAN_DIEGO.lon)
        );
    }
    if let Some(m) = feeds.mrms() {
        println!(
            "mrms {}: San Diego {:?} dBZ",
            astro::clock(m.time),
            m.dbz(SAN_DIEGO.lat, SAN_DIEGO.lon)
        );
    }
}
