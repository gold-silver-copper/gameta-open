//! Render N songs of every style in the given genres (from seeds 60000..60999)
//! along with section/cut/beat metadata and the generated `.vau` pages.
//!
//! Usage:
//!   breaker_render <count_per_style> <genre> [<genre> ...]
//!   breaker_render --songs <genre> <seed> [<genre> <seed> ...]

use compose::pattern::measure;
use compose::pattern::score::Part;
use compose::pattern::tower::genre::Sound;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::Instrument;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::thread;
use synth::instruments::Kind;
use synth::instruments::node::Drum;

fn expected_styles(genre: &str) -> &'static [&'static str] {
    match genre {
        "baroque" => &["fugue", "concerto"],
        "dungeon synth" => &["procession", "crypt"],
        "black metal" => &["depressive", "atmospheric", "raw"],
        "thall" => &["void", "doom", "deathcore", "melodeath"],
        "trap" => &["atlanta", "ukdrill", "phonk", "pluggnb", "rage"],
        "dubstep" => &["brostep", "riddim", "tearout", "deep", "colorbass"],
        "breakcore" => &[
            "metal",
            "gaze",
            "war",
            "witch",
            "dark",
            "melodic",
            "mashcore",
            "lolicore",
            "neurofunk",
            "raggacore",
        ],
        _ => &[],
    }
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.3}")
    } else {
        "null".into()
    }
}

fn bar_to_sec(bar: f64, bpm: f64) -> f64 {
    bar * 4.0 * 60.0 / bpm
}

fn render_one(genre: &str, style: &str, number: u64) -> Result<(), String> {
    let piece = vau::piece(genre, number)?;
    let score = &piece.score;
    let audio = measure::render(score, 5.0).map_err(|e| e.0)?;
    let rate = compose::pattern::lower::RATE as f32;
    let bpm = score.chart.bpm.get();
    let end_bar = score.chart.end.to_f64();
    let end_sec = bar_to_sec(end_bar, bpm);
    let total_sec = audio.len() as f64 / 2.0 / f64::from(rate);
    let lufs = dsp::measure::loudness(&audio, rate);
    let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();

    let stem = format!("{}-{style}-{number}", genre.replace(' ', "-"));
    let wav_path = format!("{stem}.wav");
    let vau_path = format!("{stem}.vau");
    let json_path = format!("{stem}.json");

    let mut w =
        synth::play::wav::Writer::create_new(Path::new(&wav_path)).map_err(|e| e.to_string())?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())?;
    fs::write(&vau_path, &piece.page).map_err(|e| e.to_string())?;

    // Collect tape cut timestamps in seconds.
    let mut cuts_ms: Vec<i64> = Vec::new();
    for (_, part) in score.parts() {
        if let Part::Tape { tape, .. } = part {
            for phrase in &tape.phrases {
                let base = phrase.at.to_f64();
                let step = phrase.step.to_f64();
                for play in &phrase.plays {
                    let t0 = bar_to_sec(base + f64::from(play.step) * step, bpm);
                    let t1 = bar_to_sec(base + f64::from(play.step + play.steps) * step, bpm);
                    cuts_ms.push((t0 * 1000.0).round() as i64);
                    cuts_ms.push((t1 * 1000.0).round() as i64);
                }
            }
        }
    }
    for cue in score.moves() {
        let t0 = bar_to_sec(cue.span.from().to_f64(), bpm);
        let t1 = bar_to_sec(cue.span.to().to_f64(), bpm);
        cuts_ms.push((t0 * 1000.0).round() as i64);
        cuts_ms.push((t1 * 1000.0).round() as i64);
    }
    cuts_ms.sort_unstable();
    cuts_ms.dedup();

    // Collect per-player beat and pitch summaries.
    struct PlayerSummary {
        kicks: usize,
        snares: usize,
        drums: usize,
        pitches: Vec<f32>,
        sec_hits: Vec<usize>,
    }
    let n_sec = score.chart.sections.len();
    let mut players: BTreeMap<String, PlayerSummary> = BTreeMap::new();
    for b in &piece.beats {
        let entry = players
            .entry(b.who.clone())
            .or_insert_with(|| PlayerSummary {
                kicks: 0,
                snares: 0,
                drums: 0,
                pitches: Vec::new(),
                sec_hits: vec![0; n_sec],
            });
        match b.what {
            vau::Sound::Kick => entry.kicks += 1,
            vau::Sound::Snare => entry.snares += 1,
            vau::Sound::Drum => entry.drums += 1,
            vau::Sound::Note(p) => entry.pitches.push(p),
        }
        for (i, s) in score.chart.sections.iter().enumerate() {
            let a = s.span.from().to_f64();
            let c = s.span.to().to_f64();
            if b.at >= a && b.at < c {
                entry.sec_hits[i] += 1;
            }
        }
    }

    // Write JSON metadata.
    let mut f = fs::File::create(&json_path).map_err(|e| e.to_string())?;
    writeln!(f, "{{").map_err(|e| e.to_string())?;
    writeln!(f, "  \"stem\": {},", json_esc(&stem)).map_err(|e| e.to_string())?;
    writeln!(f, "  \"genre\": {},", json_esc(genre)).map_err(|e| e.to_string())?;
    writeln!(f, "  \"style\": {},", json_esc(style)).map_err(|e| e.to_string())?;
    writeln!(f, "  \"seed\": {number},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"name\": {},", json_esc(&piece.name)).map_err(|e| e.to_string())?;
    writeln!(f, "  \"bpm\": {bpm:.3},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"end_bar\": {end_bar:.4},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"end_sec\": {end_sec:.4},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"total_sec\": {total_sec:.4},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"sample_rate\": {rate:.1},").map_err(|e| e.to_string())?;
    writeln!(f, "  \"lufs\": {},", json_num(f64::from(lufs))).map_err(|e| e.to_string())?;
    writeln!(f, "  \"true_peak_dbtp\": {},", json_num(f64::from(peak)))
        .map_err(|e| e.to_string())?;

    writeln!(f, "  \"sections\": [").map_err(|e| e.to_string())?;
    for (i, s) in score.chart.sections.iter().enumerate() {
        let a = s.span.from().to_f64();
        let b = s.span.to().to_f64();
        let sa = bar_to_sec(a, bpm);
        let sb = bar_to_sec(b, bpm);
        let loud = measure::loudness(&audio, rate, bpm, (a, b));
        let role = format!("{:?}", s.role);
        let comma = if i + 1 < n_sec { "," } else { "" };
        writeln!(
            f,
            "    {{\"name\": {}, \"role\": {}, \"from_bar\": {a:.4}, \"to_bar\": {b:.4}, \"from_sec\": {sa:.4}, \"to_sec\": {sb:.4}, \"lufs\": {}}}{comma}",
            json_esc(s.name),
            json_esc(&role),
            json_num(f64::from(loud))
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(f, "  ],").map_err(|e| e.to_string())?;

    write!(f, "  \"tape_cuts_sec\": [").map_err(|e| e.to_string())?;
    for (i, ms) in cuts_ms.iter().enumerate() {
        if i > 0 {
            write!(f, ", ").map_err(|e| e.to_string())?;
        }
        write!(f, "{:.3}", *ms as f64 / 1000.0).map_err(|e| e.to_string())?;
    }
    writeln!(f, "],").map_err(|e| e.to_string())?;

    writeln!(f, "  \"players\": [").map_err(|e| e.to_string())?;
    let n_players = players.len();
    for (idx, (who, mut ps)) in players.into_iter().enumerate() {
        ps.pitches.sort_by(f32::total_cmp);
        let (min_p, med_p, max_p) = if ps.pitches.is_empty() {
            (0.0, 0.0, 0.0)
        } else {
            let mid = ps.pitches[ps.pitches.len() / 2];
            let last = ps.pitches.last().copied().unwrap_or(0.0);
            (ps.pitches[0], mid, last)
        };
        let comma = if idx + 1 < n_players { "," } else { "" };
        let sec_str: Vec<String> = ps.sec_hits.iter().map(ToString::to_string).collect();
        writeln!(
            f,
            "    {{\"who\": {}, \"kicks\": {}, \"snares\": {}, \"drums\": {}, \"notes\": {}, \"min_midi\": {min_p:.1}, \"med_midi\": {med_p:.1}, \"max_midi\": {max_p:.1}, \"sec_hits\": [{}]}}{comma}",
            json_esc(&who),
            ps.kicks,
            ps.snares,
            ps.drums,
            ps.pitches.len(),
            sec_str.join(", ")
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(f, "  ]").map_err(|e| e.to_string())?;
    writeln!(f, "}}").map_err(|e| e.to_string())?;

    println!(
        "{stem}  {total_sec:.1}s  {lufs:.1} LUFS  {peak:.1} dBTP  ({n_sec} sections, {} cuts)",
        cuts_ms.len()
    );
    Ok(())
}

fn inst_tag(inst: Instrument) -> (&'static str, bool) {
    match inst {
        Instrument::Kit(_) => ("kit", false),
        Instrument::Gabber(_) => ("gabber", true),
        Instrument::Brass(_) => ("brass", false),
        Instrument::Noise => ("noise", false),
        Instrument::Deck => ("deck", false),
        Instrument::Sound(s) => match s {
            Sound::Guitar(g) => {
                if g.kind == Kind::Bass {
                    ("bassgtr", false)
                } else if g.patch.voicing.is_some() {
                    ("guitar_dist", true)
                } else {
                    ("guitar_clean", false)
                }
            }
            Sound::Kit(_) => ("kit", false),
            Sound::Reel(_, _) => ("reel", false),
            Sound::Tone(_) => ("tone", false),
            Sound::Wub(_) => ("wub", false),
            Sound::Formant(_, _) => ("formant", false),
            Sound::Cloud(_) => ("cloud", false),
            Sound::Lute(_) => ("lute", false),
            Sound::Bars(_) => ("bars", false),
            Sound::Choir(_) => ("choir", false),
            Sound::Grand => ("grand", false),
            Sound::Pipes => ("pipes", false),
            Sound::PipePad => ("pipe_pad", false),
            Sound::Wheels => ("wheels", false),
            Sound::Acid => ("acid", false),
            Sound::SawPad => ("saw_pad", false),
            Sound::SawLead => ("saw_lead", false),
            Sound::Koto => ("koto", false),
            Sound::Wood(_) => ("wood", false),
            Sound::Nylon => ("nylon", false),
            Sound::Hand(_) => ("hand", false),
            Sound::Sitar => ("sitar", false),
            Sound::Pluck => ("pluck", false),
            Sound::Violin => ("violin", false),
            Sound::Viola => ("viola", false),
            Sound::Cello => ("cello", false),
            Sound::Upright => ("upright", false),
        },
    }
}

fn drum_code(d: Drum) -> i32 {
    match d {
        Drum::Kick => 0,
        Drum::Snare | Drum::Clap => 1,
        Drum::Ghost => 2,
        Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => 3,
        Drum::Hat | Drum::OpenHat => 4,
        Drum::Ride | Drum::Crash | Drum::China => 5,
        Drum::Cowbell | Drum::Agogo => 6,
    }
}

fn dump_song(out: &mut impl Write, genre: &str, style: &str, number: u64) -> Result<(), String> {
    let page = vau::page(genre, number)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|f| f.to_string())?;
    let stem = format!("{}-{style}-{number}", genre.replace(' ', "-"));

    // Extract sections identically to play::plan.
    let mut secs: Vec<(f64, f64, String, f32)> = Vec::new();
    let mut hushes: Vec<(f64, f64)> = Vec::new();
    for e in &song.music.events {
        let a = e.at.to_f64();
        let b = a + e.len.to_f64();
        match &e.what {
            What::Section { role, heat } => secs.push((a, b, role.to_string(), *heat)),
            What::Hush => hushes.push((a, b)),
            _ => {}
        }
    }
    secs.sort_by(|x, y| x.0.total_cmp(&y.0));

    let pmap: BTreeMap<&str, usize> = song
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| (&*p.name, i))
        .collect();

    writeln!(out, "  {{").map_err(|e| e.to_string())?;
    writeln!(out, "    \"stem\": {},", json_esc(&stem)).map_err(|e| e.to_string())?;
    writeln!(out, "    \"genre\": {},", json_esc(genre)).map_err(|e| e.to_string())?;
    writeln!(out, "    \"style\": {},", json_esc(style)).map_err(|e| e.to_string())?;
    writeln!(out, "    \"seed\": {number},").map_err(|e| e.to_string())?;
    writeln!(out, "    \"bpm\": {},", song.bpm).map_err(|e| e.to_string())?;
    writeln!(
        out,
        "    \"press\": [{:.3}, {:.3}],",
        song.press.0, song.press.1
    )
    .map_err(|e| e.to_string())?;
    writeln!(out, "    \"weight\": {:.3},", song.weight).map_err(|e| e.to_string())?;
    writeln!(out, "    \"stage\": {},", song.stage).map_err(|e| e.to_string())?;
    writeln!(
        out,
        "    \"hall\": [{:.3}, {:.3}],",
        song.hall.0, song.hall.1
    )
    .map_err(|e| e.to_string())?;

    writeln!(out, "    \"players\": [").map_err(|e| e.to_string())?;
    for (i, p) in song.players.iter().enumerate() {
        let (tag, dist) = inst_tag(p.instrument);
        let chair = format!("{:?}", p.chair);
        let cut = p
            .cut
            .map_or_else(|| "null".to_string(), |c| format!("{c:.1}"));
        let comma = if i + 1 < song.players.len() { "," } else { "" };
        writeln!(
            out,
            "      {{\"name\": {}, \"chair\": {}, \"tag\": {}, \"dist\": {}, \"level\": {:.3}, \"cut\": {cut}, \"tape\": {}}}{comma}",
            json_esc(&p.name),
            json_esc(&chair),
            json_esc(tag),
            dist,
            p.channel.level,
            p.tape.is_some()
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(out, "    ],").map_err(|e| e.to_string())?;

    writeln!(out, "    \"sections\": [").map_err(|e| e.to_string())?;
    for (i, (a, b, role, heat)) in secs.iter().enumerate() {
        let comma = if i + 1 < secs.len() { "," } else { "" };
        writeln!(
            out,
            "      {{\"from_bar\": {a:.4}, \"to_bar\": {b:.4}, \"role\": {}, \"energy\": {heat:.4}}}{comma}",
            json_esc(role)
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(out, "    ],").map_err(|e| e.to_string())?;

    // Events: [sec_idx, player_idx, kind(0=Note,1=Hit,2=Read,3=Sweep), pitch_or_drum, vel, len_bars, air_dark, in_hush]
    write!(out, "    \"events\": [").map_err(|e| e.to_string())?;
    let mut first = true;
    for e in &song.music.events {
        let Some(pidx) = e.part.as_deref().and_then(|n| pmap.get(n)).copied() else {
            continue;
        };
        let t = e.at.to_f64();
        let Some(sidx) = secs.iter().position(|(a, b, _, _)| t >= *a && t < *b) else {
            continue;
        };
        let (kind, pd, vel, dark) = match e.what {
            What::Note {
                pitch, vel, air, ..
            } => (0, pitch, vel, air.dark),
            What::Hit { drum, vel, air, .. } => (1, drum_code(drum) as f32, vel, air.dark),
            What::Read(_) => (2, 0.0, 0.75, 0.0),
            What::Sweep { up, vel } => (3, if up { 1.0 } else { 0.0 }, vel, 0.0),
            _ => continue,
        };
        let len = e.len.to_f64();
        let in_hush = usize::from(hushes.iter().any(|(a, b)| t >= *a && t < *b));
        if !first {
            write!(out, ",").map_err(|e| e.to_string())?;
        }
        first = false;
        write!(
            out,
            "[{sidx},{pidx},{kind},{pd:.1},{vel:.3},{len:.4},{dark:.2},{in_hush}]"
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(out, "]").map_err(|e| e.to_string())?;
    write!(out, "  }}").map_err(|e| e.to_string())?;
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err(
            "usage: breaker_render [--dump] <count> <genre>... | --songs <genre> <seed>...".into(),
        );
    }
    let dump_mode = args[0] == "--dump";
    let args = if dump_mode { &args[1..] } else { args };
    if args.is_empty() {
        return Err("missing arguments".into());
    }
    if args[0] == "--songs" {
        let mut genre = String::new();
        let mut refused = 0usize;
        for tok in &args[1..] {
            if let Ok(seed) = tok.parse::<u64>() {
                let style = vau::style(&genre, seed).unwrap_or_else(|| "unknown".into());
                if let Err(e) = render_one(&genre, &style, seed) {
                    eprintln!("REFUSED {genre} {seed}: {e}");
                    refused += 1;
                }
            } else {
                genre = tok.replace('-', " ");
            }
        }
        if refused > 0 {
            eprintln!("TOTAL REFUSED: {refused}");
        }
        return Ok(());
    }

    let count: usize = args[0]
        .parse()
        .map_err(|e| format!("bad count {}: {e}", args[0]))?;
    let mut specs: Vec<String> = Vec::new();
    for raw in &args[1..] {
        if raw == "--all" {
            for g in [
                "baroque",
                "dungeon-synth",
                "black-metal",
                "thall",
                "trap",
                "dubstep",
                "breakcore",
            ] {
                specs.push(g.to_owned());
            }
        } else {
            specs.push(raw.clone());
        }
    }

    let mut jobs: Vec<(String, String, u64)> = Vec::new();
    let mut refused = 0usize;
    for raw_genre in &specs {
        let (raw_g, only_styles): (&str, Option<Vec<&str>>) = match raw_genre.split_once(':') {
            Some((g, list)) => (g, Some(list.split(',').collect())),
            None => (raw_genre.as_str(), None),
        };
        let genre = raw_g.replace('-', " ");
        let expected = expected_styles(&genre);
        let mut got: BTreeMap<String, usize> = BTreeMap::new();
        for s in expected {
            if only_styles
                .as_ref()
                .is_none_or(|only| only.iter().any(|x| x == s))
            {
                got.insert((*s).to_owned(), 0);
            }
        }
        for seed in 60000..=60999u64 {
            if !got.is_empty() && got.values().all(|&c| c >= count) {
                break;
            }
            let Some(style) = vau::style(&genre, seed) else {
                eprintln!("NO STYLE {genre} {seed}");
                refused += 1;
                continue;
            };
            if only_styles
                .as_ref()
                .is_some_and(|only| !only.iter().any(|x| *x == style.as_str()))
            {
                continue;
            }
            let cur = got.get(&style).copied().unwrap_or(0);
            if cur >= count {
                continue;
            }
            *got.entry(style.clone()).or_insert(0) += 1;
            jobs.push((genre.clone(), style, seed));
        }
        for (style, c) in &got {
            if *c < count {
                eprintln!("SHORT {genre} {style}: got {c}/{count}");
            }
        }
    }

    if dump_mode {
        let mut f = fs::File::create("features.json").map_err(|e| e.to_string())?;
        writeln!(f, "[").map_err(|e| e.to_string())?;
        let mut wrote = 0usize;
        for (genre, style, seed) in &jobs {
            if wrote > 0 {
                writeln!(f, ",").map_err(|e| e.to_string())?;
            }
            match dump_song(&mut f, genre, style, *seed) {
                Ok(()) => wrote += 1,
                Err(e) => {
                    eprintln!("DUMP ERR {genre} ({style}) {seed}: {e}");
                    refused += 1;
                }
            }
        }
        writeln!(f, "\n]").map_err(|e| e.to_string())?;
        println!("dumped {wrote} songs to features.json");
        return Ok(());
    }

    let next_idx = Mutex::new(0usize);
    let fail_count = Mutex::new(0usize);
    let n_workers = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(jobs.len().max(1));

    thread::scope(|s| {
        for _ in 0..n_workers {
            s.spawn(|| {
                loop {
                    let idx = {
                        let mut guard = next_idx.lock().expect("index lock");
                        let i = *guard;
                        if i >= jobs.len() {
                            break;
                        }
                        *guard += 1;
                        i
                    };
                    let (ref genre, ref style, seed) = jobs[idx];
                    if let Err(e) = render_one(genre, style, seed) {
                        eprintln!("REFUSED {genre} ({style}) {seed}: {e}");
                        *fail_count.lock().expect("fail lock") += 1;
                    }
                }
            });
        }
    });

    refused += *fail_count.lock().expect("fail lock");
    if refused > 0 {
        eprintln!("TOTAL REFUSED: {refused}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
