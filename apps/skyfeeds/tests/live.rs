//! One live check per source, run by hand (they use the network and some
//! spend metered quota): `cargo test -p skyfeeds --test live -- --ignored
//! --test-threads 1`.

#![allow(clippy::panic)]

use skyfeeds::geo::SAN_DIEGO;
use skyfeeds::net::{self, Cache};
use skyfeeds::*;

fn get(url: &str) -> Vec<u8> {
    match net::get(url, &[]) {
        Ok(b) => b,
        Err(e) => panic!("{url}: {e}"),
    }
}

#[test]
#[ignore]
fn opensky_view() {
    let (a, b, c, d) = opensky_box(SAN_DIEGO);
    let (t, list) = aircraft::parse_opensky(&get(&format!("https://opensky-network.org/api/states/all?lamin={a}&lomin={b}&lamax={c}&lomax={d}&extended=1"))).unwrap();
    println!("opensky: {} aircraft at {t}", list.len());
    assert!(!list.is_empty());
}

#[test]
#[ignore]
fn adsblol_view() {
    let (_, list) = aircraft::parse_readsb(
        &get("https://api.adsb.lol/v2/point/32.72/-117.16/60"),
        aircraft::Origin::AdsbLol,
    )
    .unwrap();
    println!("adsb.lol: {} aircraft", list.len());
    assert!(!list.is_empty());
}

#[test]
#[ignore]
fn adsbfi_view() {
    let (_, list) = aircraft::parse_readsb(
        &get("https://opendata.adsb.fi/api/v3/lat/32.72/lon/-117.16/dist/60"),
        aircraft::Origin::AdsbFi,
    )
    .unwrap();
    println!("adsb.fi: {} aircraft", list.len());
    assert!(!list.is_empty());
}

#[test]
#[ignore]
fn lookups() {
    for a in [
        lookup::Ask::Aircraft(0xa0f1bb),
        lookup::Ask::Route("SWA1234".into()),
    ] {
        let v = lookup::fetch(&a).unwrap();
        let mut l = lookup::Lookups::default();
        l.answer(&a, 0.0, &v);
        println!(
            "{a:?}: {}",
            v.to_string().chars().take(120).collect::<String>()
        );
    }
    assert!(
        lookup::parse_adsbdb_aircraft(&lookup::fetch(&lookup::Ask::Aircraft(0xa0f1bb)).unwrap())
            .is_some()
    );
}

#[test]
#[ignore]
fn reference_files() {
    let a = reference::parse_airports(&get(reference::AIRPORTS), &get(reference::RUNWAYS)).unwrap();
    let l = reference::parse_airlines(&get(reference::AIRLINES)).unwrap();
    println!("{} airports, {} airlines", a.list.len(), l.by_icao.len());
    assert!(a.get("KSAN").is_some_and(|k| k.runways.len() == 1));
}

#[test]
#[ignore]
fn aviation_weather() {
    let m = wx::parse_metars(&net::gunzip(&get(wx::METARS)).unwrap()).unwrap();
    let (n, d) = wx::nearest_metar(&m, SAN_DIEGO, net::now(), 3.0 * 3600.0).unwrap();
    println!(
        "{} metars; nearest {} at {:.1} km: {}",
        m.len(),
        n.station,
        d / 1000.0,
        n.summary()
    );
    let t = wx::parse_tafs(&get(&format!(
        "{}/taf?bbox=30,-120,35,-114&format=json",
        wx::API
    )))
    .unwrap();
    let a = wx::parse_airsigmets(&get(&format!("{}/airsigmet?format=json", wx::API))).unwrap();
    let i = wx::parse_isigmets(&get(&format!("{}/isigmet?format=json", wx::API))).unwrap();
    let g = wx::parse_gairmets(&get(&format!("{}/gairmet?format=json", wx::API))).unwrap();
    println!(
        "{} tafs, {} sigmets, {} intl sigmets, {} g-airmets",
        t.len(),
        a.len(),
        i.len(),
        g.len()
    );
    assert!(m.len() > 1000 && !t.is_empty());
}

#[test]
#[ignore]
fn radar() {
    let r = imagery::parse_rainviewer(&get(imagery::RAINVIEWER)).unwrap();
    let (x, y) = imagery::tile_of(32.72, -117.16, 5);
    let t = imagery::decode_png(&get(&r.tile_url(r.frames.len() - 1, 5, x, y).unwrap())).unwrap();
    println!(
        "radar: {} frames, tile {}x{}",
        r.frames.len(),
        t.width,
        t.height
    );
}

#[test]
#[ignore]
fn clouds() {
    let mut v = Vec::new();
    for (layer, lon) in imagery::GEOSTATIONARY {
        v.push((
            imagery::decode_png(&get(&imagery::gibs_url(layer, 1024, 512, None))).unwrap(),
            lon,
        ));
    }
    let c = imagery::composite(&v).unwrap();
    let seen = c.pixels.chunks(4).filter(|p| p[3] > 0).count();
    println!(
        "infrared mosaic: {:.0}% of the world",
        seen as f64 * 100.0 / (1024.0 * 512.0)
    );
    let tc = imagery::decode_png(&get(&imagery::gibs_url(
        imagery::TRUE_COLOUR,
        1024,
        512,
        None,
    )))
    .unwrap();
    assert_eq!((tc.width, tc.height), (1024, 512));
}

#[test]
#[ignore]
fn gfs_winds() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/skyfeeds-test/live");
    let g = gfs::fetch_latest(&Cache { dir }, net::now()).unwrap();
    let (s, d) = g.wind(gfs::Level::Hpa250, 32.72, -117.16).unwrap();
    println!(
        "gfs cycle {}: 250 hPa over San Diego {s:.0} m/s from {d:.0}; {:.0} hPa",
        g.time,
        g.pressure_at(32.72, -117.16).unwrap()
    );
    assert!(s < 150.0);
}

#[test]
#[ignore]
fn lightning() {
    let (_, bucket) = glm::SATELLITES[0];
    let keys = glm::parse_list(&get(&format!(
        "{bucket}/?list-type=2&prefix={}",
        glm::hour_prefix(net::now() - 120.0)
    )));
    let k = keys.last().unwrap();
    let f = glm::parse_glm(&get(&format!("{bucket}/{k}")), glm::file_start(k).unwrap()).unwrap();
    println!(
        "glm: {} files this hour, {} flashes in {k}",
        keys.len(),
        f.len()
    );
}

#[test]
#[ignore]
fn quakes_and_fires() {
    let q = world::parse_usgs(&get(world::USGS)).unwrap();
    let f = world::parse_firms(&get(world::FIRMS)).unwrap();
    println!("{} quakes, {} fires", q.len(), f.len());
    assert!(!q.is_empty() && !f.is_empty());
}

#[test]
#[ignore]
fn satellites() {
    // CelesTrak blocks an address that asks for a file more than about
    // once in two hours, so this reads the copy `Feeds` cached (run the
    // `now` example first) and asks SatNOGS live.
    let cached = Cache::default_dir().read("satellites/stations.tle");
    if let Some((b, at)) = cached {
        println!(
            "celestrak (cached {:.0} s ago): {} stations",
            net::now() - at,
            orbit::parse_tle(&b, "stations").unwrap().len()
        );
    }
    let s = orbit::parse_satnogs(&get("https://db.satnogs.org/api/tle/?format=json")).unwrap();
    let iss = s.iter().find(|x| x.norad == orbit::ISS).unwrap();
    let f = iss.at(net::now()).unwrap();
    println!(
        "satnogs: {} satellites; ISS over {:.1}, {:.1} at {:.0} km",
        s.len(),
        f.at.lat,
        f.at.lon,
        f.alt_km
    );
}

/// Asks with `SKYWATCH_CONTACT`, else SKYWATCH's own contact, in the
/// User-Agent (Planespotters asks for one).
#[test]
#[ignore]
fn planespotters_photo() {
    let contact = std::env::var("SKYWATCH_CONTACT").unwrap_or_else(|_| photo::CONTACT.into());
    let ua = format!("{} (+{contact})", net::USER_AGENT);
    let h = [("User-Agent", ua.as_str())];
    let json = net::get(&format!("{}/a8a82f", photo::API), &h).unwrap();
    let (thumb, link, who) = photo::parse(&json).unwrap().unwrap();
    let jpeg = net::get(&thumb, &h).unwrap();
    println!("planespotters: {} bytes, {who}, {link}", jpeg.len());
    assert_eq!(jpeg.get(..2), Some(&[0xff, 0xd8][..]), "a JPEG");
}
