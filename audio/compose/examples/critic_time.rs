//! Where the time goes writing a style's songs.
use compose::vau;
fn main() {
    let want = std::env::args().nth(1).unwrap_or_else(|| "war".into());
    let (mut whole, mut n) = (0.0, 0);
    for k in 9000..9100 {
        if vau::style("breakcore", k).as_deref() != Some(want.as_str()) {
            continue;
        }
        let page = vau::piece("breakcore", k).unwrap().page;
        if n == 0 {
            println!("{page}");
        }
        vau::spent();
        let t = std::time::Instant::now();
        let s = vau::song("page", &page, vau::shelf).unwrap();
        let took = t.elapsed().as_secs_f64();
        whole += took;
        n += 1;
        let mut all = vau::spent();
        let eval = all.iter().find(|x| x.0 == "song").map_or(0.0, |x| x.1.2);
        println!("SONG {k} {took:.3} s, in (song) {eval:.3}, events {}", s.music.events.len());
        for by in [0, 1] {
            all.sort_by(|a, b| if by == 0 { b.1.1.total_cmp(&a.1.1) } else { b.1.2.total_cmp(&a.1.2) });
            let top: Vec<String> = all.iter().take(16).map(|(w, x)| format!("{w} x{} {:.0}/{:.0}ms", x.0, 1e3 * x.1, 1e3 * x.2)).collect();
            println!("  {} {}", ["own", "with all in it"][by], top.join(", "));
        }
    }
    println!("{want}: {:.3} s a song over {n}", whole / f64::from(n));
}
