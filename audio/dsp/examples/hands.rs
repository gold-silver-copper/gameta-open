//! Bench only (never merged): is a hard bow brighter, over many hands, with arms reckoned
//! every second sample and every sixteenth.
use dsp::cello::{Ask, Cellist, Size, Turns, player::STEP};
const R: f32 = 88_200.0;
fn one(size: &Size, seed: u32, string: usize, tone: f32, force: f32) -> (f32, bool) {
    let pitch = size.midi(string) + 5.0; let hz = dsp::hz(pitch);
    let ask = Ask { tone, string: Some(string as u8), ..Ask::new(0.1, 1.2, pitch) };
    let turns = Turns { force: vec![(0.0, force)], ..Turns::default() };
    let (mut p, _) = Cellist::rehearsed_turned(size, R, seed, &[ask], 0, &turns);
    let n = (1.25 * R) as usize; let from = n - (0.5 * R) as usize;
    let (mut pull, mut goes, mut was, mut held) = (Vec::new(), 0u32, false, 1.0f32);
    for i in 0..n { p.run(); let (_, slip, f) = p.cello().felt(string); if i >= from { pull.push(f); if slip != 0.0 && !was && held > 0.05 { goes += 1; } } held = if slip != 0.0 { 0.0 } else { held + hz / R }; was = slip != 0.0; }
    let bands = [(8.5 * hz, 40.0 * hz), (0.5 * hz, 40.0 * hz)];
    let power = dsp::measure::band_power(&pull, R, 16_384, 4096, &bands);
    ((power[0] / power[1]).sqrt(), (goes as f32 / 0.5 / hz - 1.0).abs() < 0.12)
}
fn main() {
    const HANDS: u32 = 24;
    for (what, sets) in [("tone 0.5/1/1.35", [(0.5f32, 1.0f32), (1.0, 1.0), (1.35, 1.0)]), ("page 0.5/1/2", [(1.0, 0.5), (1.0, 1.0), (1.0, 2.0)])] {
        for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS] {
            for step in [2u64, 8, 16] {
                STEP.store(step, std::sync::atomic::Ordering::Relaxed);
                let notes: Vec<[(f32, bool); 3]> = std::thread::scope(|s| { let hs: Vec<_> = (1..=HANDS).map(|seed| s.spawn(move || (1..4usize).map(|st| sets.map(|(t, f)| one(&size, seed, st, t, f))).collect::<Vec<_>>())).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() });
                let good: Vec<[f32; 3]> = notes.iter().filter(|n| n.iter().all(|x| x.1)).map(|n| n.map(|x| x.0)).collect();
                let sum = |set: &[[f32; 3]]| set.iter().fold([0.0f32; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
                let s = sum(&good);
                // As the law asks it: two hands, six notes.
                let (mut held, mut tries) = (0, 0);
                for a in 0..HANDS as usize { for b in a + 1..HANDS as usize { let six: Vec<[f32; 3]> = [a, b].iter().flat_map(|h| notes[3 * h..3 * h + 3].iter()).filter(|n| n.iter().all(|x| x.1)).map(|n| n.map(|x| x.0)).collect(); let o = sum(&six); tries += 1; held += u32::from(six.len() >= 2 && o[2] > 1.05 * o[0] && o[2] > 0.9 * o[1]); } }
                let each: Vec<f32> = good.iter().map(|n| (n[2] / n[0]).ln()).collect(); let m = each.iter().sum::<f32>() / each.len() as f32; let sd = (each.iter().map(|x| (x - m).powi(2)).sum::<f32>() / each.len() as f32).sqrt();
                println!("HANDS {what} {} step {step}: {} of {} notes hold; light {:.3} plain {:.3} hard {:.3}; hard to light {:.3}, each note {:.3} +- {:.3}; hard to plain {:.3}; the law would hold for {:.0} % of pairs of hands", size.name, good.len(), notes.len(), s[0] / good.len() as f32, s[1] / good.len() as f32, s[2] / good.len() as f32, s[2] / s[0], m.exp(), sd / (each.len() as f32).sqrt(), s[2] / s[1], 100.0 * held as f32 / tries as f32);
            }
        }
    }
}
