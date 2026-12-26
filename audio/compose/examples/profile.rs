//! Scratch: which words take the time of a few songs.
use compose::vau::eval::prof;
fn main() {
    let of = |s: &str| s.replace('_', " ");
    for a in std::env::args().skip(1) {
        let (g, n) = a.split_once(':').unwrap();
        let (g, n) = (of(g), n.parse::<u64>().unwrap());
        let style = compose::vau::style(&g, n).unwrap_or_default();
        let _ = compose::vau::piece(&g, n);
        prof::take();
        let t = std::time::Instant::now();
        let page = compose::vau::page(&g, n).unwrap();
        let wrote = t.elapsed().as_secs_f64() * 1e3;
        prof::take();
        let t = std::time::Instant::now();
        let p = compose::vau::piece_of(compose::vau::GENRES.iter().find(|x| **x == g).unwrap(), n, page).unwrap();
        let all = t.elapsed().as_secs_f64() * 1e3;
        let m = prof::take();
        let sum: u128 = m.values().map(|v| v.1).sum();
        println!("PROF {g} {n} {style} page {wrote:.1} ms, played and scored {all:.1} ms, of it words {:.1} ms, {} calls, {} events", sum as f64 / 1e6, m.values().map(|v| v.0).sum::<u64>(), p.beats.len());
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1.1));
        for (w, (k, ns)) in v.iter().take(32) {
            println!("PROF   {:5.1} % {:8.2} ms {k:7} x {:8.1} us  {w}", *ns as f64 * 100.0 / sum as f64, *ns as f64 / 1e6, *ns as f64 / 1e3 / *k as f64);
        }
    }
}
