//! Live checks of the gridded US weather (NOAA HRRR and MRMS), run by
//! hand: `cargo test -p skyfeeds --test live_grid -- --ignored
//! --test-threads 1`. They fetch about 20 MB (HRRR) and 3 MB (MRMS).

use skyfeeds::geo::SAN_DIEGO;
use skyfeeds::net::{self, Cache};
use skyfeeds::{hrrr, mrms};
use std::path::Path;
use std::time::Instant;

fn cache() -> Cache {
    Cache {
        dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/skyfeeds-live-grid"),
    }
}

#[test]
#[ignore]
fn hrrr_now() {
    let t = Instant::now();
    let h = match hrrr::fetch_latest(&cache(), net::now()) {
        Ok(h) => h,
        Err(e) => panic!("hrrr: {e}"),
    };
    println!(
        "hrrr: cycle {} ({:.0} min old), fetched and decoded in {:.1} s",
        h.time,
        (net::now() - h.time) / 60.0,
        t.elapsed().as_secs_f64()
    );
    let (lat, lon) = (SAN_DIEGO.lat, SAN_DIEGO.lon);
    for l in hrrr::Level::ALL {
        let (u, v) = h.wind(l, lat, lon).unwrap();
        let from = (u.atan2(v).to_degrees() + 180.0).rem_euclid(360.0);
        println!(
            "  San Diego {}: {:.0} kt from {from:.0}",
            l.name(),
            u.hypot(v) / skyfeeds::geo::KT
        );
    }
    println!(
        "  San Diego: vis {:?} m, cloud {:?} % (layers {:?}), ceiling {:?} m, gust {:?} m/s, rain {:?} mm/h, {:?} dBZ, turbulence {:?}",
        h.visibility_m(lat, lon),
        h.cloud_cover(lat, lon),
        h.cloud_layers(lat, lon),
        h.ceiling_m(lat, lon),
        h.gust(lat, lon),
        h.precip_mm_h(lat, lon),
        h.reflectivity_dbz(lat, lon),
        h.turbulence(lat, lon),
    );
    // The roughest jet-level air on the grid.
    let ti = h.turbulence_field().unwrap();
    let (k, worst) = ti
        .values
        .iter()
        .enumerate()
        .filter(|v| v.1.is_finite())
        .fold((0, 0f32), |a, (k, &v)| if v > a.1 { (k, v) } else { a });
    let (wl, wo) = ti.grid.latlon((k % ti.ni) as f64, (k / ti.ni) as f64);
    println!("  roughest: TI1 {worst:.1} at {wl:.2} N {:.2} W", -wo);
    let (dl, dn) = (39.74, -104.99);
    println!(
        "  Denver: ceiling {:?} m, vis {:?} m",
        h.ceiling_m(dl, dn),
        h.visibility_m(dl, dn)
    );
    let jet = h.wind(hrrr::Level::Hpa250, lat, lon).unwrap();
    assert!(jet.0.hypot(jet.1) < 120.0);
    assert!(h.visibility_m(lat, lon).unwrap() > 0.0);
    assert!(!h.covers(30.0, -150.0));
    let img = h
        .drape(
            hrrr::Which::CloudTotal,
            skyfeeds::grib::Bounds {
                south: 30.0,
                west: -120.0,
                north: 35.0,
                east: -114.0,
            },
            64,
            48,
        )
        .unwrap();
    assert!(img.iter().all(|v| (0.0..=100.0).contains(v)));
}

#[test]
#[ignore]
fn mrms_now() {
    for p in [
        mrms::Product::Composite,
        mrms::Product::LowestAltitude,
        mrms::Product::PrecipRate,
    ] {
        let t = Instant::now();
        let m = match mrms::fetch_product(&cache(), p, net::now()) {
            Ok(m) => m,
            Err(e) => panic!("mrms {p:?}: {e}"),
        };
        let f = &m.field;
        let (k, _) = f
            .values
            .iter()
            .enumerate()
            .fold((0, 0u8), |a, (k, &v)| if v > a.1 { (k, v) } else { a });
        let (pl, po) = f.grid.latlon((k % f.ni) as f64, (k / f.ni) as f64);
        let seen = f.values.iter().filter(|&&v| v != 0).count();
        println!(
            "mrms {p:?}: {:.1} min old, {} x {}, {:.1} s; peak {:?} at {pl:.2} N {:.2} W; radar sees {:.0}% of the grid; San Diego {:?}",
            (net::now() - m.time) / 60.0,
            f.ni,
            f.nj,
            t.elapsed().as_secs_f64(),
            m.value(pl, po),
            -po,
            100.0 * seen as f64 / f.values.len() as f64,
            m.value(SAN_DIEGO.lat, SAN_DIEGO.lon),
        );
        assert_eq!((f.ni, f.nj), (7000, 3500));
        assert!(net::now() - m.time < 1800.0);
        assert!(seen > f.values.len() / 4);
    }
}
