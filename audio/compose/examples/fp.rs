//! Scratch: `fp FROM TO`: songs of every genre: a number for the page, one for all that is played.
use compose::vau::{self, GENRES};
use std::fmt::Write;
use std::hash::Hasher;
use std::sync::atomic::{AtomicUsize, Ordering};
struct Into64(std::collections::hash_map::DefaultHasher);
impl Write for Into64 {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let all: Vec<(&str, u64)> = GENRES.iter().flat_map(|g| (a[0]..a[1]).map(move |n| (*g, n))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some((g, n)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                let said = match vau::piece(g, *n) {
                    Ok(p) => {
                        let of = |f: &dyn Fn(&mut Into64)| { let mut h = Into64(Default::default()); f(&mut h); h.0.finish() };
                        let page = of(&|h| { let _ = h.write_str(&p.page); });
                        let score = of(&|h| { let _ = write!(h, "{:?}", p.score); });
                        format!("{page:016x} {score:016x}")
                    }
                    Err(e) => format!("REFUSED {}", e.replace('\n', " ")),
                };
                println!("FP {}-{n} {said}", g.replace(' ', "-"));
            });
        }
    });
}
