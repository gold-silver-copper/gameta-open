//! Bench only (never merged): where a sound is put to another in a song, whether anything of its
//! player sounds then, and how sharp the corner there is beside the sharpest anywhere else.
use compose::{pattern::{lower::RATE, measure}, vau};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
fn corner(x: &[f32]) -> f32 { x.windows(5).map(|w| (w[4] - 2.0 * w[2] + w[0]).abs()).fold(0.0, f32::max) }
fn main() {
    let songs: Vec<(&str, u64)> = ["trap", "dubstep"].iter().flat_map(|g| (0..100).map(move |n| (*g, n))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| { for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) { s.spawn(|| loop {
        let Some((g, n)) = songs.get(next.fetch_add(1, Ordering::Relaxed)).copied() else { break };
        let page = vau::page(g, n).unwrap();
        if !page.contains("(set deep") && !page.contains("(set voice") { continue }
        let song = vau::song("page", &page, vau::shelf).unwrap();
        for p in &song.players {
            // (When a word of its instrument is put, which, and to what.)
            let turns: Vec<(f64, String)> = p.sounds.iter().filter(|(w, _)| *w == "deep" || *w == "voice")
                .flat_map(|(w, pieces)| pieces.iter().map(|q| (q.at.to_f64(), (*w).to_owned())).collect::<Vec<_>>()).filter(|t| t.0 > 0.0).collect();
            if turns.is_empty() { continue }
            let mut alone = song.clone();
            alone.music.events.retain(|e| e.part.is_none() || e.part.as_deref() == Some(&*p.name));
            alone.press = (0.0, 0.0);
            let Ok((score, _)) = vau::play::score(&alone) else { println!("ONAIR {g} {n} {} no score", p.name); continue };
            let Ok(x) = measure::render(&score, 0.5) else { continue };
            let mono: Vec<f32> = x.chunks(2).map(|c| c[0]).collect();
            let mut h = DefaultHasher::new(); x.iter().for_each(|x| x.to_bits().hash(&mut h));
            let at: Vec<usize> = turns.iter().map(|t| measure::frame(t.0, score.chart.bpm.get(), RATE as f32)).collect();
            let near = |i: usize| at.iter().any(|a| i + 2_000 > *a && i < *a + 2_500);
            let (mut there, mut else_) = (0.0f32, 0.0f32);
            for (k, w) in mono.windows(5).enumerate() { let c = (w[4] - 2.0 * w[2] + w[0]).abs(); if near(k) { there = there.max(c) } else { else_ = else_.max(c) } }
            let _ = corner(&[]);
            println!("ONAIR {g} {n} {} {} {} times {} | {:016x} | there {there:.4} else {else_:.4}", vau::style(g, n).unwrap_or_default(), p.name, turns[0].1, turns.len(), h.finish());
        }
    }); } });
}
