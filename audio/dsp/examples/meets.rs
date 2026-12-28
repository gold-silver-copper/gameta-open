//! Bench only (never merged): a chord let go: how loud its tail is, all of it and where it stays.
use dsp::cello::{Ask, Cellist, Section, Size, Turns};
const R: f32 = 88_200.0;
fn main() {
    let sets: Vec<(Size, Vec<f32>)> = vec![(Size::VIOLA, vec![50.0, 57.0, 64.0]), (Size::VIOLA, vec![52.0, 56.0, 64.0]), (Size::VIOLA, vec![52.0, 59.0, 64.0, 68.0]), (Size::VIOLA, vec![48.0, 55.0, 64.0, 67.0]), (Size::CELLO, vec![38.0, 45.0, 52.0]), (Size::CELLO, vec![42.0, 52.0, 55.0, 60.0]), (Size::CELLO, vec![36.0, 43.0, 52.0, 55.0]), (Size::VIOLIN, vec![62.0, 69.0, 74.0])];
    for (size, chord) in sets {
        let lines: Vec<Vec<Ask>> = chord.iter().map(|p| vec![Ask { vibrato: 0.0, ..Ask::new(0.1, 1.9, *p) }]).collect();
        let n = (5.0 * R) as usize / 2;
        let mut c: Vec<Cellist> = lines.iter().map(|l| Cellist::of(&size, R, 1, l)).collect();
        let was: Vec<f32> = (0..n).flat_map(|_| { let mut s = [0.0f32; 2]; for c in &mut c { for (s, x) in s.iter_mut().zip(c.run_pair()) { *s += x[0] + x[1]; } } s }).collect();
        let mut s = Section::planned(&size, R, 1, &lines, &Turns::default());
        let now: Vec<f32> = (0..n).flat_map(|_| s.run_pair().map(|x| x[0] + x[1])).collect();
        let db = |x: &[f32], a: f32, b: f32| { let y = &x[(a * R) as usize..(b * R) as usize]; 10.0 * (y.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / y.len() as f64 + 1e-20).log10() };
        let at = [(1.0f32, 1.9f32), (2.1, 2.3), (2.4, 2.6), (2.8, 3.0), (3.3, 3.5), (3.9, 4.1), (4.6, 4.8)];
        let base = db(&was, 1.0, 1.9);
        println!("TAIL {} {chord:?} all, dB from the chord: was {:.0?} now {:.0?}", size.name, at.map(|(a, b)| db(&was, a, b) - base), at.map(|(a, b)| db(&now, a, b) - base));
        // Where it stays: the strongest semitones 1.3 s after.
        let bands: Vec<(f32, f32)> = (40..100).map(|m| (dsp::hz(m as f32 - 0.5), dsp::hz(m as f32 + 0.5))).collect();
        let of = |x: &[f32], a: f32, b: f32| dsp::measure::band_power(&x[(a * R) as usize..(b * R) as usize], R, 16_384, 4096, &bands);
        let (w0, w1, n1) = (of(&was, 1.0, 1.9), of(&was, 3.1, 3.5), of(&now, 3.1, 3.5)); let whole: f32 = w0.iter().sum();
        let mut top: Vec<usize> = (0..60).collect(); top.sort_by(|a, b| n1[*b].max(w1[*b]).total_cmp(&n1[*a].max(w1[*a])));
        println!("TAIL   at 3.3 s, dB from the chord: {}", top[..6].iter().map(|k| format!("{} was {:.0} now {:.0}", k + 40, 10.0 * (w1[*k] / whole).log10(), 10.0 * (n1[*k] / whole).log10())).collect::<Vec<_>>().join("; "));
    }
}
