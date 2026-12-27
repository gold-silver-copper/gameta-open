//! Bench only (never merged): which songs hire a violin or a viola, as what.
use compose::vau;
fn main() {
    let jobs: Vec<(usize, u64)> = (0..vau::GENRES.len()).flat_map(|g| (93_001..93_121).map(move |n| (g, n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        let (next, jobs) = (&next, &jobs);
        std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || while let Some(&(g, n)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let Ok(text) = vau::page(vau::GENRES[g], n) else { continue };
            for who in ["violin", "viola"] {
                let mut rest = text.as_str();
                while let Some(i) = rest.find(&format!("({who} (box ")) {
                    rest = &rest[i + 1..];
                    println!("WHO {} {n} {}", vau::GENRES[g].replace(' ', "-"), rest.chars().take_while(|c| *c != '\n').take(110).collect::<String>());
                }
            }
        }).unwrap();
    });
}
