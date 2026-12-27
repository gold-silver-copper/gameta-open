//! Scratch variety measurement across all genres, styles, and chairs:
//! - per-style mode (`all`, `dubstep`, `dubstep,trap`): eight consecutive songs
//!   (93040..93047) per style, level-matched fixed riffs, full-desk and tone-only
//!   (cut/room/echo/level/pan/place stripped) at both -50 dB and -80 dB floors.
//! - as-Next-plays mode (`next all`, `next dubstep,trap`, `both dubstep,trap`):
//!   follows `Station::next` (LOOK=12, skipping consecutive identical styles) from
//!   3 starts x 12 songs each per fixed genre, comparing each role against the last
//!   song that had that role, same riff per role, tone-only, -50 dB floor: mean,
//!   nearest, same-row-twice-running, and same-kind-twice-running.
//! Refused or silent fixed riffs are hard errors (no silent fallback).

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::time::Q;
use compose::pattern::tower::genre::Sound;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{Instrument, Player, Song, score};
use compose::vau::read::{Node, read as parse_page};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use synth::instruments::Kind;
use synth::instruments::node::Drum;

const RATE_F: f32 = RATE as f32;
const STATION_LOOK: u64 = 12;
const NEXT_STARTS: &[u64] = &[93_040, 100_100, 200_200];
const NEXT9_STARTS: &[u64] = &[
    93_040, 100_100, 200_200, 300_300, 400_400, 500_500, 600_600, 700_700, 800_800,
];
const NEXT_LEN: usize = 12;

const ALL_STYLES: &[(&str, &[&str])] = &[
    (
        "dubstep",
        &["brostep", "riddim", "tearout", "deep", "colorbass"],
    ),
    ("trap", &["atlanta", "ukdrill", "phonk", "pluggnb", "rage"]),
    (
        "breakcore",
        &[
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
    ),
    ("black metal", &["depressive", "atmospheric", "raw"]),
    ("thall", &["void", "doom", "deathcore", "melodeath"]),
    ("dungeon synth", &["procession", "crypt"]),
    ("baroque", &["fugue", "concerto"]),
    ("witch house", &["drag", "chapel", "static", "hex"]),
    ("living", &["razor", "weight", "night", "tide", "iron"]),
];

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn erb_bands() -> Vec<(f32, f32)> {
    let erb_hz =
        |i| ((10.0f64.powf((1.4253 + 37.8742 * i as f64 / 24.0) / 21.4) - 1.0) / 0.00437) as f32;
    let mut b = vec![(20.0, 20_000.0), (2000.0, 20_000.0), (6000.0, 20_000.0)];
    b.extend((0..24).map(|i| (erb_hz(i), erb_hz(i + 1))));
    b
}

fn erb_dist(a: &[f64], b: &[f64]) -> f64 {
    (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 24.0).sqrt()
}

fn player_words(page_text: &str) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    let mut phrases: BTreeMap<String, (String, String)> = BTreeMap::new();
    let Ok(nodes) = parse_page("p", page_text) else {
        return out;
    };
    for n in &nodes {
        if n.head() == Some("phrase")
            && let Some(items) = n.list()
            && items.len() >= 3
            && let Some(name) = items[1].word()
            && let Some(body) = items[2].list()
            && let Some(inst) = body.first().and_then(Node::word)
        {
            phrases.insert(name.to_string(), (inst.to_string(), items[2].to_string()));
        }
    }
    fn walk(
        n: &Node,
        phrases: &BTreeMap<String, (String, String)>,
        out: &mut BTreeMap<String, (String, String)>,
    ) {
        let Some(items) = n.list() else { return };
        if n.head() == Some("players") {
            for p in items.iter().skip(1) {
                if let Some(pl) = p.list()
                    && pl.len() >= 2
                    && let (Some(chair), Some(inst)) = (pl[0].word(), pl[1].word())
                {
                    let resolved = phrases
                        .get(inst)
                        .cloned()
                        .unwrap_or_else(|| (inst.to_string(), inst.to_string()));
                    out.insert(chair.to_string(), resolved);
                }
            }
            return;
        }
        for c in items {
            walk(c, phrases, out);
        }
    }
    for n in &nodes {
        walk(n, &phrases, &mut out);
    }
    out
}

fn tone_sig(p: &Player, inst: &str, phrase_sig: &str) -> String {
    let sk = p.skins.map(|x| (x * 10.0).round() as i32);
    format!("{inst}|{sk:?}|{phrase_sig}")
}

struct Measured {
    erb50: Vec<f64>,
    erb80: Vec<f64>,
    over2: f64,
    over6: f64,
    loud_db: f64,
}

fn measure_audio(audio: &[f32], bands: &[(f32, f32)]) -> Option<Measured> {
    let mono: Vec<f32> = audio.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
    if mono.len() < 4096 {
        return None;
    }
    let p = dsp::measure::band_power(&mono, RATE_F, 4096, 2048, bands);
    let tot = f64::from(p[0]);
    if tot < 1e-11 {
        return None;
    }
    let etot = p[3..].iter().map(|&v| f64::from(v)).sum::<f64>().max(1e-24);
    let erb50: Vec<f64> = p[3..]
        .iter()
        .map(|&v| db(f64::from(v) / etot).max(-50.0))
        .collect();
    let erb80: Vec<f64> = p[3..]
        .iter()
        .map(|&v| db(f64::from(v) / etot).max(-80.0))
        .collect();
    Some(Measured {
        erb50,
        erb80,
        over2: 100.0 * f64::from(p[1]) / tot,
        over6: 100.0 * f64::from(p[2]) / tot,
        loud_db: db(tot),
    })
}

fn strip_desk(p: &mut Player) {
    p.cut = None;
    p.channel.room = None;
    p.channel.echo = None;
    p.channel.level = 0.0;
    p.channel.pan = 0.0;
    p.channel.place = None;
}

fn render_song_slice(song: &Song, start_bar: i64, bars: i64, ctx: &str) -> Vec<f32> {
    let (mut sc, _) = score(song).unwrap_or_else(|e| panic!("score refused for {ctx}: {e}"));
    sc.chart.end = sc.chart.end.min(Q::bars(start_bar + bars));
    let audio = render(&sc, 0.25).unwrap_or_else(|e| panic!("render failed for {ctx}: {e}"));
    let i = frame(start_bar as f64, f64::from(song.bpm), RATE_F).min(audio.len() / 2);
    let j = frame((start_bar + bars) as f64, f64::from(song.bpm), RATE_F).min(audio.len() / 2);
    if j <= i {
        Vec::new()
    } else {
        audio[2 * i..2 * j].to_vec()
    }
}

fn fixed_riff_audio(
    song: &Song,
    player: &Player,
    tone_only: bool,
    role_fixed: bool,
    ctx: &str,
) -> Vec<f32> {
    let who = &*player.name;
    let mut p = player.clone();
    p.pump = None;
    if tone_only {
        strip_desk(&mut p);
    }
    let body = match p.instrument {
        Instrument::Deck => unreachable!("deck handled separately"),
        Instrument::Noise(_) => format!("({who} (rise 4))"),
        Instrument::Gabber(_) => {
            format!("({who} (low (low (tune (1 1) (1 1) (1 1) (1 1)))))")
        }
        Instrument::Kit(_) => {
            let grid = if role_fixed {
                match who {
                    "kick" => r#"(kick "X---X---X---X---")"#,
                    "clap" => r#"(clap "----X-------X---")"#,
                    "snare" => r#"(snare "----X-------X---")"#,
                    "hats" => r#"(hats "x-x-x-x-x-x-x-x-")"#,
                    _ => {
                        r#"(kick "X-------X-------") (snare "----X-------X---") (hats "x-x-x-x-x-x-x-x-")"#
                    }
                }
            } else {
                let mut has_k = false;
                let mut has_s = false;
                let mut has_c = false;
                let mut has_h = false;
                for e in &song.music.events {
                    if e.part.as_deref() == Some(who)
                        && let What::Hit { drum, .. } = e.what
                    {
                        match drum {
                            Drum::Kick => has_k = true,
                            Drum::Snare | Drum::Ghost => has_s = true,
                            Drum::Clap => has_c = true,
                            Drum::Hat | Drum::OpenHat | Drum::Ride | Drum::Crash | Drum::China => {
                                has_h = true
                            }
                            _ => {}
                        }
                    }
                }
                if has_k && !has_s && !has_c && !has_h {
                    r#"(kick "X---X---X---X---")"#
                } else if (has_c || has_s) && !has_k && !has_h {
                    if has_c && has_s {
                        r#"(clap "----X-------X---") (snare "----X-------X---")"#
                    } else if has_c {
                        r#"(clap "----X-------X---")"#
                    } else {
                        r#"(snare "----X-------X---")"#
                    }
                } else if has_h && !has_k && !has_s && !has_c {
                    r#"(hats "x-x-x-x-x-x-x-x-")"#
                } else {
                    r#"(kick "X-------X-------") (snare "----X-------X---") (hats "x-x-x-x-x-x-x-x-")"#
                }
            };
            format!("({who} (grid {grid}))")
        }
        Instrument::Sound(_) | Instrument::Brass(_) => {
            let sways =
                matches!(
                    p.instrument,
                    Instrument::Sound(Sound::Wub(_) | Sound::Formant(..))
                ) || matches!(who, "wub" | "snarl" | "bark")
                    || (who == "growl" && ctx.contains("dubstep"))
                    || song.music.events.iter().any(|e| {
                        e.part.as_deref() == Some(who) && matches!(e.what, What::Sway { .. })
                    });
            if sways {
                format!("({who} (wobbled (rates 4) (low (low (tune (1 1) (1 1) (5 1) (4 1))))))")
            } else if p.chair == Kind::Bass {
                format!("({who} (low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1)))))")
            } else if matches!(p.chair, Kind::Pad | Kind::Chords) {
                format!("(over (chords (1 2) (5 2))) ({who} (low (chords (1 2) (5 2))))")
            } else {
                format!("({who} (tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1)))")
            }
        }
    };
    let stub = match p.instrument {
        Instrument::Kit(_) => "tr808",
        Instrument::Noise(_) => "noise",
        _ => "gong",
    };
    let tpl = format!(
        r#"(use "forms") (song t (bpm 120) (key d minor) (swing 50) (seed 1) (players ({who} {stub})) (section 1 full {body}))"#
    );
    let mut s = vau::song("r", &tpl, vau::shelf)
        .unwrap_or_else(|e| panic!("riff refused for {ctx}: {e}\ntpl={tpl}"));
    s.players = vec![p];
    render_song_slice(&s, 0, 1, ctx)
}

fn collect_songs(genre: &str, style: &str) -> Vec<(u64, String, Song)> {
    let mut out = Vec::new();
    if genre == "living" {
        let mut seed = 93040u64;
        while out.len() < 8 && seed < 94000 {
            if vau::style("living", seed).as_deref() == Some(style)
                && let Ok(text) = vau::page("living", seed)
                && let Ok(song) = vau::song("p", &text, vau::shelf)
            {
                out.push((seed, text, song));
            }
            seed += 1;
        }
    } else {
        for seed in 93040..93048u64 {
            if let Ok(text) = vau::page_as(genre, style, seed)
                && let Ok(song) = vau::song("p", &text, vau::shelf)
            {
                out.push((seed, text, song));
            }
        }
    }
    out
}

/// Exact `Station::next` stepping on a fixed genre: pick the first seed in
/// `cur + 1 ..= cur + STATION_LOOK` whose style differs from `cur`'s style
/// (falling back to `cur + 1` if all styles in the window match).
fn station_next(genre: &str, cur: u64) -> u64 {
    let cur_style = vau::style(genre, cur);
    for n in 1..=STATION_LOOK {
        let cand = cur.wrapping_add(n);
        if vau::style(genre, cand) != cur_style {
            return cand;
        }
    }
    cur.wrapping_add(1)
}

fn stats(v: &[Vec<f64>]) -> (f64, f64) {
    if v.len() >= 2 {
        let ds: Vec<f64> = v.windows(2).map(|w| erb_dist(&w[0], &w[1])).collect();
        let m = ds.iter().sum::<f64>() / ds.len() as f64;
        let mn = ds.iter().copied().fold(f64::INFINITY, f64::min);
        (m, mn)
    } else {
        (0.0, 0.0)
    }
}

fn want_genre(genre: &str, filter: &str) -> bool {
    if filter == "all" {
        return true;
    }
    filter
        .split(',')
        .any(|g| g.trim().replace('-', " ") == genre)
}

fn run_per_style(filter: &str, bands: &[(f32, f32)], out_dir: &Path) {
    let header = "genre\tstyle\tchair\tn_songs\tn_inst\terb50_mean\terb50_min\ttone50_mean\ttone50_min\terb80_mean\terb80_min\ttone80_mean\ttone80_min\tpct_over2k\tpct_over6k\tloud_span_db\tinstruments";
    println!("{header}");
    let mut lines = vec![header.to_string()];
    let mut summary: Vec<(f64, String)> = Vec::new();

    for &(genre, styles) in ALL_STYLES {
        if !want_genre(genre, filter) {
            continue;
        }
        for &style in styles {
            let songs = collect_songs(genre, style);
            let mut chairs: Vec<String> = Vec::new();
            for (_, _, s) in &songs {
                for p in &s.players {
                    let name = p.name.to_string();
                    if !chairs.contains(&name) {
                        chairs.push(name);
                    }
                }
            }
            for chair in chairs {
                let mut e50 = Vec::new();
                let mut e80 = Vec::new();
                let mut t50 = Vec::new();
                let mut t80 = Vec::new();
                let mut over2 = Vec::new();
                let mut over6 = Vec::new();
                let mut louds = Vec::new();
                let mut insts: BTreeSet<String> = BTreeSet::new();
                let mut n_songs = 0usize;
                let mut is_deck = false;
                for (seed, text, song) in &songs {
                    let Some(player) = song.players.iter().find(|p| &*p.name == chair) else {
                        continue;
                    };
                    n_songs += 1;
                    let words = player_words(text);
                    let (wname, _) = words.get(&chair).cloned().unwrap_or_default();
                    if !wname.is_empty() {
                        insts.insert(wname.clone());
                    }
                    if matches!(player.instrument, Instrument::Deck) {
                        is_deck = true;
                        continue;
                    }
                    let ctx = format!("{genre}/{style}/{chair} seed={seed} inst={wname}");
                    let audio = fixed_riff_audio(song, player, false, false, &ctx);
                    let m = measure_audio(&audio, bands)
                        .unwrap_or_else(|| panic!("silent fixed riff (full) for {ctx}"));
                    e50.push(m.erb50);
                    e80.push(m.erb80);
                    over2.push(m.over2);
                    over6.push(m.over6);
                    louds.push(m.loud_db);

                    let taudio = fixed_riff_audio(song, player, true, false, &ctx);
                    let tm = measure_audio(&taudio, bands)
                        .unwrap_or_else(|| panic!("silent fixed riff (tone) for {ctx}"));
                    t50.push(tm.erb50);
                    t80.push(tm.erb80);
                }
                if is_deck {
                    continue;
                }
                let (m50, mn50) = stats(&e50);
                let (tm50, tmn50) = stats(&t50);
                let (m80, mn80) = stats(&e80);
                let (tm80, tmn80) = stats(&t80);
                let avg = |v: &[f64]| {
                    if v.is_empty() {
                        0.0
                    } else {
                        v.iter().sum::<f64>() / v.len() as f64
                    }
                };
                let span = if louds.len() >= 2 {
                    let hi = louds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    let lo = louds.iter().copied().fold(f64::INFINITY, f64::min);
                    hi - lo
                } else {
                    0.0
                };
                let inst_list = insts.iter().cloned().collect::<Vec<_>>().join(",");
                let row = format!(
                    "{genre}\t{style}\t{chair}\t{n_songs}\t{}\t{m50:.2}\t{mn50:.2}\t{tm50:.2}\t{tmn50:.2}\t{m80:.2}\t{mn80:.2}\t{tm80:.2}\t{tmn80:.2}\t{:.2}\t{:.2}\t{span:.2}\t{inst_list}",
                    insts.len(),
                    avg(&over2),
                    avg(&over6),
                );
                println!("{row}");
                lines.push(row.clone());
                if t50.len() >= 2 && chair != "wind" && chair != "toll" {
                    summary.push((tm50, row));
                }
            }
        }
    }

    let fname = if filter == "all" {
        "variety-today.tsv"
    } else {
        "variety-style.tsv"
    };
    fs::write(out_dir.join(fname), lines.join("\n") + "\n").unwrap();

    summary.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("\n=== 20 WORST MUSICAL CHAIRS (by tone50_mean dB, -50 dB floor) ===");
    for (_, r) in summary.iter().take(20) {
        println!("{r}");
    }
}

#[derive(Default)]
struct RoleAcc {
    dists: Vec<f64>,
    same_row: usize,
    same_kind: usize,
    insts: BTreeSet<String>,
    styles: BTreeSet<String>,
}

fn run_as_next(filter: &str, starts: &[u64], bands: &[(f32, f32)], out_dir: &Path) {
    let header = "genre\trole\tpairs\tn_inst\ttone50_mean\ttone50_min\tsame_row\tsame_row_pct\tsame_kind\tsame_kind_pct\tinstruments";
    println!(
        "\n=== AS NEXT PLAYS ({} starts x 12 songs, Station::next order, tone-only -50 dB) ===",
        starts.len()
    );
    println!("{header}");
    let mut lines = vec![header.to_string()];

    for &(genre, _) in ALL_STYLES {
        if !want_genre(genre, filter) {
            continue;
        }
        let mut acc: BTreeMap<String, RoleAcc> = BTreeMap::new();
        let mut role_order: Vec<String> = Vec::new();

        for &start in starts {
            let mut prev: BTreeMap<String, (Vec<f64>, String, String)> = BTreeMap::new();
            let mut cur = start;
            for step in 0..NEXT_LEN {
                if step > 0 {
                    cur = station_next(genre, cur);
                }
                let st = vau::style(genre, cur).unwrap_or_else(|| "single".to_string());
                let text = vau::page(genre, cur)
                    .unwrap_or_else(|e| panic!("page failed for {genre} #{cur}: {e}"));
                let song = vau::song("p", &text, vau::shelf)
                    .unwrap_or_else(|e| panic!("song failed for {genre} #{cur}: {e}"));
                let words = player_words(&text);
                for player in &song.players {
                    if matches!(player.instrument, Instrument::Deck) {
                        continue;
                    }
                    let role = player.name.to_string();
                    if !role_order.contains(&role) {
                        role_order.push(role.clone());
                    }
                    let (wname, psig) = words.get(&role).cloned().unwrap_or_default();
                    let ctx = format!("next:{genre}/{st}/{role} seed={cur} inst={wname}");
                    let taudio = fixed_riff_audio(&song, player, true, true, &ctx);
                    let tm = measure_audio(&taudio, bands)
                        .unwrap_or_else(|| panic!("silent fixed riff (next) for {ctx}"));
                    let sig = tone_sig(player, &wname, &psig);
                    let entry = acc.entry(role.clone()).or_default();
                    if !wname.is_empty() {
                        entry.insts.insert(wname.clone());
                    }
                    entry.styles.insert(st.clone());
                    if let Some((perb, pinst, psig)) = prev.get(&role) {
                        let d = erb_dist(perb, &tm.erb50);
                        entry.dists.push(d);
                        if *pinst == wname {
                            entry.same_row += 1;
                            if *psig == sig || d < 0.5 {
                                entry.same_kind += 1;
                            }
                        }
                    }
                    prev.insert(role, (tm.erb50, wname, sig));
                }
            }
        }

        for role in role_order {
            let Some(a) = acc.get(&role) else { continue };
            if a.dists.is_empty() {
                continue;
            }
            let pairs = a.dists.len();
            let mean = a.dists.iter().sum::<f64>() / pairs as f64;
            let mn = a.dists.iter().copied().fold(f64::INFINITY, f64::min);
            let sr_pct = 100.0 * a.same_row as f64 / pairs as f64;
            let sk_pct = 100.0 * a.same_kind as f64 / pairs as f64;
            let inst_list = a.insts.iter().cloned().collect::<Vec<_>>().join(",");
            let row = format!(
                "{genre}\t{role}\t{pairs}\t{}\t{mean:.2}\t{mn:.2}\t{}/{pairs}\t{sr_pct:.1}\t{}/{pairs}\t{sk_pct:.1}\t{inst_list}",
                a.insts.len(),
                a.same_row,
                a.same_kind,
            );
            println!("{row}");
            lines.push(row);
        }
    }

    fs::write(out_dir.join("variety-next.tsv"), lines.join("\n") + "\n").unwrap();
}

fn taped_fixed_reel_audio(player: &Player, wear: f32, ctx: &str) -> Vec<f32> {
    let mut p = player.clone();
    p.pump = None;
    strip_desk(&mut p);
    let tpl = format!(
        r#"(use "forms") (phrase reel-bar (reel 120 {wear:.2} (drums (grid (kick "X-------X-------") (snare "----X-------X---") (hats "x-x-x-x-x-x-x-x-"))))) (song t (bpm 120) (key d minor) (swing 50) (seed 1) (players (drums kit)) (section 1 full (drums reel-bar)))"#
    );
    let mut s = vau::song("r", &tpl, vau::shelf)
        .unwrap_or_else(|e| panic!("taped fixed reel refused for {ctx}: {e}\ntpl={tpl}"));
    p.name = std::rc::Rc::from("drums");
    s.players = vec![p];
    render_song_slice(&s, 0, 1, ctx)
}

fn solo_real_taped_stem(song: &Song, who: &str, ctx: &str) -> Option<Vec<f32>> {
    let first_bar = song
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some(who) && matches!(e.what, What::Read(_)))
        .map(|e| e.at.floor())
        .min()?;
    let mut solo = song.clone();
    solo.music
        .events
        .retain(|e| e.part.as_deref().is_none_or(|n| n == who));
    Some(render_song_slice(&solo, first_bar, 4, ctx))
}

fn custom_riff_audio(player: &Player, body: &str, ctx: &str) -> Vec<f32> {
    let who = &*player.name;
    let mut p = player.clone();
    p.pump = None;
    strip_desk(&mut p);
    let stub = if body.contains("(grid") {
        "tr808"
    } else {
        "gong"
    };
    let tpl = format!(
        r#"(use "forms") (song t (bpm 120) (key d minor) (swing 50) (seed 1) (players ({who} {stub})) (section 1 full {body}))"#
    );
    let mut s = vau::song("r", &tpl, vau::shelf)
        .unwrap_or_else(|e| panic!("custom riff refused for {ctx}: {e}\ntpl={tpl}"));
    s.players = vec![p];
    render_song_slice(&s, 0, 1, ctx)
}

fn run_taped_and_perc(bands: &[(f32, f32)], out_dir: &Path) {
    println!(
        "=== 1. TAPED KITS ON power/taped-sounds (fixed reel + real song tape stem, -50 dB ERB) ==="
    );
    let targets: &[(&str, &str, &str)] = &[
        ("breakcore", "gaze", "drums"),
        ("breakcore", "dark", "drums"),
        ("breakcore", "melodic", "drums"),
        ("witch house", "drag", "drums"),
        ("witch house", "static", "drums"),
        ("witch house", "static", "deck"),
    ];
    for &(genre, style, who) in targets {
        let mut fixed_erbs = Vec::new();
        let mut real_erbs = Vec::new();
        let mut insts = BTreeSet::new();
        let mut sample_phrases = Vec::new();
        for seed in 93040..93046u64 {
            let text = vau::page_as(genre, style, seed)
                .unwrap_or_else(|e| panic!("page_as failed {genre}/{style} #{seed}: {e}"));
            let song = vau::song("p", &text, vau::shelf)
                .unwrap_or_else(|e| panic!("song failed {genre}/{style} #{seed}: {e}"));
            let words = player_words(&text);
            let Some(player) = song.players.iter().find(|p| &*p.name == who) else {
                continue;
            };
            let (wname, psig) = words.get(who).cloned().unwrap_or_default();
            if seed < 93042 {
                let has_sound_of = text.contains(&format!("(phrase sound-of-{who}"));
                sample_phrases.push(format!(
                    "#{seed}: inst={wname} sound-of={has_sound_of} phrase={psig}"
                ));
            }
            if !wname.is_empty() {
                insts.insert(wname.clone());
            }
            let ctx = format!("{genre}/{style}/{who} #{seed}");
            if matches!(player.instrument, Instrument::Kit(_)) {
                let audio = taped_fixed_reel_audio(player, 0.25, &ctx);
                if let Some(m) = measure_audio(&audio, bands) {
                    fixed_erbs.push((seed, m.erb50));
                }
            }
            if let Some(audio) = solo_real_taped_stem(&song, who, &ctx)
                && let Some(m) = measure_audio(&audio, bands)
            {
                real_erbs.push((seed, m.erb50));
            }
        }
        let pair01_fixed = if fixed_erbs.len() >= 2 {
            format!("{:.2}", erb_dist(&fixed_erbs[0].1, &fixed_erbs[1].1))
        } else {
            "n/a".to_string()
        };
        let (fm, fmn) = stats(&fixed_erbs.iter().map(|x| x.1.clone()).collect::<Vec<_>>());
        let pair01_real = if real_erbs.len() >= 2 {
            format!("{:.2}", erb_dist(&real_erbs[0].1, &real_erbs[1].1))
        } else {
            "n/a".to_string()
        };
        let (rm, rmn) = stats(&real_erbs.iter().map(|x| x.1.clone()).collect::<Vec<_>>());
        let ilist = insts.into_iter().collect::<Vec<_>>().join(",");
        println!(
            "TAPED\t{genre}/{style}\t{who}\tfixed_93040_41={pair01_fixed} mean={fm:.2} min={fmn:.2} (n={})\treal_tape_93040_41={pair01_real} mean={rm:.2} min={rmn:.2} (n={})\tinsts={ilist}",
            fixed_erbs.len(),
            real_erbs.len()
        );
        for sp in sample_phrases {
            println!("  {sp}");
        }
    }

    println!(
        "\n=== 2. KIT TIMPANI (KETTLE DRUMS) & TOMS ON DUNGEON SYNTH PROCESSION (93040..93047, -50 dB ERB) ==="
    );
    for (label, grid) in [
        ("timpani", r#"(drums (grid (timpani "X---X---X---X---")))"#),
        (
            "toms",
            r#"(drums (grid (tom1 "X---------------") (tom2 "----X-----------") (tom3 "--------X-------")))"#,
        ),
        (
            "full_kit",
            r#"(drums (grid (kick "X-------X-------") (snare "----X-------X---") (hats "x-x-x-x-x-x-x-x-")))"#,
        ),
    ] {
        let mut erbs = Vec::new();
        for seed in 93040..93048u64 {
            let text = vau::page_as("dungeon synth", "procession", seed).unwrap();
            let song = vau::song("p", &text, vau::shelf).unwrap();
            let player = song.players.iter().find(|p| &*p.name == "drums").unwrap();
            let audio = custom_riff_audio(player, grid, &format!("procession/{label} #{seed}"));
            let m = measure_audio(&audio, bands).unwrap();
            erbs.push(m.erb50);
        }
        let (m, mn) = stats(&erbs);
        println!("PERC\tprocession/kit\t{label}\tmean={m:.2}\tmin={mn:.2}");
    }

    println!("\n=== 3. GONG (TRAP TOLL) ON TRAP ATLANTA (93040..93047, -50 dB ERB) ===");
    for (label, body) in [
        ("trap_low", "(toll (low (low (tune (1 4)))))"),
        (
            "std_colour",
            "(toll (tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1)))",
        ),
    ] {
        let mut erbs = Vec::new();
        for seed in 93040..93048u64 {
            let text = vau::page_as("trap", "atlanta", seed).unwrap();
            let song = vau::song("p", &text, vau::shelf).unwrap();
            let player = song.players.iter().find(|p| &*p.name == "toll").unwrap();
            let audio = custom_riff_audio(player, body, &format!("gong/{label} #{seed}"));
            let m = measure_audio(&audio, bands).unwrap();
            erbs.push(m.erb50);
        }
        let (m, mn) = stats(&erbs);
        println!("GONG\t{label}\tmean={m:.2}\tmin={mn:.2}");
    }

    println!("\n=== 4. TRAP AS-NEXT-PLAYS ON power/taped-sounds ===");
    run_as_next("trap", NEXT_STARTS, bands, out_dir);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bands = erb_bands();
    let out_dir = Path::new("run-out");
    fs::create_dir_all(out_dir).unwrap();

    match args.first().map(String::as_str) {
        Some("taped") => run_taped_and_perc(&bands, out_dir),
        Some("next") => {
            let filter = args.get(1).map_or("all", String::as_str);
            run_as_next(filter, NEXT_STARTS, &bands, out_dir);
        }
        Some("next9") => {
            let filter = args.get(1).map_or("all", String::as_str);
            run_as_next(filter, NEXT9_STARTS, &bands, out_dir);
        }
        Some("both") => {
            let filter = args.get(1).map_or("all", String::as_str);
            run_per_style(filter, &bands, out_dir);
            run_as_next(filter, NEXT_STARTS, &bands, out_dir);
        }
        Some(filter) => run_per_style(filter, &bands, out_dir),
        None => run_per_style("all", &bands, out_dir),
    }
}
