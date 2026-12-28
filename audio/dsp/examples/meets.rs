//! Bench only (never merged): one open string set ringing in a chord's section, by itself.
use dsp::cello::{Ask, Cellist, Section, Size, Turns};
const R: f32 = 88_200.0;
fn main() {
    // A short stroke on the open G by one cello, the two others silent: what rings on after.
    for (what, p) in [("open G", 43.0f32), ("open D", 50.0), ("open A", 57.0), ("A2 on the G", 45.0), ("E3", 52.0)] {
        let lines: Vec<Vec<Ask>> = [p, 36.0, 36.0].iter().enumerate().map(|(k, p)| if k == 0 { vec![Ask { vibrato: 0.0, ..Ask::new(0.1, 0.6, *p) }] } else { vec![Ask { vibrato: 0.0, ..Ask::new(30.0, 0.5, *p) }] }).collect();
        let n = (4.0 * R) as usize / 2; let t = Turns::default();
        let mut c: Vec<Cellist> = lines.iter().map(|l| Cellist::of(&Size::CELLO, R, 1, l)).collect();
        let was: Vec<f32> = (0..n).flat_map(|_| { let mut s = [0.0f32; 2]; for c in &mut c { for (s, x) in s.iter_mut().zip(c.run_pair()) { *s += x[0] + x[1]; } } s }).collect();
        let mut s = Section::planned(&Size::CELLO, R, 1, &lines, &t);
        let now: Vec<f32> = (0..n).flat_map(|_| s.run_pair().map(|x| x[0] + x[1])).collect();
        for k in 1..7 { let hz = dsp::hz(p) * k as f32; let band = [(0.98 * hz, 1.02 * hz)];
            let lv = |x: &[f32], a: f32| 10.0 * dsp::measure::band_power(&x[(a * R) as usize..((a + 0.4) * R) as usize], R, 16_384, 4096, &band)[0].max(1e-20).log10();
            let at = [0.3f32, 0.9, 1.4, 2.0, 2.8, 3.5];
            println!("PLUCK {what} partial {k}: was {:.0?}, now {:+.1?}", at.map(|a| lv(&was, a)), at.map(|a| lv(&now, a) - lv(&was, a)));
        }
    }
}
