//! Scratch: what writing a page costs, phase by phase.
use std::time::Instant;
fn mid(v: &mut Vec<f64>) -> (f64, f64) {
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[v.len() - 1])
}
fn main() {
    let phases = [
        "learn", "book", "write", "hired", "sounds", "metre", "layout",
    ];
    for g in compose::vau::GENRES {
        let _ = compose::vau::page(g, 0);
        let (mut page, mut style, mut piece) = (vec![], vec![], vec![]);
        let mut each = vec![vec![]; phases.len()];
        for n in 0..40 {
            compose::vau::PHASES.lock().unwrap().fill(0.0);
            let t = Instant::now();
            let _ = compose::vau::page(g, n);
            page.push(t.elapsed().as_secs_f64() * 1e3);
            for (e, x) in each
                .iter_mut()
                .zip(compose::vau::PHASES.lock().unwrap().iter())
            {
                e.push(*x);
            }
            if n < 10 {
                let t = Instant::now();
                let _ = compose::vau::style(g, n);
                style.push(t.elapsed().as_secs_f64() * 1e3);
                let t = Instant::now();
                let _ = compose::vau::piece(g, n);
                piece.push(t.elapsed().as_secs_f64() * 1e3);
            }
        }
        let (p, most) = mid(&mut page);
        let (s, _) = mid(&mut style);
        let (w, _) = mid(&mut piece);
        let parts: Vec<String> = phases
            .iter()
            .zip(&mut each)
            .map(|(n, v)| format!("{n} {:.2}", mid(v).0))
            .collect();
        println!(
            "COST {g:14} page {p:7.2} ms (most {most:7.2}) | {} | style {s:.2} | piece {w:.1}",
            parts.join(", ")
        );
    }
}
