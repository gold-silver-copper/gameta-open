//! CI-only score audit: hunt FROM TO [genre...] (exclusive TO).
//! Reports are leads, not grades. Times are ticks of a one-based written bar.
use compose::pattern::score::{Edit, Part, Voiced};
use compose::pattern::tower::cello::PerformedCello;
use compose::vau::{self, Piece, Sound, music::What, read::Node};
use compose::vau::{
    eval::{Eval, Here, Names, R, Value, World},
    read::Form,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
use std::{cell::RefCell, rc::Rc};
use synth::instruments::node;

// Ticks per *written* bar, including in short metres.
const BAR: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Voice {
    Kick,
    Snare,
    Drum(&'static str),
    Note(i32),
}

#[derive(Clone, Copy, Debug)]
struct Hit<'a> {
    at: usize,
    end: usize,
    who: &'a str,
    voice: Voice,
    line: u32,
    // Ordinal and total of the sounding notes in a literal tune.
    tune: Option<(usize, usize)>,
    chord: u16,
}

impl Hit<'_> {
    fn pitch(&self) -> Option<i32> {
        match self.voice {
            Voice::Note(p) => Some(p),
            _ => None,
        }
    }
}

struct Section {
    from: usize,
    to: usize,
    role: String,
    line: u32,
    stabs: Option<u32>,
}

struct Chart<'a> {
    hits: Vec<Hit<'a>>,
    // Bars that actually ask for live drums, before the drummer adds ghosts.
    written: BTreeSet<(&'a str, usize)>,
    band: BTreeMap<&'a str, u32>,
    // Deck and wind parts may sound without any note or drum attack.
    other: BTreeMap<&'a str, BTreeSet<usize>>,
    sections: Vec<Section>,
    scale: u16,
}

fn tunes(nodes: &[Node], out: &mut BTreeMap<(u32, u32), (usize, usize)>) {
    for n in nodes {
        let Some(list) = n.list() else { continue };
        if n.head() == Some("tune") {
            let sung: Vec<_> = list
                .iter()
                .skip(1)
                .filter(|x| x.head().or(x.word()) != Some("-"))
                .collect();
            for (i, x) in sung.iter().enumerate() {
                out.insert((x.at.line, x.at.col), (i + 1, sung.len()));
            }
        } else {
            tunes(list, out);
        }
    }
}

// A bass may be raised by an octave to fit an instrument, or dropped while
// a tape brakes. Use the seated pitches rather than flagging the page alone.
pub fn seated_notes(part: &Part) -> Option<Vec<(f64, f64, i32)>> {
    match part {
        Part::Guitars(g) => Some(
            g.notes
                .iter()
                .map(|n| (n.at.to_f64(), n.len.to_f64(), n.v.pitch.get()))
                .collect(),
        ),
        Part::Pads(p) => Some(
            p.notes
                .iter()
                .map(|n| (n.at.to_f64(), n.len.to_f64(), n.v.pitch.get()))
                .collect(),
        ),
        Part::Wobble(w) => Some(
            w.notes
                .iter()
                .map(|n| (n.at.to_f64(), n.len.to_f64(), n.v.pitch.get()))
                .collect(),
        ),
        Part::Voiced { voice, .. } => {
            macro_rules! pitched {
                ($($instrument:ident),+) => {
                    $(if let Some(v) = voice.any().downcast_ref::<Voiced<node::$instrument>>() {
                        return Some(v.notes.iter().map(|n| (n.at.to_f64(), n.len.to_f64(), n.v.hit.pitch.round() as i32)).collect());
                    })+
                };
            }
            pitched!(
                Band, Brass, Strings, Woodwind, Grand, Pipes, PipePads, Lutes, Bars, Choirs,
                Tonewheels
            );
            let cello = voice.any().downcast_ref::<PerformedCello>()?;
            Some(
                voice
                    .placed()
                    .into_iter()
                    .zip(cello.asks())
                    .map(|((at, len, _), a)| (at.to_f64(), len.to_f64(), a.pitch.round() as i32))
                    .collect(),
            )
        }
        _ => None,
    }
}

// Keep Piece's surviving attacks (hush, player outs and tape edits included).
// Re-read their events for lengths, hiring, metre, chords and source locations.
fn chart<'a>(p: &'a Piece, song: &'a vau::play::Song) -> Result<Chart<'a>, String> {
    let trees = vau::read::read("page", &p.page).map_err(|e| e.to_string())?;
    let mut positions = BTreeMap::new();
    tunes(&trees, &mut positions);
    let meter = song.meter.to_f64();
    let page_line = |at: &vau::read::At| {
        vau::eval::version_of(at)
            .and_then(|i| song.versions.get(i))
            .map_or(at.line, |v| v.line)
    };
    let written = trees
        .iter()
        .filter(|n| n.head() == Some("song"))
        .flat_map(|n| n.list().unwrap_or_default())
        .filter(|n| n.head() == Some("section"));
    let bars: usize = written
        .clone()
        .filter_map(|n| n.list()?.get(1)?.to_string().parse::<usize>().ok())
        .sum();
    let end = song.music.len.0.to_f64();
    let bars = if bars == 0 {
        (end / meter).round() as usize
    } else {
        bars
    };
    // Undo Music::slowed (last two take three) only for placing page bars.
    let ticks = |t: f64| {
        let u = t - (end - 3.0);
        let time = if (end - bars as f64 * meter - 1.0).abs() < 1e-6 && u > 0.0 {
            end - 3.0 + 2.0 * ((1.0 + u).sqrt() - 1.0)
        } else {
            t
        };
        (time / meter * BAR as f64).round() as usize
    };
    let band = song.players.iter().map(|p| (&*p.name, p.at.line)).collect();
    let mut live = BTreeMap::<_, usize>::new();
    let mut asked = BTreeSet::new();
    let mut other = BTreeMap::<_, BTreeSet<_>>::new();
    let mut sections = Vec::new();
    let mut chords = BTreeMap::new();
    let mut events = BTreeMap::new();
    for e in &song.music.events {
        let at = e.at.to_f64();
        let to = ticks(at + e.len.to_f64());
        match &e.what {
            What::Section { role, .. } => sections.push(Section {
                from: ticks(at) / BAR,
                to: to / BAR,
                role: role.to_string(),
                line: page_line(&e.by),
                stabs: written
                    .clone()
                    .find(|s| s.at.line == e.by.line)
                    .and_then(|s| s.list())
                    .and_then(|list| {
                        list.iter().find(|n| {
                            n.head() == Some("deck")
                                && n.list().and_then(|l| l.get(1)).and_then(Node::head)
                                    == Some("scene-stabbed")
                        })
                    })
                    .map(|d| d.at.line),
            }),
            What::Stands(c) => {
                chords.insert(ticks(at), (to, c.tones));
            }
            What::Sweep { .. } => {
                if let Some(who) = e.part.as_deref() {
                    other
                        .entry(who)
                        .or_default()
                        .extend(ticks(at) / BAR..to.div_ceil(BAR));
                }
            }
            What::Hit { .. } => {
                if let Some(who) = e.part.as_deref() {
                    asked.insert((who, ticks(at) / BAR));
                }
                *live.entry((e.part.as_deref(), at.to_bits())).or_default() += 1;
            }
            What::Note { pitch, .. } => {
                events
                    .entry((e.part.as_deref(), ticks(at), (*pitch as i32).rem_euclid(12)))
                    .or_insert_with(Vec::new)
                    .push(e);
            }
            _ => {}
        }
    }
    let mut hits = Vec::new();
    let strike = |at, who, voice| Hit {
        at,
        who,
        voice,
        end: at + 1,
        line: sections
            .iter()
            .find(|s| (s.from..s.to).contains(&(at / BAR)))
            .map_or(1, |s| s.line),
        tune: None,
        chord: 0,
    };
    // Keep just tape and gabber attacks here. Replace live drums below with
    // the drummer's performance (limb limits and afterimages included).
    for b in &p.beats {
        let who = b.who.as_str();
        let voice = match b.what {
            Sound::Kick => Voice::Kick,
            Sound::Snare => Voice::Snare,
            Sound::Drum => Voice::Drum("x"),
            Sound::Note(_) => continue,
        };
        if let Some(n) = live.get_mut(&(Some(who), b.at.to_bits()))
            && *n > 0
        {
            *n -= 1;
            continue;
        }
        hits.push(strike(ticks(b.at), who, voice));
    }
    for (name, part) in p.score.parts() {
        let who = name.split_whitespace().next().unwrap_or_default();
        if let Part::Voiced { voice, .. } = part {
            if let Some(kit) = voice.any().downcast_ref::<Voiced<node::Kit>>() {
                let human = song
                    .players
                    .iter()
                    .any(|x| &*x.name == who && x.sits_at_a_kit());
                for n in &kit.notes {
                    let t = n.at.to_f64();
                    let grid = if human { (16.0 * t).round() / 16.0 } else { t };
                    let voice = match n.v.hit.drum {
                        node::Drum::Kick => Voice::Kick,
                        node::Drum::Snare => Voice::Snare,
                        drum => Voice::Drum(drum.word()),
                    };
                    hits.push(strike(ticks(grid), who, voice));
                }
                continue;
            }
            if let Some(gabber) = voice.any().downcast_ref::<Voiced<node::Gabber>>() {
                for n in &gabber.notes {
                    let at = n.at.to_f64();
                    other
                        .entry(who)
                        .or_default()
                        .extend(ticks(at) / BAR..ticks(at + n.len.to_f64()).div_ceil(BAR));
                }
                continue;
            }
            if voice.any().is::<Voiced<node::Riser>>() {
                continue;
            }
        }
        if let Part::Tape { tape, .. } = part {
            for cut in &tape.phrases {
                // Plain single slices live only in the ground (tape::deck).
                // Plays overlay it: a rest, not an absent edit, is silent.
                let rests: BTreeSet<_> = cut
                    .plays
                    .iter()
                    .filter(|play| play.edits.contains(&Edit::Rest))
                    .flat_map(|play| play.step..play.step + play.steps)
                    .collect();
                for step in 0..cut.ground.len() as u32 {
                    if rests.contains(&step) {
                        continue;
                    }
                    let start = cut.at.to_f64() + f64::from(step) * cut.step.to_f64();
                    let to = start + cut.step.to_f64();
                    other
                        .entry(who)
                        .or_default()
                        .extend(ticks(start) / BAR..ticks(to).div_ceil(BAR));
                }
            }
            continue;
        }
        let notes = seated_notes(part)
            .ok_or_else(|| format!("{} {}: unknown part {name}", p.genre, p.number))?;
        for (t, len, pitch) in notes {
            let at = ticks(t);
            let mut hit = strike(at, who, Voice::Note(pitch));
            hit.end = ticks(t + len).max(at + 1);
            if let Some(e) = events
                .get_mut(&(Some(who), at, pitch.rem_euclid(12)))
                .and_then(Vec::pop)
            {
                hit.line = page_line(e.line.as_ref().unwrap_or(&e.by));
                hit.tune = positions.get(&(e.by.line, e.by.col)).copied();
            }
            if let Some((_, &(to, mask))) = chords.range(..=at).next_back()
                && at < to
            {
                hit.chord = mask;
            }
            hits.push(hit);
        }
    }
    hits.sort_by_key(|h| (h.at, h.who, h.voice, h.end));
    Ok(Chart {
        band,
        written: asked,
        other,
        sections,
        hits,
        scale: song.mode.pitch_classes(song.key),
    })
}

#[derive(Debug)]
struct Flag {
    kind: &'static str,
    bar: usize,
    line: u32,
    why: String,
}

// Dice overlap of multisets, preserving time and pitch but not instrumentation.
type Print = Vec<(usize, i32)>;
fn overlap<T: Ord>(a: &[T], b: &[T]) -> usize {
    let total = a.len() + b.len();
    let mut b = b.iter().peekable();
    let mut count = 0;
    for x in a {
        while b.next_if(|y| *y < x).is_some() {}
        count += usize::from(b.next_if(|y| *y == x).is_some());
    }
    200 * count / total.max(1)
}

fn bass(who: &str) -> bool {
    matches!(who, "bass" | "sub" | "low808")
}

fn hunt(c: &Chart<'_>, previous: &[(usize, i32)]) -> (Vec<Flag>, Print) {
    let mut flags = Vec::new();
    let mut say = |kind, bar, line, why| {
        flags.push(Flag {
            kind,
            bar: bar + 1,
            line,
            why,
        })
    };
    let bars = c.sections.last().map_or(0, |s| s.to);
    let mut parts = BTreeMap::<_, Vec<Hit>>::new();
    let mut grid = vec![Vec::new(); bars];
    let mut drums = vec![Vec::new(); bars];
    let mut print = Vec::new();
    let mut low = BTreeSet::new();
    let mut bottom = BTreeSet::new();
    let mut sounding: BTreeSet<usize> = c.other.values().flatten().copied().collect();
    let mut active: Vec<Hit> = Vec::new();
    for &h in &c.hits {
        let bar = h.at / BAR;
        let Some(row) = grid.get_mut(bar) else {
            continue;
        };
        sounding.extend(bar..h.end.div_ceil(BAR));
        row.push((h.at % BAR, h.who, h.voice, h.end - h.at));
        if h.voice == Voice::Kick || (bass(h.who) && h.pitch().is_some()) {
            for k in bar..h.end.div_ceil(BAR) {
                if h.at < k * BAR + 3 * BAR / 4 {
                    bottom.insert(k);
                }
            }
        }
        let Some(p) = h.pitch() else {
            if let Some(d) = drums.get_mut(bar) {
                d.push((h.at % BAR, h.who, h.voice));
            }
            continue;
        };
        print.push((h.at, p));
        parts.entry(h.who).or_default().push(h);
        if bass(h.who) {
            low.extend(bar..h.end.div_ceil(BAR));
            if p < 28 {
                say("under28", bar, h.line, format!("{} {p}", h.who));
            }
        }
        active.retain(|other| other.end > h.at);
        active.push(h);
        if active.len() == 13 {
            let ticks = active
                .iter()
                .map(|x| x.end - h.at)
                .min()
                .unwrap_or_default();
            say(
                "crowded",
                bar,
                h.line,
                format!("tick {}: 13 notes for {ticks} ticks", h.at % BAR),
            );
        }
        let pc = p.rem_euclid(12);
        if (c.scale | h.chord) & (1 << pc) == 0
            && !c.hits.iter().take_while(|x| x.at <= h.at).any(|x| {
                x.who != h.who && x.end > h.at && x.pitch().is_some_and(|q| q.rem_euclid(12) == pc)
            })
        {
            say(
                "outside",
                bar,
                h.line,
                format!("{} {p} outside home scale and local chord", h.who),
            );
        }
    }
    print.sort_unstable();
    let similarity = overlap(previous, &print);
    if similarity >= 90
        && print.len() >= 32
        && let Some(h) = c.hits.iter().find(|h| h.pitch().is_some())
    {
        say(
            "neighbour",
            h.at / BAR,
            h.line,
            format!("{similarity}% vs preceding number"),
        );
    }
    for (&who, &line) in &c.band {
        let notes: Vec<_> = c.hits.iter().filter(|h| h.who == who).collect();
        let mut busy = c.other.get(who).cloned().unwrap_or_default();
        busy.extend(notes.iter().flat_map(|h| h.at / BAR..h.end.div_ceil(BAR)));
        if busy.len() <= 2 && bars >= 16 {
            say(
                "idle",
                busy.first().copied().unwrap_or(0),
                line,
                format!("{who} {} bars, {} attacks", busy.len(), notes.len()),
            );
        }
    }
    for (i, (&who, line)) in parts.iter().enumerate() {
        if let Some(h) = line.last()
            && h.end + BAR >= bars * BAR
            && let Some((n, total)) = h.tune
            && n < total
            && total >= 4
        {
            say("cut", h.at / BAR, h.line, format!("{who} note {n}/{total}"));
        }
        let mut rest = line.as_slice();
        while let Some(first) = rest.first() {
            let n = rest.iter().take_while(|h| h.voice == first.voice).count();
            if n >= 16
                && let Some(last) = rest.get(n - 1)
                && last.at >= first.at + 3 * BAR
            {
                say(
                    "stuck",
                    first.at / BAR,
                    first.line,
                    format!("{who} {:?} x{n}", first.voice),
                );
            }
            rest = rest.get(n..).unwrap_or_default();
        }
        for (&other, b) in parts.iter().skip(i + 1) {
            if line.len() < 8 || line.len() != b.len() {
                continue;
            }
            let Some(first) = line.first() else { continue };
            for diff in [1_i32, -1, 12, -12] {
                if line.iter().zip(b).all(|(x, y)| {
                    x.at.abs_diff(y.at) <= 1 && x.pitch().map(|p| p + diff) == y.pitch()
                }) {
                    say(
                        if diff.abs() == 1 {
                            "semitone"
                        } else {
                            "octave"
                        },
                        first.at / BAR,
                        first.line,
                        format!("{who} {other} {diff:+}"),
                    );
                }
            }
        }
    }
    // Return sustained gaps only; a long chord isn't silence.
    let gaps = |busy: &BTreeSet<usize>, from, to| {
        let mut start = from;
        let mut spans = Vec::new();
        for next in busy.range(from..to).copied().chain([to]) {
            if next >= start + 4 || (start == from && next == to) {
                spans.push((start, next - start));
            }
            start = next + 1;
        }
        spans
    };
    for (at, len) in gaps(&sounding, 0, bars) {
        if let Some(s) = c.sections.iter().find(|s| (s.from..s.to).contains(&at)) {
            say("empty", at, s.line, format!("{len} bars"));
        }
    }
    let mut earlier: Vec<(usize, &[Vec<_>])> = Vec::new();
    for s in &c.sections {
        let (a, b) = (s.from, s.to);
        let Some(rows) = grid.get(a..b) else { continue };
        let mut ghosts = BTreeMap::new();
        for (bar, row) in (a..b).zip(rows) {
            for &(_, who, voice, _) in row {
                if voice == Voice::Drum("g") {
                    let entry = ghosts.entry(who).or_insert((bar, 0usize));
                    entry.1 += 1;
                }
            }
        }
        for (who, (bar, count)) in ghosts {
            if c.written.range((who, a)..(who, b)).next().is_none() {
                say(
                    "ghost",
                    bar,
                    s.line,
                    format!("{who} {count} ghosts, no live strokes written in section"),
                );
            }
        }
        if let Some((start, _)) = earlier.iter().find(|(_, old)| *old == rows) {
            say(
                "copy",
                a,
                s.line,
                format!("{} = bar {} for {} bars", s.role, start + 1, b - a),
            );
        }
        if let Some(line) = s.stabs {
            let next = c
                .other
                .get("deck")
                .and_then(|bars| bars.range(a..b).next_back())
                .map_or(a, |bar| bar + 1);
            if b >= next + 4 {
                say(
                    "deck-stop",
                    next,
                    line,
                    format!("no stabs in final {} of {} bars", b - next, b - a),
                );
            }
        }
        if s.role == "full" {
            if let Some((_, old)) = earlier.last() {
                let n = rows.len().min(old.len());
                let flat = |xs: &[Vec<_>]| {
                    xs.iter()
                        .take(n)
                        .enumerate()
                        .flat_map(|(k, r)| r.iter().map(move |x| (k, *x)))
                        .collect::<Vec<_>>()
                };
                let same = overlap(&flat(rows), &flat(old));
                if n >= 4 && same >= 90 {
                    say(
                        "same-drop",
                        a,
                        s.line,
                        format!("{same}% over first {n} bars"),
                    );
                }
            }
            if c.band.keys().any(|w| bass(w)) {
                for (at, len) in gaps(&low, a, b) {
                    say("no-bass", at, s.line, format!("{len} bars"));
                }
                if low.range(a..b).next().is_some() {
                    for bar in a..b {
                        if !bottom.contains(&bar) {
                            say(
                                "hole",
                                bar,
                                s.line,
                                "no bass or kick in first 3/4 of bar".into(),
                            );
                        }
                    }
                }
            }
        }
        earlier.push((a, rows));
        if b - a < 8 {
            continue;
        }
        for (who, line) in &parts {
            let played: Vec<_> = line
                .iter()
                .filter(|h| h.at >= a * BAR && h.at < b * BAR)
                .collect();
            let mid = (a + b) * BAR / 2;
            if played.len() >= 8
                && played.iter().all(|h| h.end <= mid)
                && let Some(h) = played.last()
            {
                say(
                    "half",
                    mid / BAR,
                    h.line,
                    format!("{} {who} {} then none", s.role, played.len()),
                );
            }
        }
    }
    let mut next = 0;
    for (a, rows) in drums.windows(8).enumerate() {
        if a < next || rows.iter().any(Vec::is_empty) {
            continue;
        }
        if let Some(n) = [1, 2, 4]
            .into_iter()
            .find(|&n| rows.iter().zip(rows.iter().skip(n)).all(|(x, y)| x == y))
            && let Some(s) = c.sections.iter().find(|s| (s.from..s.to).contains(&a))
        {
            say("drums", a, s.line, format!("period {n} for 8 bars"));
            next = a + 8;
        }
    }
    (flags, print)
}

// A planted chart through exactly the same detectors as the shelf.
fn prove() -> Result<(), String> {
    if overlap(&[1, 2], &[1, 2]) != 100
        || overlap(&[1, 2], &[1, 1, 2]) != 80
        || overlap(&[1, 1, 2], &[1, 2]) != 80
    {
        return Err("bad overlap on repeated attacks".into());
    }
    let mut c = Chart {
        hits: Vec::new(),
        written: BTreeSet::new(),
        scale: 1,
        band: BTreeMap::from([("missing", 1), ("bass", 2)]),
        other: BTreeMap::new(),
        sections: Vec::new(),
    };
    for (i, role) in ["full", "quiet", "full", "close"].into_iter().enumerate() {
        c.sections.push(Section {
            from: i * 8,
            to: i * 8 + 8,
            line: 10 + i as u32,
            stabs: (i == 0).then_some(11),
            role: role.to_owned(),
        });
    }
    c.other.insert("deck", (0..4).collect());
    let hit = |at, who, voice| Hit {
        at,
        end: at + BAR / 2,
        who,
        voice,
        line: 3,
        tune: None,
        chord: 0,
    };
    for i in (0..4).chain(8..32) {
        let at = i * BAR;
        c.hits.push(hit(at, "kit", Voice::Kick));
        for (who, p) in [("a", 60), ("b", 61), ("c", 72)] {
            c.hits.push(hit(at, who, Voice::Note(p)));
        }
    }
    for i in 0..8 {
        c.hits.push(hit(i * BAR / 2, "bass", Voice::Note(24)));
    }
    c.hits.push(hit(0, "quiet-kit", Voice::Drum("g")));
    for p in 70..83 {
        c.hits.push(hit(0, "tutti", Voice::Note(p)));
    }
    c.hits.push(Hit {
        tune: Some((3, 8)),
        ..hit(31 * BAR, "tail", Voice::Note(67))
    });
    c.hits.sort_by_key(|h| h.at);
    let (_, print) = hunt(&c, &[]);
    let (flags, _) = hunt(&c, &print);
    for k in [
        "idle",
        "empty",
        "copy",
        "same-drop",
        "under28",
        "no-bass",
        "hole",
        "deck-stop",
        "ghost",
        "octave",
        "semitone",
        "outside",
        "half",
        "neighbour",
        "drums",
        "cut",
        "crowded",
        "stuck",
    ] {
        if !flags.iter().any(|f| f.kind == k) {
            return Err(format!("missed planted {k}"));
        }
    }
    // Same section boundaries; a different note every bar and a regular
    // backbeat that changes before eight. No note cuts across the next.
    c.band = BTreeMap::from([("kit", 1), ("bass", 2)]);
    c.hits.clear();
    c.other.insert("deck", (0..8).collect());
    c.scale = 0xfff;
    for i in 0..32 {
        c.hits
            .push(hit(i * BAR, "bass", Voice::Note(28 + i as i32)));
        c.hits.push(hit(i * BAR + i % 3, "kit", Voice::Snare));
    }
    c.written.insert(("kit", 0));
    c.hits.insert(1, hit(0, "kit", Voice::Drum("g")));
    let (unexpected, _) = hunt(&c, &print);
    if !unexpected.is_empty() {
        return Err(format!("flags on control: {unexpected:?}"));
    }
    println!("Found all 18 planted faults, none on control");
    Ok(())
}

fn save(style: &str, p: &Piece, c: &Chart<'_>) -> std::io::Result<()> {
    let mut out = BufWriter::new(std::fs::File::create(format!(
        "hunt/{}-{style}-{}.txt",
        p.genre, p.number
    ))?);
    for (i, line) in p.page.lines().enumerate() {
        writeln!(out, "{:3} {line}", i + 1)?;
    }
    for v in &p.versions {
        writeln!(
            out,
            "b{} L{} {} -> {}",
            v.from + 1.0,
            v.by.0,
            v.said,
            v.text
        )?;
    }
    for s in &c.sections {
        writeln!(out, "\n{} {}-{} L{}", s.role, s.from + 1, s.to, s.line)?;
        for b in s.from..s.to {
            let mut row = BTreeMap::<_, Vec<String>>::new();
            for h in c.hits.iter().filter(|h| h.at / BAR == b) {
                let mark = match h.voice {
                    Voice::Kick => "K".into(),
                    Voice::Snare => "S".into(),
                    Voice::Drum(piece) => piece.into(),
                    Voice::Note(p) => p.to_string(),
                };
                row.entry(h.who)
                    .or_default()
                    .push(format!("{mark}@{}", h.at % BAR));
            }
            write!(out, "{:3}", b + 1)?;
            for (who, bars) in &c.other {
                if bars.contains(&b) {
                    write!(out, "  {who}:active")?;
                }
            }
            for (who, notes) in row {
                write!(out, "  {who}:{}", notes.join(","))?;
            }
            writeln!(out)?;
        }
    }
    out.flush()
}

// The final gate uses an exact range per genre, without a per-style cap.
// One mark per written bar, so a held line and a vanished line are distinct.
#[derive(Default)]
struct Probe {
    named: BTreeMap<usize, Vec<(String, u32)>>,
    loops: Vec<(f64, u32, String, f64)>,
    pages: BTreeMap<usize, u32>,
}

thread_local! {static TRACE: RefCell<Probe> = RefCell::new(Probe::default());}

fn original(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, what: &str) -> R<Value> {
    let Some(Value::Prim(f)) = here.names.get(what) else {
        return call.fault("missing primitive");
    };
    f(ev, call, x, here)
}

fn see_section(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let at = here.world.now.to_f64().round() as usize;
    let page = |n: &Node| {
        vau::eval::version_of(&n.at)
            .and_then(|i| ev.song.versions.get(i))
            .map_or(n.at.line, |v| v.line)
    };
    TRACE.with_borrow_mut(|t| {
        t.pages.insert(at, page(call));
        let named = t.named.entry(at).or_default();
        for line in x {
            if let Some(who) = line.head()
                && ev.song.players.iter().any(|p| &*p.name == who)
            {
                named.push((who.to_owned(), page(line)));
            }
        }
    });
    original(ev, call, x, here, "real-section")
}

// Wrap a pass of the actual loop primitive, not the entire cropped loop.
fn see_loop(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut head = call.clone();
    head.form = Form::Word("measure-pass".into());
    let mut all = vec![head];
    all.extend_from_slice(x);
    let wrapped = Node {
        at: call.at.clone(),
        form: Form::List(all.into()),
    };
    original(ev, call, &[wrapped], here, "real-loop")
}
fn measure(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let m = ev.in_turn(x, here)?;
    if ev.on_page(&call.at) {
        let t = here.world.now.to_f64();
        let line = vau::eval::version_of(&call.at)
            .and_then(|i| ev.song.versions.get(i))
            .map_or(call.at.line, |v| v.line);
        let what = format!(
            "{} {}",
            here.world.who.as_deref().unwrap_or("-"),
            x.first().map(ToString::to_string).unwrap_or_default()
        );
        TRACE.with_borrow_mut(|p| p.loops.push((t, line, what, m.len.0.to_f64())));
    }
    Ok(Value::Music(Rc::new(m)))
}
fn probe(p: &Piece, song: &vau::play::Song) -> Result<Probe, String> {
    TRACE.with_borrow_mut(|p| *p = Probe::default());
    let mut ev = Eval::new(Box::new(vau::shelf));
    ev.page = "page".into();
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(vau::WORDS, &words).map_err(|e| e.to_string())?;
    for name in ["section", "loop"] {
        let orig = ev.lookup(name, &words).ok_or("no primitive")?;
        words.names.set(format!("real-{name}").into(), orig);
    }
    words.names.set("section".into(), Value::Prim(see_section));
    words.names.set("loop".into(), Value::Prim(see_loop));
    words.names.set("measure-pass".into(), Value::Prim(measure));
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    ev.text("page", &p.page, &here).map_err(|e| e.to_string())?;
    if song.music.events != ev.song.music.events {
        return Err("metering changed events".into());
    }
    Ok(TRACE.with_borrow_mut(std::mem::take))
}

fn gate(p: &Piece, c: &Chart<'_>, song: &vau::play::Song, tr: &Probe) -> Vec<Flag> {
    let mut flags = Vec::new();
    let mut say = |kind, bar, line, why| {
        flags.push(Flag {
            kind,
            bar: bar + 1,
            line,
            why,
        })
    };
    let clock = &p.score.chart;
    let sec = 240.0 / clock.bpm.get();
    let seconds = clock.end.to_f64() * sec;
    if !(90.0..=225.0).contains(&seconds) {
        say("length", 0, c.sections[0].line, format!("{seconds:.2}s"));
    }
    let mut busy = c.other.clone();
    let meter = song.meter.to_f64();
    let end = song.music.len.0.to_f64();
    let bars = c.sections.last().map_or(0, |s| s.to);
    let slowed = (end - bars as f64 * meter - 1.0).abs() < 1e-6;
    let time = |written: f64| {
        let u = (written * meter - (end - 3.0)).max(0.0);
        written * meter + if slowed { u * u / 4.0 } else { 0.0 }
    };
    let last = time(bars as f64 - 1.0);
    if p.page.contains("(style concerto)") {
        let tick = |t: f64| (t * 3840.).round() as i64;
        for scene in song
            .music
            .events
            .iter()
            .filter(|e| matches!(e.what, What::Section { .. }))
        {
            let at = scene.at.to_f64();
            let end = at + scene.len.to_f64();
            for who in ["solo", "violins"] {
                let mut line = Vec::new();
                for (name, part) in p.score.parts() {
                    if name.split_whitespace().next() == Some(who) {
                        line.extend(
                            seated_notes(part)
                                .unwrap()
                                .into_iter()
                                .filter(|(t, _, _)| *t >= at && *t < end)
                                .map(|(t, len, pitch)| (tick(t - at), pitch, tick(len))),
                        );
                    }
                }
                line.sort();
                if !line.is_empty() {
                    println!(
                        "CTLINE {} {} {} {} {} {} {who} {line:?}",
                        p.number,
                        (at / meter).round() as usize + 1,
                        scene.by.line,
                        song.key,
                        tick(meter),
                        tick(end - at)
                    );
                }
            }
        }
    }
    let mut ranges = vec![(last, last)];
    for (_, part) in p.score.parts() {
        if let Some(notes) = seated_notes(part) {
            ranges.extend(notes.into_iter().map(|(t, len, _)| (t, t + len)));
        }
    }
    for e in &song.music.events {
        if matches!(e.what, What::Sweep { .. }) {
            ranges.push((e.at.to_f64(), e.at.to_f64() + e.len.to_f64()));
        }
    }
    let mut density = BTreeMap::new();
    for h in &c.hits {
        busy.entry(h.who)
            .or_default()
            .extend(h.at / BAR..h.end.div_ceil(BAR));
        let n = density.entry((h.who, h.at / BAR)).or_insert(0);
        *n += 1;
        if let Some(pitch) = h.pitch() {
            let tone = |q: i32| h.chord & (1 << q.rem_euclid(12)) != 0;
            if h.at % (BAR / 2) == 0 && !tone(pitch) && (tone(pitch - 1) || tone(pitch + 1)) {
                say(
                    "clash",
                    h.at / BAR,
                    h.line,
                    format!(
                        "{} midi={} tick={} length={} chord={:03x}",
                        h.who,
                        pitch,
                        h.at % BAR,
                        h.end - h.at,
                        h.chord
                    ),
                );
            }
            if !(24..=100).contains(&pitch) {
                say("pitch", h.at / BAR, h.line, format!("{} {pitch}", h.who));
            }
        } else {
            let at = time(h.at as f64 / BAR as f64);
            ranges.push((at, at));
        }
    }
    // Count the union of bars spanned by the player's seated notes,
    // including held bars but not a release exactly on the next downbeat.
    println!("PLAYED {} {bars}", p.number);
    if p.genre == "thall" {
        let low: BTreeSet<_> = busy
            .iter()
            .filter(|(w, _)| matches!(**w, "sub" | "bass"))
            .flat_map(|(_, b)| b.range(..bars).copied())
            .collect();
        println!("PRESENCE {} @low {}", p.number, low.len());
        for e in &song.music.events {
            if let What::Stands(ch) = e.what {
                println!(
                    "CHORD {} {} {} {}",
                    p.number,
                    e.at.to_f64() / meter,
                    ch.root,
                    ch.tones
                );
            }
        }
    }
    if p.genre == "witch house" {
        let kick: BTreeSet<_> = c
            .hits
            .iter()
            .filter(|h| h.voice == Voice::Kick)
            .map(|h| h.at)
            .collect();
        let sub: BTreeSet<_> = c
            .hits
            .iter()
            .filter(|h| h.who == "low808" && h.pitch().is_some())
            .map(|h| h.at)
            .collect();
        let both: Vec<_> = kick.intersection(&sub).copied().collect();
        let first = both
            .first()
            .map_or(-1., |at| time(*at as f64 / BAR as f64) * sec);
        let lost: Vec<_> = kick
            .symmetric_difference(&sub)
            .filter(|at| {
                let bar = **at / BAR;
                kick.range(bar * BAR..(bar + 1) * BAR).next().is_some()
                    && sub.range(bar * BAR..(bar + 1) * BAR).next().is_some()
            })
            .map(|at| at / BAR + 1)
            .collect();
        println!(
            "BLOW {} {} {} {} {} {first:.3} {lost:?}",
            p.number,
            p.page.lines().count(),
            kick.len(),
            sub.len(),
            both.len()
        );
    }
    let kicks: BTreeSet<_> = c
        .hits
        .iter()
        .filter(|h| h.voice == Voice::Kick && h.at / BAR < bars)
        .map(|h| h.at / BAR)
        .collect();
    println!("PRESENCE {} @kick {}", p.number, kicks.len());
    for (who, sounding) in &busy {
        println!(
            "PRESENCE {} {who} {}",
            p.number,
            sounding.range(..bars).count()
        );
    }
    ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut upto = 0.0f64;
    let line = |b: usize| tr.pages.range(..=b).next_back().map_or(1, |(_, l)| *l);
    for (at, to) in ranges {
        if at > last {
            break;
        }
        let gap = (at - upto) * sec;
        let b = (upto / meter) as usize;
        if gap > 2.0 + 1e-6 {
            say(
                "gap",
                b,
                line(b),
                format!("{gap:.3}s from {:.4}", 1.0 + upto / meter),
            );
        }
        upto = upto.max(to);
    }
    for ((who, b), n) in density {
        if n > 48 || (matches!(who, "lead" | "bass") && n > 16) {
            say("density", b, line(b), format!("{who} {n}"));
        }
    }
    for (at, l, who, len) in &tr.loops {
        let roll = [0.5, 0.25, 0.125].contains(len)
            && c.sections.windows(2).any(|w| {
                w[0].role == "rise"
                    && w[1].role == "full"
                    && w[0].from as f64 <= *at
                    && at + len <= w[0].to as f64
            });
        if !roll && ![1., 2., 4., 8.].contains(len) {
            say("loop", *at as usize, *l, format!("{who} {len}"));
        } else if let Some((&start, _)) = tr.pages.range(..=*at as usize).next_back()
            && (at - start as f64) % len != 0.0
        {
            say(
                "out-of-step",
                *at as usize,
                *l,
                format!("{who} {len} bars starts +{}", at - start as f64),
            );
        }
    }
    for s in &c.sections {
        let a = s.from;
        let b = s.to;
        if s.role == "full" {
            if !c
                .hits
                .iter()
                .any(|h| h.at == (a * BAR) && h.voice == Voice::Kick)
            {
                let next = c
                    .hits
                    .iter()
                    .find(|h| h.at >= a * BAR && h.at < b * BAR && h.voice == Voice::Kick)
                    .map(|h| h.at - a * BAR);
                say(
                    "kick",
                    a,
                    line(a),
                    format!("no seated kick at tick 0; next tick {next:?}"),
                );
            }
            if !c.hits.iter().any(|h| {
                h.at < (a + 1) * BAR
                    && h.end > a * BAR
                    && h.pitch().is_some_and(|q| bass(h.who) || q <= 47)
            }) {
                say("low", a, line(a), "no bass or pitch <=47 first bar".into());
            }
        }
        if let Some(named) = tr.named.get(&a) {
            for (who, l) in named {
                let active = busy
                    .get(who.as_str())
                    .and_then(|set| set.range(a..b).next_back());
                match active {
                    None => say("silent", a, *l, format!("{} {who}", s.role)),
                    Some(&end) if 2 * (end + 1) <= a + b => say(
                        "half",
                        end + 1,
                        *l,
                        format!("{} {who} b{}-{}", s.role, a + 1, b),
                    ),
                    _ => {}
                }
            }
        }
    }
    flags
}

// Try every edit for real, but replace the result at one invocation only.
// For repeated sections the same line can be rewritten inside a version;
// intercept it where `section` receives it, not in the parent phrase's text.
thread_local! {static SKIP: RefCell<Option<(usize,vau::Version)>>=const {RefCell::new(None)};}
fn undo_edit(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [code] = x else {
        return call.fault("audit undo expects code");
    };
    let target = SKIP.with_borrow(|s| {
        s.as_ref()
            .and_then(|(i, v)| (*i == ev.song.versions.len()).then(|| v.phrase.clone()))
    });
    if let Some(target) = target
        && let Some(Value::Phrase(was)) = here.names.get(&target)
    {
        return Ok(Value::Code(was.0.clone()));
    }
    ev.eval(code, here)
}
fn amend(n: &Node) -> Node {
    let mut node = n.clone();
    match n.head() {
        Some("song" | "until" | "at" | "every") => {
            node.form = Form::List(n.list().unwrap().iter().map(amend).collect())
        }
        Some("rewrite") => {
            let found = SKIP.with_borrow(|s| {
                s.as_ref().is_some_and(|(_, v)| {
                    v.by == (n.at.line, n.at.col)
                        && v.within == vau::eval::version_of(&n.at).map(|k| k as u32)
                        && n.to_string() == v.said
                })
            });
            if found {
                let mut items = n.list().unwrap().to_vec();
                items.push(Node {
                    at: n.at.clone(),
                    form: Form::Word("undo-edit".into()),
                });
                node.form = Form::List(items.into());
            }
        }
        _ => {}
    }
    node
}
fn selective(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let altered = x.iter().map(amend).collect::<Vec<_>>();
    original(ev, call, &altered, here, "real-section")
}
fn without(p: &Piece, i: usize, v: &vau::Version) -> R<vau::play::Song> {
    SKIP.with_borrow_mut(|s| *s = Some((i, v.clone())));
    let mut ev = Eval::new(Box::new(vau::shelf));
    ev.page = "page".into();
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(vau::WORDS, &words)?;
    let orig = ev.lookup("section", &words).unwrap();
    words.names.set("real-section".into(), orig);
    words.names.set("section".into(), Value::Prim(selective));
    words.names.set("undo-edit".into(), Value::Prim(undo_edit));
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    for node in vau::read::read("page", &p.page)? {
        ev.eval(&amend(&node), &here)?;
    }
    Ok(std::mem::take(&mut ev.song))
}

fn versions(p: &Piece, song: &vau::play::Song, deep: bool) -> Result<Vec<Flag>, String> {
    let mut seen = BTreeMap::new();
    let mut last = BTreeMap::new();
    let mut flags = Vec::new();
    for n in vau::read::read("page", &p.page).map_err(|e| e.to_string())? {
        if n.head() == Some("phrase")
            && let Some([_, who, body]) = n.list()
        {
            seen.insert((who.to_string(), body.to_string()), 0usize);
            last.insert(who.to_string(), body.to_string());
        }
    }
    let mut checked = 0;
    let meter = song.meter.to_f64();
    let mut covered = BTreeSet::new();
    for lit in &p.lit {
        if let Some(i) = lit.version {
            covered.insert(i as usize);
        }
    }
    for (i, v) in p.versions.iter().enumerate() {
        let bar = (v.from / meter).round() as usize + 1;
        let line = v
            .within
            .and_then(|j| p.versions.get(j as usize))
            .map_or(v.by.0, |parent| parent.line);
        let body = vau::read::read("v", &v.text).map_err(|e| e.to_string())?[0].to_string();
        let mut say = |kind, why| {
            flags.push(Flag {
                kind,
                bar,
                line,
                why,
            })
        };
        if let Some(was) = seen.insert((v.phrase.clone(), body.clone()), bar) {
            let same = last.get(&v.phrase) == Some(&body);
            say(
                if same { "unchanged" } else { "repeat" },
                format!("{} = b{was}", v.phrase),
            );
        }
        let previous = last.insert(v.phrase.clone(), body.clone());
        if !covered.contains(&i) && !body.starts_with("(then ") && !body.starts_with("(section ") {
            say("unlit", v.phrase.clone());
        }
        if deep {
            let other = match without(p, i, v) {
                Ok(s) => s,
                Err(e) => {
                    say("counter-refused", e.to_string());
                    continue;
                }
            };
            if let Some(prev) = previous
                && let Some(new) = other.versions.get(i)
            {
                let actual = vau::read::read("counter", &new.text).map_err(|e| e.to_string())?[0]
                    .to_string();
                if actual != prev {
                    say("counter-missed", v.said.clone());
                    continue;
                }
            }
            checked += 1;
            let end = p
                .versions
                .iter()
                .skip(i + 1)
                .find(|n| n.phrase == v.phrase)
                .map_or(f64::INFINITY, |n| n.from);
            let before = |e: &&vau::music::Event| e.at.to_f64() >= v.from && e.at.to_f64() < end;
            let a = song.music.events.iter().filter(before);
            let b = other.music.events.iter().filter(before);
            let equal = a.clone().count() == b.clone().count()
                && a.zip(b).all(|(a, b)| {
                    a.at == b.at && a.len == b.len && a.part == b.part && a.what == b.what
                });
            let other_score = vau::play::score(&other);
            if equal {
                let exact = other_score.is_ok_and(|(s, _)| {
                    s.parts() == p.score.parts() && s.chart.end == p.score.chart.end
                });
                say(
                    if exact { "inert" } else { "deferred" },
                    format!("{} {}", v.phrase, v.said),
                );
            } else if other_score
                .is_ok_and(|(s, _)| s.parts() == p.score.parts() && s.chart == p.score.chart)
            {
                say("seated-inert", format!("{} {}", v.phrase, v.said));
            }
        }
    }
    println!(
        "VERS {} {} {} {}",
        p.number,
        p.versions.len(),
        covered.len(),
        checked
    );
    Ok(flags)
}

fn planted() -> Result<(), Box<dyn std::error::Error>> {
    let page = r#"(phrase crooked (tune (1 12)))
(song witness (bpm 120) (key d minor)
  (players (lead epiano) (bass bassgtr) (drums tight-kit))
  (section 8 full
    (lead (loop crooked))
    (bass (rest 4))
    (drums (grid (snare "----x-----------"))))
  (section 8 still (lead (tune (1 4)))))"#;
    let song = vau::song("page", page, vau::shelf)?;
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let p = Piece {
        page: page.to_owned(),
        score,
        beats: vec![],
        lit: vec![],
        versions: vec![],
        steps: vec![],
        number: 0,
        name: "witness".into(),
        genre: "witness",
    };
    let tr = probe(&p, &song)?;
    let c = chart(&p, &song)?;
    let flags = gate(&p, &c, &song, &tr);
    for k in ["loop", "length", "silent", "half", "gap", "kick", "low"] {
        if !flags.iter().any(|f| f.kind == k) {
            return Err(format!("missing planted {k}: {flags:?}").into());
        }
    }
    println!("Planted 7 gate faults found");
    let page = r#"(use "forms") (use "rewriting")
(phrase theme (tune (1 2) (2 2)))
(phrase scene (section 4 full 0.7
    (every 2 (rewrite theme turned-round))
    (lead (loop theme))))
(song witness (bpm 120) (key d minor)
    (players (lead epiano))
    (until 12 bars scene (rewrite scene (hotter 0.1))))"#;
    let song = vau::song("page", page, vau::shelf)?;
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let p = Piece {
        page: page.to_owned(),
        score,
        versions: song.versions.clone(),
        ..p
    };
    let tr = probe(&p, &song)?;
    assert_eq!(tr.pages.keys().copied().collect::<Vec<_>>(), [0, 4, 8]);
    assert_eq!(tr.named[&8][0].0, "lead");
    assert_eq!(
        p.versions.iter().map(|v| v.from).collect::<Vec<_>>(),
        [2., 4., 6., 8., 10.]
    );
    for (i, v) in p.versions.iter().enumerate() {
        let other = without(&p, i, v)?;
        assert!(
            other.versions[..i]
                .iter()
                .zip(&p.versions[..i])
                .all(|(o, v)| o.text == v.text && o.from == v.from)
        );
        assert_ne!(other.versions[i].text, v.text);
        assert_ne!(other.music.events, song.music.events);
    }
    println!("Verified named sections, until and every: 3 sections; each of 5 rewrites isolated");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let from: u64 = args.next().ok_or("hunt FROM TO [genre...]")?.parse()?;
    let to: u64 = args.next().ok_or("hunt FROM TO [genre...]")?.parse()?;
    let mut genres: Vec<_> = args.collect();
    let deep = !genres.iter().any(|s| s == "quick");
    genres.retain(|s| s != "quick");
    if genres.is_empty() {
        genres.push("living".into());
    }
    prove()?;
    planted()?;
    std::fs::create_dir_all("hunt")?;
    let mut out = BufWriter::new(std::fs::File::create("flags.tsv")?);
    let mut contours = BufWriter::new(std::fs::File::create("contour.tsv")?);
    let mut seen = BTreeMap::new();
    for input in genres {
        let genre = input.replace('_', " ");
        let mut summary = BTreeMap::<_, BTreeSet<_>>::new();
        let mut loops = 0;
        let mut sections = 0;
        let mut passed = 0;
        for n in from..to {
            let result = if genre == "living" {
                vau::living(n)
            } else if let Some((genre, style)) = genre.split_once('/') {
                vau::styled(genre, style, n)
            } else {
                vau::piece(&genre, n)
            };
            let p = match result {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {input} {n} {e}");
                    continue;
                }
            };
            let song = vau::song("page", &p.page, vau::shelf)?;
            let style = input
                .split_once('/')
                .map(|(_, s)| s)
                .or_else(|| {
                    p.page
                        .split_once("(style ")
                        .and_then(|(_, r)| r.split_once(')'))
                        .map(|(s, _)| s)
                })
                .unwrap_or("?");
            if let Err(e) = contour::run(&p.page, n, style, &mut contours) {
                println!("CONTERR {input} {n} {e}");
            }
            if style == "fugue"
                && let Err(e) = fugue_audit(&p, &song)
            {
                println!("FUGUEERR {n} {e}");
            }
            let c = match chart(&p, &song) {
                Ok(c) => c,
                Err(e) => {
                    println!("CHARTERR {input} {n} {e}");
                    continue;
                }
            };
            let tr = probe(&p, &song).unwrap_or_else(|e| {
                println!("PROBE {input} {n} {e}");
                Probe::default()
            });
            loops += tr.loops.len();
            sections += tr.pages.len();
            let mut flags = gate(&p, &c, &song, &tr);
            if !p.versions.is_empty() {
                flags.extend(versions(&p, &song, deep)?);
            }
            if deep {
                shared::survey(&p, &song, style, &mut flags);
            }
            let duration = p.score.chart.end.to_f64() * 240. / p.score.chart.bpm.get();
            println!(
                "CASE {input} {n} {style} {duration:.3}s {} sections",
                c.sections.len()
            );
            let print: Vec<_> = c
                .hits
                .iter()
                .map(|h| (h.at, h.end, h.who.to_owned(), h.voice))
                .collect();
            if let Some(prev) = seen.insert(print, (input.clone(), n)) {
                flags.push(Flag {
                    kind: "same-song",
                    bar: 1,
                    line: 1,
                    why: format!("{prev:?}"),
                });
            }
            let end = c.sections.last().unwrap().to;
            let start = (end - 2) * BAR;
            let ending: Vec<_> = c
                .hits
                .iter()
                .filter(|h| h.end > (end - 1) * BAR)
                .filter_map(|h| {
                    Some((
                        h.who,
                        h.at % BAR,
                        (h.pitch()? - song.key).rem_euclid(12),
                        h.chord,
                    ))
                })
                .collect();
            println!("CLOSE {n} {} {ending:?}", song.key);
            if style == "war" {
                for v in &p.versions {
                    if v.phrase == "front" {
                        println!("FRONT {n} {} {} {}", song.meter.to_f64(), v.from, v.said);
                    }
                }
                for scene in &c.sections {
                    if scene.role == "full" {
                        let m = song.meter.to_f64();
                        let steps: Vec<_> = p
                            .beats
                            .iter()
                            .filter(|b| {
                                b.at >= scene.from as f64 * m
                                    && b.at < scene.to as f64 * m
                                    && (b.who == "saw" || matches!(b.what, Sound::Kick))
                            })
                            .map(|b| ((b.at / m - scene.from as f64) * m * 16., &b.who))
                            .collect();
                        println!("BATTLE {n} {} {} {m} {steps:?}", scene.from, scene.to);
                    }
                }
            }
            let final_at = c
                .hits
                .iter()
                .filter(|h| h.pitch().is_some())
                .map(|h| h.at)
                .max()
                .unwrap();
            let final_notes: Vec<_> = c
                .hits
                .iter()
                .filter(|h| h.at == final_at)
                .filter_map(|h| Some((h.who, h.at % BAR, (h.pitch()? - song.key).rem_euclid(12))))
                .collect();
            println!("ENDING {style} {n} {} {final_notes:?}", song.key);
            let heat = song
                .music
                .events
                .iter()
                .filter_map(|e| {
                    if let What::Section { heat, .. } = &e.what {
                        Some(*heat)
                    } else {
                        None
                    }
                })
                .next_back()
                .unwrap();
            let harmony: Vec<_> = song
                .music
                .events
                .iter()
                .filter_map(|e| {
                    if let What::Stands(ch) = &e.what {
                        Some((
                            e.at.to_f64() / song.meter.to_f64(),
                            (ch.root - song.key).rem_euclid(12),
                            ch.tones,
                        ))
                    } else {
                        None
                    }
                })
                .collect();
            if let Some((_, root, mask)) = harmony.iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
                println!("LASTCHORD {style} {n} {root} {mask}");
            }
            let mut roots = Vec::new();
            for b in end - 2..end {
                roots.push(
                    harmony
                        .iter()
                        .filter(|(a, _, _)| *a <= b as f64)
                        .max_by(|a, b| a.0.total_cmp(&b.0))
                        .map_or(-1, |v| v.1),
                );
            }
            let tail: Vec<_> = c
                .hits
                .iter()
                .filter(|h| h.end > start)
                .map(|h| {
                    (
                        h.who,
                        h.at as i64 - start as i64,
                        h.end - start,
                        h.pitch().map_or(-1, |x| (x - song.key).rem_euclid(12)),
                        format!("{:?}", h.voice),
                    )
                })
                .collect();
            println!(
                "RING {style} {n} {heat} {} {} {} {tail:?}",
                roots[0],
                roots[1],
                p.score.chart.end.to_f64() - end as f64
            );
            if genre.starts_with("dubstep")
                || deep
                || n < from + 2
                || flags.iter().any(|f| {
                    matches!(
                        f.kind,
                        "gap" | "low" | "kick" | "silent" | "inert" | "length"
                    ) || !summary.contains_key(f.kind)
                })
            {
                save(style, &p, &c)?;
            }
            passed += 1;
            for f in &flags {
                let cases = summary.entry(f.kind).or_default();
                if cases.len() < 3 && !cases.contains(&n) {
                    println!(
                        "FLAG {input} {n} {} b{} L{} {}",
                        f.kind, f.bar, f.line, f.why
                    );
                }
                cases.insert(n);
                writeln!(
                    out,
                    "{input}\t{n}\t{}\t{}\t{}\t{}",
                    f.kind, f.bar, f.line, f.why
                )?;
            }
        }
        let counts: BTreeMap<_, _> = summary.iter().map(|(kind, ns)| (kind, ns.len())).collect();
        println!(
            "Summary {input} {from}..{to}: {passed} scored; {loops} loop passes, {sections} sections. Songs flagged: {counts:?}"
        );
    }
    out.flush()?;
    contours.flush()?;
    Ok(())
}

// Hand pages do not have radio numbers. Read the exact files, preserving
// their line numbers, and use the public evaluator for lights and strokes.
pub fn hand(name: &'static str, page: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut ev = Eval::new(Box::new(vau::shelf));
    ev.page = "page".into();
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(vau::WORDS, &words)?;
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    ev.text("page", page, &here)?;
    let song = vau::song("page", page, vau::shelf)?;
    assert_eq!(ev.song.music.events, song.music.events);
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let mut beats = Vec::new();
    for player in &song.players {
        let own = vau::music::Music {
            len: song.music.len,
            events: song
                .music
                .events
                .iter()
                .filter(|e| e.part.as_ref() == Some(&player.name))
                .cloned()
                .collect(),
            told: vec![],
        };
        for (at, drum, _) in vau::tape::strokes(&own).map_err(|e| e.0)? {
            let what = match drum {
                node::Drum::Kick => Sound::Kick,
                node::Drum::Snare | node::Drum::Clap => Sound::Snare,
                _ => Sound::Drum,
            };
            beats.push(vau::Beat {
                at,
                who: player.name.to_string(),
                what,
            });
        }
    }
    let mut told = std::mem::take(&mut ev.song.music.told);
    told.extend(ev.song.music.lights());
    let lit = told
        .iter()
        .filter(|t| t.wrote.is_none())
        .map(|t| vau::Lit {
            line: t.site.line,
            col: t.site.col,
            from: t.at.to_f64(),
            to: t.at.to_f64() + t.len.to_f64(),
            who: t.who.as_ref().map(ToString::to_string),
            version: vau::eval::version_of(&t.site).map(|i| i as u32),
        })
        .collect();
    let p = Piece {
        page: page.to_owned(),
        score,
        beats,
        lit,
        steps: vec![],
        versions: song.versions.clone(),
        number: 0,
        name: name.to_string(),
        genre: name,
    };
    let tr = probe(&p, &song)?;
    let c = chart(&p, &song)?;
    std::fs::create_dir_all("hunt")?;
    save(name, &p, &c)?;
    let mut flags = gate(&p, &c, &song, &tr);
    flags.extend(versions(&p, &song, true)?);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("flags.tsv")?;
    for f in flags {
        writeln!(
            file,
            "{name}\t0\t{}\t{}\t{}\t{}",
            f.kind, f.bar, f.line, f.why
        )?;
    }
    let mut all = BTreeSet::new();
    let mut lead = BTreeSet::new();
    let mut count = 0;
    for s in &c.sections {
        let notes = c
            .hits
            .iter()
            .filter(|h| h.at >= s.from * BAR && h.at < s.to * BAR);
        let row: Vec<_> = notes
            .map(|h| (h.at - s.from * BAR, h.end - h.at, h.who, h.voice))
            .collect();
        let tune: Vec<_> = row.iter().filter(|t| t.2 == "lead").copied().collect();
        if !tune.is_empty() {
            lead.insert(tune);
        }
        if s.role == "full" {
            all.insert(row);
            count += 1;
        }
    }
    println!(
        "Summary {name}: {:.3}s {} sections, {} passes, {} of {count} full hit grids, {} lead grids",
        p.score.chart.end.to_f64() * 240. / p.score.chart.bpm.get(),
        c.sections.len(),
        tr.loops.len(),
        all.len(),
        lead.len()
    );
    Ok(())
}

/// Compare heard and written melodic direction.
#[allow(dead_code)]
pub mod contour {
    use compose::vau::{
        self,
        eval::{Eval, Here, Names, R, Value},
        music::What,
        play::Song,
        read::{Form, Node},
    };
    use std::{
        collections::BTreeMap,
        io::{BufWriter, Write},
        rc::Rc,
    };
    type Any<T> = Result<T, Box<dyn std::error::Error>>;
    const VOICES: [&str; 12] = [
        "lead", "bow", "solo", "treble", "alto", "tenor", "violins", "upper", "second", "saw",
        "wub", "guitars",
    ];
    fn unsnap(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
        let Some(Value::Prim(tune)) = here.names.get("real-tune") else {
            return call.fault("missing tune");
        };
        let mut v = tune(ev, call, x, here)?;
        if let Value::Music(m) = &mut v {
            use vau::music::Pull;
            for e in &mut Rc::make_mut(m).events {
                if e.pull == Pull::Settles {
                    e.pull = Pull::Free;
                }
            }
        }
        Ok(v)
    }
    fn written(page: &str) -> R<Song> {
        let mut ev = Eval::new(Box::new(vau::shelf));
        ev.page = "page".into();
        let words = Here {
            names: Rc::new(Names::default()),
            world: Rc::default(),
        };
        ev.learn(vau::WORDS, &words)?;
        let f = ev.lookup("tune", &words).unwrap();
        words.names.set("real-tune".into(), f);
        words.names.set("tune".into(), Value::Prim(unsnap));
        let here = Here {
            names: Names::under(&words.names),
            ..words
        };
        ev.text("page", page, &here)?;
        let mut song = std::mem::take(&mut ev.song);
        let mut first = BTreeMap::new();
        for t in &song.music.told {
            if let Some(i) = t.made {
                let at = first.entry(i).or_insert(t.at);
                *at = (*at).min(t.at);
            }
        }
        for (i, at) in first {
            if let Some(v) = song.versions.get_mut(i) {
                v.from = at.to_f64();
            }
        }
        Ok(song)
    }
    fn melody(song: &Song, who: &str) -> Vec<(f64, i32, String)> {
        let mut v = Vec::new();
        for e in &song.music.events {
            if e.part.as_deref() != Some(who) {
                continue;
            }
            if let What::Note { pitch, .. } = e.what {
                let muted = song.music.events.iter().any(|x| match &x.what {
                    What::Hush => x.at <= e.at && x.at.to_f64() + x.len.to_f64() > e.at.to_f64(),
                    What::Out(names) => {
                        names.iter().any(|w| &**w == who)
                            && x.at <= e.at
                            && x.at.to_f64() + x.len.to_f64() > e.at.to_f64()
                    }
                    _ => false,
                });
                if muted {
                    continue;
                }
                let label = match vau::eval::version_of(&e.by) {
                    Some(k) => format!("v{k}:{}", song.versions[k].phrase),
                    None => format!("L{}", e.by.line),
                };
                v.push((e.at.to_f64(), pitch.round() as i32, label));
            }
        }
        v.sort_by(|x, y| x.0.total_cmp(&y.0));
        v
    }
    fn shape(ns: &[i32]) -> String {
        ns.windows(2)
            .map(|w| match w[0].cmp(&w[1]) {
                std::cmp::Ordering::Less => '+',
                std::cmp::Ordering::Greater => '-',
                _ => '=',
            })
            .collect()
    }
    pub fn run(page: &str, n: u64, style: &str, out: &mut impl Write) -> Any<()> {
        let song = vau::song("page", page, vau::shelf)?;
        let raw = written(page)?;
        if song.versions != raw.versions {
            println!("DIVERGED {style} {n} versions");
        }
        let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
        let meter = song.meter.to_f64();
        let bars = (song.music.len.0.to_f64() / meter).round() as usize;
        type Rows = BTreeMap<usize, (Vec<i32>, Vec<i32>, Vec<i32>, Vec<String>)>;
        let mut main = Rows::new();
        for who in VOICES {
            let mut rows = Rows::new();
            let a = melody(&raw, who);
            let b = melody(&song, who);
            if !a.iter().map(|e| e.0).eq(b.iter().map(|e| e.0)) {
                println!("DIVERGED {style} {n} {who} attacks");
            }
            let bar = |t: f64| (t / meter + 1e-8).floor() as usize;
            for (t, p, site) in a {
                let row = rows.entry(bar(t)).or_default();
                row.0.push(p);
                if !row.3.contains(&site) {
                    row.3.push(site);
                }
            }
            for (t, p, _) in b {
                rows.entry(bar(t)).or_default().1.push(p);
            }
            let mut seated = Vec::new();
            for (name, part) in score.parts() {
                if name.split_whitespace().next() == Some(who) {
                    seated.extend(
                        super::seated_notes(part).ok_or_else(|| format!("unknown {name}"))?,
                    );
                }
            }
            seated.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (t, _, p) in seated {
                rows.entry(bar(t)).or_default().2.push(p);
            }
            for (bar, row) in rows {
                let primary = if let std::collections::btree_map::Entry::Vacant(e) = main.entry(bar)
                {
                    e.insert(row.clone());
                    1
                } else {
                    0
                };
                let (a, b, c, sites) = row;
                writeln!(
                    out,
                    "{style}\t{n}\t{}\t{who}\t{primary}\t{}\t{}\t{}\t{}\t{a:?}\t{b:?}\t{c:?}",
                    bar + 1,
                    sites.join(","),
                    shape(&a),
                    shape(&b),
                    shape(&c)
                )?;
            }
        }
        println!("BARS {style} {n} {bars} {}", main.len());
        Ok(())
    }
    pub fn command() -> Any<()> {
        let mut args = std::env::args().skip(1);
        let target = args.next().unwrap();
        let mut out = BufWriter::new(std::fs::File::create("contour.tsv")?);
        // A bare fifth supplies its in-key third; degrees 1 and 3 are
        // both stable. Degree 2 settles only on the strong first attack.
        let control = r#"(phrase theme (tune (2 1) (2 1) (3 1) (2 1))) (song control (bpm 120) (key d minor) (players (lead epiano)) (section 1 full (over (chords (1 1 open))) (lead theme)))"#;
        let pitches = |s: &Song| {
            melody(s, "lead")
                .into_iter()
                .map(|e| e.1)
                .collect::<Vec<_>>()
        };
        let raw = pitches(&written(control)?);
        let actual = pitches(&vau::song("page", control, vau::shelf)?);
        assert_eq!(raw, [64, 64, 65, 64]);
        assert_eq!(actual, [65, 64, 65, 64]);
        assert_ne!(shape(&raw), shape(&actual));
        let stable = control.replacen("(2 1)", "(1 1)", 1);
        assert_eq!(shape(&pitches(&written(&stable)?)), "++-");
        assert_eq!(
            shape(&pitches(&vau::song("page", &stable, vau::shelf)?)),
            "++-"
        );
        println!("CONTROL {raw:?} -> {actual:?}; stable ++-");
        let mut count = 0;
        if target == "hands"
            || (target == "living" && std::path::Path::new("../audio/compose/songs/hand").exists())
        {
            for name in ["glass-engine", "iron-tide", "lamp-river"] {
                run(
                    &std::fs::read_to_string(format!("../audio/compose/songs/hand/{name}.vau"))?,
                    0,
                    name,
                    &mut out,
                )?;
                count += 1;
            }
        }
        if target != "hands" {
            let from: u64 = args.next().unwrap().parse()?;
            let to: u64 = args.next().unwrap().parse()?;
            for n in (from..to).chain(args.map(|a| a.parse().unwrap())) {
                let page = if target == "living" {
                    vau::living(n)?.page
                } else {
                    let (g, s) = target.split_once('/').unwrap();
                    vau::styled(g, s, n)?.page
                };
                let kind = page
                    .split_once("(style ")
                    .and_then(|(_, tail)| tail.split_once(')'))
                    .map_or(target.as_str(), |(s, _)| s);
                run(&page, n, kind, &mut out)?;
                count += 1;
            }
        }
        out.flush()?;
        println!("Summary {target} {count} pages");
        Ok(())
    }
}
fn fugue_audit(p: &Piece, s: &vau::play::Song) -> Result<(), String> {
    let trees = vau::read::read("page", &p.page).map_err(|e| e.to_string())?;
    let key = trees
        .iter()
        .find(|t| t.head() == Some("song"))
        .and_then(Node::list)
        .and_then(|l| l.iter().find(|n| n.head() == Some("key")))
        .ok_or("no key")?;
    let state = |name: &str, at: f64| -> Option<Node> {
        if let Some(v) = p
            .versions
            .iter()
            .rfind(|v| v.phrase == name && v.from <= at + 1e-7)
        {
            return vau::read::read("v", &v.text).ok()?.into_iter().next();
        }
        trees
            .iter()
            .find(|t| {
                t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some(name)
            })?
            .list()?
            .get(2)
            .cloned()
    };
    let mut notes = Vec::new();
    let mut sections = Vec::new();
    for e in &s.music.events {
        let at = e.at.to_f64();
        let end = at + e.len.to_f64();
        match e.what {
            What::Note { pitch, .. } => notes.push((
                at,
                end,
                e.part.as_deref().unwrap_or(""),
                pitch.round() as i32,
            )),
            What::Section { .. } => sections.push((at, end, e.by.line)),
            _ => (),
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    sections.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut before = [None::<i32>; 4];
    let (mut pairs, mut sour, mut mov, mut par) = (0, 0, 0, 0);
    for k in 0..(s.music.len.0.to_f64() * 4.) as usize {
        let at = k as f64 / 4. + 1e-6;
        let now = ["treble", "alto", "tenor", "bass"].map(|who| {
            notes
                .iter()
                .filter(|n| n.2 == who && n.0 <= at && at < n.1)
                .map(|n| n.3)
                .max()
        });
        for i in 0..4 {
            for j in i + 1..4 {
                let (Some(a), Some(b)) = (now[i], now[j]) else {
                    continue;
                };
                pairs += 1;
                let ic = (a - b).abs() % 12;
                if matches!(ic, 1 | 2 | 6 | 10 | 11) {
                    sour += 1;
                }
                if let (Some(x), Some(y)) = (before[i], before[j])
                    && x != a
                    && y != b
                {
                    mov += 1;
                    if (x - y).abs() % 12 == ic
                        && matches!(ic, 0 | 7)
                        && (a - x).signum() == (b - y).signum()
                    {
                        par += 1;
                    }
                }
            }
        }
        before = now;
    }
    let tick = |v: f64| (v * 3840.).round() as i64;
    let mut entries = Vec::new();
    let mut grates = 0;
    let mut wrong = 0;
    let mut total = 0;
    for (start, end, line) in sections {
        let cast = state("cast", start).ok_or("cast")?;
        for item in cast.list().ok_or("cast list")?.iter().skip(1) {
            let Some([who, does]) = item.list() else {
                continue;
            };
            if who.word() == Some("bass") && does.word() == Some("pedal") {
                grates += notes
                    .iter()
                    .filter(|n| {
                        n.0 >= start
                            && n.0 < end
                            && n.2 != "bass"
                            && n.1 - n.0 > 0.249
                            && (n.3 - s.key).rem_euclid(12) == 8
                    })
                    .count();
            }
            if does.word() != Some("subject") {
                continue;
            }
            let src = state("subject", start).ok_or("subject")?;
            let single = format!(
                "(song t (bpm 100) {key} (players (lead cello)) (section 16 full (lead (free {src}))))"
            );
            let expect = vau::song("probe", &single, vau::shelf).map_err(|e| e.to_string())?;
            let expected: Vec<_> = expect
                .music
                .events
                .iter()
                .filter_map(|e| match e.what {
                    What::Note { pitch, .. } => Some((
                        tick(e.at.to_f64()),
                        tick(e.len.to_f64()),
                        pitch.round() as i32,
                    )),
                    _ => None,
                })
                .collect();
            let span = expected.last().map_or(0, |n| n.0 + n.1);
            let actual: Vec<_> = notes
                .iter()
                .filter(|n| {
                    Some(n.2) == who.word() && n.0 >= start && n.0 < end && tick(n.0 - start) < span
                })
                .map(|n| (tick(n.0 - start), tick(n.1 - n.0), n.3))
                .collect();
            let offset = actual
                .first()
                .zip(expected.first())
                .map_or(1, |(a, b)| a.2 - b.2);
            let bad = actual
                .iter()
                .zip(&expected)
                .filter(|(a, b)| {
                    a.0 != b.0 || a.1 != b.1 || a.2 - b.2 != offset || offset % 12 != 0
                })
                .count()
                + actual.len().abs_diff(expected.len());
            total += expected.len();
            wrong += bad;
            if bad > 0 {
                println!(
                    "ENTRY {} b{} L{} {} bad {} {actual:?} {expected:?}",
                    p.number,
                    start + 1.,
                    line,
                    who,
                    bad
                );
            }
            entries.push((start, who.to_string(), actual));
        }
    }
    let first = entries.first().ok_or("no entries")?;
    let last = entries.last().unwrap();
    let shift = last
        .2
        .first()
        .zip(first.2.first())
        .map_or(1, |(a, b)| a.2 - b.2);
    let home = shift % 12 == 0
        && first.2.len() == last.2.len()
        && first
            .2
            .iter()
            .zip(&last.2)
            .all(|(a, b)| a.0 == b.0 && a.1 == b.1 && b.2 - a.2 == shift);
    println!(
        "FUGUE {} {pairs} {sour} {mov} {par} {total} {wrong} {grates} {home} {shift} {} {} {} {}",
        p.number,
        entries.len(),
        last.0 + 1.,
        first.1,
        last.1
    );
    Ok(())
}

// Style laws shared with growing.rs
mod shared {
    use super::*;
    use compose::vau::{eval::version_of, facts, play, read::read, shelf, song};
    type Wrong = Option<String>;
    fn phrases(p: &Piece) -> BTreeMap<String, Node> {
        (read("page", &p.page).unwrap().iter())
            .filter(|t| t.head() == Some("phrase"))
            .map(|t| match t.list().unwrap() {
                [_, name, body, ..] => (name.to_string(), body.clone()),
                other => panic!("not a phrase: {other:?}"),
            })
            .collect()
    }

    fn words(n: &Node, out: &mut Vec<String>) {
        out.extend(n.word().map(str::to_owned));
        let skip = if n.head() == Some("rewrite") { 2 } else { 0 };
        for x in n.list().unwrap_or_default().iter().skip(skip) {
            words(x, out);
        }
    }

    /// Nothing is prepared: the page has no second way of anything ready.
    fn nothing_is_prepared(p: &Piece) -> Wrong {
        let mut pending = Vec::new();
        let mut left = phrases(p);
        if let Some(other) = left.keys().find(|w| w.starts_with("other-")) {
            return Some(format!("`{other}` is on the page"));
        }
        for t in read("page", &p.page).unwrap() {
            if t.head() == Some("song") {
                words(&t, &mut pending);
            }
        }
        // Rewriting a spare phrase does not count as playing it.
        while let Some(name) = pending.pop() {
            if name.starts_with("other-") {
                return Some(format!("`{name}` is on the page"));
            }
            if let Some(body) = left.remove(&name) {
                words(&body, &mut pending);
                // A player in a rewritten weave may be the first to name a
                // counter-subject. Follow only versions of reachable phrases.
                for v in p.versions.iter().filter(|v| v.phrase == name) {
                    words(&read("version", &v.text).unwrap()[0], &mut pending);
                }
            }
        }
        left.keys()
            .next()
            .map(|w| format!("`{w}` prepared but never used"))
    }

    fn after_one_minute(p: &Piece, played: &play::Song) -> (usize, usize, usize, usize) {
        let mut by = 0;
        let mut line = 0;
        let mut either = 0;
        let mut total = 0;
        let mut attacks = BTreeMap::new();
        let mut reads = Vec::new();
        for e in &played.music.events {
            let Some(who) = e.part.as_deref() else {
                continue;
            };
            let at = e.at.to_f64();
            match e.what {
                What::Read(_) => reads.push((who, at, at + e.len.to_f64(), e)),
                What::Hit { .. } | What::Note { .. } => attacks
                    .entry((who, at.to_bits()))
                    .or_insert_with(Vec::new)
                    .push(e),
                _ => (),
            }
        }
        for b in p
            .beats
            .iter()
            .filter(|b| b.at * 240. >= 60. * p.score.chart.bpm.get())
        {
            total += 1;
            let event = attacks
                .get_mut(&(b.who.as_str(), b.at.to_bits()))
                .and_then(Vec::pop)
                .or_else(|| {
                    reads
                        .iter()
                        .find(|(who, a, z, _)| *who == b.who && *a <= b.at && b.at < *z)
                        .map(|r| r.3)
                });
            if let Some(e) = event {
                let direct = version_of(&e.by).is_some();
                let call = e.line.as_ref().and_then(version_of).is_some();
                by += usize::from(direct);
                line += usize::from(call);
                either += usize::from(direct || call);
            }
        }
        (by, line, either, total)
    }

    fn mostly_rewritten(p: &Piece) -> Wrong {
        let s = song("page", &p.page, shelf).unwrap();
        let (by, line, either, total) = after_one_minute(p, &s);
        (2 * either <= total).then(|| {
            format!("after 1:00 {either}/{total} rewritten ({by} directly, {line} by line)")
        })
    }

    #[derive(Clone, Copy)]
    struct Call {
        plain: bool,
        first_break: bool,
    }

    /// The calls of a phrase (including in scenes rewritten at play time).
    /// Looking at the call rather than the scene lets us follow, for example,
    /// the subject passed between players in a rewritten weave.
    fn calls(
        n: &Node,
        phrase: &str,
        player: &str,
        plain: bool,
        out: &mut BTreeMap<(u32, u32), Call>,
    ) {
        let site = (n.at.line, n.at.col);
        let arg = |k: usize| n.list()?.get(k)?.word();
        let first_break = phrase == "break" && n.word() == Some("first-break");
        if n.word() == Some(phrase) || first_break {
            out.insert(site, Call { plain, first_break });
        }
        // These words read SOURCE rather than evaluating their argument. Their
        // own light is the span of the music actually given to the player.
        match (phrase, n.head()) {
            ("theme", Some("pulse"))
                if player == "guitars"
                    && arg(1) == Some("wrist")
                    && n.list()
                        .and_then(|l| l.get(2))
                        .is_some_and(|m| m.to_string() == "(free theme)") =>
            {
                out.insert(
                    site,
                    Call {
                        plain: true,
                        first_break: false,
                    },
                );
                return;
            }
            ("riff", Some("bass-of" | "on-roots"))
                if n.list().and_then(|l| l.last()).and_then(Node::word) == Some(phrase) =>
            {
                out.insert(
                    site,
                    Call {
                        plain,
                        first_break: false,
                    },
                );
                return;
            }
            ("theme", Some("spliced")) | ("break", Some("only-cut" | "by-turns"))
                if arg(1) == Some(phrase) || arg(2) == Some(phrase) =>
            {
                out.insert(
                    site,
                    Call {
                        plain: false,
                        first_break: false,
                    },
                );
                return;
            }
            _ => (),
        }
        let plain = match n.head() {
            Some(
                "free" | "loop" | "low" | "high" | "far" | "with" | "enters" | "dark" | "loud"
                | "bend",
            ) => plain,
            Some("seq") if n.list().is_some_and(|l| l.len() == 2) => plain,
            Some("phrase") => phrase == "riff" && arg(1) == Some("wall"),
            Some(h) => player.split('|').any(|w| w == h),
            None => false,
        };
        for x in n.list().unwrap_or_default() {
            calls(x, phrase, player, plain, out);
        }
    }

    /// Follow both the written states (A B A C A is fine; A B A B isn't)
    /// and what the player actually gives us, once per sounding call.
    fn journey(p: &Piece, phrase: &str, player: &str) -> Wrong {
        let first = phrases(p);
        let Some(body) = first.get(phrase) else {
            return Some(format!("no {phrase}"));
        };
        let resolve = |mut text: String| {
            for _ in 0..first.len() {
                let Some(n) = first.get(&text) else { break };
                text = n.to_string();
            }
            text
        };
        let seed = resolve(body.to_string());
        let song = song("page", &p.page, shelf).unwrap();
        let bar = |at: f64| (at / song.meter.to_f64() + 1e-8).floor() as usize + 1;
        let late = song.music.len.0.to_f64() * 2. / 3.;
        let mut sites = BTreeMap::new();
        for n in read("page", &p.page).unwrap() {
            calls(&n, phrase, player, false, sites.entry(None).or_default());
        }
        let mut changes = Vec::new();
        let mut seen = BTreeSet::new();
        for (i, v) in p.versions.iter().enumerate() {
            let n = &read("v", &v.text).unwrap()[0];
            calls(
                n,
                phrase,
                player,
                false,
                sites.entry(Some(i as u32)).or_default(),
            );
            if v.phrase == phrase {
                let state = resolve(n.to_string());
                if phrase != "subject" && state != seed && !seen.insert(state.clone()) {
                    return Some(format!(
                        "bar {} L{}: {phrase} repeats a departure",
                        bar(v.from),
                        v.by.0
                    ));
                }
                changes.push((v.from, state));
            }
        }
        if p.genre == "living"
            && let Some(((_, last), earlier)) = changes.split_last()
            && (last != &seed || earlier.iter().any(|(_, v)| v == &seed))
        {
            return Some(format!("{phrase} must come home once, at its last change"));
        }
        let entry = matches!(phrase, "subject" | "ritornello");
        let mut entering: BTreeSet<_> = first
            .get("order")
            .and_then(Node::list)
            .unwrap_or_default()
            .iter()
            .skip(1)
            .filter_map(Node::word)
            .collect();
        let mut subject_states = BTreeSet::new();
        let mut checked = BTreeSet::new();
        let mut opening = None;
        let mut span = 0.;
        let mut heard = BTreeSet::new();
        let mut away = BTreeSet::new();
        let handoff = p.genre == "dungeon synth" && phrase == "theme" && player == "lead|second";
        let mut first_singer = None;
        let mut coda = None;
        let mut back = false;
        let mut kit_until = 0.;
        for l in &p.lit {
            let Some(who) = l
                .who
                .as_deref()
                .filter(|who| player.split('|').any(|w| w == *who))
            else {
                continue;
            };
            let Some(call) = sites.get(&l.version).and_then(|m| m.get(&(l.line, l.col))) else {
                continue;
            };
            let start = p.beats.partition_point(|b| b.at < l.from);
            // The cut deck and the uncut kit may be heard together. Follow each
            // player's strokes separately: one does not replace the other.
            let mut notes: Vec<_> = p.beats[start..]
                .iter()
                .take_while(|b| b.at < l.to)
                .filter_map(|b| {
                    if phrase == "break" && b.who == who {
                        let stroke = match b.what {
                            Sound::Kick => 0,
                            Sound::Snare => 1,
                            Sound::Drum => 2,
                            Sound::Note(_) => return None,
                        };
                        Some((((b.at - l.from) * 960.).round() as i64, stroke))
                    } else if phrase != "break"
                        && b.who == who
                        && let Sound::Note(x) = b.what
                    {
                        let at = if entry {
                            ((b.at - l.from) * 960.).round() as i64
                        } else {
                            0
                        };
                        Some((at, x.round() as i32))
                    } else {
                        None
                    }
                })
                .collect();
            if phrase == "theme" && matches!(p.genre, "dungeon synth" | "black metal") {
                let until = l.to;
                let at = l.from;
                let tone: Vec<_> = notes.iter().map(|n| n.1).collect();
                let mut standing = BTreeSet::new();
                for e in &song.music.events {
                    if let What::Stands(c) = e.what
                        && e.at.to_f64() >= at
                        && e.at.to_f64() < until
                    {
                        standing.insert((
                            ((e.at.to_f64() - at) * 960.).round() as i64,
                            c.root,
                            c.tones,
                        ));
                    }
                }
                println!(
                    "SONGFORM {} {} {who} {} {} {} {:?} {:?}",
                    p.number,
                    bar(at),
                    l.line,
                    at,
                    until,
                    tone,
                    standing
                );
            }
            if notes.is_empty() {
                continue;
            }
            // The wrist strikes one note many times. A single changed stroke
            // inside a run makes two extra turns, not a different picking rate.
            if phrase == "theme" && player == "guitars" {
                notes.dedup();
            }
            // A subject can be handed to another desk. Move a whole entry,
            // never individual notes, and retain its rhythm and last release.
            if entry {
                let octave = notes[0].1.div_euclid(12) * 12;
                for (_, pitch) in &mut notes {
                    *pitch -= octave;
                }
                notes.push((((l.to - l.from) * 960.).round() as i64, i32::MIN));
            }
            let k = changes.partition_point(|(at, _)| *at <= l.from);
            if phrase == "subject" && checked.insert(k) {
                // During the exposition everyone gets the subject or answer
                // once. After it distinguish key, transformation and singer.
                let opening_voice = entering.remove(who);
                if !opening_voice && k > 0 && changes[k - 1].1 != seed {
                    let state = &changes[k - 1].1;
                    let n = &read("subject", state).unwrap()[0];
                    let abroad = n.head() == Some("with")
                        && n.list()
                            .and_then(|l| l.last())
                            .is_some_and(|t| t.to_string() == seed);
                    let company = if abroad {
                        p.versions
                            .iter()
                            .rev()
                            .find(|v| v.phrase == "cast" && v.from <= l.from)
                            .map(|v| &v.text)
                    } else {
                        None
                    };
                    if !subject_states.insert((who, state.clone(), company)) {
                        return Some(format!(
                            "bar {} L{}: {who} repeats a departure of the subject",
                            bar(l.from),
                            l.line
                        ));
                    }
                }
            }
            if k == 0 && call.plain {
                if opening.is_none() {
                    opening = Some(notes);
                    first_singer = Some(who);
                    span = l.to - l.from;
                }
                continue;
            }
            let Some(home) = &mut opening else { continue };
            if k == 0 {
                continue;
            }
            // A four-bar opening may introduce only half the tune. Only a
            // statement of the seed itself may complete that opening for us.
            let seed_call = changes[k - 1].1 == seed || call.first_break;
            let completes =
                !entry && seed_call && l.to - l.from > span + 1e-6 && notes.starts_with(home);
            let handed_on = handoff
                && Some(who) != first_singer
                && notes.len() == home.len()
                && (notes[0].1 - home[0].1).abs() == 12
                && notes
                    .iter()
                    .zip(home.iter())
                    .all(|(n, h)| n.1 - h.1 == notes[0].1 - home[0].1);
            if (notes == *home || completes || handed_on) && (phrase != "break" || seed_call) {
                if l.from >= late && away.len() >= 2 {
                    // An earlier refrain is not the last return. Only what
                    // follows the last complete statement has to be a coda.
                    coda = None;
                    back = true;
                    if phrase == "break" && who == "drums" {
                        kit_until = l.to;
                    }
                    if completes {
                        *home = notes;
                        span = l.to - l.from;
                    }
                }
            } else if back && !(phrase == "break" && who == "deck" && l.from < kit_until) {
                // Only the final sounding note may turn to the tonic. It
                // replaces a note; it cannot be appended to a complete tune.
                let mut rest = home.iter();
                let thinned = notes.iter().enumerate().all(|(i, n)| {
                    if i + 1 == notes.len()
                        && phrase != "break"
                        && (n.1 - song.key).rem_euclid(12) == 0
                    {
                        rest.next().is_some()
                    } else {
                        rest.any(|x| x == n)
                    }
                });
                if entry || !thinned {
                    coda.get_or_insert_with(|| {
                        format!(
                            "bar {} L{}: new {phrase} after its return by {who}",
                            bar(l.from),
                            l.line
                        )
                    });
                }
            } else if !seed_call && heard.insert(k) {
                away.insert(notes);
            }
        }
        if coda.is_some() {
            return coda;
        }
        if opening.is_none() {
            return Some(format!(
                "{player} never says {phrase} plainly before it changes"
            ));
        }
        if away.len() < 2 {
            return Some(format!(
                "{phrase}: only {} different departures heard",
                away.len()
            ));
        }
        (!back).then(|| format!("{phrase}: {player} never comes home from bar {}", bar(late)))
    }

    pub fn survey(p: &Piece, s: &play::Song, style: &str, flags: &mut Vec<Flag>) {
        let mut chords = BTreeSet::new();
        let mut roots = BTreeSet::new();
        for e in &s.music.events {
            if let What::Stands(chord) = e.what {
                let r = chord.root.rem_euclid(12);
                roots.insert(r);
                chords.insert((r, chord.tones));
            }
        }
        println!(
            "HARMONY {style} {} {} {} {chords:?}",
            p.number,
            chords.len(),
            roots.len()
        );
        let (a, b, c, n) = after_one_minute(p, s);
        println!("SOURCE {style} {} {a} {b} {c} {n}", p.number);
        let mut notes = p.clone();
        notes.beats.retain(|b| matches!(b.what, Sound::Note(_)));
        let (u, v, w, m) = after_one_minute(&notes, s);
        println!("NOTES {style} {} {u} {v} {w} {m}", p.number);
        let mut say = |kind, why| {
            flags.push(Flag {
                kind,
                bar: 1,
                line: 1,
                why,
            })
        };
        let defs = phrases(p);
        let choices = [
            (
                "theme",
                match style {
                    "procession" | "crypt" => "lead|second",
                    "drag" | "void" | "doom" | "deathcore" | "melodeath" => "lead",
                    "atmospheric" => "guitars",
                    _ => "lead|bow|second|upper",
                },
            ),
            ("line", "lead"),
            ("subject", "treble|alto|tenor|bass"),
            ("ritornello", "violins"),
            (
                "riff",
                if p.genre == "dubstep" {
                    "wub"
                } else {
                    "guitars"
                },
            ),
        ];
        if style == "mashcore"
            && let Some(w) = journey(p, "break", "drums|deck")
        {
            say("journey", format!("break {w}"));
        }
        let mut count = 0;
        for (q, who) in choices {
            if defs.contains_key(q) && p.versions.iter().any(|v| v.phrase == q) {
                count += 1;
                if let Some(w) = journey(p, q, who) {
                    say("journey", format!("{q} {w}"));
                }
            }
        }
        if count == 0 {
            say("journey", "unknown phrase".into())
        }
        if let Some(w) = nothing_is_prepared(p) {
            say("prepared", w)
        }
        if 2 * c <= n {
            say("share", format!("after 1:00 {c}/{n} rewritten"))
        }
        if let Some(e) = s
            .music
            .events
            .iter()
            .filter(|e| matches!(e.what, What::Stands(_)))
            .max_by_key(|e| e.at)
            && let What::Stands(chord) = e.what
            && (chord.root - s.key).rem_euclid(12) != 0
        {
            say(
                "home",
                format!(
                    "{} {} at {} L{}",
                    chord.root,
                    s.key,
                    e.at.to_f64(),
                    e.by.line
                ),
            )
        }
    }
}
