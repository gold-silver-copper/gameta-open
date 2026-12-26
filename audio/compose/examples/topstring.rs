//! Bench only (never merged): the violin's top string, place by place: whether
//! its notes hold, and what would make them.
use dsp::cello::{Ask, Cellist, STRINGS, Size};

const RATE: f32 = 96_000.0;

/// Of separate notes up string `string`: the share that slips more than 1.35
/// times a period over its last half, how far off pitch the others are.
fn notes(size: &Size, string: usize, up: usize, loud: f32, len: f64) -> Vec<(f32, f32)> {
    (1..=6u32)
        .map(|seed| {
            let pitch = size.midi(string) + up as f32;
            let ask = Ask { string: Some(string as u8), loud, vibrato: 0.0, ..Ask::new(0.1, len, pitch) };
            let mut p = Cellist::of(size, RATE, seed, &[ask]);
            let period = RATE / dsp::hz(pitch);
            let (mut goes, mut was, mut held) = (0, false, 0.0f32);
            let (from, to) = (((0.1 + 0.5 * len) * f64::from(RATE)) as usize, ((0.05 + len) * f64::from(RATE)) as usize);
            for k in 0..to {
                p.run();
                let slides = p.cello().felt(string).1 != 0.0;
                if slides && !was && held > 0.05 * period && k >= from {
                    goes += 1;
                }
                held = if slides { 0.0 } else { held + 1.0 };
                was = slides;
            }
            let often = goes as f32 * period / (to - from) as f32;
            (often, p.bow().place / size.length)
        })
        .collect()
}

fn show(what: &str, size: &Size, string: usize) {
    for loud in [-10.0f32, 0.0, 4.0] {
        for len in [0.25f64, 1.0] {
            let row: Vec<String> = (0..=24)
                .step_by(2)
                .map(|up| {
                    let v = notes(size, string, up, loud, len);
                    let twice = v.iter().filter(|x| x.0 > 1.35).count();
                    let less = v.iter().filter(|x| x.0 < 0.7).count();
                    format!("{twice}/{less}")
                })
                .collect();
            println!("TOP {what} string {string} loud {loud} len {len}: {}", row.join(" "));
        }
    }
}

fn main() {
    let v = Size::VIOLIN;
    std::thread::scope(|s| {
        s.spawn(|| (2..STRINGS).for_each(|k| show("now", &v, k)));
        s.spawn(|| {
            for w in [0.7f32, 1.4, 2.0] {
                let mut x = v;
                x.player.weight *= w;
                show(&format!("weight x{w}"), &x, 3);
            }
        });
        s.spawn(|| {
            for w in [0.7f32, 1.4] {
                let mut x = v;
                x.player.place *= w;
                show(&format!("place x{w}"), &x, 3);
            }
            let mut x = v;
            x.ribbon *= 0.5;
            show("half the ribbon", &x, 3);
        });
        s.spawn(|| {
            for w in [0.4f32, 0.0] {
                let mut x = v;
                x.strings[3].stiff *= w;
                show(&format!("stiff x{w}"), &x, 3);
            }
            let mut x = v;
            x.strings[3].top *= 0.5;
            show("top x0.5", &x, 3);
        });
    });
}
