//! Scratch: a fingerprint of each page and of what is played, 100 songs of every genre.
use compose::vau;
fn main() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all: Vec<(&str, u64)> = vau::GENRES
        .iter()
        .flat_map(|g| (1..=100).map(move |n| (*g, n)))
        .collect();
    std::thread::scope(|s| {
        for _ in 0..4 {
            // (A page is evaluated deep: more room than a thread has.)
            let deep = std::thread::Builder::new().stack_size(512 << 20);
            deep.spawn_scoped(s, || {
                while let Some((g, n)) =
                    all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let style = vau::style(g, *n).unwrap_or_default().replace(' ', "-");
                    let page = vau::page(g, *n).unwrap_or_else(|e| format!("REFUSED {e}"));
                    let played = match vau::song("page", &page, vau::shelf) {
                        Ok(s) => {
                            // (Of a tape only where it is read: it holds all that is on it.)
                            let what = |e: &vau::music::Event| match &e.what {
                                vau::music::What::Read(r) => format!("read {}", r.cue),
                                w => format!("{w:?}"),
                            };
                            let mut sum = 0u64;
                            for e in &s.music.events {
                                let one =
                                    format!("{:?} {:?} {:?} {}", e.at, e.len, e.part, what(e));
                                sum = seed::mix(sum, seed::from_text(&one));
                            }
                            for p in &s.players {
                                let one = format!("{} {:?} {}", p.name, p.channel, p.row.word);
                                sum = seed::mix(sum, seed::from_text(&one));
                            }
                            format!("{sum:016x}")
                        }
                        Err(e) => format!("REFUSED {e}"),
                    };
                    println!(
                        "FP {} {n} {style} {:016x} {:016x}{}",
                        g.replace(' ', "_"),
                        seed::from_text(&page),
                        seed::from_text(&played),
                        if page.starts_with("REFUSED") || played.starts_with("REFUSED") {
                            " REFUSED"
                        } else {
                            ""
                        }
                    );
                }
            })
            .unwrap();
        }
    });
}
