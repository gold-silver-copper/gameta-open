//! Scratch: a minute of trap songs as WAV at -18 LUFS. `minute NAME [STYLE NUMBER FROM]...`
use compose::pattern::lower::RATE;
use compose::pattern::measure;
use compose::vau;
use std::io::Write as _;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut found = 0;
    for w in a[1..].chunks(3) {
        if found >= 2 { break; }
        let (style, n, from): (&str, u64, f64) = (&w[0], w[1].parse().unwrap(), w[2].parse().unwrap());
        let p = vau::styled("trap", style, n).unwrap();
        let played = vau::song("page", &p.page, vau::shelf).unwrap();
        let bar = 240.0 / f64::from(played.bpm);
        let glide = played.music.events.iter().find_map(|e| match e.what { vau::music::What::Note { joined: true, .. } if e.part.as_deref() == Some("low808") => Some(e.at.to_f64() * bar), _ => None });
        let Some(glide) = glide else { println!("NOGLIDE {style} {n}"); continue };
        let from = if from < 0.0 { glide - 5.0 } else { from };
        println!("GLIDE {style} {n} sets out at {glide:.2} s, cut from {from:.2} s");
        found += 1;
        for alone in [false, true] {
        let page = if alone { only_the_808(&p.page) } else { p.page.clone() };
        let (score, _) = vau::score("page", &page, vau::shelf).unwrap();
        let audio = measure::render(&score, 2.0).unwrap();
        let rate = RATE as usize;
        let a = 2 * ((from * rate as f64) as usize).min(audio.len() / 2);
        let b = (a + 2 * 15 * rate).min(audio.len());
        let mut cut: Vec<f32> = audio[a..b].to_vec();
        let frames = cut.len() / 2;
        for (k, x) in cut.iter_mut().enumerate() {
            let k = k / 2;
            let into = (k as f32 / (0.4 * rate as f32)).min(1.0);
            let out = ((frames - k) as f32 / (1.5 * rate as f32)).min(1.0);
            *x *= into * out;
        }
        let was = dsp::measure::loudness(&cut, rate as f32);
        let gain = 10f32.powf((-18.0 - was) / 20.0);
        for x in &mut cut { *x *= gain; }
        let now = dsp::measure::loudness(&cut, rate as f32);
        println!("MINUTE {} {style} {n} {} from {from}: {:.1} s, {was:.2} to {now:.2} LUFS, true peak {:.2} dBTP", a_name(&w[0]), p.name, frames as f64 / rate as f64, dsp::measure::true_peak(&cut).max(1e-9).log10() * 20.0);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}-{style}-{n}.wav", if alone { "808" } else { "all" })).unwrap());
        let bytes = (cut.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + bytes).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&(RATE as u32).to_le_bytes()).unwrap(); f.write_all(&(RATE as u32 * 4).to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap(); f.write_all(&bytes.to_le_bytes()).unwrap();
        for x in &cut { f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
        }
    }
}
fn a_name(s: &str) -> &str { s }

/// The page with nobody but the 808 heard: every other player 60 dB down.
fn only_the_808(page: &str) -> String {
    let i = page.find("(players").unwrap();
    let mut deep = 0;
    let end = i + page[i..].find(|c| { deep += i32::from(c == '(') - i32::from(c == ')'); deep == 0 }).unwrap();
    let (mut out, mut mine) = (String::new(), false);
    for piece in page[i..=end].split_inclusive(' ') {
        if piece.contains("(low808") { mine = true; }
        for who in ["(growl", "(kick", "(clap", "(hats", "(lead", "(other", "(held", "(keys", "(toll"] { if piece.contains(who) { mine = false; } }
        out += piece;
        if !mine && piece.ends_with("(level ") { out += "-60 "; }
    }
    let out = out.lines().collect::<Vec<_>>().join("\n");
    // (`(level -60 3)` is `(level -60)`.)
    let mut fixed = String::new();
    let mut rest = out.as_str();
    while let Some((a, b)) = rest.split_once("(level -60 ") {
        fixed += a; fixed += "(level -60)"; rest = &b[b.find(')').unwrap() + 1..];
    }
    format!("{}{}{}{}", &page[..i], fixed, rest, &page[end + 1..])
}
