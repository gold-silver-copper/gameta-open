//! Scratch: which songs still use the page's older ways.
use crate::band::Tune;
use crate::page::Page;

#[test]
fn probe_older_ways() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all: Vec<(&str, u64)> = compose::vau::GENRES.iter().flat_map(|g| (58_000..58_060u64).map(move |n| (*g, n))).collect();
    let out = std::sync::Mutex::new(std::collections::BTreeMap::<(&str, String), [usize; 9]>::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(&(genre, n)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let piece = compose::vau::piece(genre, n).unwrap();
                    let page = Page::of(Tune { genre, number: n }, &piece);
                    let style = compose::vau::style(genre, n).unwrap_or_default();
                    let mut o = out.lock().unwrap();
                    let e = o.entry((genre, style)).or_default();
                    for (e, x) in e.iter_mut().zip([
                        1,
                        usize::from(page.phrases.is_empty()),
                        usize::from(page.phrases.iter().all(|p| p.versions.len() < 2)),
                        usize::from(!page.shifts.is_empty()),
                        page.shifts.len(),
                        page.captions.len(),
                        page.step_shifts.len(),
                        usize::from(page.has_cuts),
                        page.lines.len(),
                    ]) {
                        *e += x;
                    }
                }
            });
        }
    });
    println!("PROBE genre style: songs, without phrases, rewriting nothing, with shifts, shifts, captions, step shifts, with cuts, lines");
    for ((g, s), e) in out.into_inner().unwrap() {
        println!("PROBE {g} {s}: {e:?}");
    }
    panic!("looked");
}
