//! Scratch: `witch_minute TAG (STYLE N FROM_BAR SECONDS)..`: that much of a song, at -18 LUFS.
use compose::pattern::measure;
use compose::vau;
/// The list that opens at `at`, whole.
fn whole(page: &str, at: usize) -> usize {
    let mut deep = 0;
    for (k, c) in page[at..].char_indices() {
        deep += i32::from(c == '(') - i32::from(c == ')');
        if deep == 0 {
            return at + k + 1;
        }
    }
    page.len()
}
/// The same page, and its 808 only strikes.
fn struck(page: &str) -> String {
    let mut page = page.to_owned();
    for head in [
        "(rewrite slides ",
        "(slid-down ",
        "(slid-up ",
        "(slid-into ",
    ] {
        while let Some(at) = page.find(head) {
            let to = whole(&page, at);
            page.replace_range(at..to, "");
        }
    }
    if let Some(at) = page.find("(slides ") {
        let to = whole(&page, at);
        page.replace_range(at..to, "(slides - - - - - - - -)");
    }
    page.replace(" joined)", ")").replace("(^8 ", "(^1 ")
}
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a[1..].chunks_exact(4) {
        let n: u64 = x[1].parse().unwrap();
        let (from, secs): (f64, f64) = (x[2].parse().unwrap(), x[3].parse().unwrap());
        let page = vau::page_as("witch house", &x[0], n)?;
        for tag in ["before", "after"] {
            if tag == "before" && a[0] == "long" {
                continue;
            }
            let text = if tag == "after" {
                page.clone()
            } else {
                struck(&page)
            };
            let song = vau::song("page", &text, vau::shelf).map_err(|e| e.to_string())?;
            let joined = song
                .music
                .events
                .iter()
                .filter(|e| matches!(e.what, vau::music::What::Note { joined: true, .. }))
                .count();
            assert_eq!(joined == 0, tag == "before");
            println!("SCORE {tag} {} {n} from {from} for {secs}", x[0]);
            for e in &song.music.events {
                if let vau::music::What::Turn { word, to, .. } = &e.what
                    && &**word == "slide"
                {
                    println!("SLOW {} {:?}", e.at.to_f64(), to);
                }
            }
            let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
            let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
            if tag == "after" {
                for b in &vau::styled("witch house", &x[0], n)?.beats {
                    println!("BEAT {} {} {:?}", b.at, b.who, b.what);
                }
                println!("BPM {}", score.chart.bpm.get());
            }
            let rate = compose::pattern::lower::RATE as f32;
            let i = measure::frame(from - 1.0, score.chart.bpm.get(), rate);
            let j = (i + (secs * f64::from(rate)) as usize).min(audio.len() / 2);
            let mut cut = audio[2 * i..2 * j].to_vec();
            let frames = cut.len() / 2;
            let (fade_in, fade_out) = ((0.03 * rate) as usize, (2.5 * rate) as usize);
            for (k, f) in cut.chunks_exact_mut(2).enumerate() {
                let g = (k as f32 / fade_in as f32).min(1.0)
                    * ((frames - k) as f32 / fade_out as f32).min(1.0);
                f[0] *= g;
                f[1] *= g;
            }
            let gain = 10f32.powf((-18.0 - dsp::measure::loudness(&cut, rate)) / 20.0);
            for s in &mut cut {
                *s *= gain;
            }
            println!(
                "CUT {tag}, {joined} slides written, {} {n} from bar {from}: {:.1} s, {:.2} LUFS, peak {:.2} dBTP, gain {:.2} dB",
                x[0],
                frames as f32 / rate,
                dsp::measure::loudness(&cut, rate),
                20.0 * dsp::measure::true_peak(&cut).log10(),
                20.0 * gain.log10()
            );
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
                "{}-{n}-{from}-{}.wav",
                x[0], tag
            )))
            .map_err(|e| e.to_string())?;
            w.push(&cut)
                .and_then(|()| w.finish())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
