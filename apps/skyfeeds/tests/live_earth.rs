//! One live check per weather and earth source, run by hand:
//! `cargo test -p skyfeeds --test live_earth -- --ignored --test-threads 1`.

#![allow(clippy::panic)]

use skyfeeds::geo::{LatLon, SAN_DIEGO};
use skyfeeds::*;

fn get(url: &str) -> Vec<u8> {
    let ua = format!("{} (+{})", net::USER_AGENT, photo::CONTACT);
    match net::get(url, &[("User-Agent", ua.as_str())]) {
        Ok(b) => b,
        Err(e) => panic!("{url}: {e}"),
    }
}

#[test]
#[ignore]
fn nws_alerts_zones_and_forecast() {
    let a = nws::parse_alerts(&get(&format!("{}&area=CA", nws::ALERTS))).unwrap();
    println!("nws: {} alerts in force in California", a.len());
    for x in a.iter().take(5) {
        println!("  {}", x.plain());
    }
    if let Some(z) = a.iter().flat_map(|a| a.zones.first()).next() {
        let zone = nws::parse_zone(&get(z)).unwrap();
        println!(
            "  zone {} {}: {} rings",
            zone.id,
            zone.name,
            zone.areas.len()
        );
        assert!(!zone.areas.is_empty());
    }
    let p = nws::parse_point(&get(&nws::point_url(SAN_DIEGO))).unwrap();
    let f = nws::parse_forecast(&get(&p.forecast)).unwrap();
    println!("nws: {:?}: {}: {}", p.place, f[0].name, f[0].detailed);
    assert!(!f.is_empty());
}

#[test]
#[ignore]
fn tropical_storms() {
    let mut s = tropical::parse_nhc(&get(tropical::NHC)).unwrap();
    s.extend(tropical::parse_jtwc(&get(tropical::JTWC)).unwrap());
    println!("tropical: {} storms", s.len());
    for st in &mut s {
        for u in [st.cone_kmz.clone(), st.track_kmz.clone()]
            .into_iter()
            .flatten()
        {
            tropical::add_kmz(st, &get(&u)).unwrap();
        }
        println!(
            "  {} ({} cone rings, {} points)",
            st.plain(),
            st.cone.len(),
            st.points.len()
        );
    }
}

#[test]
#[ignore]
fn smoke_fires_and_perimeters() {
    let t = net::now() - 86_400.0;
    let s = smoke::parse_smoke(&get(&smoke::smoke_url(t))).unwrap();
    let f = smoke::parse_hms_fires(&get(&smoke::fires_url(t))).unwrap();
    let p = smoke::parse_wfigs(&get(smoke::WFIGS)).unwrap();
    println!(
        "hms: {} smoke plumes, {} fires yesterday; wfigs: {} perimeters",
        s.len(),
        f.len(),
        p.len()
    );
    if let Some(big) = p
        .iter()
        .max_by(|a, b| a.acres.unwrap_or(0.0).total_cmp(&b.acres.unwrap_or(0.0)))
    {
        println!("  biggest: {}", big.plain());
    }
    assert!(!f.is_empty());
}

#[test]
#[ignore]
fn open_meteo_weather_and_air() {
    let w = openmeteo::parse_forecast(&get(&openmeteo::forecast_url(SAN_DIEGO))).unwrap();
    let tokyo =
        openmeteo::parse_forecast(&get(&openmeteo::forecast_url(LatLon::new(35.55, 139.78))))
            .unwrap();
    let a = openmeteo::parse_air(&get(&openmeteo::air_url(SAN_DIEGO))).unwrap();
    let t = net::now();
    println!(
        "open-meteo: San Diego {} at {}; {:?}",
        w.plain(),
        w.local_clock(t),
        a.plain()
    );
    println!(
        "open-meteo: Tokyo Haneda {} at {} ({})",
        tokyo.plain(),
        tokyo.local_clock(t),
        tokyo.time_zone
    );
    assert_eq!(tokyo.utc_offset_s, 9.0 * 3600.0);
}

#[test]
#[ignore]
fn buoys_and_tides() {
    let b = sea::parse_ndbc(&get(sea::NDBC)).unwrap();
    println!("ndbc: {} stations", b.len());
    for x in b
        .iter()
        .filter(|b| geo::distance(SAN_DIEGO, b.at) < 60_000.0)
    {
        println!("  {} {}", x.id, x.plain());
    }
    let t = sea::parse_tides(&get(&sea::tides_url(sea::SAN_DIEGO_TIDES, net::now(), 48))).unwrap();
    let (at, m, name) = sea::parse_level(&get(&sea::level_url(sea::SAN_DIEGO_TIDES))).unwrap();
    println!(
        "tides: {name}: {m:.2} m at {}; next {:?}",
        astro::clock(at),
        t.first()
    );
    assert!(t.len() >= 4);
}

#[test]
#[ignore]
fn volcanoes() {
    let list = volcano::parse_vaac_list(&get(volcano::VAAC)).unwrap();
    println!("vaac: {} volcanoes with ash KML", list.len());
    if let Some(a) = list.first() {
        for ash in volcano::parse_ash(&get(&a.kml), a).unwrap() {
            println!("  {}", ash.plain());
        }
    }
    let g = volcano::parse_gvp(&get(volcano::GVP)).unwrap();
    println!(
        "gvp: {} volcanoes this week, first {:?}",
        g.len(),
        g.first().map(|g| &g.volcano)
    );
    assert!(!g.is_empty());
}

#[test]
#[ignore]
fn below_towns_and_landmarks() {
    let admin = below::parse_admin1(&get(below::ADMIN1));
    let p = below::parse_cities(&get(below::CITIES), &admin).unwrap();
    println!("geonames: {} towns", p.all.len());
    for q in [
        SAN_DIEGO,
        LatLon::new(32.62, -116.95),
        LatLon::new(36.1, -112.1),
        LatLon::new(35.0, -125.0),
    ] {
        println!("  {q:?}: {:?}", p.describe(q));
    }
    let l = below::parse_geosearch(&get(&below::geosearch_url(
        LatLon::new(32.7341, -117.1446),
        2000.0,
        10,
    )))
    .unwrap();
    let s = below::parse_summary(&get(&below::summary_url(&l[0].title))).unwrap();
    println!(
        "wikipedia: {} near Balboa Park; {}: {}",
        l.len(),
        s.title,
        s.extract
    );
    assert!(p.all.len() > 40_000);
}

#[test]
#[ignore]
fn satellite_view() {
    let bird = satview::bird_for(SAN_DIEGO).unwrap();
    let t = net::now();
    let layer = satview::layer_for(bird, SAN_DIEGO, t);
    let b = satview::view_box(SAN_DIEGO, 300.0);
    for slot in satview::slots(t) {
        let img = imagery::decode_png(&get(&satview::url(layer, b, 512, 512, slot))).unwrap();
        if !satview::is_blank(&img) {
            println!(
                "satview: {layer} at {} ({:.0} min old)",
                satview::iso(slot),
                (t - slot) / 60.0
            );
            return;
        }
        println!("satview: {layer} has nothing at {}", satview::iso(slot));
    }
    panic!("no image in 90 minutes");
}
