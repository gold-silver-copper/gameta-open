//! Bench only (never merged): what a seek waits for while a bowed part is
//! planned: the longest parts of baroque.
use compose::vau;
use dsp::cello::{Cellist, player::{EXACT, Given}};

const RATE: f32 = 88_200.0;

fn main() {
    let songs: Vec<(usize, u64)> = (0..vau::GENRES.len()).filter(|g| vau::GENRES[*g] == "baroque").flat_map(|g| (1..13).map(move |n| (g, n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts = std::sync::Mutex::new(Vec::<(String, Given)>::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (next, songs, parts) = (&next, &songs, &parts);
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(scope, move || {
                while let Some(&(g, n)) = songs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    EXACT.with_borrow_mut(Vec::clear);
                    let Ok(text) = vau::page(vau::GENRES[g], n) else { continue };
                    let Ok((score, _)) = vau::score("song", &text, vau::shelf) else { continue };
                    if compose::pattern::lower::lower(&score).is_err() { continue; }
                    let mut seen: Vec<String> = Vec::new();
                    for given in EXACT.with_borrow_mut(std::mem::take) {
                        let what = format!("{given:?}");
                        if given.2.iter().filter(|a| a.len >= 0.6).count() >= 3 && !seen.contains(&what) {
                            seen.push(what);
                            parts.lock().unwrap().push((format!("{}-{n}", vau::GENRES[g].replace(' ', "-")), given));
                        }
                    }
                }
            }).unwrap();
        }
    });
    let mut parts = parts.into_inner().unwrap();
    parts.sort_by(|a, b| (&a.0, a.1.0.name, a.1.1).cmp(&(&b.0, b.1.0.name, b.1.1)));
    // (One after another, on one thread: what is timed is what a seek waits for.)
    parts.sort_by_key(|p| std::cmp::Reverse(p.1.2.len()));
    for (song, (size, seed, asks, turns)) in parts.iter().take(12) {
        let time = |asks: &[dsp::cello::Ask], turns: &dsp::cello::Turns| {
            let mut all: Vec<f64> = (0..9).map(|_| {
                let from = std::time::Instant::now();
                let made = std::hint::black_box(Cellist::rehearsed_turned(size, RATE, *seed, asks, 0, turns));
                let took = from.elapsed().as_secs_f64() * 1e3;
                drop(made);
                took
            }).collect();
            all.sort_by(f64::total_cmp);
            all[4]
        };
        let plain = dsp::cello::Turns { body: [0.0; 3], age: Vec::new(), ..turns.clone() };
        let other = dsp::cello::Turns { body: [0.3, -0.4, 0.2], age: vec![(0.0, 0.7)], ..turns.clone() };
        let (made, planned, weighed) = (time(&[], &plain), time(asks, &plain), time(asks, &other));
        let pitches: std::collections::BTreeSet<u32> = asks.iter().map(|a| a.pitch.to_bits()).collect();
        println!("SEEK {song} {} {} notes, {} pitches, {:.0} s: made {made:.2} ms, planning {:.2} ms, weighing {:.2} ms",
            size.name, asks.len(), pitches.len(), asks.last().map_or(0.0, |a| a.at + a.len), planned - made, weighed - planned);
    }
}
