//! Bench only (never merged): a song's bowed parts by themselves, dry, given
//! to the last word what their nodes are given in the song.
use dsp::cello::{Cellist, player::EXACT};

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_default();
    for n in [3u64, 36] {
        let name = format!("s{n}");
        std::thread::Builder::new()
            .name(name)
            .stack_size(64 << 20)
            .spawn(move || {
                let text = compose::vau::page("black metal", n).unwrap();
                let (score, _) = compose::vau::score("song", &text, compose::vau::shelf).unwrap();
                EXACT.lock().unwrap().clear();
                compose::pattern::measure::render(&score, 2.0).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
        let mut seen: Vec<String> = Vec::new();
        let given: Vec<_> = EXACT.lock().unwrap().drain(..).collect();
        for (size, rate, seed, asks, turns) in given {
            let what = format!("{} {rate} {seed} {asks:?} {turns:?}", size.name);
            if asks.len() < 8 || seen.contains(&what) {
                continue;
            }
            seen.push(what);
            let k = seen.len();
            println!("PART {tag} {n} {k} {} rate {rate} seed {seed} {} asks; turns {turns:?}", size.name, asks.len());
            let (mut p, _) = Cellist::rehearsed_turned(size, rate, seed, &asks, 0, &turns);
            let lies: Vec<usize> = p.lies().iter().map(|l| usize::from(l.string)).collect();
            for (a, s) in asks.iter().zip(&lies) {
                println!("ASK {tag} {n} {k} at {:.3} len {:.3} pitch {:.2} slur {} loud {:.1} string {s} vibrato {:.2} slide {:.2} tone {:.2}", a.at, a.len, a.pitch, a.slur, a.loud, a.vibrato, a.slide, a.tone);
            }
            let frames = ((p.ends() + 0.5) * f64::from(rate)) as usize;
            let every = (0.05 * rate) as usize;
            let over = (rate / 44_100.0).round().max(1.0) as usize;
            let (mut out, mut sum, mut goes, mut slides) = (Vec::new(), 0.0f32, 0u32, false);
            for f in 0..frames {
                let x = p.run();
                sum += x[0] + x[1];
                if f % over == over - 1 {
                    let x = 0.05 * sum / over as f32;
                    out.extend([x, x]);
                    sum = 0.0;
                }
                let t = f as f64 / f64::from(rate);
                let i = asks.iter().rposition(|a| a.at <= t).unwrap_or(0);
                let now = p.cello().felt(lies[i]).1 != 0.0;
                goes += u32::from(now && !slides);
                slides = now;
                if f % every == every - 1 {
                    let b = p.bow();
                    println!("BOW {tag} {n} {k} {t:.2} {:.4} {:.3} {:.4} goes {:.2}", b.speed, b.force, b.place, goes as f32 / 0.05 / dsp::hz(asks[i].pitch));
                    goes = 0;
                }
            }
            synth::play::wav::write(std::path::Path::new(&format!("{tag}-{n}-{k}.wav")), &out).unwrap();
        }
    }
}
