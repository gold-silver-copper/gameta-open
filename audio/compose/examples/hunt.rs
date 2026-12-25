//! Listen on paper: `hunt FROM TO` (exclusive TO), first 20 of each style.
//! Counts are songs, not occurrences. `hunt.tsv` has each lead and its page
//! line; `hunt/` has numbered pages and bar charts for the first song and
//! first example of each flag in each style.
//! Flags for review, not grades: a pedal, reprise, borrowed note or cut may
//! well be intentional. Compare attacks and pitched lengths, not mix or FX.
//! `bass.tsv` compares Piece.beats with the seated score. Only score notes
//! count in `hunt.tsv`. Times in charts are 0..95 ticks of a one-based bar.
use compose::pattern::score::{Edit, Part, Voiced};
use compose::pattern::tower::cello::PerformedCello;
use compose::vau::{self, Piece, Sound, music::What, read::Node};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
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
fn seated_notes(part: &Part) -> Option<Vec<(f64, f64, i32)>> {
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
                line: e.by.line,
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
                    let grid = if human { (16.0 * t).floor() / 16.0 } else { t };
                    let voice = match n.v.hit.drum {
                        node::Drum::Kick => Voice::Kick,
                        node::Drum::Snare => Voice::Snare,
                        drum => Voice::Drum(drum.word()),
                    };
                    hits.push(strike(ticks(grid), who, voice));
                }
                continue;
            }
            if voice.any().is::<Voiced<node::Gabber>>() || voice.any().is::<Voiced<node::Riser>>() {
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
                hit.line = e.line.as_ref().map_or(e.by.line, |l| l.line);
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

fn save(p: &Piece, c: &Chart<'_>) -> std::io::Result<()> {
    let mut out = BufWriter::new(std::fs::File::create(format!(
        "hunt/{}-{}.txt",
        p.genre, p.number
    ))?);
    for (i, line) in p.page.lines().enumerate() {
        writeln!(out, "{:3} {line}", i + 1)?;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let from: u64 = args.next().ok_or("hunt FROM TO")?.parse()?;
    let to: u64 = args.next().ok_or("hunt FROM TO")?.parse()?;
    prove()?;
    std::fs::create_dir_all("hunt")?;
    let mut out = BufWriter::new(std::fs::File::create("hunt.tsv")?);
    writeln!(out, "style\tsong\tfault\tbar\tline\tdetail")?;
    let mut audit = BufWriter::new(std::fs::File::create("bass.tsv")?);
    writeln!(
        audit,
        "style\tsong\twho\twritten\twritten-under28\tseated\tseated-under28"
    )?;
    let ours = |g: &(&str, usize)| g.0 == "dungeon synth";
    for (genre, styles) in vau::GENRES
        .into_iter()
        .zip([10, 5, 5, 4, 3, 2, 2])
        .filter(ours)
    {
        let mut summary = BTreeMap::<_, (usize, BTreeMap<_, usize>)>::new();
        let mut previous = Vec::new();
        for n in from..to {
            let p = match vau::piece(genre, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {genre} {n}: {e}");
                    previous.clear();
                    continue;
                }
            };
            let song = vau::song("page", &p.page, vau::shelf)?;
            let c = chart(&p, &song)?;
            let (flags, print) = hunt(&c, &previous);
            previous = print;
            let style = vau::style(genre, n).ok_or("no style")?;
            let (songs, counts) = summary.entry(style.clone()).or_default();
            if *songs >= 20 {
                continue;
            }
            if *songs == 0 || flags.iter().any(|f| !counts.contains_key(f.kind)) {
                save(&p, &c)?;
            }
            *songs += 1;
            for who in c.band.keys().copied().filter(|w| bass(w)) {
                let raw = p
                    .beats
                    .iter()
                    .filter(|b| b.who == who && matches!(b.what, Sound::Note(_)));
                let played = c
                    .hits
                    .iter()
                    .filter(|h| h.who == who && h.pitch().is_some());
                writeln!(
                    audit,
                    "{genre}/{style}\t{n}\t{who}\t{}\t{}\t{}\t{}",
                    raw.clone().count(),
                    raw.filter(|b| matches!(b.what,Sound::Note(x) if x<28.0))
                        .count(),
                    played.clone().count(),
                    played.filter(|h| h.pitch().is_some_and(|x| x < 28)).count()
                )?;
            }
            let mut seen = BTreeSet::new();
            for f in flags {
                if seen.insert(f.kind) {
                    *counts.entry(f.kind).or_default() += 1;
                }
                writeln!(
                    out,
                    "{genre}/{style}\t{n}\t{}\t{}\t{}\t{}",
                    f.kind, f.bar, f.line, f.why
                )?;
            }
            if summary.len() == styles && summary.values().all(|(n, _)| *n == 20) {
                break;
            }
        }
        for (style, (songs, counts)) in summary {
            println!("{genre}/{style} {songs} {counts:?}");
        }
    }
    out.flush()?;
    audit.flush()?;
    for genre in ["dungeon synth"] {
        for n in from..from + 40 {
            read_out(genre, n);
        }
    }
    Ok(())
}

/// Every part of a song, bar by bar: strokes as sixteenths, notes with
/// their beats. A bar said before is told by the bar it repeats.
fn read_out(genre: &str, n: u64) {
    let Ok(p) = vau::piece(genre, n) else {
        println!("REFUSED {genre} {n}");
        return;
    };
    let Ok(s) = vau::song("page", &p.page, vau::shelf) else {
        return;
    };
    println!(
        "==== {genre} {n} {}",
        vau::style(genre, n).unwrap_or_default()
    );
    for l in p.page.lines() {
        println!("  | {l}");
    }
    let m = s.meter.to_f64();
    for e in &s.music.events {
        let What::Section { role, heat } = &e.what else {
            continue;
        };
        let (from, to) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
        let bars = (e.len.to_f64() / m).round() as usize;
        println!("-- {role} {heat:.2} {bars} bars from {:.0}", from / m + 1.0);
        let mut rows = BTreeMap::<String, Vec<String>>::new();
        for b in 0..bars {
            let (lo, hi) = (from + b as f64 * m - 1e-6, from + (b + 1) as f64 * m - 1e-6);
            let mut cells = BTreeMap::<String, Vec<char>>::new();
            for x in p.beats.iter().filter(|x| x.at >= lo && x.at < hi) {
                let (kind, c) = match x.what {
                    Sound::Kick => ("kick", 'K'),
                    Sound::Snare => ("snare", 'S'),
                    Sound::Drum => ("other", 'x'),
                    Sound::Note(_) => continue,
                };
                let row = cells
                    .entry(format!("{}.{kind}", x.who))
                    .or_insert_with(|| vec!['-'; 16]);
                let at = ((x.at - lo) * 16.0) as usize;
                if let Some(cell) = row.get_mut(at) {
                    *cell = c;
                }
            }
            let mut said = cells
                .into_iter()
                .map(|(w, c)| (w, c.into_iter().collect::<String>()))
                .collect::<BTreeMap<_, _>>();
            for x in &s.music.events {
                let at = x.at.to_f64();
                if at < lo || at >= hi || at >= to {
                    continue;
                }
                let What::Note { pitch, .. } = x.what else {
                    continue;
                };
                let heard = p
                    .beats
                    .iter()
                    .any(|y| (y.at - at).abs() < 1e-6 && Some(y.who.as_str()) == x.part.as_deref());
                let who = x.part.as_deref().unwrap_or("?").to_owned();
                let row = said.entry(who).or_default();
                row.push_str(&format!(
                    " {}{}@{:.2}:{:.2}",
                    if heard { "" } else { "~" },
                    vau::ground::name(pitch.round() as i32),
                    (at - lo) * 4.0,
                    x.len.to_f64() * 4.0
                ));
            }
            for (w, t) in said {
                let row = rows.entry(w).or_insert_with(|| vec!["silent".into(); bars]);
                if let Some(cell) = row.get_mut(b) {
                    *cell = t;
                }
            }
        }
        for (w, row) in rows {
            let told: Vec<String> = (row.iter().enumerate())
                .map(|(i, t)| match row.iter().position(|x| x == t) {
                    Some(k) if k < i && t != "silent" => format!("={}", k + 1),
                    _ => t.clone(),
                })
                .collect();
            println!("   {w}: {}", told.join(" | "));
        }
    }
}
