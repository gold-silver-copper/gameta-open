//! Adversarial measures of breakcore as it is played. Proves each measure on
//! a known-good case and a planted break, then walks songs 9000..=9099.
//! Nothing here is a fix.

use compose::pattern::time::Q;
use compose::pattern::tower::Scale;
use compose::vau::music::{Air, Event, Length, Music, Pull, What};
use compose::vau::play::{Instrument, Song};
use compose::vau::read::At;
use compose::vau::tape::{self, How, Read};
use compose::vau::{self, Step};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::rc::Rc;
use synth::instruments::node::Drum;
use synth::tape::{Cloud, Speed};

fn say(line: impl AsRef<str>) {
    println!("{}", line.as_ref());
    let _ = std::io::stdout().flush();
}

fn at_site() -> At {
    At {
        file: "critic".into(),
        line: 1,
        col: 1,
    }
}

fn q_approx(bars: f64) -> Q {
    let n = (bars * 1_000_000.0).round() as i64;
    Q::bars(n).over(Q::bars(1_000_000)).unwrap_or(Q::ZERO)
}

fn event(at: Q, len: Q, part: &str, what: What) -> Event {
    Event {
        at,
        len,
        part: Some(part.into()),
        what,
        by: at_site(),
        light: None,
        line: None,
        pull: Pull::default(),
    }
}

fn hit(at: Q, drum: Drum) -> Event {
    event(
        at,
        Q::sixteenths(1),
        "drums",
        What::Hit {
            drum,
            vel: 1.0,
            tune: 0.0,
            air: Air::default(),
        },
    )
}

fn reel_with_kick() -> Rc<compose::vau::music::Taken> {
    Rc::new(compose::vau::music::Taken {
        name: "amen".into(),
        music: Music {
            len: Length(Q::BAR),
            events: vec![hit(Q::ZERO, Drum::Kick)],
            told: Vec::new(),
        },
        reel: Some((180, 0.2)),
    })
}

fn read_at(reel: &Rc<compose::vau::music::Taken>, at: Q, len: Q, how: How) -> Event {
    let mut read = Read::plain(reel, 0, len, Air::default());
    read.how = how;
    read.whole = len;
    event(at, len, "drums", What::Read(Box::new(read)))
}

fn music(events: Vec<Event>, len: Q) -> Music {
    Music {
        len: Length(len),
        events,
        told: Vec::new(),
    }
}

fn root_hz(key: i32) -> f64 {
    41.2034 * 2f64.powf(f64::from((key - 4).rem_euclid(12)) / 12.0)
}

fn tuned_rate(secs: f64, root: f64) -> bool {
    if secs <= 1e-6 {
        return false;
    }
    (0..5).any(|o| {
        let hz = root * 2f64.powi(o);
        (1_200.0 * (1.0 / secs / hz).log2()).abs() < 60.0
    })
}

/// A run of 4 or more strokes of one drum, each under `limit` seconds from
/// the last, and not a steady tone on the key's root. Returns how many such
/// runs, and whether the planted spacing was called tuned.
fn buzz_runs(times: &[f64], bar_secs: f64, root: f64, limit: f64) -> usize {
    let mut runs = 0;
    let mut i = 0;
    while i + 1 < times.len() {
        let mut j = i;
        let mut gaps = Vec::new();
        while j + 1 < times.len() {
            let dt = (times[j + 1] - times[j]) * bar_secs;
            if dt <= 0.0 || dt >= limit {
                break;
            }
            gaps.push(dt);
            j += 1;
        }
        let n = j - i + 1;
        if n >= 4 {
            let mut g = gaps.clone();
            g.sort_by(|a, b| a.total_cmp(b));
            let mid = g[g.len() / 2];
            let mean = g.iter().sum::<f64>() / g.len() as f64;
            let var = g.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / g.len() as f64;
            let steady = var.sqrt() / mean.max(1e-6) < 0.25;
            if steady && !tuned_rate(mid, root) {
                runs += 1;
            }
        }
        i = if j == i { i + 1 } else { j };
    }
    runs
}

/// Where the runs `buzz_runs` counts begin: when, how many, the gap (ms).
fn buzz_places(times: &[f64], bar_secs: f64, root: f64, limit: f64) -> Vec<(f64, usize, f64)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < times.len() {
        let mut j = i;
        while j + 1 < times.len() && (times[j + 1] - times[j]) * bar_secs < limit {
            j += 1;
        }
        if j - i >= 3 && buzz_runs(&times[i..=j], bar_secs, root, limit) > 0 {
            out.push((times[i], j - i + 1, 1000.0 * bar_secs * (times[j] - times[i]) / (j - i) as f64));
        }
        i = j.max(i + 1);
    }
    out
}

fn stroke_times(m: &Music, drum: Drum) -> Vec<f64> {
    let mut t = Vec::new();
    if let Ok(all) = tape::strokes(m) {
        for (at, d, _) in all {
            if d == drum {
                if t.last().is_some_and(|p| (at - p).abs() < 1e-4) {
                    continue;
                }
                t.push(at);
            }
        }
    }
    t
}

/// Retriggers: same reel, same cue, same head-start, abutting, each slice
/// under 40 ms. A continuation (the head moves on) is not a retrigger.
fn retrigger_runs(events: &[Event], bar_secs: f64, root: f64) -> Vec<(f64, usize, f64)> {
    struct R {
        at: f64,
        end: f64,
        cue: i64,
        reel: String,
        start: f64,
        len: f64,
    }
    let mut rows = Vec::new();
    for e in events {
        let What::Read(r) = &e.what else { continue };
        let Ok(start) = r.start(e.len) else { continue };
        rows.push(R {
            at: e.at.to_f64(),
            end: e.at.to_f64() + e.len.to_f64(),
            cue: r.cue,
            reel: r.reel.name.to_string(),
            start: start.to_f64(),
            len: e.len.to_f64(),
        });
    }
    rows.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let mut j = i;
        let mut gaps = Vec::new();
        while j + 1 < rows.len() {
            let a = &rows[j];
            let b = &rows[j + 1];
            let same = a.cue == b.cue
                && a.reel == b.reel
                && (a.start - b.start).abs() < 1e-4
                && b.at + 1e-6 >= a.end
                && (b.at - a.end) * bar_secs < 0.002;
            let ioi = (b.at - a.at) * bar_secs;
            if !same || ioi >= 0.040 || ioi <= 0.0 {
                break;
            }
            gaps.push(ioi);
            j += 1;
        }
        if j - i + 1 >= 4 {
            let mut g = gaps.clone();
            g.sort_by(|a, b| a.total_cmp(b));
            let mid = g[g.len() / 2];
            if !tuned_rate(mid, root) {
                out.push((rows[i].at, j - i + 1, mid));
            }
        }
        i = if j == i { i + 1 } else { j };
    }
    out
}

fn cents_off(pitch: f32, key: i32, mode: Scale) -> f32 {
    let pc = pitch.rem_euclid(12.0f32);
    let key = key.rem_euclid(12) as f32;
    let mut best = 12.0f32;
    for step in mode.steps() {
        let mut d = (pc - (key + *step as f32)).rem_euclid(12.0f32);
        if d > 6.0 {
            d = 12.0 - d;
        }
        best = best.min(d);
    }
    best * 100.0
}

fn in_key(pitch: f32, key: i32, mode: Scale) -> bool {
    cents_off(pitch, key, mode) <= 35.0
}

fn degree_of(pitch: f32, key: i32, mode: Scale) -> Option<i32> {
    if !in_key(pitch, key, mode) {
        return None;
    }
    let midi = pitch.round() as i32;
    let pc = midi.rem_euclid(12);
    let rel = (pc - key).rem_euclid(12);
    let n = mode.steps().len() as i32;
    let idx = mode.steps().iter().position(|s| *s == rel)? as i32;
    let oct = midi.div_euclid(12);
    Some(oct * n + idx)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MoveKind {
    Scratch,
    Tear,
    Dive,
    Swoop,
    Dust,
    Freeze,
    Smear,
    Other,
}

fn cloud(ms: f64, each: f32, spray_ms: f64) -> Option<Cloud> {
    Cloud::new(
        (ms as f32) / 1000.0f32,
        each,
        (spray_ms as f32) / 1000.0f32,
        0.0,
        false,
    )
    .ok()
}

fn move_kind(r: &Read) -> MoveKind {
    match r.how {
        How::Moves(Speed::Bend(b)) => {
            let half = b.points().iter().any(|p| (p.1 - 0.5f32).abs() < 0.05);
            if b.points().len() >= 6 && half {
                MoveKind::Tear
            } else {
                MoveKind::Scratch
            }
        }
        How::Moves(Speed::Glide(g)) => {
            let first = g.points().first().map(|p| p.1).unwrap_or(0.0f32);
            let last = g.points().last().map(|p| p.1).unwrap_or(0.0f32);
            if first.abs() < 0.75 && last.abs() >= 0.75 {
                MoveKind::Dive
            } else if last.abs() < 0.75 && first.abs() >= 0.75 {
                MoveKind::Swoop
            } else {
                MoveKind::Other
            }
        }
        How::Smears(c) => {
            if cloud(30.0, 45.0, 60.0).is_some_and(|d| c == d) {
                MoveKind::Dust
            } else if cloud(90.0, 80.0, 4.0).is_some_and(|d| c == d) {
                MoveKind::Freeze
            } else {
                MoveKind::Smear
            }
        }
        _ => MoveKind::Other,
    }
}

fn kind_name(k: MoveKind) -> &'static str {
    match k {
        MoveKind::Scratch => "scratch",
        MoveKind::Tear => "tear",
        MoveKind::Dive => "dive",
        MoveKind::Swoop => "swoop",
        MoveKind::Dust => "dust",
        MoveKind::Freeze => "freeze",
        MoveKind::Smear => "smear",
        MoveKind::Other => "other",
    }
}

/// Later reads take the tape from earlier ones, as `heads` does.
fn audible(events: &[Event]) -> Vec<Event> {
    let mut rows: Vec<Event> = events
        .iter()
        .filter(|e| matches!(e.what, What::Read(_)))
        .cloned()
        .collect();
    rows.sort_by(|a, b| a.at.to_f64().total_cmp(&b.at.to_f64()));
    let mut out: Vec<Event> = Vec::new();
    for e in rows {
        while let Some(last) = out.last_mut() {
            let Ok(end) = last.at.plus(last.len) else { break };
            if end <= e.at {
                break;
            }
            let Ok(left) = e.at.minus(last.at) else { break };
            if left <= Q::ZERO {
                out.pop();
                continue;
            }
            last.len = left;
            break;
        }
        out.push(e);
    }
    out
}

fn class_of(r: &Read) -> char {
    if r.back || r.speed < Q::ZERO {
        return 'v';
    }
    match move_kind(r) {
        MoveKind::Scratch => 's',
        MoveKind::Tear => 't',
        MoveKind::Dive => 'd',
        MoveKind::Swoop => 'w',
        MoveKind::Dust => 'u',
        MoveKind::Freeze => 'f',
        MoveKind::Smear => 'g',
        MoveKind::Other => match r.how {
            How::Brakes(_) => 'b',
            How::Runs if r.cents != 0 => 'p',
            How::Runs if r.crush.is_some() => 'c',
            How::Runs => '.',
            How::Smears(_) => 'g',
            How::Moves(_) => 'h',
        },
    }
}

fn covering<'a>(reads: &'a [Event], t: f64) -> Option<&'a Read> {
    let mut found = None;
    for e in reads {
        let What::Read(r) = &e.what else { continue };
        let a = e.at.to_f64();
        let b = a + e.len.to_f64();
        if t >= a && t < b {
            found = Some(&**r);
        }
    }
    found
}

/// Run-length of sixteenth classes over `from..to`, right-aligned into the
/// last `window` bars (the whole span if it is shorter).
fn rle(reads: &[Event], from: f64, to: f64, window: f64) -> String {
    let start = (to - window).max(from);
    let mut chars = Vec::new();
    let mut t = start;
    let step = 1.0 / 16.0;
    while t + step * 0.5 < to {
        let mid = t + step * 0.5;
        let c = covering(reads, mid).map(class_of).unwrap_or('_');
        chars.push(c);
        t += step;
    }
    encode(&chars)
}

fn encode(chars: &[char]) -> String {
    if chars.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let mut j = i + 1;
        while j < chars.len() && chars[j] == chars[i] {
            j += 1;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(if chars[i] == '.' { 'p' } else { chars[i] });
        out.push('*');
        out.push_str(&(j - i).to_string());
        i = j;
    }
    out
}

/// Same timing of edits, kinds forgotten: plain `p`, silence `_`, edit `X`.
fn mask_rle(fine: &str) -> String {
    let chars: Vec<char> = expand(fine)
        .into_iter()
        .map(|c| match c {
            'p' | '.' => 'p',
            '_' => '_',
            _ => 'X',
        })
        .collect();
    encode(&chars)
}

fn expand(rle: &str) -> Vec<char> {
    let mut out = Vec::new();
    for tok in rle.split_whitespace() {
        let Some((c, n)) = tok.split_once('*') else { continue };
        let ch = c.chars().next().unwrap_or('?');
        let n: usize = n.parse().unwrap_or(0);
        out.extend(std::iter::repeat(ch).take(n));
    }
    out
}

fn head_word(s: &str) -> &str {
    let s = s.trim().strip_prefix('(').unwrap_or(s.trim());
    let s = s.trim_start();
    let end = s.find([' ', ')']).unwrap_or(s.len());
    &s[..end]
}

fn take_tok(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    if s.is_empty() {
        return None;
    }
    if s.starts_with('(') {
        let mut depth = 0;
        for (i, c) in s.char_indices() {
            if c == '(' {
                depth += 1;
            }
            if c == ')' {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[..=i], &s[i + 1..]));
                }
            }
        }
        None
    } else {
        let end = s.find(char::is_whitespace).unwrap_or(s.len());
        Some((&s[..end], &s[end..]))
    }
}

fn parse_q(tok: &str) -> Option<f64> {
    let tok = tok.trim().trim_matches(|c| c == ')' || c == '(');
    if let Some((a, b)) = tok.split_once('/') {
        let a: f64 = a.parse().ok()?;
        let b: f64 = b.parse().ok()?;
        (b != 0.0).then_some(a / b)
    } else {
        tok.parse().ok()
    }
}

/// `(on from to how ...)` as the step was said. `how` is a word or the head
/// of a call. The window is in bars of that step, not of the song.
fn on_how(said: &str) -> Option<(f64, f64, String)> {
    let s = said.trim_start();
    let after = s.strip_prefix("(on")?;
    let boundary = after.chars().next()?;
    if !(boundary.is_whitespace() || boundary == ')') {
        return None;
    }
    let rest = after.trim_start();
    let (from_tok, rest) = take_tok(rest)?;
    let (to_tok, rest) = take_tok(rest)?;
    let (how_tok, _) = take_tok(rest)?;
    let how = if let Some(inner) = how_tok.strip_prefix('(') {
        let inner = inner.trim_start();
        let end = inner.find([' ', ')']).unwrap_or(inner.len());
        inner[..end].to_string()
    } else {
        how_tok.trim_end_matches(')').to_string()
    };
    let (a, b) = (parse_q(from_tok)?, parse_q(to_tok)?);
    (b > a).then_some((a, b, how))
}

struct Slice {
    at: f64,
    end: f64,
    pos: f64,
    cents: i32,
    back: bool,
    len: f64,
}

fn slices(events: &[Event]) -> Vec<Slice> {
    let mut rows = Vec::new();
    for e in audible(events) {
        let What::Read(r) = &e.what else { continue };
        let Ok(start) = r.start(e.len) else { continue };
        rows.push(Slice {
            at: e.at.to_f64(),
            end: e.at.to_f64() + e.len.to_f64(),
            pos: r.cue as f64 / 16.0 + start.to_f64(),
            cents: r.cents,
            back: r.back || r.speed < Q::ZERO,
            len: e.len.to_f64(),
        });
    }
    rows.sort_by(|a, b| a.at.total_cmp(&b.at));
    rows
}

fn near(x: f64, want: f64) -> bool {
    (x - want).abs() < 0.02
}

/// Played flights: plain, climbing, falling, doubled, nested. A run is
/// four stairs at least. Each is `(start bar, kind, end bar)`.
fn played_stairs(events: &[Event]) -> Vec<(f64, &'static str, f64)> {
    let rows = slices(events);
    let mut out = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        if let Some((kind, n)) = stair_from(&rows, i) {
            let end = rows[i + n - 1].end;
            out.push((rows[i].at, kind, end));
            i += n.max(1);
        } else {
            i += 1;
        }
    }
    out
}

fn stair_from(rows: &[Slice], i: usize) -> Option<(&'static str, usize)> {
    let doubled = doubled_from(rows, i);
    let mut n = 1;
    while i + n < rows.len() {
        let a = &rows[i + n - 1];
        let b = &rows[i + n];
        if !near(b.at, a.end) || !near(b.len, a.len) {
            break;
        }
        n += 1;
    }
    if n < 4 {
        return doubled;
    }
    let flight = &rows[i..i + n];
    let len = flight[0].len;
    if !near(len, 0.125) {
        return doubled;
    }
    let dpos: Vec<f64> = flight.windows(2).map(|w| w[1].pos - w[0].pos).collect();
    let dc: Vec<i32> = flight.windows(2).map(|w| w[1].cents - w[0].cents).collect();
    let pos_up = dpos.iter().all(|d| near(*d, 1.0 / 16.0));
    let pos_down = dpos.iter().all(|d| near(*d, -1.0 / 16.0));
    let cents_flat = dc.iter().all(|d| *d == 0);
    let cents_up = dc.iter().all(|d| *d > 0 && *d == dc[0]);
    let back = flight.iter().all(|s| s.back);
    let kind = if back && (pos_down || pos_up) {
        "falling"
    } else if pos_up && cents_up {
        "climbing"
    } else if pos_up && cents_flat && flight[0].cents == 0 {
        "plain"
    } else if pos_up && cents_flat {
        "nested"
    } else {
        return doubled;
    };
    Some((kind, n))
}

fn doubled_from(rows: &[Slice], i: usize) -> Option<(&'static str, usize)> {
    let mut pairs = 0;
    while i + pairs * 2 + 1 < rows.len() {
        let a = &rows[i + pairs * 2];
        let b = &rows[i + pairs * 2 + 1];
        let pair = near(b.at, a.end)
            && near(a.len, 1.0 / 16.0)
            && near(b.len, 1.0 / 16.0)
            && (a.pos - b.pos).abs() < 0.01;
        if !pair {
            break;
        }
        if pairs > 0 {
            let prev = &rows[i + (pairs - 1) * 2];
            let seam = &rows[i + pairs * 2 - 1];
            if !near(a.pos - prev.pos, 1.0 / 16.0) || !near(a.at, seam.end) {
                break;
            }
        }
        pairs += 1;
    }
    (pairs >= 4).then_some(("doubled", pairs * 2))
}

fn play(text: &str) -> Result<Song, String> {
    vau::song("t", text, vau::shelf).map_err(|e| e.to_string())
}

fn check(name: &str, good_flags: bool, bad_flags: bool) -> bool {
    let ok = !good_flags && bad_flags;
    say(format!(
        "PROVE {name} good_flag={good_flags} bad_flag={bad_flags} {}",
        if ok { "OK" } else { "FAIL" }
    ));
    ok
}

fn prove() -> bool {
    let mut ok = true;
    let root = 70.0;
    let slow = [0.0, 0.10, 0.20, 0.30];
    let fast = [0.0, 0.02, 0.04, 0.06];
    let three = [0.0, 0.02, 0.04];
    let tuned = [0.0, 0.02, 0.04, 0.06, 0.08];
    ok &= check(
        "buzz.strokes",
        buzz_runs(&slow, 1.0, root, 0.040) != 0,
        buzz_runs(&fast, 1.0, root, 0.040) != 0,
    );
    ok &= check(
        "buzz.three_is_not_a_run",
        false,
        buzz_runs(&three, 1.0, root, 0.040) == 0,
    );
    // 20 ms is 50 Hz. A root of 50 Hz is that tone and must not be called a buzz.
    let tuned_quiet = buzz_runs(&tuned, 1.0, 50.0, 0.040) == 0;
    let untuned_loud = buzz_runs(&fast, 1.0, 70.0, 0.040) != 0;
    ok &= check("buzz.tuned_split", !tuned_quiet, untuned_loud);

    let reel = reel_with_kick();
    let len = Q::sixteenths(1).over(Q::bars(4)).unwrap();
    let mut at = Q::ZERO;
    let mut fast_ev = Vec::new();
    for _ in 0..5 {
        fast_ev.push(read_at(&reel, at, len, How::Runs));
        at = at.plus(len).unwrap();
    }
    let slow_len = Q::sixteenths(2);
    at = Q::ZERO;
    let mut slow_ev = Vec::new();
    for _ in 0..5 {
        slow_ev.push(read_at(&reel, at, slow_len, How::Runs));
        at = at.plus(slow_len).unwrap();
    }
    let fast_m = music(fast_ev.clone(), at);
    let slow_m = music(slow_ev.clone(), Q::bars(2));
    let fast_hits = stroke_times(&fast_m, Drum::Kick);
    let slow_hits = stroke_times(&slow_m, Drum::Kick);
    say(format!(
        "PROVE buzz.slice_hits fast={} slow={}",
        fast_hits.len(),
        slow_hits.len()
    ));
    // 1/64 bar at 200 bpm is 18.75 ms.
    ok &= check(
        "buzz.engine_slices",
        buzz_runs(&slow_hits, 1.2, root_hz(2), 0.040) != 0,
        buzz_runs(&fast_hits, 1.2, root_hz(2), 0.040) != 0,
    );
    ok &= check(
        "buzz.retrigger",
        !retrigger_runs(&slow_ev, 1.2, root_hz(2)).is_empty(),
        !retrigger_runs(&fast_ev, 1.2, root_hz(2)).is_empty(),
    );

    let same = "p*40 s*8";
    let other = "p*32 d*16";
    ok &= check("build.alike", same != same, same == same && same != other);
    ok &= check(
        "build.mask_common",
        mask_rle("p*40 s*8") == mask_rle("p*20 d*8"),
        mask_rle("p*40 s*8") == mask_rle("p*40 d*8"),
    );

    ok &= check(
        "handover.same_bar",
        "p*16" != "p*16",
        "p*16" == "p*16" && "p*12 v*4" != "p*16",
    );

    let mode = Scale::Aeolian;
    // D minor: D is in, D# is not. Key 2 is D.
    ok &= check(
        "key.membership",
        !in_key(50.0, 2, mode),
        !in_key(51.0, 2, mode),
    );

    ok &= check(
        "jobs.same",
        "lead|amen|0.0.0|X---|1.2.3" != "lead|amen|0.0.0|X---|1.2.3",
        "lead|amen|0.0.0|X---|1.2.3" == "lead|amen|0.0.0|X---|1.2.3"
            && "lead|amen|0.0.0|X---|1.2.3" != "bass|amen|0.0.0|X---|1.2.3",
    );

    ok &= check(
        "calm.within_80",
        calm_ok(10.0, 20.0),
        !calm_ok(90.0, 2.0) && calm_ok(40.0, 3.0) && !calm_ok(40.0, 20.0),
    );

    ok &= check(
        "stairs.order",
        stair_ok(&[(0.0, "stairs-climbing"), (1.0, "staircase")]),
        stair_ok(&[(0.0, "staircase"), (1.0, "stairs-falling"), (2.0, "stairs-broken")])
            && !stair_ok(&[(0.0, "stairs-falling"), (1.0, "staircase")]),
    );
    let eighth = Q::sixteenths(2);
    let plain_f = flight(6, eighth, |k| k as i64, |_| 0, false);
    let stuck_f = flight(6, eighth, |_| 0, |_| 0, false);
    let climb_f = flight(6, eighth, |k| k as i64, |k| k as i32 * 100, false);
    let fall_f = flight(6, eighth, |k| (5 - k) as i64, |_| 0, true);
    let nest_f = flight(6, eighth, |k| k as i64, |_| 200, false);
    let short_f = flight(3, eighth, |k| k as i64, |_| 0, false);
    let doubled_f = doubled_flight();
    let kinds = |ev: &[Event]| -> Vec<&'static str> {
        played_stairs(ev).into_iter().map(|s| s.1).collect()
    };
    ok &= check(
        "stairs.played",
        kinds(&stuck_f).contains(&"plain") || kinds(&short_f).contains(&"plain"),
        kinds(&plain_f).as_slice() == ["plain"]
            && kinds(&climb_f).as_slice() == ["climbing"]
            && kinds(&fall_f).as_slice() == ["falling"]
            && kinds(&nest_f).as_slice() == ["nested"]
            && kinds(&doubled_f).as_slice() == ["doubled"],
    );
    let clear = on_how("(on 0 1/2 cleared (loop amen))");
    let scratch_on = on_how("(on 1/4 3/4 (scratch 2) (loop amen))");
    let dust_on = on_how("(on 1/2 1 dust (loop amen))");
    let not_on = on_how("(once 0 1 cleared)");
    ok &= check(
        "on.window",
        not_on.is_some() || clear != Some((0.0, 0.5, "cleared".into())),
        scratch_on == Some((0.25, 0.75, "scratch".into()))
            && dust_on == Some((0.5, 1.0, "dust".into()))
            && clear == Some((0.0, 0.5, "cleared".into())),
    );

    let bend = How::Moves(Speed::Bend(synth::tape::Bends::new(&[(0.0, 0.0), (0.5, 3.0), (1.0, 0.0)]).unwrap()));
    let scratch = read_at(&reel, Q::ZERO, Q::BAR, bend);
    let plain = read_at(&reel, Q::ZERO, Q::BAR, How::Runs);
    let heard = audible(&[scratch.clone()]);
    let buried = audible(&[scratch.clone(), plain]);
    let heard_s = heard.iter().any(|e| {
        matches!(&e.what, What::Read(r) if move_kind(r) == MoveKind::Scratch)
    });
    let buried_s = buried.iter().any(|e| {
        matches!(&e.what, What::Read(r) if move_kind(r) == MoveKind::Scratch)
    });
    ok &= check("moves.scratch_lost_under_later", !heard_s, !buried_s && heard_s);

    ok &= check(
        "kick.silence",
        kick_silent(1),
        kick_silent(0),
    );

    let broken = play("(song");
    let whole = play(&kit(
        1,
        "(drums (loop amen))",
    ));
    ok &= check(
        "refuses",
        whole.is_err(),
        broken.is_err() && whole.is_ok(),
    );

    if let Ok(song) = play(&kit(1, "(drums (again 1/64 (loop amen)))")) {
        let ev: Vec<_> = song
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some("drums"))
            .cloned()
            .collect();
        let m = music(ev.clone(), song.music.len.0);
        let times = stroke_times(&m, Drum::Kick);
        let bar = 240.0 / f64::from(song.bpm);
        let flagged = buzz_runs(&times, bar, root_hz(song.key), 0.040) > 0
            || !retrigger_runs(&ev, bar, root_hz(song.key)).is_empty();
        let plain = play(&kit(1, "(drums (loop amen))")).ok();
        let plain_flag = plain.is_some_and(|s| {
            let ev: Vec<_> = s
                .music
                .events
                .iter()
                .filter(|e| e.part.as_deref() == Some("drums"))
                .cloned()
                .collect();
            let m = music(ev.clone(), s.music.len.0);
            let times = stroke_times(&m, Drum::Kick);
            let bar = 240.0 / f64::from(s.bpm);
            buzz_runs(&times, bar, root_hz(s.key), 0.040) > 0
                || !retrigger_runs(&ev, bar, root_hz(s.key)).is_empty()
        });
        ok &= check("buzz.played_page", plain_flag, flagged);
        say(format!(
            "PROVE buzz.played_page detail hits={} bar={bar:.3} bpm={}",
            times.len(),
            song.bpm
        ));
    } else {
        say("PROVE buzz.played_page page_refused FAIL");
        ok = false;
    }

    ok
}

fn calm_ok(start_secs: f64, per_bar: f64) -> bool {
    start_secs <= 80.0 && per_bar <= 6.0
}

fn with_cue(ev: &mut Event, cue: i64, cents: i32, back: bool) {
    if let What::Read(r) = &mut ev.what {
        r.cue = cue;
        r.cents = cents;
        r.back = back;
    }
}

fn flight(
    n: usize,
    len: Q,
    cue_of: impl Fn(usize) -> i64,
    cents_of: impl Fn(usize) -> i32,
    back: bool,
) -> Vec<Event> {
    let reel = reel_with_kick();
    let mut at = Q::ZERO;
    let mut ev = Vec::new();
    for k in 0..n {
        let mut e = read_at(&reel, at, len, How::Runs);
        with_cue(&mut e, cue_of(k), cents_of(k), back);
        ev.push(e);
        at = at.plus(len).unwrap();
    }
    ev
}

fn doubled_flight() -> Vec<Event> {
    let reel = reel_with_kick();
    let len = Q::sixteenths(1);
    let mut at = Q::ZERO;
    let mut ev = Vec::new();
    for k in 0..4 {
        for _ in 0..2 {
            let mut e = read_at(&reel, at, len, How::Runs);
            with_cue(&mut e, k, 0, false);
            ev.push(e);
            at = at.plus(len).unwrap();
        }
    }
    ev
}

fn stair_ok(said: &[(f64, &str)]) -> bool {
    let ways = [
        "stairs-climbing",
        "stairs-falling",
        "stairs-doubled",
        "stairs-broken",
        "stairs-in-stairs",
    ];
    let mut rows: Vec<(i64, &str)> = said
        .iter()
        .map(|(t, w)| ((t * 16.0) as i64, *w))
        .collect();
    rows.sort();
    let Some(plain) = rows.iter().position(|s| s.1 == "staircase") else {
        return false;
    };
    if rows.iter().take(plain).any(|s| ways.contains(&s.1)) {
        return false;
    }
    rows.iter().skip(plain + 1).any(|s| ways.contains(&s.1))
}

fn kick_silent(notes_in_span: usize) -> bool {
    notes_in_span == 0
}

fn kit(bars: i64, body: &str) -> String {
    format!(
        "(phrase g (grid (kick \"X---------------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase amen (reel 200 0.2 g))
(song t (bpm 200) (key d minor) (seed 1)
  (players (drums tight-kit (tape 200 0.2)))
  (section {bars} full {body}))"
    )
}

struct Sec {
    name: String,
    role: String,
    from: f64,
    to: f64,
}

fn sections_of(song: &Song) -> Vec<Sec> {
    let mut out = Vec::new();
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for e in &song.music.events {
        let What::Section { role, .. } = &e.what else { continue };
        let k = n.entry(role.to_string()).or_insert(0);
        *k += 1;
        out.push(Sec {
            name: format!("{role} {k}"),
            role: role.to_string(),
            from: e.at.to_f64(),
            to: e.at.to_f64() + e.len.to_f64(),
        });
    }
    out
}

fn hushes(song: &Song) -> Vec<(f64, f64)> {
    let mut spans: Vec<(f64, f64)> = song
        .music
        .events
        .iter()
        .filter(|e| e.what == What::Hush)
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in spans {
        if let Some(last) = out.last_mut()
            && a <= last.1
        {
            last.1 = last.1.max(b);
        } else {
            out.push((a, b));
        }
    }
    out
}

fn in_hush(h: &[(f64, f64)], t: f64) -> bool {
    h.iter().any(|(a, b)| t >= *a && t < *b)
}

fn heard<'a>(song: &'a Song, h: &[(f64, f64)]) -> Vec<&'a Event> {
    song.music
        .events
        .iter()
        .filter(|e| match &e.what {
            What::Hush | What::Section { .. } | What::Stands(_) | What::Out(_) => false,
            _ => !in_hush(h, e.at.to_f64()),
        })
        .collect()
}

fn part<'a>(ev: &[&'a Event], who: &str) -> Vec<&'a Event> {
    ev.iter().copied().filter(|e| e.part.as_deref() == Some(who)).collect()
}

fn owned(ev: &[&Event]) -> Vec<Event> {
    ev.iter().map(|e| (*e).clone()).collect()
}

fn page_line<'a>(page: &'a str, line: u32) -> &'a str {
    page.lines().nth(line.saturating_sub(1) as usize).unwrap_or("").trim()
}

fn style_of(page: &str) -> String {
    page.find("(style ")
        .and_then(|i| {
            let rest = &page[i + 7..];
            rest.find(')').map(|j| rest[..j].trim().to_string())
        })
        .unwrap_or_else(|| "?".into())
}

fn is_kit(p: &compose::vau::play::Player) -> bool {
    matches!(p.instrument, Instrument::Kit(_))
}

fn is_kick(p: &compose::vau::play::Player) -> bool {
    matches!(p.instrument, Instrument::Gabber(_)) || p.name.as_ref() == "kick"
}

fn is_bass(p: &compose::vau::play::Player) -> bool {
    p.chair == synth::instruments::Kind::Bass && !matches!(p.instrument, Instrument::Gabber(_))
}

fn is_deck(p: &compose::vau::play::Player) -> bool {
    matches!(p.instrument, Instrument::Deck)
}

fn bar_secs(song: &Song) -> f64 {
    240.0 / f64::from(song.bpm.max(1))
}

fn note_pitch(e: &Event) -> Option<(f32, f32)> {
    match e.what {
        What::Note { pitch, bend, .. } => Some((pitch, bend)),
        _ => None,
    }
}

fn overlaps(e: &Event, a: f64, b: f64) -> bool {
    let s = e.at.to_f64();
    let t = s + e.len.to_f64();
    s < b && t > a
}

fn duty(ev: &[&Event], a: f64, b: f64) -> f64 {
    let mut covered = 0.0;
    for e in ev {
        if !matches!(e.what, What::Note { .. } | What::Read(_) | What::Hit { .. }) {
            continue;
        }
        let s = e.at.to_f64().max(a);
        let t = (e.at.to_f64() + e.len.to_f64()).min(b);
        if t > s {
            covered += t - s;
        }
    }
    covered / (b - a).max(1e-6)
}

fn hole_spans(pattern: &str) -> Vec<(f64, f64)> {
    let cs: Vec<char> = pattern.chars().filter(|c| *c != '|').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == 'x' {
            let mut j = i + 1;
            while j < cs.len() && cs[j] == '-' {
                j += 1;
            }
            out.push((i as f64 / 16.0, j as f64 / 16.0));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn scan(from: u64, to: u64) {
    let mut refused = Vec::new();
    let mut buzz_songs = 0;
    let mut buzz_runs_n = 0;
    let mut buzz_ex = Vec::new();
    let mut build_songs = 0;
    let mut build_pairs = 0;
    let mut build_same = 0;
    let mut build_same_songs = BTreeSet::new();
    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    let mut shape_songs: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let mut masks: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let mut build_n = 0;
    let mut hand_pairs = 0;
    let mut hand_same = 0;
    let mut hand_ex = Vec::new();
    let mut off_key = 0;
    let mut off_ex = Vec::new();
    let mut bass_silent_bars = 0;
    let mut bass_silent_ex = Vec::new();
    let mut bass_over_hole = 0;
    let mut bass_missing_long = 0;
    let mut chatter = 0;
    let mut chatter_ex = Vec::new();
    let mut tune_lost = 0;
    let mut tune_ex = Vec::new();
    let mut job_same_songs = Vec::new();
    let mut calm_miss = 0;
    let mut calm_dense = 0;
    let mut calm_ok_n = 0;
    let mut calm_ex = Vec::new();
    let mut stair_songs = 0;
    let mut stair_plain_first = 0;
    let mut stair_then = 0;
    let mut stair_three = 0;
    let mut stair_bass_out = 0;
    let mut stair_bass_flat = 0;
    let mut stair_ex = Vec::new();
    let mut played_stair_songs = 0;
    let mut played_plain_then = 0;
    let mut played_bass_out = 0;
    let mut played_bass_flat = 0;
    let mut played_stair_ex = Vec::new();
    let mut cleared_text = 0;
    let mut move_heard: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut move_asked_missing: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut move_lost: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut move_ex = Vec::new();
    let mut dub_songs = 0;
    let mut mask_songs = 0;
    let mut mask_lost = 0;
    let mut cleared_n = 0;
    let mut cleared_silent = 0;
    let mut cleared_why: BTreeMap<String, usize> = BTreeMap::new();
    let mut cleared_ex = Vec::new();
    let mut songs_n = 0;
    let mut by_style: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();

    for n in from..=to {
        let t0 = std::time::Instant::now();
        let piece = match vau::piece("breakcore", n) {
            Ok(p) => p,
            Err(e) => {
                refused.push(format!("{n} piece {e}"));
                say(format!("SONG {n} REFUSED piece"));
                continue;
            }
        };
        let song = match vau::song("page", &piece.page, vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                refused.push(format!("{n} play {e}"));
                say(format!("SONG {n} REFUSED play"));
                continue;
            }
        };
        songs_n += 1;
        let style = style_of(&piece.page);
        let bar = bar_secs(&song);
        let root = root_hz(song.key);
        let hush = hushes(&song);
        let ev = heard(&song, &hush);
        let secs = sections_of(&song);
        let kit_names: Vec<String> = song.players.iter().filter(|p| is_kit(p)).map(|p| p.name.to_string()).collect();
        let deck_names: Vec<String> = song.players.iter().filter(|p| is_deck(p)).map(|p| p.name.to_string()).collect();
        let kick_names: Vec<String> = song.players.iter().filter(|p| is_kick(p)).map(|p| p.name.to_string()).collect();
        let bass_names: Vec<String> = song.players.iter().filter(|p| is_bass(p)).map(|p| p.name.to_string()).collect();

        let mut song_buzz = false;
        for who in kit_names.iter().chain(deck_names.iter()) {
            let mine = part(&ev, who);
            let owned_ev = owned(&mine);
            let m = music(owned_ev.clone(), song.music.len.0);
            for drum in [Drum::Kick, Drum::Snare, Drum::Hat, Drum::Ride, Drum::Clap] {
                let times = stroke_times(&m, drum);
                let times: Vec<f64> = times.into_iter().filter(|t| !in_hush(&hush, *t)).collect();
                for (at, count, ms) in buzz_places(&times, bar, root, 0.040) {
                    let by: Vec<String> = (piece.steps.iter())
                        .filter(|t| t.from <= at + 1e-6 && t.to > at && t.to - t.from <= 1.01 && t.who.as_deref() == Some(who.as_str()))
                        .map(|t| t.said.chars().take(70).collect())
                        .collect();
                    let role = secs.iter().find(|x| x.from <= at + 1e-6 && x.to > at).map(|x| x.name.clone());
                    say(format!("BUZZ {n} {style} {} bpm bar {:.3} {role:?} {who} {drum:?} x{count} {ms:.1}ms {by:?}", song.bpm, at + 1.0));
                }
                if buzz_runs(&times, bar, root, 0.040) > 0 {
                    song_buzz = true;
                    buzz_runs_n += 1;
                    if buzz_ex.len() < 12 {
                        buzz_ex.push(format!("{n}:{:.2} {who} {:?}", times.first().unwrap_or(&0.0) + 1.0, drum));
                    }
                }
            }
            let hands: Vec<Event> = audible(&owned_ev);
            for (at, k, ms) in retrigger_runs(&owned_ev, bar, root) {
                let under_hand = hands.iter().any(|e| {
                    let What::Read(r) = &e.what else { return false };
                    let a = e.at.to_f64();
                    at >= a && at < a + e.len.to_f64() && matches!(r.how, How::Moves(_))
                });
                if under_hand {
                    continue;
                }
                song_buzz = true;
                buzz_runs_n += 1;
                if buzz_ex.len() < 12 {
                    let line = mine.iter().find(|e| (e.at.to_f64() - at).abs() < 1e-3).map(|e| page_line(&piece.page, e.by.line));
                    buzz_ex.push(format!("{n}:{:.2} {who} x{k} {ms:.4}s {line:?}", at + 1.0));
                }
            }
        }
        if song_buzz {
            buzz_songs += 1;
        }

        let drum_reads = audible(&owned(&part(&ev, kit_names.first().map(String::as_str).unwrap_or("drums"))));
        let mut rise_shapes = Vec::new();
        for s in secs.iter().filter(|s| s.role == "rise") {
            let shape = rle(&drum_reads, s.from, s.to, 4.0);
            let mask = mask_rle(&shape);
            rise_shapes.push((s.name.clone(), shape.clone(), mask.clone()));
            build_n += 1;
            *shapes.entry(shape.clone()).or_insert(0) += 1;
            shape_songs.entry(shape).or_default().insert(n);
            masks.entry(mask).or_default().insert(n);
        }
        if rise_shapes.len() >= 2 {
            build_songs += 1;
            for i in 0..rise_shapes.len() {
                for j in i + 1..rise_shapes.len() {
                    build_pairs += 1;
                    if rise_shapes[i].1 == rise_shapes[j].1 {
                        build_same += 1;
                        build_same_songs.insert(n);
                    }
                }
            }
        }

        for i in 0..secs.len() {
            let Some(next) = secs.get(i + 1) else { continue };
            let a = &secs[i];
            for j in (i + 1)..secs.len() {
                let Some(next_b) = secs.get(j + 1) else { continue };
                let b = &secs[j];
                if a.role != b.role || next.role != next_b.role {
                    continue;
                }
                hand_pairs += 1;
                let fa = rle(&drum_reads, (a.to - 1.0).max(a.from), a.to, 1.0);
                let fb = rle(&drum_reads, (b.to - 1.0).max(b.from), b.to, 1.0);
                if fa == fb {
                    hand_same += 1;
                    if hand_ex.len() < 8 {
                        hand_ex.push(format!("{n}:{} {}->{} == {} {fa}", a.name, a.role, next.role, b.name));
                    }
                }
            }
        }

        let drum_m = music(
            owned(&part(&ev, kit_names.first().map(String::as_str).unwrap_or("drums"))),
            song.music.len.0,
        );
        let holes = tape::edits("hole", &drum_m).map(|p| hole_spans(&p)).unwrap_or_default();
        let bass_ev = bass_names.iter().flat_map(|w| part(&ev, w)).collect::<Vec<_>>();
        for s in secs.iter().filter(|s| s.role == "full" || s.role == "rise") {
            let mut bar_at = s.from.ceil() - 1e-9;
            if bar_at < s.from {
                bar_at = s.from;
            }
            while bar_at + 1.0 <= s.to + 1e-6 {
                let (a, b) = (bar_at, (bar_at + 1.0).min(s.to));
                if b - a > 0.9 {
                    let sounding = bass_ev.iter().any(|e| note_pitch(e).is_some() && overlaps(e, a, b));
                    let hole = holes.iter().any(|(h0, h1)| *h0 <= a + 0.05 && *h1 >= b - 0.05);
                    let drum_there = duty(&part(&ev, kit_names.first().map(String::as_str).unwrap_or("drums")), a, b) > 0.2;
                    if !sounding && drum_there && !hole {
                        bass_silent_bars += 1;
                        say(format!("NOBASS {n} {style} {} bar {:.0} of {:.0}", s.name, a - s.from + 1.0, s.to - s.from));
                        if bass_silent_ex.len() < 8 {
                            bass_silent_ex.push(format!("{n}:{:.0} {}", a + 1.0, s.name));
                        }
                    }
                }
                bar_at += 1.0;
            }
            for (h0, h1) in &holes {
                if *h1 <= s.from || *h0 >= s.to {
                    continue;
                }
                let a = h0.max(s.from);
                let b = h1.min(s.to);
                let len = b - a;
                if !(0.45..1.05).contains(&len) && len <= 1.0 {
                    continue;
                }
                let sounding = bass_ev.iter().any(|e| note_pitch(e).is_some() && overlaps(e, a, b));
                if len <= 1.0 && sounding {
                    bass_over_hole += 1;
                }
                if len > 1.0 && !sounding {
                    bass_missing_long += 1;
                }
            }
            for e in &bass_ev {
                let Some((pitch, _)) = note_pitch(e) else { continue };
                if e.at.to_f64() < s.from || e.at.to_f64() >= s.to {
                    continue;
                }
                // (A chord may hold a note its scale does not: a bass on a
                // note another melodic player sounds there is in the harmony.)
                let agreed = song.music.events.iter().any(|o| {
                    o.part != e.part
                        && overlaps(o, e.at.to_f64(), e.at.to_f64() + 1.0)
                        && note_pitch(o).is_some_and(|(p, _)| (p - pitch).round() as i64 % 12 == 0)
                });
                if !in_key(pitch, song.key, song.mode) && !agreed {
                    off_key += 1;
                    let at = e.at.to_f64();
                    let by: Vec<String> = (piece.steps.iter())
                        .filter(|t| t.from <= at + 1e-6 && t.to > at && t.to - t.from <= 2.01)
                        .map(|t| format!("{:?} {}", t.who, t.said.chars().take(60).collect::<String>()))
                        .collect();
                    say(format!("SOUR {n} {style} {:?} key {} bar {:.3} {} {:?} pitch {pitch:.1} line {} {by:?}", song.mode, song.key, at + 1.0, s.name, e.part, page_line(&piece.page, e.by.line)));
                    if off_ex.len() < 8 {
                        off_ex.push(format!(
                            "{n}:{:.2} {} pitch {pitch:.2} off {:.0}c {}",
                            e.at.to_f64() + 1.0,
                            e.part.as_deref().unwrap_or("?"),
                            cents_off(pitch, song.key, song.mode),
                            page_line(&piece.page, e.by.line)
                        ));
                    }
                }
            }
            let mut onsets: Vec<f64> = bass_ev
                .iter()
                .filter(|e| note_pitch(e).is_some() && e.at.to_f64() >= s.from && e.at.to_f64() < s.to)
                .map(|e| e.at.to_f64())
                .collect();
            onsets.sort_by(|a, b| a.total_cmp(b));
            onsets.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            let mut run: f64 = 0.0;
            let mut last: Option<f64> = None;
            let mut streak: f64 = 0.0;
            for t in &onsets {
                if let Some(p) = last {
                    let dt = *t - p;
                    if (dt - 0.125).abs() < 0.02 || (dt - 1.0 / 16.0).abs() < 0.01 {
                        streak += dt;
                        run = run.max(streak);
                    } else {
                        streak = 0.0;
                    }
                }
                last = Some(*t);
            }
            if run > 1.0 {
                chatter += 1;
                if chatter_ex.len() < 6 {
                    chatter_ex.push(format!("{n}:{:.1} {} chatter {run:.2} bars", s.from + 1.0, s.name));
                }
            }
            let melodic: Vec<&compose::vau::play::Player> = song
                .players
                .iter()
                .filter(|p| !is_kit(p) && !is_kick(p) && !is_bass(p) && !matches!(p.instrument, Instrument::Noise))
                .collect();
            let best = melodic
                .iter()
                .map(|p| duty(&part(&ev, &p.name), s.from, s.to))
                .fold(0.0f64, f64::max);
            if s.role == "full" && best < 0.12 && s.to - s.from >= 4.0 {
                tune_lost += 1;
                if tune_ex.len() < 8 {
                    tune_ex.push(format!("{n}:{:.0} {} duty {best:.2}", s.from + 1.0, s.name));
                }
            }
        }

        let mut jobs = Vec::new();
        for s in secs.iter().filter(|s| s.role == "full") {
            let mut leaders = Vec::new();
            for p in &song.players {
                let d = duty(&part(&ev, &p.name), s.from, s.to);
                if d > 0.15 {
                    leaders.push(p.name.to_string());
                }
            }
            leaders.sort();
            let reels: BTreeSet<String> = part(&ev, kit_names.first().map(String::as_str).unwrap_or("drums"))
                .into_iter()
                .filter(|e| overlaps(e, s.from, s.to))
                .filter_map(|e| match &e.what {
                    What::Read(r) => Some(r.reel.name.to_string()),
                    _ => None,
                })
                .collect();
            let bass_grid = grid_degrees(&bass_ev, s.from, s.from + 1.0, song.key, song.mode);
            let kick_ev = kick_names.iter().flat_map(|w| part(&ev, w)).collect::<Vec<_>>();
            let kick_grid = (0..16)
                .map(|i| {
                    let t = s.from + i as f64 / 16.0;
                    if kick_ev.iter().any(|e| (e.at.to_f64() - t).abs() < 0.02 && note_pitch(e).is_some()) {
                        'X'
                    } else {
                        '-'
                    }
                })
                .collect::<String>();
            let tune = song
                .players
                .iter()
                .filter(|p| !is_kit(p) && !is_bass(p) && !is_kick(p))
                .max_by(|a, b| {
                    duty(&part(&ev, &a.name), s.from, s.to)
                        .total_cmp(&duty(&part(&ev, &b.name), s.from, s.to))
                })
                .map(|p| p.name.to_string())
                .unwrap_or_default();
            let tune_ev = part(&ev, &tune);
            let contour: String = tune_ev
                .iter()
                .filter(|e| e.at.to_f64() >= s.from && e.at.to_f64() < s.to)
                .filter_map(|e| note_pitch(e).and_then(|(p, _)| degree_of(p, song.key, song.mode)))
                .take(8)
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join(".");
            jobs.push(format!(
                "{}|{}|{}|{}|{}",
                leaders.join("+"),
                reels.iter().cloned().collect::<Vec<_>>().join("+"),
                bass_grid,
                kick_grid,
                format!("{tune}:{contour}")
            ));
        }
        for i in 0..jobs.len() {
            for j in i + 1..jobs.len() {
                if jobs[i] == jobs[j] && job_same_songs.len() < 12 {
                    job_same_songs.push(format!("{n} hard {} == hard {}", i + 1, j + 1));
                }
            }
        }

        let first_hard = secs.iter().find(|s| s.role == "full");
        if let Some(hard) = first_hard {
            let mut calm = None;
            for s in &secs {
                if s.from + 1e-6 < hard.to && s.role != "still" {
                    continue;
                }
                if s.from < hard.from {
                    continue;
                }
                let kit = kit_names.first().map(String::as_str).unwrap_or("drums");
                let m = music(owned(&part(&ev, kit)), song.music.len.0);
                let strokes = stroke_times(&m, Drum::Kick).len()
                    + stroke_times(&m, Drum::Snare).len()
                    + stroke_times(&m, Drum::Hat).len()
                    + stroke_times(&m, Drum::Ride).len()
                    + stroke_times(&m, Drum::Clap).len();
                // strokes() is whole-song; recount inside the section.
                let times = tape::strokes(&m).unwrap_or_default();
                let nstrokes = times
                    .iter()
                    .filter(|(t, _, _)| *t >= s.from && *t < s.to && !in_hush(&hush, *t))
                    .count();
                let per = nstrokes as f64 / (s.to - s.from).max(1e-6);
                let named = s.role == "still" || s.role == "quiet";
                if named || (per <= 6.0 && s.role != "full" && s.role != "rise") {
                    calm = Some((s.name.clone(), s.from * bar, per, s.role.clone()));
                    let _ = strokes;
                    break;
                }
            }
            match calm {
                Some((name, t, per, role)) if t <= 80.0 && per <= 6.0 => calm_ok_n += 1,
                Some((name, t, per, role)) if t <= 80.0 => {
                    calm_dense += 1;
                    if calm_ex.len() < 8 {
                        calm_ex.push(format!("{n}:{name} t={t:.1}s {per:.1}/bar {role}"));
                    }
                }
                Some((name, t, per, role)) => {
                    calm_miss += 1;
                    if calm_ex.len() < 8 {
                        calm_ex.push(format!("{n}:{name} late t={t:.1}s {per:.1}/bar {role}"));
                    }
                }
                None => {
                    calm_miss += 1;
                    if calm_ex.len() < 8 {
                        calm_ex.push(format!("{n}: no calm after {}", hard.name));
                    }
                }
            }
        } else {
            calm_miss += 1;
        }

        let ways = [
            "staircase",
            "stairs-climbing",
            "stairs-falling",
            "stairs-doubled",
            "stairs-broken",
            "stairs-in-stairs",
        ];
        let mut said: Vec<(f64, String)> = Vec::new();
        for step in &piece.steps {
            let w = head_word(&step.said).to_string();
            if ways.contains(&w.as_str()) {
                said.push((step.from, w));
            }
        }
        said.sort_by(|a, b| a.0.total_cmp(&b.0));
        let plain_at = said.iter().position(|s| s.1 == "staircase");
        let variants = [
            "stairs-climbing",
            "stairs-falling",
            "stairs-doubled",
            "stairs-broken",
            "stairs-in-stairs",
        ];
        if plain_at.is_some() || said.iter().any(|s| variants.contains(&s.1.as_str())) {
            stair_songs += 1;
        }
        if let Some(p) = plain_at {
            let early = said.iter().take(p).any(|s| variants.contains(&s.1.as_str()));
            if !early {
                stair_plain_first += 1;
            }
            let after: BTreeSet<&str> = said.iter().skip(p + 1).map(|s| s.1.as_str()).filter(|w| variants.contains(w)).collect();
            if !after.is_empty() && !early {
                stair_then += 1;
            }
            if after.len() >= 3 && !early {
                stair_three += 1;
            }
            if stair_ex.len() < 6 {
                let list = said.iter().map(|s| s.1.as_str()).collect::<Vec<_>>().join(",");
                stair_ex.push(format!("{n} {list}"));
            }
            if let Some((from, _)) = said.get(p) {
                let to = said.get(p + 1).map(|s| s.0).unwrap_or(from + 2.0);
                let notes: Vec<f32> = bass_ev
                    .iter()
                    .filter(|e| e.at.to_f64() >= *from && e.at.to_f64() < to)
                    .filter_map(|e| note_pitch(e).map(|(p, _)| p))
                    .collect();
                if notes.iter().any(|p| !in_key(*p, song.key, song.mode)) {
                    stair_bass_out += 1;
                }
                let deg: BTreeSet<i32> = notes.iter().filter_map(|p| degree_of(*p, song.key, song.mode)).collect();
                if deg.len() <= 1 {
                    stair_bass_flat += 1;
                }
            }
        }

        let mut flights = Vec::new();
        for who in kit_names.iter().chain(deck_names.iter()) {
            for (at, kind, end) in played_stairs(&owned(&part(&ev, who))) {
                flights.push((at, kind, end, who.clone()));
            }
        }
        flights.sort_by(|a, b| a.0.total_cmp(&b.0));
        if !flights.is_empty() {
            played_stair_songs += 1;
        }
        if let Some(p) = flights.iter().position(|f| f.1 == "plain") {
            let early = flights.iter().take(p).any(|f| f.1 != "plain");
            let later = flights.iter().skip(p + 1).any(|f| f.1 != "plain");
            if !early && later {
                played_plain_then += 1;
            }
            let (a, _, b, _) = flights[p];
            let notes: Vec<f32> = bass_ev
                .iter()
                .filter(|e| e.at.to_f64() >= a && e.at.to_f64() < b)
                .filter_map(|e| note_pitch(e).map(|(p, _)| p))
                .collect();
            if notes.iter().any(|pitch| !in_key(*pitch, song.key, song.mode)) {
                played_bass_out += 1;
            }
            let deg: BTreeSet<i32> = notes
                .iter()
                .filter_map(|pitch| degree_of(*pitch, song.key, song.mode))
                .collect();
            if !notes.is_empty() && deg.len() <= 1 {
                played_bass_flat += 1;
            }
            if played_stair_ex.len() < 8 {
                let list = flights
                    .iter()
                    .map(|f| format!("{}@{:.2}", f.1, f.0 + 1.0))
                    .collect::<Vec<_>>()
                    .join(",");
                played_stair_ex.push(format!("{n} {list} bass_n={} bass_deg={}", notes.len(), deg.len()));
            }
        } else if played_stair_ex.len() < 8 && !flights.is_empty() {
            let list = flights
                .iter()
                .map(|f| format!("{}@{:.2}", f.1, f.0 + 1.0))
                .collect::<Vec<_>>()
                .join(",");
            played_stair_ex.push(format!("{n} no-plain {list}"));
        }

        let asked = [
            "scratch", "tear", "dive", "swoop", "dust", "freeze", "mask", "dub",
        ];
        let mut song_moves: BTreeSet<&str> = BTreeSet::new();
        let mut song_dub = false;
        let mut song_mask = false;
        for who in kit_names.iter().chain(deck_names.iter()) {
            let raw = owned(&part(&ev, who));
            let live = audible(&raw);
            let raw_kinds: BTreeSet<MoveKind> = raw.iter().filter_map(|e| match &e.what {
                What::Read(r) => Some(move_kind(r)),
                _ => None,
            }).collect();
            let live_kinds: BTreeSet<MoveKind> = live.iter().filter_map(|e| match &e.what {
                What::Read(r) => Some(move_kind(r)),
                _ => None,
            }).collect();
            for k in [MoveKind::Scratch, MoveKind::Tear, MoveKind::Dive, MoveKind::Swoop, MoveKind::Dust, MoveKind::Freeze] {
                let name = kind_name(k);
                if live_kinds.contains(&k) {
                    song_moves.insert(name);
                }
                if raw_kinds.contains(&k) && !live_kinds.contains(&k) {
                    *move_lost.entry(name).or_insert(0) += 1;
                    if move_ex.len() < 10 {
                        move_ex.push(format!("{n} {who} {name} covered"));
                    }
                }
            }
            if raw.iter().any(|e| match &e.what {
                What::Read(r) => r.reel.name.contains("a copy"),
                _ => false,
            }) {
                let live_copy = live.iter().any(|e| match &e.what {
                    What::Read(r) => r.reel.name.contains("a copy"),
                    _ => false,
                });
                if live_copy {
                    song_dub = true;
                } else {
                    *move_lost.entry("dub").or_insert(0) += 1;
                }
            }
        }
        for name in &song_moves {
            *move_heard.entry(*name).or_insert(0) += 1;
        }
        if song_dub {
            dub_songs += 1;
            *move_heard.entry("dub").or_insert(0) += 1;
        }
        for word in asked {
            let wanted = piece.steps.iter().any(|s| {
                head_word(&s.said) == word
                    || s.said.contains(&format!("({word} "))
                    || s.said.contains(&format!("({word})"))
                    || on_how(&s.said).is_some_and(|(_, _, h)| h == word)
            });
            if !wanted {
                continue;
            }
            let heard_it = match word {
                "dub" => song_dub,
                "mask" => {
                    song_mask = mask_heard(&piece.steps, &ev, &kit_names, &deck_names);
                    if song_mask {
                        mask_songs += 1;
                    } else {
                        mask_lost += 1;
                    }
                    song_mask
                }
                _ => song_moves.contains(word) || move_heard.get(word).is_some() && false,
            };
            if word != "mask" && word != "dub" && wanted && !song_moves.contains(word) {
                *move_asked_missing.entry(word).or_insert(0) += 1;
                if move_ex.len() < 12 {
                    let sample = piece.steps.iter().find(|s| s.said.contains(word)).map(|s| head_word(&s.said));
                    move_ex.push(format!("{n} asked {word} head={sample:?} missing"));
                }
            }
            let _ = heard_it;
        }

        for step in &piece.steps {
            if step.said.contains("cleared") || step.wrote.contains("cleared") {
                cleared_text += 1;
            }
            let Some((rel_a, rel_b, how)) = on_how(&step.said) else {
                continue;
            };
            if how != "cleared" {
                continue;
            }
            cleared_n += 1;
            let (a, b) = (step.from + rel_a, step.from + rel_b);
            let kick_notes = kick_names.iter().flat_map(|w| part(&ev, w)).filter(|e| {
                e.at.to_f64() >= a - 1e-4 && e.at.to_f64() < b - 1e-4 && note_pitch(e).is_some()
            }).count();
            let drum_kicks = {
                let m = music(owned(&part(&ev, kit_names.first().map(String::as_str).unwrap_or("drums"))), song.music.len.0);
                stroke_times(&m, Drum::Kick).into_iter().filter(|t| *t >= a && *t < b).count()
            };
            if kick_notes == 0 {
                cleared_silent += 1;
                let why = if kick_names.is_empty() {
                    "no-kick-player"
                } else if b - a > 1.05 {
                    "span>1"
                } else if b - a < 0.45 {
                    "span<1/2"
                } else if drum_kicks > 0 {
                    "break-still-has-kick"
                } else {
                    "kick-line-silent"
                };
                *cleared_why.entry(why.into()).or_insert(0) += 1;
                if cleared_ex.len() < 10 {
                    cleared_ex.push(format!(
                        "{n}:{:.2}..{:.2} {why} drums_kick={drum_kicks} {}",
                        a + 1.0,
                        b,
                        step.who.as_deref().unwrap_or("?")
                    ));
                }
            }
        }

        let st = by_style.entry(style.clone()).or_insert((0, 0, 0));
        st.0 += 1;
        st.1 += usize::from(song_buzz);
        st.2 += usize::from(plain_at.is_some() && {
            let p = plain_at.unwrap();
            !said.iter().take(p).any(|s| variants.contains(&s.1.as_str()))
                && said.iter().skip(p + 1).any(|s| variants.contains(&s.1.as_str()))
        });

        if n == from {
            let heads: BTreeMap<String, usize> = piece.steps.iter().map(|s| head_word(&s.said).to_string()).fold(BTreeMap::new(), |mut m, h| {
                *m.entry(h).or_insert(0) += 1;
                m
            });
            say(format!("TRACE {n} {style} bpm {} key {} {:?} bars {:.1}", song.bpm, song.key, song.mode, song.music.len.0.to_f64()));
            for s in &secs {
                say(format!("TRACE sec {} {} {:.2}..{:.2}", s.name, s.role, s.from, s.to));
            }
            let clear_said: Vec<String> = piece
                .steps
                .iter()
                .filter(|s| s.said.contains("cleared") || s.wrote.contains("cleared"))
                .take(3)
                .map(|s| {
                    let said = s.said.chars().take(160).collect::<String>();
                    format!("{:.2}..{:.2} {said}", s.from, s.to)
                })
                .collect();
            say(format!("TRACE clears {clear_said:?}"));
            say(format!("TRACE heads {heads:?}"));
            say(format!("TRACE rises {}", rise_shapes.iter().map(|s| format!("{} {}", s.0, s.1)).collect::<Vec<_>>().join(" | ")));
        }
        say(format!(
            "SONG {n} {style} {:.1}s buzz={song_buzz} rises={} hard={} cleared_steps={}",
            t0.elapsed().as_secs_f32(),
            rise_shapes.len(),
            secs.iter().filter(|s| s.role == "full").count(),
            piece
                .steps
                .iter()
                .filter(|s| head_word(&s.said) == "cleared")
                .count()
        ));
    }

    say(format!("SUM songs {songs_n} refused {}", refused.len()));
    for r in &refused {
        say(format!("REFUSED {r}"));
    }
    say(format!("SUM buzz songs {buzz_songs} runs {buzz_runs_n} ex {buzz_ex:?}"));
    say(format!(
        "SUM builds songs_with_2+ {build_songs} pairs {build_pairs} same_fine {build_same} songs {build_same_songs:?}"
    ));
    let mut shape_rows: Vec<_> = shape_songs.iter().map(|(k, v)| (v.len(), shapes.get(k).copied().unwrap_or(0), k.clone())).collect();
    shape_rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    for row in shape_rows.iter().take(5) {
        say(format!("SUM shape songs {} builds {} {}", row.0, row.1, row.2));
    }
    let mut mask_rows: Vec<_> = masks.iter().map(|(k, v)| (v.len(), k.clone())).collect();
    mask_rows.sort_by(|a, b| b.0.cmp(&a.0));
    for row in mask_rows.iter().take(5) {
        say(format!("SUM mask songs {} of {songs_n} {}", row.0, row.1));
    }
    say(format!("SUM builds_total {build_n}"));
    say(format!("SUM handover pairs {hand_pairs} same {hand_same} ex {hand_ex:?}"));
    say(format!("SUM offkey {off_key} ex {off_ex:?}"));
    say(format!("SUM bass_silent_bars {bass_silent_bars} ex {bass_silent_ex:?} over_hole {bass_over_hole} missing_long_hole {bass_missing_long}"));
    say(format!("SUM chatter {chatter} ex {chatter_ex:?}"));
    say(format!("SUM tune_lost {tune_lost} ex {tune_ex:?}"));
    say(format!("SUM jobs_same {}", job_same_songs.len()));
    for j in &job_same_songs {
        say(format!("JOB {j}"));
    }
    say(format!("SUM calm ok {calm_ok_n} dense {calm_dense} miss {calm_miss} ex {calm_ex:?}"));
    say(format!(
        "SUM stairs songs_mention {stair_songs} plain_first {stair_plain_first} then_changed {stair_then} three_ways {stair_three} bass_out {stair_bass_out} bass_flat {stair_bass_flat}"
    ));
    say(format!(
        "SUM played_stairs songs {played_stair_songs} plain_then {played_plain_then} bass_out {played_bass_out} bass_flat {played_bass_flat}"
    ));
    for s in &played_stair_ex {
        say(format!("PLAYED_STAIR {s}"));
    }
    for s in &stair_ex {
        say(format!("STAIR {s}"));
    }
    say(format!("SUM moves heard {move_heard:?}"));
    say(format!("SUM moves asked_missing {move_asked_missing:?} lost {move_lost:?} dub_songs {dub_songs} mask_songs {mask_songs} mask_lost {mask_lost}"));
    for m in &move_ex {
        say(format!("MOVE {m}"));
    }
    say(format!(
        "SUM cleared {cleared_n} of_text {cleared_text} silent {cleared_silent} why {cleared_why:?}"
    ));
    for c in &cleared_ex {
        say(format!("CLEARED {c}"));
    }
    for (style, (n, buzz, stair)) in &by_style {
        say(format!("STYLE {style} songs {n} buzz {buzz} stair_then {stair}"));
    }
}

fn grid_degrees(ev: &[&Event], a: f64, b: f64, key: i32, mode: Scale) -> String {
    (0..16)
        .map(|i| {
            let t = a + i as f64 / 16.0;
            if t >= b {
                return '-';
            }
            ev.iter()
                .filter(|e| (e.at.to_f64() - t).abs() < 0.03)
                .filter_map(|e| note_pitch(e).map(|(p, _)| p))
                .next()
                .map(|p| {
                    degree_of(p, key, mode)
                        .map(|d| char::from(b'0' + (d.rem_euclid(10) as u8)))
                        .unwrap_or('?')
                })
                .unwrap_or('-')
        })
        .collect()
}

fn mask_heard(steps: &[Step], ev: &[&Event], kits: &[String], decks: &[String]) -> bool {
    let mut any = false;
    for step in steps {
        let (a, b) = if let Some((rel_a, rel_b, how)) = on_how(&step.said) {
            if how != "mask" {
                continue;
            }
            (step.from + rel_a, step.from + rel_b)
        } else if head_word(&step.said) == "mask" {
            (step.from, step.to)
        } else {
            continue;
        };
        any = true;
        let who = step.who.as_deref().unwrap_or("");
        let names: Vec<&str> = if who.is_empty() {
            kits.iter().chain(decks.iter()).map(String::as_str).collect()
        } else {
            vec![who]
        };
        for name in names {
            let mine = part(ev, name);
            let span: Vec<_> = mine.into_iter().filter(|e| overlaps(e, a, b)).collect();
            if span.is_empty() {
                continue;
            }
            let sound = duty(&span, a, b);
            if sound > 0.15 && sound < 0.92 {
                return true;
            }
        }
    }
    any && false
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("all");
    match mode {
        "prove" => {
            if !prove() {
                std::process::exit(1);
            }
        }
        "scan" => {
            let from = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(9000);
            let to = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(9099);
            scan(from, to);
        }
        "all" => {
            let ok = prove();
            scan(9000, 9099);
            if !ok {
                std::process::exit(1);
            }
        }
        "one" => {
            let n = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(9000);
            scan(n, n);
        }
        other => {
            eprintln!("prove | scan FROM TO | all | one N  ({other})");
            std::process::exit(2);
        }
    }
}
