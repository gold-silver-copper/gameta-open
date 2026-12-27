//! The worlds of worlds-b: melodic, mashcore, lolicore, neurofunk, raggacore.
//! Told apart by what is played (rhythm, harmony, form; never names,
//! instruments or tempo), and held to the shared marks agreed in
//! ~/code/notes/gameta-open/vau/better/worlds-a.md and worlds-b.md.

use super::as_hired;
use super::worlds_a::{Of, played, shelf_for, written};
use crate::pattern::time::Q;
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{books, play, song};
use std::collections::{BTreeMap, BTreeSet};

const MINE: [&str; 5] = ["melodic", "mashcore", "lolicore", "neurofunk", "raggacore"];

// ---- Quality marks ----------------------------------------------------------

fn phrase_text(page_text: &str, name: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    trees
        .iter()
        .find(|t| {
            t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some(name)
        })
        .map(ToString::to_string)
        // (A tune said by the name of what it came from is that.)
        .map(|t| match t.as_str() {
            "(phrase theme motif)" => phrase_text(page_text, "motif"),
            _ => t,
        })
        .unwrap_or_default()
}

fn role_sequence(song: &play::Song) -> String {
    let roles = song.music.events.iter().filter_map(|e| match &e.what {
        What::Section { role, .. } => Some(role.to_string()),
        _ => None,
    });
    roles.collect::<Vec<_>>().join("-")
}

fn theme_rhythm(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    let Some(ph) = trees.iter().find(|t| {
        let named = |w: &str| t.list().and_then(|l| l.get(1)?.word()) == Some(w);
        t.head() == Some("phrase")
            && named(if page_text.contains("(phrase motif ") {
                "motif"
            } else {
                "theme"
            })
    }) else {
        return String::new();
    };
    let Some(tune) = ph.list().and_then(|l| l.get(2)) else {
        return String::new();
    };
    tune.list()
        .unwrap_or_default()
        .iter()
        .skip(1)
        .map(|n| match n.list() {
            Some(l) => {
                let kind = if l.first().and_then(Node::word) == Some("-") {
                    "-"
                } else {
                    "N"
                };
                let len = l
                    .get(1)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "1".into());
                format!("{kind}:{len}")
            }
            None => "N:1".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn drum_phrases(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    trees
        .iter()
        .filter(|t| t.head() == Some("phrase") && t.to_string().contains("(grid"))
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn max_share(items: &[String]) -> (usize, f64) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for x in items {
        *counts.entry(x.as_str()).or_default() += 1;
    }
    let top = counts.values().copied().max().unwrap_or(0);
    (counts.len(), top as f64 / items.len().max(1) as f64)
}

fn form_signature(song: &play::Song) -> String {
    let parts = song.music.events.iter().filter_map(|e| match &e.what {
        What::Section { role, .. } => {
            let bars = e.len.to_f64() / song.meter.to_f64();
            Some(format!("{bars:.0}:{role}"))
        }
        _ => None,
    });
    parts.collect::<Vec<_>>().join("|")
}

// ---- The marks --------------------------------------------------------------

/// The marks of every world (see [`super::worlds_a`]), and these worlds' own.
fn marks() -> (Vec<String>, Vec<String>) {
    let (ours, mut said, mut failed) = super::worlds_a::marks(&MINE);
    let ours: Vec<(usize, Of)> = ours.into_iter().enumerate().collect();
    let mut aside = Vec::new();
    let mut check = |ok: bool, line: String| {
        if !ok {
            failed.push(line.clone());
        }
        said.push(format!("{} {line}", if ok { "ok  " } else { "FAIL" }));
    };
    // Q7: two songs of one world differ in tune, chords, and form.
    for (k, of) in &ours {
        let ways: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "way"))
            .collect();
        let themes: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "theme"))
            .collect();
        let forms: Vec<String> = of.played.iter().map(|p| form_signature(&p.song)).collect();
        let roles: Vec<String> = of.played.iter().map(|p| role_sequence(&p.song)).collect();
        let drums: Vec<String> = of.played.iter().map(|p| drum_phrases(&p.page)).collect();
        let trhy: Vec<String> = of.played.iter().map(|p| theme_rhythm(&p.page)).collect();
        let bass: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "deep"))
            .collect();
        let uniq = |v: &[String]| v.iter().collect::<BTreeSet<_>>().len();
        let diff = |v: &[String]| v.windows(2).filter(|w| w[0] != w[1]).count();
        let (uw, ut, uf) = (uniq(&ways), uniq(&themes), uniq(&forms));
        let (dw, dt, df) = (diff(&ways), diff(&themes), diff(&forms));
        check(
            uw >= 25 && ut >= 25 && dw >= 32 && dt >= 32 && df >= 25,
            format!(
                "Q7 {} variety uniq(way/theme/form)={uw}/{ut}/{uf} adj_diff={dw}/{dt}/{df}/39",
                MINE[*k]
            ),
        );
        let (nf, sf) = max_share(&forms);
        let (nr, sr) = max_share(&roles);
        let (nd, sd) = max_share(&drums);
        let (nw, sw) = max_share(&ways);
        let (nt, st) = max_share(&trhy);
        let (nb, sb) = max_share(&bass);
        aside.push(format!(
            "     DIV {:<9} forms={nf}({sf:.2}) roles={nr}({sr:.2}) drums={nd}({sd:.2}) chords={nw}({sw:.2}) theme_rhy={nt}({st:.2}) bass_rhy={nb}({sb:.2})",
            MINE[*k]
        ));
    }

    // Voices hired across all 200 songs (every sung preset in synth).
    let voice_names: BTreeSet<String> = synth::instruments::node::sung::PRESETS
        .iter()
        .map(|p| p.name.replace(' ', "-"))
        .collect();
    let mut voice_by_world = Vec::new();
    let mut total_voices = 0usize;
    for (k, of) in &ours {
        let count = of
            .played
            .iter()
            .filter(|p| hired_voice(&p.page, &voice_names).is_some())
            .count();
        total_voices += count;
        voice_by_world.push(format!("{}={count}", MINE[*k]));
    }
    check(
        total_voices <= 33,
        format!(
            "VOICES hired {total_voices}/200 ({})",
            voice_by_world.join(" ")
        ),
    );

    said.extend(aside);
    (said, failed)
}

fn hired_voice(page_text: &str, voice_names: &BTreeSet<String>) -> Option<String> {
    let trees = as_hired(page_text);
    let song_node = trees.iter().find(|t| t.head() == Some("song"))?;
    let players = song_node
        .list()?
        .iter()
        .find(|n| n.head() == Some("players"))?;
    for p in players.list()?.iter().skip(1) {
        if let Some(inst) = p.list()?.get(1).and_then(|n| n.word())
            && voice_names.contains(inst)
        {
            return Some(inst.to_owned());
        }
    }
    None
}

fn rewrite_where_bass(node: &Node, mode: &str) -> Node {
    if node.head() == Some("where")
        && let Some(items) = node.list()
        && items.len() == 4
        && items[1].to_string() == "(edits any (their drums))"
    {
        return match mode {
            "plain" => items[3].clone(),
            "down12" => {
                let mut next = items.to_vec();
                next[2] = read("x", "(transpose -12)").unwrap().remove(0);
                Node {
                    at: node.at.clone(),
                    form: Form::List(next.into()),
                }
            }
            _ => node.clone(),
        };
    }
    match &node.form {
        Form::List(items) => Node {
            at: node.at.clone(),
            form: Form::List(
                items
                    .iter()
                    .map(|c| rewrite_where_bass(c, mode))
                    .collect::<Vec<_>>()
                    .into(),
            ),
        },
        _ => node.clone(),
    }
}

fn bass_notes(page_text: &str, d: &'static str) -> Result<Vec<(Q, Q, i32)>, String> {
    let s = song("page", page_text, shelf_for(d)).map_err(|e| e.to_string())?;
    let (sc, _) = play::score(&s).map_err(|e| e.0)?;
    for (name, p) in sc.parts() {
        if *name == "bass"
            && let crate::pattern::score::Part::Voiced { voice, .. } = p
        {
            if let Some(v) = voice
                .any()
                .downcast_ref::<crate::pattern::score::Voiced<synth::instruments::node::Band>>()
            {
                return Ok(v
                    .notes
                    .iter()
                    .map(|n| (n.at, n.len, n.v.hit.pitch.round() as i32))
                    .collect());
            }
            return Ok(voice
                .placed()
                .into_iter()
                .map(|(at, len, _)| (at, len, -1))
                .collect());
        }
    }
    Err("no bass part".into())
}

fn check_assault_bass(w: &'static str, n: u64) -> String {
    let d = w;
    let Ok(cur_page) = written(d, n) else {
        return format!("BASS-CHECK {w} {n}: write failed");
    };
    let Ok(trees) = read("page", &cur_page) else {
        return format!("BASS-CHECK {w} {n}: parse failed");
    };
    let plain_page = page(
        &trees
            .iter()
            .map(|t| rewrite_where_bass(t, "plain"))
            .collect::<Vec<_>>(),
    );
    let down12_page = page(
        &trees
            .iter()
            .map(|t| rewrite_where_bass(t, "down12"))
            .collect::<Vec<_>>(),
    );
    let (Ok(plain), Ok(down12), Ok(cur)) = (
        bass_notes(&plain_page, d),
        bass_notes(&down12_page, d),
        bass_notes(&cur_page, d),
    ) else {
        return format!("BASS-CHECK {w} {n}: score failed");
    };
    let diff = |a: &[(Q, Q, i32)], b: &[(Q, Q, i32)]| -> (bool, usize, usize) {
        let same = a == b;
        let a_set: BTreeSet<_> = a.iter().copied().collect();
        let b_set: BTreeSet<_> = b.iter().copied().collect();
        let changed = a_set.symmetric_difference(&b_set).count();
        let pitch_diff = a
            .iter()
            .zip(b.iter())
            .filter(|(x, y)| x.0 == y.0 && x.2 != y.2)
            .count();
        (same, changed, pitch_diff)
    };
    let (d_same, d_chg, d_p) = diff(&plain, &down12);
    let (c_same, c_chg, c_p) = diff(&plain, &cur);
    let p_min = plain.iter().map(|x| x.2).min().unwrap_or(0);
    let c_max = cur.iter().map(|x| x.2).max().unwrap_or(0);
    format!(
        "BASS-CHECK {w} {n}: plain={} (min_midi={p_min}); down12_same={d_same} (sym_diff={d_chg}, pitch_diff={d_p}); cur_same={c_same} (sym_diff={c_chg}, pitch_diff={c_p}, cur_len={}, max_midi={c_max})",
        plain.len(),
        cur.len()
    )
}

#[test]
fn worlds_b_are_told_apart_by_what_is_played_and_lose_nothing() {
    let (said, failed) = marks();
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

/// The level of every half second of a song as it comes out of the master (dB).
fn levels(p: &crate::vau::Piece) -> Vec<f64> {
    let audio = crate::pattern::measure::render(&p.score, 0.0).unwrap();
    let half = crate::pattern::lower::RATE as usize;
    let of = |c: &[f32]| c.iter().map(|x| f64::from(x * x)).sum::<f64>() / c.len() as f64;
    (audio.chunks(half).map(of))
        .map(|x| 10.0 * x.max(1e-9).log10())
        .collect()
}

/// How a song is cut off, if it is: its close is not eight seconds long, or not
/// 6 dB under the drop before it, or it is gone in less than three seconds. One
/// that has a `blow` or a held note for its last word only has to ring for two.
fn is_cut_off(heard: &[f64], close: usize, blow: bool) -> Option<String> {
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    let (drop, last) = heard.split_at(close.min(heard.len()));
    let top = mean(&drop[drop.len().saturating_sub(16)..]);
    if last.len() < 16 && !blow {
        return Some(format!("{} s of close", last.len() as f64 / 2.0));
    }
    let under = top - mean(last);
    let after = |by: f64| {
        last.iter()
            .rposition(|x| *x > top - by)
            .map_or(0, |k| k + 1)
    };
    let fall = after(25.0).saturating_sub(after(6.0)) as f64 / 2.0;
    let kept = fall >= 2.0 && (blow || under >= 6.0 && fall >= 3.0);
    (!kept).then(|| format!("{under:.1} dB under the drop, gone in {fall:.1} s"))
}

/// Whether a song ends on one last blow.
fn ends_on_a_blow(p: &crate::vau::Piece) -> bool {
    super::scenes(&p.page).last().unwrap().heat >= 0.62
}

/// No song of these is cut out of its finale, as it is heard. (Lolicore and
/// raggacore had ends on one stroke of everybody: two listeners heard a song that
/// breaks off.)
fn nobody_is_cut_out_of_a_finale(world: &str, songs: impl Iterator<Item = u64>, blow: bool) {
    let mut wrong = Vec::new();
    for n in songs {
        let p = crate::vau::styled("breakcore", world, n).unwrap();
        let last = p.score.chart.sections.last().unwrap();
        let half_seconds = 2.0 * 240.0 / p.score.chart.bpm.get();
        let close = (last.span.from().to_f64() * half_seconds).round() as usize;
        let heard = levels(&p);
        wrong.extend(is_cut_off(&heard, close, blow).map(|w| format!("{n}: {w}")));
        // Cut out of its finale it is caught, and so is a close that stays loud.
        assert!(
            is_cut_off(&heard[..close], close - 4, blow).is_some(),
            "{n}"
        );
        let mut loud = heard[..close].to_vec();
        loud.extend_from_within(close - 20..);
        assert!(is_cut_off(&loud, close, blow).is_some(), "{n}");
    }
    assert!(wrong.is_empty(), "{world}: {}", wrong.join("\n"));
}

/// (Two of its songs at least end on a blow.)
#[test]
fn neurofunk_goes_away() {
    let blows = (93_200..93_300).filter(|n| {
        let p = crate::vau::styled("breakcore", "neurofunk", *n).unwrap();
        ends_on_a_blow(&p)
    });
    let blows: Vec<u64> = blows.take(2).collect();
    assert_eq!(blows.len(), 2);
    nobody_is_cut_out_of_a_finale("neurofunk", blows.into_iter().chain(93_260..93_264), true);
}

#[test]
fn melodic_goes_away() {
    nobody_is_cut_out_of_a_finale("melodic", 93_260..93_266, false);
}

#[test]
fn mashcore_goes_away() {
    nobody_is_cut_out_of_a_finale("mashcore", 93_260..93_266, false);
}

#[test]
fn lolicore_goes_away() {
    nobody_is_cut_out_of_a_finale("lolicore", 93_260..93_266, false);
}

#[test]
fn raggacore_goes_away() {
    nobody_is_cut_out_of_a_finale("raggacore", 93_260..93_266, false);
}

/// A melodic in three is a waltz: the bass is on the first beat of its bars,
/// and seldom on the third.
#[test]
fn a_waltz_leans_on_its_first_beat() {
    let (mut waltzes, mut wrong) = (0, Vec::new());
    for n in 98600..98730 {
        let p = crate::vau::styled("breakcore", "melodic", n).unwrap();
        if !p.page.contains("(meter 3/4)") {
            continue;
        }
        waltzes += 1;
        let on = |beat: f64| {
            (p.beats.iter().filter(|b| b.who == "bass"))
                .filter(|b| matches!(b.what, crate::vau::Sound::Note(_)))
                .filter(|b| ((b.at / 0.75).fract() * 3.0 - beat).abs() < 0.1)
                .count()
        };
        let (first, third) = (on(0.0), on(2.0));
        if first < 3 * third {
            wrong.push(format!("{n}: {first} on the first, {third} on the third"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!((12..=34).contains(&waltzes), "{waltzes} of 130");
}

/// What a pad and a tune play in one bar.
#[derive(Default)]
struct Under {
    /// Where a note of the tune begins, and how high it is.
    tune: Vec<(f64, i32)>,
    pad: Vec<i32>,
}

/// Bar by bar, the pad and the tune of a song.
fn under_the_tune(p: &crate::vau::Piece, bar: f64) -> BTreeMap<i64, Under> {
    let mut by: BTreeMap<i64, Under> = BTreeMap::new();
    for b in &p.beats {
        let crate::vau::Sound::Note(x) = b.what else {
            continue;
        };
        let here = by.entry(((b.at + 0.02) / bar).floor() as i64).or_default();
        match &*b.who {
            "lead" => here.tune.push((b.at, x.round() as i32)),
            "pad" => here.pad.push(x.round() as i32),
            _ => {}
        }
    }
    by
}

/// Melodic's pad has no fifth and no seventh a half step from a note of the
/// tune that stands on the first beat or lies for half the bar; it keeps its
/// sevenths wherever they do not rub, and is never less than three voices.
#[test]
fn no_pad_of_melodic_rubs_against_the_tune() {
    let (mut bars, mut sour, mut sevenths) = (0, Vec::new(), 0);
    let mut thin = Vec::new();
    for n in 93040..93120 {
        let p = crate::vau::styled("breakcore", "melodic", n).unwrap();
        let s = song("page", &p.page, books::shelf).unwrap();
        let bar = s.meter.to_f64();
        for (k, mut here) in under_the_tune(&p, bar) {
            here.pad.sort_unstable();
            // (Where the root is there twice, the lower is under it all.)
            let twice = here.pad.len() > 1 && here.pad[1] == here.pad[0] + 12;
            let voices = &here.pad[usize::from(twice)..];
            let (&[_, _, ref upper @ ..], false) = (voices, here.tune.is_empty()) else {
                continue;
            };
            bars += 1;
            sevenths += usize::from(voices.len() == 4);
            if here.pad.len() < 3 {
                thin.push(format!("{n} bar {}", k + 1));
            }
            let (from, to) = (k as f64 * bar, (k + 1) as f64 * bar);
            let ends = here.tune.iter().skip(1).map(|t| t.0).chain([to]);
            for ((at, x), end) in here.tune.iter().zip(ends) {
                let leans = at - from < 0.03 || end - at > 0.45 * bar;
                if leans && upper.iter().any(|y| (y - x).abs() == 1) {
                    sour.push(format!("{n} bar {}: {x} over {voices:?}", k + 1));
                }
            }
        }
    }
    assert!(
        sour.is_empty(),
        "{} of {bars}: {}",
        sour.len(),
        sour.join(", ")
    );
    assert!(
        sevenths * 3 > bars * 2,
        "{sevenths} sevenths in {bars} bars"
    );
    let few = thin.len() * 50 <= bars;
    assert!(few, "{} of {bars} thin: {}", thin.len(), thin.join(", "));
}

/// The marks and a page of each world, for reporting.
#[test]
#[ignore = "a report, run by hand"]
fn worlds_b_report() {
    let (said, _) = marks();
    let mut out = said;
    for w in ["neurofunk", "raggacore"] {
        for n in [500, 501] {
            out.push(check_assault_bass(w, n));
        }
    }
    for w in MINE {
        match played(w, 500) {
            Ok(p) => out.push(format!("==== {w} 500\n{}", p.page)),
            Err(e) => out.push(format!("==== {w} 500: {e}")),
        }
    }
    panic!("{}", out.join("\n"));
}

/// What lolicore is loved for: in every song some drop has the jingle at
/// twice its pace.
#[test]
fn every_lolicore_doubles_its_pace_in_a_drop() {
    let mut never = Vec::new();
    for n in 93040..93120 {
        let p = crate::vau::styled("breakcore", "lolicore", n).unwrap();
        // (Notes of the lead in a bar, scene by scene.)
        let scenes: Vec<(bool, f64)> = (p.score.chart.sections.iter())
            .map(|s| {
                let (from, to) = (s.span.from().to_f64(), s.span.to().to_f64());
                let sung = (p.beats.iter())
                    .filter(|b| b.who == "lead" && from <= b.at && b.at < to)
                    .count();
                (s.name.starts_with("full"), sung as f64 / (to - from))
            })
            .collect();
        let plain = scenes.iter().map(|s| s.1).find(|r| *r > 0.0);
        let plain = plain.unwrap_or(f64::MAX);
        if !scenes
            .iter()
            .any(|(full, rate)| *full && *rate > 1.6 * plain)
        {
            never.push(n);
        }
    }
    assert!(never.is_empty(), "never twice as fast: {never:?}");
}
