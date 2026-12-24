//! Throwaway critic instrument for `songs/editor.vau`.
//!
//! 1. Calibrates every measure on known-good vs deliberately-broken songs.
//! 2. Evaluates 40 breakcore songs (1..=40) with `(cut-up cutting (by-round groove stomp))`
//!    and `kick-under`, `sub-under`, `band-under` vs a matched unanswered baseline.

use compose::pattern::lower::{Tapes, lower_seen};
use compose::pattern::score::{Edit, Part, Score};
use compose::vau;
use compose::vau::eval::{Eval, Here, Names, Value, World};
use compose::vau::music::{Event, Music, What};
use compose::vau::read::{At, Form, Node, page, read};
use compose::vau::tape::{self, How};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Instant;

const BAND_PLAYERS: &[&str] = &["growl", "lead", "upper", "held", "keys"];

fn word_node(w: &str) -> Node {
    Node {
        at: At {
            file: "page".into(),
            line: 1,
            col: 1,
        },
        form: Form::Word(w.into()),
    }
}

fn list_node(items: Vec<Node>) -> Node {
    Node {
        at: At {
            file: "page".into(),
            line: 1,
            col: 1,
        },
        form: Form::List(items.into()),
    }
}

/// Draw `(a-hand)` from `editor.vau` using the same seed scheme as `books::write`.
fn draw_hand(number: u64) -> Result<Node, String> {
    let mut ev = Eval::new(Box::new(vau::shelf));
    ev.book = seed::from_text("breakcore");
    ev.number = number;
    ev.song.seed = seed::mix(ev.book, number);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(vau::WORDS, &here).map_err(|f| f.to_string())?;
    ev.text("draw", "(use \"editor\")", &here)
        .map_err(|f| f.to_string())?;
    let call = read("draw", "(a-hand)").map_err(|f| f.to_string())?;
    match ev.eval(&call[0], &here).map_err(|f| f.to_string())? {
        Value::Code(c) => Ok(c),
        other => Err(format!("a-hand returned {}", other.kind())),
    }
}

/// Rewrite a generated breakcore page to use `editor.vau` on `break` (`cut-up`)
/// and optionally wrap `kick`, `sub`, and `band` with `kick-under`, `sub-under`,
/// `band-under`.
fn wire_editor(
    raw_page: &str,
    hand: &Node,
    feel: &str,
    with_answers: bool,
) -> Result<String, String> {
    let nodes = read("page", raw_page).map_err(|f| f.to_string())?;
    let mut out = Vec::new();
    let use_ed = read("page", "(use \"editor\")").map_err(|f| f.to_string())?;
    out.extend(use_ed);

    // `(phrase cutting '<hand>)`
    let quoted_hand = list_node(vec![word_node("quote"), hand.clone()]);
    out.push(list_node(vec![
        word_node("phrase"),
        word_node("cutting"),
        quoted_hand,
    ]));

    let kick_pat = match feel {
        "gallop" => "\"X--xX--xX--xX--x\"",
        _ => "\"X---X---X---X---\"",
    };
    let kick_base_node = read("page", &format!("(pulse {kick_pat} (low (low (hold 1))))"))
        .map_err(|f| f.to_string())?[0]
        .clone();
    let kick_ans_node = read(
        "page",
        &format!("(kick-under break {feel} (low (low (hold 1))))"),
    )
    .map_err(|f| f.to_string())?[0]
        .clone();
    let mut deck1_tape = (140i64, 0.3f64);
    let mut deck2_tape = (125i64, 0.5f64);
    for n in &nodes {
        if n.head() == Some("song") {
            for item in n.list().unwrap_or(&[]) {
                if item.head() == Some("players") {
                    for pl in item.list().unwrap_or(&[]) {
                        let who = pl.head().unwrap_or("");
                        if who == "break" || who == "other" {
                            for opt in pl.list().unwrap_or(&[]) {
                                if opt.head() == Some("tape") {
                                    let parts = opt.list().unwrap_or(&[]);
                                    if let (Some(b), Some(w)) = (parts.get(1), parts.get(2)) {
                                        let bs = b.to_string().parse::<i64>().unwrap_or(140);
                                        let ws = w.to_string().parse::<f64>().unwrap_or(0.3);
                                        if who == "break" {
                                            deck1_tape = (bs, ws);
                                        } else {
                                            deck2_tape = (bs, ws);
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
    let deck1 = read(
        "page",
        &format!(
            "(phrase deck1 (reel {} {:.2} groove))",
            deck1_tape.0, deck1_tape.1
        ),
    )
    .map_err(|f| f.to_string())?[0]
        .clone();
    let deck2 = read(
        "page",
        &format!(
            "(phrase deck2 (reel {} {:.2} stomp))",
            deck2_tape.0, deck2_tape.1
        ),
    )
    .map_err(|f| f.to_string())?[0]
        .clone();
    let cut_break = read("page", "(cut-up cutting (by-round deck1 deck2))")
        .map_err(|f| f.to_string())?[0]
        .clone();
    let kick_player =
        read("page", "(kick hard-kick (level 4))").map_err(|f| f.to_string())?[0].clone();

    for n in nodes {
        if n.head() != Some("song") {
            out.push(n);
            continue;
        }
        out.push(deck1.clone());
        out.push(deck2.clone());
        let items = n.list().unwrap_or(&[]);
        let mut new_song = Vec::with_capacity(items.len());
        for item in items {
            if item.head() == Some("players") {
                let mut pl = item.list().unwrap_or(&[]).to_vec();
                pl.insert(1, kick_player.clone());
                new_song.push(list_node(pl));
            } else if item.head() == Some("section") {
                let sec = item.list().unwrap_or(&[]);
                let role = sec.get(2).and_then(Node::word).unwrap_or("");
                let hot = matches!(role, "full" | "rise");
                let has_break = sec.iter().any(|c| c.head() == Some("break"));
                let mut new_sec = Vec::with_capacity(sec.len() + 1);
                for child in sec {
                    let head = child.head().unwrap_or("");
                    if head == "break" {
                        new_sec.push(list_node(vec![word_node("break"), cut_break.clone()]));
                        if hot {
                            let k = if with_answers {
                                kick_ans_node.clone()
                            } else {
                                kick_base_node.clone()
                            };
                            new_sec.push(list_node(vec![word_node("kick"), k]));
                        }
                    } else if head == "sub" && with_answers && has_break {
                        let body = child.list().unwrap_or(&[]).get(1..).unwrap_or(&[]);
                        let inner = if body.len() == 1 {
                            body[0].clone()
                        } else {
                            let mut seq = vec![word_node("seq")];
                            seq.extend_from_slice(body);
                            list_node(seq)
                        };
                        new_sec.push(list_node(vec![
                            word_node("sub"),
                            list_node(vec![word_node("sub-under"), word_node("break"), inner]),
                        ]));
                    } else if BAND_PLAYERS.contains(&head) && with_answers && has_break {
                        let body = child.list().unwrap_or(&[]).get(1..).unwrap_or(&[]);
                        let inner = if body.len() == 1 {
                            body[0].clone()
                        } else {
                            let mut seq = vec![word_node("seq")];
                            seq.extend_from_slice(body);
                            list_node(seq)
                        };
                        new_sec.push(list_node(vec![
                            word_node(head),
                            list_node(vec![word_node("band-under"), word_node("break"), inner]),
                        ]));
                    } else {
                        new_sec.push(child.clone());
                    }
                }
                new_song.push(list_node(new_sec));
            } else {
                new_song.push(item.clone());
            }
        }
        out.push(list_node(new_song));
    }
    Ok(page(&out))
}

#[derive(Clone, Debug)]
struct SecInfo {
    at: f64,
    len: f64,
    role: String,
    round: usize,
}

fn sections_of(song: &vau::play::Song) -> Vec<SecInfo> {
    let mut out = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for e in &song.music.events {
        if let What::Section { role, .. } = &e.what {
            let r = role.to_string();
            let c = counts.entry(r.clone()).or_insert(0);
            *c += 1;
            out.push(SecInfo {
                at: e.at.to_f64(),
                len: e.len.to_f64(),
                role: r,
                round: *c,
            });
        }
    }
    out
}

/// Extract the Music of a single part across the song.
fn part_music(song: &vau::play::Song, who: &str) -> Music {
    let events: Vec<Event> = song
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some(who))
        .cloned()
        .collect();
    Music {
        len: song.music.len,
        events,
        told: Vec::new(),
    }
}

/// Extract a slice of a part's events inside `[from, to)` shifted to start at 0.
fn slice_events(events: &[Event], from: f64, to: f64) -> Vec<&Event> {
    events
        .iter()
        .filter(|e| {
            let a = e.at.to_f64();
            let b = a + e.len.to_f64();
            b > from + 1e-6 && a < to - 1e-6
        })
        .collect()
}

/// Canonical bar fingerprint for `break` events in `[bar_from, bar_to)`.
fn bar_fingerprint(events: &[Event], bar_from: f64, bar_len: f64) -> String {
    let bar_to = bar_from + bar_len;
    let mut parts = Vec::new();
    for e in slice_events(events, bar_from, bar_to) {
        let a = ((e.at.to_f64() - bar_from).max(0.0) * 64.0).round() as i64;
        let b = (((e.at.to_f64() + e.len.to_f64()).min(bar_to) - bar_from) * 64.0).round() as i64;
        if let What::Read(r) = &e.what {
            let how = match r.how {
                How::Runs => "R",
                How::Brakes(_) => "B",
                How::Smears => "S",
            };
            let crush = r.crush.map_or(0, |(bits, _)| bits.round() as i32);
            let spd = (r.speed.to_f64() * 100.0).round() as i64;
            let back = if r.back { "!" } else { "" };
            let moved = (r.cue - ((a / 4) % 16)).rem_euclid(16);
            parts.push(format!(
                "{a}..{b}:{how}{back}:s{spd}:c{}:x{crush}:m{moved}",
                r.cents
            ));
        }
    }
    if parts.is_empty() {
        "SILENT".into()
    } else {
        parts.join(";")
    }
}

/// Whether `break` has an unmodified home-position downbeat at `bar_from`.
fn has_clean_downbeat(events: &[Event], bar_from: f64) -> bool {
    let beat_end = bar_from + 1.0 / 16.0;
    for e in slice_events(events, bar_from, beat_end) {
        if let What::Read(r) = &e.what {
            let ok_how = matches!(r.how, How::Runs);
            let ok_speed = (r.speed.to_f64() - 1.0).abs() < 1e-3 && !r.back;
            let ok_pitch = r.cents.abs() < 5;
            let ok_len = e.len.to_f64() >= 1.0 / 16.0 - 1e-4;
            // On beat 1, cue should align to the start of a bar (cue % 16 == 0) or
            // be a continuous read spanning across beat 1.
            let at = e.at.to_f64();
            let offset_16 = ((bar_from - at) * 16.0).round() as i64;
            let eff_cue = (r.cue + offset_16).rem_euclid(16);
            if ok_how && ok_speed && ok_pitch && ok_len && eff_cue == 0 {
                return true;
            }
        }
    }
    false
}

/// Whether a 16th cell `[t, t + 1/16)` is unmodified home-position tape.
fn is_plain_cell(events: &[Event], t: f64, bar_origin: f64) -> bool {
    let end = t + 1.0 / 16.0;
    for e in slice_events(events, t, end) {
        if let What::Read(r) = &e.what {
            if matches!(r.how, How::Runs)
                && (r.speed.to_f64() - 1.0).abs() < 1e-3
                && !r.back
                && r.cents.abs() < 5
                && r.crush.is_none()
                && e.len.to_f64() >= 1.0 / 16.0 - 1e-4
            {
                let rel_16 = ((t - bar_origin) * 16.0).round() as i64;
                let offset_16 = ((t - e.at.to_f64()) * 16.0).round() as i64;
                if (r.cue + offset_16 - rel_16).rem_euclid(16) == 0 {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Clone, Debug)]
struct ToneBuzz {
    bar: f64,
    stroke_ms: f64,
    hz: f64,
    root_hz: f64,
    cents_off: f64,
    count: usize,
    tuned: bool,
}

#[derive(Clone, Debug)]
struct FlutterIssue {
    bar: f64,
    kind: &'static str,
    cell_ms: f64,
    span_beats: f64,
}

/// Analyze rapid micro-events (`What::Read` shorter than 1/16 bar) and Score `Part::Tape`
/// `Strike` / `Gate` edits for tone-rate untuned buzz and >1-beat flutter.
fn analyze_flutter_and_buzz(
    song: &vau::play::Song,
    score: &Score,
    break_events: &[Event],
) -> (Vec<ToneBuzz>, Vec<FlutterIssue>) {
    let bpm = f64::from(song.bpm.max(1));
    let bar_ms = 4.0 * 60_000.0 / bpm;
    let beat_ms = 60_000.0 / bpm;
    let sixteenth_ms = 15_000.0 / bpm;
    // Root pitch class frequency in octave 1 (E1 = 41.2034 Hz, C1 = 32.7032 Hz).
    let root_pc = song.key.rem_euclid(12);
    let root_hz = 32.703_195_662_574_83 * 2f64.powf(f64::from(root_pc) / 12.0);
    let cents_to_root = |hz: f64| -> f64 {
        let ratio = hz / root_hz;
        let octs = ratio.log2();
        let frac = octs - octs.round();
        (frac * 1200.0).abs()
    };

    let mut buzzes = Vec::new();
    let mut flutters = Vec::new();

    // 1. Scan consecutive sub-sixteenth Read events in `break_events` (roll/stutter/again/tuned-roll).
    // Plain 16th-note tape slices (`len >= 1/16` bar) are normal playback, not micro-strokes.
    let is_micro = |e: &Event| -> bool {
        matches!(e.what, What::Read(_))
            && e.len.to_f64() > 1e-6
            && e.len.to_f64() < (1.0 / 16.0) - 1e-4
    };
    let mut i = 0;
    while i < break_events.len() {
        let len_ms = break_events[i].len.to_f64() * bar_ms;
        if is_micro(&break_events[i]) && len_ms > 0.1 && len_ms < 100.0 {
            let start_bar = break_events[i].at.to_f64();
            let mut j = i + 1;
            let mut min_ms = len_ms;
            let mut flutter_ms = if (40.0..100.0).contains(&len_ms) {
                len_ms
            } else {
                0.0
            };
            let mut fast_count = usize::from(len_ms < 40.0);
            let mut last_fast_ms = if len_ms < 40.0 { len_ms } else { 0.0 };
            while j < break_events.len() {
                let gap_ms = (break_events[j].at.to_f64()
                    - (break_events[j - 1].at.to_f64() + break_events[j - 1].len.to_f64()))
                    * bar_ms;
                let l_ms = break_events[j].len.to_f64() * bar_ms;
                if gap_ms.abs() < 2.0 && is_micro(&break_events[j]) && l_ms > 0.1 && l_ms < 100.0 {
                    min_ms = min_ms.min(l_ms);
                    if (40.0..100.0).contains(&l_ms) {
                        flutter_ms += l_ms;
                    }
                    if l_ms < 40.0 {
                        fast_count += 1;
                        last_fast_ms = l_ms;
                    }
                    j += 1;
                } else {
                    break;
                }
            }
            if fast_count >= 3 {
                let hz = 1000.0 / last_fast_ms.max(0.1);
                let cents = cents_to_root(hz);
                buzzes.push(ToneBuzz {
                    bar: start_bar,
                    stroke_ms: last_fast_ms,
                    hz,
                    root_hz,
                    cents_off: cents,
                    count: fast_count,
                    tuned: cents <= 35.0,
                });
            }
            if flutter_ms > beat_ms + 1.0 {
                flutters.push(FlutterIssue {
                    bar: start_bar,
                    kind: "strike-flutter",
                    cell_ms: min_ms,
                    span_beats: flutter_ms / beat_ms,
                });
            }
            i = j;
        } else {
            i += 1;
        }
    }

    // 2. Scan for gate-like alternating Read + short silence cells (< 100 ms per cycle)
    // lasting > 1 beat, AND also check Score Part::Tape Edit::Gate / Edit::Strike.
    let mut k = 0;
    while k + 1 < break_events.len() {
        let e0 = &break_events[k];
        let e1 = &break_events[k + 1];
        let end0 = e0.at.to_f64() + e0.len.to_f64();
        let gap = e1.at.to_f64() - end0;
        let cycle_ms = (e1.at.to_f64() - e0.at.to_f64()) * bar_ms;
        if gap > 1e-4 && cycle_ms > 1.0 && cycle_ms < 100.0 {
            let start_bar = e0.at.to_f64();
            let mut m = k + 1;
            while m + 1 < break_events.len() {
                let a = &break_events[m];
                let b = &break_events[m + 1];
                let g = b.at.to_f64() - (a.at.to_f64() + a.len.to_f64());
                let cyc = (b.at.to_f64() - a.at.to_f64()) * bar_ms;
                if g > 1e-4 && (cyc - cycle_ms).abs() < 4.0 {
                    m += 1;
                } else {
                    break;
                }
            }
            let total_ms =
                (break_events[m].at.to_f64() + break_events[m].len.to_f64() - start_bar) * bar_ms;
            if m - k >= 3 && total_ms > beat_ms + 1.0 {
                flutters.push(FlutterIssue {
                    bar: start_bar,
                    kind: "gate-flutter",
                    cell_ms: cycle_ms,
                    span_beats: total_ms / beat_ms,
                });
            }
            k = m + 1;
        } else {
            k += 1;
        }
    }

    // Also inspect Score Part::Tape directly for Edit::Gate / Edit::Strike.
    for (pname, part) in score.parts() {
        if !pname.starts_with("break") {
            continue;
        }
        if let Part::Tape { tape, .. } = part {
            for c in &tape.phrases {
                for play in &c.plays {
                    let span_16 = f64::from(play.steps) * c.step.to_f64() * 16.0;
                    let span_ms = span_16 * sixteenth_ms;
                    for ed in &play.edits {
                        if let Edit::Gate { cells, .. } = *ed {
                            let cell_ms = span_ms / f64::from(cells.max(1));
                            if cell_ms < 100.0 && span_ms > beat_ms + 1.0 {
                                flutters.push(FlutterIssue {
                                    bar: c.at.to_f64() + f64::from(play.step) * c.step.to_f64(),
                                    kind: "score-gate-flutter",
                                    cell_ms,
                                    span_beats: span_ms / beat_ms,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    (buzzes, flutters)
}

/// Extract (at_bar, len_bar, pitch_or_0, bend_or_0) for a player from `Song.music.events`.
fn player_notes(song: &vau::play::Song, who: &str) -> Vec<(f64, f64, f32, f32)> {
    let mut out = Vec::new();
    for e in &song.music.events {
        if e.part.as_deref() != Some(who) {
            continue;
        }
        if let What::Note { pitch, bend, .. } = e.what {
            out.push((e.at.to_f64(), e.len.to_f64(), pitch, bend));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.total_cmp(&b.2)));
    out
}

/// Extract Score-level placed notes `(at_bar, len_bar, vel)` for all parts owned by `who`.
fn score_placed_for(score: &Score, who: &str) -> Vec<(f64, f64, f32)> {
    let mut out = Vec::new();
    for (pname, part) in score.parts() {
        let owned = *pname == who
            || pname
                .strip_prefix(who)
                .is_some_and(|rest| rest.starts_with(' '));
        if !owned {
            continue;
        }
        match part {
            Part::Voiced { voice, .. } => {
                for (a, l, v) in voice.placed() {
                    out.push((a.to_f64(), l.to_f64(), v));
                }
            }
            Part::Guitars(g) => {
                for n in &g.notes {
                    out.push((n.at.to_f64(), n.len.to_f64(), n.v.vel.get()));
                }
            }
            Part::Pads(p) => {
                for n in &p.notes {
                    out.push((n.at.to_f64(), n.len.to_f64(), n.v.vel.get()));
                }
            }
            Part::Wobble(w) => {
                for n in &w.notes {
                    out.push((n.at.to_f64(), n.len.to_f64(), n.v.vel.get()));
                }
            }
            Part::Kit(k) => {
                for n in &k.notes {
                    out.push((n.at.to_f64(), n.len.to_f64(), n.v.vel.get()));
                }
            }
            Part::Tape { .. } => {}
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    out
}

/// Count note-level differences between answered and unanswered Score/Song tracks in `[from, to)`.
fn diff_notes(
    a_score: &[(f64, f64, f32)],
    b_score: &[(f64, f64, f32)],
    a_ev: &[(f64, f64, f32, f32)],
    b_ev: &[(f64, f64, f32, f32)],
    from: f64,
    to: f64,
) -> usize {
    let slice_s = |xs: &[(f64, f64, f32)]| -> Vec<(i64, i64)> {
        xs.iter()
            .filter(|n| n.0 >= from - 1e-4 && n.0 < to - 1e-4)
            .map(|n| ((n.0 * 1024.0).round() as i64, (n.1 * 1024.0).round() as i64))
            .collect()
    };
    let slice_e = |xs: &[(f64, f64, f32, f32)]| -> Vec<(i64, i64, i32, i32)> {
        xs.iter()
            .filter(|n| n.0 >= from - 1e-4 && n.0 < to - 1e-4)
            .map(|n| {
                (
                    (n.0 * 1024.0).round() as i64,
                    (n.1 * 1024.0).round() as i64,
                    (n.2 * 10.0).round() as i32,
                    (n.3 * 10.0).round() as i32,
                )
            })
            .collect()
    };
    let (sa, sb) = (slice_s(a_score), slice_s(b_score));
    let (ea, eb) = (slice_e(a_ev), slice_e(b_ev));
    if sa == sb && ea == eb {
        return 0;
    }
    let set_a: BTreeSet<_> = ea.iter().copied().collect();
    let set_b: BTreeSet<_> = eb.iter().copied().collect();
    let sym = set_a.symmetric_difference(&set_b).count();
    sym.max(sa.len().abs_diff(sb.len())).max(1)
}

/// Measure longest silent gap (in whole bars) inside `[from, to)` for a slice of `(at, len)` intervals.
fn max_gap(intervals: &[(f64, f64)], from: f64, to: f64) -> (f64, f64) {
    let mut spans: Vec<(f64, f64)> = intervals
        .iter()
        .filter_map(|&(a, l)| {
            let s = a.max(from);
            let e = (a + l).min(to);
            (e > s + 1e-5).then_some((s, e))
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cur = from;
    let mut best = 0.0f64;
    let mut best_at = from;
    for (s, e) in spans {
        if s - cur > best {
            best = s - cur;
            best_at = cur;
        }
        cur = cur.max(e);
    }
    if to - cur > best {
        best = to - cur;
        best_at = cur;
    }
    (best, best_at)
}

fn eval_and_score(text: &str) -> Result<(vau::play::Song, Score, f64, f64), String> {
    let t0 = Instant::now();
    let mut ev = Eval::new(Box::new(vau::shelf));
    ev.page = "page".into();
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(vau::WORDS, &words).map_err(|f| f.to_string())?;
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    ev.text("page", text, &here).map_err(|f| f.to_string())?;
    let song = std::mem::take(&mut ev.song);
    let eval_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t1 = Instant::now();
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let score_ms = t1.elapsed().as_secs_f64() * 1000.0;
    Ok((song, score, eval_ms, score_ms))
}

fn run_calibration() -> Result<(), String> {
    println!("=== PART A: CALIBRATION CONTROLS (KNOWN GOOD vs DELIBERATELY BROKEN) ===");

    // C1: Repetition — varied 4-bar tape vs identical 4x repeated stutter bar.
    let good_rep = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-good-rep (bpm 170) (key d minor) (seed 1)
  (players (break tight-kit (tape 170 0.2)))
  (section 4 full 0.8
    (break (seq (take 1 (loop deck))
                (on 3/4 1 backwards (take 1 (loop deck)))
                (on 1/2 1 (transpose 5) (take 1 (loop deck)))
                (on 3/4 1 brake (take 1 (loop deck)))))))
"#;
    let bad_rep = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-bad-rep (bpm 170) (key d minor) (seed 1)
  (players (break tight-kit (tape 170 0.2)))
  (section 4 full 0.8
    (break (loop (on 3/4 1 (roll 4 1 0) (take 1 (loop deck)))))))
"#;
    let (sg, _, _, _) = eval_and_score(good_rep)?;
    let (sb, _, _, _) = eval_and_score(bad_rep)?;
    let eg = part_music(&sg, "break").events;
    let eb = part_music(&sb, "break").events;
    let ug: BTreeSet<_> = (0..4)
        .map(|b| bar_fingerprint(&eg, b as f64, 1.0))
        .collect();
    let ub: BTreeSet<_> = (0..4)
        .map(|b| bar_fingerprint(&eb, b as f64, 1.0))
        .collect();
    println!(
        "  CAL-1 Repetition (4 bars): good unique={}/4, broken unique={}/4 -> {}",
        ug.len(),
        ub.len(),
        if ug.len() > ub.len() { "PASS" } else { "FAIL" }
    );

    // C2: Downbeat loss + 7/8 edit alignment.
    let bad_db = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-bad-db (bpm 170) (key d minor) (seed 1)
  (players (break tight-kit (tape 170 0.2)))
  (section 4 full 0.8
    (break (loop (on 0 1/4 taken-out (take 1 (loop deck)))))))
"#;
    let bad_78 = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-bad-78 (bpm 170) (key d minor) (seed 1) (meter 7/8)
  (players (break tight-kit (tape 170 0.2)))
  (section 8 full 0.8
    (break (cut-up '(ways brake brake) (loop deck)))))
"#;
    let (s_db, _, _, _) = eval_and_score(bad_db)?;
    let (s_78, _, _, _) = eval_and_score(bad_78)?;
    let e_db = part_music(&s_db, "break").events;
    let e_78 = part_music(&s_78, "break").events;
    let good_lost = (0..4)
        .filter(|&b| !has_clean_downbeat(&eg, b as f64))
        .count();
    let bad_lost = (0..4)
        .filter(|&b| !has_clean_downbeat(&e_db, b as f64))
        .count();
    // Check where brakes end on 7/8: a 7/8-aware editor ends a brake on k * 7/8 (14 sixteenths);
    // a 4/4-hardcoded editor ends it on k * 1.0 (16 sixteenths).
    let brake_ends_78: Vec<f64> = e_78
        .iter()
        .filter(|e| matches!(&e.what, What::Read(r) if matches!(r.how, How::Brakes(_))))
        .map(|e| e.at.to_f64() + e.len.to_f64())
        .collect();
    let off_78_barline = brake_ends_78
        .iter()
        .filter(|&&end| {
            let s16 = (end * 16.0).round() as i64;
            s16 % 14 != 0
        })
        .count();
    println!(
        "  CAL-2 Downbeat & 7/8: good lost={good_lost}/4, broken-db lost={bad_lost}/4, 7/8 brake ends off-7/8-barline={off_78_barline}/{} -> {}",
        brake_ends_78.len(),
        if good_lost == 0 && bad_lost == 4 && off_78_barline > 0 {
            "PASS"
        } else {
            "FAIL"
        }
    );

    // C3: Flutter & pitch-rate buzz — 1-beat 16th fill at 160 BPM vs 16-stroke buzz at 190 BPM + 2-beat 16-cell gate.
    let good_fl = r#"
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-good-fl (bpm 160) (key d minor) (seed 1)
  (players (break tight-kit (tape 160 0.2)))
  (section 2 full 0.8
    (break (on 3/4 1 (roll 4 1 0) (take 2 (loop deck))))))
"#;
    let bad_fl = r#"
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-bad-fl (bpm 190) (key d minor) (seed 1)
  (players (break tight-kit (tape 190 0.2)))
  (section 2 full 0.8
    (break (seq (on 3/4 1 (roll 16 1 0) (take 1 (loop deck)))
                (on 1/2 1 (gate 16 1/2) (take 1 (loop deck)))))))
"#;
    let (sfg, scfg, _, _) = eval_and_score(good_fl)?;
    let (sfb, scfb, _, _) = eval_and_score(bad_fl)?;
    let (bg, fg) = analyze_flutter_and_buzz(&sfg, &scfg, &part_music(&sfg, "break").events);
    let (bb, fb) = analyze_flutter_and_buzz(&sfb, &scfb, &part_music(&sfb, "break").events);
    let untuned_g = bg.iter().filter(|x| !x.tuned).count();
    let untuned_b = bb.iter().filter(|x| !x.tuned).count();
    println!(
        "  CAL-3 Buzz & Flutter: good(untuned_buzz={untuned_g}, flutter={}) vs broken(untuned_buzz={untuned_b}, flutter={}) -> {}",
        fg.len(),
        fb.len(),
        if untuned_g == 0 && fg.is_empty() && untuned_b > 0 && !fb.is_empty() {
            "PASS"
        } else {
            "FAIL"
        }
    );

    // C4 & C5: Answer effectiveness & sub silence — brake present vs no brake/barrage.
    let with_brake = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-ans-hit (bpm 170) (key d minor) (seed 1)
  (players (break tight-kit (tape 170 0.2)) (held pad (level 0)))
  (section 2 full 0.8
    (break (seq (take 1 (loop deck)) (on 1/2 1 brake (take 1 (loop deck)))))
    (held (band-under break (loop (hold 1))))))
"#;
    let with_brake_plain =
        with_brake.replace("(band-under break (loop (hold 1)))", "(loop (hold 1))");
    let no_brake = r#"
(use "editor")
(phrase groove (grid (kick "X---x---X-------") (snare "----X-------X---")))
(phrase deck (reel 140 0.3 groove))
(song cal-ans-noop (bpm 170) (key d minor) (seed 1)
  (players (break tight-kit (tape 170 0.2)) (held pad (level 0)))
  (section 2 full 0.8
    (break (seq (take 1 (loop deck)) (on 3/4 1 backwards (take 1 (loop deck)))))
    (held (band-under break (loop (hold 1))))))
"#;
    let no_brake_plain = no_brake.replace("(band-under break (loop (hold 1)))", "(loop (hold 1))");
    let (sa1, sca1, _, _) = eval_and_score(with_brake)?;
    let (sb1, scb1, _, _) = eval_and_score(&with_brake_plain)?;
    let (sa2, sca2, _, _) = eval_and_score(no_brake)?;
    let (sb2, scb2, _, _) = eval_and_score(&no_brake_plain)?;
    let d_hit = diff_notes(
        &score_placed_for(&sca1, "held"),
        &score_placed_for(&scb1, "held"),
        &player_notes(&sa1, "held"),
        &player_notes(&sb1, "held"),
        0.0,
        2.0,
    );
    let d_noop = diff_notes(
        &score_placed_for(&sca2, "held"),
        &score_placed_for(&scb2, "held"),
        &player_notes(&sa2, "held"),
        &player_notes(&sb2, "held"),
        0.0,
        2.0,
    );
    println!(
        "  CAL-4/5 Answer Score Diff: with-brake diff={d_hit}, no-brake/barrage diff={d_noop} -> {}",
        if d_hit > 0 && d_noop == 0 {
            "PASS"
        } else {
            "FAIL"
        }
    );

    // C6: Step readability — short step vs cut-up step length.
    let max_step_simple = sfg
        .music
        .told
        .iter()
        .filter_map(|t| t.wrote.as_ref().map(|(_, w)| w.len()))
        .max()
        .unwrap_or(0);
    let max_step_cutup = s_78
        .music
        .told
        .iter()
        .filter_map(|t| t.wrote.as_ref().map(|(_, w)| w.len()))
        .max()
        .unwrap_or(0);
    println!(
        "  CAL-6 Step Readability: simple max_step={max_step_simple} chars, cut-up max_step={max_step_cutup} chars -> {}",
        if max_step_cutup > max_step_simple {
            "PASS"
        } else {
            "FAIL"
        }
    );
    Ok(())
}

fn main() -> Result<(), String> {
    run_calibration()?;

    println!("\n=== PART B: 40 BREAKCORE SONGS WITH editor.vau ===");
    const N: u64 = 40;
    let feels = ["four", "gallop", "layer"];

    // Aggregate metrics across 40 songs
    let mut meter_7_8_songs = Vec::new();
    let mut trunc_7_8_sections = 0usize;
    let mut trunc_7_8_examples = Vec::new();
    let mut total_7_8_bars = 0usize;
    let mut lost_7_8_downbeats = 0usize;
    let mut total_4_4_bars = 0usize;
    let mut lost_4_4_downbeats = 0usize;
    let mut worst_consec_lost_db_44: (usize, u64, f64, String) = (0, 0, 0.0, String::new());
    let mut worst_consec_lost_db_78: (usize, u64, f64, String) = (0, 0, 0.0, String::new());
    let mut worst_edited_stretch: (f64, f64, u64, f64, String) = (0.0, 0.0, 0, 0.0, String::new());

    // Repetition counters
    let mut rise_last_bars: BTreeMap<String, usize> = BTreeMap::new();
    let mut rise_penult_bars: BTreeMap<String, usize> = BTreeMap::new();
    let mut close_last3: BTreeMap<String, usize> = BTreeMap::new();
    let mut open_sigs: BTreeMap<String, usize> = BTreeMap::new();
    let mut full_16_exact_half_repeats = 0usize;
    let mut full_16_total = 0usize;
    let mut full_bar3_eq_bar1 = 0usize;
    let mut full_bar3_total = 0usize;
    let mut full_bar7_eq_bar5 = 0usize;
    let mut full_bar7_total = 0usize;
    let mut mid_song_by_round_finale_triggers = 0usize;
    let mut all_bar_fps: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_full_bars = 0usize;
    let mut edit_kind_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut edit_kind_songs: BTreeMap<&'static str, usize> = BTreeMap::new();

    // Flutter & Buzz
    let mut total_buzz_untuned = 0usize;
    let mut total_buzz_tuned = 0usize;
    let mut songs_with_untuned_buzz = 0usize;
    let mut worst_buzzes: Vec<(u64, u32, ToneBuzz)> = Vec::new();
    let mut total_strike_flutter = 0usize;
    let mut total_gate_flutter = 0usize;
    let mut songs_with_flutter = 0usize;
    let mut worst_flutters: Vec<(u64, u32, FlutterIssue)> = Vec::new();

    // Silence, Kick, Sub
    let mut break_gaps_ge_2beats: Vec<(u64, f64, f64, f64, String)> = Vec::new();
    let mut sub_max_gap_overall: (f64, f64, u64, f64, String) = (0.0, 0.0, 0, 0.0, String::new());
    let mut sub_gaps_ge_1bar = 0usize;
    let mut sub_dur_plain_total = 0.0f64;
    let mut sub_dur_ans_total = 0.0f64;
    let mut sub_erased_in_gate = 0.0f64;
    let mut sub_bend_out_of_scale = 0usize;
    let mut sub_bend_total = 0usize;
    let mut sub_pitched_diff_sections = 0usize;
    let mut sub_pitched_total_sections = 0usize;

    let mut kick_beat1_by_feel: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut kick_rapid_lt75ms = 0usize;
    let mut kick_climb_runs = 0usize;
    let mut kick_climb_unresolved_4th = 0usize;
    let mut kick_climb_pinned_oct = 0usize;
    let mut kick_climb_out_of_scale = 0usize;
    let mut kick_climb_out_examples: Vec<(u64, f64, String)> = Vec::new();
    let mut kick_muted_during_gate = 0usize;

    // Answer effectiveness (Score diffs)
    let mut band_sec_total = 0usize;
    let mut band_sec_zero_diff = 0usize;
    let mut band_songs_zero_diff = 0usize;
    let mut band_notes_total = 0usize;
    let mut band_notes_changed = 0usize;
    let mut sub_sec_total = 0usize;
    let mut sub_sec_zero_diff = 0usize;
    let mut kick_sec_total = 0usize;
    let mut kick_sec_zero_diff = 0usize;
    let mut band_zero_diff_song_list = Vec::new();

    // Timing & Readability
    let mut eval_times = Vec::new();
    let mut score_times = Vec::new();
    let mut lower_times = Vec::new();
    let mut worst_eval: (f64, u64) = (0.0, 0);
    let mut max_step_chars: (usize, u64, String) = (0, 0, String::new());
    let mut step_counts = Vec::new();
    let mut total_step_chars_per_song = Vec::new();
    let mut page_lines_per_song = Vec::new();
    let mut sample_step_preview = String::new();
    let mut sample_where_preview = String::new();

    let mut tapes = Tapes::default();

    for n in 1..=N {
        let feel = feels[(n as usize - 1) % feels.len()];
        let raw = vau::page("breakcore", n)?;
        let hand = draw_hand(n)?;
        let ans_page = wire_editor(&raw, &hand, feel, true)?;
        let plain_page = wire_editor(&raw, &hand, feel, false)?;

        let (song, score, ev_ms, sc_ms) = match eval_and_score(&ans_page) {
            Ok(x) => x,
            Err(e) => {
                println!("  SONG {n} FAILED (answered): {e}");
                continue;
            }
        };
        let (song_p, score_p, _, _) = match eval_and_score(&plain_page) {
            Ok(x) => x,
            Err(e) => {
                println!("  SONG {n} FAILED (unanswered): {e}");
                continue;
            }
        };

        eval_times.push(ev_ms);
        score_times.push(sc_ms);
        if ev_ms + sc_ms > worst_eval.0 {
            worst_eval = (ev_ms + sc_ms, n);
        }
        if n <= 10 {
            let tl = Instant::now();
            let _ = lower_seen(&score, None, &mut tapes).map_err(|e| format!("{e}"))?;
            lower_times.push((n, tl.elapsed().as_secs_f64() * 1000.0));
        }

        page_lines_per_song.push(ans_page.lines().count());
        let wrote_steps: Vec<&str> = song
            .music
            .told
            .iter()
            .filter_map(|t| t.wrote.as_ref().map(|(_, w)| &**w))
            .collect();
        step_counts.push(wrote_steps.len());
        let sum_chars: usize = wrote_steps.iter().map(|s| s.len()).sum();
        total_step_chars_per_song.push(sum_chars);
        for w in &wrote_steps {
            if w.len() > max_step_chars.0 {
                max_step_chars = (w.len(), n, w.chars().take(180).collect());
            }
            if sample_step_preview.is_empty() && w.starts_with("(seq ") && w.len() > 200 {
                sample_step_preview =
                    format!("song {n} ({} chars): {}", w.len(), &w[..w.len().min(260)]);
            }
            if sample_where_preview.is_empty() && w.starts_with("(where ") {
                sample_where_preview =
                    format!("song {n} ({} chars): {}", w.len(), &w[..w.len().min(260)]);
            }
        }

        let meter = song.meter.to_f64();
        let is_78 = (meter - 0.875).abs() < 1e-4;
        if is_78 {
            meter_7_8_songs.push(n);
        }
        let secs = sections_of(&song);
        let bpm = f64::from(song.bpm.max(1));
        let bar_secs = 4.0 * 60.0 / bpm;
        let brk_music = part_music(&song, "break");
        let brk = &brk_music.events;

        // Edit kind presence across song via vau::tape::edits
        for &kind in &[
            "brake",
            "roll",
            "stutter",
            "smear",
            "backwards",
            "pitched",
            "crush",
            "moved",
            "hole",
        ] {
            if let Ok(pat) = tape::edits(kind, &brk_music) {
                let starts = pat.chars().filter(|&c| c == 'x').count();
                *edit_kind_counts.entry(kind).or_insert(0) += starts;
                if starts > 0 {
                    *edit_kind_songs.entry(kind).or_insert(0) += 1;
                }
            }
        }

        // Flutter & buzz
        let (buzzes, flutters) = analyze_flutter_and_buzz(&song, &score, brk);
        let mut song_had_untuned = false;
        for bz in buzzes {
            if bz.tuned {
                total_buzz_tuned += 1;
            } else {
                total_buzz_untuned += 1;
                song_had_untuned = true;
                worst_buzzes.push((n, song.bpm, bz));
            }
        }
        if song_had_untuned {
            songs_with_untuned_buzz += 1;
        }
        if !flutters.is_empty() {
            songs_with_flutter += 1;
        }
        for fl in flutters {
            if fl.kind == "strike-flutter" {
                total_strike_flutter += 1;
            } else {
                total_gate_flutter += 1;
            }
            worst_flutters.push((n, song.bpm, fl));
        }

        // Check `by-round` mid-song finale triggers
        let last_full_idx = secs.iter().rposition(|s| s.role == "full");
        for (si, s) in secs.iter().enumerate() {
            if s.role == "full" && s.round > 2 && Some(si) != last_full_idx {
                let next_role = secs.get(si + 1).map_or("nothing", |x| x.role.as_str());
                if !matches!(next_role, "full" | "rise") {
                    mid_song_by_round_finale_triggers += 1;
                }
            }
        }

        // Section-by-section analysis of `break`
        let mut consec_lost = 0usize;
        let mut consec_start = 0.0f64;
        for (si, s) in secs.iter().enumerate() {
            let sec_brk = slice_events(brk, s.at, s.at + s.len);
            if sec_brk.is_empty() {
                consec_lost = 0;
                continue;
            }
            let sec_spans: Vec<(f64, f64)> = sec_brk
                .iter()
                .map(|e| (e.at.to_f64(), e.len.to_f64()))
                .collect();
            let (bgap, bgap_at) = max_gap(&sec_spans, s.at, s.at + s.len);
            if bgap >= 0.5 - 1e-4 {
                break_gaps_ge_2beats.push((n, bgap_at, bgap, bgap * bar_secs, s.role.clone()));
            }
            if is_78 {
                let frac = s.len - s.len.floor();
                if frac > 0.1 {
                    let tail_has_brk = sec_brk
                        .iter()
                        .any(|e| e.at.to_f64() + e.len.to_f64() > s.at + s.len.floor() + 0.05);
                    if !tail_has_brk {
                        trunc_7_8_sections += 1;
                        if trunc_7_8_examples.len() < 6 {
                            trunc_7_8_examples.push(format!(
                                "song {n} sec {si} ({}) at {:.2} len={:.2}w -> silent last {:.2}w",
                                s.role, s.at, s.len, frac
                            ));
                        }
                    }
                }
            }

            // Downbeat loss & edited stretch across musical bars in this section
            let n_real_bars = (s.len / meter).round().max(1.0) as usize;
            for b in 0..n_real_bars {
                let bt = s.at + b as f64 * meter;
                let ok = has_clean_downbeat(brk, bt);
                if is_78 {
                    total_7_8_bars += 1;
                    if !ok {
                        lost_7_8_downbeats += 1;
                    }
                } else {
                    total_4_4_bars += 1;
                    if !ok {
                        lost_4_4_downbeats += 1;
                    }
                }
                if !ok {
                    if consec_lost == 0 {
                        consec_start = bt;
                    }
                    consec_lost += 1;
                    if is_78 && consec_lost > worst_consec_lost_db_78.0 {
                        worst_consec_lost_db_78 = (consec_lost, n, consec_start, s.role.clone());
                    } else if !is_78 && consec_lost > worst_consec_lost_db_44.0 {
                        worst_consec_lost_db_44 = (consec_lost, n, consec_start, s.role.clone());
                    }
                } else {
                    consec_lost = 0;
                }
            }

            // Longest unbroken edited (non-plain) stretch inside section
            let cells = (s.len * 16.0).round() as usize;
            let mut cur_ed = 0usize;
            let mut cur_ed_at = s.at;
            for c in 0..cells {
                let t = s.at + c as f64 / 16.0;
                let bar_origin = s.at + ((t - s.at) / meter).floor() * meter;
                if !is_plain_cell(brk, t, bar_origin) {
                    if cur_ed == 0 {
                        cur_ed_at = t;
                    }
                    cur_ed += 1;
                    let beats = cur_ed as f64 / 4.0;
                    if beats > worst_edited_stretch.0 {
                        worst_edited_stretch =
                            (beats, beats * 60.0 / bpm, n, cur_ed_at, s.role.clone());
                    }
                } else {
                    cur_ed = 0;
                }
            }

            // Structural repetition fingerprints (on 4/4 whole bars)
            let w_bars = s.len.floor() as usize;
            if s.role == "rise" && w_bars >= 2 {
                let last_fp = bar_fingerprint(brk, s.at + (w_bars - 1) as f64, 1.0);
                let pen_fp = bar_fingerprint(brk, s.at + (w_bars - 2) as f64, 1.0);
                *rise_last_bars.entry(last_fp).or_insert(0) += 1;
                *rise_penult_bars.entry(pen_fp).or_insert(0) += 1;
            }
            if s.role == "close" && si + 1 == secs.len() && w_bars >= 3 {
                let sig = (w_bars - 3..w_bars)
                    .map(|k| bar_fingerprint(brk, s.at + k as f64, 1.0))
                    .collect::<Vec<_>>()
                    .join(" || ");
                *close_last3.entry(sig).or_insert(0) += 1;
            }
            if s.role == "open" && w_bars >= 1 {
                let sig = bar_fingerprint(brk, s.at, 1.0);
                *open_sigs.entry(sig).or_insert(0) += 1;
            }
            if s.role == "full" && !is_78 {
                let fps: Vec<String> = (0..w_bars)
                    .map(|k| bar_fingerprint(brk, s.at + k as f64, 1.0))
                    .collect();
                for fp in &fps {
                    *all_bar_fps.entry(fp.clone()).or_insert(0) += 1;
                    total_full_bars += 1;
                }
                if w_bars >= 4 {
                    full_bar3_total += 1;
                    if fps[2] == fps[0] {
                        full_bar3_eq_bar1 += 1;
                    }
                }
                if w_bars >= 8 {
                    full_bar7_total += 1;
                    if fps[6] == fps[4] {
                        full_bar7_eq_bar5 += 1;
                    }
                }
                if w_bars >= 16 {
                    full_16_total += 1;
                    if (0..7).all(|k| fps[k] == fps[k + 8]) {
                        full_16_exact_half_repeats += 1;
                    }
                }
            }
        }

        // Sub, Kick, and Band answer effectiveness + musicality checks
        let sub_a = player_notes(&song, "sub");
        let sub_b = player_notes(&song_p, "sub");
        let sub_sc_a = score_placed_for(&score, "sub");
        let sub_sc_b = score_placed_for(&score_p, "sub");
        let kick_a = player_notes(&song, "kick");
        let kick_b = player_notes(&song_p, "kick");
        let kick_sc_a = score_placed_for(&score, "kick");
        let kick_sc_b = score_placed_for(&score_p, "kick");

        let scale_bits = song.mode.pitch_classes(song.key);

        // Identify gate spans (short alternating Read + silence) on `break`
        let mut gate_spans: Vec<(f64, f64)> = Vec::new();
        {
            let mut k = 0;
            while k + 1 < brk.len() {
                let end0 = brk[k].at.to_f64() + brk[k].len.to_f64();
                let gap = brk[k + 1].at.to_f64() - end0;
                let cyc = brk[k + 1].at.to_f64() - brk[k].at.to_f64();
                if gap > 1e-4 && cyc > 0.0 && cyc <= 1.0 / 8.0 + 1e-4 {
                    let g0 = brk[k].at.to_f64();
                    let mut m = k + 1;
                    while m + 1 < brk.len() {
                        let g = brk[m + 1].at.to_f64() - (brk[m].at.to_f64() + brk[m].len.to_f64());
                        let c2 = brk[m + 1].at.to_f64() - brk[m].at.to_f64();
                        if g > 1e-4 && (c2 - cyc).abs() < 0.01 {
                            m += 1;
                        } else {
                            break;
                        }
                    }
                    if m - k >= 3 {
                        gate_spans.push((g0, brk[m].at.to_f64() + brk[m].len.to_f64()));
                    }
                    k = m + 1;
                } else {
                    k += 1;
                }
            }
        }
        let in_gate = |t: f64| {
            gate_spans
                .iter()
                .any(|&(a, b)| t >= a - 1e-4 && t < b + 1e-4)
        };

        // Sub duration & bend analysis
        for &(a, l, pitch, bend) in &sub_a {
            sub_dur_ans_total += l;
            if bend.abs() > 0.1 {
                sub_bend_total += 1;
                let target_pc = (pitch + bend).round() as i32;
                if (scale_bits & (1 << target_pc.rem_euclid(12))) == 0 {
                    sub_bend_out_of_scale += 1;
                }
            }
            let _ = a;
        }
        for &(a, l, _, _) in &sub_b {
            sub_dur_plain_total += l;
            if in_gate(a) {
                let covered: f64 = sub_a
                    .iter()
                    .map(|&(sa, sl, _, _)| (sa + sl).min(a + l) - sa.max(a))
                    .filter(|&ov| ov > 0.0)
                    .sum();
                if covered + 1e-4 < l {
                    sub_erased_in_gate += l - covered;
                }
            }
        }

        // Kick rapid-hit & climb analysis
        for w in kick_a.windows(2) {
            let dt_ms = (w[1].0 - w[0].0) * bar_secs * 1000.0;
            if dt_ms > 0.5 && dt_ms < 75.0 {
                kick_rapid_lt75ms += 1;
            }
        }
        // Detect `ed-climbing` runs on kick: consecutive 16th kicks where pitch rises by +5/+7/+12
        {
            let mut idx = 0;
            while idx < kick_a.len() {
                if idx + 3 < kick_a.len()
                    && (kick_a[idx + 1].0 - kick_a[idx].0 - 1.0 / 16.0).abs() < 1e-3
                    && (kick_a[idx + 2].2 - kick_a[idx].2 - 5.0).abs() < 0.2
                {
                    let base_p = kick_a[idx].2;
                    let start_t = kick_a[idx].0;
                    let mut end = idx + 1;
                    while end < kick_a.len()
                        && (kick_a[end].0 - kick_a[end - 1].0 - 1.0 / 16.0).abs() < 1e-3
                        && kick_a[end].2 >= base_p - 0.1
                    {
                        end += 1;
                    }
                    let run_len = end - idx;
                    kick_climb_runs += 1;
                    let last_up = (kick_a[end - 1].2 - base_p).round() as i32;
                    if last_up == 5 {
                        kick_climb_unresolved_4th += 1;
                    }
                    let pinned = kick_a[idx..end]
                        .iter()
                        .filter(|x| (x.2 - base_p - 12.0).abs() < 0.2)
                        .count();
                    if pinned >= 4 {
                        kick_climb_pinned_oct += 1;
                    }
                    let mut had_out = false;
                    for x in &kick_a[idx..end] {
                        let pc = x.2.round() as i32;
                        if (scale_bits & (1 << pc.rem_euclid(12))) == 0 {
                            had_out = true;
                        }
                    }
                    if had_out {
                        kick_climb_out_of_scale += 1;
                        if kick_climb_out_examples.len() < 5 {
                            kick_climb_out_examples.push((
                                n,
                                start_t,
                                format!("{:?} len={run_len} last_up=+{last_up}", song.mode),
                            ));
                        }
                    }
                    idx = end;
                } else {
                    idx += 1;
                }
            }
        }
        // Check kick muted during gates
        for &(ka, _, _, _) in &kick_b {
            if in_gate(ka) && !kick_a.iter().any(|&(a, _, _, _)| (a - ka).abs() < 1e-3) {
                kick_muted_during_gate += 1;
            }
        }

        // Per-section answer diffs & sub/kick checks
        let mut song_band_diff = 0usize;
        for s in &secs {
            let has_brk = !slice_events(brk, s.at, s.at + s.len).is_empty();
            if !has_brk {
                continue;
            }

            // Sub gap & diff
            let sub_in_sec_b: Vec<_> = sub_b
                .iter()
                .filter(|n| n.0 >= s.at - 1e-4 && n.0 < s.at + s.len - 1e-4)
                .collect();
            if !sub_in_sec_b.is_empty() {
                sub_sec_total += 1;
                let d = diff_notes(&sub_sc_a, &sub_sc_b, &sub_a, &sub_b, s.at, s.at + s.len);
                if d == 0 {
                    sub_sec_zero_diff += 1;
                }
                let spans: Vec<(f64, f64)> = sub_a.iter().map(|&(a, l, _, _)| (a, l)).collect();
                let (sgap, sgap_at) = max_gap(&spans, s.at, s.at + s.len);
                if sgap >= 1.0 - 1e-4 {
                    sub_gaps_ge_1bar += 1;
                }
                if sgap > sub_max_gap_overall.0 {
                    sub_max_gap_overall = (sgap, sgap * bar_secs, n, sgap_at, s.role.clone());
                }
                // Check whether `pitched` edits exist in this section
                let has_pitched = slice_events(brk, s.at, s.at + s.len)
                    .iter()
                    .any(|e| matches!(&e.what, What::Read(r) if r.cents.abs() > 5));
                if has_pitched {
                    sub_pitched_total_sections += 1;
                    if d > 0 {
                        sub_pitched_diff_sections += 1;
                    }
                }
            }

            // Kick beat-1 anchor & diff in full/rise
            if matches!(s.role.as_str(), "full" | "rise") {
                kick_sec_total += 1;
                let d = diff_notes(&kick_sc_a, &kick_sc_b, &kick_a, &kick_b, s.at, s.at + s.len);
                if d == 0 {
                    kick_sec_zero_diff += 1;
                }
                if s.role == "full" {
                    let nb = (s.len / meter).round().max(1.0) as usize;
                    let entry = kick_beat1_by_feel.entry(feel).or_insert((0, 0));
                    for b in 0..nb {
                        let bt = s.at + b as f64 * meter;
                        entry.1 += 1;
                        if kick_a.iter().any(|&(a, _, _, _)| (a - bt).abs() < 0.02) {
                            entry.0 += 1;
                        }
                    }
                }
            }

            // Band-under diffs across growl/lead/upper/held/keys
            for &who in BAND_PLAYERS {
                let pa = player_notes(&song, who);
                let pb = player_notes(&song_p, who);
                let in_sec_b = pb
                    .iter()
                    .filter(|n| n.0 >= s.at - 1e-4 && n.0 < s.at + s.len - 1e-4)
                    .count();
                if in_sec_b == 0 {
                    continue;
                }
                let sca = score_placed_for(&score, who);
                let scb = score_placed_for(&score_p, who);
                let d = diff_notes(&sca, &scb, &pa, &pb, s.at, s.at + s.len);
                band_sec_total += 1;
                band_notes_total += in_sec_b;
                band_notes_changed += d;
                if d == 0 {
                    band_sec_zero_diff += 1;
                } else {
                    song_band_diff += d;
                }
            }
        }
        if song_band_diff == 0 {
            band_songs_zero_diff += 1;
            band_zero_diff_song_list.push(n);
        }
    }

    // Print comprehensive report
    println!("\n--- 1. REPETITION & TEMPLATE LOCK (40 songs) ---");
    let top_of = |m: &BTreeMap<String, usize>| -> (usize, usize, usize) {
        let total: usize = m.values().sum();
        let unique = m.len();
        let top = m.values().copied().max().unwrap_or(0);
        (total, unique, top)
    };
    let (rt, ru, rtop) = top_of(&rise_last_bars);
    let (pt, pu, ptop) = top_of(&rise_penult_bars);
    let (ct, cu, ctop) = top_of(&close_last3);
    let (ot, ou, otop) = top_of(&open_sigs);
    println!(
        "  rise final bar (tightening landing): {rt} total, {ru} unique, most common={rtop} ({:.1}%)",
        100.0 * rtop as f64 / rt.max(1) as f64
    );
    println!(
        "  rise penultimate bar (tightening before): {pt} total, {pu} unique, most common={ptop} ({:.1}%)",
        100.0 * ptop as f64 / pt.max(1) as f64
    );
    println!(
        "  close final 3 bars (unwinding): {ct} total, {cu} unique, most common={ctop} ({:.1}%)",
        100.0 * ctop as f64 / ct.max(1) as f64
    );
    println!(
        "  open section bar 1 (teasing): {ot} total, {ou} unique, most common={otop} ({:.1}%)",
        100.0 * otop as f64 / ot.max(1) as f64
    );
    println!(
        "  full 4/4 bar 3 == bar 1 (p=2 == p=0): {full_bar3_eq_bar1}/{full_bar3_total} ({:.1}%)",
        100.0 * full_bar3_eq_bar1 as f64 / full_bar3_total.max(1) as f64
    );
    println!(
        "  full 4/4 bar 7 == bar 5 (p=6 == p=4): {full_bar7_eq_bar5}/{full_bar7_total} ({:.1}%)",
        100.0 * full_bar7_eq_bar5 as f64 / full_bar7_total.max(1) as f64
    );
    println!(
        "  full 16-bar sections where bars 9..15 == bars 1..7: {full_16_exact_half_repeats}/{full_16_total}"
    );
    println!(
        "  all full 4/4 bars: {total_full_bars} total, {} unique fingerprints",
        all_bar_fps.len()
    );
    println!(
        "  by-round mid-song `finale` misfires (round>2 full followed by cool, not last full): {mid_song_by_round_finale_triggers}"
    );
    println!("  edit kind totals (songs/40):");
    for (k, v) in &edit_kind_counts {
        println!(
            "    {k:10}: {v:5} spans across {:2}/40 songs",
            edit_kind_songs.get(k).copied().unwrap_or(0)
        );
    }

    println!("\n--- 2. DOWNBEAT, 7/8 METER & GROOVE CONTINUITY ---");
    println!(
        "  7/8 songs in 1..=40: {} ({:?})",
        meter_7_8_songs.len(),
        meter_7_8_songs
    );
    println!("  7/8 truncated sections (floor drops last 0.5w): {trunc_7_8_sections}");
    for ex in &trunc_7_8_examples {
        println!("    {ex}");
    }
    println!(
        "  4/4 lost downbeats: {lost_4_4_downbeats}/{total_4_4_bars} ({:.1}%), worst consecutive={} bars (song {} bar {:.2} {})",
        100.0 * lost_4_4_downbeats as f64 / total_4_4_bars.max(1) as f64,
        worst_consec_lost_db_44.0,
        worst_consec_lost_db_44.1,
        worst_consec_lost_db_44.2,
        worst_consec_lost_db_44.3
    );
    println!(
        "  7/8 lost downbeats: {lost_7_8_downbeats}/{total_7_8_bars} ({:.1}%), worst consecutive={} bars (song {} bar {:.2} {})",
        100.0 * lost_7_8_downbeats as f64 / total_7_8_bars.max(1) as f64,
        worst_consec_lost_db_78.0,
        worst_consec_lost_db_78.1,
        worst_consec_lost_db_78.2,
        worst_consec_lost_db_78.3
    );
    println!(
        "  longest continuous edited (non-plain) stretch: {:.2} beats ({:.2} s) in song {} at bar {:.2} ({})",
        worst_edited_stretch.0,
        worst_edited_stretch.1,
        worst_edited_stretch.2,
        worst_edited_stretch.3,
        worst_edited_stretch.4
    );

    println!("\n--- 3. FLUTTER & PITCH-RATE BUZZ ---");
    println!(
        "  tone-rate strokes (<40ms, >=3 consecutive): untuned={total_buzz_untuned} (in {songs_with_untuned_buzz}/40 songs), tuned-to-root={total_buzz_tuned}"
    );
    worst_buzzes.sort_by(|a, b| a.2.stroke_ms.total_cmp(&b.2.stroke_ms));
    for (sn, bpm, bz) in worst_buzzes.iter().take(6) {
        println!(
            "    song {sn:2} ({bpm} bpm) bar {:.2}: {:.1} ms ({:.1} Hz, root={:.1} Hz, {:.0}c off, {} strokes)",
            bz.bar, bz.stroke_ms, bz.hz, bz.root_hz, bz.cents_off, bz.count
        );
    }
    println!(
        "  flutter violations (>1 beat): strike-flutter={total_strike_flutter}, gate-flutter={total_gate_flutter} (in {songs_with_flutter}/40 songs)"
    );
    worst_flutters.sort_by(|a, b| b.2.span_beats.total_cmp(&a.2.span_beats));
    for (sn, bpm, fl) in worst_flutters.iter().take(6) {
        println!(
            "    song {sn:2} ({bpm} bpm) bar {:.2}: {} cell={:.1} ms span={:.2} beats",
            fl.bar, fl.kind, fl.cell_ms, fl.span_beats
        );
    }

    println!("\n--- 4. SILENCE, KICK & SUB COHERENCE ---");
    break_gaps_ge_2beats.sort_by(|a, b| b.2.total_cmp(&a.2));
    println!(
        "  break silent gaps >= 2 beats: {} total",
        break_gaps_ge_2beats.len()
    );
    for (sn, at, g, gs, role) in break_gaps_ge_2beats.iter().take(6) {
        println!("    song {sn:2} bar {at:.2} ({role}): gap={g:.2} bars ({gs:.2} s)");
    }
    println!(
        "  sub silent gaps >= 1 bar (in active sub sections): {sub_gaps_ge_1bar}; worst={:.2} bars ({:.2} s) in song {} bar {:.2} ({})",
        sub_max_gap_overall.0,
        sub_max_gap_overall.1,
        sub_max_gap_overall.2,
        sub_max_gap_overall.3,
        sub_max_gap_overall.4
    );
    println!(
        "  sub duration: plain={sub_dur_plain_total:.1}b -> answered={sub_dur_ans_total:.1}b (erased={:.1}%, of which inside gate={sub_erased_in_gate:.2}b)",
        100.0 * (sub_dur_plain_total - sub_dur_ans_total) / sub_dur_plain_total.max(1e-6)
    );
    println!(
        "  sub bend -2: {sub_bend_total} bent notes, {sub_bend_out_of_scale} bend out of scale ({:.1}%)",
        100.0 * sub_bend_out_of_scale as f64 / sub_bend_total.max(1) as f64
    );
    println!("  kick beat-1 anchor rate in full sections by feel:");
    for (feel, (hits, tot)) in &kick_beat1_by_feel {
        println!(
            "    {feel:6}: {hits}/{tot} ({:.1}%)",
            100.0 * *hits as f64 / (*tot).max(1) as f64
        );
    }
    println!(
        "  kick rapid hits (<75 ms apart): {kick_rapid_lt75ms}; muted during gate: {kick_muted_during_gate}"
    );
    println!(
        "  kick ed-climbing runs: {kick_climb_runs} total, unresolved on +5 (4th)={kick_climb_unresolved_4th}, pinned at +12 (>=4 sixteenths)={kick_climb_pinned_oct}, out-of-scale={kick_climb_out_of_scale}"
    );
    for (sn, at, desc) in &kick_climb_out_examples {
        println!("    out-of-scale climb: song {sn:2} bar {at:.2} {desc}");
    }

    println!("\n--- 5. ANSWER EFFECTIVENESS (SCORE DIFF: ANSWERED vs UNANSWERED) ---");
    println!(
        "  band-under: {band_sec_zero_diff}/{band_sec_total} active player-sections ({:.1}%) had ZERO Score diff; {band_songs_zero_diff}/40 songs had ZERO band-under diff anywhere ({band_zero_diff_song_list:?}); changed notes={band_notes_changed}/{band_notes_total} ({:.2}%)",
        100.0 * band_sec_zero_diff as f64 / band_sec_total.max(1) as f64,
        100.0 * band_notes_changed as f64 / band_notes_total.max(1) as f64
    );
    println!(
        "  sub-under:  {sub_sec_zero_diff}/{sub_sec_total} active sub sections ({:.1}%) had ZERO Score diff; sections with pitched edits where sub differed={sub_pitched_diff_sections}/{sub_pitched_total_sections}",
        100.0 * sub_sec_zero_diff as f64 / sub_sec_total.max(1) as f64
    );
    println!(
        "  kick-under: {kick_sec_zero_diff}/{kick_sec_total} active kick sections ({:.1}%) had ZERO Score diff",
        100.0 * kick_sec_zero_diff as f64 / kick_sec_total.max(1) as f64
    );

    println!("\n--- 6. TIMING & PAGE / LIVING-STEP READABILITY ---");
    eval_times.sort_by(|a, b| a.total_cmp(b));
    score_times.sort_by(|a, b| a.total_cmp(b));
    let med = |xs: &[f64]| xs.get(xs.len() / 2).copied().unwrap_or(0.0);
    let p95 = |xs: &[f64]| xs.get((xs.len() * 95) / 100).copied().unwrap_or(0.0);
    let max_f = |xs: &[f64]| xs.last().copied().unwrap_or(0.0);
    println!(
        "  eval ms:  median={:.1}, p95={:.1}, max={:.1}; play::score ms: median={:.1}, p95={:.1}, max={:.1}; worst combined={:.1} ms (song {})",
        med(&eval_times),
        p95(&eval_times),
        max_f(&eval_times),
        med(&score_times),
        p95(&score_times),
        max_f(&score_times),
        worst_eval.0,
        worst_eval.1
    );
    let lower_summary: Vec<String> = lower_times
        .iter()
        .map(|(n, ms)| format!("s{n}={ms:.0}ms"))
        .collect();
    println!("  lower_seen (songs 1..=10): {}", lower_summary.join(", "));
    let med_u = |xs: &mut Vec<usize>| {
        xs.sort();
        (xs[xs.len() / 2], *xs.last().unwrap_or(&0))
    };
    let (pl_m, pl_x) = med_u(&mut page_lines_per_song);
    let (sc_m, sc_x) = med_u(&mut step_counts);
    let (tc_m, tc_x) = med_u(&mut total_step_chars_per_song);
    println!("  page lines: median={pl_m}, max={pl_x}");
    println!(
        "  living Step::wrote count/song: median={sc_m}, max={sc_x}; total Step chars/song: median={tc_m}, max={tc_x}"
    );
    println!(
        "  single longest Step::wrote: {} chars (song {}): {}",
        max_step_chars.0, max_step_chars.1, max_step_chars.2
    );
    if !sample_step_preview.is_empty() {
        println!("  sample cut-up step: {sample_step_preview}");
    }
    if !sample_where_preview.is_empty() {
        println!("  sample where step:  {sample_where_preview}");
    }

    println!(
        "
--- 7. FORENSIC DEEP DIVES ---"
    );
    // 7a. Inspect 8-bar silence cases: was `break` ALREADY out in raw song or did `editor.vau` silence it?
    for &(sn, target_bar) in &[
        (17u64, 24.0f64),
        (15, 32.0),
        (36, 32.0),
        (36, 8.0),
        (19, 21.0),
    ] {
        let raw = vau::page("breakcore", sn)?;
        let hand = draw_hand(sn)?;
        let feel = feels[(sn as usize - 1) % feels.len()];
        let ans = wire_editor(&raw, &hand, feel, true)?;
        let (s_raw, _, _, _) = eval_and_score(&raw)?;
        let (s_ans, _, _, _) = eval_and_score(&ans)?;
        let raw_brk = slice_events(
            &part_music(&s_raw, "break").events,
            target_bar,
            target_bar + 8.0,
        );
        let ans_brk = slice_events(
            &part_music(&s_ans, "break").events,
            target_bar,
            target_bar + 8.0,
        );
        let raw_sub = slice_events(
            &part_music(&s_raw, "sub").events,
            target_bar,
            target_bar + 8.0,
        );
        let ans_sub = slice_events(
            &part_music(&s_ans, "sub").events,
            target_bar,
            target_bar + 8.0,
        );
        let raw_spans: Vec<(f64, f64)> = raw_brk
            .iter()
            .map(|e| (e.at.to_f64(), e.len.to_f64()))
            .collect();
        let ans_spans: Vec<(f64, f64)> = ans_brk
            .iter()
            .map(|e| (e.at.to_f64(), e.len.to_f64()))
            .collect();
        let (rg, _) = max_gap(&raw_spans, target_bar, target_bar + 8.0);
        let (ag, _) = max_gap(&ans_spans, target_bar, target_bar + 8.0);
        let rsub_spans: Vec<(f64, f64)> = raw_sub
            .iter()
            .map(|e| (e.at.to_f64(), e.len.to_f64()))
            .collect();
        let asub_spans: Vec<(f64, f64)> = ans_sub
            .iter()
            .map(|e| (e.at.to_f64(), e.len.to_f64()))
            .collect();
        let (rsg, _) = max_gap(&rsub_spans, target_bar, target_bar + 8.0);
        let (asg, _) = max_gap(&asub_spans, target_bar, target_bar + 8.0);
        // Find section header in raw around target_bar
        let sec = sections_of(&s_ans)
            .into_iter()
            .find(|x| target_bar >= x.at - 1e-4 && target_bar < x.at + x.len - 1e-4);
        println!(
            "  SILENCE CHECK song {sn:2} bar {target_bar:.1} ({:?}): raw_brk_ev={} (gap={rg:.2}b) vs ans_brk_ev={} (gap={ag:.2}b) | raw_sub_ev={} (gap={rsg:.2}b) vs ans_sub_ev={} (gap={asg:.2}b)",
            sec.as_ref().map(|x| (&x.role, x.at, x.len, x.round)),
            raw_brk.len(),
            ans_brk.len(),
            raw_sub.len(),
            ans_sub.len()
        );
    }

    // 7b. Inspect worst untuned buzzes (exact micro-stroke Read events + bpm/key/chord)
    for &(sn, target_bar) in &[(7u64, 11.0f64), (26, 38.0), (26, 44.0), (29, 4.0)] {
        let raw = vau::page("breakcore", sn)?;
        let hand = draw_hand(sn)?;
        let feel = feels[(sn as usize - 1) % feels.len()];
        let ans = wire_editor(&raw, &hand, feel, true)?;
        let (s_ans, _, _, _) = eval_and_score(&ans)?;
        let bpm = f64::from(s_ans.bpm);
        let bar_ms = 4.0 * 60_000.0 / bpm;
        let brk = part_music(&s_ans, "break").events;
        let micro: Vec<_> = slice_events(&brk, target_bar, target_bar + 1.0)
            .into_iter()
            .filter(|e| e.len.to_f64() < 1.0 / 16.0 - 1e-4)
            .collect();
        let sample: Vec<String> = micro
            .iter()
            .take(8)
            .map(|e| {
                let lms = e.len.to_f64() * bar_ms;
                let cents = match &e.what {
                    What::Read(r) => r.cents,
                    _ => 0,
                };
                format!("{:.3}({:.1}ms,c{cents})", e.at.to_f64(), lms)
            })
            .collect();
        let tail: Vec<String> = micro
            .iter()
            .rev()
            .take(4)
            .rev()
            .map(|e| format!("{:.3}({:.1}ms)", e.at.to_f64(), e.len.to_f64() * bar_ms))
            .collect();
        println!(
            "  BUZZ CHECK song {sn:2} (bpm={}, key={}, mode={:?}) bar {target_bar:.1}: {} micro-events, head=[{}], tail=[{}]",
            s_ans.bpm,
            s_ans.key,
            s_ans.mode,
            micro.len(),
            sample.join(", "),
            tail.join(", ")
        );
    }

    // 7c. 7/8 edit barline alignment across all 6 7/8 songs
    let mut brk78_ends_total = 0usize;
    let mut brk78_ends_on_16 = 0usize;
    let mut brk78_ends_on_14 = 0usize;
    let mut brk78_ends_off_14 = 0usize;
    for &sn in &meter_7_8_songs {
        let raw = vau::page("breakcore", sn)?;
        let hand = draw_hand(sn)?;
        let feel = feels[(sn as usize - 1) % feels.len()];
        let ans = wire_editor(&raw, &hand, feel, true)?;
        let (s_ans, _, _, _) = eval_and_score(&ans)?;
        let brk = part_music(&s_ans, "break").events;
        for e in &brk {
            if let What::Read(r) = &e.what {
                if matches!(r.how, How::Brakes(_)) {
                    let end16 = ((e.at.to_f64() + e.len.to_f64()) * 16.0).round() as i64;
                    brk78_ends_total += 1;
                    if end16 % 16 == 0 {
                        brk78_ends_on_16 += 1;
                    }
                    if end16 % 14 == 0 {
                        brk78_ends_on_14 += 1;
                    } else {
                        brk78_ends_off_14 += 1;
                    }
                }
            }
        }
    }
    println!(
        "  7/8 BRAKE END ALIGNMENT ({} songs): {brk78_ends_total} brakes; on 4/4 (mod 16==0)={brk78_ends_on_16}, on 7/8 (mod 14==0)={brk78_ends_on_14}, OFF 7/8 barline={brk78_ends_off_14}",
        meter_7_8_songs.len()
    );

    // 7d. Check `handing` ed-longer growth across rounds & `sub-under` isolated pitched-only restrike
    let mut hot_handover_returns = 0usize;
    let mut hot_handover_unchanged = 0usize;
    for sn in 1..=N {
        let raw = vau::page("breakcore", sn)?;
        let hand = draw_hand(sn)?;
        let feel = feels[(sn as usize - 1) % feels.len()];
        let ans = wire_editor(&raw, &hand, feel, true)?;
        let (s_ans, _, _, _) = eval_and_score(&ans)?;
        let secs = sections_of(&s_ans);
        let brk = part_music(&s_ans, "break").events;
        let mut by_pair: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for (si, s) in secs.iter().enumerate() {
            if matches!(s.role.as_str(), "full" | "rise") && s.len >= 1.0 {
                let next_role = secs
                    .get(si + 1)
                    .map_or("nothing".into(), |x| x.role.clone());
                let last_bar_at = s.at + s.len.floor() - 1.0;
                let fp = bar_fingerprint(&brk, last_bar_at, 1.0);
                by_pair
                    .entry((s.role.clone(), next_role))
                    .or_default()
                    .push(fp);
            }
        }
        for (_, fps) in by_pair {
            for w in fps.windows(2) {
                hot_handover_returns += 1;
                if w[0] == w[1] {
                    hot_handover_unchanged += 1;
                }
            }
        }
    }
    println!(
        "  HOT HANDOVER RETURNS (same role->next): {hot_handover_unchanged}/{hot_handover_returns} ({:.1}%) bit-for-bit identical on return",
        100.0 * hot_handover_unchanged as f64 / hot_handover_returns.max(1) as f64
    );

    Ok(())
}
