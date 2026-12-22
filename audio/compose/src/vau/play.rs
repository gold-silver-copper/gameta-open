//! A song's music given to its players: events to the [`Score`] the engine
//! plays.

use super::eval::{Eval, Here, R, Value, changed, refused};
use super::music::{Air, Event, Music, Taken, What};
use super::prims::{mode, tonic};
use super::read::{At, Node};
use crate::pattern::band::Reason;
use crate::pattern::body::{Clock, Drummer, Stroke as Struck};
use crate::pattern::form::{Line as Curve, Placed};
use crate::pattern::lane::{Cue, Gesture};
use crate::pattern::line::{Intent, Line, Note, Sweep};
use crate::pattern::score::{
    Bpm, Chain, Cuts, Desk, Edit, Fit, Glide, Mark, Out, Part, Play, Role, Score, Sounding, Strip,
    Struck as Hit, Take, Tape, Vel, Voiced,
};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::genre::Sound;
use crate::pattern::tower::{
    Arrangement, Band, BarChord, ListedPlayer, Plan, PlannedSection, RoleMask, Scale, Track,
    plain_desk,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Mutex;
use synth::fx::desk::{Bus, Track as Channel};
use synth::instruments::Kind;
use synth::instruments::node::{self, Drum, Gabber, Kit, KitPreset, Stroke};

/// One of the song's players: what it plays and where it stands.
#[derive(Clone, Debug)]
pub struct Player {
    pub name: Rc<str>,
    pub instrument: Instrument,
    pub chair: Kind,
    pub channel: Channel,
    /// The takes it records: at this tempo, this worn (0..1).
    pub tape: Option<(u32, f32)>,
    pub at: At,
}

#[derive(Clone, Copy, Debug)]
pub enum Instrument {
    Sound(Sound),
    Kit(KitPreset),
    Gabber(node::GabberPreset),
    /// Wind alone: it plays rises and falls.
    Noise,
}

#[derive(Clone, Debug)]
pub struct Song {
    pub name: Rc<str>,
    pub bpm: u32,
    pub swing: f64,
    pub seed: u64,
    pub key: i32,
    pub mode: Scale,
    /// Seconds of the hall's tail and how large it is.
    pub hall: (f32, f32),
    /// dB of make-up into the master, and how hard it is driven (0..1).
    pub press: (f32, f32),
    pub players: Vec<Player>,
    pub music: Music,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            bpm: 120,
            swing: 50.0,
            seed: 1,
            key: 0,
            mode: Scale::Aeolian,
            hall: (2.2, 1.0),
            press: (0.0, 0.0),
            players: Vec::new(),
            music: Music::default(),
        }
    }
}

/// A section's word, and how hot it is unless it says.
pub fn role(w: &str) -> Option<(&'static str, f64)> {
    Some(match w {
        "open" => ("open", 0.4),
        "quiet" => ("quiet", 0.45),
        "rise" => ("rise", 0.6),
        "still" => ("still", 0.35),
        "full" => ("full", 0.9),
        "close" => ("close", 0.25),
        _ => return None,
    })
}

/// `(song name settings... music...)`
pub fn song(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((name, lines)) = x.split_first() else {
        return call.fault("(song name ...)");
    };
    ev.song.name = name.to_string().into();
    let mut there = here.clone();
    let mut music = Music::default();
    for l in lines {
        let known = l.list().and_then(|i| Some((l.head()?, i.get(1..)?)));
        match known {
            Some(("bpm", [n])) => {
                ev.song.bpm = u32::try_from(ev.whole(n, &there)?).unwrap_or(0);
            }
            Some(("swing", [n])) => ev.song.swing = ev.num(n, &there)?.to_f64(),
            Some(("seed", [n])) => ev.song.seed = ev.whole(n, &there)?.unsigned_abs(),
            Some(("key", [k, m])) => {
                let Some(key) = k.word().and_then(tonic) else {
                    return k.fault(format!("no key `{k}`"));
                };
                let Some(m) = m.word().and_then(mode) else {
                    return m.fault(format!("no mode `{m}`"));
                };
                (ev.song.key, ev.song.mode) = (key.rem_euclid(12), m);
                there = changed(&there, |w| (w.key, w.mode) = (key.rem_euclid(12), m));
            }
            Some(("hall", [secs, size])) => {
                let (a, b) = (ev.num(secs, &there)?, ev.num(size, &there)?);
                ev.song.hall = (a.to_f64() as f32, b.to_f64() as f32);
            }
            Some(("press", [db, drive])) => {
                let (a, b) = (ev.num(db, &there)?, ev.num(drive, &there)?);
                ev.song.press = (a.to_f64() as f32, b.to_f64() as f32);
            }
            Some(("world", settings)) => {
                there = super::prims::settled(ev, settings, &there, &there)?;
            }
            Some(("players", all)) => {
                for node in all.iter().filter(|p| p.list().is_some()) {
                    let p = player(ev, node, &there)?;
                    ev.fresh(node, &p.name)?;
                    there
                        .names
                        .set(p.name.clone(), Value::Player(p.name.clone()));
                    ev.song.players.push(p);
                }
            }
            _ => {
                let from = music.len.0;
                let m = ev.music(l, &changed(&there, |w| w.now = from))?;
                music.then(&m).map_err(|e| refused(l, e))?;
            }
        }
    }
    ev.song.music = music;
    Ok(Value::Nothing)
}

/// `(lead cello (level -4) (room -10))`
fn player(ev: &mut Eval, p: &Node, here: &Here) -> R<Player> {
    let Some([name, what, settings @ ..]) = p.list() else {
        return p.fault("a player is (name instrument settings...)");
    };
    let (Some(called), Some(word)) = (name.word(), what.word()) else {
        return p.fault("a player is (name instrument settings...)");
    };
    let Some((instrument, chair)) = instrument(word) else {
        return what.fault(format!("no instrument `{word}`{}", nearest(word)));
    };
    let mut out = Player {
        name: called.into(),
        instrument,
        chair,
        channel: Channel {
            level: own_level(word),
            low_mono: matches!(chair, Kind::Bass),
            width: if matches!(chair, Kind::Pad) { 1.3 } else { 1.0 },
            ..Channel::PLAIN
        },
        tape: None,
        at: p.at.clone(),
    };
    for s in settings {
        let Some([word, values @ ..]) = s.list() else {
            return s.fault("a player's setting is (name value)");
        };
        let mut v = Vec::new();
        for x in values {
            v.push(ev.num(x, here)?.to_f64() as f32);
        }
        let c = &mut out.channel;
        match (word.word().unwrap_or(""), &v[..]) {
            ("level", [db]) => c.level += *db,
            ("pan", [x]) => c.pan = x.clamp(-1.0, 1.0),
            ("wide", [x]) => c.width = x.clamp(0.0, 2.0),
            ("room", [db]) => c.room = Some(*db),
            ("echo", [db]) => c.echo = Some(*db),
            ("tape", [bpm, worn]) => out.tape = Some((*bpm as u32, *worn)),
            _ => {
                return s.fault(format!(
                    "a player has no setting {s}; there are level, pan, wide, room, echo, tape"
                ));
            }
        }
    }
    Ok(out)
}

/// An instrument by its catalogue name, spaces written `-`, and the chair
/// it sits in.
fn instrument(word: &str) -> Option<(Instrument, Kind)> {
    use Instrument as I;
    use node::{band, blown, gabber, guitar, kit, pad, struck, sung};
    if word == "noise" {
        return Some((I::Noise, Kind::Colour));
    }
    // (A name that is a number would be read as one.)
    let word = match word {
        "tr808" => "808",
        "tr909" => "909",
        _ => word,
    };
    let is = |name: &str| name.replace(' ', "-") == word;
    let fixed = match word {
        "cello" => Some((Sound::Cello, Kind::Lead)),
        "viola" => Some((Sound::Viola, Kind::Lead)),
        "violin" => Some((Sound::Violin, Kind::Lead)),
        "double-bass" => Some((Sound::Upright, Kind::Bass)),
        "grand" => Some((Sound::Grand, Kind::Chords)),
        "pipes" => Some((Sound::Pipes, Kind::Chords)),
        "pipe-pad" => Some((Sound::PipePad, Kind::Pad)),
        "tonewheels" => Some((Sound::Wheels, Kind::Chords)),
        "wobble" => Some((Sound::Wub(&node::wobble::WOBBLE), Kind::Bass)),
        "growl" => Some((Sound::Wub(&node::wobble::GROWL), Kind::Bass)),
        "long-808" => Some((Sound::Tone(band::split_808(5200, 420, 80)), Kind::Bass)),
        _ => None,
    };
    if let Some((s, k)) = fixed {
        return Some((I::Sound(s), k));
    }
    let sound = |s, k| Some((I::Sound(s), k));
    if let Some(k) = kit::PRESETS.iter().find(|k| is(k.name)) {
        return Some((I::Kit(*k), Kind::Drums));
    }
    if let Some(g) = gabber::PRESETS.iter().find(|g| is(g.name)) {
        return Some((I::Gabber(*g), Kind::Bass));
    }
    if let Some(b) = band::PRESETS.iter().find(|b| is(b.name)) {
        return sound(Sound::Tone(*b), b.kind);
    }
    if let Some(g) = guitar::PRESETS.iter().find(|g| is(g.name)) {
        return sound(Sound::Guitar(g), g.kind);
    }
    if let Some(p) = pad::PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Cloud(p), Kind::Pad);
    }
    if let Some(p) = sung::PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Choir(p), p.kind());
    }
    if let Some(p) = struck::STRUCK_PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Bars(p), Kind::Colour);
    }
    if let Some(p) = struck::LUTE_PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Lute(*p), Kind::Colour);
    }
    let p = blown::WOOD_PRESETS.iter().find(|p| is(p.name))?;
    sound(Sound::Wood(*p), Kind::Lead)
}

/// The catalogue's measured level of an instrument: at a level of 0 any two
/// are about as loud.
fn own_level(word: &str) -> f32 {
    let row = match word {
        "pipes" => "organ",
        "pipe-pad" => "organ pads",
        "long-808" => "808 bass",
        "violin" => "solo violin",
        "viola" => "solo viola",
        "cello" => "solo cello",
        "double-bass" => "solo bass",
        _ => word,
    };
    node::levels::of(&row.replace('-', " ")).unwrap_or(0.0)
}

/// Every instrument there is, as a song writes it.
pub fn instruments() -> Vec<String> {
    use node::{band, blown, gabber, guitar, kit, pad, struck, sung};
    let fixed = [
        "cello",
        "viola",
        "violin",
        "double-bass",
        "grand",
        "pipes",
        "pipe-pad",
        "tonewheels",
        "long-808",
        "noise",
        "wobble",
        "growl",
    ];
    let mut all: Vec<String> = fixed.map(str::to_owned).to_vec();
    let mut add = |names: Vec<&str>| all.extend(names.iter().map(|n| n.replace(' ', "-")));
    add(kit::PRESETS.iter().map(|p| p.name).filter(|n| n.parse::<u32>().is_err()).collect());
    add(vec!["tr808", "tr909"]);
    add(gabber::PRESETS.iter().map(|p| p.name).collect());
    add(band::PRESETS.iter().map(|p| p.name).collect());
    add(guitar::PRESETS.iter().map(|p| p.name).collect());
    add(pad::PRESETS.iter().map(|p| p.name).collect());
    add(sung::PRESETS.iter().map(|p| p.name).collect());
    add(struck::STRUCK_PRESETS.iter().map(|p| p.name).collect());
    add(struck::LUTE_PRESETS.iter().map(|p| p.name).collect());
    add(blown::WOOD_PRESETS.iter().map(|p| p.name).collect());
    all
}

fn nearest(word: &str) -> String {
    let all = instruments();
    let near = all
        .iter()
        .map(|k| (super::eval::distance(word, k), k))
        .min();
    near.map(|(_, k)| format!(" (did you mean `{k}`?)"))
        .unwrap_or_default()
}

/// Whether a letter cuts a tape.
pub fn cuts(c: char) -> bool {
    matches!(c, 'a'..='p' | 'A'..='P' | '-' | '_' | '!' | '#' | '>')
}

/// A name that lives as long as the program: each one kept once.
fn lasting(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.get(name) {
        return n;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(kept);
    kept
}

/// The song as the engine plays it, and what its players could not do.
pub fn score(song: &Song) -> Result<(Score, Vec<String>), Refused> {
    let hushes = hushes(&song.music)?;
    let plan = plan(song)?;
    let mut score = Score::new(plan.chart(desk(song, &plan, &hushes)?));
    let mut said = Vec::new();
    let mut moves = Vec::new();
    for p in &song.players {
        let mut own: Vec<Event> = (song.music.events.iter())
            .filter(|e| e.part.as_ref() == Some(&p.name))
            .cloned()
            .collect();
        hush(&mut own, &hushes)?;
        own.sort_by_key(|e| e.at);
        if own.is_empty() {
            said.push(format!("{}: {} never plays", p.at, p.name));
            continue;
        }
        let name = lasting(&p.name);
        let (tape, live): (Vec<Event>, Vec<Event>) =
            (own.into_iter()).partition(|e| matches!(e.what, What::Cut { .. }));
        if !tape.is_empty() {
            for (part, t) in taped(song, p, name, &tape, &mut moves)? {
                score.push::<Part>(part, t)?;
            }
        }
        if !live.is_empty() {
            let name = if tape.is_empty() {
                name
            } else {
                lasting(&format!("{name} live"))
            };
            for (part, t) in played(p, name, &live, &plan, &mut said)? {
                score.push::<Part>(part, t)?;
            }
        }
    }
    score.publish_moves(moves);
    score.drew("song", song.name.to_string());
    Ok((score, said))
}

fn plan(song: &Song) -> Result<Plan, Refused> {
    let pitched = [Kind::Bass, Kind::Chords, Kind::Lead, Kind::Pad, Kind::Colour]
        .into_iter()
        .fold(RoleMask::NONE, RoleMask::with);
    let mut sections = Vec::new();
    let mut names = BTreeMap::new();
    let mut at = Q::ZERO;
    for e in &song.music.events {
        let What::Section { role, heat } = &e.what else {
            continue;
        };
        if e.at != at {
            return Err(Refused(format!("{}: music outside any section", e.by)));
        }
        at = e.at.plus(e.len)?;
        let n = names.entry(role.clone()).or_insert(0);
        *n += 1;
        sections.push(PlannedSection {
            name: lasting(&format!("{role} {n}")),
            role: match &**role {
                "open" => Role::Open,
                "quiet" => Role::Quiet,
                "rise" => Role::Lift,
                "still" => Role::Gap,
                "full" => Role::Hard,
                _ => Role::Close,
            },
            span: Span::new(e.at, at)?,
            energy: *heat,
            // (Drums in a gap would be taken for its one snare throw.)
            active: if &**role == "still" { pitched } else { RoleMask::ALL },
        });
    }
    if at != song.music.len.0 {
        return Err(Refused("music outside any section".into()));
    }
    let bars = usize::try_from(at.floor()).unwrap_or(0);
    let chord = BarChord::default();
    Plan::new(
        Bpm::whole(song.bpm)?,
        song.key,
        song.mode,
        at,
        sections,
        vec![chord; bars],
        Vec::new(),
    )
}

fn hushes(m: &Music) -> Result<Vec<Span>, Refused> {
    (m.events.iter())
        .filter(|e| e.what == What::Hush)
        .map(|e| Span::new(e.at, e.at.plus(e.len)?))
        .collect()
}

/// What sounds in a hush gone, and what sounds into it stopped.
fn hush(events: &mut Vec<Event>, spans: &[Span]) -> Result<(), Refused> {
    for s in spans {
        // (A bar of tape is cut inside, by its letters.)
        events.retain(|e| !s.holds(e.at) || matches!(e.what, What::Cut { .. }));
        for e in events.iter_mut() {
            if matches!(e.what, What::Cut { .. }) {
                continue;
            }
            if e.at < s.from() && e.at.plus(e.len)? > s.from() {
                e.len = s.from().minus(e.at)?;
            }
        }
    }
    Ok(())
}

const EDGE: Q = Q::ratio::<1, 256>();

/// The hall, the master, each section's own level into it, and the hushes:
/// the whole desk shut, tails and all.
fn desk(song: &Song, plan: &Plan, hushes: &[Span]) -> Result<Desk, Refused> {
    let mut d = plain_desk();
    (d.space.decay, d.space.size) = song.hall;
    d.space.echo = (45.0 / f64::from(song.bpm)) as f32;
    d.master.glue_db = -13.0;
    d.master.ratio = 2.2;
    (d.master.makeup_db, d.master.drive) = song.press;
    let level = |s: &PlannedSection| match s.role {
        Role::Hard => 0.0,
        Role::Lift => -1.5,
        _ => -2.0,
    };
    let mut points: Vec<(Q, f32)> = Vec::new();
    for s in &plan.sections {
        points.push((s.span.from(), level(s)));
    }
    let after = |t: Q| {
        let last = plan.sections.iter().rfind(|s| s.span.from() <= t);
        last.map_or(0.0, level)
    };
    points.retain(|(t, _)| !hushes.iter().any(|h| h.holds(*t)));
    for h in hushes {
        points.push((h.from(), -90.0));
        points.push((h.to(), after(h.to())));
    }
    points.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    points.dedup_by_key(|p| p.0);
    let mut line = Curve::new();
    let mut was = None;
    for (t, v) in points {
        // (There by `t`: a drop lands at its own level, not on the way.)
        if let Some(was) = was
            && t > EDGE
        {
            line.to(t.minus(EDGE)?, was)?;
        }
        line.to(t, v)?;
        was = Some(v);
    }
    d.level = line;
    Ok(d)
}

/// The rides a player's notes ask for: each setting held from the note that
/// brought it to the one that changes it.
fn rides(strip: &mut Strip, events: &[Event]) -> Result<(), Refused> {
    let airs: Vec<(Q, Air)> = (events.iter())
        .filter_map(|e| match e.what {
            What::Note { air, .. } | What::Hit { air, .. } | What::Cut { air, .. } => {
                Some((e.at, air))
            }
            _ => None,
        })
        .collect();
    let line = |of: &dyn Fn(Air) -> f32| -> Result<Option<Curve>, Refused> {
        if airs.iter().all(|a| of(a.1) == 0.0) {
            return Ok(None);
        }
        let mut out = Curve::new();
        let mut was: Option<(Q, f32)> = None;
        for (t, a) in &airs {
            let v = of(*a);
            match was {
                None => out.to(Q::ZERO, v)?,
                Some((at, old)) if old != v && *t > at.plus(EDGE)? => {
                    let edge = t.minus(EDGE)?;
                    if out.points().last().is_some_and(|p| p.0 < edge) {
                        out.to(edge, old)?;
                    }
                    out.to(*t, v)?;
                }
                Some(_) => continue,
            }
            was = Some((*t, v));
        }
        Ok(Some(out))
    };
    let base = |c: Option<f32>| c.unwrap_or(-22.0);
    let shift = |l: Curve, by: f32| -> Result<Curve, Refused> {
        let mut out = Curve::new();
        for (t, v) in l.points() {
            out.to(*t, (v + by).clamp(-60.0, 6.0))?;
        }
        Ok(out)
    };
    if let Some(l) = line(&|a| a.room)? {
        let by = base(strip.track.room);
        strip.track.room = Some(by);
        strip.rides.push((Bus::Room, shift(l, by)?));
    }
    if let Some(l) = line(&|a| a.echo)? {
        let by = base(strip.track.echo);
        strip.track.echo = Some(by);
        strip.rides.push((Bus::Echo, shift(l, by)?));
    }
    if let Some(l) = line(&|a| a.dark)? {
        // (Octaves down from the top: 0 open, 1 at 350 Hz.)
        let mut hz = Curve::new();
        for (t, v) in l.points() {
            hz.to(*t, 18_000.0 * (350.0f32 / 18_000.0).powf(*v))?;
        }
        strip.lowpass = hz;
    }
    Ok(())
}

type Parts = Vec<(&'static str, Part)>;

/// Notes and strokes, through the engine's own player of the instrument.
fn played(
    p: &Player,
    name: &'static str,
    events: &[Event],
    plan: &Plan,
    said: &mut Vec<String>,
) -> Result<Parts, Refused> {
    let mut strip = Strip::plain(p.channel);
    rides(&mut strip, events)?;
    let mut notes = Vec::new();
    let mut hits = Vec::new();
    let mut sweeps = Vec::new();
    for e in events {
        match &e.what {
            What::Note {
                pitch,
                vel,
                joined,
                short,
                accent,
                bend,
                ..
            } => notes.push(Placed {
                at: e.at,
                len: e.len,
                v: Note {
                    pitch: *pitch,
                    vel: Vel::new(f64::from(*vel))?,
                    intent: Intent {
                        joined: *joined,
                        accent: *accent,
                        short: *short,
                        glide: (*bend != 0.0)
                            .then(|| Glide::new(0.0, *bend, Q::ratio::<1, 2>(), Q::BAR))
                            .transpose()?,
                    },
                },
            }),
            What::Hit {
                drum, vel, tune, ..
            } => hits.push(Placed {
                at: e.at,
                len: e.len,
                v: Hit {
                    drum: *drum,
                    vel: Vel::new(f64::from(*vel))?,
                    tune: *tune,
                    roll: None,
                },
            }),
            What::Sweep { up, vel } => sweeps.push(Placed {
                at: e.at,
                len: e.len,
                v: Sweep {
                    from_hz: if *up { 250.0 } else { 9_000.0 },
                    to_hz: if *up { 9_000.0 } else { 250.0 },
                    vel: Vel::new(f64::from(*vel))?,
                },
            }),
            What::Cut { .. } | What::Hush | What::Section { .. } => {}
        }
    }
    let seed = seed::from_text(&p.name);
    let bench = |role: Kind, strip: Strip| -> Band {
        let band = Band::with_desk("song", plain_desk());
        match p.instrument {
            Instrument::Kit(k) => Sound::Kit(k).seat(band, role, strip, seed),
            Instrument::Sound(s) => s.seat(band, role, strip, seed),
            Instrument::Gabber(_) | Instrument::Noise => band,
        }
    };
    let mut out = Parts::new();
    let mut lines = Vec::new();
    if !hits.is_empty() {
        if !matches!(p.instrument, Instrument::Kit(_)) {
            return Err(Refused(format!(
                "{}: {} is given drums and is no kit",
                p.at, p.name
            )));
        }
        lines.push((bench(Kind::Drums, strip.clone()), Line::Drums(hits)));
    }
    if !notes.is_empty() {
        match p.instrument {
            Instrument::Kit(_) => {
                return Err(Refused(format!(
                    "{}: {} is given notes and is a kit",
                    p.at, p.name
                )));
            }
            Instrument::Noise => {
                return Err(Refused(format!(
                    "{}: {} is wind and is given notes",
                    p.at, p.name
                )));
            }
            Instrument::Gabber(g) => out.push((name, kicks(g, &notes, strip.clone())?)),
            Instrument::Sound(_) => {
                // (A bowed string holds one line: each voice has a player.)
                let voices = Line::pitched(p.chair, notes)?;
                let bowed = matches!(
                    p.instrument,
                    Instrument::Sound(Sound::Cello | Sound::Viola | Sound::Violin | Sound::Upright)
                );
                match voices {
                    Line::Notes(role, voices) if bowed => {
                        for v in voices {
                            let line = Line::Notes(role, vec![v]);
                            lines.push((bench(p.chair, strip.clone()), line));
                        }
                    }
                    all => lines.push((bench(p.chair, strip.clone()), all)),
                }
            }
        }
    }
    if !sweeps.is_empty() {
        let band = Band::with_desk("song", plain_desk()).seat(
            ListedPlayer {
                role: Kind::Colour,
                name: "sweep",
                recipe: node::Riser::new(node::riser::NOISE),
                pitch: Some(node::Riser::PITCH),
            },
            strip.clone(),
        );
        lines.push((band, Line::Sweeps(sweeps)));
    }
    for (i, (band, music)) in lines.into_iter().enumerate() {
        let name = if i == 0 && out.is_empty() {
            name
        } else {
            lasting(&format!("{name} {}", i + out.len() + 1))
        };
        let mut music = music;
        let (made, reports) = loop {
            let (made, reports) = band.perform(&Arrangement {
                plan: plan.clone(),
                tracks: vec![Track::new(name, music.clone())],
            })?;
            // (A note out of reach is played where the player can.)
            if !reports.iter().any(|r| fold(&mut music, &r.missed)) {
                break (made, reports);
            }
        };
        for r in &reports {
            if !r.missed.is_empty() {
                let why = r.missed.first().map(|m| m.1);
                said.push(format!(
                    "{}: {} could not play {} of {} notes ({why:?})",
                    p.at,
                    p.name,
                    r.missed.len(),
                    r.given
                ));
            }
        }
        for (k, (n, part)) in made.parts().iter().enumerate() {
            let n = if k == 0 {
                n
            } else {
                lasting(&format!("{name} {n} {k}"))
            };
            out.push((n, part.clone()));
        }
    }
    Ok(out)
}

/// Moves the notes a player could not reach an octave towards the rest;
/// whether any was moved (none is moved more than twice).
fn fold(music: &mut Line, missed: &[(usize, Reason)]) -> bool {
    let Line::Notes(_, voices) = music else {
        return false;
    };
    let mut pitches: Vec<f32> = voices.iter().flatten().map(|n| n.v.pitch).collect();
    pitches.sort_by(f32::total_cmp);
    let middle = pitches.get(pitches.len() / 2).copied().unwrap_or(60.0);
    let mut moved = false;
    for (i, why) in missed {
        if *why != Reason::Compass {
            continue;
        }
        if let Some(n) = voices.iter_mut().flatten().nth(*i)
            && (n.v.pitch - middle).abs() >= 7.0
        {
            n.v.pitch += 12.0 * (middle - n.v.pitch).signum();
            moved = true;
        }
    }
    moved
}

/// A gabber kick's notes: it has no player of its own in the band.
fn kicks(g: node::GabberPreset, notes: &[Placed<Note>], strip: Strip) -> Result<Part, Refused> {
    let (lo, hi) = node::gabber::RANGE;
    let v = Voiced {
        recipe: Gabber::new(g),
        notes: (notes.iter())
            .map(|n| {
                let mut pitch = n.v.pitch;
                while pitch < lo {
                    pitch += 12.0;
                }
                while pitch > hi {
                    pitch -= 12.0;
                }
                Placed {
                    at: n.at,
                    len: n.len,
                    v: Sounding {
                        hit: node::Boom { pitch },
                        vel: n.v.vel,
                        glide: None,
                    },
                }
            })
            .collect(),
        pitch: None,
        levels: Vec::new(),
    };
    Ok(Part::Voiced {
        voice: Box::new(v),
        out: Out::Strip(strip),
    })
}

/// A player's bars of tape: a deck for each take.
fn taped(
    song: &Song,
    p: &Player,
    name: &'static str,
    events: &[Event],
    moves: &mut Vec<Cue>,
) -> Result<Parts, Refused> {
    let Instrument::Kit(kit) = p.instrument else {
        return Err(Refused(format!(
            "{}: {} cuts tape and is no kit",
            p.at, p.name
        )));
    };
    // (In the order they are first heard: a take added later moves none.)
    let mut decks: Vec<(Rc<Taken>, Vec<Event>)> = Vec::new();
    for e in events {
        if let What::Cut { take, .. } = &e.what {
            match decks.iter_mut().find(|d| d.0.name == take.name) {
                Some(deck) => deck.1.push(e.clone()),
                None => decks.push((take.clone(), vec![e.clone()])),
            }
        }
    }
    let mut out = Parts::new();
    for (i, (take, bars)) in decks.iter().enumerate() {
        let mut strip = Strip::plain(p.channel);
        rides(&mut strip, bars)?;
        let (bpm, worn) = p.tape.unwrap_or((song.bpm, 0.2));
        let tape = Tape {
            take: record(song, kit, take, bpm, worn)?,
            grid: Q::sixteenths(1),
            phrases: phrases(bars, moves)?,
            fit: Fit::Record,
            inside: true,
        };
        let name = if i == 0 {
            name
        } else {
            lasting(&format!("{name} {}", i + 1))
        };
        out.push((
            name,
            Part::Tape {
                tape: Box::new(tape),
                out: Out::Strip(strip),
            },
        ));
    }
    Ok(out)
}

/// A drummer with a body plays the take, in a room, to a cassette.
fn record(song: &Song, kit: KitPreset, take: &Taken, bpm: u32, worn: f32) -> Result<Take, Refused> {
    let mut strokes: Vec<Struck> = Vec::new();
    for e in &take.music.events {
        if let What::Hit { drum, vel, .. } = e.what {
            let step = e.at.times(16)?;
            strokes.push(Struck {
                step: step.floor(),
                piece: drum,
                loud: f64::from(vel),
                late: 0,
            });
        }
    }
    strokes.sort_by_key(|s| s.step);
    let machine = !node::KitAir::of(&Kit::new(kit)).shares();
    let clock = Clock {
        bpm: f64::from(bpm),
        swing: song.swing,
    };
    let drummer = Drummer {
        body: !machine,
        ..Drummer::new(seed::mix(song.seed, seed::from_text(&take.name)))
    };
    let sixteenth = clock.sixteenth();
    let mut notes = Vec::new();
    let mut marks = Vec::new();
    for h in drummer.perform(&strokes, clock).played {
        // (Never early: a head before its slice would be cut off.)
        let step = h.step.max(0);
        let late = (h.at / sixteenth - step as f64).clamp(0.0, 0.7);
        let fine = Q::sixteenths((late * 256.0).round() as i64).over(Q::bars(256))?;
        let at = Q::sixteenths(step).plus(fine)?;
        notes.push(Placed {
            at,
            len: Q::sixteenths(1),
            v: Sounding {
                hit: Stroke::of(h.piece),
                vel: Vel::new(h.loud.clamp(0.0, 1.0))?,
                glide: None,
            },
        });
        marks.push((at, mark(h.piece)));
    }
    let worn = worn.clamp(0.0, 1.0);
    Ok(Take {
        bpm: Bpm::whole(bpm)?,
        players: vec![Box::new(Voiced {
            recipe: Kit::new(kit),
            notes,
            pitch: None,
            levels: Vec::new(),
        })],
        chain: Chain {
            room: -11.0,
            decay: 0.7,
            size: 0.45,
            threshold: -20.0,
            ratio: 5.0,
            makeup: 7.0,
            drive: 0.15 + 0.2 * worn,
            wear: worn,
            tone: 14_000.0 - 7_500.0 * worn,
        },
        length: take.music.len.0,
        tail: Q::ratio::<1, 4>(),
        marks,
    })
}

fn mark(d: Drum) -> Mark {
    match d {
        Drum::Kick => Mark::Kick,
        Drum::Snare | Drum::Clap => Mark::Snare,
        Drum::Ghost => Mark::Ghost,
        Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => Mark::Tom,
        _ => Mark::Hat,
    }
}

/// Sixteen letters a bar as the tape's own plays.
fn phrases(bars: &[Event], moves: &mut Vec<Cue>) -> Result<Vec<Cuts>, Refused> {
    let mut out = Vec::new();
    for e in bars {
        let What::Cut { word, bar, .. } = &e.what else {
            continue;
        };
        let base = 16 * bar;
        let letters: Vec<char> = word.chars().collect();
        let mut ground: Vec<usize> = (0..16).map(|i| base + i).collect();
        let mut plays = Vec::new();
        for (i, c) in letters.iter().enumerate() {
            if *c == '_' {
                continue;
            }
            let held = 1 + letters
                .iter()
                .skip(i + 1)
                .take_while(|c| **c == '_')
                .count();
            let (slice, edits) = match c {
                'a'..='p' => (*c as usize - 'a' as usize, vec![]),
                'A'..='P' => (*c as usize - 'A' as usize, vec![Edit::Reverse]),
                '!' => (
                    4,
                    vec![Edit::Strike {
                        n: 2,
                        ratio: None,
                        fall: 0.0,
                    }],
                ),
                '#' => (
                    4,
                    vec![Edit::Strike {
                        n: 7,
                        ratio: Some(0.86),
                        fall: 1.3,
                    }],
                ),
                '>' => (0, vec![Edit::Brake(1.6)]),
                _ => (i, vec![Edit::Rest]),
            };
            // (What is held runs on through the reel from its slice.)
            for k in 0..held {
                if let Some(g) = ground.get_mut(i + k) {
                    *g = base + (slice + k).min(15);
                }
            }
            let from = e.at.plus(Q::sixteenths(i as i64))?;
            let span = Span::new(from, from.plus(Q::sixteenths(held as i64))?)?;
            let what = match c {
                '#' => Some(Gesture::Roll { strokes: 7 }),
                '>' => Some(Gesture::Stop),
                '!' => Some(Gesture::Stutter { strokes: 2 }),
                'A'..='P' => Some(Gesture::Reverse),
                _ => None,
            };
            moves.extend(what.map(|what| Cue { span, what }));
            if held > 1 || !edits.is_empty() {
                plays.push(Play {
                    step: i as u32,
                    steps: held as u32,
                    edits,
                });
            }
        }
        out.push(Cuts {
            at: e.at,
            step: Q::sixteenths(1),
            ground,
            plays,
        });
    }
    Ok(out)
}
