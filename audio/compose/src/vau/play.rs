//! A song's music given to its players: events to the [`Score`] the engine
//! plays.

use super::eval::{Blame, Eval, Here, R, Value, changed};
use super::hands::{self, Manner};
use super::music::{Air, Event, Joint, Music, Pull, Taken, What};
use super::prims::{mode, tonic};
use super::read::{At, Form, Node};
use super::tape::{self, How};
use super::ways::Piece;
use crate::pattern::band::Reason;
use crate::pattern::body::{Clock, Drummer, Stroke as Struck};
use crate::pattern::form::{Line as Curve, Placed};
use crate::pattern::line::{Intent, Line, Note, Sweep};
use crate::pattern::score::{
    Bpm, Chain, Desk, Dubbed, Glide, Mark, Mouth, Out, OwnEcho, Part, Rigged, Role, Score, Section,
    Sounding, Strip, Take, Tape, Vel, Voice, Voiced,
};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::genre::{BASSES, OWN, Sound};
use crate::pattern::tower::{Arrangement, Band, ListedPlayer, Plan, Scale, Track, plain_desk};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Mutex;
use synth::fx::desk::{Bus, Track as Channel};
use synth::instruments::node::modelled::name_of;
use synth::instruments::node::wobble::CHARACTERS;
use synth::instruments::node::{self, Drum, Gabber, Kit, KitPreset, Stroke};
use synth::instruments::{Kind, Model};

/// The wobble by itself, as loud as the characters it may turn into.
static BARE: node::WobblePreset = node::WobblePreset {
    patch: dsp::wobble::Patch {
        makeup: 1.8,
        ..dsp::wobble::Patch::WOBBLE
    },
    ..node::wobble::WOBBLE
};

/// One of the song's players: what it plays and where it stands.
#[derive(Clone, Debug)]
pub struct Player {
    pub name: Rc<str>,
    pub instrument: Instrument,
    pub chair: Kind,
    pub channel: Channel,
    /// Its drums as this song has them: semitones on the kick, the snare,
    /// the toms and the metal.
    pub skins: [f32; 4],
    /// How the kit is heard: the room (dB), its tail (s), the top (Hz) and
    /// how hard it is pressed (0..1); `None` when not written.
    pub mics: Option<[f32; 4]>,
    /// Pedals under the drummer's feet.
    pub feet: u32,
    /// How often the drummer slips ghost strokes between beats (0..1).
    pub ghosts: Option<f64>,
    /// Where the drummer sits against the beat (-1 pushing ahead .. 1 laid back).
    pub pocket: Option<f64>,
    /// How far off the grid the drummer's strokes wander (0 tight .. 1 loose).
    pub loose: Option<f64>,
    /// How wide the drummer's dynamic touch is (0 flat heavy .. 1 delicate hands).
    pub touch: Option<f64>,
    /// Fraction of the cymbal accent remembered one bar later.
    pub afterimage: Option<f64>,
    /// Nothing of it under this (Hz), where something else has the bottom.
    pub cut: Option<f32>,
    /// The takes it records: at this tempo, this worn (0..1).
    pub tape: Option<(u32, f32)>,
    /// How it holds a chord.
    pub hands: Manner,
    /// What it turns on its instrument for the whole song (see `turned`).
    pub turned: super::turned::Settings,
    /// The phrase its sound is, if it is one: `(growl yoi (level 11))`.
    /// And the instrument it is a sound of.
    pub sound: Option<(Rc<str>, Rc<str>)>,
    /// How its sound goes as the song does, where it does not stay as it is.
    pub sounds: super::turned::Moving,
    /// What their line says moves on their strip, and how the strip goes by that
    /// and by their sound (see `strip`).
    pub ways: super::turned::Settings,
    pub strip_goes: super::turned::Moving,
    /// The echo they have to themselves, if they do: from when on, how many beats apart
    /// it comes and how much comes back.
    pub echoes: Vec<(Q, (f64, f32))>,
    pub at: At,
}

impl Player {
    /// Where it has what is turned on its instrument, if nothing else is said.
    pub fn own(&self, knob: &synth::song::PortSpec) -> f32 {
        let said = self.turned.iter().rev().find(|t| t.0 == knob.word);
        let own = said.and_then(|t| t.1.still());
        own.map_or(knob.default, |x| x as f32)
    }

    /// Who they are to a machine that records `long` bars of them at `at`: their
    /// sound is what it is then, and goes no further on the tape.
    fn taken(&self, at: Q, long: Q) -> Result<Player, Refused> {
        let end = long.plus(Q::bars(4))?;
        let mut then = self.clone();
        for (_, pieces) in &mut then.sounds {
            let now = pieces.partition_point(|p| p.end <= at);
            let to = (pieces.get(now).or(pieces.last())).map(|p| p.value(at));
            *pieces = (to.into_iter())
                .map(|to| Piece {
                    at: Q::ZERO,
                    end,
                    from: to,
                    to,
                })
                .collect();
        }
        Ok(then)
    }

    /// Whether what they turn is heard on this. (A player's sweeps are wind, whatever
    /// is played.)
    fn turns(&self, part: &Part) -> bool {
        let wind = matches!(part, Part::Voiced { voice, .. }
            if voice.any().is::<Voiced<node::Riser>>());
        !wind || matches!(self.instrument, Instrument::Noise(_))
    }

    /// Whether it is somebody at a kit, and not a machine.
    pub fn sits_at_a_kit(&self) -> bool {
        match self.instrument {
            Instrument::Kit(kit) => node::KitAir::of(&Kit::new(kit)).shares(),
            _ => false,
        }
    }

    /// How far this kit's drum is tuned from its make's.
    fn skin(&self, d: Drum) -> f32 {
        let [kick, snare, toms, metal] = self.skins;
        match d {
            Drum::Kick => kick,
            Drum::Snare | Drum::Ghost | Drum::Clap => snare,
            Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => toms,
            _ => metal,
        }
    }

    /// Who sits at it in this song, or none at a machine.
    fn drummer(&self, seed: u64) -> Option<Drummer> {
        let Instrument::Kit(kit) = self.instrument else {
            return None;
        };
        let body = node::KitAir::of(&Kit::new(kit)).shares();
        let by = Drummer::new(seed::mix(seed, seed::from_text(&self.name)));
        body.then_some(Drummer {
            double: self.feet > 1,
            // (Someone who listens: ghosts, but no showing off.)
            ghosts: self.ghosts.unwrap_or_else(|| by.ghosts.max(0.25)),
            back: self.pocket.map_or(by.back, |p| 0.012 * (1.0 + p)),
            push: self.pocket.map_or(by.push, |p| 0.012 * p),
            steady: self.loose.map_or(by.steady, |l| 0.001 + 0.013 * l),
            sway: self.loose.map_or(by.sway, |l| 0.012 * l),
            shade: self.touch.map_or(by.shade, |t| 0.65 * t),
            weak: self.touch.map_or(by.weak, |t| 0.98 - 0.36 * t),
            ..by
        })
    }

    /// Seconds it can play on one breath, if it plays on its breath.
    pub fn air(&self) -> Option<f64> {
        match self.instrument {
            Instrument::Brass(b) => super::breathe::lungs(b.name),
            Instrument::Sound(Sound::Wood(w)) => super::breathe::lungs(w.name),
            _ => None,
        }
    }

    fn strip(&self) -> Result<Strip, Refused> {
        let mut strip = Strip::plain(self.channel);
        if let Some(hz) = self.cut {
            strip.highpass.to(Q::ZERO, hz)?;
        }
        Ok(strip)
    }

    /// It alone on a stage, in one of the chairs.
    fn bench(&self, role: Kind, strip: Strip) -> Band {
        let seed = seed::from_text(&self.name);
        let band = Band::new(plain_desk());
        match self.instrument {
            Instrument::Sound(s) => s.seat(band, role, strip, seed),
            Instrument::Brass(b) => band.seat(
                ListedPlayer {
                    role,
                    name: b.name,
                    recipe: node::Brass::new(b),
                    pitch: Some(node::Brass::PITCH),
                },
                strip,
            ),
            Instrument::Kit(_)
            | Instrument::Gabber(_)
            | Instrument::Noise(_)
            | Instrument::Deck => band,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Instrument {
    Sound(Sound),
    Kit(KitPreset),
    Gabber(node::GabberPreset),
    Brass(node::BrassPreset),
    /// Wind or a siren alone: it plays rises and falls.
    Noise(node::riser::RiserPreset),
    /// A deck alone: it plays what others put on tape.
    Deck,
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
    /// Optional high-frequency damping of the hall (0..1); when given on a
    /// long hall (> 3.5 s), also raises the room return low-cut up to 400 Hz.
    pub hall_damp: Option<f32>,
    /// dB of make-up into the master, and how hard it is driven (0..1).
    pub press: (f32, f32),
    /// dB more (or less) of the bottom under 90 Hz, out of the master.
    pub weight: f32,
    /// How many beats apart the echo's repeats are, and how much of each the next is,
    /// where the page says.
    pub echoes: Option<(f64, f32)>,
    /// Whether the players stand in a live room, its walls heard from
    /// where each stands, rather than in the hall alone.
    pub stage: bool,
    /// Coupled picking-hand tethering (`coupling`, `lock`), if enabled.
    pub tether: Option<super::tether::Params>,
    /// Continuous post-amp strip rides produced by `tether`.
    pub tether_rides: Option<super::tether::StripRides>,
    pub players: Vec<Player>,
    /// How much of each bar is left.
    pub meter: Q,
    /// What it made of its own phrases, one after another: what stands in
    /// the text of the k-th is written in a file `PAGE~k`.
    pub versions: Vec<super::Version>,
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
            hall_damp: None,
            press: (0.0, 0.0),
            weight: 0.0,
            echoes: None,
            stage: false,
            tether: None,
            tether_rides: None,
            players: Vec::new(),
            meter: Q::BAR,
            versions: Vec::new(),
            music: Music::default(),
        }
    }
}

/// The most bars a song has.
pub const LONGEST: i64 = 2_000;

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

/// How many sections of each kind there have been.
type Rounds = std::collections::BTreeMap<Rc<str>, i64>;

/// What kind of section a line of a song is, and how many bars it says it
/// has: written there, or in a phrase as it is now; of an `until`, its first.
type Scene = (Rc<str>, Option<Q>);

fn scene_of(l: &Node, here: &Here) -> Option<Scene> {
    // (Only one written here is followed, so no deeper than the page is.)
    if let ("until", Some([_, _, _, lines @ ..])) = (l.head().unwrap_or_default(), l.list()) {
        let first = lines.iter().find_map(|l| scene_of(l, here));
        return first.map(|s| (s.0, None));
    }
    let node = said_by(l, here);
    let Some([_, bars, role, ..]) = node.list().filter(|_| node.head() == Some("section")) else {
        return None;
    };
    let bars = match &bars.form {
        Form::Num(q, _) => Some(*q),
        _ => None,
    };
    Some((role.word()?.into(), bars))
}

/// What a line that is a phrase's name says by now.
fn said_by(l: &Node, here: &Here) -> Node {
    let mut node = l.clone();
    let mut names = here.names.clone();
    for _ in 0..64 {
        let Some(Value::Phrase(p)) = node.word().and_then(|w| names.get(w)) else {
            break;
        };
        (node, names) = (p.0.clone(), p.1.clone());
    }
    node
}

/// The place as it is once line `l`, begun at bar `now`, is over, and when
/// that is.
fn past(l: &Node, there: &Here, now: Q, rounds: &Rounds) -> R<(Here, Q)> {
    let Some((role, bars)) = scene_of(l, there) else {
        return Ok((there.clone(), now));
    };
    let end = now.plus(bars.unwrap_or(Q::ZERO));
    let round = rounds.get(&role).copied().unwrap_or_default() + 1;
    let then = changed(there, |w| (w.role, w.round) = (role, round));
    Ok((then, end.blame(l)?))
}

/// What is rewritten and may yet not have been.
#[derive(Default)]
struct Tried {
    was: Vec<(String, Value)>,
    /// All else a rewriting leaves, as it was before the first.
    before: Option<Before>,
}

struct Before {
    versions: usize,
    between: usize,
    drawn: BTreeMap<Rc<str>, u64>,
    takes: BTreeMap<Rc<str>, Rc<Taken>>,
}

impl Tried {
    /// The rewriting `l` done, as at bar `now`.
    fn rewrite(&mut self, ev: &mut Eval, l: &Node, there: &Here, now: Q) -> R<()> {
        self.before.get_or_insert_with(|| Before {
            versions: ev.song.versions.len(),
            between: ev.between.len(),
            drawn: ev.drawn.clone(),
            takes: ev.takes.clone(),
        });
        let named = l.list().and_then(|l| l.get(1)).and_then(Node::word);
        if let Some((w, was)) = named.and_then(|w| Some((w, there.names.get(w)?))) {
            self.was.push((w.to_owned(), was));
        }
        let here = changed(there, |w| w.now = now);
        let told = super::prims::rewritten(ev, l, Q::ZERO, &here)?;
        ev.between.extend(told);
        Ok(())
    }

    /// All of it as it was.
    fn undone(self, ev: &mut Eval, there: &Here) {
        for (w, was) in self.was.into_iter().rev() {
            there.names.change(&w, was);
        }
        if let Some(before) = self.before {
            ev.song.versions.truncate(before.versions);
            ev.between.truncate(before.between);
            ev.drawn = before.drawn;
            // (A take is known by how often the song was rewritten.)
            ev.takes = before.takes;
        }
    }
}

/// The first section `lines` come to, from bar `now` on: as what is rewritten
/// on the way there will have made it. Each line has how often round it is
/// said. Nothing is done yet.
fn ahead<'a>(
    ev: &mut Eval,
    lines: impl Iterator<Item = (&'a Node, i64)>,
    there: &Here,
    now: Q,
) -> Option<Scene> {
    let mut tried = Tried::default();
    let mut found = None;
    for (l, pass) in lines {
        if l.head() == Some("rewrite") {
            let there = changed(there, |w| w.pass = pass);
            // (What is wrong with it is said where it is done.)
            if tried.rewrite(ev, l, &there, now).is_err() {
                break;
            }
        } else if let Some(s) = scene_of(l, there) {
            found = Some(s);
            break;
        }
    }
    tried.undone(ev, there);
    found
}

/// A line of a song that sounds, or that rewrites what will. `next` is the
/// kind of section after it.
fn line(
    ev: &mut Eval,
    l: &Node,
    next: &Rc<str>,
    there: &mut Here,
    music: &mut Music,
    rounds: &mut Rounds,
) -> R<()> {
    let from = music.len.0;
    match l.head() {
        Some("rewrite") => {
            return Tried::default().rewrite(ev, l, there, from);
        }
        Some("until") => return until(ev, l, next, there, music, rounds),
        _ => {}
    }
    if let Some((role, _)) = scene_of(l, there) {
        let round = rounds.entry(role.clone()).or_default();
        *round += 1;
        *there = changed(there, |w| {
            (w.role, w.round, w.next) = (role, *round, next.clone());
        });
    }
    let said = said_by(l, there);
    let m = ev.music(l, &changed(there, |w| w.now = from))?;
    if m.len.0 == Q::ZERO {
        // (What lasts no time joins what was to what comes.)
        let seam = ev.seam.get_or_insert_with(Music::default);
        return seam.over(&m, Q::ZERO).blame(l);
    }
    ev.scene = Some(said);
    let m = match ev.seam.take() {
        Some(seam) => {
            let key = ev.song.mode.pitch_classes(ev.song.key);
            let m = super::seam::joined(music, &seam, &m, key);
            Rc::new(m.blame(l)?)
        }
        None => m,
    };
    music.then(&m).blame(l)
}

/// `(until 150 seconds line...)`, `(until 96 bars line...)`: these lines of
/// a song, sections and rewritings, one after another and round again until
/// the song is that long, as near as its sections come: each is measured as
/// what is rewritten before it makes it, and if it is not said, nor is that
/// done, and no seam goes to it. `(the along here)`
/// is how far it has got (0..1), `(the pass here)` how often round.
fn until(
    ev: &mut Eval,
    call: &Node,
    next: &Rc<str>,
    there: &mut Here,
    music: &mut Music,
    rounds: &mut Rounds,
) -> R<()> {
    let Some([_, n, unit, lines @ ..]) = call.list() else {
        return call.fault("(until 150 seconds line...) or (until 96 bars line...)");
    };
    let long = ev.num(n, there)?.to_f64();
    let end = match unit.word() {
        Some("bars") => long,
        Some("seconds") => long * f64::from(ev.song.bpm) / 240.0 / ev.song.meter.to_f64().max(1e-9),
        _ => return unit.fault("a song is so many seconds long, or bars"),
    };
    if !(0.0..=LONGEST as f64).contains(&end) {
        return n.fault(format!("a song of more than {LONGEST} bars"));
    }
    let over = |now: Q, bars: Option<Q>| {
        now.to_f64() + bars.map_or(0.0, |b| b.to_f64() / 2.0) >= end - 1e-9
    };
    let at = |there: &mut Here, now: Q, pass: i64| {
        *there = changed(there, |w| {
            w.along = (now.to_f64() / end).clamp(0.0, 1.0);
            w.pass = pass;
        });
    };
    let mut tried = Tried::default();
    // (What stands between the last section said and the next, and goes with it.)
    let mut seam = ev.seam.clone();
    for pass in 0.. {
        let from = music.len.0;
        for (k, l) in lines.iter().enumerate() {
            let now = music.len.0;
            at(there, now, pass);
            if l.head() == Some("rewrite") {
                tried.rewrite(ev, l, there, now)?;
                continue;
            }
            let bars = scene_of(l, there).and_then(|s| s.1);
            if over(now, bars) {
                tried.undone(ev, there);
                ev.seam = seam;
                *there = changed(there, |w| (w.along, w.pass) = (1.0, 0));
                return Ok(());
            }
            // (What comes after it, if it goes on.)
            let (mut later, done) = past(l, there, now, rounds)?;
            at(&mut later, done, pass);
            let on = lines.iter().skip(k + 1).map(|l| (l, pass));
            let round = on.chain(lines.iter().take(k + 1).map(|l| (l, pass + 1)));
            let then = match ahead(ev, round, &later, done) {
                Some((_, long)) if over(done, long) => next.clone(),
                following => following.map(|s| s.0).unwrap_or_default(),
            };
            line(ev, l, &then, there, music, rounds)?;
            if music.len.0 > now {
                (tried, seam) = (Tried::default(), None);
            }
        }
        if music.len.0 <= from {
            return call.fault("this never gets any longer: it has no section");
        }
    }
    Ok(())
}

/// What the engine has no more of is refused where it stands.
pub(super) fn within(at: &Node, x: f64, (lo, hi): (f64, f64), what: &str, of: &str) -> R<()> {
    if (lo..=hi).contains(&x) {
        return Ok(());
    }
    at.fault(format!("{what} {lo} to {hi} {of}, not {x}"))
}

/// `(song name settings... music...)`
pub fn song(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((name, lines)) = x.split_first() else {
        return call.fault("(song name ...)");
    };
    if ev.imagining {
        return call.fault("a song is played, and never only imagined");
    }
    ev.song.name = name.to_string().into();
    let mut there = here.clone();
    let mut music = Music::default();
    let (mut meter, mut slows) = (Q::BAR, false);
    let mut rounds = Rounds::new();
    for (k, l) in lines.iter().enumerate() {
        let known = l.list().and_then(|i| Some((l.head()?, i.get(1..)?)));
        match known {
            Some(("bpm", [n])) => {
                let bpm = ev.whole(n, &there)?;
                within(n, bpm as f64, (20.0, 400.0), "a tempo is", "beats a minute")?;
                ev.song.bpm = u32::try_from(bpm).unwrap_or(0);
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
            Some(("hall", [secs, size, damp @ ..])) if damp.len() < 2 => {
                let (a, b) = (
                    ev.num(secs, &there)?.to_f64(),
                    ev.num(size, &there)?.to_f64(),
                );
                within(secs, a, (0.1, 30.0), "a hall dies away in", "seconds")?;
                within(size, b, (0.1, 2.0), "a hall is", "times the usual size")?;
                ev.song.hall = (a as f32, b as f32);
                ev.song.hall_damp = match damp.first() {
                    Some(c) => Some((ev.num(c, &there)?.to_f64() as f32).clamp(0.0, 1.0)),
                    None => None,
                };
            }
            Some(("press", [db, drive])) => {
                let (a, b) = (
                    ev.num(db, &there)?.to_f64(),
                    ev.num(drive, &there)?.to_f64(),
                );
                within(db, a, (-24.0, 24.0), "a song is pressed by", "dB")?;
                within(drive, b, (0.0, 1.0), "a song is driven", "of the way")?;
                ev.song.press = (a as f32, b as f32);
            }
            Some(("weight", [db])) => {
                ev.song.weight = (ev.num(db, &there)?.to_f64() as f32).clamp(-6.0, 6.0);
            }
            Some(("echoes", _)) => ev.song.echoes = Some(super::prims::echoes(ev, l, &there)?),
            Some(("stage", [])) => ev.song.stage = true,
            Some(("tether", [coupling, lock])) => {
                let (c, l) = (ev.num(coupling, &there)?, ev.num(lock, &there)?);
                ev.song.tether = Some(super::tether::Params {
                    coupling: c.to_f64(),
                    lock: l.to_f64(),
                });
            }
            Some(("meter", [keep])) => {
                meter = ev.num(keep, &there)?;
                if meter <= Q::ZERO || meter > Q::BAR || 16 % meter.den() != 0 {
                    return keep.fault("of a bar some whole sixteenths are kept");
                }
                ev.song.meter = meter;
            }
            // (What kind of its genre it is, for whoever picks the next: see
            // `vau::style`.)
            Some(("style", [n])) if n.word().is_some() => {}
            Some(("slows", [how])) => slows = ev.whole(how, &there)? > 0,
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
                // (A rewriting is not asked what comes after it.)
                let next = if l.head() == Some("rewrite") {
                    None
                } else {
                    let (then, end) = past(l, &there, music.len.0, &rounds)?;
                    let rest = lines.iter().skip(k + 1).map(|l| (l, 0));
                    ahead(ev, rest, &then, end)
                };
                let next = next.map(|s| s.0).unwrap_or_default();
                line(ev, l, &next, &mut there, &mut music, &mut rounds)?;
            }
        }
    }
    if music.len.0 > Q::bars(LONGEST) {
        return call.fault(format!("a song of more than {LONGEST} bars"));
    }
    if ev.seam.as_ref().is_some_and(|s| !s.events.is_empty()) {
        return call.fault("a seam is between two sections, and after this one there is none");
    }
    if let Some(e) = music.events.iter().find(|e| e.at < Q::ZERO) {
        return call.fault(format!("{}: this is before the song begins", e.by));
    }
    if meter < Q::BAR {
        music = music.metered(meter).blame(call)?;
    }
    ev.song.meter = meter;
    if ev.song.stage {
        for p in &mut ev.song.players {
            let c = &mut p.channel;
            c.place = c.place.or(Some(stood(p.chair, c.pan)));
            // (Whoever stands in the room is heard in it, unless the page
            // keeps it out.)
            c.room = c.room.or(Some(STAGED_ROOM));
        }
    }
    if !ev.as_written {
        held(&mut music, &ev.song).blame(call)?;
    }
    // (A tape played slower and slower would sink with it: a song that ends
    // on one stays at its pace.)
    let end = music.len.0;
    let taped = music.events.iter().any(|e| {
        let late = (e.at.plus(e.len).and_then(|t| t.plus(Q::bars(2)))).is_ok_and(|t| t > end);
        late && matches!(e.what, What::Read(_))
    });
    if slows && !taped && end > Q::bars(4) && !ev.as_written {
        music = music.slowed().blame(call)?;
    }
    super::seam::held(&mut music).blame(call)?;
    for p in ev.song.players.iter().filter(|_| !ev.as_written) {
        if let Some(air) = p.air() {
            super::breathe::breathe(&mut music.events, &p.name, air, ev.song.bpm).blame(call)?;
        }
    }
    for p in ev.song.players.clone() {
        let each = became(ev, &p, &music, &there)?;
        let mut sounds = super::turned::sounded(ev, &p, &each, &music)?;
        // (A pianist has a foot, unless the page says where it is.)
        let told = each.iter().flat_map(|e| &e.1).chain(&p.turned);
        let own = matches!(p.instrument, Instrument::Sound(Sound::Grand)) && !ev.as_written;
        if own && !told.map(|s| s.0).any(|w| w == "pedal") {
            let foot = super::foot::pedal(&music.events, &p.name, ev.song.bpm).blame(call)?;
            sounds.push(("pedal", foot));
        }
        let strip_goes = super::strip::moved(ev, &p, &each, &music)?;
        let echoes = to_themselves(&p, &each, ev.song.echoes);
        if let Some(own) = ev.song.players.iter_mut().find(|q| q.name == p.name) {
            (own.sounds, own.strip_goes, own.echoes) = (sounds, strip_goes, echoes);
        }
    }
    if let Some(params) = ev.song.tether.filter(|_| !ev.as_written) {
        let mut touches = super::tether::DEFAULT_TOUCHES;
        for p in &ev.song.players {
            if let Some(h) = super::tether::hand_of(Some(&p.name))
                && let Instrument::Sound(Sound::Guitar(g)) = p.instrument
                && let Some(slot) = touches.get_mut(h)
            {
                *slot = f64::from(g.patch.touch);
            }
        }
        let rides = super::tether::perform(&mut music, params, touches).blame(call)?;
        ev.song.tether_rides = Some(rides);
    }
    ev.song.music = music;
    Ok(Value::Nothing)
}

/// What the sound of the k-th player is from the beginning, and what it has become
/// since: a phrase's rewritings are the song's, whoever plays them.
fn became(
    ev: &mut Eval,
    p: &Player,
    music: &Music,
    here: &Here,
) -> R<Vec<(Q, super::turned::Settings)>> {
    let mut all = vec![(Q::ZERO, p.turned.clone())];
    let Some((name, first)) = &p.sound else {
        return Ok(all);
    };
    let mut seen = BTreeSet::new();
    for told in &music.told {
        let is = |v: &super::Version| *v.phrase == **name;
        let Some(nth) = told
            .made
            .filter(|n| ev.song.versions.get(*n).is_some_and(is))
        else {
            continue;
        };
        // (What is told of it is cut where the music is: the first of them is it.)
        let Some(now) = ev.made_of.get(&nth).filter(|_| seen.insert(nth)).cloned() else {
            continue;
        };
        if now.head().or(now.word()) != Some(&**first) {
            return now.fault(format!(
                "a sound that is rewritten stays on its instrument: `{name}` cannot become {now}"
            ));
        }
        all.push((told.at, super::turned::sound(ev, p.instrument, &now, here)?));
    }
    all.sort_by_key(|b| b.0);
    Ok(all)
}

/// The chords of `music` held by the hands of the song's players.
pub(super) fn held(music: &mut Music, song: &Song) -> Result<(), Refused> {
    let chords: BTreeSet<&str> = (music.events.iter())
        .filter(|e| e.pull == Pull::Chord)
        .filter_map(|e| e.part.as_deref())
        .collect();
    let mut players = Vec::new();
    for p in &song.players {
        if p.hands == Manner::Block || !chords.contains(&*p.name) {
            continue;
        }
        let band = p.bench(p.chair, p.strip()?);
        let (lo, hi) = band.compass(p.chair).unwrap_or((0.0, 127.0));
        players.push(hands::Player {
            name: p.name.clone(),
            manner: p.hands,
            reach: (lo as i32, hi as i32),
            // (Lower, there is little left of one whose bottom is cut off.)
            down: if p.cut.is_some_and(|hz| hz >= 200.0) {
                2.5
            } else {
                10.0
            },
        });
    }
    hands::lay(music, &players, song.key);
    Ok(())
}

/// How much of a player standing on a stage reaches its room (dB) unless
/// it says: the plain hall's own default send.
const STAGED_ROOM: f32 = -22.0;

/// Where a player stands in a live room unless it says: across as it is
/// panned, the lead nearest the pair, the band behind it, the drums and the
/// pads at the back (the pair at 3, 1, 1.6).
fn stood(chair: Kind, pan: f32) -> [f32; 3] {
    let (away, up) = match chair {
        Kind::Lead => (2.2, 1.4),
        Kind::Bass => (3.0, 0.8),
        Kind::Chords => (3.2, 1.2),
        Kind::Colour => (3.4, 1.4),
        Kind::Drums => (3.6, 1.0),
        _ => (4.4, 1.6),
    };
    [3.0 + 2.2 * pan.clamp(-1.0, 1.0), away, up]
}

/// `(lead cello (level -4) (room -10))`
fn player(ev: &mut Eval, p: &Node, here: &Here) -> R<Player> {
    let Some([name, what, settings @ ..]) = p.list() else {
        return p.fault("a player is (name instrument settings...)");
    };
    let (Some(called), Some(word)) = (name.word(), what.word()) else {
        return p.fault("a player is (name instrument settings...)");
    };
    let phrase = match here.names.get(word) {
        Some(Value::Phrase(p)) => Some(p.0.clone()),
        _ => None,
    };
    let called_so = word;
    let said = phrase.as_ref().unwrap_or(what);
    let word = match (&phrase, instrument(word)) {
        (Some(_), Some(_)) => {
            return what.fault(format!(
                "`{word}` is an instrument and a phrase: call the phrase something else"
            ));
        }
        _ => said.head().or(said.word()).unwrap_or(word),
    };
    let sound = phrase.is_some().then(|| (called_so.into(), word.into()));
    let Some((instrument, chair)) = instrument(word) else {
        return said.fault(format!("no instrument `{word}`{}", nearest(word)));
    };
    let mut out = Player {
        name: called.into(),
        instrument,
        chair,
        channel: Channel {
            level: own_level(instrument),
            // (Nothing has a side under the crossover: the bottom is one.)
            low_mono: true,
            width: if matches!(chair, Kind::Pad) { 1.3 } else { 1.0 },
            ..Channel::PLAIN
        },
        skins: [0.0; 4],
        mics: None,
        feet: 1,
        ghosts: None,
        pocket: None,
        loose: None,
        touch: None,
        afterimage: None,
        cut: None,
        tape: None,
        hands: Manner::of(instrument, chair),
        turned: super::turned::sound(ev, instrument, said, here)?,
        sound,
        sounds: Vec::new(),
        ways: Vec::new(),
        strip_goes: Vec::new(),
        echoes: Vec::new(),
        at: p.at.clone(),
    };
    for s in settings {
        let Some([word, values @ ..]) = s.list() else {
            return s.fault("a player's setting is (name value)");
        };
        if word.word() == Some("hands") {
            let Some(how) = values.first().and_then(Node::word).and_then(Manner::named) else {
                return s.fault("a chord is held (hands close), wide, four or block");
            };
            out.hands = how;
            continue;
        }
        if word.word() == Some("echoes") {
            out.echoes = vec![(Q::ZERO, super::prims::echoes(ev, s, here)?)];
            continue;
        }
        if let Some(turned) = super::turned::setting(ev, (instrument, called), s, here)? {
            out.turned.push(turned);
            continue;
        }
        let mut v = Vec::new();
        let on_strip = super::strip::WORDS
            .iter()
            .find(|w| Some(w.0) == word.word());
        for x in values {
            let to = ev.eval(x, here)?;
            match (&to, on_strip) {
                (_, Some((w, least, hi, _))) if *w == "top" || matches!(to, Value::Way(_)) => {
                    let way = super::turned::within(&to, x, called, (*w, *least, *hi))?;
                    out.ways.push((*w, way));
                }
                _ => v.push(super::prims::number_of(x, to)?.to_f64() as f32),
            }
        }
        if v.is_empty() && on_strip.is_some() && values.len() == 1 {
            continue;
        }
        // (What the desk has: its faders go from -96 dB to 24.)
        let said = word.word().unwrap_or("");
        if let (Some(at), Some(db), "level" | "room" | "echo") = (values.first(), v.first(), said) {
            // (A level is counted from the instrument's own, whole dB in.)
            let own = f64::from(if said == "level" {
                out.channel.level
            } else {
                0.0
            });
            let ends = ((-96.0 - own).ceil(), (24.0 - own).floor());
            within(
                at,
                f64::from(*db),
                ends,
                &format!("{called}'s {said} is"),
                "dB",
            )?;
        }
        let c = &mut out.channel;
        match (said, &v[..]) {
            ("level", [db]) => c.level += *db,
            ("pan", [x]) => c.pan = x.clamp(-1.0, 1.0),
            ("wide", [x]) => c.width = x.clamp(0.0, 2.0),
            ("room", [db]) => c.room = Some(*db),
            ("echo", [db]) => c.echo = Some(*db),
            // (Metres across a live room six wide, away from the wall the
            // pair hears it by, and up.)
            ("place", [x, y, z]) => {
                c.place = Some([x.clamp(0.3, 5.7), y.clamp(1.3, 4.7), z.clamp(0.3, 2.7)]);
            }
            ("skins", [k, s, t, m]) => {
                out.skins = [*k, *s, *t, *m].map(|x| x.clamp(-12.0, 12.0));
            }
            ("mics", [room, tail, top, press]) => {
                out.mics = Some([
                    room.clamp(-40.0, 0.0),
                    tail.clamp(0.1, 5.0),
                    top.clamp(1_000.0, 18_000.0),
                    press.clamp(0.0, 1.0),
                ]);
            }
            ("afterimage", [r]) => out.afterimage = Some(f64::from(r.clamp(0.0, 0.98))),
            ("feet", [n]) => out.feet = *n as u32,
            ("ghosts", [x]) => out.ghosts = Some(f64::from(x.clamp(0.0, 1.0))),
            ("pocket", [x]) => out.pocket = Some(f64::from(x.clamp(-1.0, 1.0))),
            ("loose", [x]) => out.loose = Some(f64::from(x.clamp(0.0, 1.0))),
            ("touch", [x]) => out.touch = Some(f64::from(x.clamp(0.0, 1.0))),
            ("cut", [hz]) => out.cut = Some(hz.clamp(20.0, 2_000.0)),
            ("tape", [bpm, worn]) => out.tape = Some((*bpm as u32, *worn)),
            _ => {
                return s.fault(format!(
                    "a player has no setting {s}; there are level, pan, wide, room, echo, echoes, place, cut, top, tape, skins, mics, feet, afterimage, hands; and on its instrument {}",
                    super::turned::there_are(instrument)
                ));
            }
        }
    }
    Ok(out)
}

/// The struck synths a page can hire.
const STRUCK_SYNTHS: [Model; 4] = [Model::Reese, Model::Acid, Model::Stab, Model::Lead];

/// An instrument by its catalogue name, spaces written `-`, and the chair
/// it sits in.
pub fn instrument(word: &str) -> Option<(Instrument, Kind)> {
    use Instrument as I;
    use node::{band, blown, chip, eight, gabber, guitar, kit, pad, struck, sung, synth, tines};
    if word == "tape-deck" {
        return Some((I::Deck, Kind::Colour));
    }
    if word == "noise" {
        return Some((I::Noise(node::riser::NOISE), Kind::Colour));
    }
    if word == "low-clap" {
        return Some((I::Kit(kit::LOW_CLAP), Kind::Drums));
    }
    if word == "dull-hat" {
        return Some((I::Kit(kit::DULL_HAT), Kind::Drums));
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
        "clavinet" => Some((Sound::Clavinet, Kind::Chords)),
        "harpsichord" => Some((Sound::Harpsichord, Kind::Chords)),
        "pipes" => Some((Sound::Pipes, Kind::Chords)),
        "pipe-pad" => Some((Sound::PipePad, Kind::Pad)),
        "supersaw-pad" => Some((Sound::SawPad, Kind::Pad)),
        "supersaw-lead" => Some((Sound::SawLead, Kind::Lead)),
        "tonewheels" => Some((Sound::Wheels, Kind::Chords)),
        "wobble" => Some((Sound::Wub(&BARE), Kind::Bass)),
        "futuregarage-bass" => Some((Sound::Wub(&node::wobble::GROWL), Kind::Bass)),
        "bowed-low" => Some((Sound::BowedLow, Kind::Pad)),
        "dark-bell" => Some((Sound::Bars(&struck::DARK_BELL), Kind::Colour)),
        "pluck" => Some((Sound::Pluck, synth::PLUCK.kind)),
        "strings" => Some((
            Sound::Wave(node::WaveSynth::new(synth::STRINGS)),
            synth::STRINGS.kind,
        )),
        "glass" => Some((
            Sound::Wave(node::WaveSynth::new(synth::GLASS)),
            synth::GLASS.kind,
        )),
        "acid" => Some((Sound::Acid, synth::ACID.kind)),
        "triangle-bass" => Some((Sound::Chip(&chip::TRIANGLE_BASS), Kind::Bass)),
        _ => None,
    };
    if let Some((s, k)) = fixed {
        return Some((I::Sound(s), k));
    }
    let sound = |s, k| Some((I::Sound(s), k));
    if let Some((_, bass)) = BASSES.iter().find(|(name, _)| *name == word) {
        return sound(*bass, Kind::Bass);
    }
    if let Some(c) = CHARACTERS.iter().find(|c| is(c.name)) {
        return sound(Sound::Formant(c, &OWN), Kind::Bass);
    }
    if let Some(b) = blown::BRASS_PRESETS.iter().find(|b| is(b.name)) {
        return Some((I::Brass(*b), Kind::Lead));
    }
    if let Some(k) = kit::PRESETS.iter().find(|k| is(k.name)) {
        return Some((I::Kit(*k), Kind::Drums));
    }
    if let Some(g) = gabber::PRESETS.iter().find(|g| is(g.name)) {
        return Some((I::Gabber(*g), Kind::Bass));
    }
    if let Some(r) = node::riser::SIRENS.iter().find(|r| is(r.name)) {
        return Some((I::Noise(*r), Kind::Colour));
    }
    if let Some(b) = eight::PRESETS.iter().find(|b| is(b.name)) {
        return sound(Sound::Eight(*b), Kind::Bass);
    }
    if let Some(b) = band::PRESETS.iter().find(|b| is(b.name)) {
        return sound(Sound::Tone(*b), b.kind);
    }
    let mut guitars = guitar::PLAYED.iter().chain(guitar::PRESETS);
    if let Some(g) = guitars.find(|g| is(g.name)) {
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
    if let Some(p) = tines::PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Tines(p), p.kind);
    }
    if let Some(p) = struck::LUTE_PRESETS.iter().find(|p| is(p.name)) {
        return sound(Sound::Lute(*p), Kind::Colour);
    }
    if let Some(p) = node::played::HANDS.iter().find(|p| is(p.name())) {
        return sound(Sound::Hand(*p), p.kind());
    }
    if let Some(m) = STRUCK_SYNTHS.iter().find(|m| is(name_of(**m))) {
        return sound(Sound::Struck(*m), m.role());
    }
    let p = blown::WOOD_PRESETS.iter().find(|p| is(p.name))?;
    sound(Sound::Wood(*p), Kind::Lead)
}

/// The lowest and the highest note of an instrument in a chair, if it plays notes.
pub(super) fn compass(i: Instrument, role: Kind) -> Option<(f32, f32)> {
    let band = Band::new(plain_desk());
    let strip = Strip::plain(Channel::PLAIN);
    let band = match i {
        Instrument::Sound(s) => s.seat(band, role, strip, 0),
        Instrument::Brass(b) => {
            let recipe = node::Brass::new(b);
            let pitch = Some(node::Brass::PITCH);
            let name = b.name;
            band.seat(
                ListedPlayer {
                    role,
                    name,
                    recipe,
                    pitch,
                },
                strip,
            )
        }
        _ => return None,
    };
    band.compass(role)
}

/// How many half steps an instrument can bend a note, up or down: what its
/// own pitch has room for.
fn bend_reach(i: Instrument) -> f32 {
    match i {
        Instrument::Brass(_) | Instrument::Sound(Sound::Wood(_)) => 2.0,
        Instrument::Sound(
            Sound::Bars(_)
            | Sound::Tines(_)
            | Sound::Harpsichord
            | Sound::Clavinet
            | Sound::Choir(_)
            | Sound::Lute(_)
            | Sound::Cello,
        ) => 12.0,
        _ => 24.0,
    }
}

/// An instrument's own row in the catalogue.
pub(super) fn row_of(i: Instrument) -> &'static str {
    match i {
        Instrument::Kit(k) if matches!(k.name, "low clap" | "dull hat") => "808",
        Instrument::Kit(k) => k.name,
        Instrument::Gabber(g) => g.name,
        Instrument::Noise(r) => r.name,
        Instrument::Deck => "noise riser",
        Instrument::Brass(b) => b.name,
        Instrument::Sound(s) => match s {
            Sound::Eight(p) => p.name,
            Sound::Tone(p) => p.name,
            Sound::Guitar(p) => p.name,
            // (The characters are as loud as each other, and as what they turn into.)
            Sound::Formant(p, _) if CHARACTERS.iter().any(|c| c.name == p.name) => "wobble bass",
            Sound::Wub(p) | Sound::Formant(p, _) => p.name,
            Sound::Cloud(p) => p.name,
            Sound::Lute(p) => p.name,
            Sound::Bars(p) if p.name == "dark bell" => "bell",
            Sound::Bars(p) => p.name,
            Sound::BowedLow => "bowed low",
            Sound::Tines(p) => p.name,
            Sound::Choir(p) => p.name,
            Sound::Wood(p) => p.name,
            Sound::Hand(p) => p.name(),
            Sound::Wave(p) => p.preset.name,
            Sound::Struck(m) => name_of(m),
            Sound::Chip(p) => p.name,
            Sound::Pluck => "pluck",
            Sound::Acid => "acid",
            Sound::Sitar => "sitar",
            Sound::Violin => "violin",
            Sound::Viola => "viola",
            Sound::Cello => "cello",
            Sound::Upright => "double bass",
            Sound::Grand => "grand piano",
            Sound::Harpsichord => "harpsichord",
            Sound::Clavinet => "clavinet",
            Sound::Pipes => "organ",
            Sound::PipePad => "organ pads",
            Sound::SawPad => "supersaw pad",
            Sound::SawLead => "supersaw lead",
            Sound::Wheels => "tonewheels",
        },
    }
}

/// The catalogue's measured level of an instrument, by its own row: at a
/// level of 0 any two are about as loud.
pub(super) fn own_level(i: Instrument) -> f32 {
    // (Measured on held chords, which these are far quieter on than on the
    // phrases the catalogue levels them by. Held-chord audit vs pad median
    // -27.0 LUFS at level 0: air-pads -24.4, dark-pads -25.3, trombone -26.2,
    // horn -26.9, pad -27.0, pipe-pad -27.3, darkpad -27.7, pipes -29.1,
    // tonewheels -29.6, dark-choir -30.0, choir -30.3, monks -30.6,
    // witch-voice -30.7, choir-pads -33.4. Soft vocal
    // rows are intentionally left unboosted.)
    let held = match i {
        Instrument::Sound(Sound::Wheels) => 2.5,
        // (Louder on a song's long notes than on what the catalogue plays.)
        Instrument::Sound(Sound::Viola) => -1.9,
        Instrument::Sound(Sound::Cello) => -2.7,
        Instrument::Sound(Sound::Violin) => 2.0,
        Instrument::Sound(Sound::Upright) => 3.0,
        Instrument::Sound(Sound::Pipes) => 4.5,
        // (Struck, and gone: quieter than what is held.)
        Instrument::Sound(Sound::Grand) => 3.0,
        // (Measured on a bass's riff and on a lead's line, beside the others.)
        Instrument::Sound(Sound::Acid) => 6.0,
        Instrument::Sound(Sound::Hand(synth::instruments::Played::Talkbox)) => -5.0,
        // (The 808s of trap drops stand over a plain one.)
        Instrument::Sound(Sound::Eight(p)) if p.name != "808 bass" => 7.0,
        _ => 0.0,
    };
    node::levels::of(row_of(i)).unwrap_or(0.0) + held
}

/// Every instrument there is, as a song writes it.
pub fn instruments() -> Vec<String> {
    use node::{band, blown, eight, gabber, guitar, kit, pad, struck, sung, tines};
    let fixed = [
        "cello",
        "viola",
        "violin",
        "double-bass",
        "grand",
        "clavinet",
        "harpsichord",
        "pipes",
        "pipe-pad",
        "supersaw-pad",
        "supersaw-lead",
        "tonewheels",
        "low-clap",
        "dull-hat",
        "bowed-low",
        "dark-bell",
        "pluck",
        "strings",
        "glass",
        "acid",
        "triangle-bass",
        "noise",
        "tape-deck",
        "wobble",
    ];
    let mut all: Vec<String> = fixed.map(str::to_owned).to_vec();
    all.extend(BASSES.iter().map(|(name, _)| (*name).to_owned()));
    let mut add = |names: Vec<&str>| all.extend(names.iter().map(|n| n.replace(' ', "-")));
    add(kit::PRESETS
        .iter()
        .map(|p| p.name)
        .filter(|n| n.parse::<u32>().is_err())
        .collect());
    add(vec!["tr808", "tr909"]);
    add(CHARACTERS.iter().map(|c| c.name).collect());
    add(node::riser::SIRENS.iter().map(|r| r.name).collect());
    add(gabber::PRESETS.iter().map(|p| p.name).collect());
    add(eight::PRESETS.iter().map(|p| p.name).collect());
    add(band::PRESETS.iter().map(|p| p.name).collect());
    add(guitar::PRESETS.iter().map(|p| p.name).collect());
    add(pad::PRESETS.iter().map(|p| p.name).collect());
    add(sung::PRESETS.iter().map(|p| p.name).collect());
    add(struck::STRUCK_PRESETS.iter().map(|p| p.name).collect());
    add(tines::PRESETS.iter().map(|p| p.name).collect());
    add(struck::LUTE_PRESETS.iter().map(|p| p.name).collect());
    add(blown::BRASS_PRESETS.iter().map(|p| p.name).collect());
    add(blown::WOOD_PRESETS.iter().map(|p| p.name).collect());
    add(node::played::HANDS.iter().map(|p| p.name()).collect());
    add(STRUCK_SYNTHS.iter().map(|m| name_of(*m)).collect());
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
    scored(song, &|l: Vec<Lean>| l)
}

/// The song as the engine plays it, its leans as `lean` makes them of the
/// song's own.
pub(super) fn scored(
    song: &Song,
    lean: &dyn Fn(Vec<Lean>) -> Vec<Lean>,
) -> Result<(Score, Vec<String>), Refused> {
    let hushes = hushes(&song.music)?;
    let stops = stops(&song.music)?;
    let plan = plan(song)?;
    let mut leans = lean(leans(&plan, &as_played(song, &plan)));
    // (What a scene says of itself goes on top: nobody evens it out again.)
    let says = song.music.events.iter().filter_map(|e| match e.what {
        What::Section { louder, .. } => Some(louder),
        _ => None,
    });
    for (l, by) in leans.iter_mut().zip(says).filter(|l| l.1 != 0.0) {
        l.level = (l.level.0 + by, l.level.1 + by);
    }
    // (A short stop is everyone's: a long one rings out as it was played.)
    let short: Vec<Span> = (hushes.iter().copied())
        .filter(|s| sharp(s, song.bpm))
        .collect();
    let mut score = Score::new(plan.chart(desk(song, &plan, &hushes, &leans)?));
    let mut said = Vec::new();
    let mut echoing: Vec<Rc<str>> = Vec::with_capacity(OWN_ECHOES);
    for p in &song.players {
        let mut own: Vec<Event> = (song.music.events.iter())
            .filter(|e| e.part.as_ref() == Some(&p.name))
            .cloned()
            .collect();
        hush(&mut own, &hushes)?;
        stop_tape(&mut own, &hushes, song.bpm)?;
        if p.chair == Kind::Bass {
            // (But who falls with the tape is heard falling.)
            let falls = |e: &Event| matches!(e.what, What::Note { bend, .. } if bend < 0.0);
            let (falling, mut still): (Vec<Event>, Vec<Event>) = own.into_iter().partition(falls);
            hush(&mut still, &stops)?;
            still.extend(falling);
            own = still;
        }
        own.sort_by_key(|e| e.at);
        let marks: Vec<Event>;
        (marks, own) = (own.into_iter()).partition(|e| matches!(e.what, What::Joins(_)));
        if own.is_empty() {
            let moved = !p.strip_goes.is_empty() || !p.echoes.is_empty();
            if moved && taped_players(&song.music).contains(&p.name) {
                return Err(Refused(format!(
                    "{}: {} is only heard from tape, and nothing on their own strip: say it of who plays the tape",
                    p.at, p.name
                )));
            }
            said.push(format!("{}: {} never plays", p.at, p.name));
            continue;
        }
        let echo = if p.echoes.is_empty() {
            None
        } else {
            if let [one, two] = echoing.as_slice() {
                return Err(Refused(format!(
                    "{}: {} would be the third with an echo to themselves, after {one} and {two}: a song has {OWN_ECHOES}",
                    p.at, p.name
                )));
            }
            echoing.push(p.name.clone());
            score
                .chart
                .desk
                .echoes
                .push(own_echo(p, &hushes, song.bpm)?);
            Some(echoing.len() - 1)
        };
        let name = lasting(&p.name);
        let (tape, live): (Vec<Event>, Vec<Event>) =
            (own.into_iter()).partition(|e| matches!(e.what, What::Read(_)));
        if !tape.is_empty() {
            let turns = |e: &&Event| matches!(e.what, What::Turn { .. });
            if let Some(e) = live.iter().find(turns) {
                return Err(Refused(format!(
                    "{}: {} plays from tape, and what is on it cannot be turned",
                    e.by, p.name
                )));
            }
            let ride = Ride::of(song, &plan, &short, &leans, &tape, &marks)?;
            for (part, mut t) in taped(song, p, name, &tape, &plan)? {
                super::strip::over(&mut t, &p.strip_goes)?;
                if let Some(strip) = super::strip::of(&mut t) {
                    strip.own_echo = echo;
                }
                ride.over(&mut t)?;
                score.push(part, t)?;
            }
        }
        if !live.is_empty() {
            let name = if tape.is_empty() {
                name
            } else {
                lasting(&format!("{name} live"))
            };
            let ride = Ride::of(song, &plan, &short, &leans, &live, &marks)?;
            for (part, mut t, own) in played(song, p, name, &live, &plan, true, &mut said)? {
                let turned = super::turned::lines(p, &live, &own)?;
                super::strip::over(&mut t, &p.strip_goes)?;
                if let Some(strip) = super::strip::of(&mut t) {
                    strip.own_echo = echo;
                }
                ride.over(&mut t)?;
                let turns = p.turns(&t);
                score.push(part, t)?;
                if turns {
                    score.turn(&turned);
                }
            }
        }
    }
    Ok((score, said))
}

pub(super) fn plan(song: &Song) -> Result<Plan, Refused> {
    let mut sections = Vec::new();
    let mut names = BTreeMap::new();
    let mut at = Q::ZERO;
    for e in &song.music.events {
        let What::Section { role, heat, .. } = &e.what else {
            continue;
        };
        if e.at != at {
            return Err(Refused(format!("{}: music outside any section", e.by)));
        }
        at = e.at.plus(e.len)?;
        let n = names.entry(role.clone()).or_insert(0);
        *n += 1;
        sections.push(Section {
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
        });
    }
    // (The engine wants to know where a song is at full weight: a song that
    // never says is so at its hottest.)
    if !sections.iter().any(|s| s.role == Role::Hard) {
        let hottest = (sections.iter_mut()).max_by(|a, b| a.energy.total_cmp(&b.energy));
        if let Some(s) = hottest {
            s.role = Role::Hard;
        }
    }
    if at != song.music.len.0 {
        return Err(Refused("music outside any section".into()));
    }
    Plan::new(Bpm::whole(song.bpm)?, song.key, at, sections)
}

fn hushes(m: &Music) -> Result<Vec<Span>, Refused> {
    let mut spans = Vec::new();
    for e in m.events.iter().filter(|e| e.what == What::Hush) {
        spans.push((e.at, e.at.plus(e.len)?));
    }
    spans.sort();
    // (Two that touch are one silence.)
    let mut out: Vec<(Q, Q)> = Vec::new();
    for (a, b) in spans {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out.into_iter().map(|(a, b)| Span::new(a, b)).collect()
}

/// Where a player's tape brakes to a stop: the low end stops with it.
fn stops(m: &Music) -> Result<Vec<Span>, Refused> {
    let mut out = Vec::new();
    for e in &m.events {
        if let What::Read(r) = &e.what
            && matches!(r.how, How::Brakes(_))
            && !r.back
        {
            out.push(Span::new(e.at, e.at.plus(e.len)?)?);
        }
    }
    Ok(out)
}

/// Whether a stop is short enough to shut the hall as well.
fn sharp(s: &Span, bpm: u32) -> bool {
    (s.to().to_f64() - s.from().to_f64()) * 240.0 / f64::from(bpm.max(1)) <= SHARP
}

/// Tape cut out of the stops the desk is not shut on.
fn stop_tape(events: &mut Vec<Event>, spans: &[Span], bpm: u32) -> Result<(), Refused> {
    for s in spans.iter().filter(|s| !sharp(s, bpm)) {
        let mut kept = Vec::with_capacity(events.len() + 1);
        for e in events.drain(..) {
            let end = e.at.plus(e.len)?;
            if !matches!(e.what, What::Read(_)) || end <= s.from() || e.at >= s.to() {
                kept.push(e);
            } else {
                kept.extend(e.within(e.at, s.from())?);
                kept.extend(e.within(s.to(), end)?);
            }
        }
        *events = kept;
    }
    Ok(())
}

/// What sounds in a hush gone, and what sounds into it stopped.
fn hush(events: &mut Vec<Event>, spans: &[Span]) -> Result<(), Refused> {
    for s in spans {
        // (What a hand turns goes on under a silence, where nobody hears it.)
        let turns = |e: &Event| matches!(e.what, What::Turn { .. } | What::Sway { .. });
        // (A tape runs on: its player's fader is shut on it.)
        events.retain(|e| !s.holds(e.at) || matches!(e.what, What::Read(_)) || turns(e));
        for e in events.iter_mut() {
            if matches!(e.what, What::Read(_)) || turns(e) {
                continue;
            }
            if e.at < s.from() && e.at.plus(e.len)? > s.from() {
                e.len = s.from().minus(e.at)?;
            }
        }
    }
    Ok(())
}

pub(super) const EDGE: Q = Q::ratio::<1, 256>();

/// What the desk does through a section, read from what the song says of
/// it: its level into the master (dB) at its start and at its end, the
/// room's and the echo's returns (dB) and how long the room rings (times
/// the hall's own tail).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lean {
    pub level: (f32, f32),
    pub room: f32,
    pub echo: f32,
    pub tail: f32,
}

/// How far under the hottest section the coolest goes into the master (dB).
const DEEPEST: f32 = 12.0;
/// dB of level a section loses for each decibel by which its heat is under
/// the hottest's (heat taken as an amplitude): more than one, for the
/// master's glue gives back some of what is taken off before it.
const DEPTH: f32 = 1.2;
/// How far under the hard sections, all told, the desk takes a section
/// (dB): what its players already play under them counts, so a section
/// quiet in itself is not buried.
pub(super) const FLOOR: f32 = 13.0;
/// How far under where they met the master before the hard sections meet
/// it now (dB): its glue holds them rather than flattening them, and what
/// lies under them stays under.
const HEADROOM: f32 = 2.0;
/// How far under the last hard section the first goes in (dB): a song
/// climbs to its last.
const CLIMB: f32 = 3.0;
/// How far under a hard section whatever comes before it stays (dB), as it
/// is played and leant together: a drop is louder than what it drops from.
const DROP: f32 = 3.0;
/// The longest stop that shuts the hall too (seconds): in a longer one what
/// was played rings out, as it would in a hall. (A third of a second of nothing
/// hits; eight tenths of it are a hole.)
const SHARP: f64 = 0.5;

/// Each section's lean, by its heat against the song's hottest: as loud
/// as it is hot (heat is amplitude: half as hot, `DEPTH` times 6 dB down),
/// but never more than `FLOOR` under the hard sections with what it plays
/// (`played`: each section's own level as its players play it, dB) counted;
/// the hard sections climbing to the last, a rise swelling half the way to
/// what follows it, and the cooler a section the more of the room and the
/// echo come back and the longer the room rings.
pub(super) fn leans(plan: &Plan, played: &[f32]) -> Vec<Lean> {
    let s = &plan.sections;
    let top = s.iter().map(|x| x.energy).fold(0.0f32, f32::max).max(0.05);
    let cool = |x: &Section| (1.0 - x.energy.max(0.0) / top).clamp(0.0, 1.0);
    let hard: Vec<usize> = (0..s.len())
        .filter(|i| s.get(*i).is_some_and(|x| x.role == Role::Hard))
        .collect();
    let loudest = (hard.iter().filter_map(|i| played.get(*i)))
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let under = |i: usize| match played.get(i) {
        Some(p) if loudest.is_finite() && p.is_finite() => (loudest - p).max(0.0),
        _ => FLOOR,
    };
    let climb = |i: usize| match hard.iter().position(|h| *h == i) {
        Some(k) if hard.len() > 1 => -CLIMB * (hard.len() - 1 - k) as f32 / (hard.len() - 1) as f32,
        _ => 0.0,
    };
    // (The most a section may be leant on, for the hard one after it.)
    let ceiling = |i: usize| -> f32 {
        let next = hard.iter().find(|h| **h > i);
        match (next.and_then(|h| played.get(*h)), played.get(i), next) {
            (Some(drop), Some(here), Some(h)) if drop.is_finite() && here.is_finite() => {
                (drop + climb(*h) - DROP - here).clamp(-DEEPEST, 0.0)
            }
            _ => 0.0,
        }
    };
    let own = |i: usize| -> f32 {
        let Some(x) = s.get(i) else { return 0.0 };
        let heat = DEPTH * 20.0 * (x.energy.max(0.01) / top).log10();
        // (How hot each hard section is, is in how it is played: the desk
        // only climbs through them.)
        match x.role {
            Role::Hard => climb(i),
            _ => {
                let own = heat.clamp(-DEEPEST, 0.0).max(under(i) - FLOOR).min(0.0);
                own.min(ceiling(i))
            }
        }
    };
    (s.iter().enumerate())
        .map(|(i, x)| {
            let from = own(i);
            let to = match (x.role, s.get(i + 1)) {
                // (It swells, and still leaves the drop something to do.)
                (Role::Lift, Some(_)) => {
                    let most = ceiling(i) + 0.5 * DROP;
                    (0.5 * (from + own(i + 1))).min(most.min(0.0)).max(from)
                }
                _ => from,
            };
            let c = cool(x);
            Lean {
                level: (from, to.max(from)),
                room: -3.0 + 9.0 * c,
                echo: -6.0 + 10.0 * c,
                tail: 0.8 + 0.7 * c,
            }
        })
        .collect()
}

/// Smooth hinge: `0` well below `0`, `x` well above `0`, knee width `k`.
fn softplus(x: f64, k: f64) -> f64 {
    let z = x / k;
    if z > 40.0 {
        x
    } else if z < -40.0 {
        0.0
    } else {
        k * z.exp().ln_1p()
    }
}

/// K-weighting approximation by MIDI pitch: low roll-off under ~45 Hz and a
/// presence shelf above ~1.5 kHz, returned as `(low_db, high_db)`.
fn register_weight(pitch: f32) -> (f64, f64) {
    let hz = (440.0 * 2.0f64.powf((f64::from(pitch) - 69.0) / 12.0)).max(15.0);
    let low = -10.0 * (1.0 + (45.0 / hz).powi(2)).log10();
    let high = 2.1 / (1.0 + (1500.0 / hz).powi(2));
    (low, high)
}

/// Master glue and drive soft-limit on a section's pre-master level (dB).
fn master_press(raw_db: f64, (makeup, drive): (f32, f32)) -> f32 {
    let x = raw_db - f64::from(HEADROOM);
    let glued = x - 0.25 * softplus(x + 12.625, 3.0);
    let driven = glued + f64::from(makeup);
    let ceil = -1.0 - 7.0 * f64::from(drive);
    (ceil - softplus(ceil - driven, 6.4)) as f32
}

/// Each section's loudness as its players play it (LUFS, through the master):
/// calibrated by each instrument's own catalogue level, K-weighted by register,
/// with amp compression on distorted guitars, ring length by instrument class,
/// and the master's glue and drive as a soft limit.
fn as_played(song: &Song, plan: &Plan) -> Vec<f32> {
    const BASE: f64 = -12.5;
    const GDIST_OFF: f64 = -2.4;
    const GDIST_VEL: f64 = 0.34;
    const BASS_OFF: f64 = -1.0;
    const WUB_OFF: f64 = 0.8;
    const KIT_OFF: f64 = 0.05;
    const DECK_OFF: f64 = -1.05;
    const SUST_OFF: f64 = -0.8;
    const PLUCK_OFF: f64 = 1.85;
    const PLUCK_TAU: f64 = 0.34;

    let players: BTreeMap<&str, (&Player, f64)> = (song.players.iter())
        .map(|p| {
            (
                &*p.name,
                (p, f64::from(p.channel.level - own_level(p.instrument))),
            )
        })
        .collect();
    let hushed = hushes(&song.music).unwrap_or_default();
    let bar_sec = 240.0 / f64::from(song.bpm.max(1));
    let mut power = vec![0.0f64; plan.sections.len()];

    // (Who only joins it to the next is no measure of how loud a section is.)
    let joining = super::music::joining(&song.music.events);
    for e in &song.music.events {
        if hushed.iter().any(|h| h.holds(e.at)) || joining(e) {
            continue;
        }
        let (Some(&(pl, said)), Some(at)) = (
            e.part.as_deref().and_then(|n| players.get(n)),
            (plan.sections.iter()).position(|s| s.span.holds(e.at)),
        ) else {
            continue;
        };
        let while_ = (e.at, e.at.plus(e.len).unwrap_or(e.at));
        let said = said + super::strip::level(&pl.strip_goes, while_);
        let dur = e.len.to_f64() * bar_sec;
        let vel_db = |v: f32| 20.0 * f64::from(v).max(1e-3).log10();

        let (db, eff_sec) = match e.what {
            What::Read(_) => (BASE + DECK_OFF + said, dur),
            What::Sweep { vel, .. } => (BASE + SUST_OFF + said + vel_db(vel), dur),
            What::Hit { drum, vel, .. } => match pl.instrument {
                Instrument::Gabber(_) => (
                    BASE + BASS_OFF - 4.0 + said + GDIST_VEL * vel_db(vel),
                    dur.min(0.14),
                ),
                _ => {
                    let (kd, hit_s) = match drum {
                        Drum::Kick => (-1.0, 0.11),
                        Drum::Snare
                        | Drum::Clap
                        | Drum::HighTom
                        | Drum::MidTom
                        | Drum::FloorTom
                        | Drum::Timpani => (0.0, 0.10),
                        Drum::Ghost => (-6.0, 0.06),
                        _ => (-3.0, 0.07),
                    };
                    (BASE + KIT_OFF + kd + said + vel_db(vel), hit_s)
                }
            },
            What::Note { pitch, vel, .. } => {
                let (low, high) = register_weight(pitch);
                let vdb = vel_db(vel);
                match pl.instrument {
                    Instrument::Sound(Sound::Guitar(g))
                        if g.patch.voicing.is_some() && g.kind != Kind::Bass =>
                    {
                        (
                            BASE + GDIST_OFF + said + GDIST_VEL * vdb + low + high,
                            dur.min(3.0),
                        )
                    }
                    Instrument::Sound(Sound::Wub(_) | Sound::Formant(_, _)) => {
                        (BASE + WUB_OFF + said + vdb + 0.35 * low + high, dur)
                    }
                    Instrument::Gabber(_) => (
                        BASE + BASS_OFF - 4.0 + said + GDIST_VEL * vdb,
                        dur.min(0.14),
                    ),
                    _ if pl.chair == Kind::Bass
                        || matches!(pl.instrument, Instrument::Sound(Sound::Upright)) =>
                    {
                        (BASE + BASS_OFF + said + vdb + low + high, dur.min(1.5))
                    }
                    Instrument::Brass(_)
                    | Instrument::Noise(_)
                    | Instrument::Sound(
                        Sound::Cloud(_)
                        | Sound::Choir(_)
                        | Sound::BowedLow
                        | Sound::Pipes
                        | Sound::PipePad
                        | Sound::Wheels
                        | Sound::SawPad
                        | Sound::SawLead
                        | Sound::Wood(_)
                        | Sound::Violin
                        | Sound::Viola
                        | Sound::Cello
                        | Sound::Acid
                        | Sound::Wave(_)
                        | Sound::Struck(_)
                        | Sound::Chip(_),
                    ) => (BASE + SUST_OFF + said + vdb + low + high, dur),
                    Instrument::Sound(Sound::Tone(_) | Sound::Eight(_))
                        if matches!(pl.chair, Kind::Lead | Kind::Pad) =>
                    {
                        (BASE + SUST_OFF + said + vdb + low + high, dur)
                    }
                    _ => {
                        let ring = PLUCK_TAU * (1.0 - (-dur / PLUCK_TAU).exp());
                        (BASE + PLUCK_OFF + said + vdb + low + high, ring)
                    }
                }
            }
            _ => continue,
        };
        if let Some(slot) = power.get_mut(at) {
            *slot += 10f64.powf(db / 10.0) * eff_sec;
        }
    }

    (power.iter().zip(&plan.sections))
        .map(|(p, s)| {
            let sec_sec = ((s.span.to().to_f64() - s.span.from().to_f64()) * bar_sec).max(1e-6);
            if *p <= 0.0 {
                f32::NEG_INFINITY
            } else {
                master_press(10.0 * (*p / sec_sec).log10(), song.press)
            }
        })
        .collect()
}

/// So many seconds, in bars (to a 4096th of one).
fn bars_of(secs: f64, bpm: u32) -> Result<Q, Refused> {
    let bars = secs * f64::from(bpm.max(1)) / 240.0;
    Q::bars((bars * 4096.0).round().max(1.0) as i64).over(Q::bars(4096))
}

/// Seconds in which hands stop everything for a breath: quick, and no cut.
const CHOKE: f64 = 0.08;

/// How far what is held over a line has died away by its end (dB).
const DIES: f32 = 12.0;

/// The same, of a last blow that rings by itself (dB): it is gone by then, and
/// nobody hears it end.
const RINGS_OUT: f32 = 30.0;

/// How far under itself whoever runs down is as they begin to (dB).
const SPENT: f32 = 6.0;

/// How far under itself whoever grows begins (dB).
const FAINT: f32 = -30.0;

/// Knots put down in order: what is put down later takes over from where it
/// begins.
#[derive(Default)]
struct Knots(Vec<(Q, f32)>);

impl Knots {
    fn to(&mut self, t: Q, v: f32) {
        while self.0.last().is_some_and(|p| p.0 >= t) {
            self.0.pop();
        }
        self.0.push((t, v));
    }

    /// On to there, if nothing has gone further yet.
    fn on(&mut self, t: Q, v: f32) {
        if self.0.last().is_none_or(|p| p.0 < t) {
            self.0.push((t, v));
        }
    }

    fn line(self) -> Result<Curve, Refused> {
        let mut out = Curve::new();
        for (t, v) in self.0 {
            out.to(t, v)?;
        }
        Ok(out)
    }
}

/// What one player does with the sections' leans: how loud they play and how
/// much of them goes into the room and into the echo.
///   Nothing that already rings is touched, in the hall or out of it: the leans
/// are on what is played and sent, never on what comes back, and a player
/// changes as they next play. So a cymbal struck at the end of a loud section
/// rings out over the quiet one after it, and the hall of a quiet one is not
/// blown up by the loud one's first beat.
struct Ride {
    level: Curve,
    room: Curve,
    echo: Curve,
}

impl Ride {
    fn of(
        song: &Song,
        plan: &Plan,
        hushes: &[Span],
        leans: &[Lean],
        events: &[Event],
        marks: &[Event],
    ) -> Result<Ride, Refused> {
        let s = &plan.sections;
        let mut lingers = Vec::new();
        let late = |m: &&Event| matches!(m.what, What::Joins(Joint::Late | Joint::Rung));
        for m in marks.iter().filter(late) {
            lingers.push(Span::new(m.at, m.at.plus(m.len)?)?);
        }
        // Where they first play in each section they play in.
        let mut enters: BTreeMap<usize, Q> = BTreeMap::new();
        for e in events {
            // (Who lingers is as loud as they were in the section before; and
            // what is only turned is not played yet.)
            let turned = matches!(e.what, What::Turn { .. } | What::Sway { .. });
            if turned || lingers.iter().any(|l| l.holds(e.at)) {
                continue;
            }
            if let Some(k) = s.iter().rposition(|s| s.span.from() <= e.at) {
                let first = enters.entry(k).or_insert(e.at);
                *first = e.at.min(*first);
            }
        }
        let on = |k: usize, t: Q, of: &dyn Fn(&Lean) -> (f32, f32)| -> f32 {
            let (Some(s), Some(l)) = (s.get(k), leans.get(k)) else {
                return 0.0;
            };
            let (a, b) = of(l);
            let len = s.span.to().to_f64() - s.span.from().to_f64();
            let u = (t.to_f64() - s.span.from().to_f64()) / len.max(1e-9);
            a + (b - a) * u.clamp(0.0, 1.0) as f32
        };
        let level = |l: &Lean| l.level;
        // From when to when they go over to each section but the first.
        let mut turns: Vec<(usize, usize, Q, Q)> = Vec::new();
        let beat = Q::ratio::<1, 4>();
        let eighth = Q::ratio::<1, 32>();
        for ((j, _), (k, first)) in enters.iter().zip(enters.iter().skip(1)) {
            let Some(line) = s.get(*k).map(|s| s.span.from()) else {
                continue;
            };
            let louder = on(*k, *first, &level) >= on(*j, line, &level);
            let (from, to) = if louder {
                // (At once: it lands.)
                (first.minus(EDGE.min(*first))?, *first)
            } else if first.minus(line)? < Q::ratio::<1, 16>() {
                // (They play on, softer: half an eighth on either side.)
                (line.minus(eighth.min(line))?, line.plus(eighth)?)
            } else {
                (line.max(first.minus(beat.min(*first))?), *first)
            };
            turns.push((*j, *k, from, to));
        }
        let ridden = |of: &dyn Fn(&Lean) -> (f32, f32)| -> Result<Curve, Refused> {
            let mut out = Knots::default();
            let first = enters.keys().next().copied().unwrap_or_default();
            out.to(Q::ZERO, on(first, Q::ZERO, of));
            for (j, k, from, to) in &turns {
                let (Some(was), Some(is)) = (s.get(*j), s.get(*k)) else {
                    continue;
                };
                for t in [was.span.from(), was.span.to()] {
                    if t < *from {
                        out.on(t, on(*j, t, of));
                    }
                }
                out.to(*from, on(*j, *from, of));
                out.to(*to, on(*k, *to, of));
                out.on(is.span.from(), on(*k, is.span.from(), of));
            }
            if let Some(k) = enters.keys().next_back().copied()
                && let Some(last) = s.get(k)
            {
                // (Who plays in one section only has gone over to none.)
                out.on(last.span.from(), on(k, last.span.from(), of));
                out.on(last.span.to(), on(k, last.span.to(), of));
            }
            out.line()
        };
        let mut level = ridden(&level)?;
        // (Each of these is a hand of its own on the same fader.)
        for h in hushes {
            let len = h.to().minus(h.from())?;
            let quick = bars_of(CHOKE, song.bpm)?.min(len.over(Q::bars(2))?);
            let mut stopped = Knots::default();
            stopped.to(h.from(), 0.0);
            stopped.to(h.from().plus(quick)?, -90.0);
            stopped.to(h.to().minus(EDGE.min(quick))?, -90.0);
            stopped.to(h.to(), 0.0);
            level = both(&level, &stopped.line()?, |a, b| a + b)?;
        }
        for m in marks.iter().filter(|m| m.what == What::Joins(Joint::Grown)) {
            let mut grown = Knots::default();
            if m.at > Q::ZERO {
                grown.to(m.at.minus(EDGE.min(m.at))?, 0.0);
            }
            grown.to(m.at, FAINT);
            grown.to(m.at.plus(m.len)?, 0.0);
            level = both(&level, &grown.line()?, |a, b| a + b)?;
        }
        for m in marks {
            let mut end = m.at.plus(m.len)?;
            let (from, by, again) = match m.what {
                What::Joins(Joint::Held) => (0.0, DIES, Some(end)),
                What::Joins(Joint::Spent) => (-SPENT, DIES, Some(end)),
                // (They stay down until they next play: a string that is let go
                // is not heard being let go.)
                What::Joins(Joint::Rung) => {
                    // (And a chord that changes may end their note sooner.)
                    let mut over = m.at;
                    for e in events {
                        let held = matches!(e.what, What::Note { .. });
                        if held && e.at >= m.at && e.at < end {
                            over = over.max(e.at.plus(e.len)?);
                        }
                    }
                    if over > m.at {
                        end = end.min(over);
                    }
                    let next = events.iter().map(|e| e.at).filter(|t| *t >= end).min();
                    (0.0, RINGS_OUT, next)
                }
                _ => continue,
            };
            let mut dies = Knots::default();
            if from < 0.0 {
                dies.to(m.at.minus(EDGE.min(m.at))?, 0.0);
            }
            dies.to(m.at, from);
            dies.to(end, from - by);
            if let Some(t) = again {
                dies.on(t.minus(EDGE.min(t))?, from - by);
                dies.to(t.max(end.plus(EDGE)?), 0.0);
            }
            level = both(&level, &dies.line()?, |a, b| a + b)?;
        }
        Ok(Ride {
            level,
            room: ridden(&|l| (l.room, l.room))?,
            echo: ridden(&|l| (l.echo, l.echo))?,
        })
    }

    /// `part` played so.
    fn over(&self, part: &mut Part) -> Result<(), Refused> {
        let Some(strip) = super::strip::of(part) else {
            return Ok(());
        };
        let on = |ride: &Curve, by: f32| -> Result<Curve, Refused> {
            let mut out = Curve::new();
            for (t, v) in ride.points() {
                out.to(*t, (v + by).clamp(-96.0, 24.0))?;
            }
            Ok(out)
        };
        strip.fader = on(&self.level, strip.track.level)?;
        for (bus, lean, held) in [
            (Bus::Room, &self.room, strip.track.room),
            (Bus::Echo, &self.echo, strip.track.echo),
        ] {
            if let Some((_, ride)) = strip.rides.iter_mut().find(|r| r.0 == bus) {
                *ride = on(&both(lean, ride, |a, b| a + b)?, 0.0)?;
            } else if let Some(held) = held {
                strip.rides.push((bus, on(lean, held)?));
            }
        }
        Ok(())
    }
}

/// How long the hall rings (seconds) over the song: each section's own, gone
/// over to in half a bar; and before a hard section no longer than a short stop
/// lasts, so that nothing is left as the blow falls, or twice as long as a longer
/// one, that would be a hole: there it has fallen by thirty dB. (Before any other
/// it rings on over the line.)
fn ringing(song: &Song, plan: &Plan, hushes: &[Span], leans: &[Lean]) -> Result<Curve, Refused> {
    let tail = |k: usize| {
        let by = leans.get(k).map_or(1.0, |l| l.tail);
        (song.hall.0 * by).clamp(0.3, 8.0)
    };
    let mut out = Knots::default();
    out.to(Q::ZERO, tail(0));
    for (k, s) in plan.sections.iter().enumerate().skip(1) {
        out.to(s.span.from(), tail(k.saturating_sub(1)));
        out.to(s.span.from().plus(Q::ratio::<1, 2>())?, tail(k));
    }
    let mut out = out.line()?;
    let falls = |h: &&Span| {
        let hard = |s: &&Section| s.role == Role::Hard;
        (plan.sections.iter().filter(hard)).any(|s| s.span.from() == h.to())
    };
    for h in hushes.iter().filter(falls) {
        let secs = (h.to().to_f64() - h.from().to_f64()) * 240.0 / f64::from(song.bpm.max(1));
        let by = if sharp(h, song.bpm) { 0.9 } else { 2.0 };
        let short = (by * secs as f32).clamp(0.3, 8.0);
        let mut most = Knots::default();
        most.to(h.from(), 8.0);
        most.to(h.from().plus(EDGE)?, short);
        most.to(h.to(), short);
        most.to(h.to().plus(Q::ratio::<1, 8>())?, 8.0);
        out = both(&out, &most.line()?, f32::min)?;
    }
    Ok(out)
}

/// The hall, the master, and how long the hall rings: what each player gives
/// them is their own ([`Ride`]).
fn desk(song: &Song, plan: &Plan, hushes: &[Span], leans: &[Lean]) -> Result<Desk, Refused> {
    let mut d = plain_desk();
    (d.space.decay, d.space.size) = song.hall;
    if let Some(damp) = song.hall_damp {
        d.space.damp = damp;
        if song.hall.0 > 3.5 {
            let u = ((song.hall.0 - 3.5) / 2.5).clamp(0.0, 1.0);
            d.room_low_cut = Some(240.0 + 160.0 * u);
        }
    }
    // (Three quarters of a beat; under 23 a minute, where the engine has no
    // echo so long, half of that.)
    let echo = 45.0 / f64::from(song.bpm);
    d.space.echo = if echo > 2.0 { echo / 2.0 } else { echo } as f32;
    d.master.glue_db = -13.0;
    d.master.ratio = 2.2;
    (d.master.makeup_db, d.master.drive) = song.press;
    d.master.shelf_db = song.weight;
    if song.stage {
        d.stage = Some(synth::fx::desk::Staged::live());
    }
    d.level.to(Q::ZERO, -HEADROOM)?;
    d.echo_return = let_go_in(hushes)?;
    d.room_decay = ringing(song, plan, hushes, leans)?;
    echoing(song, &mut d)?;
    Ok(d)
}

/// The echo a player has to themselves: what their sound says of it from when on, or
/// their line. Where neither does any more it is as the song's.
fn to_themselves(
    p: &Player,
    each: &[(Q, super::turned::Settings)],
    songs: Option<(f64, f32)>,
) -> Vec<(Q, (f64, f32))> {
    let line = p.echoes.first().map(|e| e.1);
    let says = |s: &super::turned::Settings| {
        let of = |word: &str| {
            s.iter()
                .rev()
                .find(|w| w.0 == word)
                .and_then(|w| w.1.still())
        };
        Some((of("echoes")?, of("echo-back")? as f32))
    };
    if line.is_none() && each.iter().all(|e| says(&e.1).is_none()) {
        return Vec::new();
    }
    let none = line.or(songs).unwrap_or((0.75, 0.35));
    (each.iter())
        .map(|(since, sound)| (*since, says(sound).unwrap_or(none)))
        .collect()
}

/// The most players of a song who have an echo to themselves: each is as dear as the
/// one all share.
const OWN_ECHOES: usize = 2;

/// The echo as the song and its scenes have it. Its time turned while it sounds would
/// bend it in pitch, and what goes round in it would come back at the new one: so as a
/// scene with another time begins the old one is let go, and nothing of it is heard or
/// kept until the first of the new could be there.
fn echoing(song: &Song, d: &mut Desk) -> Result<(), Refused> {
    let beat = 60.0 / f64::from(song.bpm.max(1));
    let secs = |e: Option<(f64, f32)>| e.map(|(beats, back)| (beats * beat, back));
    let own = secs(song.echoes).unwrap_or((f64::from(d.space.echo), d.space.feedback));
    (d.space.echo, d.space.feedback) = (own.0 as f32, own.1);
    let scenes = song.music.events.iter().filter_map(|e| match &e.what {
        What::Section { echoes, .. } => Some((e.at, secs(*echoes).unwrap_or(own))),
        _ => None,
    });
    let (time, back, heard) = turned_echo(own, scenes, song.bpm)?;
    (d.echo_time, d.echo_back) = (time, back);
    if !heard.points().is_empty() {
        d.echo_return = both(&d.echo_return, &heard, f32::min)?;
    }
    Ok(())
}

/// An echo's time (s), how much comes back and its return (dB) as lines, from what it
/// is at first and what it is from when on: none of them where nothing changes.
fn turned_echo(
    first: (f64, f32),
    changes: impl Iterator<Item = (Q, (f64, f32))>,
    bpm: u32,
) -> Result<(Curve, Curve, Curve), Refused> {
    let turn = Q::ratio::<1, 2048>();
    let (mut time, mut back, mut heard) = (Knots::default(), Knots::default(), Knots::default());
    let mut was = first;
    for (at, now) in changes {
        if now == was {
            continue;
        }
        if at <= Q::ZERO {
            time.to(Q::ZERO, now.0 as f32);
            back.to(Q::ZERO, now.1);
            was = now;
            continue;
        }
        let before = at.minus(turn)?;
        time.on(Q::ZERO, was.0 as f32);
        back.on(Q::ZERO, was.1);
        time.to(before, was.0 as f32);
        time.to(at, now.0 as f32);
        back.to(before, was.1);
        if now.0 != was.0 {
            let first = at.plus(bars_of(now.0, bpm)?)?.minus(turn)?;
            back.to(at, 0.0);
            back.to(first.minus(turn)?, 0.0);
            back.to(first, now.1);
            heard.to(at.minus(Q::ratio::<1, 32>())?, 0.0);
            heard.to(before, -60.0);
            heard.to(first.minus(turn)?, -60.0);
            heard.to(first, 0.0);
        } else {
            back.to(at, now.1);
        }
        was = now;
    }
    Ok((time.line()?, back.line()?, heard.line()?))
}

/// How much of what the page says comes back really does: an echo keeps nothing of what
/// lies low and little of what lies high, each time round. (Measured: 0.82 of a tune's,
/// 0.72 of a snare's.)
const KEPT: f32 = 0.8;

/// How loud (dB) all repeats of an echo are together against the usual one's, if so much
/// comes back and the side it begins on is turned down to `first` of itself.
fn piled(back: f32, first: f32) -> f32 {
    // (Each is on the other side from the one before, and so much of it.)
    let all = |g: f32, first: f32| 10.0 * ((first * first + g * g) / (1.0 - g.powi(4))).log10();
    all(back, first) - all(0.35, 1.0)
}

/// What a desk makes for a player who has an echo to themselves. It begins on the other
/// side from where they stand, or its repeats would only thicken them; and of one in the
/// middle it leans to neither, for its first repeat is the loudest and is turned down to
/// what the second is. (Who bows is now left, now right, as the string goes.) And the more
/// of it comes back, the less is given in: a held line would drown in its own repeats.
fn own_echo(p: &Player, hushes: &[Span], bpm: u32) -> Result<OwnEcho, Refused> {
    let beat = 60.0 / f64::from(bpm.max(1));
    let each: Vec<(Q, (f64, f32))> = (p.echoes.iter())
        .map(|(t, (beats, back))| (*t, (beats * beat, *back)))
        .collect();
    let first = each.first().map_or((0.375, 0.35), |e| e.1);
    let (mut time, mut back, heard) = turned_echo(first, each.into_iter(), bpm)?;
    if time.points().is_empty() {
        time.to(Q::ZERO, first.0 as f32)?;
        back.to(Q::ZERO, first.1)?;
    }
    let heard = both(&let_go_in(hushes)?, &heard, f32::min)?;
    // (Down to half of itself and no further: of one that hardly comes back a second time
    // the first is all there is.)
    let first_down = match p.channel.pan == 0.0 {
        true => (KEPT * first.1).clamp(0.5, 1.0),
        false => 1.0,
    };
    let piled = |back: f32| piled(back, first_down);
    let mut less = Knots::default();
    let mut was = first.1;
    less.to(Q::ZERO, -piled(was));
    for (t, (_, back)) in p.echoes.iter().filter(|e| e.0 > Q::ZERO) {
        if *back != was {
            less.to(t.minus(Q::ratio::<1, 2048>())?, -piled(was));
            less.to(*t, -piled(*back));
            was = *back;
        }
    }
    let heard = both(&less.line()?, &heard, |a, b| (a + b).clamp(-60.0, 6.0))?;
    Ok(OwnEcho {
        time,
        back,
        heard,
        right: p.channel.pan < 0.0,
        even: 1.0 - first_down,
    })
}

/// An echo's return over the song's stops: it has no end of its own to be told, and is
/// let go there.
fn let_go_in(hushes: &[Span]) -> Result<Curve, Refused> {
    let mut out = Curve::new();
    for h in hushes {
        let mut echoes = Knots::default();
        echoes.to(h.from(), 0.0);
        echoes.to(h.to(), -30.0);
        echoes.to(h.to().plus(Q::ratio::<1, 2>())?, 0.0);
        out = both(&out, &echoes.line()?, f32::min)?;
    }
    Ok(out)
}

/// The rides a player's notes ask for: each setting held from the note that
/// brought it to the one that changes it.
fn rides(strip: &mut Strip, airs: &[(Q, Air)]) -> Result<(), Refused> {
    let line = |of: &dyn Fn(Air) -> f32| -> Result<Option<Curve>, Refused> {
        if airs.iter().all(|a| of(a.1) == 0.0) {
            return Ok(None);
        }
        let mut out = Curve::new();
        let mut was: Option<(Q, f32)> = None;
        for (t, a) in airs {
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

/// Evaluate a piecewise-linear [`Curve`] at `t`, defaulting to `fallback` if empty.
fn sample_curve(c: &Curve, t: Q, fallback: f32) -> f32 {
    let pts = c.points();
    let Some(&(t0, v0)) = pts.first() else {
        return fallback;
    };
    if t <= t0 {
        return v0;
    }
    let idx = pts.partition_point(|&(pt, _)| pt <= t);
    let Some(&(ta, va)) = pts.get(idx.saturating_sub(1)) else {
        return v0;
    };
    let Some(&(tb, vb)) = pts.get(idx) else {
        return va;
    };
    let span = (tb.to_f64() - ta.to_f64()).max(1e-9);
    let u = ((t.to_f64() - ta.to_f64()) / span).clamp(0.0, 1.0) as f32;
    va + u * (vb - va)
}

/// Apply continuous post-amp gain (dB) and lowpass warmth rides from `tether`.
fn apply_tether_rides(strip: &mut Strip, pts: &[(Q, f32, f32)]) -> Result<(), Refused> {
    if pts.iter().any(|&(_, g, _)| g.abs() > 1e-4) {
        let mut gain = Curve::new();
        for &(t, g, _) in pts {
            gain.to(t, g)?;
        }
        strip.gain = Some(Box::new(gain));
    }
    if pts.iter().any(|&(_, _, d)| d > 1e-4) {
        let mut hz = Curve::new();
        for &(t, _, d) in pts {
            let tether_hz = 18_000.0 * (350.0f32 / 18_000.0).powf(d);
            let cur_hz = sample_curve(&strip.lowpass, t, 18_000.0);
            hz.to(t, cur_hz.min(tether_hz))?;
        }
        strip.lowpass = hz;
    }
    Ok(())
}

/// How much of what a stroke asks for is missing from what is heard: a bow
/// and a breath, modelled as they are, get only brighter where a player would
/// get louder as well. (Measured: a dozen notes at each of four strengths.)
fn missing(i: Instrument) -> f64 {
    match i {
        Instrument::Sound(Sound::Violin | Sound::Viola) => 0.8,
        Instrument::Sound(Sound::Upright) => 0.7,
        Instrument::Sound(Sound::Cello) => 0.55,
        Instrument::Sound(Sound::Wood(w)) if w.name == "clarinet" => 0.7,
        Instrument::Sound(Sound::Wood(_)) | Instrument::Brass(_) => 0.45,
        _ => 0.0,
    }
}

/// What makes up for it, note by note: a small step is a swell all the way
/// from one note to the next, a great one comes with the note.
pub(super) fn swells(i: Instrument, events: &[Event]) -> Result<Option<Curve>, Refused> {
    let missing = missing(i);
    let mut hardest: std::collections::BTreeMap<Q, f32> = Default::default();
    for e in events {
        if let What::Note { vel, .. } = e.what {
            let v = hardest.entry(e.at).or_insert(vel);
            *v = v.max(vel);
        }
    }
    follow(missing, hardest)
}

/// A gain that goes with how hard each note is struck, `missing` of it.
fn follow(
    missing: f64,
    hardest: std::collections::BTreeMap<Q, f32>,
) -> Result<Option<Curve>, Refused> {
    if missing <= 0.0 || hardest.is_empty() {
        return Ok(None);
    }
    let mut gain = Curve::new();
    let mut last: Option<(Q, f32)> = None;
    for (at, vel) in hardest {
        // (0.75 is as hard as a tune is played where nothing is said.)
        let db = missing * 20.0 * (f64::from(vel).max(0.02) / 0.75).log10();
        let db = db.clamp(-18.0, 2.0) as f32;
        if let Some((from, was)) = last
            && (db - was).abs() > 3.0
        {
            let before = at.minus(at.minus(from)?.over(Q::bars(2))?.min(Q::ratio::<1, 64>()))?;
            gain.to(before, was)?;
        }
        gain.to(at, db)?;
        last = Some((at, db));
    }
    Ok(Some(gain))
}

/// The guitars a riff is chugged on: there a hand lies on the strings
/// however long it goes on.
const CHUGS: [&str; 4] = ["thall", "eight string", "baritone", "djent"];

/// Scratch.
pub static HAND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A stroke that is left to ring among short ones, from B3 up: the hand stays on it.
fn stays_on(notes: &mut [Placed<Note>], bpm: u32) {
    let bar = 240.0 / f64::from(bpm.max(1));
    notes.sort_by_key(|n| n.at);
    let mut struck: Vec<(usize, usize)> = Vec::new();
    for k in 0..notes.len() {
        match struck.last_mut() {
            Some(s) if notes[s.0].at == notes[k].at => s.1 = k + 1,
            _ => struck.push((k, k + 1)),
        }
    }
    let long = |s: (usize, usize), notes: &[Placed<Note>]| {
        notes[s.0..s.1].iter().map(|n| n.len.to_f64() * bar).fold(0.0, f64::max)
    };
    for w in struck.windows(3) {
        let high = notes[w[1].0..w[1].1].iter().any(|n| n.v.pitch >= 59.0);
        let lone = (0.2..0.8).contains(&long(w[1], notes)) && long(w[0], notes) < 0.2 && long(w[2], notes) < 0.2;
        if high && lone {
            for n in &mut notes[w[1].0..w[1].1] {
                (n.v.intent.short, n.v.intent.accent, n.v.intent.joined) = (true, false, false);
            }
        }
    }
}

/// Eight strokes or more as fast as a wrist goes, none with room after it,
/// are a tremolo: the strings ring under the pick from one to the next.
/// (Fewer, or with gaps between them, are what they were: short notes under
/// a palm.)
fn tremolos(notes: &mut [Placed<Note>], guitar: &str, bpm: u32) -> Result<(), Refused> {
    if CHUGS.contains(&guitar) {
        if HAND.load(std::sync::atomic::Ordering::Relaxed) {
            stays_on(notes, bpm);
        }
        return Ok(());
    }
    notes.sort_by_key(|n| n.at);
    let bar = 240.0 / f64::from(bpm.max(1));
    // (A hand lands a little late, never by so much.)
    let slack = Q::ratio::<1, 64>();
    let mut from = 0;
    while let Some(first) = notes.get(from) {
        let (mut at, mut end) = (first.at, first.at.plus(first.len)?);
        let (mut to, mut strokes) = (from, 0);
        while let Some(n) = notes.get(to) {
            let fast = n.len.to_f64() * bar <= 0.17;
            if !fast || (n.at != at && n.at > end.plus(slack)?) {
                break;
            }
            strokes += usize::from(to == from || n.at != at);
            (at, end) = (n.at, end.max(n.at.plus(n.len)?));
            to += 1;
        }
        if strokes >= 8 {
            for n in notes.get_mut(from..to).unwrap_or_default() {
                let i = &mut n.v.intent;
                (i.tremolo, i.short, i.joined, i.accent) = (true, false, false, false);
            }
        }
        from = to.max(from + 1);
    }
    Ok(())
}

/// How much of a tremolo's force an amp driven flat leaves out: picked softly
/// it is as loud as ever, where a player rolls the volume back.
const FLATTENED: f64 = 0.8;

/// `gain` with the tremolo strokes' own force in it (and no other note's).
fn eased(gain: Option<Box<Curve>>, notes: &[Placed<Note>]) -> Result<Option<Box<Curve>>, Refused> {
    if !notes.iter().any(|n| n.v.intent.tremolo) {
        return Ok(gain);
    }
    let mut hardest: std::collections::BTreeMap<Q, f32> = Default::default();
    for n in notes {
        // (0.75: as it is.)
        let vel = if n.v.intent.tremolo {
            n.v.vel.get().min(0.75)
        } else {
            0.75
        };
        let v = hardest.entry(n.at).or_insert(vel);
        *v = v.max(vel);
    }
    let (Some(ride), was) = (follow(FLATTENED, hardest)?, gain.unwrap_or_default()) else {
        return Ok(None);
    };
    together(&ride, &was)
}

/// How far a bass's note is let down while it is held (dB), from when after
/// its stroke and until when (s).
const HELD_DOWN: f32 = -3.0;
const HELD_FROM: f64 = 0.15;
const HELD_BY: f64 = 0.5;

/// `gain` with a bass's held notes let down under their own strokes: its
/// strings ring for seconds, and would cover who plays over them. (Short
/// notes, and every stroke, are as they were.)
fn let_down(
    gain: Option<Box<Curve>>,
    notes: &[Placed<Note>],
    bpm: u32,
) -> Result<Option<Box<Curve>>, Refused> {
    let bar = 240.0 / f64::from(bpm.max(1));
    let mut starts: Vec<(Q, Q)> = Vec::new();
    for n in notes {
        starts.push((n.at, n.at.plus(n.len)?));
    }
    starts.sort();
    starts.dedup_by_key(|s| s.0);
    let mut ride = Curve::new();
    for (k, (at, end)) in starts.iter().enumerate() {
        let next = starts.get(k + 1).map(|n| n.0);
        let end = next.map_or(*end, |n| n.min(*end));
        let long = end.minus(*at)?.to_f64() * bar;
        if long <= HELD_FROM + 0.05 {
            continue;
        }
        let into = |secs: f64| at.plus(Q::ratio::<1, 1024>().times((secs / bar * 1024.0) as i64)?);
        let way = ((long - HELD_FROM) / (HELD_BY - HELD_FROM)).min(1.0);
        let down = HELD_DOWN * way as f32;
        ride.to(into(HELD_FROM)?, 0.0)?;
        // (Up again within a 256th of the bar, before the next stroke.)
        let up = end.minus(Q::ratio::<1, 256>())?;
        let by = into(HELD_BY.min(long))?.min(up);
        if by <= into(HELD_FROM)? {
            continue;
        }
        ride.to(by, down)?;
        if up > by {
            ride.to(up, down)?;
        }
        ride.to(end, 0.0)?;
    }
    if ride.is_empty() {
        return Ok(gain);
    }
    together(&ride, &gain.unwrap_or_default())
}

/// Two simultaneous fader moves, in dB.
pub(super) fn together(ride: &Curve, was: &Curve) -> Result<Option<Box<Curve>>, Refused> {
    let sum = |a: f32, b: f32| (a + b).clamp(-96.0, 24.0);
    Ok(Some(Box::new(both(ride, was, sum)?)))
}

/// Two lines at once, `how` one and the other come to (nothing said is 0).
pub(super) fn both(
    one: &Curve,
    other: &Curve,
    how: impl Fn(f32, f32) -> f32,
) -> Result<Curve, Refused> {
    let mut at: Vec<Q> = (one.points().iter().chain(other.points()))
        .map(|p| p.0)
        .collect();
    at.sort();
    at.dedup();
    let mut out = Curve::new();
    for t in at {
        out.to(
            t,
            how(sample_curve(one, t, 0.0), sample_curve(other, t, 0.0)),
        )?;
    }
    Ok(out)
}

/// Whether that is a kick, of a kit or of who plays nothing else.
pub(super) fn is_kick(players: &[Player], e: &Event) -> bool {
    let gabber = |p: &Player| {
        matches!(p.instrument, Instrument::Gabber(_)) && e.part.as_ref() == Some(&p.name)
    };
    match e.what {
        What::Hit { drum, .. } => drum == Drum::Kick,
        What::Note { .. } => players.iter().any(gabber),
        _ => false,
    }
}

/// When what `is` so is struck, and how hard, on the tapes that run too: all that is
/// on them, if it is so of who plays the tape. What falls within a 256th of a bar is
/// one stroke, as hard as the hardest.
pub(super) fn struck(music: &Music, is: &dyn Fn(&Event) -> bool) -> Result<Vec<(Q, f32)>, Refused> {
    let loud = |e: &Event| match e.what {
        What::Hit { vel, .. } | What::Note { vel, .. } => Some(vel),
        _ => None,
    };
    let hushes = hushes(music)?;
    let mut raw: Vec<(Q, f32)> = Vec::new();
    for e in music.events.iter().filter(|e| e.part.is_some()) {
        let What::Read(r) = &e.what else {
            if is(e) && !hushes.iter().any(|s| s.holds(e.at)) {
                raw.extend(loud(e).map(|vel| (e.at, vel)));
            }
            continue;
        };
        if !r.onward() || r.speed <= Q::ZERO || matches!(r.how, How::Brakes(_)) {
            continue;
        }
        let from = Q::sixteenths(r.cue)
            .plus(r.from)?
            .plus(r.speed.scale(r.into)?)?;
        let to = from.plus(e.len.scale(r.speed)?)?;
        let all = is(e);
        for k in &r.reel.music.events {
            if k.at >= from
                && k.at < to
                && (all || is(k))
                && let Some(vel) = loud(k)
            {
                raw.push((e.at.plus(k.at.minus(from)?.over(r.speed)?)?, vel));
            }
        }
    }
    raw.sort_by_key(|&(at, _)| at);
    let mut out: Vec<(Q, f32)> = Vec::new();
    for (at, vel) in raw {
        match out.last_mut() {
            Some(last) if at.minus(last.0)? < EDGE => last.1 = last.1.max(vel),
            _ => out.push((at, vel)),
        }
    }
    Ok(out)
}

/// Two singing strings at most. When a third enters, the inside one lets
/// go (or never starts). A pair shares the power of one only while paired.
fn duet(notes: &mut Vec<Placed<Note>>, strip: &mut Strip) -> Result<(), Refused> {
    notes.sort_by_key(|n| n.at);
    let mut held = Vec::<(usize, Q, f32)>::new();
    let mut stops = Vec::new();
    for (i, n) in notes.iter().enumerate() {
        held.retain(|(_, end, _)| *end > n.at);
        held.push((i, n.at.plus(n.len)?, n.v.pitch));
        if held.len() > 2 {
            held.sort_by(|a, b| a.2.total_cmp(&b.2));
            stops.push((held.remove(1).0, n.at));
        }
    }
    for (i, at) in stops {
        if let Some(n) = notes.get_mut(i) {
            n.len = at.minus(n.at)?;
        }
    }
    notes.retain(|n| n.len > Q::ZERO);
    let mut changes = BTreeMap::new();
    for n in notes {
        *changes.entry(n.at).or_insert(0) += 1;
        *changes.entry(n.at.plus(n.len)?).or_insert(0) -= 1;
    }
    let mut ride = Curve::new();
    let mut sounding = 0;
    for (at, change) in changes {
        let paired = sounding == 2;
        sounding += change;
        if paired == (sounding == 2) {
            continue;
        }
        let before = at.minus(EDGE)?;
        if let Some(&(last, db)) = ride.points().last()
            && last < before
        {
            ride.to(before, db)?;
        } else if ride.is_empty() && before > Q::ZERO {
            ride.to(before, 0.0)?;
        }
        ride.to(at, if paired { 0.0 } else { -3.01 })?;
    }
    if !ride.is_empty() {
        strip.gain = together(&ride, &strip.gain.take().unwrap_or_default())?;
    }
    Ok(())
}

/// Where a player has no pitch port, spend the end of the note on the
/// destination. Do it a voice at a time so a bow never joins the wrong
/// string in a chord, and the new notes cannot move the line an octave.
fn stepped(
    instrument: Instrument,
    music: &mut Line,
    range: Option<(f32, f32)>,
) -> Result<(), Refused> {
    let (bow, keys) = match instrument {
        Instrument::Sound(Sound::Cello | Sound::Viola | Sound::Violin | Sound::Upright) => {
            (true, false)
        }
        Instrument::Sound(Sound::Grand | Sound::Pipes | Sound::PipePad) => (false, true),
        Instrument::Sound(Sound::Cloud(_)) => (false, false),
        _ => return Ok(()),
    };
    let Line::Notes(_, voices) = music else {
        return Ok(());
    };
    for voice in voices {
        if !voice.iter().any(|n| n.v.intent.glide.is_some()) {
            continue;
        }
        for mut note in std::mem::take(voice) {
            let Some(glide) = note.v.intent.glide.take() else {
                voice.push(note);
                continue;
            };
            let by = glide.to();
            if keys && by.abs() <= 2.0 {
                voice.push(note);
                continue;
            }
            let by = if bow { by } else { by.round() };
            let pitch = reached(
                note.v.pitch + by.clamp(-127.0, 127.0),
                range.unwrap_or((0.0, 127.0)),
            );
            if pitch == note.v.pitch {
                voice.push(note);
                continue;
            }
            let half = note.len.over(Q::bars(2))?;
            let len = if keys {
                Q::ratio::<1, 32>().min(half)
            } else {
                half
            };
            note.len = note.len.minus(len)?;
            note.v.intent.short = false;
            let mut end = note.clone();
            end.at = note.at.plus(note.len)?;
            end.len = len;
            end.v.pitch = pitch;
            end.v.intent.accent = false;
            end.v.intent.joined = bow;
            if keys {
                end.v.vel = Vel::new(0.7 * f64::from(note.v.vel.get()))?;
            }
            voice.extend([note, end]);
        }
    }
    Ok(())
}

type Parts = Vec<(&'static str, Part)>;

/// The same, each with what its own notes say of how they are played.
type Owned = Vec<(&'static str, Part, Vec<Event>)>;

/// What notes say of themselves, by when they begin and how high they are.
type Marked = BTreeMap<(Q, u32), Vec<Vec<Event>>>;

fn key(n: &Placed<Note>) -> (Q, u32) {
    (n.at, n.v.pitch.to_bits())
}

/// Whether some note says of itself what another that sounds with it does not.
fn apart(voices: &[Vec<Placed<Note>>], marked: &Marked) -> Result<bool, Refused> {
    let says = |n: &Placed<Note>| {
        let own = marked.get(&key(n)).and_then(|all| all.last());
        own.map(|own| own.iter().map(|e| &e.what).collect::<Vec<_>>())
    };
    for (i, voice) in voices.iter().enumerate() {
        for n in voice {
            let Some(own) = says(n) else {
                continue;
            };
            let end = n.at.plus(n.len)?;
            for (_, other) in voices.iter().enumerate().filter(|(j, _)| *j != i) {
                let from = other.partition_point(|m| m.at < n.at).saturating_sub(1);
                for m in other.iter().skip(from).take_while(|m| m.at < end) {
                    let with = m.at.plus(m.len)? > n.at;
                    if with && (m.at != n.at || says(m).as_ref() != Some(&own)) {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

/// Notes and strokes, through the engine's own player of the instrument.
fn played(
    song: &Song,
    p: &Player,
    name: &'static str,
    events: &[Event],
    plan: &Plan,
    live: bool,
    said: &mut Vec<String>,
) -> Result<Owned, Refused> {
    let mut strip = p.strip()?;
    let airs: Vec<(Q, Air)> = (events.iter())
        .filter_map(|e| match e.what {
            What::Note { air, .. } | What::Hit { air, .. } => Some((e.at, air)),
            _ => None,
        })
        .collect();
    rides(&mut strip, &airs)?;
    if let Some(pts) = song.tether_rides.as_ref().and_then(|r| r.for_part(&p.name))
        && !pts.is_empty()
    {
        apply_tether_rides(&mut strip, pts)?;
    }
    if strip.gain.is_none() {
        strip.gain = swells(p.instrument, events)?.map(Box::new);
    }
    let mut notes = Vec::new();
    let mut struck = false;
    let mut sweeps = Vec::new();
    // (A siren wails between two low notes, wind goes all the way.)
    let (low, high) = match p.instrument {
        Instrument::Noise(r) if r.cycle > 0.0 => (110.0, 440.0),
        _ => (250.0, 9_000.0),
    };
    let mut sways: Vec<Sway> = Vec::new();
    let sung = |e: &&Event| matches!(e.what, What::Note { .. });
    let free: Vec<bool> = (events.iter().filter(sung))
        .map(|e| e.pull == Pull::Free)
        .collect();
    let scenes = song.swings()?;
    let clock = Clock {
        bpm: plan.bpm.get(),
        swing: song.swing,
        scenes: &scenes,
    };
    let swing_band = live && !matches!(p.chair, Kind::Pad) && band_swings(song);
    for e in events {
        match &e.what {
            What::Note { pitch, .. } if !(0.0..128.0).contains(pitch) => {
                return Err(Refused(format!("{}: no such note as {pitch}", e.by)));
            }
            What::Note { bend, .. } if bend.abs() > bend_reach(p.instrument) => {
                return Err(Refused(format!(
                    "{}: {} bends a note by {} half steps at most, not {bend}",
                    e.by,
                    p.name,
                    bend_reach(p.instrument)
                )));
            }
            What::Note {
                pitch,
                vel,
                joined,
                short,
                accent,
                bend,
                ..
            } => {
                let (at, len) = if swing_band {
                    swung_span(e.at, e.len, clock.swing_on(e.at.times(16)?.floor()))?
                } else {
                    (e.at, e.len)
                };
                notes.push(Placed {
                    at,
                    len,
                    v: Note {
                        pitch: *pitch,
                        vel: Vel::new(f64::from(*vel))?,
                        intent: Intent {
                            joined: *joined,
                            accent: *accent,
                            short: *short,
                            tremolo: false,
                            glide: (*bend != 0.0)
                                .then(|| Glide::new(0.0, *bend, Q::ratio::<1, 2>(), Q::BAR))
                                .transpose()?,
                        },
                    },
                });
            }
            What::Hit { .. } => struck = true,
            What::Sweep { up, vel } => sweeps.push(Placed {
                at: e.at,
                len: e.len,
                v: Sweep {
                    from_hz: if *up { low } else { high },
                    to_hz: if *up { high } else { low },
                    vel: Vel::new(f64::from(*vel))?,
                },
            }),
            What::Turn { .. } => {}
            What::Sway { period, depth } => sways.push(Sway {
                at: e.at,
                end: e.at.plus(e.len)?,
                period: *period,
                depth: *depth,
            }),
            What::Read(_)
            | What::Hush
            | What::Out(_)
            | What::Over(..)
            | What::Joins(_)
            | What::Section { .. }
            | What::Stands(_) => {}
        }
    }
    if let Instrument::Sound(Sound::Guitar(g)) = p.instrument {
        tremolos(&mut notes, g.name, song.bpm)?;
        strip.gain = eased(strip.gain, &notes)?;
        if g.kind == Kind::Bass {
            strip.gain = let_down(strip.gain, &notes, song.bpm)?;
        }
    }
    let bench = |role: Kind, strip: Strip| p.bench(role, strip);
    let mut out = Owned::new();
    let mut lines = Vec::new();
    let mut marked = Marked::new();
    if struck {
        let Instrument::Kit(kit) = p.instrument else {
            return Err(Refused(format!(
                "{}: {} is given drums and is no kit",
                p.at, p.name
            )));
        };
        let bar = (song.meter.to_f64() * 16.0).round() as i64;
        let voice = if live {
            let locks = slam_locks(song, p, plan, events);
            drummed(
                p,
                kit,
                events,
                clock,
                bar,
                song.seed,
                Some((plan.end, &locks)),
            )?
            .0
        } else {
            // (On tape: keep each stroke inside its sixteenth so no slice cuts an attack.)
            let closed = Player {
                afterimage: None,
                ..p.clone()
            };
            drummed(&closed, kit, events, clock, bar, song.seed, None)?.0
        };
        let mut live_strip = strip.clone();
        live_strip.mics = p.mics.map(Box::new);
        out.push((
            name,
            Part::Voiced {
                voice: Box::new(voice),
                out: Out::Strip(live_strip),
            },
            Vec::new(),
        ));
    }
    if !notes.is_empty() {
        match p.instrument {
            Instrument::Kit(_) => {
                return Err(Refused(format!(
                    "{}: {} is given notes and is a kit",
                    p.at, p.name
                )));
            }
            Instrument::Deck => {
                return Err(Refused(format!(
                    "{}: {} is a tape deck and is given notes: put them on a reel",
                    p.at, p.name
                )));
            }
            Instrument::Noise(_) => {
                return Err(Refused(format!(
                    "{}: {} is wind and is given notes",
                    p.at, p.name
                )));
            }
            Instrument::Gabber(g) => {
                let mut own = Vec::new();
                for (n, e) in notes.iter().zip(events.iter().filter(sung)) {
                    for mut m in super::turned::own(e) {
                        m.at = n.at;
                        m.len = n.len;
                        own.push(m);
                    }
                }
                out.push((name, kicks(g, &notes, strip.clone())?, own));
            }
            Instrument::Sound(_) | Instrument::Brass(_) => {
                // (A note out of reach is played an octave or more nearer,
                // where the player can reach it, and nobody else's notes
                // move: before the band seats them, which moves whole
                // parts.)
                let range = bench(p.chair, strip.clone()).compass(p.chair);
                if let Some(reach) = range {
                    let line: Vec<(Q, Q, f32)> =
                        notes.iter().map(|n| (n.at, n.len, n.v.pitch)).collect();
                    let low = p.chair == Kind::Bass;
                    heard_reach(|| (p.name.to_string(), reach, low, line.clone()));
                    let cuts: Vec<Q> = plan.sections.iter().map(|s| s.span.from()).collect();
                    let (seats, wide) = seated(&line, &free, &cuts, reach, low);
                    for (n, to) in notes.iter_mut().zip(seats) {
                        n.v.pitch = to;
                    }
                    for (at, from, to) in wide {
                        let by = events.iter().filter(sung).find(|e| e.at == at);
                        said.push(format!(
                            "{}: {} has no octave for this tune: it goes from {from} to {to}, \
                             and {} to {} is in reach (bar {:.2})",
                            by.map_or(&p.at, |e| &e.by),
                            p.name,
                            reach.0,
                            reach.1,
                            at.to_f64() + 1.0
                        ));
                    }
                }
                // (What a note says of itself, by when it begins and what it has
                // become: it goes where that goes.)
                let mut said_of = Marked::new();
                for (n, e) in notes.iter().zip(events.iter().filter(sung)) {
                    let own = super::turned::own(e);
                    if !own.is_empty() {
                        said_of.entry(key(n)).or_default().push(own);
                    }
                }
                // (A bow or a single singing string holds one line.)
                let_go(&mut notes)?;
                let single =
                    matches!(p.instrument, Instrument::Sound(Sound::Guitar(g)) if g.patch.single);
                if single {
                    duet(&mut notes, &mut strip)?;
                }
                for n in &notes {
                    let Some(mut own) = said_of.get_mut(&key(n)).and_then(Vec::pop) else {
                        continue;
                    };
                    for e in &mut own {
                        e.at = n.at;
                        e.len = n.len;
                    }
                    marked.entry(key(n)).or_default().push(own);
                }
                let mut voices = Line::pitched(p.chair, notes)?;
                stepped(p.instrument, &mut voices, range)?;
                let bowed = matches!(
                    p.instrument,
                    Instrument::Sound(
                        Sound::Cello
                            | Sound::Viola
                            | Sound::Violin
                            | Sound::Upright
                            | Sound::BowedLow
                    )
                );
                match voices {
                    Line::Notes(role, voices) if bowed || single => {
                        for v in voices {
                            let line = Line::Notes(role, vec![v]);
                            lines.push((bench(p.chair, strip.clone()), line));
                        }
                    }
                    // (Who says something of itself while another says otherwise
                    // has a part to itself, or both would be played so.)
                    Line::Notes(role, voices) if apart(&voices, &marked)? => {
                        let says =
                            |v: &Vec<Placed<Note>>| v.iter().any(|n| marked.contains_key(&key(n)));
                        let (own, others): (Vec<_>, Vec<_>) = voices.into_iter().partition(says);
                        let own = own.into_iter().map(|v| vec![v]);
                        for voices in std::iter::once(others).chain(own) {
                            if !voices.is_empty() {
                                let line = Line::Notes(role, voices);
                                lines.push((bench(p.chair, strip.clone()), line));
                            }
                        }
                    }
                    all => lines.push((bench(p.chair, strip.clone()), all)),
                }
            }
        }
    }
    if !sweeps.is_empty() {
        let wind = match p.instrument {
            Instrument::Noise(preset) => preset,
            _ => node::riser::NOISE,
        };
        let band = Band::new(plain_desk()).seat(
            ListedPlayer {
                role: Kind::Colour,
                name: "sweep",
                recipe: node::Riser::new(wind),
                pitch: Some(node::Riser::PITCH),
            },
            strip.clone(),
        );
        lines.push((band, Line::Sweeps(sweeps)));
    }
    // (What holds one line at a time has a player for each: found by asking
    // it to play them all.)
    let mut each = Vec::new();
    for (band, music) in lines {
        let alone = band.perform(&Arrangement {
            plan: plan.clone(),
            tracks: vec![Track {
                name: "asked",
                music: music.clone(),
            }],
        })?;
        let crowded =
            |r: &crate::pattern::band::Report| r.missed.iter().any(|m| m.1 == Reason::NoSeat);
        match music {
            Line::Notes(role, voices) if alone.1.iter().any(crowded) => {
                for v in voices.into_iter().take(6) {
                    each.push((bench(role, strip.clone()), Line::Notes(role, vec![v])));
                }
            }
            music => each.push((band, music)),
        }
    }
    for (i, (band, music)) in each.into_iter().enumerate() {
        let name = if i == 0 && out.is_empty() {
            name
        } else {
            lasting(&format!("{name} {}", i + out.len() + 1))
        };
        let mut own = Vec::new();
        if let Line::Notes(_, voices) = &music {
            for n in voices.iter().flatten() {
                own.extend(
                    marked
                        .get_mut(&key(n))
                        .and_then(Vec::pop)
                        .into_iter()
                        .flatten(),
                );
            }
        }
        let mut music = music;
        let mut tries = 0;
        let (made, reports) = loop {
            tries += 1;
            let (made, reports) = band.perform(&Arrangement {
                plan: plan.clone(),
                tracks: vec![Track {
                    name,
                    music: music.clone(),
                }],
            })?;
            // (A note out of reach is played where the player can.)
            if tries > 3 || !reports.iter().any(|r| fold(&mut music, &r.missed)) {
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
            for octaves in r.voices.iter().flatten().filter(|v| **v != 0) {
                let (n, way) = (
                    octaves.unsigned_abs(),
                    if *octaves > 0 { "up" } else { "down" },
                );
                let s = if n == 1 { "" } else { "s" };
                heard_moved(|| format!("{}: {} is played {n} octave{s} {way}", p.at, p.name));
            }
        }
        for (k, (n, part)) in made.parts().iter().enumerate() {
            let n = if k == 0 {
                n
            } else {
                lasting(&format!("{name} {n} {k}"))
            };
            let mut part = part.clone();
            if let Part::Wobble(w) = &mut part {
                if let Some((open, swing)) = super::strip::mouth(&p.strip_goes)? {
                    let own = w.mouth.get_or_insert_with(|| Mouth {
                        periods: vec![(Q::ZERO, Q::BAR)],
                        depth: Curve::new(),
                        open: Curve::new(),
                        struck: Vec::new(),
                    });
                    own.depth = match own.depth.points().is_empty() {
                        true => swing,
                        false => both(&own.depth, &swing, |a, b| a * b)?,
                    };
                    own.open = open;
                }
                w.mouth = swayed(w, &sways)?;
            }
            out.push((n, part, own.clone()));
        }
    }
    if let Some(first) = events.iter().find(|e| matches!(e.what, What::Sway { .. }))
        && !out.iter().any(|(_, p, _)| matches!(p, Part::Wobble(_)))
    {
        return Err(Refused(format!(
            "{}: {} has no mouth to open and shut: only a bass that wobbles is wobbled",
            first.by, p.name
        )));
    }
    Ok(out)
}

/// How a mouth moves from one time to another, as the page says.
struct Sway {
    at: Q,
    end: Q,
    period: Q,
    depth: f32,
}

/// What a mouth does for a while: swing, begun at `since`, or be held.
#[derive(Clone, Copy, PartialEq)]
enum Going {
    Swing { since: Q, period: Q, depth: f32 },
    Held(f32),
}

/// The beats of a page's mouth cut at every stroke, none over the one before,
/// and when it starts anew. A swing longer than its own beat goes on in the
/// next, if that is one of the same and nothing is struck there.
fn goings(sways: &[&Sway], strokes: &[Q]) -> Result<Vec<(Q, Q, Going)>, Refused> {
    let mut out: Vec<(Q, Q, Going)> = Vec::new();
    let mut done = Q::ZERO;
    for s in sways {
        let from = s.at.max(done);
        if from >= s.end {
            continue;
        }
        done = s.end;
        if s.period <= Q::ZERO {
            out.push((from, s.end, Going::Held(s.depth)));
            continue;
        }
        let swing = |since: Q| Going::Swing {
            since,
            period: s.period,
            depth: s.depth,
        };
        let mut since = from;
        if s.period > s.end.minus(s.at)?
            && !strokes.contains(&from)
            && let Some((_, end, Going::Swing { since: was, .. })) = out.last()
            && *end == from
            && out.last().is_some_and(|l| l.2 == swing(*was))
        {
            since = *was;
        }
        let mut at = from;
        for n in strokes.iter().filter(|n| from < **n && **n < s.end) {
            out.push((at, *n, swing(since)));
            (at, since) = (*n, *n);
        }
        out.push((at, s.end, swing(since)));
    }
    Ok(out)
}

/// A wobble's mouth as its page writes it, where it does, and elsewhere as its
/// player moves it. It starts shut at each new beat, and at each note struck;
/// what is still open then shuts just before, no quicker than the ear lets
/// pass.
fn swayed(w: &crate::pattern::score::Wobble, sways: &[Sway]) -> Result<Option<Mouth>, Refused> {
    let (Some(own), false) = (&w.mouth, sways.is_empty()) else {
        return Ok(w.mouth.clone());
    };
    let mut sways: Vec<&Sway> = sways.iter().filter(|s| s.end > s.at).collect();
    sways.sort_by_key(|s| s.at);
    let mut strokes: Vec<Q> = w.notes.iter().map(|n| n.at).collect();
    strokes.sort();
    strokes.dedup();
    let goings = goings(&sways, &strokes)?;
    let written = |t: Q| goings.iter().any(|g| g.0 <= t && t < g.1);
    let theirs = |t: Q| (own.periods.iter()).rfind(|p| p.0 <= t).map(|p| p.1);
    let mut periods: BTreeMap<Q, Q> = (own.periods.iter())
        .filter(|p| !written(p.0))
        .copied()
        .collect();
    let mut struck = Vec::new();
    let mut depth = Curve::new();
    let mut open = Curve::new();
    // (A step a two-thousandth of a bar long, while the mouth is shut.)
    let edge = Q::ratio::<1, 2048>();
    let go = |line: &mut Curve, t: Q, v: f32| match line.points().last().copied() {
        Some((last, was)) if last >= t => match was == v {
            true => Ok(()),
            false => line.to(last.plus(edge)?, v),
        },
        _ => line.to(t, v),
    };
    // (And how long an open one takes to shut, or a shut one to be open.)
    let slope = |from: Q, to: Q| -> Result<Q, Refused> {
        let quarter = to.minus(from)?.scale(Q::ratio::<1, 4>())?;
        Ok(quarter.min(Q::ratio::<1, 64>()))
    };
    // (Theirs is how deep they swing, and how far their sound holds them open.)
    let as_theirs = |line: &mut Curve,
                     (theirs, none): (&Curve, f32),
                     from: Q,
                     to: Option<Q>|
     -> Result<(), Refused> {
        let sampled = |t: Q| sample_curve(theirs, t, none);
        let shut = match to {
            Some(to) => Some(to.minus(slope(from, to)?)?),
            None => None,
        };
        go(line, from, sampled(from))?;
        for (t, v) in theirs.points() {
            if *t > from.plus(edge)? && shut.is_none_or(|shut| *t < shut) {
                line.to(*t, *v)?;
            }
        }
        if let (Some(shut), Some(to)) = (shut, to) {
            go(line, shut, sampled(shut))?;
            go(line, to, 0.0)?;
        }
        Ok(())
    };
    let held = !own.open.points().is_empty();
    let mut done = Q::ZERO;
    for (k, &(from, to, going)) in goings.iter().enumerate() {
        if from > done {
            as_theirs(&mut depth, (&own.depth, 1.0), done, Some(from))?;
            if held {
                as_theirs(&mut open, (&own.open, 0.0), done, Some(from))?;
            } else {
                go(&mut open, done, 0.0)?;
                go(&mut open, from, 0.0)?;
            }
        }
        let next = goings.get(k + 1).filter(|n| n.0 == to).map(|n| n.2);
        let before = k.checked_sub(1).and_then(|k| goings.get(k));
        let before = before.filter(|b| b.1 == from).map(|b| b.2);
        let slope = slope(from, to)?;
        match going {
            Going::Held(v) => {
                go(&mut depth, from, 0.0)?;
                go(&mut depth, to, 0.0)?;
                if before != Some(going) {
                    go(&mut open, from, 0.0)?;
                    go(&mut open, from.plus(slope)?, v)?;
                }
                if next == Some(going) {
                    go(&mut open, to, v)?;
                } else {
                    go(&mut open, to.minus(slope)?, v)?;
                    go(&mut open, to, 0.0)?;
                }
            }
            Going::Swing {
                since,
                period,
                depth: deep,
            } => {
                go(&mut open, from, 0.0)?;
                go(&mut open, to, 0.0)?;
                go(&mut depth, from, deep)?;
                // (After whole swings it is shut of itself.)
                if next == Some(going) || to.minus(since)?.over(period)?.den() == 1 {
                    go(&mut depth, to, deep)?;
                } else {
                    go(&mut depth, to.minus(slope)?, deep)?;
                    go(&mut depth, to, 0.0)?;
                }
                if since == from {
                    periods.insert(from, period);
                    struck.push(from);
                }
            }
        }
        if !written(to)
            && let Some(p) = theirs(to)
        {
            periods.entry(to).or_insert(p);
            struck.push(to);
        }
        done = to;
    }
    as_theirs(&mut depth, (&own.depth, 1.0), done, None)?;
    if held {
        as_theirs(&mut open, (&own.open, 0.0), done, None)?;
    } else {
        go(&mut open, done, 0.0)?;
    }
    if open.points().iter().all(|p| p.1 == 0.0) {
        open = Curve::new();
    }
    Ok(Some(Mouth {
        periods: periods.into_iter().collect(),
        depth,
        open,
        struck,
    }))
}

/// What the players moved from where it is written, kept for the
/// instruments that read it (a song says nothing of it: the engine plays
/// what it can).
#[cfg(test)]
pub(super) static MOVED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A player's notes as written (when, how long, pitch), with its reach and
/// whether it keeps low: for the instruments that compare ways of reaching.
#[cfg(test)]
pub(super) type Written = (String, (f32, f32), bool, Vec<(Q, Q, f32)>);
#[cfg(test)]
pub(super) static REACHED: Mutex<Vec<Written>> = Mutex::new(Vec::new());

#[cfg(test)]
fn heard_reach(written: impl FnOnce() -> Written) {
    REACHED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(written());
}

#[cfg(not(test))]
fn heard_reach<W>(_: impl FnOnce() -> W) {}

/// The phrases of a line: notes with less than a beat of rest between them.
fn phrases(line: &[(Q, Q, f32)]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..line.len()).collect();
    order.sort_by(|a, b| {
        let at = |i: &usize| line.get(*i).map(|n| n.0).unwrap_or(Q::ZERO);
        at(a).cmp(&at(b))
    });
    let rest = Q::ratio::<1, 4>();
    let mut phrases: Vec<Vec<usize>> = Vec::new();
    let mut end: Option<Q> = None;
    for i in order {
        let Some(&(at, len, _)) = line.get(i) else {
            continue;
        };
        let joined = end.is_some_and(|e| e.plus(rest).is_ok_and(|e| at < e));
        match phrases.last_mut() {
            Some(p) if joined => p.push(i),
            _ => phrases.push(vec![i]),
        }
        let to = at.plus(len).unwrap_or(at);
        end = Some(end.map_or(to, |e| e.max(to)));
    }
    phrases
}

/// Where a tune that is `free` lies wider than its player reaches: from when,
/// and between which notes.
pub(super) type Wide = (Q, f32, f32);

/// As [`gathered`], but no note of a `free` phrase is moved without the rest:
/// what is said note for note as it is written goes up where it is written up.
/// It is seated whole, in the octave nearest where it is written that has all
/// of it; if none has, each scene of it (they begin at `cuts`), or eight bars
/// of one, or four. Four bars wider than the player are named.
pub(super) fn seated(
    line: &[(Q, Q, f32)],
    free: &[bool],
    cuts: &[Q],
    reach: (f32, f32),
    low: bool,
) -> (Vec<f32>, Vec<Wide>) {
    let mut out = gathered(line, reach, low);
    let mut wide = Vec::new();
    let pitch = |i: usize| line.get(i).map_or(0.0, |n| n.2);
    let octave = |p: &[usize]| {
        let fits = |k: i32| {
            let there = |i: &usize| pitch(*i) + 12.0 * k as f32;
            p.iter().all(|i| (reach.0..=reach.1).contains(&there(i)))
        };
        // (Between as far up and down, a part that keeps low goes down.)
        (-10..=10)
            .filter(|k| fits(*k))
            .min_by_key(|k| (k.abs(), if low { *k } else { -*k }))
    };
    // (Which scene a note is in, and which eight or four bars of it.)
    let part = |i: usize, bars: i64| {
        let at = line.get(i).map_or(Q::ZERO, |n| n.0);
        let scene = cuts.partition_point(|c| *c <= at);
        let from = (scene.checked_sub(1).and_then(|s| cuts.get(s))).map_or(0.0, |c| c.to_f64());
        let nth = match bars {
            0 => 0,
            n => ((at.to_f64() - from + 1e-6) / n as f64).floor() as i64,
        };
        (scene, nth)
    };
    for p in phrases(line) {
        let moved = |i: usize| out.get(i).map_or(0.0, |o| o - pitch(i));
        let one = p.first().map_or(0.0, |i| moved(*i));
        if !p.iter().all(|i| free.get(*i) == Some(&true)) || p.iter().all(|i| moved(*i) == one) {
            continue;
        }
        let mut todo = vec![(p, -1i64)];
        while let Some((p, bars)) = todo.pop() {
            if let Some(k) = octave(&p) {
                for i in &p {
                    if let Some(o) = out.get_mut(*i) {
                        *o = pitch(*i) + 12.0 * k as f32;
                    }
                }
                continue;
            }
            let less = match bars {
                -1 => 0,
                0 => 8,
                8 => 4,
                _ => {
                    let all = || p.iter().map(|i| pitch(*i));
                    let from = p
                        .first()
                        .and_then(|i| line.get(*i))
                        .map_or(Q::ZERO, |n| n.0);
                    let lowest = all().fold(f32::INFINITY, f32::min);
                    let highest = all().fold(f32::NEG_INFINITY, f32::max);
                    wide.push((from, lowest, highest));
                    continue;
                }
            };
            todo.extend(
                p.chunk_by(|a, b| part(*a, less) == part(*b, less))
                    .map(|c| (c.to_vec(), less)),
            );
        }
    }
    wide.sort_by_key(|w| w.0);
    (out, wide)
}

/// Where a player plays each note of a line within its reach `lo..=hi`:
/// what belongs together moves together. A phrase (notes with less than a
/// beat of rest between them) moves as one by the fewest octaves that bring
/// all of it within reach; the whole part moves only where most of its
/// phrases need the same move, so a few strays never carry the rest; and
/// only a phrase wider than the reach, or a long one with a stray note in
/// a dozen, has single notes folded, its outliers alone. A part that keeps `low` (a bass), in doubt, stays low.
pub(super) fn gathered(line: &[(Q, Q, f32)], (lo, hi): (f32, f32), low: bool) -> Vec<f32> {
    let phrases = phrases(line);
    let pitch = |i: usize| line.get(i).map_or(0.0, |n| n.2);
    let fits = |p: &[usize], k: i32| {
        p.iter()
            .all(|i| (lo..=hi).contains(&(pitch(*i) + 12.0 * k as f32)))
    };
    // (The fewest octaves; between as few up and down, the lower for a part
    // that keeps low, else the one that sits nearer the middle of the reach.)
    let middle = 0.5 * (lo + hi);
    let rank = |p: &[usize], k: i32| {
        let mean = p.iter().map(|i| pitch(*i)).sum::<f32>() / p.len().max(1) as f32;
        let off = (mean + 12.0 * k as f32 - middle).abs();
        (k.abs(), if low { k } else { 0 }, (off * 16.0) as i64)
    };
    // (A few strays in a long line do not carry the rest of it with them: not
    // where they are leapt to, and folded are no further from their
    // neighbours. The top of a line that climbs to it is no stray.)
    let strays = |p: &[usize]| {
        let inside = |i: usize| (lo..=hi).contains(&pitch(i));
        let mut n = 0;
        for (k, i) in p.iter().enumerate().filter(|(_, i)| !inside(**i)) {
            n += 1;
            let folded = reached(pitch(*i), (lo, hi));
            let beside = [k.checked_sub(1), Some(k + 1)];
            let leapt = (beside.into_iter().flatten())
                .filter_map(|b| p.get(b))
                .all(|b| {
                    let there = reached(pitch(*b), (lo, hi));
                    (folded - there).abs() <= (pitch(*i) - pitch(*b)).abs()
                });
            if !leapt {
                return false;
            }
        }
        n > 0 && 12 * n <= p.len()
    };
    let need = |p: &[usize]| {
        if strays(p) {
            return Some(0);
        }
        (-10..=10)
            .filter(|k| fits(p, *k))
            .min_by_key(|k| rank(p, *k))
    };
    let needs: Vec<Option<i32>> = phrases.iter().map(|p| need(p)).collect();
    let mut votes: BTreeMap<i32, usize> = BTreeMap::new();
    for k in needs.iter().flatten() {
        *votes.entry(*k).or_default() += 1;
    }
    let whole = (votes.iter())
        .find(|(k, n)| **k != 0 && 2 * **n > phrases.len())
        .map(|(k, _)| *k);
    let mut out: Vec<f32> = line.iter().map(|n| n.2).collect();
    for (p, own) in phrases.iter().zip(&needs) {
        let k = match (whole, own) {
            (Some(w), _) if fits(p, w) => Some(w),
            (_, own) => *own,
        };
        match k {
            Some(k) => {
                for i in p {
                    if let Some(o) = out.get_mut(*i) {
                        *o = reached(pitch(*i) + 12.0 * k as f32, (lo, hi));
                    }
                }
            }
            // (Wider than the reach: where most of it is reached, and the
            // outliers folded alone.)
            None => {
                let count = |k: i32| {
                    let fit = p
                        .iter()
                        .filter(|i| (lo..=hi).contains(&(pitch(**i) + 12.0 * k as f32)));
                    fit.count()
                };
                let best = (-10..=10)
                    .max_by_key(|k| (count(*k), std::cmp::Reverse(rank(p, *k))))
                    .unwrap_or(0);
                for i in p {
                    if let Some(o) = out.get_mut(*i) {
                        *o = reached(pitch(*i) + 12.0 * best as f32, (lo, hi));
                    }
                }
            }
        }
    }
    out
}

fn heard_moved(line: impl FnOnce() -> String) {
    #[cfg(test)]
    MOVED.lock().unwrap_or_else(|e| e.into_inner()).push(line());
    #[cfg(not(test))]
    let _ = line;
}

/// A pitch moved by whole octaves into `lo..=hi`, where it can be (as it
/// is where it is already, or where no octave of it is).
pub(super) fn reached(pitch: f32, reach: (f32, f32)) -> f32 {
    node::octave_in(pitch, reach).unwrap_or(pitch)
}

/// Moves the notes a player could not reach an octave towards those it
/// could; whether any was moved.
fn fold(music: &mut Line, missed: &[(usize, Reason)]) -> bool {
    let Line::Notes(_, voices) = music else {
        return false;
    };
    let mut reached: Vec<f32> = (voices.iter().flatten().enumerate())
        .filter(|(i, _)| missed.iter().all(|m| m.0 != *i))
        .map(|(_, n)| n.v.pitch)
        .collect();
    reached.sort_by(f32::total_cmp);
    let middle = reached.get(reached.len() / 2).copied().unwrap_or(60.0);
    let mut moved = false;
    for (i, why) in missed {
        if *why == Reason::Compass
            && let Some(n) = voices.iter_mut().flatten().nth(*i)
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
                let pitch = if (lo..=hi).contains(&n.v.pitch) {
                    n.v.pitch
                } else {
                    lo + (n.v.pitch - lo).rem_euclid(12.0)
                };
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
    };
    Ok(Part::Voiced {
        voice: Box::new(v),
        out: Out::Strip(strip),
    })
}

/// A player's tapes: a deck for each take.
fn taped(
    song: &Song,
    p: &Player,
    name: &'static str,
    events: &[Event],
    plan: &Plan,
) -> Result<Parts, Refused> {
    if !matches!(p.instrument, Instrument::Kit(_) | Instrument::Deck) {
        return Err(Refused(format!(
            "{}: {} cuts tape and is no kit and no tape-deck",
            p.at, p.name
        )));
    }
    // (In the order they are first heard: a take added later moves none.)
    let decks = reels(events);
    let mut out = Parts::new();
    for (i, (take, reads)) in decks.iter().enumerate() {
        let mut strip = p.strip()?;
        let (bpm, worn) = take.reel.or(p.tape).unwrap_or((song.bpm, 0.2));
        // (Everybody on it sounds as they do where it is first heard.)
        let at = reads.iter().map(|e| e.at).min().unwrap_or(Q::ZERO);
        let recorded = record(song, p, take, (bpm, worn), plan, at)?;
        // (What the deck's own compressor makes up is taken back at its
        // fader: the players come off it as loud as they went on.)
        if matches!(p.instrument, Instrument::Deck) {
            strip.track.level = deck_level(song, p, take) - recorded.chain.makeup;
        }
        let deck = tape::deck(&recorded, reads, song.meter)?;
        rides(&mut strip, &deck.airs)?;
        strip.crush = deck.crush;
        let tape = Tape {
            take: recorded,
            grid: Q::sixteenths(1),
            phrases: deck.phrases,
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

/// Who is on the tapes that are read here, and on those that are on them. (Each tape is
/// looked at once: a copy of a copy is read in many places, and each of those in many.)
fn taped_players(music: &Music) -> BTreeSet<Rc<str>> {
    let (mut who, mut seen) = (BTreeSet::new(), BTreeSet::new());
    let reels = |m: &Music| -> Vec<Rc<Taken>> {
        let on = |e: &Event| match &e.what {
            What::Read(r) => Some(r.reel.clone()),
            _ => None,
        };
        m.events.iter().filter_map(on).collect()
    };
    let mut todo = reels(music);
    while let Some(tape) = todo.pop() {
        if seen.insert(Rc::as_ptr(&tape)) {
            who.extend(on_tape(&tape.music));
            todo.extend(reels(&tape.music));
        }
    }
    who
}

/// Who is recorded on this tape itself.
fn on_tape(tape: &Music) -> impl Iterator<Item = Rc<str>> + '_ {
    tape.events.iter().filter_map(|e| e.part.clone())
}

/// The reads of each reel, in the order the reels are first heard.
fn reels(events: &[Event]) -> Vec<(Rc<Taken>, Vec<Event>)> {
    let mut decks: Vec<(Rc<Taken>, Vec<Event>)> = Vec::new();
    for e in events {
        if let What::Read(r) = &e.what {
            match decks.iter_mut().find(|d| d.0 == r.reel) {
                Some(deck) => deck.1.push(e.clone()),
                None => decks.push((r.reel.clone(), vec![e.clone()])),
            }
        }
    }
    decks
}

/// A deck's level for a reel: as loud as its players would be at their
/// own levels played live (on the reel each plays as its instrument comes,
/// the catalogue's level not yet on it), and the deck's own word on top. (On a copy of
/// a copy too: who plays there, and how loud, is what it was on the first.)
fn deck_level(song: &Song, p: &Player, take: &Taken) -> f32 {
    let mut on = taped_players(&take.music);
    on.extend(on_tape(&take.music));
    let sum = |each: &dyn Fn(&Player) -> f32| -> Option<f32> {
        let power: f32 = (song.players.iter())
            .filter(|q| on.contains(&q.name))
            .map(|q| 10f32.powf(each(q) / 10.0))
            .sum();
        (power > 0.0).then(|| 10.0 * power.log10())
    };
    let said = p.channel.level - own_level(p.instrument);
    let live = sum(&|q| q.channel.level - own_level(q.instrument));
    let raw = sum(&|q| -own_level(q.instrument) - node::levels::raised(row_of(q.instrument)));
    match (live, raw) {
        (Some(live), Some(raw)) => said + live - raw,
        _ => p.channel.level,
    }
}

/// A kit's part as it was played, and what was struck when.
type Drummed = (Voiced<Kit>, Vec<(Q, Mark)>);

/// A note that rings a hair into the next one is let go as that begins: a
/// hand a little early asks for no second player.
fn let_go(notes: &mut [Placed<Note>]) -> Result<(), Refused> {
    let hair = Q::ratio::<1, 32>();
    let mut starts: Vec<Q> = notes.iter().map(|n| n.at).collect();
    starts.sort();
    starts.dedup();
    for n in notes.iter_mut() {
        let end = n.at.plus(n.len)?;
        let from = end.minus(hair)?.max(n.at);
        let next = starts.get(starts.partition_point(|s| *s <= from));
        if let Some(next) = next.filter(|s| **s < end && **s > n.at) {
            n.len = next.minus(n.at)?;
        }
    }
    Ok(())
}

/// Whether a drummer is in the middle of something at sixteenth `step`: the
/// written strokes (`asked`, in order) on either side are less than two
/// beats apart.
fn goes_on(asked: &[i64], step: i64) -> bool {
    let next = asked.partition_point(|s| *s < step);
    let after = asked.get(next);
    if after == Some(&step) {
        return true;
    }
    match (next.checked_sub(1).and_then(|k| asked.get(k)), after) {
        (Some(a), Some(b)) => b - a < 8,
        _ => false,
    }
}

impl Song {
    /// How each scene swings that does not as the song does, or comes after one that
    /// did not: from which sixteenth, and how.
    fn swings(&self) -> Result<Vec<(i64, f64)>, Refused> {
        let mut out: Vec<(i64, f64)> = Vec::new();
        for e in &self.music.events {
            let What::Section { swing, .. } = &e.what else {
                continue;
            };
            let to = swing.unwrap_or(self.swing);
            if to != out.last().map_or(self.swing, |s| s.1) {
                out.push((e.at.times(16)?.floor(), to));
            }
        }
        Ok(out)
    }

    fn swing_at(&self, at: Q) -> Result<f64, Refused> {
        let step = at.times(16)?.floor();
        let scenes = self.swings()?;
        Ok((scenes.iter().rfind(|s| s.0 <= step)).map_or(self.swing, |s| s.1))
    }

    /// The most it swings anywhere.
    fn most_swing(&self) -> f64 {
        let scenes = self.swings().unwrap_or_default();
        scenes.iter().map(|s| s.1).fold(self.swing, f64::max)
    }
}

/// Odd-sixteenth swing lean in milliseconds (`0.0` when straight).
fn odd_swing_ms(song: &Song) -> f64 {
    let late = (2.0 * (song.most_swing() - 50.0) / 100.0).clamp(0.0, 0.9);
    late * (240_000.0 / f64::from(song.bpm.max(1)) / 16.0)
}

/// Whether a song's `(swing n)` leans the pitched band (all non-`Pad` players)
/// alongside its live drum machines: true whenever at least one hired live drum
/// machine actually plays non-hushed live hits in the song (`What::Hit`, not
/// merely hired to record a reel) with `swing > 50`, and either the
/// odd-sixteenth lean exceeds 6 ms or a live machine kick coincides with an
/// exact-sixteenth bass strike on an odd sixteenth. Tape-only worlds and
/// tiny-lean fast breaks (<= 6 ms with no odd kick+bass pair, such as
/// neurofunk) stay untouched.
fn band_swings(song: &Song) -> bool {
    if song.most_swing() <= 50.0 {
        return false;
    }
    let machines: BTreeSet<&str> = song
        .players
        .iter()
        .filter(|p| {
            p.tape.is_none() && matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit()
        })
        .map(|p| &*p.name)
        .collect();
    if machines.is_empty() {
        return false;
    }
    let hushed = hushes(&song.music).unwrap_or_default();
    let live_machines: BTreeSet<&str> = song
        .music
        .events
        .iter()
        .filter_map(|e| {
            if matches!(e.what, What::Hit { .. })
                && !hushed.iter().any(|h| h.holds(e.at))
                && let Some(who) = e.part.as_deref()
                && machines.contains(who)
            {
                Some(who)
            } else {
                None
            }
        })
        .collect();
    if live_machines.is_empty() {
        return false;
    }
    if odd_swing_ms(song) > 6.0 {
        return true;
    }
    let basses: BTreeSet<&str> = song
        .players
        .iter()
        .filter(|p| p.chair == Kind::Bass)
        .map(|p| &*p.name)
        .collect();
    if basses.is_empty() {
        return false;
    }
    let mut odd_bass: BTreeSet<i64> = BTreeSet::new();
    let mut odd_kick: BTreeSet<i64> = BTreeSet::new();
    for e in &song.music.events {
        if hushed.iter().any(|h| h.holds(e.at)) {
            continue;
        }
        let Some(who) = e.part.as_deref() else {
            continue;
        };
        match e.what {
            What::Note { .. } if basses.contains(who) => {
                if let Ok(st) = e.at.times(16)
                    && st.den() == 1
                    && st.num().rem_euclid(2) == 1
                {
                    odd_bass.insert(st.num());
                }
            }
            What::Hit {
                drum: Drum::Kick, ..
            } if live_machines.contains(who) => {
                if let Ok(st) = e.at.times(16) {
                    let sf = st.floor();
                    if sf.rem_euclid(2) == 1
                        && st.minus(Q::bars(sf)).is_ok_and(|f| f.to_f64() < 0.5)
                    {
                        odd_kick.insert(sf);
                    }
                }
            }
            _ => {}
        }
    }
    odd_bass.iter().any(|sf| odd_kick.contains(sf))
}

/// Maps `[at, at + len)` monotonically through [`swung`] so notes starting on
/// an odd sixteenth end on the next even place without overlapping the next
/// note, and touching/sliding notes keep their exact meeting point.
fn swung_span(at: Q, len: Q, swing: f64) -> Result<(Q, Q), Refused> {
    let s_at = swung(at, swing)?;
    let s_end = swung(at.plus(len)?, swing)?;
    let s_len = if s_end > s_at {
        s_end.minus(s_at)?
    } else {
        len
    };
    Ok((s_at, s_len))
}

/// Where a machine that swings strikes what is written `at` (bars): the
/// first sixteenth of every two is so much longer than the second (50: none),
/// and what is struck inside one keeps its place in it.
fn swung(at: Q, swing: f64) -> Result<Q, Refused> {
    let late = (2.0 * (swing - 50.0) / 100.0).clamp(0.0, 0.9);
    if late <= 0.0 {
        return Ok(at);
    }
    let sixteenths = at.times(16)?;
    let pair = 2 * sixteenths.floor().div_euclid(2);
    let into = sixteenths.minus(Q::bars(pair))?.to_f64();
    let into = if into < 1.0 {
        into * (1.0 + late)
    } else {
        1.0 + late + (into - 1.0) * (1.0 - late)
    };
    let fine = Q::sixteenths((into * 256.0).round() as i64).over(Q::bars(256))?;
    Q::sixteenths(pair).plus(fine)
}

/// Sixteenths where the whole band strikes together (a slam or stab) or
/// enters after a silence: a real drummer locks exact (within 3 ms) there.
/// `entries` are hard section/post-silence entrances where even `behind(loose)`
/// slop snaps to the grid; `all` adds mid-bar band slams which stay locked
/// around their written (possibly loose) stroke.
#[derive(Default)]
struct SlamLocks {
    /// Section starts, post-gap entries, and post-hush entries.
    entries: BTreeSet<i64>,
    /// `entries` plus heavy/wide band slams.
    all: BTreeSet<i64>,
    /// Exact low-end (`Kind::Bass`) note start times written on the sixteenth
    /// grid (`step.den() == 1`): a live drum machine's step follows the low
    /// end here (never a +1/32 subdivision like a delayed wub).
    bass: BTreeMap<i64, Q>,
    /// Sixteenths where any live drum machine in the song plays a primary kick
    /// (`frac < 0.5`), so every piece struck on that step (same kit or another
    /// machine player such as `hats`/`clap`) moves together with the kick.
    machine_kicks: BTreeSet<i64>,
    /// Whether the pitched band swings on this song ([`band_swings`]), so
    /// swung odd-sixteenth bass targets are already swung and machine steps
    /// lock onto them alongside the band.
    band_swings: bool,
}

/// The sixteenths these strike a drum on.
fn steps_struck<'a>(events: impl Iterator<Item = &'a Event>) -> BTreeSet<i64> {
    events
        .filter(|e| matches!(e.what, What::Hit { .. }))
        .map(|e| (e.at.to_f64() * 16.0).floor() as i64)
        .collect()
}

fn slam_locks(song: &Song, p: &Player, plan: &Plan, own_events: &[Event]) -> SlamLocks {
    let mut entries = BTreeSet::new();
    for s in &plan.sections {
        entries.insert((s.span.from().to_f64() * 16.0).round() as i64);
    }
    // (Where they come in, first or after a bar of nothing.)
    let begun = |steps: &BTreeSet<i64>| -> Vec<i64> {
        let after = steps.iter().zip(steps.iter().skip(1));
        let again = after.filter(|(a, b)| *b - *a >= 16).map(|(_, b)| *b);
        steps.first().copied().into_iter().chain(again).collect()
    };
    let machines: BTreeSet<&str> = song
        .players
        .iter()
        .filter(|q| matches!(q.instrument, Instrument::Kit(_)) && !q.sits_at_a_kit())
        .map(|q| &*q.name)
        .collect();
    let drum_steps = steps_struck(own_events.iter());
    entries.extend(begun(&drum_steps));
    // (Machines are one machine: where one of them comes in all are on the grid.)
    for who in machines.iter().filter(|_| machines.contains(&*p.name)) {
        let theirs = |e: &&Event| e.part.as_deref() == Some(*who);
        entries.extend(begun(&steps_struck(
            song.music.events.iter().filter(theirs),
        )));
    }
    for e in &song.music.events {
        if matches!(e.what, What::Hush)
            && let Ok(end) = e.at.plus(e.len)
        {
            let hush_end = (end.to_f64() * 16.0).floor() as i64;
            if let Some(&next) = drum_steps.iter().find(|&&s| s >= hush_end) {
                entries.insert(next);
            }
        }
    }
    let basses: BTreeSet<&str> = song
        .players
        .iter()
        .filter(|q| q.name != p.name && q.chair == Kind::Bass)
        .map(|q| &*q.name)
        .collect();
    let hushed = hushes(&song.music).unwrap_or_default();
    let swings = band_swings(song);
    let mut bass: BTreeMap<i64, Q> = BTreeMap::new();
    let mut machine_kicks: BTreeSet<i64> = BTreeSet::new();
    let mut all = entries.clone();
    let mut band_at: BTreeMap<i64, (BTreeSet<&str>, bool)> = BTreeMap::new();
    for e in &song.music.events {
        if matches!(
            e.what,
            What::Hit {
                drum: Drum::Kick,
                ..
            }
        ) && let Some(who) = e.part.as_deref()
            && machines.contains(who)
            && !hushed.iter().any(|h| h.holds(e.at))
            && let Ok(step) = e.at.times(16)
        {
            let sf = step.floor();
            if step.minus(Q::bars(sf)).is_ok_and(|f| f.to_f64() < 0.5) {
                machine_kicks.insert(sf);
            }
        }
        if e.part.as_deref() == Some(p.name.as_ref()) {
            continue;
        }
        if let What::Note {
            vel, short, accent, ..
        } = e.what
            && let Some(who) = e.part.as_deref()
        {
            if basses.contains(who)
                && !hushed.iter().any(|h| h.holds(e.at))
                && let Ok(step) = e.at.times(16)
                && step.den() == 1
            {
                let sf = step.num();
                let target = if swings {
                    let swing = song.swing_at(e.at).unwrap_or(song.swing);
                    swung(e.at, swing).unwrap_or(e.at)
                } else {
                    e.at
                };
                bass.entry(sf)
                    .and_modify(|t| *t = (*t).min(target))
                    .or_insert(target);
            }
            let step = (e.at.to_f64() * 16.0).round() as i64;
            let entry = band_at.entry(step).or_default();
            entry.0.insert(who);
            if vel >= 0.85 || short || accent {
                entry.1 = true;
            }
        }
    }
    for (step, (who, heavy)) in band_at {
        if who.len() >= 3 || (who.len() >= 2 && heavy) {
            all.insert(step);
        }
    }
    SlamLocks {
        entries,
        all,
        bass,
        machine_kicks,
        band_swings: swings,
    }
}

fn drum_group(d: Drum) -> u8 {
    match d {
        Drum::Snare | Drum::Ghost => 1,
        Drum::Kick => 2,
        Drum::Hat | Drum::OpenHat => 3,
        Drum::Ride => 4,
        Drum::Crash => 5,
        Drum::China => 6,
        Drum::HighTom => 7,
        Drum::MidTom => 8,
        Drum::FloorTom => 9,
        Drum::Clap => 10,
        Drum::Cowbell => 11,
        Drum::Agogo => 12,
        Drum::Timpani => 13,
    }
}

/// Strokes as they are really played, in bars: by a drummer with two arms
/// and two feet where the kit has skins, by a machine where it has none.
/// When `live` is `Some((end, locks))`, early strokes can land in the
/// sixteenth before (never before bar 0), flams stay whole, and band slams /
/// post-silence entries lock within 2.5 ms. Taped reels (`None`) keep each
/// stroke inside its sixteenth so tape slices never cut an attack.
fn drummed(
    p: &Player,
    kit: KitPreset,
    events: &[Event],
    clock: Clock,
    bar: i64,
    seed: u64,
    live: Option<(Q, &SlamLocks)>,
) -> Result<Drummed, Refused> {
    let mut notes = Vec::new();
    let mut marks = Vec::new();
    if let Some(drummer) = p.drummer(seed) {
        let sixteenth = clock.sixteenth();
        let mut strokes: Vec<(Struck, f32, f64, f64)> = Vec::new();
        for e in events {
            let What::Hit {
                drum, vel, tune, ..
            } = e.what
            else {
                continue;
            };
            let step = e.at.times(16)?;
            let step_floor = step.floor();
            let late = step.minus(Q::bars(step_floor))?.to_f64();
            let coarse = (8.0 * late).round() as i64;
            let residual_s = (late - coarse as f64 / 8.0) * sixteenth;
            strokes.push((
                Struck {
                    step: step_floor,
                    piece: drum,
                    loud: f64::from(vel),
                    late: coarse,
                },
                tune,
                residual_s,
                late,
            ));
        }
        strokes.sort_by_key(|s| (s.0.step, s.0.late));
        let mut first_late: BTreeMap<(i64, u8), i64> = BTreeMap::new();
        for s in &strokes {
            let key = (s.0.step, drum_group(s.0.piece));
            first_late
                .entry(key)
                .and_modify(|l| *l = (*l).min(s.0.late))
                .or_insert(s.0.late);
        }
        let mut written: Vec<Struck> = strokes.iter().map(|s| s.0).collect();
        if let Some(retain) = p.afterimage {
            afterimage(&mut written, retain);
        }
        // (What the drummer adds of their own is between strokes that are
        // written: where nobody asked for drums they sit still.)
        let asked: Vec<i64> = written.iter().map(|s| s.step).collect();
        // Steps immediately after a silent gap (>= 1 bar): never let an early
        // offset or flam bleed back into the silent bars before it.
        let mut after_gap = BTreeSet::new();
        {
            let mut uniq = asked.clone();
            uniq.sort_unstable();
            uniq.dedup();
            for w in uniq.windows(2) {
                if let [a, b] = *w
                    && b - a >= 16
                {
                    after_gap.insert(b);
                }
            }
        }
        // (And who is there for the hats alone has no snare.)
        let snare = |d: Drum| matches!(d, Drum::Snare | Drum::Ghost | Drum::Clap);
        let snares = written.iter().any(|s| snare(s.piece));
        let empty = BTreeSet::new();
        let anchors = live.map_or(&empty, |(_, locks)| &locks.all);
        let perf = drummer.perform_in(&written, clock, bar, anchors);
        let kept: Vec<bool> = perf
            .played
            .iter()
            .map(|h| {
                !(h.from.is_none() && (!goes_on(&asked, h.step) || (snare(h.piece) && !snares)))
            })
            .collect();
        // Identify true flam pairs (a softer grace + louder main on the same
        // step and non-kick group, 10–40 ms apart and written within 2/8 of a
        // sixteenth) so both strokes are placed as one unit at song start or
        // post-gap boundaries without collapsing their spacing.
        let mut group_span: BTreeMap<(i64, u8), (f64, usize, f64, usize)> = BTreeMap::new();
        for (idx, (o, &keep)) in perf.played.iter().zip(&kept).enumerate() {
            if !keep || o.piece == Drum::Kick {
                continue;
            }
            let key = (o.step, drum_group(o.piece));
            group_span
                .entry(key)
                .and_modify(|(lo_t, lo_i, hi_t, hi_i)| {
                    if o.at < *lo_t {
                        (*lo_t, *lo_i) = (o.at, idx);
                    }
                    if o.at > *hi_t {
                        (*hi_t, *hi_i) = (o.at, idx);
                    }
                })
                .or_insert((o.at, idx, o.at, idx));
        }
        let mut flam_pairs: Vec<(usize, usize, f64, i64)> = Vec::new();
        let mut is_flam_grace = vec![false; perf.played.len()];
        for ((step, _), (lo_t, lo_i, hi_t, hi_i)) in group_span {
            let sep = hi_t - lo_t;
            if hi_i == lo_i || !(sep > 0.010 && sep < 0.040) {
                continue;
            }
            let (Some(lo), Some(hi)) = (perf.played.get(lo_i), perf.played.get(hi_i)) else {
                continue;
            };
            let lo_late = lo.from.and_then(|i| strokes.get(i)).map_or(0, |s| s.0.late);
            let hi_late = hi.from.and_then(|i| strokes.get(i)).map_or(0, |s| s.0.late);
            if lo.loud < hi.loud && (lo_late - hi_late).abs() <= 2 {
                if let Some(slot) = is_flam_grace.get_mut(lo_i) {
                    *slot = true;
                }
                flam_pairs.push((lo_i, hi_i, sep, step));
            }
        }
        let live_placed: Option<Vec<f64>> = if let Some((_, locks)) = live {
            let mut at_all = vec![0.0f64; perf.played.len()];
            let mut lock_all = vec![0.0f64; perf.played.len()];
            for ((((h, &keep), &grace), at_slot), lock_slot) in perf
                .played
                .iter()
                .zip(&kept)
                .zip(&is_flam_grace)
                .zip(&mut at_all)
                .zip(&mut lock_all)
            {
                if !keep {
                    continue;
                }
                let residual_s = h.from.and_then(|i| strokes.get(i)).map_or(0.0, |s| s.2);
                let mut at_s = h.at + residual_s;
                let (written_late, written_frac, grid_s) = h
                    .from
                    .and_then(|i| strokes.get(i))
                    .map_or((0, 0.0, clock.at(h.step, 0)), |s| {
                        (s.0.late, s.3, clock.at(s.0.step, s.0.late) + s.2)
                    });
                // At a hard entrance (section start, post-gap, post-hush), the
                // primary stroke of a sixteenth snaps to the true grid
                // `clock.at(h.step, 0)` even when `behind(loose)` nudged it,
                // keeping only the drummer's own human offset; mid-bar band
                // slams lock around their written (possibly loose) stroke so
                // the groove keeps its loose feel.
                let post_gap = after_gap.contains(&h.step);
                let is_entry = post_gap || locks.entries.contains(&h.step);
                let snap_to_grid = is_entry
                    && written_frac < 0.5
                    && first_late
                        .get(&(h.step, drum_group(h.piece)))
                        .is_none_or(|&l| l == written_late);
                let lock_s = if snap_to_grid {
                    clock.at(h.step, 0)
                } else {
                    grid_s
                };
                *lock_slot = lock_s;
                if !grace
                    && (locks.all.contains(&h.step) || post_gap)
                    && matches!(
                        h.piece,
                        Drum::Kick | Drum::Snare | Drum::Crash | Drum::China | Drum::FloorTom
                    )
                {
                    let lo = if post_gap { 0.0 } else { -0.0022 };
                    let delta = if snap_to_grid {
                        h.at - clock.at(h.step, written_late)
                    } else {
                        at_s - lock_s
                    };
                    at_s = lock_s + delta.clamp(lo, 0.0022);
                } else if post_gap && !grace {
                    at_s = at_s.max(lock_s);
                }
                *at_slot = at_s;
            }
            // Place each flam pair as a unit: grace leads main by `sep`, and
            // at song start (0.0) or a post-gap boundary (`lock_s`) the grace
            // owns the boundary while the main shifts forward to keep `sep`.
            for (lo_i, hi_i, sep, step) in flam_pairs {
                let Some(&main_at) = at_all.get(hi_i) else {
                    continue;
                };
                let grace_at = main_at - sep;
                let floor_s = if after_gap.contains(&step) {
                    lock_all.get(hi_i).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                if grace_at < floor_s {
                    if let Some(slot) = at_all.get_mut(lo_i) {
                        *slot = floor_s;
                    }
                    if let Some(slot) = at_all.get_mut(hi_i) {
                        *slot = floor_s + sep;
                    }
                } else if let Some(slot) = at_all.get_mut(lo_i) {
                    *slot = grace_at;
                }
            }
            Some(at_all)
        } else {
            None
        };
        for (idx, (h, &keep)) in perf.played.iter().zip(&kept).enumerate() {
            if !keep {
                continue;
            }
            let own = h.from.and_then(|i| strokes.get(i)).map_or(0.0, |s| s.1);
            let at = if let (Some((end, _)), Some(placed)) = (live, live_placed.as_ref()) {
                let at_s = placed.get(idx).copied().unwrap_or(h.at);
                let max_six = (end.to_f64() * 16.0 - 0.1).max(0.0);
                let pos_six = (at_s / sixteenth).clamp(0.0, max_six);
                let ticks = (pos_six * 256.0).round() as i64;
                Q::sixteenths(ticks).over(Q::bars(256))?
            } else {
                // (Never before its sixteenth: a tape is cut there.)
                let step = h.step.max(0);
                let late = (h.at / sixteenth - step as f64).clamp(0.0, 0.9);
                let fine = Q::sixteenths((late * 256.0).round() as i64).over(Q::bars(256))?;
                Q::sixteenths(step).plus(fine)?
            };
            notes.push(Placed {
                at,
                len: Q::sixteenths(1),
                v: Sounding {
                    hit: Stroke::of(h.piece).tuned(p.skin(h.piece) + own),
                    vel: Vel::new(h.loud.clamp(0.0, 1.0))?,
                    glide: None,
                },
            });
            marks.push((at, mark(h.piece)));
        }
    } else {
        let mut hits: Vec<(Q, Drum, f32, f32, bool)> = events
            .iter()
            .filter_map(|e| match e.what {
                What::Hit {
                    drum, vel, tune, ..
                } => Some((e.at.max(Q::ZERO), drum, vel, tune, false)),
                _ => None,
            })
            .collect();
        hits.sort_by_key(|h| h.0);
        // On a live drum machine, `behind(loose)` (<= 1/48 bar = 1/3 sixteenth)
        // must not smear a kick against a section entrance, band slam, or
        // exact-sixteenth low-end strike (`Kind::Bass`, `step.den() == 1`,
        // never a +1/32 subdivision like a delayed wub); and every machine
        // piece struck on that same step (same kit or separate `hats`/`clap`
        // player) moves together with the kick so kits never tear apart.
        // On odd sixteenths of a swung song (`swing > 50`): when the band
        // swings (`locks.band_swings`), `locks.bass[sf]` is already swung so
        // the whole machine step locks onto it together with bass and melody;
        // when the band does not swing (e.g. tiny-lean fast breaks <= 6 ms),
        // keep the exact prior rule (only a kick on `locks.all` snaps before
        // `swung()`).
        // Note: if a page later introduces an intentional kick-drag primitive
        // distinct from `behind(loose)`, it should carry an explicit event flag
        // so `locks.bass` preserves its written lateness.
        if let Some((_, locks)) = live {
            let mut first_by_drum: BTreeMap<(i64, u8), Q> = BTreeMap::new();
            for &(at, drum, _, _, _) in &hits {
                let step = at.times(16)?;
                let sf = step.floor();
                let frac = step.minus(Q::bars(sf))?.to_f64();
                if frac < 0.5 {
                    first_by_drum
                        .entry((sf, drum as u8))
                        .and_modify(|t| *t = (*t).min(at))
                        .or_insert(at);
                }
            }
            for (at, drum, _, _, on_bass) in &mut hits {
                let step = at.times(16)?;
                let sf = step.floor();
                let frac = step.minus(Q::bars(sf))?.to_f64();
                let swung_odd = clock.swing_on(sf) > 50.0 && sf.rem_euclid(2) == 1;
                if swung_odd && !locks.band_swings {
                    if *drum == Drum::Kick
                        && frac < 0.5
                        && locks.all.contains(&sf)
                        && first_by_drum.get(&(sf, *drum as u8)).copied() == Some(*at)
                    {
                        *at = Q::sixteenths(sf);
                    }
                } else if frac < 0.5
                    && (*drum == Drum::Kick || locks.machine_kicks.contains(&sf))
                    && first_by_drum.get(&(sf, *drum as u8)).copied() == Some(*at)
                {
                    if let Some(&bass_at) = locks.bass.get(&sf) {
                        *at = bass_at;
                        *on_bass = true;
                    } else if locks.all.contains(&sf) {
                        *at = Q::sixteenths(sf);
                    }
                }
            }
            hits.sort_by_key(|h| h.0);
        }
        if let Some(retain) = p.afterimage {
            // (A machine keeps its fine timing: only what is struck, and how
            // hard, is attended to.)
            let mut struck = Vec::new();
            for h in &hits {
                struck.push(Struck {
                    step: h.0.times(16)?.floor(),
                    piece: h.1,
                    loud: f64::from(h.2),
                    late: 0,
                });
            }
            afterimage(&mut struck, retain);
            for (h, s) in hits.iter_mut().zip(&struck) {
                (h.1, h.2) = (s.piece, s.loud as f32);
            }
        }
        for (at, drum, vel, tune, on_bass) in hits {
            let at = match on_bass {
                true => at,
                false => swung(at, clock.swing_on(at.times(16)?.floor()))?,
            };
            notes.push(Placed {
                at,
                len: Q::sixteenths(1),
                v: Sounding {
                    hit: Stroke::of(drum).tuned(p.skin(drum) + tune),
                    vel: Vel::new(f64::from(vel).clamp(0.0, 1.0))?,
                    glide: None,
                },
            });
            marks.push((at, mark(drum)));
        }
    }
    let voice = Voiced {
        recipe: Kit::new(kit).seed(seed as u32 | 1),
        notes,
        pitch: None,
    };
    Ok((voice, marks))
}

/// The take played in its room, onto a cassette.
fn record(
    song: &Song,
    p: &Player,
    take: &Taken,
    (bpm, worn): (u32, f32),
    plan: &Plan,
    at: Q,
) -> Result<Take, Refused> {
    // (A tape keeps the swing it was taken with.)
    let clock = Clock {
        bpm: f64::from(bpm),
        swing: song.swing_at(at)?,
        scenes: &[],
    };
    let seed = seed::mix(song.seed, seed::from_text(&take.hand));
    // (A tape is cut in sixteenths: an opened hat would be chopped off.)
    let closed = Player {
        afterimage: None,
        ..p.clone()
    };
    let mut players: Vec<Box<dyn Voice>> = Vec::new();
    let (mut turned, mut louder) = (Vec::new(), Vec::new());
    let mut marks = Vec::new();
    let own: Vec<Event> = (take.music.events.iter())
        .filter(|e| e.part.is_none() && !matches!(e.what, What::Read(_)))
        .cloned()
        .collect();
    if !own.is_empty() {
        let Instrument::Kit(kit) = p.instrument else {
            return Err(Refused(format!(
                "{}: {} is no kit: say who plays the drums on this reel",
                p.at, p.name
            )));
        };
        let bar = (song.meter.to_f64() * 16.0).round() as i64;
        let (voice, struck) = drummed(&closed, kit, &own, clock, bar, seed, None)?;
        let taken = p.taken(at, take.music.len.0)?;
        let theirs = super::turned::lines(&taken, &own, &[])?;
        turned.extend(theirs.into_iter().map(|t| (players.len(), t)));
        players.push(Box::new(voice));
        marks = struck;
    }
    // (A copy: each tape that was cut, on a deck beside the machine.)
    let reads: Vec<Event> = (take.music.events.iter())
        .filter(|e| matches!(e.what, What::Read(_)))
        .cloned()
        .collect();
    if !reads.is_empty() {
        let struck = tape::strokes(&take.music)?;
        let struck: Vec<(Q, Drum, f32)> = (struck.into_iter())
            .map(|(at, d, v)| {
                Ok((
                    Q::bars((at * 768.0).round() as i64).over(Q::bars(768))?,
                    d,
                    v,
                ))
            })
            .collect::<Result<_, Refused>>()?;
        marks.extend(struck.iter().map(|(at, d, _)| (*at, mark(*d))));
        for (i, (inner, reads)) in reels(&reads).into_iter().enumerate() {
            let speed = inner.reel.or(p.tape).unwrap_or((song.bpm, 0.2));
            let first = record(song, p, &inner, speed, plan, at)?;
            let deck = tape::deck(&first, &reads, Q::BAR)?;
            players.push(Box::new(Dubbed {
                tape: Tape {
                    take: first,
                    grid: Q::sixteenths(1),
                    phrases: deck.phrases,
                },
                bpm: Bpm::whole(bpm)?,
                crush: deck.crush,
                struck: if i == 0 { struck.clone() } else { Vec::new() },
            }));
        }
    }
    // (Whoever is named plays as they do in the song, into the machine, with
    // taped timing so no slice ever starts after the stroke it holds.)
    for q in &song.players {
        let theirs = |e: &&Event| e.part.as_ref() == Some(&q.name);
        let events: Vec<Event> = take.music.events.iter().filter(theirs).cloned().collect();
        if events.is_empty() {
            continue;
        }
        let mut said = Vec::new();
        let mut has_kit_marks = false;
        let taken = q.taken(at, take.music.len.0)?;
        let first = players.len();
        for (_, part, own) in played(song, q, lasting(&q.name), &events, plan, false, &mut said)? {
            if q.turns(&part) {
                let theirs = super::turned::lines(&taken, &events, &own)?;
                turned.extend(theirs.into_iter().map(|t| (players.len(), t)));
            }
            match part {
                Part::Voiced { voice, .. } => {
                    if let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>() {
                        for n in &kv.notes {
                            marks.push((n.at, mark(n.v.hit.drum)));
                        }
                        has_kit_marks = true;
                    }
                    players.push(voice);
                }
                Part::Guitars(g) => players.push(Box::new(Rigged {
                    guitar: g.guitar,
                    takes: g.takes,
                    spread: 1.0,
                    notes: g.notes,
                })),
                Part::Pads(p) => players.push(Box::new(p)),
                Part::Wobble(w) => players.push(Box::new(w)),
                Part::Tape { .. } => {
                    return Err(Refused(format!(
                        "{}: {} cannot be put on tape",
                        q.at, q.name
                    )));
                }
            }
        }
        let raised = node::levels::raised(row_of(q.instrument));
        if raised > 0.0 {
            louder.extend((first..players.len()).map(|k| (k, raised)));
        }
        if !has_kit_marks {
            for e in &events {
                let struck = match &e.what {
                    What::Hit { drum, .. } => mark(*drum),
                    _ => Mark::Tone,
                };
                marks.push((e.at, struck));
            }
        }
    }
    marks.sort_by_key(|m: &(Q, Mark)| m.0);
    let worn = worn.clamp(0.0, 1.0);
    let [room, tail, top, press] = p.mics.unwrap_or([-11.0, 0.7, 12_000.0, 0.45]);
    Ok(Take {
        bpm: Bpm::whole(bpm)?,
        players,
        turned,
        louder,
        chain: Chain {
            room,
            decay: tail,
            size: 0.25 + 0.35 * tail.min(2.0),
            threshold: -12.0 - 16.0 * press,
            ratio: 2.5 + 5.0 * press,
            makeup: 3.0 + 8.0 * press,
            drive: 0.1 + 0.25 * worn,
            wear: worn,
            tone: top - 5_000.0 * worn * (top / 14_000.0),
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

/// Inhibition of return. Read a bar ahead, after all the cuts and loops
/// have been written but before the body chooses which hand to send.
fn afterimage(strokes: &mut [Struck], retain: f64) {
    let mut shadow = [0.0_f64; 16];
    let mut last = 0;
    let bar = |s: &Struck| s.step.div_euclid(16);
    let place = |s: &Struck| s.step.rem_euclid(16) as usize;
    let metal = |s: &Struck| matches!(s.piece, Drum::Hat | Drum::OpenHat);
    for line in strokes.chunk_by_mut(|a, b| bar(a) == bar(b)) {
        let Some(now) = line.first().map(bar) else {
            continue;
        };
        let fade = retain.powf((now - last) as f64);
        last = now;
        for x in &mut shadow {
            *x *= fade;
        }
        let cost = |s: &Struck| shadow.get(place(s)).copied().unwrap_or_default() - 0.32 * s.loud;
        let Some((winner, hit)) = line
            .iter()
            .enumerate()
            .filter(|(_, s)| metal(s))
            .min_by(|(_, a), (_, b)| cost(a).total_cmp(&cost(b)))
        else {
            continue;
        };
        let at = place(hit);
        for (i, x) in shadow.iter_mut().enumerate() {
            let d = i.abs_diff(at);
            *x += 1.0 / (1 + d.min(16 - d)) as f64;
        }
        for (i, s) in line.iter_mut().enumerate().filter(|(_, s)| metal(s)) {
            if i == winner {
                if s.piece == Drum::Hat {
                    s.piece = Drum::OpenHat;
                }
                s.loud = (1.5 * s.loud).min(1.0);
            } else {
                s.loud *= 0.58;
            }
        }
    }
}

#[cfg(test)]
mod attention {
    use super::*;

    fn hat(step: i64) -> Struck {
        Struck {
            step,
            piece: Drum::Hat,
            loud: 0.8,
            late: 0,
        }
    }

    #[test]
    fn the_next_equal_accent_is_as_far_away_as_possible() {
        for start in 0..16 {
            for mask in 1..256 {
                let options = (0..8).filter(|k| mask & (1 << k) != 0).map(|k| k * 2);
                let distance = |k: i64| (8 - (k - start).abs()).abs(); // distance to antipode
                let mut line = vec![hat(start)];
                line.extend(options.clone().map(|k| hat(16 + k)));
                afterimage(&mut line, 0.75);
                let accents: Vec<_> = line.iter().filter(|s| s.piece == Drum::OpenHat).collect();
                assert_eq!(accents.len(), 2);
                assert_eq!(
                    distance(accents[1].step - 16),
                    options.map(distance).min().unwrap()
                );
            }
        }
    }

    #[test]
    fn silence_returns_the_accent_to_the_stronger_stroke() {
        for gap in [1, 16] {
            let strong = hat(16 * gap);
            let weak = Struck {
                loud: 0.55,
                ..hat(strong.step + 8)
            };
            let snare = Struck {
                piece: Drum::Snare,
                ..hat(8)
            };
            let mut line = [hat(0), snare, strong, weak];
            afterimage(&mut line, 0.75);
            assert_eq!(line[1], snare);
            assert_eq!(line[2].piece == Drum::OpenHat, gap == 16);
            assert_eq!(line[3].piece == Drum::OpenHat, gap == 1);
        }
    }

    #[test]
    fn a_level_bar_repeated_fills_the_circle_before_reusing_a_place() {
        let mut line: Vec<_> = (0..128).step_by(2).map(hat).collect();
        afterimage(&mut line, 0.75);
        let mut used = BTreeSet::new();
        for bar in line.as_chunks::<8>().0 {
            let mut accents = bar.iter().filter(|s| s.piece == Drum::OpenHat);
            let hit = accents.next().unwrap();
            assert!(accents.next().is_none());
            assert!(hit.loud > 0.8 && hit.late == 0);
            assert!(used.insert(hit.step % 16), "reused a place in {used:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_singing_string_per_line_and_two_for_the_outside_notes() {
        let play = |tune| {
            let text = format!(
                "(song t (bpm 120) (key d minor) (players (lead lead-guitar))
                (section 2 full (lead (tune {tune}))))"
            );
            let song = crate::vau::song("t", &text, crate::vau::shelf).unwrap();
            score(&song).unwrap().0
        };
        let solo = play("(d4 4) (e4 4)");
        assert_eq!(solo.parts().len(), 1);
        let duet = play("(d4+f4+a4 4) (e4 4)");
        assert_eq!(duet.parts().len(), 2);
        let mut first = Vec::new();
        for (_, part) in duet.parts() {
            let Part::Guitars(g) = part else { panic!() };
            first.push(g.notes[0].v.pitch.get());
            let Out::Strip(s) = &g.out else { panic!() };
            let gain = s.gain.as_ref().unwrap();
            assert!((sample_curve(gain, Q::ZERO, 0.) + 3.01).abs() < 0.01);
            assert_eq!(sample_curve(gain, Q::BAR, 0.), 0.);
        }
        first.sort();
        assert_eq!(first, [62, 69]);
    }

    /// Read the player's requests, not the bends still written on the page.
    #[test]
    fn a_bend_under_one_bow_and_a_grace_on_the_keys() {
        use crate::pattern::tower::cello::PerformedCello;
        let play = |instrument| {
            let text = format!(
                "(song t (bpm 120) (key d minor) (players (lead {instrument}))
                (section 2 full (lead (tune (1 4 hard short (bend -2)) (1 4 (bend 7))))))"
            );
            let song = crate::vau::song("t", &text, crate::vau::shelf).unwrap();
            let (score, _) = score(&song).unwrap();
            assert_eq!(score.parts().len(), 1);
            score.parts()[0].1.clone()
        };
        let Part::Voiced { voice, .. } = play("cello") else {
            panic!()
        };
        let asks = voice.any().downcast_ref::<PerformedCello>().unwrap().asks();
        assert_eq!(asks.len(), 4);
        for (pair, by) in asks.as_chunks::<2>().0.iter().zip([-2.0, 7.0]) {
            assert_eq!(pair[1].pitch, pair[0].pitch + by);
            assert_eq!((pair[0].len, pair[1].len), (1.0, 1.0));
            assert_eq!(pair[1].at, pair[0].at + pair[0].len);
            assert!(pair[1].slur);
            assert_eq!(pair[1].accent, 0.0);
        }
        let Part::Pads(pad) = play("pad") else {
            panic!()
        };
        assert_eq!(pad.notes.len(), 4);
        assert_eq!(pad.notes[1].v.pitch.get(), pad.notes[0].v.pitch.get() - 2);
        for name in ["grand", "pipes", "pipe-pad"] {
            let Part::Voiced { voice, .. } = play(name) else {
                panic!()
            };
            let notes = voice.placed();
            assert_eq!(notes.len(), 3, "{name}");
            assert_eq!(notes[0].1, Q::BAR);
            assert_eq!(notes[2].1, Q::ratio::<1, 32>());
            assert_eq!(notes[2].0.plus(notes[2].1).unwrap(), Q::bars(2));
            assert!(notes[2].2 < notes[1].2);
        }
        let Part::Voiced { voice, .. } = play("tonewheels") else {
            panic!()
        };
        let organ = voice
            .any()
            .downcast_ref::<Voiced<node::Tonewheels>>()
            .unwrap();
        assert_eq!(organ.notes.len(), 2);
        assert_eq!(organ.notes[0].v.glide.unwrap().to(), -2.0);
    }

    /// Chords a hair early ask for no more hands than they have notes; one
    /// held well into the next is held.
    #[test]
    fn a_chord_a_hair_early_lets_the_last_one_go() {
        let note = |at: Q, len: Q| Placed {
            at,
            len,
            v: Note {
                pitch: 60.0,
                vel: Vel::new(0.8).unwrap(),
                intent: Intent::default(),
            },
        };
        let early = Q::bars(1).minus(Q::ratio::<1, 200>()).unwrap();
        let mut notes = vec![
            note(Q::ZERO, Q::BAR),
            note(early, Q::bars(2)),
            note(Q::bars(2), Q::BAR),
        ];
        let_go(&mut notes).unwrap();
        assert_eq!(notes[0].len, early);
        assert_eq!(notes[1].len, Q::bars(2), "held into the third");
        assert_eq!(notes[2].len, Q::BAR);
    }

    /// Where no drums are written none are played, whoever sits at the kit;
    /// where they are, the drummer's own touches are still there.
    #[test]
    fn a_drummer_sits_still_where_nobody_drums() {
        let (mut own, mut songs) = (0, 0);
        for seed in 1..12 {
            let text = format!(
                "(phrase beat (grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(song t (bpm 120) (key d minor) (seed {seed}) (players (drums kit) (lead cello))
  (section 8 full (drums (loop beat)))
  (section 8 still (lead (loop (tune (1 4) (3 4)))))
  (section 8 full (drums (loop beat)) (breath 4)))"
            );
            let song = crate::vau::song("t", &text, crate::vau::shelf).unwrap();
            let p = song.players.iter().find(|p| &*p.name == "drums").unwrap();
            let Instrument::Kit(kit) = p.instrument else {
                panic!("a kit");
            };
            let mut hits = song.music.events.clone();
            hits.retain(|e| e.part.as_ref() == Some(&p.name));
            hush(&mut hits, &hushes(&song.music).unwrap()).unwrap();
            let clock = Clock::straight(120.0);
            let (played, _) = drummed(
                p,
                kit,
                &hits,
                clock,
                16,
                song.seed,
                Some((Q::bars(24), &SlamLocks::default())),
            )
            .unwrap();
            let still = |at: f64| (8.0..16.0).contains(&at) || at >= 23.0;
            assert!(played.notes.iter().all(|n| !still(n.at.to_f64())), "{seed}");
            own += played.notes.len().saturating_sub(hits.len());
            songs += 1;
        }
        assert!(own > songs, "{own} touches in {songs} songs");
    }

    /// A long stop is one for the tape as well: nothing is read in it, and
    /// what was cut is there again after it.
    #[test]
    fn a_long_stop_stops_the_tape() {
        let text = "(phrase amen (reel 160 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\"))))
(song t (bpm 160) (key d minor) (players (drums tight-kit))
  (section 4 full (drums (loop amen)) (breath 4))
  (section 4 full (drums (loop amen))))";
        let song = crate::vau::song("t", text, crate::vau::shelf).unwrap();
        let spans = hushes(&song.music).unwrap();
        assert!(spans.iter().all(|s| !sharp(s, song.bpm)) && !spans.is_empty());
        let mut own = song.music.events.clone();
        own.retain(|e| matches!(e.what, What::Read(_)));
        let whole = own.len();
        stop_tape(&mut own, &spans, song.bpm).unwrap();
        let ends = |e: &Event| e.at.plus(e.len).unwrap();
        for s in &spans {
            assert!(own.iter().all(|e| ends(e) <= s.from() || e.at >= s.to()));
        }
        assert!(own.len() < whole && own.iter().any(|e| e.at >= Q::bars(4)));
    }

    /// A machine that swings plays the second of every two sixteenths late,
    /// never out of order, and on the beat what is on the beat.
    #[test]
    fn a_machine_swings_its_off_beats() {
        let at = |k: i64, swing: f64| swung(Q::sixteenths(k), swing).unwrap().to_f64() * 16.0;
        for k in 0..32 {
            assert!((at(k, 50.0) - k as f64).abs() < 1e-9);
            let late = at(k, 62.0) - k as f64;
            let due = if k % 2 == 1 { 0.24 } else { 0.0 };
            assert!((late - due).abs() < 0.01, "{k}: {late}");
        }
        let finer: Vec<f64> = (0..64)
            .map(|k| swung(Q::sixteenths(k).over(Q::bars(4)).unwrap(), 62.0).unwrap())
            .map(Q::to_f64)
            .collect();
        assert!(finer.windows(2).all(|w| w[0] < w[1]), "{finer:?}");
    }

    /// Every stroke of a bass is as loud as written, a short note all through;
    /// a held one goes down under its stroke and is up again for the next.
    #[test]
    fn a_bass_lets_a_held_note_down_and_no_stroke() {
        let line = |len: i64| -> Vec<Placed<Note>> {
            (0..4)
                .map(|k| Placed {
                    at: Q::sixteenths(k * len),
                    len: Q::sixteenths(len),
                    v: Note {
                        pitch: 30.0,
                        vel: Vel::new(0.8).unwrap(),
                        intent: Intent::default(),
                    },
                })
                .collect()
        };
        // (120 a minute: a sixteenth is an eighth of a second.)
        assert!(let_down(None, &line(1), 120).unwrap().is_none());
        for len in [2, 8, 16] {
            let ride = let_down(None, &line(len), 120).unwrap().unwrap();
            let at = |t: Q| sample_curve(&ride, t, 0.0);
            let all = Q::sixteenths(len);
            for k in 0..4 {
                let from = all.times(k).unwrap();
                assert!(at(from).abs() < 1e-3, "{len}: stroke {k} at {}", at(from));
            }
            let late = at(all.minus(Q::ratio::<1, 128>()).unwrap());
            let due = if len == 2 { -1.0..-0.2 } else { -3.01..-2.99 };
            assert!(due.contains(&late), "{len} sixteenths: {late} dB");
        }
    }

    #[test]
    fn a_wrist_going_on_is_a_tremolo_and_a_chug_is_not() {
        let line = |gap: bool, n: i64| -> Vec<Placed<Note>> {
            (0..n)
                .filter(|k| !gap || k % 4 != 3)
                .map(|k| Placed {
                    at: Q::sixteenths(k),
                    len: Q::sixteenths(1),
                    v: Note {
                        pitch: 60.0,
                        vel: Vel::new(0.8).unwrap(),
                        intent: Intent {
                            short: true,
                            ..Intent::default()
                        },
                    },
                })
                .collect()
        };
        let of = |mut notes: Vec<Placed<Note>>, guitar: &str, bpm: u32| {
            tremolos(&mut notes, guitar, bpm).unwrap();
            let open = notes
                .iter()
                .filter(|n| n.v.intent.tremolo && !n.v.intent.short);
            (open.count(), notes.len())
        };
        assert_eq!(of(line(false, 16), "scooped", 160), (16, 16));
        // With gaps, for a moment, slowly, or on a guitar made for chugs.
        assert_eq!(of(line(true, 32), "scooped", 160), (0, 24));
        assert_eq!(of(line(false, 7), "scooped", 160), (0, 7));
        assert_eq!(of(line(false, 16), "scooped", 70), (0, 16));
        assert_eq!(of(line(false, 16), "thall", 160), (0, 16));
    }

    #[test]
    fn a_soft_tremolo_is_softer_and_nothing_else_is() {
        let line = |vel: f64, tremolo: bool| -> Vec<Placed<Note>> {
            (0..16)
                .map(|k| Placed {
                    at: Q::sixteenths(k),
                    len: Q::sixteenths(1),
                    v: Note {
                        pitch: 60.0,
                        vel: Vel::new(vel).unwrap(),
                        intent: Intent {
                            tremolo,
                            ..Intent::default()
                        },
                    },
                })
                .collect()
        };
        let mut two = Curve::new();
        two.to(Q::ZERO, 2.0).unwrap();
        let of = |vel: f64, tremolo: bool| {
            let gain = eased(Some(Box::new(two.clone())), &line(vel, tremolo)).unwrap();
            sample_curve(&gain.unwrap(), Q::ratio::<1, 2>(), 0.0)
        };
        assert_eq!(of(0.9, true), 2.0);
        assert_eq!(of(0.3, false), 2.0);
        assert!((of(0.375, true) + 2.8).abs() < 0.1, "{}", of(0.375, true));
    }

    /// Across live-kit styles (including odd metres 7/8 and 3/4 and the
    /// breaker's regression seeds):
    /// 1. Every written kick on the one (`step % bar == 0`, on the sixteenth)
    ///    is kept (neighbours are dropped instead).
    /// 2. Every full-scene entrance kick locks within ±3 ms of the band
    ///    regardless of loudness; early up to 3 ms remains allowed.
    /// 3. Planted faults for both failure modes are caught, and drum machines
    ///    (`tr808`, `tr909`) remain untouched.
    #[test]
    fn live_kit_kicks_on_one_and_entrance_locks_hold_across_styles() {
        let check = |song: &Song,
                     sc: &Score,
                     kick_times: &[f64],
                     guitar_times: &[f64],
                     check_entrances: bool|
         -> (Vec<String>, usize) {
            let mut faults = Vec::new();
            let mut early_ok = 0usize;
            let bar = (song.meter.to_f64() * 16.0).round() as i64;
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let mut written_ones: BTreeMap<i64, f64> = BTreeMap::new();
            let mut written_at: BTreeSet<i64> = BTreeSet::new();
            for p in song.players.iter().filter(|p| p.sits_at_a_kit()) {
                let mut own: Vec<Event> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_ref() == Some(&p.name)
                            && matches!(
                                e.what,
                                What::Hit {
                                    drum: Drum::Kick,
                                    ..
                                }
                            )
                    })
                    .cloned()
                    .collect();
                hush(&mut own, &hushed).unwrap();
                for e in &own {
                    let step = e.at.times(16).unwrap();
                    let sf = step.floor();
                    let frac = step.minus(Q::bars(sf)).unwrap().to_f64();
                    if frac < 0.5 {
                        written_at.insert(sf);
                        if sf.rem_euclid(bar) == 0 {
                            let due = e.at.to_f64();
                            written_ones
                                .entry(sf)
                                .and_modify(|t| *t = t.min(due))
                                .or_insert(due);
                        }
                    }
                }
            }
            for (&step, &due) in &written_ones {
                let grid = step as f64 / 16.0;
                let dist = |t: f64| (t - due).abs().min((t - grid).abs());
                let near = kick_times
                    .iter()
                    .copied()
                    .min_by(|a, b| dist(*a).total_cmp(&dist(*b)));
                let ok = near.is_some_and(|t| dist(t) * ms_per_bar <= 40.0);
                if !ok {
                    faults.push(format!("dropped kick on one at step {step}"));
                }
            }
            if check_entrances {
                for sec in &sc.chart.sections {
                    if !sec.name.starts_with("full") {
                        continue;
                    }
                    let a = sec.span.from().to_f64();
                    let step = (a * 16.0).round() as i64;
                    if !written_at.contains(&step) {
                        continue;
                    }
                    let Some(g) = guitar_times
                        .iter()
                        .copied()
                        .min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs()))
                    else {
                        continue;
                    };
                    if (g - a).abs() * ms_per_bar > 40.0 {
                        continue;
                    }
                    let near = kick_times
                        .iter()
                        .copied()
                        .min_by(|x, y| (x - g).abs().total_cmp(&(y - g).abs()));
                    match near {
                        Some(t) if (t - g).abs() * ms_per_bar <= 40.0 => {
                            let delta_ms = (t - g) * ms_per_bar;
                            let grid_ms = (t - a) * ms_per_bar;
                            if delta_ms.abs() > 3.0 || grid_ms.abs() > 3.0 {
                                faults.push(format!(
                                    "entrance at step {step} off by {delta_ms:+.2} ms (grid {grid_ms:+.2} ms)"
                                ));
                            } else if t < a {
                                early_ok += 1;
                            }
                        }
                        _ => faults.push(format!("dropped full entrance kick at step {step}")),
                    }
                }
            }
            (faults, early_ok)
        };

        let extract = |song: &Song, sc: &Score| -> (Vec<f64>, Vec<f64>) {
            let live_names: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.sits_at_a_kit())
                .map(|p| p.name.as_ref())
                .collect();
            let mut kicks = Vec::new();
            let mut guitars = Vec::new();
            for (name, part) in sc.parts() {
                match part {
                    Part::Voiced { voice, .. } if live_names.contains(name) => {
                        if let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>() {
                            for n in &kv.notes {
                                if n.v.hit.drum == Drum::Kick {
                                    kicks.push(n.at.to_f64());
                                }
                            }
                        }
                    }
                    Part::Guitars(g) if *name == "guitars" => {
                        for n in &g.notes {
                            guitars.push(n.at.to_f64());
                        }
                    }
                    _ => {}
                }
            }
            (kicks, guitars)
        };

        let cases: &[(&str, &str, &[u64], bool)] = &[
            (
                "thall",
                "melodeath",
                &[93041, 93042, 93045, 93051, 93067, 93076],
                true,
            ),
            (
                "thall",
                "deathcore",
                &[93040, 93042, 93044, 93046, 93048, 93050, 93051, 93068],
                true,
            ),
            (
                "thall",
                "void",
                &[93042, 93044, 93045, 93051, 93053, 93073],
                true,
            ),
            ("thall", "doom", &[93042, 93051, 93058, 93061, 93065], true),
            ("black metal", "raw", &[93041, 93042, 93043], false),
            ("black metal", "atmospheric", &[93041, 93042], false),
        ];
        let mut total_early = 0usize;
        let mut planted_sample = None;
        for &(genre, style, seeds, check_entrances) in cases {
            for &seed in seeds {
                let page = crate::vau::page_as(genre, style, seed).unwrap();
                let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
                let (sc, _) = score(&song).unwrap();
                let (kicks, guitars) = extract(&song, &sc);
                let (faults, early) = check(&song, &sc, &kicks, &guitars, check_entrances);
                assert!(faults.is_empty(), "{genre}/{style} seed {seed}: {faults:?}");
                total_early += early;
                if style == "deathcore" && seed == 93046 {
                    planted_sample = Some((song, sc, kicks, guitars));
                }
            }
        }
        assert!(
            total_early > 0,
            "expected early entrances within 3 ms to stay allowed"
        );

        // Planted faults: dropping a bar-one kick and shifting a full entrance
        // outside ±3 ms must both be caught by the law.
        let (song, sc, kicks, guitars) = planted_sample.expect("deathcore 93046");
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let first_full = sc
            .chart
            .sections
            .iter()
            .find(|s| s.name.starts_with("full"))
            .unwrap()
            .span
            .from()
            .to_f64();
        let dropped_one: Vec<f64> = kicks
            .iter()
            .copied()
            .filter(|t| (t - first_full).abs() * ms_per_bar > 40.0)
            .collect();
        let (drop_faults, _) = check(&song, &sc, &dropped_one, &guitars, true);
        assert!(
            drop_faults.iter().any(|f| f.contains("dropped")),
            "planted bar-one drop was missed: {drop_faults:?}"
        );
        for shift_ms in [4.5f64, -4.5] {
            let shifted: Vec<f64> = kicks
                .iter()
                .copied()
                .map(|t| {
                    if (t - first_full).abs() * ms_per_bar <= 10.0 {
                        first_full + shift_ms / ms_per_bar
                    } else {
                        t
                    }
                })
                .collect();
            let (time_faults, _) = check(&song, &sc, &shifted, &guitars, true);
            assert!(
                time_faults.iter().any(|f| f.contains("entrance")),
                "planted {shift_ms:+.1} ms entrance shift was missed: {time_faults:?}"
            );
        }

        // Machines remain untouched: quiet kicks and fast doubles across bar one
        // keep exact written timing and zero drops.
        for mach in ["tr808", "tr909"] {
            let text = format!(
                "(phrase p (grid (kick \"xX-------------X\")))
(song m (bpm 170) (key d minor) (seed 7)
  (players (drums {mach}) (lead cello))
  (section 4 full (drums (loop p)) (lead (loop (tune (1 4))))))"
            );
            let song = crate::vau::song("m", &text, crate::vau::shelf).unwrap();
            let (sc, _) = score(&song).unwrap();
            let (_, Part::Voiced { voice, .. }) =
                sc.parts().iter().find(|(n, _)| *n == "drums").unwrap()
            else {
                panic!("machine voice");
            };
            let kv = voice.any().downcast_ref::<Voiced<Kit>>().unwrap();
            let played: Vec<Q> = kv
                .notes
                .iter()
                .filter(|n| n.v.hit.drum == Drum::Kick)
                .map(|n| n.at)
                .collect();
            let expected: Vec<Q> = (0..4)
                .flat_map(|b| [0, 1, 15].map(move |k| Q::sixteenths(16 * b + k)))
                .collect();
            assert_eq!(played, expected, "{mach} machine kicks moved or dropped");
        }
    }

    /// No taped slice may start later than the stroke it holds (preventing cut
    /// attacks when `Material::grid` anchors each sixteenth at its first mark).
    /// Verified across 40 songs of every taped world on this tree, plus a
    /// planted-fault check.
    #[test]
    fn taped_takes_never_cut_a_stroke_attack() {
        fn check_take(take: &Take, label: &str, faults: &mut Vec<String>) {
            let mut marks: Vec<Q> = take.marks.iter().map(|m| m.0).collect();
            marks.sort();
            let slice_start = |k: i64| -> Q {
                let f = Q::sixteenths(k);
                let half = Q::sixteenths(2 * k + 1).over(Q::bars(2)).unwrap();
                marks
                    .iter()
                    .copied()
                    .find(|&t| t >= f && t < half)
                    .unwrap_or(f)
            };
            for voice in &take.players {
                if let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>() {
                    for n in &kv.notes {
                        let step = n.at.times(16).unwrap().floor();
                        let start = slice_start(step);
                        if n.at < start {
                            let early_bars = start.to_f64() - n.at.to_f64();
                            let early_ms = early_bars * 240_000.0 / take.bpm.get();
                            faults.push(format!(
                                "{label}: {:?} at step {step} lands {early_ms:.2} ms before slice start",
                                n.v.hit.drum
                            ));
                        }
                    }
                } else if let Some(dub) = voice.any().downcast_ref::<Dubbed>() {
                    check_take(&dub.tape.take, label, faults);
                }
            }
        }

        let worlds = [
            "neurofunk",
            "mashcore",
            "metal",
            "lolicore",
            "melodic",
            "raggacore",
            "gaze",
            "dark",
            "war",
            "witch",
        ];
        let mut takes_checked = 0usize;
        let mut planted_sample: Option<Take> = None;
        for world in worlds {
            for seed in 93040..93080u64 {
                let page = crate::vau::page_as("breakcore", world, seed).unwrap();
                let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
                let (sc, _) = score(&song).unwrap();
                let mut faults = Vec::new();
                for (name, part) in sc.parts() {
                    if let Part::Tape { tape, .. } = part {
                        takes_checked += 1;
                        check_take(&tape.take, &format!("{world}/{seed}/{name}"), &mut faults);
                        if planted_sample.is_none() && !tape.take.marks.is_empty() {
                            planted_sample = Some(tape.take.clone());
                        }
                    }
                }
                assert!(faults.is_empty(), "{world} seed {seed}: {faults:?}");
            }
        }
        assert!(
            takes_checked >= 400,
            "expected >= 400 takes, got {takes_checked}"
        );

        // Planted fault: pushing the first mark +15 ms past its stroke (as when
        // a live lock snapped the kick to 0 while the mark stayed at written e.at)
        // must be caught by the law.
        let mut broken = planted_sample.expect("neurofunk 93044 take");
        let shift = Q::bars(1).over(Q::bars(128)).unwrap(); // ~11 ms at 170 BPM
        for m in &mut broken.marks {
            if m.0.times(16).unwrap().floor() == 0 {
                m.0 = m.0.plus(shift).unwrap();
            }
        }
        let mut planted_faults = Vec::new();
        check_take(&broken, "planted", &mut planted_faults);
        assert!(
            !planted_faults.is_empty(),
            "planted cut-attack fault was missed"
        );
    }

    /// On live drum machines under `loose`, kicks at full-scene drops or band
    /// slams lock to the grid with sub/wub/chords, while non-kick pieces
    /// (hats/snares) keep their looseness.
    #[test]
    fn machine_kicks_lock_to_band_at_drops_while_other_pieces_stay_loose() {
        let check = |song: &Song, sc: &Score, kick_times: &[f64]| -> Vec<String> {
            let mut faults = Vec::new();
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let mut written_kicks: BTreeSet<i64> = BTreeSet::new();
            for p in song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
            {
                let mut own: Vec<Event> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_ref() == Some(&p.name)
                            && matches!(
                                e.what,
                                What::Hit {
                                    drum: Drum::Kick,
                                    ..
                                }
                            )
                    })
                    .cloned()
                    .collect();
                hush(&mut own, &hushed).unwrap();
                for e in &own {
                    let step = e.at.times(16).unwrap();
                    let sf = step.floor();
                    if step.minus(Q::bars(sf)).unwrap().to_f64() < 0.5 {
                        written_kicks.insert(sf);
                    }
                }
            }
            for sec in &sc.chart.sections {
                if !sec.name.starts_with("full") {
                    continue;
                }
                let a = sec.span.from().to_f64();
                let step = (a * 16.0).round() as i64;
                if !written_kicks.contains(&step) {
                    continue;
                }
                let near = kick_times
                    .iter()
                    .copied()
                    .min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs()));
                match near {
                    Some(t) if (t - a).abs() * ms_per_bar <= 0.5 => {}
                    Some(t) => faults.push(format!(
                        "machine drop kick at step {step} off by {:+.2} ms",
                        (t - a) * ms_per_bar
                    )),
                    None => faults.push(format!("missing machine drop kick at step {step}")),
                }
            }
            faults
        };

        let mut machine_songs = 0usize;
        let mut loose_other = 0usize;
        for (genre, style, seeds) in [
            ("dubstep", "brostep", 93040..93055u64),
            ("dubstep", "riddim", 93040..93050u64),
            ("trap", "atlanta", 93040..93050u64),
        ] {
            for seed in seeds {
                let page = crate::vau::page_as(genre, style, seed).unwrap();
                let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
                let has_machine = song
                    .players
                    .iter()
                    .any(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit());
                if !has_machine {
                    continue;
                }
                let (sc, _) = score(&song).unwrap();
                let ms_per_bar = 240_000.0 / f64::from(song.bpm);
                let mut kicks = Vec::new();
                for (name, part) in sc.parts() {
                    let is_mach = song.players.iter().any(|p| {
                        &*p.name == *name
                            && matches!(p.instrument, Instrument::Kit(_))
                            && !p.sits_at_a_kit()
                    });
                    if is_mach
                        && let Part::Voiced { voice, .. } = part
                        && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                    {
                        for n in &kv.notes {
                            if n.v.hit.drum == Drum::Kick {
                                kicks.push(n.at.to_f64());
                            } else {
                                let at = n.at.to_f64();
                                let grid = (at * 16.0).round() / 16.0;
                                if (at - grid).abs() * ms_per_bar > 1.0 {
                                    loose_other += 1;
                                }
                            }
                        }
                    }
                }
                let faults = check(&song, &sc, &kicks);
                assert!(faults.is_empty(), "{genre}/{style} seed {seed}: {faults:?}");
                machine_songs += 1;
            }
        }
        assert!(
            machine_songs >= 10,
            "expected >= 10 machine songs, got {machine_songs}"
        );
        assert!(
            loose_other > 0,
            "expected non-kick machine pieces under loose to keep their looseness"
        );

        // Planted fault on a fixed hand-written page (immune to dice changes):
        // shifting drop kicks +14.65 ms must fail.
        let plant_page = r#"(use "forms")
(song t (bpm 140) (key d minor) (swing 50) (seed 1) (world (loose 0.4))
  (players (drums tr909) (bass 808-zay) (lead dark-bell))
  (section 2 full
    (drums (loop (grid (kick "X---X---X---X---") (snare "----X-------X---"))))
    (bass (loop (tune (1 1) (1 1) (1 1) (1 1))))
    (lead (loop (tune (1 1) (2 1) (3 1) (1 1))))))"#;
        let song = crate::vau::song("page", plant_page, crate::vau::shelf).unwrap();
        let (sc, _) = score(&song).unwrap();
        let mut kicks = Vec::new();
        for (name, part) in sc.parts() {
            if *name == "drums"
                && let Part::Voiced { voice, .. } = part
                && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
            {
                for n in &kv.notes {
                    if n.v.hit.drum == Drum::Kick {
                        kicks.push(n.at.to_f64());
                    }
                }
            }
        }
        assert!(check(&song, &sc, &kicks).is_empty(), "plant page failed");
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let shifted: Vec<f64> = kicks.iter().map(|t| t + 14.65 / ms_per_bar).collect();
        let pf = check(&song, &sc, &shifted);
        assert!(
            !pf.is_empty(),
            "planted +14.65 ms machine drop kick shift was missed"
        );
    }

    /// A live drum machine's kick follows every solo low-end (`Kind::Bass`)
    /// strike (kick + 808/sub as one blow across trap & witch house), while
    /// never moving the low end and keeping phonk's swing intact.
    #[test]
    fn machine_kicks_stand_with_solo_low_end_and_keep_phonk_swing() {
        let check_bass = |song: &Song, kick_times: &[f64]| -> (usize, Vec<String>) {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap_or_default();
            let swings = band_swings(song);
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();
            let mut bass_at: BTreeMap<i64, f64> = BTreeMap::new();
            for e in &song.music.events {
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !hushed.iter().any(|h| h.holds(e.at))
                    && let Ok(st) = e.at.times(16)
                    && st.den() == 1
                {
                    let sf = st.num();
                    let t = if swings {
                        swung(e.at, song.swing).unwrap().to_f64()
                    } else {
                        e.at.to_f64()
                    };
                    bass_at.entry(sf).and_modify(|x| *x = x.min(t)).or_insert(t);
                }
            }
            let mach_names: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
                .map(|p| &*p.name)
                .collect();
            let mut written_kicks: BTreeSet<i64> = BTreeSet::new();
            for e in &song.music.events {
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && mach_names.contains(who)
                    && !hushed.iter().any(|h| h.holds(e.at))
                {
                    let sf = (e.at.to_f64() * 16.0).floor() as i64;
                    let frac = e.at.to_f64() * 16.0 - sf as f64;
                    if frac < 0.5 {
                        written_kicks.insert(sf);
                    }
                }
            }
            let mut pairs = 0usize;
            let mut faults = Vec::new();
            for (sf, b_t) in bass_at {
                if !written_kicks.contains(&sf) {
                    continue;
                }
                if !swings && song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                    continue;
                }
                pairs += 1;
                let near = kick_times
                    .iter()
                    .copied()
                    .min_by(|x, y| (x - b_t).abs().total_cmp(&(y - b_t).abs()));
                match near {
                    Some(k_t) if (k_t - b_t).abs() * ms_per_bar <= 0.5 => {}
                    Some(k_t) => faults.push(format!(
                        "step {sf}: kick vs bass off by {:+.2} ms",
                        (k_t - b_t) * ms_per_bar
                    )),
                    None => faults.push(format!("step {sf}: missing kick at bass strike")),
                }
            }
            (pairs, faults)
        };

        let mut total_pairs = 0usize;
        let mut phonk_swung_hits = 0usize;
        for (genre, style, seeds) in [
            ("trap", "atlanta", 93040..93048u64),
            ("trap", "ukdrill", 93040..93048u64),
            ("trap", "pluggnb", 93040..93048u64),
            ("trap", "phonk", 93040..93048u64),
            ("trap", "rage", 93040..93048u64),
            ("witch house", "chapel", 93040..93048u64),
            ("witch house", "drag", 93040..93048u64),
            ("witch house", "hex", 93040..93048u64),
            ("witch house", "static", 93040..93048u64),
        ] {
            for seed in seeds {
                let Ok(page) = crate::vau::page_as(genre, style, seed) else {
                    if genre == "trap" {
                        panic!("missing trap style {style}");
                    }
                    break;
                };
                let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
                let (sc, _) = score(&song).unwrap();
                let ms_per_bar = 240_000.0 / f64::from(song.bpm);
                let mut kicks = Vec::new();
                for (name, part) in sc.parts() {
                    let is_mach = song.players.iter().any(|p| {
                        &*p.name == *name
                            && matches!(p.instrument, Instrument::Kit(_))
                            && !p.sits_at_a_kit()
                    });
                    if is_mach
                        && let Part::Voiced { voice, .. } = part
                        && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                    {
                        for n in &kv.notes {
                            if n.v.hit.drum == Drum::Kick {
                                kicks.push(n.at.to_f64());
                            } else if style == "phonk" {
                                let pos = n.at.to_f64() * 16.0;
                                let sf = pos.floor() as i64;
                                if sf.rem_euclid(2) == 1
                                    && (pos - sf as f64) * (ms_per_bar / 16.0) > 10.0
                                {
                                    phonk_swung_hits += 1;
                                }
                            }
                        }
                    }
                }
                let (pairs, faults) = check_bass(&song, &kicks);
                assert!(faults.is_empty(), "{genre}/{style} seed {seed}: {faults:?}");
                total_pairs += pairs;
            }
        }
        assert!(
            total_pairs >= 500,
            "expected >= 500 kick+808 pairs, got {total_pairs}"
        );
        assert!(
            phonk_swung_hits > 0,
            "phonk must retain swung odd-sixteenth machine hits"
        );

        // Planted fault on a fixed hand-written page: +8 ms lag on kicks trips
        // the solo-bass law.
        let plant_page = r#"(use "forms")
(song t (bpm 130) (key d minor) (swing 50) (seed 1) (world (loose 0.4))
  (players (kick tr808) (low808 808-zay))
  (section 2 full
    (kick (loop (grid (kick "X-----X---X-----"))))
    (low808 (loop (tune (1 3/2) (1 1) (1 3/2))))))"#;
        let song = crate::vau::song("page", plant_page, crate::vau::shelf).unwrap();
        let (sc, _) = score(&song).unwrap();
        let mut kicks = Vec::new();
        for (name, part) in sc.parts() {
            if *name == "kick"
                && let Part::Voiced { voice, .. } = part
                && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
            {
                for n in &kv.notes {
                    if n.v.hit.drum == Drum::Kick {
                        kicks.push(n.at.to_f64());
                    }
                }
            }
        }
        let (p_pairs, p_ok) = check_bass(&song, &kicks);
        assert!(
            p_pairs > 0 && p_ok.is_empty(),
            "plant page failed: {p_ok:?}"
        );
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let lagged: Vec<f64> = kicks.iter().map(|t| t + 8.0 / ms_per_bar).collect();
        let (_, pf) = check_bass(&song, &lagged);
        assert!(!pf.is_empty(), "planted +8 ms kick lag was missed");
    }

    /// A delayed low-end subdivision inside the same sixteenth (e.g. a wub at
    /// +1/32 bar, as in `dubstep/riddim` 93059 at 58.15625) must never pull an
    /// on-grid machine kick at 58.125 late onto it. Includes a planted fault.
    #[test]
    fn machine_kick_never_pulls_late_onto_subdivision_bass() {
        let check_no_pull = |song: &Song, kick_times: &[f64]| -> Vec<String> {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let mach_names: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
                .map(|p| &*p.name)
                .collect();
            let mut faults = Vec::new();
            for e in &song.music.events {
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && mach_names.contains(who)
                    && !hushed.iter().any(|h| h.holds(e.at))
                {
                    let w = e.at.to_f64();
                    let sf = (w * 16.0).floor() as i64;
                    if (w * 16.0 - sf as f64) >= 0.5 {
                        continue;
                    }
                    let near = kick_times
                        .iter()
                        .copied()
                        .min_by(|x, y| (x - w).abs().total_cmp(&(y - w).abs()));
                    if let Some(p) = near
                        && (p - w) * ms_per_bar > 5.0
                    {
                        faults.push(format!(
                            "kick written at {w:.5} pulled {:+.2} ms late to {p:.5}",
                            (p - w) * ms_per_bar
                        ));
                    }
                }
            }
            faults
        };

        for seed in [93053u64, 93059, 93062, 93065, 93074] {
            let page = crate::vau::page_as("dubstep", "riddim", seed).unwrap();
            let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
            let (sc, _) = score(&song).unwrap();
            let mut kicks = Vec::new();
            for (name, part) in sc.parts() {
                let is_mach = song.players.iter().any(|p| {
                    &*p.name == *name
                        && p.tape.is_none()
                        && matches!(p.instrument, Instrument::Kit(_))
                        && !p.sits_at_a_kit()
                });
                if is_mach
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        if n.v.hit.drum == Drum::Kick {
                            kicks.push(n.at.to_f64());
                        }
                    }
                }
            }
            let faults = check_no_pull(&song, &kicks);
            assert!(faults.is_empty(), "riddim {seed}: {faults:?}");
        }

        // Planted fault on a fixed hand-written page (immune to dice changes):
        // kick on step 0 (0.0) with a delayed +1/32 bass note (1/8 beat = 0.03125)
        // in the same sixteenth must stay at 0.0; pulling it to 0.03125 must fail.
        let plant_page = r#"(use "forms")
(song t (bpm 140) (key d minor) (swing 50) (seed 1)
  (players (drums tr909) (bass 808-zay))
  (section 2 full
    (drums (loop (grid (kick "X---X---X---X---"))))
    (bass (loop (tune (- 1/8) (1 3/8) (- 1/2) (1 1) (- 2))))))"#;
        let song = crate::vau::song("page", plant_page, crate::vau::shelf).unwrap();
        let (sc, _) = score(&song).unwrap();
        let mut kicks = Vec::new();
        for (name, part) in sc.parts() {
            if *name == "drums"
                && let Part::Voiced { voice, .. } = part
                && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
            {
                for n in &kv.notes {
                    if n.v.hit.drum == Drum::Kick {
                        kicks.push(n.at.to_f64());
                    }
                }
            }
        }
        assert!(
            check_no_pull(&song, &kicks).is_empty(),
            "hand-written +1/32 bass page pulled the on-grid kick late"
        );
        let pulled = kicks.iter_mut().find(|t| (**t - 0.0).abs() < 0.005);
        assert!(pulled.is_some(), "expected kick at bar 0.0 on plant page");
        if let Some(t) = pulled {
            *t = 0.03125;
        }
        let pf = check_no_pull(&song, &kicks);
        assert!(
            !pf.is_empty(),
            "planted +1/32 pull of on-grid kick was missed"
        );
    }

    /// Locking a machine kick moves every machine drum struck on that step
    /// together (same kit or separate `hats`/`clap` players) so kick+snare and
    /// kick+hat never tear apart, while odd sixteenths of swung songs keep one
    /// uniform hat lean whether an 808 strikes there or not. Includes plants.
    #[test]
    fn machine_step_locks_kick_with_snare_hat_and_uniform_swung_hats() {
        let check_together = |song: &Song, played: &[(Drum, f64)]| -> (usize, Vec<String>) {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let machs: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| {
                    p.tape.is_none()
                        && matches!(p.instrument, Instrument::Kit(_))
                        && !p.sits_at_a_kit()
                })
                .map(|p| &*p.name)
                .collect();
            let mut w_kicks: BTreeMap<i64, f64> = BTreeMap::new();
            let mut w_others: Vec<(i64, Drum, f64)> = Vec::new();
            for e in &song.music.events {
                if let What::Hit { drum, .. } = e.what
                    && let Some(who) = e.part.as_deref()
                    && machs.contains(who)
                    && !hushed.iter().any(|h| h.holds(e.at))
                {
                    let w = e.at.to_f64();
                    let sf = (w * 16.0).floor() as i64;
                    if (w * 16.0 - sf as f64) >= 0.5 {
                        continue;
                    }
                    if drum == Drum::Kick {
                        w_kicks.entry(sf).and_modify(|x| *x = x.min(w)).or_insert(w);
                    } else {
                        w_others.push((sf, drum, w));
                    }
                }
            }
            let swings = band_swings(song);
            let mut checked = 0usize;
            let mut faults = Vec::new();
            for (sf, drum, w_o) in w_others {
                if !swings && song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                    continue;
                }
                let Some(&w_k) = w_kicks.get(&sf) else {
                    continue;
                };
                if (w_o - w_k).abs() * ms_per_bar > 3.0 {
                    continue;
                }
                let expected = swung(Q::sixteenths(sf), song.swing).unwrap().to_f64();
                let pk = played
                    .iter()
                    .filter(|(d, _)| *d == Drum::Kick)
                    .map(|(_, t)| *t)
                    .min_by(|a, b| (a - expected).abs().total_cmp(&(b - expected).abs()));
                let po = played
                    .iter()
                    .filter(|(d, _)| {
                        *d == drum
                            || (matches!(drum, Drum::Hat | Drum::OpenHat)
                                && matches!(*d, Drum::Hat | Drum::OpenHat))
                    })
                    .map(|(_, t)| *t)
                    .min_by(|a, b| (a - expected).abs().total_cmp(&(b - expected).abs()));
                if let (Some(k), Some(o)) = (pk, po)
                    && (k - expected).abs() * ms_per_bar < 40.0
                    && (o - expected).abs() * ms_per_bar < 40.0
                {
                    checked += 1;
                    let sep = (o - k).abs() * ms_per_bar;
                    if sep > 3.0 {
                        faults.push(format!(
                            "step {sf} kick+{drum:?} tore apart to {sep:.2} ms (was {:.2} ms)",
                            (w_o - w_k).abs() * ms_per_bar
                        ));
                    }
                }
            }
            (checked, faults)
        };

        let collect_played = |song: &Song, sc: &Score| -> Vec<(Drum, f64)> {
            let mut out = Vec::new();
            for (name, part) in sc.parts() {
                let is_mach = song.players.iter().any(|p| {
                    &*p.name == *name
                        && p.tape.is_none()
                        && matches!(p.instrument, Instrument::Kit(_))
                        && !p.sits_at_a_kit()
                });
                if is_mach
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        out.push((n.v.hit.drum, n.at.to_f64()));
                    }
                }
            }
            out
        };

        let mut total_checked = 0usize;
        for (genre, style, seed) in [
            ("dubstep", "colorbass", 93053u64),
            ("dubstep", "riddim", 93059),
            ("dubstep", "brostep", 93043),
            ("breakcore", "neurofunk", 93042),
            ("trap", "atlanta", 93048),
            ("trap", "atlanta", 93077),
            ("trap", "phonk", 93052),
            ("trap", "phonk", 93063),
            ("living", "", 93063),
            ("living", "", 93078),
        ] {
            let page = if style.is_empty() {
                crate::vau::piece(genre, seed).unwrap().page
            } else {
                crate::vau::page_as(genre, style, seed).unwrap()
            };
            let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
            let (sc, _) = score(&song).unwrap();
            let played = collect_played(&song, &sc);
            let (n, faults) = check_together(&song, &played);
            assert!(faults.is_empty(), "{genre}/{style} {seed}: {faults:?}");
            total_checked += n;
        }
        assert!(total_checked >= 50, "checked only {total_checked} pairs");

        // Planted faults 1 & 2 on a fixed hand-written page (immune to dice):
        // same-kit kick+snare and cross-player kick+hat lock together under
        // loose; tearing snare or hat by +10 ms must fail.
        let step_page = r#"(use "forms")
(song t (bpm 140) (key d minor) (swing 50) (seed 1)
  (players (drums tr909) (hats tr808) (bass 808-zay))
  (section 2 full
    (drums (loop (grid (kick "X---X---X---X---") (snare "X-------X-------"))))
    (hats (loop (grid (hats "x-x-x-x-x-x-x-x-"))))
    (bass (loop (tune (1 1) (1 1) (1 1) (1 1))))))"#;
        let step_song = crate::vau::song("page", step_page, crate::vau::shelf).unwrap();
        let (step_sc, _) = score(&step_song).unwrap();
        let step_played = collect_played(&step_song, &step_sc);
        let (step_n, step_ok) = check_together(&step_song, &step_played);
        assert!(
            step_n >= 8 && step_ok.is_empty(),
            "step plant page failed: n={step_n} {step_ok:?}"
        );
        let ms_per_bar = 240_000.0 / f64::from(step_song.bpm);
        let mut torn_snare = step_played.clone();
        for (d, t) in &mut torn_snare {
            if *d == Drum::Snare {
                *t += 10.0 / ms_per_bar;
            }
        }
        assert!(
            !check_together(&step_song, &torn_snare).1.is_empty(),
            "planted +10 ms snare tear was missed"
        );
        let mut torn_hat = step_played;
        for (d, t) in &mut torn_hat {
            if matches!(*d, Drum::Hat | Drum::OpenHat) {
                *t += 10.0 / ms_per_bar;
            }
        }
        assert!(
            !check_together(&step_song, &torn_hat).1.is_empty(),
            "planted +10 ms hat tear was missed"
        );

        // Uniform swing lean on phonk odd-sixteenth hats (whether 808 strikes
        // there or not), plus planted fault straightening hats on 808 steps.
        // Match written non-hushed odd-sixteenth primary hats against played
        // Hat/OpenHat (`afterimage` may promote a Hat to OpenHat at the same
        // instant) so even-step hat-roll sub-hits stretched across the sixteenth
        // boundary by `swung()` are not mistaken for un-swung odd-step hats.
        let check_uniform_hats = |song: &Song, hats: &[f64]| -> Vec<String> {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let mut faults = Vec::new();
            for e in &song.music.events {
                if let What::Hit {
                    drum: Drum::Hat | Drum::OpenHat,
                    ..
                } = e.what
                    && !hushed.iter().any(|h| h.holds(e.at))
                    && let Some(name) = e.part.as_deref()
                    && song.players.iter().any(|p| {
                        &*p.name == name
                            && p.tape.is_none()
                            && matches!(p.instrument, Instrument::Kit(_))
                            && !p.sits_at_a_kit()
                    })
                {
                    let wf = e.at.to_f64();
                    let sf = (wf * 16.0).floor() as i64;
                    let frac = wf * 16.0 - sf as f64;
                    if sf.rem_euclid(2) == 1 && frac < 0.5 {
                        let exp_own = swung(e.at, song.swing).unwrap().to_f64();
                        let exp_grid = swung(Q::sixteenths(sf), song.swing).unwrap().to_f64();
                        let best_ms = hats
                            .iter()
                            .map(|&t| ((t - exp_own).abs().min((t - exp_grid).abs())) * ms_per_bar)
                            .fold(f64::INFINITY, f64::min);
                        if best_ms > 1.5 {
                            faults.push(format!(
                                "written odd step {sf} hat missed swung target by {best_ms:.2} ms"
                            ));
                        }
                    }
                }
            }
            faults
        };

        for seed in [93049u64, 93052, 93063] {
            let page = crate::vau::page_as("trap", "phonk", seed).unwrap();
            let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
            let (sc, _) = score(&song).unwrap();
            let hats: Vec<f64> = collect_played(&song, &sc)
                .into_iter()
                .filter(|(d, _)| matches!(*d, Drum::Hat | Drum::OpenHat))
                .map(|(_, t)| t)
                .collect();
            let faults = check_uniform_hats(&song, &hats);
            assert!(faults.is_empty(), "phonk {seed}: {faults:?}");
        }

        // Planted fault 3 on a fixed hand-written swung page: straightening
        // hats on odd 808 steps (steps 3 & 11) must fail.
        let swing_hat_page = r#"(use "forms")
(song t (bpm 118) (key d minor) (swing 60) (seed 1)
  (players (kick tr808) (hats dull-hat) (low808 808-zay))
  (section 2 full
    (kick (loop (grid (kick "X--X----X--X----"))))
    (hats (loop (grid (hats "x-xx-x-xx-xx-x-x"))))
    (low808 (loop (tune (1 3/4) (1 5/4) (1 3/4) (1 5/4))))))"#;
        let song = crate::vau::song("page", swing_hat_page, crate::vau::shelf).unwrap();
        let (sc, _) = score(&song).unwrap();
        let mut hats: Vec<f64> = collect_played(&song, &sc)
            .into_iter()
            .filter(|(d, _)| matches!(*d, Drum::Hat | Drum::OpenHat))
            .map(|(_, t)| t)
            .collect();
        assert!(
            check_uniform_hats(&song, &hats).is_empty(),
            "swing hat plant page failed"
        );
        let bass_odd: BTreeSet<i64> = song
            .music
            .events
            .iter()
            .filter(|e| matches!(e.what, What::Note { .. }) && e.part.as_deref() == Some("low808"))
            .map(|e| (e.at.to_f64() * 16.0).floor() as i64)
            .filter(|sf| sf.rem_euclid(2) == 1)
            .collect();
        assert!(!bass_odd.is_empty(), "plant page must have odd-16th 808s");
        let mut straightened = 0usize;
        for t in &mut hats {
            let sf = (*t * 16.0).floor() as i64;
            if bass_odd.contains(&sf) {
                *t = sf as f64 / 16.0;
                straightened += 1;
            }
        }
        assert!(straightened > 0, "expected odd hats coinciding with 808");
        assert!(
            !check_uniform_hats(&song, &hats).is_empty(),
            "planted straightened hats on odd 808 steps was missed"
        );
    }

    /// On odd sixteenths of swung songs where the band does not swing
    /// (tiny-lean breaks <= 6 ms), every seated live machine stroke stays
    /// identical to the prior rule; where the band swings, every kick+bass
    /// pair (even or odd) meets on the swung subdivision and never stands
    /// farther apart than before. Includes a planted fault on `atlanta 93046`
    /// step 243.
    #[test]
    fn swung_odd_steps_match_prior_rule_and_no_kick_bass_pair_gets_farther() {
        type PlayedByPart = BTreeMap<String, Vec<(Drum, f64)>>;
        let check_song = |song: &Song,
                          played_by_part: &PlayedByPart|
         -> (Vec<String>, Vec<String>) {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let p_plan = plan(song).unwrap();
            let swings = band_swings(song);
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();
            let mut bass_grid: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
            for e in &song.music.events {
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !hushed.iter().any(|h| h.holds(e.at))
                    && let Ok(st) = e.at.times(16)
                    && st.den() == 1
                {
                    let raw = e.at.to_f64();
                    let seated_b = if swings {
                        swung(e.at, song.swing).unwrap().to_f64()
                    } else {
                        raw
                    };
                    bass_grid.insert(st.num(), (raw, seated_b));
                }
            }

            let mut odd_faults = Vec::new();
            let mut farther_faults = Vec::new();
            for p in &song.players {
                if p.tape.is_some()
                    || !matches!(p.instrument, Instrument::Kit(_))
                    || p.sits_at_a_kit()
                {
                    continue;
                }
                let mut own: Vec<Event> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| e.part.as_ref() == Some(&p.name))
                    .cloned()
                    .collect();
                hush(&mut own, &hushed).unwrap();
                own.retain(|e| matches!(e.what, What::Hit { .. }));
                if own.is_empty() {
                    continue;
                }
                let locks = slam_locks(song, p, &p_plan, &own);
                let mut first_kick: BTreeMap<i64, Q> = BTreeMap::new();
                for e in &own {
                    if matches!(
                        e.what,
                        What::Hit {
                            drum: Drum::Kick,
                            ..
                        }
                    ) {
                        let st = e.at.times(16).unwrap();
                        let sf = st.floor();
                        if st.minus(Q::bars(sf)).unwrap().to_f64() < 0.5 {
                            first_kick
                                .entry(sf)
                                .and_modify(|t| *t = (*t).min(e.at))
                                .or_insert(e.at);
                        }
                    }
                }
                let played = played_by_part
                    .get(&*p.name)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);

                for e in &own {
                    let What::Hit { drum, .. } = e.what else {
                        continue;
                    };
                    let st = e.at.times(16).unwrap();
                    let sf = st.floor();
                    let frac = st.minus(Q::bars(sf)).unwrap().to_f64();
                    let old_pre = if drum == Drum::Kick
                        && frac < 0.5
                        && locks.all.contains(&sf)
                        && first_kick.get(&sf).copied() == Some(e.at)
                    {
                        Q::sixteenths(sf)
                    } else {
                        e.at
                    };
                    let old_t = swung(old_pre, song.swing).unwrap().to_f64();

                    if song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                        let exp_grid = swung(Q::sixteenths(sf), song.swing).unwrap().to_f64();
                        let best_ms = played
                            .iter()
                            .filter(|(d, _)| {
                                *d == drum
                                    || (matches!(drum, Drum::Hat | Drum::OpenHat)
                                        && matches!(*d, Drum::Hat | Drum::OpenHat))
                            })
                            .map(|(_, t)| {
                                let d_old = (*t - old_t).abs();
                                if swings {
                                    d_old.min((*t - exp_grid).abs()) * ms_per_bar
                                } else {
                                    d_old * ms_per_bar
                                }
                            })
                            .fold(f64::INFINITY, f64::min);
                        if best_ms > 0.05 {
                            odd_faults.push(format!(
                                "{} step {sf} {drum:?} moved {best_ms:.2} ms from swung target",
                                p.name
                            ));
                        }
                    }
                    if drum == Drum::Kick
                        && frac < 0.5
                        && first_kick.get(&sf).copied() == Some(e.at)
                        && let Some(&(raw_b, seated_b)) = bass_grid.get(&sf)
                    {
                        let old_gap = (old_t - raw_b).abs() * ms_per_bar;
                        let now_t = played
                            .iter()
                            .filter(|(d, _)| *d == Drum::Kick)
                            .map(|(_, t)| *t)
                            .min_by(|a, b| (*a - seated_b).abs().total_cmp(&(*b - seated_b).abs()))
                            .expect("seated kick");
                        let now_gap = (now_t - seated_b).abs() * ms_per_bar;
                        if now_gap > old_gap + 0.05 {
                            farther_faults.push(format!(
                                "{} step {sf} kick+bass grew from {old_gap:.2} ms to {now_gap:.2} ms",
                                p.name
                            ));
                        }
                    }
                }
            }
            (odd_faults, farther_faults)
        };

        let collect = |song: &Song, sc: &Score| -> PlayedByPart {
            let mut map: PlayedByPart = BTreeMap::new();
            for (name, part) in sc.parts() {
                let base = name.split_whitespace().next().unwrap_or(*name);
                let is_mach = song.players.iter().any(|p| {
                    &*p.name == base
                        && p.tape.is_none()
                        && matches!(p.instrument, Instrument::Kit(_))
                        && !p.sits_at_a_kit()
                });
                if is_mach
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    let entry = map.entry(base.to_string()).or_default();
                    for n in &kv.notes {
                        entry.push((n.v.hit.drum, n.at.to_f64()));
                    }
                }
            }
            map
        };

        for (genre, style, seed) in [
            ("trap", "atlanta", 93046u64),
            ("trap", "atlanta", 93048),
            ("trap", "atlanta", 93077),
            ("trap", "phonk", 93052),
            ("trap", "phonk", 93056),
            ("trap", "phonk", 93075),
            ("living", "", 93046),
            ("breakcore", "neurofunk", 93042),
        ] {
            let page = if style.is_empty() {
                crate::vau::piece(genre, seed).unwrap().page
            } else {
                crate::vau::page_as(genre, style, seed).unwrap()
            };
            let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
            let (sc, _) = score(&song).unwrap();
            let by_part = collect(&song, &sc);
            let (odd_f, far_f) = check_song(&song, &by_part);
            assert!(odd_f.is_empty(), "{genre}/{style} {seed} odd: {odd_f:?}");
            assert!(
                far_f.is_empty(),
                "{genre}/{style} {seed} farther: {far_f:?}"
            );
        }

        // Planted fault on a fixed hand-written page (immune to dice changes):
        // a swung band slam on odd sixteenth 3 (0.1875) snaps the loose kick
        // to swung(3/16, 54); drifting that kick +20 ms late must fail both laws.
        let plant_page = r#"(use "forms")
(song t (bpm 120) (key d minor) (swing 54) (seed 1) (world (loose 0.5))
  (players (kick tr808) (low808 808-zay) (growl 808-blown) (lead dark-bell))
  (section 2 full
    (kick (loop (grid (kick "X--X----X--X----"))))
    (low808 (loop (tune (1 3/4) (1 5/4) (1 3/4) (1 5/4))))
    (growl (loop (tune (1 3/4) (1 5/4) (1 3/4) (1 5/4))))
    (lead (loop (tune (1 3/4) (1 5/4) (1 3/4) (1 5/4))))))"#;
        let song = crate::vau::song("page", plant_page, crate::vau::shelf).unwrap();
        let (sc, _) = score(&song).unwrap();
        let mut by_part = collect(&song, &sc);
        let (ok_odd, ok_far) = check_song(&song, &by_part);
        assert!(
            ok_odd.is_empty() && ok_far.is_empty(),
            "plant page failed: odd={ok_odd:?} far={ok_far:?}"
        );
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let exp_step3 = swung(Q::sixteenths(3), song.swing).unwrap().to_f64();
        let kicks = by_part.get_mut("kick").expect("kick part");
        let target = kicks
            .iter_mut()
            .find(|(d, t)| *d == Drum::Kick && (*t - exp_step3).abs() < 0.002)
            .expect("step 3 kick on plant page");
        target.1 += 20.0 / ms_per_bar;
        let (odd_f, far_f) = check_song(&song, &by_part);
        assert!(
            !odd_f.is_empty(),
            "planted swung-odd kick drift on step 3 was missed"
        );
        assert!(
            !far_f.is_empty(),
            "planted farther kick+bass gap on step 3 was missed"
        );
    }

    /// `(swing n)` swings the whole non-`Pad` pitched band together with live
    /// drum machines across trap (including pluggnb), drag, and swung living:
    /// 1. Nobody stands apart on an odd sixteenth beyond looseness (pads stay
    ///    un-swung; tape-drum worlds and tiny-lean neurofunk <= 6 ms stay untouched).
    /// 2. Notes ending on an even sixteenth still end on that even place.
    /// 3. Touching/sliding notes keep their exact meeting point (<= 0.1 ms).
    /// 4. Non-overlapping written notes never overlap after swinging.
    ///
    /// Includes planted faults for every law.
    #[test]
    fn swung_band_leans_together_keeps_slides_and_ends_without_overlap() {
        type PitchedByPart = BTreeMap<String, Vec<(f64, f64)>>;
        #[derive(Default)]
        struct SwungBandFaults {
            odd: Vec<String>,
            end: Vec<String>,
            slide: Vec<String>,
            overlap: Vec<String>,
        }

        let collect_pitched = |song: &Song, sc: &Score| -> PitchedByPart {
            let mut map: PitchedByPart = BTreeMap::new();
            for (name, part) in sc.parts() {
                let base = name.split_whitespace().next().unwrap_or(*name);
                let is_pitched = song
                    .players
                    .iter()
                    .any(|p| &*p.name == base && !matches!(p.instrument, Instrument::Kit(_)));
                if is_pitched && let Part::Voiced { voice, .. } = part {
                    let entry = map.entry(base.to_string()).or_default();
                    for (at, len, _) in voice.placed() {
                        entry.push((at.to_f64(), len.to_f64()));
                    }
                }
            }
            map
        };

        let check_swung_band = |song: &Song, pitched: &PitchedByPart| -> SwungBandFaults {
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hushes(&song.music).unwrap();
            let braked = stops(&song.music).unwrap();
            let mut out = SwungBandFaults::default();

            for p in &song.players {
                if matches!(p.instrument, Instrument::Kit(_)) {
                    continue;
                }
                let mut own: Vec<Event> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_ref() == Some(&p.name) && matches!(e.what, What::Note { .. })
                    })
                    .cloned()
                    .collect();
                hush(&mut own, &hushed).unwrap();
                if p.chair == Kind::Bass {
                    let falls = |e: &Event| matches!(e.what, What::Note { bend, .. } if bend < 0.0);
                    let (falling, mut still): (Vec<Event>, Vec<Event>) =
                        own.into_iter().partition(falls);
                    hush(&mut still, &braked).unwrap();
                    still.extend(falling);
                    own = still;
                }
                own.sort_by_key(|e| e.at);
                if own.is_empty() {
                    continue;
                }
                let seated = pitched.get(&*p.name).map(Vec::as_slice).unwrap_or(&[]);
                let expect_swung = !matches!(p.chair, Kind::Pad) && band_swings(song);

                let mut w_groups: Vec<(Q, Q, bool, bool)> = Vec::new();
                for e in &own {
                    let (short, bent) = match e.what {
                        What::Note { short, bend, .. } => (short, bend.abs() > 0.01),
                        _ => (false, false),
                    };
                    let w_end = e.at.plus(e.len).unwrap();
                    if let Some(last) = w_groups.last_mut()
                        && last.0 == e.at
                    {
                        last.1 = last.1.max(w_end);
                        last.2 |= short;
                        last.3 |= bent;
                    } else {
                        w_groups.push((e.at, w_end, short, bent));
                    }
                }

                let mut matched: Vec<(Q, Q, f64, f64, bool, bool)> = Vec::new();
                for &(w_at, w_end, short, bent) in &w_groups {
                    let exp_at = if expect_swung {
                        swung(w_at, song.swing).unwrap().to_f64()
                    } else {
                        w_at.to_f64()
                    };
                    let near = seated
                        .iter()
                        .copied()
                        .min_by(|a, b| (a.0 - exp_at).abs().total_cmp(&(b.0 - exp_at).abs()));
                    let Some((s_at, _)) = near else {
                        continue;
                    };
                    if let Ok(st) = w_at.times(16)
                        && st.den() == 1
                        && st.num().rem_euclid(2) == 1
                    {
                        let err_ms = (s_at - exp_at).abs() * ms_per_bar;
                        if err_ms > 0.2 {
                            out.odd.push(format!(
                                "{} step {} off by {err_ms:.2} ms",
                                p.name,
                                st.num()
                            ));
                        }
                    }
                    let s_end = seated
                        .iter()
                        .filter(|(a, _)| (*a - s_at).abs() * ms_per_bar < 0.2)
                        .map(|(a, l)| a + l)
                        .fold(s_at, f64::max);

                    if expect_swung
                        && !short
                        && !bent
                        && let Ok(end_st) = w_end.times(16)
                        && end_st.den() == 1
                        && end_st.num().rem_euclid(2) == 0
                    {
                        let end_err_ms = (s_end - w_end.to_f64()).abs() * ms_per_bar;
                        if end_err_ms > 0.25 {
                            out.end.push(format!(
                                "{} end at step {} drifted by {end_err_ms:.2} ms",
                                p.name,
                                end_st.num()
                            ));
                        }
                    }
                    matched.push((w_at, w_end, s_at, s_end, short, bent));
                }

                for w in matched.windows(2) {
                    let [
                        (_, a_wend, _, a_send, a_short, a_bent),
                        (b_wat, _, b_sat, _, _, _),
                    ] = *w
                    else {
                        continue;
                    };
                    if a_wend <= b_wat {
                        let ov_ms = (a_send - b_sat) * ms_per_bar;
                        if ov_ms > 0.1 {
                            out.overlap.push(format!(
                                "{} overlap of {ov_ms:.2} ms at bar {:.3}",
                                p.name,
                                b_wat.to_f64()
                            ));
                        }
                        if a_wend == b_wat && !a_short && !a_bent {
                            let gap_ms = (a_send - b_sat).abs() * ms_per_bar;
                            if gap_ms > 0.25 {
                                out.slide.push(format!(
                                    "{} touch/slide seam off by {gap_ms:.2} ms at bar {:.3}",
                                    p.name,
                                    b_wat.to_f64()
                                ));
                            }
                        }
                    }
                }
            }
            out
        };

        // Search for real swung songs in every swung family so dice changes
        // cannot break seed selection.
        for (genre, style, want) in [
            ("trap", "phonk", 2usize),
            ("trap", "atlanta", 2),
            ("trap", "pluggnb", 2),
            ("witch house", "drag", 2),
            ("living", "", 1),
        ] {
            let mut found = 0usize;
            for seed in 93040..93080u64 {
                let page = if style.is_empty() {
                    crate::vau::piece(genre, seed).unwrap().page
                } else {
                    crate::vau::page_as(genre, style, seed).unwrap()
                };
                let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
                if !band_swings(&song) {
                    continue;
                }
                let (sc, _) = score(&song).unwrap();
                let pitched = collect_pitched(&song, &sc);
                let f = check_swung_band(&song, &pitched);
                assert!(f.odd.is_empty(), "{genre}/{style} {seed} odd: {:?}", f.odd);
                assert!(f.end.is_empty(), "{genre}/{style} {seed} end: {:?}", f.end);
                assert!(
                    f.slide.is_empty(),
                    "{genre}/{style} {seed} slide: {:?}",
                    f.slide
                );
                assert!(
                    f.overlap.is_empty(),
                    "{genre}/{style} {seed} overlap: {:?}",
                    f.overlap
                );
                found += 1;
                if found >= want {
                    break;
                }
            }
            assert!(
                found >= want,
                "{genre}/{style}: expected at least {want} swung songs in 93040..93080, found {found}"
            );
        }

        // Scope guard: tape-drum breakcore worlds (including breakcore/witch
        // where a tr808/tr909 is hired only to record a reel) and tiny-lean
        // neurofunk (<= 6 ms) must stay un-swung.
        for (genre, style, seed) in [
            ("breakcore", "neurofunk", 93042u64),
            ("breakcore", "lolicore", 93040),
            ("breakcore", "mashcore", 93040),
            ("breakcore", "melodic", 93040),
            ("breakcore", "gaze", 93040),
            ("breakcore", "witch", 93043),
            ("breakcore", "witch", 93046),
            ("breakcore", "witch", 93049),
        ] {
            let page = crate::vau::page_as(genre, style, seed).unwrap();
            let song = crate::vau::song("page", &page, crate::vau::shelf).unwrap();
            assert!(
                !band_swings(&song),
                "{genre}/{style} {seed} must not swing pitched band (swing={}, bpm={})",
                song.swing,
                song.bpm
            );
            let (sc, _) = score(&song).unwrap();
            let pitched = collect_pitched(&song, &sc);
            let f = check_swung_band(&song, &pitched);
            assert!(
                f.odd.is_empty(),
                "{genre}/{style} {seed} unexpected pitched swing: {:?}",
                f.odd
            );
        }

        // All 4 planted faults on a fixed hand-written swung page (immune to
        // dice changes): touching odd-sixteenth 808s and odd-sixteenth lead.
        let plant_page = r#"(use "forms")
(song t (bpm 118) (key d minor) (swing 60) (seed 1)
  (players (kick tr808) (low808 808-zay) (lead dark-bell))
  (section 2 full
    (kick (loop (grid (kick "X--X----X--X----"))))
    (low808 (loop (tune (1 3/4) (1 5/4) (1 3/4) (1 5/4))))
    (lead (loop (tune (1 3/4) (2 3/4) (1 1) (5 3/2))))))"#;
        let p_song = crate::vau::song("page", plant_page, crate::vau::shelf).unwrap();
        assert!(band_swings(&p_song), "plant page must swing");
        let (p_sc, _) = score(&p_song).unwrap();
        let p_pitched = collect_pitched(&p_song, &p_sc);
        let p_ok = check_swung_band(&p_song, &p_pitched);
        assert!(
            p_ok.odd.is_empty()
                && p_ok.end.is_empty()
                && p_ok.slide.is_empty()
                && p_ok.overlap.is_empty(),
            "plant page failed: odd={:?} end={:?} slide={:?} ov={:?}",
            p_ok.odd,
            p_ok.end,
            p_ok.slide,
            p_ok.overlap
        );
        let ms_per_bar = 240_000.0 / f64::from(p_song.bpm);

        // Plant 1: un-swing lead on odd sixteenths (Version A flam) -> must fail Law 1.
        {
            let mut bad = p_pitched.clone();
            let lead = bad.get_mut("lead").expect("plant lead");
            let mut moved = 0usize;
            for (at, _) in lead.iter_mut() {
                let sf = (*at * 16.0).floor() as i64;
                if sf.rem_euclid(2) == 1 {
                    *at = sf as f64 / 16.0;
                    moved += 1;
                }
            }
            assert!(moved > 0, "plant page must have swung odd lead notes");
            assert!(
                !check_swung_band(&p_song, &bad).odd.is_empty(),
                "planted un-swung lead was missed"
            );
        }

        // Plant 2 & 4: push a swung odd note's length past the next even place -> must fail Laws 2 & 4.
        {
            let mut bad = p_pitched.clone();
            let low = bad.get_mut("low808").expect("plant low808");
            let target = low
                .iter_mut()
                .find(|(at, _)| ((*at * 16.0).floor() as i64).rem_euclid(2) == 1)
                .expect("odd low808 note on plant page");
            target.1 += 28.0 / ms_per_bar;
            let f = check_swung_band(&p_song, &bad);
            assert!(
                !f.end.is_empty(),
                "planted un-shortened odd-note length past even boundary was missed"
            );
            assert!(!f.overlap.is_empty(), "planted note overlap was missed");
        }

        // Plant 3: shorten the note before a swung odd-sixteenth touch/slide -> must fail Law 3.
        {
            let mut bad = p_pitched;
            let low = bad.get_mut("low808").expect("plant low808");
            low.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut mutated = false;
            for i in 0..low.len().saturating_sub(1) {
                let next_sf = (low[i + 1].0 * 16.0).floor() as i64;
                if next_sf.rem_euclid(2) == 1
                    && (low[i].0 + low[i].1 - low[i + 1].0).abs() * ms_per_bar < 0.5
                {
                    low[i].1 -= 18.0 / ms_per_bar;
                    mutated = true;
                    break;
                }
            }
            assert!(mutated, "expected a touching odd-16th pair on plant page");
            assert!(
                !check_swung_band(&p_song, &bad).slide.is_empty(),
                "planted broken touch/slide seam was missed"
            );
        }
    }

    /// Targeted edge-case laws for whole-band swing:
    /// 1. A hired machine that only records a tape reel (`What::Read`, zero
    ///    live hits) at `swing 60` must leave the pitched band straight.
    /// 2. A marked note starting on an even sixteenth that lengthens under
    ///    swing (`1/16 -> 1.2/16`) keeps its per-note mark all the way to its
    ///    swung end (no clamp to the un-swung written length), and the odd
    ///    marked note begins at its swung start.
    /// 3. A 32nd-note run and a 16th-triplet run under `swing 60` stay strictly
    ///    ordered, follow `swung()`, touch cleanly, and never overlap.
    ///
    /// Includes planted faults for every case.
    #[test]
    fn swung_band_gates_on_live_hits_preserves_lengthened_marks_and_sub_sixteenths() {
        let placed_of = |sc: &Score, who: &str| -> Vec<(f64, f64)> {
            let mut out = Vec::new();
            for (name, part) in sc.parts() {
                if name.split_whitespace().next() == Some(who)
                    && let Part::Voiced { voice, .. } = part
                {
                    for (at, len, _) in voice.placed() {
                        out.push((at.to_f64(), len.to_f64()));
                    }
                }
            }
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out
        };

        // 1. Reel-only hired machine at swing 60 must stay straight; adding a
        //    live machine hit flips `band_swings` on and swings odd sixteenths.
        let reel_only = r#"(use "forms")
(phrase break (reel 150 0.3 (grid (kick "X---X---X---X---") (hats "x-x-x-x-x-x-x-x-"))))
(song t (bpm 120) (key d minor) (swing 60) (seed 1)
  (players (drums tr808) (bass 808-zay) (lead dark-bell))
  (section 2 full
    (drums (loop break))
    (bass (loop (tune (1 1/4) (2 1/4) (3 1/4) (4 1/4))))
    (lead (loop (tune (1 1/4) (2 1/4) (3 1/4) (4 1/4))))))"#;
        let song = crate::vau::song("page", reel_only, crate::vau::shelf).unwrap();
        assert!(
            !band_swings(&song),
            "reel-only hired tr808 must not trigger band_swings"
        );
        let (sc, _) = score(&song).unwrap();
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        for who in ["bass", "lead"] {
            let notes = placed_of(&sc, who);
            assert!(notes.len() >= 4, "{who} notes missing");
            let odd = notes[1].0;
            assert!(
                (odd - 1.0 / 16.0).abs() * ms_per_bar < 0.1,
                "{who} odd sixteenth moved on reel-only machine: {odd}"
            );
        }
        // Contrast plant: the exact same song with live machine hits swings.
        let with_live = reel_only.replace(
            "(drums (loop break))",
            "(drums (loop (grid (kick \"X---X---X---X---\"))))",
        );
        let live_song = crate::vau::song("page", &with_live, crate::vau::shelf).unwrap();
        assert!(
            band_swings(&live_song),
            "live tr808 hits at swing 60 must trigger band_swings"
        );
        let (live_sc, _) = score(&live_song).unwrap();
        let live_odd = placed_of(&live_sc, "bass")[1].0;
        assert!(
            (live_odd - 1.2 / 16.0).abs() * ms_per_bar < 0.5,
            "live tr808 bass odd sixteenth did not swing: {live_odd}"
        );

        // 2. Marked note on even sixteenth that lengthens under swing 60
        //    (written [0, 1/16) -> swung [0, 1.2/16)): `turned::drawn` ramps
        //    over 1/64 bar (0.25 sixteenths) ending at the next cut, so with
        //    the lengthened end at 1.2/16 the ramp runs [0.95/16, 1.20/16]:
        //    at 0.90/16 bow-force is still 1.6 (an un-lengthened 1.0/16 clamp
        //    would already have dropped to 1.24), at 1.05/16 it is still >1.15
        //    (clamp drops to 0.84), at 1.50/16 it is 0.6, and at 2.20/16 1.0.
        let marked_page = r#"(use "forms")
(song t (bpm 120) (key d minor) (swing 60) (seed 1)
  (players (kick tr808) (lead cello (bow-force 1.0)))
  (section 2 full
    (kick (loop (grid (kick "X---X---X---X---"))))
    (lead (loop (tune (1 1/4 (bow-force 1.6)) (2 1/4 (bow-force 0.6)) (3 1/2))))))"#;
        let m_song = crate::vau::song("page", marked_page, crate::vau::shelf).unwrap();
        assert!(band_swings(&m_song));
        let (m_sc, _) = score(&m_song).unwrap();
        let line = (0..m_sc.parts().len())
            .flat_map(|k| m_sc.turned(k))
            .find(|t| t.word == "bow-force")
            .expect("bow-force curve on cello");
        let q_of = |num: i64, den: i64| Q::bars(num).over(Q::bars(den)).unwrap();
        let check_marks = |at_090: f32, at_105: f32, at_150: f32, at_220: f32| -> bool {
            (at_090 - 1.6).abs() < 0.05
                && at_105 > 1.15
                && (at_150 - 0.6).abs() < 0.05
                && (at_220 - 1.0).abs() < 0.05
        };
        let v_090 = line.at(q_of(9, 160)).unwrap();
        let v_105 = line.at(q_of(105, 1600)).unwrap();
        let v_150 = line.at(q_of(15, 160)).unwrap();
        let v_220 = line.at(q_of(22, 160)).unwrap();
        assert!(
            check_marks(v_090, v_105, v_150, v_220),
            "lengthened even-to-odd mark failed: at 0.90/16={v_090}, 1.05/16={v_105}, 1.50/16={v_150}, 2.20/16={v_220}"
        );
        // Planted fault: clamping the mark to un-swung 1.0/16 gives 1.24 at
        // 0.90/16 and 0.84 at 1.05/16, failing the check.
        assert!(
            !check_marks(1.24, 0.84, v_150, v_220),
            "planted early mark release was missed"
        );

        // 3. Sub-sixteenth runs (32nd notes and 16th triplets) under swing 60:
        //    strictly increasing, match `swung()`, touch cleanly, zero overlap.
        let sub_page = r#"(use "forms")
(song t (bpm 120) (key d minor) (swing 60) (seed 1)
  (players (kick tr808) (lead dark-bell) (other dark-bell))
  (section 2 full
    (kick (loop (grid (kick "X---X---X---X---"))))
    (lead (loop (tune (1 1/8) (2 1/8) (3 1/8) (4 1/8) (5 1/2) (6 1) (5 2))))
    (other (loop (tune (1 1/6) (2 1/6) (3 1/6) (4 1/2) (5 1) (4 2))))))"#;
        let s_song = crate::vau::song("page", sub_page, crate::vau::shelf).unwrap();
        assert!(band_swings(&s_song));
        let (s_sc, _) = score(&s_song).unwrap();
        let s_ms = 240_000.0 / f64::from(s_song.bpm);

        let check_run = |notes: &[(f64, f64)], written_starts: &[f64]| -> Vec<String> {
            let mut errs = Vec::new();
            for (i, &w) in written_starts.iter().enumerate() {
                let Some(&(at, len)) = notes.get(i) else {
                    errs.push(format!("missing note {i}"));
                    continue;
                };
                let w_q = Q::bars((w * 768.0).round() as i64)
                    .over(Q::bars(768))
                    .unwrap();
                let exp = swung(w_q, 60.0).unwrap().to_f64();
                let err_ms = (at - exp).abs() * s_ms;
                if err_ms > 0.3 {
                    errs.push(format!("note {i} off swung target by {err_ms:.2} ms"));
                }
                if i + 1 < written_starts.len()
                    && let Some(&(next_at, _)) = notes.get(i + 1)
                {
                    if next_at <= at {
                        errs.push(format!("note {i} not strictly ordered"));
                    }
                    let seam_ms = ((at + len) - next_at).abs() * s_ms;
                    if seam_ms > 0.3 {
                        errs.push(format!("note {i}->{i}+1 seam off by {seam_ms:.2} ms"));
                    }
                }
            }
            errs
        };

        let run_32 = placed_of(&s_sc, "lead");
        let w_32 = [0.0, 1.0 / 32.0, 2.0 / 32.0, 3.0 / 32.0, 4.0 / 32.0];
        let e32 = check_run(&run_32, &w_32);
        assert!(e32.is_empty(), "32nd run under swing 60 failed: {e32:?}");

        let run_trip = placed_of(&s_sc, "other");
        let w_trip = [0.0, 1.0 / 24.0, 2.0 / 24.0, 3.0 / 24.0];
        let etrip = check_run(&run_trip, &w_trip);
        assert!(
            etrip.is_empty(),
            "triplet run under swing 60 failed: {etrip:?}"
        );

        // Planted faults: un-swung 32nd or triplet note and +5 ms overlap must fail.
        let mut bad_32 = run_32.clone();
        bad_32[1].0 = 1.0 / 32.0;
        assert!(
            !check_run(&bad_32, &w_32).is_empty(),
            "planted un-swung 32nd note was missed"
        );
        let mut bad_trip = run_trip.clone();
        bad_trip[1].1 += 5.0 / s_ms;
        assert!(
            !check_run(&bad_trip, &w_trip).is_empty(),
            "planted triplet overlap was missed"
        );
    }
}
