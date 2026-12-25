//! Listen on paper: `hunt FROM TO` (exclusive TO), first 20 of each style.
//! Counts are songs, not occurrences. `hunt.tsv` has each lead and its page
//! line; `hunt/` has numbered pages and bar charts for the first of each style.
//! Flags for review, not grades: a pedal, reprise, borrowed note or cut may
//! well be intentional. Compare attacks and pitched lengths, not mix or FX.
use compose::vau::{self, Piece, Sound, music::What, play::Instrument, read::Node};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};

// Ticks per *written* bar, including in short metres.
const BAR: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Voice {
    Kick,
    Snare,
    Drum,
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
}

struct Chart<'a> {
    hits: Vec<Hit<'a>>,
    band: BTreeMap<&'a str, u32>,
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

// Keep Piece's surviving attacks (hush, player outs and tape edits included).
// Re-read their events for lengths, hiring, metre, chords and source locations.
fn chart<'a>(p: &'a Piece, song: &'a vau::play::Song) -> Result<Chart<'a>, String> {
    let trees = vau::read::read("page", &p.page).map_err(|e| e.to_string())?;
    let mut positions = BTreeMap::new();
    tunes(&trees, &mut positions);
    let meter = song.meter.to_f64();
    let bars: usize = trees
        .iter()
        .filter(|n| n.head() == Some("song"))
        .flat_map(|n| n.list().unwrap_or_default())
        .filter(|n| n.head() == Some("section"))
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
    let band = song
        .players
        .iter()
        .filter(|p| !matches!(p.instrument, Instrument::Noise | Instrument::Deck))
        .map(|p| (&*p.name, p.at.line))
        .collect();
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
            }),
            What::Stands(c) => {
                chords.insert(ticks(at), (to, c.tones));
            }
            What::Note { pitch, .. } => {
                events
                    .entry((e.part.as_deref(), at.to_bits(), pitch.to_bits()))
                    .or_insert_with(Vec::new)
                    .push(e);
            }
            _ => {}
        }
    }
    let mut hits = Vec::new();
    for b in &p.beats {
        let at = ticks(b.at);
        let who = b.who.as_str();
        let voice = match b.what {
            Sound::Kick => Voice::Kick,
            Sound::Snare => Voice::Snare,
            Sound::Drum => Voice::Drum,
            Sound::Note(pitch) => Voice::Note(pitch.round() as i32),
        };
        let section = sections
            .iter()
            .find(|s| (s.from..s.to).contains(&(at / BAR)));
        let mut hit = Hit {
            at,
            end: at + 1,
            who,
            voice,
            line: section.map_or(1, |s| s.line),
            tune: None,
            chord: 0,
        };
        if let Sound::Note(x) = b.what {
            let e = events
                .get_mut(&(Some(who), b.at.to_bits(), x.to_bits()))
                .and_then(Vec::pop)
                .ok_or_else(|| format!("unmapped {who} note at {}", b.at))?;
            hit.end = ticks(b.at + e.len.to_f64()).max(at + 1);
            hit.line = e.line.as_ref().map_or(e.by.line, |l| l.line);
            hit.tune = positions.get(&(e.by.line, e.by.col)).copied();
            if let Some((_, &(to, mask))) = chords.range(..=at).next_back()
                && at < to
            {
                hit.chord = mask;
            }
        }
        hits.push(hit);
    }
    hits.sort_by_key(|h| (h.at, h.who, h.voice, h.end));
    Ok(Chart {
        band,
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
    let mut b = b.iter().peekable();
    let mut count = 0;
    for x in a {
        while b.next_if(|y| *y < x).is_some() {}
        count += usize::from(b.next_if(|y| *y == x).is_some());
    }
    200 * count / (a.len() + b.len()).max(1)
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
    let mut active: Vec<Hit> = Vec::new();
    for &h in &c.hits {
        let bar = h.at / BAR;
        let Some(row) = grid.get_mut(bar) else {
            continue;
        };
        row.push((h.at % BAR, h.who, h.voice, h.end - h.at));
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
            say(
                "crowded",
                bar,
                h.line,
                format!("tick {}: 13 notes", h.at % BAR),
            );
        }
        let pc = p.rem_euclid(12);
        if (c.scale | h.chord) & (1 << pc) == 0
            && !c.hits.iter().take_while(|x| x.at <= h.at).any(|x| {
                x.who != h.who && x.end > h.at && x.pitch().is_some_and(|q| q.rem_euclid(12) == pc)
            })
        {
            say("outside", bar, h.line, format!("{} {p}", h.who));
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
        let busy: BTreeSet<_> = notes
            .iter()
            .flat_map(|h| h.at / BAR..h.end.div_ceil(BAR))
            .collect();
        if busy.len() <= 2 && bars >= 16 {
            say(
                "idle",
                notes.first().map_or(0, |h| h.at / BAR),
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
            for diff in [1, -1, 12, -12] {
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
    let mut earlier: Vec<(usize, &[Vec<_>])> = Vec::new();
    for s in &c.sections {
        let (a, b) = (s.from, s.to);
        let Some(rows) = grid.get(a..b) else { continue };
        if let Some((start, _)) = earlier.iter().find(|(_, old)| *old == rows) {
            say(
                "copy",
                a,
                s.line,
                format!("{} = bar {} for {} bars", s.role, start + 1, b - a),
            );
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
            if c.band.keys().any(|w| bass(w)) && low.range(a..b).next().is_none() {
                say("no-bass", a, s.line, format!("{} bars", b - a));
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
    let mut c = Chart {
        hits: Vec::new(),
        scale: 1,
        band: BTreeMap::from([("missing", 1), ("bass", 2)]),
        sections: Vec::new(),
    };
    for (i, role) in ["open", "quiet", "full", "close"].into_iter().enumerate() {
        c.sections.push(Section {
            from: i * 8,
            to: i * 8 + 8,
            line: 10 + i as u32,
            role: role.to_owned(),
        });
    }
    let hit = |at, who, voice| Hit {
        at,
        end: at + BAR / 2,
        who,
        voice,
        line: 3,
        tune: None,
        chord: 0,
    };
    for i in 0..32 {
        let at = i * BAR;
        c.hits.push(hit(at, "kit", Voice::Kick));
        for (who, p) in [("a", 60), ("b", 61), ("c", 72)] {
            c.hits.push(hit(at, who, Voice::Note(p)));
        }
    }
    for i in 0..8 {
        c.hits.push(hit(i * BAR / 2, "bass", Voice::Note(24)));
    }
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
        "copy",
        "same-drop",
        "under28",
        "no-bass",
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
    println!("Found all 14 planted faults");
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
                    Voice::Drum => "x".into(),
                    Voice::Note(p) => p.to_string(),
                };
                row.entry(h.who)
                    .or_default()
                    .push(format!("{mark}@{}", h.at % BAR));
            }
            write!(out, "{:3}", b + 1)?;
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
    for (genre, styles) in vau::GENRES.into_iter().zip([10, 5, 5, 4, 3, 2, 2]) {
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
            if *songs == 0 {
                save(&p, &c)?;
            }
            *songs += 1;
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
    Ok(())
}
