//! Bench only (never merged): a chord's shared open strings against a cello each.
use dsp::cello::{Ask, Cellist, Section, Size, Turns};
const R: f32 = 88_200.0;
fn main() {
    for (size, chord, meet) in [(Size::CELLO, vec![38.0f32, 45.0, 52.0], vec![57.0f32, 69.0, 50.0, 62.0]), (Size::CELLO, vec![42.0, 52.0, 55.0, 60.0], vec![55.0, 67.0, 62.0, 74.0, 57.0]), (Size::CELLO, vec![40.0, 45.0, 55.0], vec![57.0, 64.0, 62.0, 67.0]), (Size::VIOLA, vec![50.0, 57.0, 64.0], vec![69.0, 74.0, 62.0]), (Size::VIOLA, vec![52.0, 56.0, 64.0], vec![69.0, 76.0, 62.0])] {
        let run = |late: f64, whole: bool, off: bool| -> Vec<f32> {
            let lines: Vec<Vec<Ask>> = chord.iter().map(|p| vec![Ask { vibrato: 0.0, ..Ask::new(0.1 + late, 1.9, *p) }]).collect();
            let _ = off; let t = Turns::default(); let n = (3.6 * R) as usize / 2;
            if whole { let mut c: Vec<Cellist> = lines.iter().map(|l| Cellist::of(&size, R, 1, l)).collect(); (0..n).flat_map(|_| { let mut s = [0.0f32; 2]; for c in &mut c { for (s, x) in s.iter_mut().zip(c.run_pair()) { *s += x[0] + x[1]; } } s }).collect() }
            else { let mut s = Section::planned(&size, R, 1, &lines, &t); (0..n).flat_map(|_| s.run_pair().map(|x| x[0] + x[1])).collect() }
        };
        let (was, now, chance) = (run(0.0, true, false), run(0.0, false, false), run(0.003, true, false));
        for p in chord.iter().chain(&meet) {
            let hz = dsp::hz(*p); let band = [(0.98 * hz, 1.02 * hz)];
            let lv = |x: &[f32], a: f32, b: f32| 10.0 * dsp::measure::band_power(&x[(a * R) as usize..(b * R) as usize], R, 16_384, 4096, &band)[0].max(1e-20).log10();
            let by = |x: &[f32]| [(0.8f32, 1.95f32), (2.15, 2.55), (2.6, 3.0), (3.1, 3.5)].map(|(a, b)| lv(x, a, b) - lv(&was, a, b));
            println!("MEETS {} {chord:?} at {p} ({:.0} dB bowed, {:.0} let go): now {:+.1?}, chance {:+.1?}", size.name, lv(&was, 0.8, 1.95), lv(&was, 2.15, 2.55), by(&now), by(&chance));
        }
    }
}
