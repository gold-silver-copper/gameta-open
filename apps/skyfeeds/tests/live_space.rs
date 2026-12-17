//! One live check per space source, run by hand (they use the network;
//! LL2 allows 15 requests an hour, CelesTrak one download per group per
//! two hours): `cargo test -p skyfeeds --test live_space -- --ignored
//! --test-threads 1 --nocapture`.

#![allow(clippy::panic)]

use skyfeeds::geo::SAN_DIEGO;
use skyfeeds::{astro, launches, net, orbit, passes, planets, space};

fn get(url: &str) -> Vec<u8> {
    let ua = format!(
        "{} (+https://github.com/gold-silver-copper/gameta-open)",
        net::USER_AGENT
    );
    match net::get(url, &[("User-Agent", &ua)]) {
        Ok(b) => b,
        Err(e) => panic!("{url}: {e}"),
    }
}

fn when(t: f64) -> String {
    format!("{} {} UTC", astro::date(t), astro::clock(t))
}

#[test]
#[ignore]
fn swpc_kp() {
    let k3 = space::parse_kp(&get(space::KP_3H)).unwrap();
    let k1 = space::parse_kp(&get(space::KP_1M)).unwrap();
    let (a, b) = (k3.last().unwrap(), k1.last().unwrap());
    println!(
        "Kp 3-hour {} at {}; Kp now (1-minute estimate) {} at {}: {}",
        a.kp,
        when(a.unix),
        b.kp,
        when(b.unix),
        space::kp_words(b.kp)
    );
    assert!(net::now() - b.unix < 3600.0);
}

#[test]
#[ignore]
fn swpc_alerts_and_scales() {
    let s = space::parse_scales(&get(space::SCALES)).unwrap();
    println!(
        "scales now R{} S{} G{} (G predicted {}): {:?}",
        s.r,
        s.s,
        s.g,
        s.g_predicted,
        s.words()
    );
    let a = space::parse_alerts(&get(space::ALERTS)).unwrap();
    for x in a.iter().take(5) {
        println!("{}: {}", when(x.issued), x.words);
    }
    assert!(!a.is_empty());
}

#[test]
#[ignore]
fn swpc_ovation() {
    let a = space::parse_ovation(&get(space::OVATION)).unwrap();
    println!(
        "aurora for {}: peak {:.0}%, San Diego {:.0}%, Fairbanks {:.0}%",
        when(a.forecast),
        a.peak() * 100.0,
        space::aurora_chance(&a, SAN_DIEGO.lat, SAN_DIEGO.lon) * 100.0,
        a.chance(64.84, -147.72) * 100.0
    );
    assert!(a.peak() > 0.0);
    assert_eq!(a.drape(720, 360).pixels.len(), 720 * 360 * 4);
}

#[test]
#[ignore]
fn ll2_upcoming() {
    let l = launches::parse_launches(&get(launches::UPCOMING)).unwrap();
    println!(
        "{} upcoming launches; next: {}",
        l.len(),
        l.first().map(|x| x.describe()).unwrap_or_default()
    );
    for x in launches::near(&l, SAN_DIEGO, 600.0) {
        let v = x.visibility(SAN_DIEGO);
        let a = x.ascent(100.0, 1000.0);
        println!(
            "near: {} at {} ({}), webcast {:?}\n  {}\n  heading {:.0} deg (estimate)",
            x.describe(),
            when(x.window_start),
            x.orbit,
            x.webcast,
            v.hint,
            a.azimuth
        );
    }
    assert!(!l.is_empty());
}

#[test]
#[ignore]
fn iss_passes_over_san_diego() {
    let sats = orbit::parse_tle(
        &get("https://celestrak.org/NORAD/elements/gp.php?GROUP=stations&FORMAT=tle"),
        "stations",
    )
    .unwrap();
    let iss = sats.iter().find(|s| s.norad == orbit::ISS).unwrap();
    let now = net::now();
    let list = passes::passes(iss, SAN_DIEGO, now, 48.0, 10.0);
    for p in &list {
        println!("{}", p.describe());
        if let (Some(a), Some(b)) = (p.visible_from, p.visible_until) {
            println!(
                "  visible {} to {}, peak {:.0} deg",
                when(a.unix),
                when(b.unix),
                p.peak.elevation
            );
        }
    }
    let t = std::time::Instant::now();
    let vis = passes::visible_passes(&sats, SAN_DIEGO, now, 48.0, 10.0);
    println!(
        "{} visible passes of {} stations in {:?}",
        vis.len(),
        sats.len(),
        t.elapsed()
    );
    assert!(!list.is_empty());
}

#[test]
#[ignore]
fn celestrak_active_group() {
    let sats = orbit::parse_tle(&get(passes::ACTIVE), passes::ACTIVE_GROUP).unwrap();
    println!("active: {} satellites", sats.len());
    assert!(sats.len() > 5000);
}

#[test]
#[ignore]
fn planets_now() {
    for s in planets::sky(SAN_DIEGO, net::now()) {
        println!(
            "{} (visible now: {}; rises {:?}, sets {:?})",
            s.describe(),
            s.visible_now,
            s.rise.map(when),
            s.set.map(when)
        );
    }
}
