//! Scratch: each scene of a song up to the end of its first hard one: how loud it is, and how loud it was reckoned to be.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
fn main() {
    let ids: Vec<String> = std::env::args().skip(1).collect(); let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| for _ in 0..4 { std::thread::Builder::new().stack_size(32 << 20).spawn_scoped(t, || while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let (g, n) = id.split_once(':').unwrap(); let genre = g.replace('-', " ");
        let one = || -> Result<Vec<String>, String> {
            let page = vau::page(&genre, n.parse().unwrap())?; let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
            let reck = vau::play::reckoned(&song).map_err(|e| e.0)?; let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
            let bpm = score.chart.bpm.get(); let fr = |b: f64| measure::frame(b, bpm, RATE as f32); let s = &score.chart.sections;
            assert_eq!(s.len(), reck.len(), "{id}");
            let hard = s.iter().position(|x| format!("{:?}", x.role) == "Hard"); let loudest = reck.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            let mut last = hard.unwrap_or(loudest); while last > 0 && fr(s[last].span.to().to_f64()) > 110 * RATE as usize { last -= 1; }
            let x = measure::first(&score, fr(s[last].span.to().to_f64())).map_err(|e| e.0)?;
            Ok((0..=last).map(|k| { let (a, b) = (fr(s[k].span.from().to_f64()), fr(s[k].span.to().to_f64()).min(x.len() / 2)); let y = &x[2 * a.min(b)..2 * b];
                format!("SCENE {id} {k} {} {:?} {:.2} {:.1} {:.1} {:.2} {:.2} {:.2}", s[k].name.split(' ').next().unwrap(), s[k].role, s[k].energy, a as f64 / f64::from(RATE), b as f64 / f64::from(RATE), dsp::measure::loudness(y, RATE as f32), reck[k], 20.0 * dsp::measure::true_peak(y).max(1e-9).log10()) }).chain([format!("WHOLE {id} hard {hard:?} of {} loudest reckoned {:.2} at {loudest}", s.len(), reck[loudest])]).collect())
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(one)) { Ok(Ok(l)) => for l in l { println!("{l}"); }, Ok(Err(e)) => println!("FAIL {id} {e}"), Err(_) => println!("FAIL {id} panic") }
    }).unwrap(); });
}
