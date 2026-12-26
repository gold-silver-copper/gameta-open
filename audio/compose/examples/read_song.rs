//! Cold reader scratch printer: prints whole vau songs bar by bar.
//! Modes:
//!   read_song living8 FIRST
//!   read_song living FIRST COUNT
//!   read_song styled GENRE STYLE FIRST COUNT
//!   read_song genre GENRE FIRST COUNT
//!   read_song file PATH...

use compose::pattern::form::Line;
use compose::pattern::score::{Part, Score, Voiced, Wobble};
use compose::vau::facts;
use compose::vau::ground::{self, Chord};
use compose::vau::music::{Event, Music, What};
use compose::vau::play::{Instrument, Song};
use compose::vau::read::{self, Node};
use compose::vau::tape;
use compose::vau::{Beat, Piece, Sound, Version};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("living8");
    match mode {
        "living8" => {
            let first = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88000);
            let nums = pick_living_eight(first);
            println!("Selected 8 living songs from {first}: {nums:?}");
            for n in nums {
                match compose::vau::living(n) {
                    Ok(p) => {
                        let st = compose::vau::style("living", n).unwrap_or_else(|| "?".into());
                        print_piece(&p, &st);
                    }
                    Err(e) => println!("==== SONG {n} REFUSED: {e}"),
                }
            }
        }
        "living" => {
            let first = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88000);
            let count = args.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
            for n in first..first.saturating_add(count) {
                match compose::vau::living(n) {
                    Ok(p) => {
                        let st = compose::vau::style("living", n).unwrap_or_else(|| "?".into());
                        print_piece(&p, &st);
                    }
                    Err(e) => println!("==== SONG {n} REFUSED: {e}"),
                }
            }
        }
        "styled" => {
            let genre = args.get(1).map(String::as_str).unwrap_or("thall");
            let style = args.get(2).map(String::as_str).unwrap_or("riven");
            let first = args
                .get(3)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88000);
            let count = args.get(4).and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
            for n in first..first.saturating_add(count) {
                match compose::vau::styled(genre, style, n) {
                    Ok(p) => print_piece(&p, style),
                    Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                }
            }
        }
        "genre" => {
            let genre = args.get(1).map(String::as_str).unwrap_or("thall");
            let first = args
                .get(2)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88000);
            let count = args.get(3).and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
            for n in first..first.saturating_add(count) {
                match compose::vau::piece(genre, n) {
                    Ok(p) => {
                        let st = compose::vau::style(genre, n).unwrap_or_else(|| "?".into());
                        print_piece(&p, &st);
                    }
                    Err(e) => println!("==== SONG {genre} {n} REFUSED: {e}"),
                }
            }
        }
        "compare" => {
            let genre = args.get(1).map(String::as_str).unwrap_or("thall");
            let style = args.get(2).map(String::as_str).unwrap_or("riven");
            let first = args
                .get(3)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88200);
            let count = args.get(4).and_then(|s| s.parse::<u64>().ok()).unwrap_or(3);
            for n in first..first.saturating_add(count) {
                match compose::vau::styled(genre, style, n) {
                    Ok(p) => print_piece(&p, style),
                    Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                }
            }
            for n in first..first.saturating_add(count) {
                match compose::vau::piece(genre, n) {
                    Ok(p) => {
                        let st = compose::vau::style(genre, n).unwrap_or_else(|| "old".into());
                        print_piece(&p, &format!("old/{st}"));
                    }
                    Err(e) => println!("==== SONG {genre}/old {n} REFUSED: {e}"),
                }
            }
        }
        "compare2" => {
            let genre = args.get(1).map(String::as_str).unwrap_or("thall");
            let s1 = args.get(2).map(String::as_str).unwrap_or("riven");
            let s2 = args.get(3).map(String::as_str).unwrap_or("void");
            let first = args
                .get(4)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(88800);
            let count = args.get(5).and_then(|s| s.parse::<u64>().ok()).unwrap_or(3);
            for n in first..first.saturating_add(count) {
                match compose::vau::styled(genre, s1, n) {
                    Ok(p) => print_piece(&p, s1),
                    Err(e) => println!("==== SONG {genre}/{s1} {n} REFUSED: {e}"),
                }
            }
            for n in first..first.saturating_add(count) {
                match compose::vau::styled(genre, s2, n) {
                    Ok(p) => print_piece(&p, &format!("old/{s2}")),
                    Err(e) => println!("==== SONG {genre}/{s2} {n} REFUSED: {e}"),
                }
            }
        }
        "file" => {
            for path in args.iter().skip(1) {
                match std::fs::read_to_string(path) {
                    Ok(text) => print_file(path, &text),
                    Err(e) => println!("==== FILE {path} READ ERROR: {e}"),
                }
            }
        }
        "catalog" => {
            let first = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(95000);
            let count = args.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(2);
            let only_genre = args.get(3).map(String::as_str);
            let only_list: Vec<&str> = only_genre
                .map(|g| g.split(',').collect())
                .unwrap_or_default();
            let styles: &[(&str, &str)] = &[
                ("breakcore", "metal"),
                ("breakcore", "gaze"),
                ("breakcore", "war"),
                ("breakcore", "witch"),
                ("breakcore", "dark"),
                ("breakcore", "melodic"),
                ("breakcore", "mashcore"),
                ("breakcore", "lolicore"),
                ("breakcore", "neurofunk"),
                ("breakcore", "raggacore"),
                ("black metal", "depressive"),
                ("black metal", "atmospheric"),
                ("black metal", "raw"),
                ("thall", "void"),
                ("thall", "doom"),
                ("thall", "deathcore"),
                ("thall", "melodeath"),
                ("dungeon synth", "procession"),
                ("dungeon synth", "crypt"),
                ("baroque", "fugue"),
                ("baroque", "concerto"),
                ("dubstep", "brostep"),
                ("dubstep", "riddim"),
                ("dubstep", "tearout"),
                ("dubstep", "deep"),
                ("dubstep", "colorbass"),
                ("trap", "atlanta"),
                ("trap", "ukdrill"),
                ("trap", "phonk"),
                ("trap", "pluggnb"),
                ("trap", "rage"),
            ];
            for (idx, &(genre, style)) in styles.iter().enumerate() {
                if !only_list.is_empty()
                    && !only_list
                        .iter()
                        .any(|&g| g == genre || g.replace('-', " ") == genre)
                {
                    continue;
                }
                let base = first.saturating_add((idx as u64).saturating_mul(count));
                for n in base..base.saturating_add(count) {
                    match compose::vau::styled(genre, style, n) {
                        Ok(p) => print_piece(&p, style),
                        Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                    }
                }
            }
        }
        "drawn" => {
            let genre = args.get(1).map(String::as_str).unwrap_or("breakcore");
            let style = args.get(2).map(String::as_str).unwrap_or("mashcore");
            let first = args
                .get(3)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(95100);
            let count = args
                .get(4)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(6);
            let mut found = Vec::new();
            for n in first..first.saturating_add(500) {
                if compose::vau::style(genre, n).as_deref() == Some(style) {
                    found.push(n);
                    if found.len() >= count {
                        break;
                    }
                }
            }
            println!("Drawn {genre}/{style} from {first} (count={count}): {found:?}");
            for n in found {
                match compose::vau::piece(genre, n) {
                    Ok(p) => print_piece(&p, style),
                    Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                }
            }
        }
        "find_trap" => {
            let targets: [(&str, &str, u32); 4] = [
                ("pluggnb", "wet money", 105),
                ("pluggnb", "cold signal", 112),
                ("pluggnb", "lowlight window", 107),
                ("ukdrill", "black engine", 141),
            ];
            let mut found: [Option<(u64, bool, Piece, String)>; 4] = [None, None, None, None];
            let ranges = [
                (0u64, 500u64),
                (58000, 58500),
                (93000, 93500),
                (95000, 95500),
            ];
            'outer: for &(lo, hi) in &ranges {
                for n in lo..hi {
                    if found.iter().all(|x| x.is_some()) {
                        break 'outer;
                    }
                    // 1) Try styled("trap", want_st, n) via fast page_as() first (hyphenated or spaced)
                    for (idx, &(want_st, want_t, want_bpm)) in targets.iter().enumerate() {
                        if found[idx].is_some() {
                            continue;
                        }
                        let slug = want_t.replace(' ', "-");
                        if let Ok(pg) = compose::vau::page_as("trap", want_st, n) {
                            let pgl = pg.to_lowercase();
                            if (pgl.contains(&slug) || pgl.contains(want_t))
                                && pgl.contains(&format!("{want_bpm}"))
                            {
                                if let Ok(p) = compose::vau::styled("trap", want_st, n) {
                                    if p.name.to_lowercase() == want_t {
                                        if let Ok(s) =
                                            compose::vau::song("page", &p.page, compose::vau::shelf)
                                        {
                                            if s.bpm == want_bpm {
                                                println!(
                                                    "FOUND[styled] target[{idx}]: seed={n} style={want_st} title=\"{}\" bpm={}",
                                                    p.name, s.bpm
                                                );
                                                found[idx] = Some((n, true, p, want_st.to_owned()));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // 2) Also try piece("trap", n) via fast page()
                    if found.iter().any(|x| x.is_none()) {
                        if let Ok(pg) = compose::vau::page("trap", n) {
                            let pgl = pg.to_lowercase();
                            for (idx, &(want_st, want_t, want_bpm)) in targets.iter().enumerate() {
                                if found[idx].is_some() {
                                    continue;
                                }
                                let slug = want_t.replace(' ', "-");
                                if (pgl.contains(&slug) || pgl.contains(want_t))
                                    && pgl.contains(&format!("{want_bpm}"))
                                {
                                    let st = compose::vau::style("trap", n).unwrap_or_default();
                                    if let Ok(p) = compose::vau::piece("trap", n) {
                                        if p.name.to_lowercase() == want_t {
                                            if let Ok(s) = compose::vau::song(
                                                "page",
                                                &p.page,
                                                compose::vau::shelf,
                                            ) {
                                                if s.bpm == want_bpm {
                                                    println!(
                                                        "FOUND[piece] target[{idx}]: seed={n} style={st} (want={want_st}) title=\"{}\" bpm={}",
                                                        p.name, s.bpm
                                                    );
                                                    found[idx] = Some((n, false, p, st));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (idx, slot) in found.into_iter().enumerate() {
                match slot {
                    Some((n, is_st, p, st)) => {
                        println!("=== PRINTING TARGET[{idx}] seed={n} styled={is_st} ===");
                        print_piece(&p, &st);
                    }
                    None => println!("=== MISSING TARGET[{idx}]: {:?} ===", targets[idx]),
                }
            }
        }
        "find_drill" => {
            for n in 93000..93500u64 {
                if let Ok(pg) = compose::vau::page_as("trap", "ukdrill", n) {
                    let pgl = pg.to_lowercase();
                    if (pgl.contains("black-engine") || pgl.contains("black engine"))
                        && pgl.contains("141")
                    {
                        if let Ok(p) = compose::vau::styled("trap", "ukdrill", n) {
                            if p.name.to_lowercase() == "black engine" {
                                if let Ok(s) =
                                    compose::vau::song("page", &p.page, compose::vau::shelf)
                                {
                                    if s.bpm == 141 {
                                        println!(
                                            "FOUND_DRILL: seed={n} title=\"{}\" bpm={}",
                                            p.name, s.bpm
                                        );
                                        print_piece(&p, "ukdrill");
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        "batch" => {
            // Each arg: FILE:<path>
            //        or GENRE:STYLE:FIRST:COUNT (draw count from first)
            //        or GENRE:STYLE:N1,N2,...   (exact seed numbers via piece)
            for spec in args.iter().skip(1) {
                if let Some(path) = spec.strip_prefix("FILE:") {
                    match std::fs::read_to_string(path) {
                        Ok(text) => print_file(path, &text),
                        Err(e) => println!("==== FILE {path} READ-ERR: {e}"),
                    }
                    continue;
                }
                if let Some(rest) = spec.strip_prefix("STYLED:") {
                    let sp: Vec<&str> = rest.split(':').collect();
                    if sp.len() >= 3 {
                        let genre = sp[0].replace('_', " ");
                        let style = sp[1];
                        let nums: Vec<u64> = sp[2]
                            .split(',')
                            .filter_map(|s| s.parse::<u64>().ok())
                            .collect();
                        println!("Styled {genre}/{style}: {nums:?}");
                        for n in nums {
                            match compose::vau::styled(&genre, style, n) {
                                Ok(p) => print_piece(&p, style),
                                Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                            }
                        }
                    }
                    continue;
                }
                let parts: Vec<&str> = spec.split(':').collect();
                if parts.len() < 3 {
                    println!("bad batch spec: {spec}");
                    continue;
                }
                let genre = parts[0].replace('_', " ");
                let style = parts[1];
                let found: Vec<u64> = if parts.len() == 3 {
                    parts[2]
                        .split(',')
                        .filter_map(|s| s.parse::<u64>().ok())
                        .collect()
                } else {
                    let first = parts[2].parse::<u64>().unwrap_or(95100);
                    let count = parts[3].parse::<usize>().unwrap_or(6);
                    let mut v = Vec::new();
                    for n in first..first.saturating_add(500) {
                        if compose::vau::style(&genre, n).as_deref() == Some(style) {
                            v.push(n);
                            if v.len() >= count {
                                break;
                            }
                        }
                    }
                    v
                };
                println!("Selected {genre}/{style}: {found:?}");
                for n in found {
                    match compose::vau::piece(&genre, n) {
                        Ok(p) => {
                            let st =
                                compose::vau::style(&genre, n).unwrap_or_else(|| style.to_owned());
                            print_piece(&p, &st);
                        }
                        Err(e) => println!("==== SONG {genre}/{style} {n} REFUSED: {e}"),
                    }
                }
            }
        }
        other => println!("unknown mode: {other}"),
    }
}

fn pick_living_eight(first: u64) -> Vec<u64> {
    let want = ["razor", "iron", "weight", "night", "tide"];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut chosen: Vec<u64> = Vec::new();
    let mut extras: Vec<u64> = Vec::new();
    for n in first..first.saturating_add(200) {
        if let Some(st) = compose::vau::style("living", n) {
            if want.contains(&st.as_str()) && seen.insert(st) {
                chosen.push(n);
            } else if extras.len() < 8 {
                extras.push(n);
            }
        }
        if seen.len() == want.len() && chosen.len() + extras.len() >= 8 {
            break;
        }
    }
    for n in extras {
        if chosen.len() >= 8 {
            break;
        }
        if !chosen.contains(&n) {
            chosen.push(n);
        }
    }
    chosen.sort_unstable();
    chosen
}

fn print_piece(p: &Piece, style: &str) {
    let song = match compose::vau::song("page", &p.page, compose::vau::shelf) {
        Ok(s) => s,
        Err(e) => {
            println!("==== SONG {} {} SONG-ERR: {e}", p.number, p.name);
            return;
        }
    };
    let warnings = compose::vau::play::score(&song)
        .map(|(_, w)| w)
        .unwrap_or_default();
    let facts_res = facts::facts("page", &p.page, compose::vau::shelf);
    let label = format!("{} #{} \"{}\" [style={style}]", p.genre, p.number, p.name);
    print_song_report(
        &label,
        &p.page,
        &song,
        &p.versions,
        &p.beats,
        &warnings,
        facts_res.ok().as_ref(),
        Some(&p.score),
    );
}

fn print_file(path: &str, text: &str) {
    let song = match compose::vau::song("page", text, compose::vau::shelf) {
        Ok(s) => s,
        Err(e) => {
            println!("==== FILE {path} EVAL-ERR: {e}");
            return;
        }
    };
    let (score_opt, warnings) = match compose::vau::play::score(&song) {
        Ok((sc, w)) => (Some(sc), w),
        Err(_) => (None, Vec::new()),
    };
    let facts_res = facts::facts("page", text, compose::vau::shelf);
    let mut versions = song.versions.clone();
    versions.sort_by(|a, b| a.from.total_cmp(&b.from));
    let beats = extract_beats(&song);
    let label = format!("FILE {path} \"{}\"", song.name);
    print_song_report(
        &label,
        text,
        &song,
        &versions,
        &beats,
        &warnings,
        facts_res.ok().as_ref(),
        score_opt.as_ref(),
    );
}

fn extract_beats(song: &Song) -> Vec<Beat> {
    type Silence = (f64, f64, Option<Rc<[Rc<str>]>>);
    let mut silent: Vec<Silence> = Vec::new();
    for e in &song.music.events {
        let who = match &e.what {
            What::Hush => None,
            What::Out(who) => Some(who.clone()),
            _ => continue,
        };
        let at = e.at.to_f64();
        silent.push((at, at + e.len.to_f64(), who));
    }
    let mut out = Vec::new();
    for p in &song.players {
        let events: Vec<Event> = song
            .music
            .events
            .iter()
            .filter(|e| e.part.as_ref() == Some(&p.name))
            .cloned()
            .collect();
        let stomps = matches!(p.instrument, Instrument::Gabber(_));
        let heard = |at: f64| {
            !silent.iter().any(|(a, b, who)| {
                *a <= at && at < *b && who.as_ref().is_none_or(|w| w.contains(&p.name))
            })
        };
        for e in &events {
            if let What::Note { pitch, .. } = e.what {
                let at = e.at.to_f64();
                if heard(at) {
                    let what = if stomps {
                        Sound::Kick
                    } else {
                        Sound::Note(pitch)
                    };
                    out.push(Beat {
                        at,
                        who: p.name.to_string(),
                        what,
                    });
                }
            }
        }
        let own = Music {
            len: song.music.len,
            events,
            told: Vec::new(),
        };
        if let Ok(strokes) = tape::strokes(&own) {
            for (at, drum, _) in strokes {
                if heard(at) {
                    use synth::instruments::node::Drum;
                    let what = match drum {
                        Drum::Kick => Sound::Kick,
                        Drum::Snare | Drum::Clap => Sound::Snare,
                        _ => Sound::Drum,
                    };
                    out.push(Beat {
                        at,
                        who: p.name.to_string(),
                        what,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

fn collect_page_levels(nodes: &[Node], out: &mut BTreeMap<String, f32>) {
    for n in nodes {
        if let Some(list) = n.list() {
            if n.head() == Some("players") {
                for p in list.iter().skip(1) {
                    if let Some(plist) = p.list()
                        && let Some(name) = plist.first().and_then(Node::word)
                    {
                        let mut db = 0.0f32;
                        for s in plist.iter().skip(2) {
                            if let Some(slist) = s.list()
                                && s.head() == Some("level")
                                && let Some(val) = slist.get(1)
                            {
                                let txt = val.to_string();
                                if let Some((a, b)) = txt.split_once('/') {
                                    if let (Ok(num), Ok(den)) = (a.parse::<f32>(), b.parse::<f32>())
                                        && den != 0.0
                                    {
                                        db += num / den;
                                    }
                                } else if let Ok(v) = txt.parse::<f32>() {
                                    db += v;
                                }
                            }
                        }
                        out.insert(name.to_owned(), db);
                    }
                }
            }
            collect_page_levels(list, out);
        }
    }
}

fn collect_initial_phrases(nodes: &[Node], out: &mut BTreeMap<String, String>) {
    for n in nodes {
        if let Some(list) = n.list() {
            if n.head() == Some("phrase")
                && let Some(name) = list.get(1).and_then(Node::word)
            {
                let body: Vec<String> = list.iter().skip(2).map(ToString::to_string).collect();
                out.insert(name.to_owned(), compact(&body.join(" ")));
            }
            collect_initial_phrases(list, out);
        }
    }
}

fn compact(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fmt_time(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

fn fmt_beat(pos_quarters: f64) -> String {
    let b = pos_quarters + 1.0;
    let rounded = (b * 4.0).round() / 4.0;
    if (b - rounded).abs() < 0.03 {
        if (rounded - rounded.round()).abs() < 1e-4 {
            format!("{}", rounded.round() as i64)
        } else {
            let s = format!("{rounded:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    } else {
        format!("{b:.2}")
    }
}

fn inst_short(i: Instrument) -> String {
    let raw = match i {
        Instrument::Sound(s) => format!("{s:?}"),
        Instrument::Kit(k) => format!("Kit({})", k.name),
        Instrument::Gabber(g) => format!("Gabber({})", g.name),
        Instrument::Brass(b) => format!("Brass({})", b.name),
        Instrument::Noise => return "Noise".into(),
        Instrument::Deck => return "Deck".into(),
    };
    if let Some(pos) = raw.find("name: \"") {
        let rest = raw.get(pos + 7..).unwrap_or("");
        if let Some(end) = rest.find('"') {
            return rest.get(..end).unwrap_or(&raw).to_owned();
        }
    }
    raw.chars().take(24).collect()
}

fn sample_line(line: &Line, t: f64, default: f32) -> f32 {
    let pts = line.points();
    if pts.is_empty() {
        return default;
    }
    let idx = pts.partition_point(|(x, _)| x.to_f64() <= t);
    match (idx.checked_sub(1).and_then(|i| pts.get(i)), pts.get(idx)) {
        (Some((t0, v0)), Some((t1, v1))) => {
            let dt = t1.to_f64() - t0.to_f64();
            if dt.abs() < 1e-9 {
                *v0
            } else {
                v0 + (v1 - v0) * ((t - t0.to_f64()) / dt) as f32
            }
        }
        (Some((_, v)), None) | (None, Some((_, v))) => *v,
        (None, None) => default,
    }
}

fn fmt_rate(r: f64) -> String {
    let rounded = (r * 4.0).round() / 4.0;
    if (r - rounded).abs() < 0.06 {
        if (rounded - rounded.round()).abs() < 1e-4 {
            format!("{}", rounded.round() as i64)
        } else {
            let s = format!("{rounded:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    } else {
        format!("{r:.1}")
    }
}

fn wobble_bar_tag(w: &Wobble, b_start: f64, meter: f64) -> String {
    let beats = (meter * 4.0).round().max(1.0) as usize;
    let mid = b_start + meter * 0.5;
    let mut parts: Vec<String> = Vec::new();
    if let Some(m) = &w.mouth {
        let mut rates: Vec<String> = Vec::new();
        let mut max_d = 0.0f32;
        for k in 0..beats {
            let t = b_start + (k as f64) * 0.25 + 0.05;
            let d = sample_line(&m.depth, t, 1.0);
            max_d = max_d.max(d);
            if d < 0.05 {
                rates.push("0".into());
            } else {
                let per = m
                    .periods
                    .iter()
                    .rfind(|(at, _)| at.to_f64() <= t + 1e-6)
                    .map(|(_, p)| p.to_f64())
                    .unwrap_or(0.0);
                if per > 1e-6 {
                    rates.push(fmt_rate(0.25 / per));
                } else {
                    rates.push("-".into());
                }
            }
        }
        parts.push(format!("wob=[{}] d={:.2}", rates.join(","), max_d));
    }
    let fold = sample_line(&w.fold, mid, 0.0);
    let throat = sample_line(&w.throat, mid, 0.0);
    let drive = sample_line(&w.drive, mid, 0.0);
    if fold.abs() > 0.01 || throat.abs() > 0.01 || drive.abs() > 0.1 {
        parts.push(format!("f={fold:.2} t={throat:.2} drv={drive:.1}"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("<{}>", parts.join(" "))
    }
}

#[allow(clippy::too_many_arguments)]
fn print_song_report(
    label: &str,
    page: &str,
    song: &Song,
    versions: &[Version],
    beats: &[Beat],
    warnings: &[String],
    song_facts: Option<&facts::Facts>,
    score: Option<&Score>,
) {
    let meter = song.meter.to_f64();
    let total_q = song.music.len.0.to_f64();
    let total_bars = (total_q / meter).ceil().max(1.0) as usize;
    let secs_per_q = 240.0 / f64::from(song.bpm.max(1));
    let total_secs = total_q * secs_per_q;
    let scale_pcs = song.mode.pitch_classes(song.key);

    println!("\n================================================================================");
    println!("SONG: {label}");
    println!(
        "META: bpm={} key={} {:?} meter={} bars={} dur={} ({:.1}s) swing={:.1} versions={}",
        song.bpm,
        ground::name(song.key),
        song.mode,
        song.meter.to_f64(),
        total_bars,
        fmt_time(total_secs),
        total_secs,
        song.swing,
        versions.len()
    );
    let mut page_lvls = BTreeMap::new();
    if let Ok(trees) = read::read("page", page) {
        collect_page_levels(&trees, &mut page_lvls);
    }
    let players_str: Vec<String> = song
        .players
        .iter()
        .map(|p| {
            let lvl = page_lvls.get(p.name.as_ref()).copied().unwrap_or(0.0);
            format!(
                "{}({} page_lvl={:+.1} pan={:+.2})",
                p.name,
                inst_short(p.instrument),
                lvl,
                p.channel.pan
            )
        })
        .collect();
    println!("PLAYERS: {}", players_str.join(", "));
    let mut wobbles: BTreeMap<String, &Wobble> = BTreeMap::new();
    let mut kits: BTreeMap<String, &Voiced<synth::instruments::node::Kit>> = BTreeMap::new();
    let mut bass_voiced_dbg: Vec<(String, String)> = Vec::new();
    let mut played_pitches: BTreeMap<String, Vec<(f64, i32)>> = BTreeMap::new();
    if let Some(sc) = score {
        let mut wdesc: Vec<String> = Vec::new();
        let mut kdesc: Vec<String> = Vec::new();
        for (name, part) in sc.parts() {
            let key = name.split_whitespace().next().unwrap_or(name).to_owned();
            match part {
                Part::Wobble(w) => {
                    wdesc.push(format!("{name}({:?})", w.preset));
                    wobbles.entry(key).or_insert(w);
                }
                Part::Pads(pads) => {
                    let v = played_pitches.entry(key).or_default();
                    for n in &pads.notes {
                        v.push((n.at.to_f64(), n.v.pitch.get()));
                    }
                }
                Part::Guitars(g) => {
                    let v = played_pitches.entry(key).or_default();
                    for n in &g.notes {
                        v.push((n.at.to_f64(), n.v.pitch.get()));
                    }
                }
                Part::Voiced { voice, .. } => {
                    if let Some(vk) = voice
                        .any()
                        .downcast_ref::<Voiced<synth::instruments::node::Kit>>()
                    {
                        use synth::instruments::node::Drum;
                        let (mut kk, mut ks, mut kg, mut kh, mut ko) = (0usize, 0, 0, 0, 0);
                        for n in &vk.notes {
                            match n.v.hit.drum {
                                Drum::Kick => kk += 1,
                                Drum::Snare | Drum::Clap => ks += 1,
                                Drum::Ghost => kg += 1,
                                Drum::Hat => kh += 1,
                                _ => ko += 1,
                            }
                        }
                        kdesc.push(format!("{name}(K={kk} S={ks} g={kg} h={kh} o={ko})"));
                        kits.entry(key).or_insert(vk);
                    } else {
                        let dbg = format!("{voice:?}");
                        if key.contains("808") || key.contains("bass") {
                            bass_voiced_dbg.push((key.clone(), dbg.clone()));
                        }
                        let mut extracted = parse_voiced_pitches(&dbg);
                        if !extracted.is_empty() {
                            played_pitches
                                .entry(key)
                                .or_default()
                                .append(&mut extracted);
                        }
                    }
                }
                _ => {}
            }
        }
        for v in played_pitches.values_mut() {
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        if !wdesc.is_empty() {
            println!("WOBBLES: {}", wdesc.join(", "));
        }
        if !kdesc.is_empty() {
            println!("PLAYED_KITS: {}", kdesc.join(", "));
        }
    }
    if !warnings.is_empty() {
        println!("WARNINGS: {}", warnings.join(" | "));
    }

    println!("---- PAGE ----");
    for (idx, line) in page.lines().enumerate() {
        println!("L{:03}: {line}", idx + 1);
    }

    // Collect sections, chords, hush/out, sweeps, sustained notes from song.music.events.
    struct SecInfo {
        from_bar: usize,
        to_bar: usize,
        role: String,
        heat: f32,
        from_q: f64,
    }
    let mut sections: Vec<SecInfo> = Vec::new();
    let mut stands: Vec<(f64, Chord)> = Vec::new();
    let mut silences: Vec<(f64, f64, Option<Vec<String>>)> = Vec::new();
    let mut sweeps: Vec<(f64, String, bool)> = Vec::new();
    let mut note_spans: Vec<(f64, f64, String, f32)> = Vec::new();

    for e in &song.music.events {
        let at = e.at.to_f64();
        let len = e.len.to_f64();
        match &e.what {
            What::Section { role, heat } => {
                let from_bar = (at / meter).round() as usize;
                let to_bar = ((at + len) / meter).round() as usize;
                sections.push(SecInfo {
                    from_bar,
                    to_bar,
                    role: role.to_string(),
                    heat: *heat,
                    from_q: at,
                });
            }
            What::Stands(ch) => stands.push((at, *ch)),
            What::Hush => silences.push((at, at + len, None)),
            What::Out(who) => silences.push((
                at,
                at + len,
                Some(who.iter().map(|w| w.to_string()).collect()),
            )),
            What::Sweep { up, .. } => {
                if let Some(p) = &e.part {
                    sweeps.push((at, p.to_string(), *up));
                }
            }
            What::Note { pitch, .. } => {
                if let Some(p) = &e.part {
                    note_spans.push((at, at + len, p.to_string(), *pitch));
                }
            }
            _ => {}
        }
    }
    stands.sort_by(|a, b| a.0.total_cmp(&b.0));

    println!("---- SECTIONS ({}) ----", sections.len());
    for (i, s) in sections.iter().enumerate() {
        let len = s.to_bar.saturating_sub(s.from_bar);
        println!(
            "  S{:02} {:<6} B{:03}..B{:03} (len={:>2}) heat={:.2} @{}",
            i + 1,
            s.role,
            s.from_bar + 1,
            s.to_bar,
            len,
            s.heat,
            fmt_time(s.from_q * secs_per_q)
        );
    }

    // Track phrase text as rewrites happen.
    let mut phrase_now: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(trees) = read::read("page", page) {
        collect_initial_phrases(&trees, &mut phrase_now);
    }

    let is_silenced = |who: &str, t: f64| -> bool {
        silences.iter().any(|(a, b, list)| {
            *a <= t && t < *b && list.as_ref().is_none_or(|v| v.iter().any(|w| w == who))
        })
    };

    // Bar-by-bar printout.
    println!("---- SCORE BAR BY BAR ----");
    let slots = (meter * 16.0).round().max(1.0) as usize;
    let mut sec_idx = 0usize;
    let mut ver_idx = 0usize;
    let mut cur_chord: Option<Chord> = None;
    let mut silent_bars: Vec<usize> = Vec::new();
    let mut longest_silent_run: (usize, usize, usize) = (0, 0, 0); // (len, start_bar, end_bar)
    let mut cur_silent_run: Option<usize> = None;

    for b in 0..total_bars {
        let b_start = (b as f64) * meter;
        let b_end = ((b + 1) as f64) * meter;

        // Print section header(s) starting at this bar.
        while let Some(sec) = sections.get(sec_idx) {
            if sec.from_bar <= b {
                let len = sec.to_bar.saturating_sub(sec.from_bar);
                println!(
                    "=== S{:02} {} B{:03}..B{:03} (len={len}, heat={:.2}, @{}) ===",
                    sec_idx + 1,
                    sec.role,
                    sec.from_bar + 1,
                    sec.to_bar,
                    sec.heat,
                    fmt_time(sec.from_q * secs_per_q)
                );
                if let Some(f) = song_facts
                    && let Some(fs) = f.sections.get(sec_idx)
                {
                    for l in &fs.lines {
                        let ph = l.phrase.as_deref().unwrap_or("-");
                        let how = if l.how.is_empty() {
                            String::new()
                        } else {
                            format!(" how={}", l.how.join(","))
                        };
                        let off = if l.off.is_empty() {
                            String::new()
                        } else {
                            let details: Vec<String> = l
                                .off
                                .iter()
                                .take(4)
                                .map(|o| {
                                    format!(
                                        "@{:.2}:{}!/{}",
                                        o.at / meter + 1.0,
                                        ground::name(o.pitch.round() as i32),
                                        o.over
                                    )
                                })
                                .collect();
                            format!(" OFF={} [{}]", l.off.len(), details.join(" "))
                        };
                        println!(
                            "  line {:<8} phrase={ph}{how} notes={} leans={}{off} | {}",
                            l.who,
                            l.notes,
                            l.leans,
                            compact(&l.said)
                        );
                    }
                }
                sec_idx += 1;
            } else {
                break;
            }
        }

        // Print rewrites taking effect in this bar.
        while let Some(v) = versions.get(ver_idx) {
            if v.from < b_end - 1e-6 {
                let was = phrase_now
                    .get(&v.phrase)
                    .cloned()
                    .unwrap_or_else(|| "(initial)".into());
                let now = compact(&v.text);
                println!(
                    "  >> REWRITE {} @B{:.2} (L{}:{}) {}",
                    v.phrase,
                    v.from / meter + 1.0,
                    v.by.0,
                    v.by.1,
                    compact(&v.said)
                );
                println!("     WAS: {was}");
                println!("     NOW: {now}");
                phrase_now.insert(v.phrase.clone(), now);
                ver_idx += 1;
            } else {
                break;
            }
        }

        // Chords in this bar.
        let mut bar_chords: Vec<(f64, Chord)> = Vec::new();
        for &(at, ch) in &stands {
            if at <= b_start + 1e-6 {
                cur_chord = Some(ch);
            } else if at < b_end - 1e-6 {
                bar_chords.push((at, ch));
            }
        }
        let chord_desc = if bar_chords.is_empty() {
            cur_chord
                .map(|c| format!("{c}"))
                .unwrap_or_else(|| "-".into())
        } else {
            let mut parts = Vec::new();
            if let Some(c) = cur_chord {
                parts.push(format!("{c}"));
            }
            for (at, c) in &bar_chords {
                parts.push(format!("@{}:{c}", fmt_beat((at - b_start) * 4.0)));
                cur_chord = Some(*c);
            }
            parts.join(" ")
        };

        // Hush/Out notes for this bar.
        let mut cut_tags: Vec<String> = Vec::new();
        for (a, e_end, who) in &silences {
            if *a < b_end - 1e-6 && *e_end > b_start + 1e-6 {
                let from_q = (a.max(b_start) - b_start) * 4.0;
                let to_q = (e_end.min(b_end) - b_start) * 4.0;
                match who {
                    None => cut_tags.push(format!("HUSH({:.1}..{:.1})", from_q + 1.0, to_q + 1.0)),
                    Some(w) => cut_tags.push(format!(
                        "OUT[{}]({:.1}..{:.1})",
                        w.join(","),
                        from_q + 1.0,
                        to_q + 1.0
                    )),
                }
            }
        }
        let cut_str = if cut_tags.is_empty() {
            String::new()
        } else {
            format!("  [{}]", cut_tags.join(" "))
        };

        // Gather per-player activity in this bar.
        let mut player_lines: Vec<String> = Vec::new();
        for p in &song.players {
            let pname = p.name.as_ref();
            let pbeats: Vec<&Beat> = beats
                .iter()
                .filter(|bt| bt.who == pname && bt.at >= b_start - 1e-6 && bt.at < b_end - 1e-6)
                .collect();
            let psweeps: Vec<bool> = sweeps
                .iter()
                .filter(|(at, w, _)| w == pname && *at >= b_start - 1e-6 && *at < b_end - 1e-6)
                .map(|(_, _, up)| *up)
                .collect();

            if pbeats.is_empty() && psweeps.is_empty() {
                // Check if this player holds a sustained note from an earlier bar.
                let held: Vec<String> = note_spans
                    .iter()
                    .filter(|(a, e_end, w, _)| {
                        w == pname
                            && *a < b_start - 1e-6
                            && *e_end > b_start + 1e-6
                            && !is_silenced(pname, b_start + 1e-4)
                    })
                    .map(|(_, _, _, pitch)| ground::name(pitch.round() as i32))
                    .collect();
                if !held.is_empty() {
                    let mut uniq: Vec<String> = Vec::new();
                    for h in held {
                        if !uniq.contains(&h) {
                            uniq.push(h);
                        }
                    }
                    let wtag = wobbles
                        .get(pname)
                        .map(|w| wobble_bar_tag(w, b_start, meter))
                        .filter(|s| !s.is_empty())
                        .map(|s| format!("  {s}"))
                        .unwrap_or_default();
                    player_lines.push(format!("    {pname:<8} (holds {}){wtag}", uniq.join(",")));
                }
                continue;
            }

            let mut drum_hits: Vec<(f64, Sound)> = Vec::new();
            let mut note_hits: Vec<(f64, f32)> = Vec::new();
            for bt in &pbeats {
                match bt.what {
                    Sound::Note(pitch) => note_hits.push((bt.at, pitch)),
                    other => drum_hits.push((bt.at, other)),
                }
            }

            let mut parts_out: Vec<String> = Vec::new();
            if !drum_hits.is_empty() {
                let mut grid = vec!['.'; slots];
                let mut extras: Vec<String> = Vec::new();
                let (mut ks, mut ss, mut ds) = (0usize, 0usize, 0usize);
                for (at, snd) in &drum_hits {
                    let pos16 = (*at - b_start) * 16.0;
                    let idx_f = pos16.round();
                    let off_grid = (pos16 - idx_f).abs() > 0.08;
                    let idx = idx_f.clamp(0.0, (slots.saturating_sub(1)) as f64) as usize;
                    let ch = match snd {
                        Sound::Kick => {
                            ks += 1;
                            'K'
                        }
                        Sound::Snare => {
                            ss += 1;
                            'S'
                        }
                        Sound::Drum => {
                            ds += 1;
                            'd'
                        }
                        Sound::Note(_) => '?',
                    };
                    if off_grid {
                        extras.push(format!("@{pos16:.1}:{ch}"));
                    } else if let Some(slot) = grid.get_mut(idx) {
                        *slot = match (*slot, ch) {
                            ('.', c) => c,
                            ('K', 'S') | ('S', 'K') => 'X',
                            ('K', 'd') | ('d', 'K') => 'k',
                            ('S', 'd') | ('d', 'S') => 's',
                            ('X', 'd') | ('d', 'X') => 'X',
                            (prev, c) => {
                                extras.push(format!("@{idx}:{c}"));
                                prev
                            }
                        };
                    }
                }
                let gstr: String = grid.into_iter().collect();
                let ex = if extras.is_empty() {
                    String::new()
                } else {
                    format!(" +[{}]", extras.join(" "))
                };
                parts_out.push(format!("|{gstr}| (K{ks} S{ss} d{ds}){ex}"));
            }

            if !note_hits.is_empty() {
                // Group simultaneous notes.
                let mut groups: Vec<(f64, Vec<f32>)> = Vec::new();
                for (at, pitch) in note_hits {
                    if let Some(last) = groups.last_mut()
                        && (last.0 - at).abs() < 1e-4
                    {
                        last.1.push(pitch);
                        continue;
                    }
                    groups.push((at, vec![pitch]));
                }
                let chord_at = |t: f64| -> Option<Chord> {
                    stands
                        .iter()
                        .rev()
                        .find(|(a, _)| *a <= t + 1e-6)
                        .map(|x| x.1)
                };
                let mut nstrs: Vec<String> = Vec::new();
                for (at, mut pitches) in groups {
                    pitches.sort_by(|a, b| a.total_cmp(b));
                    let ch = chord_at(at);
                    let fmt_p = |pitch: f32| -> String {
                        let midi = pitch.round() as i32;
                        let pc = midi.rem_euclid(12);
                        let tag = if ch.is_some_and(|c| c.has_class(pc)) {
                            ""
                        } else if (scale_pcs & (1 << pc)) != 0 {
                            "~"
                        } else {
                            "!"
                        };
                        format!("{}{tag}", ground::name(midi))
                    };
                    let ptxt = if pitches.len() == 1 {
                        pitches.first().map(|p| fmt_p(*p)).unwrap_or_default()
                    } else {
                        let inner: Vec<String> = pitches.iter().map(|p| fmt_p(*p)).collect();
                        format!("{{{}}}", inner.join(","))
                    };
                    nstrs.push(format!("{}:{ptxt}", fmt_beat((at - b_start) * 4.0)));
                }
                parts_out.push(nstrs.join(" "));
            }

            for up in psweeps {
                parts_out.push(if up {
                    "SWEEP(up)".into()
                } else {
                    "SWEEP(dn)".into()
                });
            }

            if let Some(w) = wobbles.get(pname) {
                let wtag = wobble_bar_tag(w, b_start, meter);
                if !wtag.is_empty() {
                    parts_out.push(wtag);
                }
            }

            player_lines.push(format!("    {pname:<8} {}", parts_out.join("  ")));
            if let Some(kit) = kits.get(pname) {
                use synth::instruments::node::Drum;
                let mut grid = vec!['.'; slots];
                let mut extras: Vec<String> = Vec::new();
                let (mut ks, mut ss, mut gs, mut hs, mut os) = (0usize, 0, 0, 0, 0);
                for n in &kit.notes {
                    let at = n.at.to_f64();
                    if at < b_start - 1e-6 || at >= b_end - 1e-6 {
                        continue;
                    }
                    let pos16 = (at - b_start) * 16.0;
                    let idx_f = pos16.round();
                    let off_grid = (pos16 - idx_f).abs() > 0.12;
                    let idx = idx_f.clamp(0.0, (slots.saturating_sub(1)) as f64) as usize;
                    let ch = match n.v.hit.drum {
                        Drum::Kick => {
                            ks += 1;
                            'K'
                        }
                        Drum::Snare | Drum::Clap => {
                            ss += 1;
                            'S'
                        }
                        Drum::Ghost => {
                            gs += 1;
                            'g'
                        }
                        Drum::Hat => {
                            hs += 1;
                            'h'
                        }
                        _ => {
                            os += 1;
                            'o'
                        }
                    };
                    if off_grid {
                        extras.push(format!("@{pos16:.1}:{ch}"));
                    } else if let Some(slot) = grid.get_mut(idx) {
                        *slot = match (*slot, ch) {
                            ('.', c) => c,
                            ('K', 'S') | ('S', 'K') => 'X',
                            ('K', 'h')
                            | ('h', 'K')
                            | ('K', 'o')
                            | ('o', 'K')
                            | ('K', 'g')
                            | ('g', 'K') => 'k',
                            ('S', 'h')
                            | ('h', 'S')
                            | ('S', 'o')
                            | ('o', 'S')
                            | ('S', 'g')
                            | ('g', 'S') => 's',
                            ('X', 'h')
                            | ('h', 'X')
                            | ('X', 'o')
                            | ('o', 'X')
                            | ('X', 'g')
                            | ('g', 'X') => 'X',
                            ('k', 'S') | ('S', 'k') | ('s', 'K') | ('K', 's') => 'X',
                            ('k', 'h') | ('k', 'o') | ('k', 'g') => 'k',
                            ('s', 'h') | ('s', 'o') | ('s', 'g') => 's',
                            ('h', 'o') | ('o', 'h') => 'o',
                            ('h', 'g') | ('g', 'h') | ('o', 'g') | ('g', 'o') => 'g',
                            (prev, c) => {
                                if prev != c {
                                    extras.push(format!("@{idx}:{c}"));
                                }
                                prev
                            }
                        };
                    }
                }
                if ks + ss + gs + hs + os > 0 {
                    let gstr: String = grid.into_iter().collect();
                    let ex = if extras.is_empty() {
                        String::new()
                    } else {
                        format!(" +[{}]", extras.join(" "))
                    };
                    player_lines.push(format!(
                        "    played   |{gstr}| (K{ks} S{ss} g{gs} h{hs} o{os}){ex}"
                    ));
                }
            }
            if let Some(pp) = played_pitches.get(pname) {
                let mut grouped: Vec<(f64, Vec<i32>)> = Vec::new();
                for &(at, midi) in pp {
                    if at < b_start - 1e-6 || at >= b_end - 1e-6 {
                        continue;
                    }
                    if let Some(last) = grouped.last_mut()
                        && (at - last.0).abs() < 1e-3
                    {
                        last.1.push(midi);
                    } else {
                        grouped.push((at, vec![midi]));
                    }
                }
                // Only emit voiced line when played notes exist (captures voice-led chords!)
                if !grouped.is_empty() {
                    let mut vstrs: Vec<String> = Vec::new();
                    for (at, mut ms) in grouped {
                        ms.sort_unstable();
                        ms.dedup();
                        let ptxt = if ms.len() == 1 {
                            midi_name(ms[0])
                        } else {
                            let names: Vec<String> = ms.into_iter().map(midi_name).collect();
                            format!("{{{}}}", names.join(","))
                        };
                        vstrs.push(format!("{}:{ptxt}", fmt_beat((at - b_start) * 4.0)));
                    }
                    player_lines.push(format!("    v:{pname:<6} {}", vstrs.join(" ")));
                }
            }
        }

        if player_lines.is_empty() {
            println!(
                "  B{:03} [{:<6}]{cut_str}  *** SILENT BAR ***",
                b + 1,
                chord_desc
            );
            silent_bars.push(b + 1);
            let start = *cur_silent_run.get_or_insert(b + 1);
            let run_len = (b + 1) - start + 1;
            if run_len > longest_silent_run.0 {
                longest_silent_run = (run_len, start, b + 1);
            }
        } else {
            cur_silent_run = None;
            println!("  B{:03} [{:<6}]{cut_str}", b + 1, chord_desc);
            for pl in player_lines {
                println!("{pl}");
            }
        }
    }

    // Compute exact onset/sound silence gaps across the song.
    let mut sound_intervals: Vec<(f64, f64)> = Vec::new();
    for bt in beats {
        // A drum hit or note attack counts as sounding for at least 1/8 bar.
        sound_intervals.push((bt.at, (bt.at + 0.125).min(total_q)));
    }
    for (a, e_end, who, _) in &note_spans {
        if !is_silenced(who, *a + 1e-4) {
            sound_intervals.push((*a, (*e_end).min(total_q)));
        }
    }
    sound_intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (a, b) in sound_intervals {
        if let Some(last) = merged.last_mut()
            && a <= last.1
        {
            last.1 = last.1.max(b);
        } else {
            merged.push((a, b));
        }
    }
    let mut max_gap = (0.0f64, 0.0f64, 0.0f64);
    for w in merged.windows(2) {
        if let (Some(a), Some(b)) = (w.first(), w.get(1)) {
            let gap = b.0 - a.1;
            if gap > max_gap.0 {
                max_gap = (gap, a.1, b.0);
            }
        }
    }
    let tail_silence = merged.last().map_or(total_q, |x| (total_q - x.1).max(0.0));
    let total_off: usize = song_facts.map_or(0, |f| {
        f.sections
            .iter()
            .flat_map(|s| s.lines.iter())
            .map(|l| l.off.len())
            .sum()
    });

    println!("---- 808 GLIDE & TURN DETAIL ----");
    for e in &song.music.events {
        let Some(part_name) = e.part.as_deref() else {
            continue;
        };
        if !part_name.contains("808") && !part_name.contains("bass") {
            continue;
        }
        let at = e.at.to_f64();
        let len = e.len.to_f64();
        let bar = (at / meter).floor() as usize + 1;
        let beat = ((at / meter) - (at / meter).floor()) * 4.0 + 1.0;
        let start_s = at * secs_per_q;
        let len_s = len * secs_per_q;
        match &e.what {
            What::Note {
                pitch,
                vel,
                joined,
                short,
                accent,
                bend,
                ..
            } => {
                if bend.abs() > 0.01 || len >= 0.45 || (start_s >= 10.0 && start_s <= 50.0) {
                    let p_name = ground::name(pitch.round() as i32);
                    let end_name = ground::name((pitch + bend).round() as i32);
                    println!(
                        "  NOTE {part_name:<7} B{bar:02} @{beat:4.2} ({start_s:5.2}s) len={:.2}b({len_s:4.2}s) {p_name}({pitch:.1}) bend={bend:+.1}st->{end_name} joined={joined} short={short} acc={accent} vel={vel:.2}",
                        len / meter
                    );
                }
            }
            What::Turn { word, to, note } => {
                println!(
                    "  TURN {part_name:<7} B{bar:02} @{beat:4.2} ({start_s:5.2}s) len={:.2}b({len_s:4.2}s) word={word} to={to:?} note={note}",
                    len / meter
                );
            }
            _ => {}
        }
    }
    for (k, dbg) in &bass_voiced_dbg {
        let mut rest = dbg.as_str();
        let mut shown = 0usize;
        while let Some(pos) = rest.find("Placed { ") {
            let chunk = &rest[pos..];
            let end = chunk[9..]
                .find("Placed { ")
                .map(|x| x + 9)
                .unwrap_or(chunk.len());
            let item = &chunk[..end.min(260)];
            if item.contains("slide")
                || item.contains("glide")
                || item.contains("bend")
                || shown < 18
            {
                if shown < 40 {
                    println!("  VOICED {k}: {}", item.trim());
                    shown += 1;
                }
            }
            rest = &chunk[end..];
        }
    }

    println!("---- SUMMARY: {label} ----");
    println!(
        "  bars={total_bars} dur={} silent_bars={silent_bars:?} longest_silent_run={} (B{}..B{}) max_mid_gap={:.2}b ({:.2}s @B{:.1}..B{:.1}) tail_silence={:.2}b ({:.2}s) rewrites={} off_leans={total_off}",
        fmt_time(total_secs),
        longest_silent_run.0,
        longest_silent_run.1,
        longest_silent_run.2,
        max_gap.0 / meter,
        max_gap.0 * secs_per_q,
        max_gap.1 / meter + 1.0,
        max_gap.2 / meter + 1.0,
        tail_silence / meter,
        tail_silence * secs_per_q,
        versions.len()
    );
}

fn parse_voiced_pitches(dbg: &str) -> Vec<(f64, i32)> {
    let mut out = Vec::new();
    let mut rest = dbg;
    while let Some(pos) = rest.find("Placed { at: Q { n: ") {
        let chunk = &rest[pos + "Placed { at: Q { n: ".len()..];
        let Some(c1) = chunk.find(", d: ") else {
            break;
        };
        let n_str = chunk[..c1].trim();
        let after_d = &chunk[c1 + ", d: ".len()..];
        let Some(c2) = after_d.find(" }") else {
            break;
        };
        let d_str = after_d[..c2].trim();
        let tail = &after_d[c2 + 2..];
        let next_placed = tail.find("Placed { at: Q { n: ").unwrap_or(tail.len());
        let entry = &tail[..next_placed];
        if let (Ok(n), Ok(d)) = (n_str.parse::<f64>(), d_str.parse::<f64>())
            && d != 0.0
            && let Some(ppos) = entry.find("pitch: ")
        {
            let pslice = &entry[ppos + "pitch: ".len()..];
            let pend = pslice
                .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
                .unwrap_or(pslice.len());
            if let Ok(pf) = pslice[..pend].parse::<f64>()
                && (0.0..=127.0).contains(&pf)
            {
                out.push((n / d, pf.round() as i32));
            }
        }
        rest = &tail[next_placed..];
    }
    out
}

fn midi_name(m: i32) -> String {
    const NAMES: [&str; 12] = [
        "c", "c#", "d", "eb", "e", "f", "f#", "g", "ab", "a", "bb", "b",
    ];
    format!(
        "{}{}",
        NAMES[m.rem_euclid(12) as usize],
        m.div_euclid(12) - 1
    )
}
