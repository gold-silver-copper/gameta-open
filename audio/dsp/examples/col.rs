//! Bench only (never merged): how bright a bow is by the bridge and over the
//! board, by place and weight, as a microphone hears it.
use dsp::cello::{Bow, Cello, Hand, Size, Stop, size::node_by};
fn main() {
    let sizes = [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS];
    std::thread::scope(|s| for size in sizes { s.spawn(move || {
        let (rate, how) = (88_200.0f32, size.player);
        let mut said = |what: &str, by: f32, weight: f32, speed_by: f32, flat_by: f32, noded: bool| {
            let mut all: Vec<(f32, f32, f32)> = [3.0f32, 4.0, 5.0, 6.0, 7.0, 9.0, 10.0].iter().map(|up| {
                let hz = dsp::hz(size.midi(1) + up); let mut c = Cello::of(&size, rate, 1);
                let (sounding, z) = (c.sounding(1, hz), c.z(1)); let long = sounding * size.length;
                let near = (how.near(-1.35, by)).clamp(0.02, 0.24);
                let near = if noded { node_by(&c.nodes(1, hz).map(|n| n / long), near, 0.24) } else { near };
                let speed = how.pace(z, sounding, -1.35, 1.0) * speed_by * near;
                let mut hand = Hand::OFF; hand.stops[1][0] = Stop { at: c.stop(1, hz), firm: 1.0 };
                let bow = Bow { speed, force: weight * how.weight * z * speed / near, place: near * long, angle: size.on(1.0), flat: how.tilted(0.86, sounding) * flat_by, ..Bow::UP };
                let (mut y, mut goes, mut was, mut held) = (Vec::new(), 0u32, false, 1.0f32);
                for i in 0..(1.4 * rate) as usize { let up = (i as f32 / (0.08 * rate)).min(1.0); let h = c.run(&Bow { speed: speed * up, ..bow }, &hand); if i as f32 >= 0.6 * rate { y.push(h[0]); let now = c.felt(1).1 != 0.0; if now && !was && held > 0.05 { goes += 1; } held = if now { 0.0 } else { held + hz / rate }; was = now; } }
                let p = dsp::measure::band_power(&y, rate, 8_192, 2_048, &[(5.0 * hz, 12_000.0), (20.0, 12_000.0)]);
                ((p[0] / p[1]).sqrt(), goes as f32 / 0.8 / hz, 10.0 * p[1].log10())
            }).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("COL {} {what} by {by:.2} weight {weight:.2} speed {speed_by:.2} flat {flat_by:.2} node {noded}: bright {:.3} (from {:.3} to {:.3}) goes wrong {} loud {:.1}", size.name, all[3].0, all[1].0, all[5].0, all.iter().filter(|a| !(0.8..1.3).contains(&a.1)).count(), all.iter().map(|a| a.2).sum::<f32>() / 7.0);
        };
        said("plain", 1.0, 1.0, 1.0, 1.0, true);
        for by in [0.3f32, 0.4, 0.5, 0.6] { for weight in [1.2f32, 1.7, 2.4] { for noded in [false, true] { said("bridge", by, weight, 1.2, 0.5, noded); } } }
        for by in [1.4f32, 1.7, 2.0] { for weight in [0.5f32, 0.7, 0.9] { for flat in [1.0f32, 1.6, 2.2] { said("board", by, weight, 0.75, flat, true); } } }
        for weight in [0.7f32, 0.9] { said("board", 1.7, weight, 0.75, 1.0, false); }
    }); });
}
