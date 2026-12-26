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

fn main() {
    for n in [4usize, 2, 1] {
        dsp::cello::string::STIFFS.store(n, std::sync::atomic::Ordering::SeqCst);
        std::thread::scope(|scope| {
            for size in Size::ALL {
                scope.spawn(move || {
                    for string in 0..STRINGS {
                        // (Every place on a violin's top string, every third elsewhere.)
                        let fine = size.name == "violin" && string == 3;
                        let ups: Vec<usize> = (0..=size.player.up as usize).step_by(if fine { 1 } else { 3 }).collect();
                        let (mut twice, mut less, mut all, mut worst) = (0, 0, 0, Vec::new());
                        for up in ups {
                            for loud in [-10.0f32, 0.0, 4.0] {
                                for len in [0.25f64, 1.0] {
                                    let v = notes(&size, string, up, loud, len);
                                    let (a, b) = (v.iter().filter(|x| x.0 > 1.35).count(), v.iter().filter(|x| x.0 < 0.7).count());
                                    (twice, less, all) = (twice + a, less + b, all + v.len());
                                    if a + b >= 4 {
                                        worst.push(format!("+{up}/{loud}/{len}:{a}/{b}"));
                                    }
                                }
                            }
                        }
                        println!("STIFFS {n} {} string {string}: of {all} twice {twice} choked {less} | {}", size.name, worst.join(" "));
                    }
                });
            }
        });
    }
}
