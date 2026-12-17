//! What is over San Diego right now, the nearest METAR, and every
//! source's state: `cargo run -p skyfeeds --example now`.

use skyfeeds::{Config, Feeds, State, astro, geo, net};

fn main() {
    let feeds = Feeds::start(Config::from_env());
    let home = geo::SAN_DIEGO;
    feeds.set_home(home);
    feeds.set_view(home, 100.0);
    println!("Asking every source (up to 60 s)...");
    feeds.wait_first(60.0);
    // Ask the routes of what's overhead, and give the lookups a moment.
    let over = feeds.overhead(40.0, net::now());
    for o in over.iter().take(12) {
        if let Some(c) = feeds
            .traffic()
            .get(o.hex)
            .and_then(|tr| tr.now.callsign.clone())
        {
            let _ = feeds.route(&c);
        }
    }
    std::thread::sleep(std::time::Duration::from_secs(if over.is_empty() {
        0
    } else {
        15
    }));
    let t = net::now();

    let over = feeds.overhead(40.0, t);
    println!(
        "\nOver San Diego now ({} aircraft within 40 km):",
        over.len()
    );
    for o in over.iter().take(12) {
        let route = feeds
            .traffic()
            .get(o.hex)
            .and_then(|tr| tr.now.callsign.clone())
            .map(|c| feeds.route(&c));
        let route = route
            .and_then(|r| {
                r.known()
                    .map(|r| format!("  {} -> {}", r.origin.icao, r.destination.icao))
            })
            .unwrap_or_default();
        println!("  {}{route}", o.describe());
    }
    let interesting = feeds.interesting(home, 250.0, t);
    if !interesting.is_empty() {
        println!("\nInteresting nearby:");
        for i in interesting.iter().take(6) {
            println!(
                "  {:<9} {:>4.0} km  {}",
                i.label,
                i.distance_m / 1000.0,
                i.reasons.join(", ")
            );
        }
    }
    match feeds.nearest_metar(home) {
        Some((m, d)) => println!(
            "\nNearest METAR ({:.0} km): {}\n  {}",
            d / 1000.0,
            m.summary(),
            m.raw
        ),
        None => println!("\nNo METAR yet."),
    }
    if let Some(w) = feeds.winds()
        && let Some((s, d)) = w.wind(skyfeeds::gfs::Level::Hpa250, home.lat, home.lon)
    {
        println!("Jet level (250 hPa): {:.0} kt from {d:.0}", s / geo::KT);
    }
    if let Some(iss) = feeds.iss(t) {
        let l = geo::look(home, 0.0, iss.at, iss.alt_km * 1000.0);
        println!(
            "ISS: over {:.1}, {:.1}, {:.0} km up; {:.0} degrees above San Diego's horizon",
            iss.at.lat, iss.at.lon, iss.alt_km, l.elevation
        );
    }
    let sm = astro::sun_moon(t);
    let (moon_up, _) = astro::moon_look(t, home);
    println!(
        "Sun {:.0} degrees up; Moon {:.0} degrees up, {:.0}% lit",
        astro::sun_height(t, home),
        moon_up,
        sm.moon_lit * 100.0
    );

    println!("\nSources:");
    for s in feeds.status() {
        let age = s
            .updated
            .map(|u| format!("{:.0} s old", (t - u).max(0.0)))
            .unwrap_or_default();
        let state = match s.state {
            State::Live => "live",
            State::Stale => "stale",
            State::Offline => "offline",
            State::RateLimited => "rate-limited",
            State::Waiting => "waiting",
            State::Off => "off",
        };
        println!(
            "  {:<22} {:<13} {:>7} items  {:<12} {}",
            s.source.name(),
            state,
            s.items,
            age,
            s.note
        );
    }
}
