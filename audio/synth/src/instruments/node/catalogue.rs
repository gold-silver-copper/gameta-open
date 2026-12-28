//! The catalogue: every preset of every family that is a node, as a row a
//! song author can find by name, list with its hit kinds and its ports
//! (with their roles), and put in a song.
//!
//! Each family keeps its rows as typed constants in its own module (its
//! `PRESETS`); a row added there is in the catalogue with no other edit. A
//! family is one line of [`catalogue`]. Typed use goes through the family's
//! own types (`FmSynth::new(synth::BASS)`, `CelloPreset::named("cello")`); this is
//! the erased view: what a list shows, and what a tour plays.

use super::{
    AcidSynth, Clavinet, FmSynth, Gabber, Grand, Hands, Harpsichord, ModelKit, Modelled, PipePads,
    PipePedal, Riser, Supersaws, Tines, Tonewheels, WaveSynth, gabber, modelled, riser,
};
use super::{
    Band, Bars, Brass, CellistPart, CelloPreset, Choirs, Drum, EightPreset, Eights, Guitar, Kit,
    Lutes, Pad, Pick, Pipes, Stroke, Swell, Wobble, Woodwind, Wub, band, blown, cello, eight,
    guitar, kit, pad, played, struck, sung, synth, tines, wobble,
};
use super::{Listed, octave_in};
use crate::fx::desk::{Desk, Track};
use crate::instruments::Kind as Role;
use crate::sheet::{self, Sound};
use crate::song::{Beat, Kind, NodeRef, Note, Pair, PortSpec, STEADY_VOICES, SongBuilder};
use dsp::cello::{Ask, Bowing};

/// `notes` written for node `n`, `hit` finding what each asks for. A note that is not there
/// for as long as it is held (`lasts`) is struck on its start only.
pub fn write<K: Kind>(
    s: &mut SongBuilder,
    n: NodeRef<K>,
    (name, lasts): (&str, bool),
    notes: &[sheet::Note],
    hit: impl Fn(Sound) -> Option<K::Hit>,
) -> Result<(), String> {
    s.voices(n, STEADY_VOICES);
    for p in notes {
        let hit = hit(p.sound).ok_or_else(|| format!("\"{name}\" has no {:?}", p.sound))?;
        let (at, len) = (sheet::beat(p.at), sheet::beat(p.len.max(1)));
        let note = Note::new(at, len, hit).velocity(p.loud);
        s.note(n, if lasts { note } else { note.from_start() });
    }
    Ok(())
}

/// How `recipe` plays what a plain note asks for: a pitch its first way, by octaves into
/// its compass; a word in the middle of it.
fn plainly<F: Listed>(recipe: &F, sound: Sound) -> Option<F::Hit> {
    let (lo, hi) = recipe.range();
    match sound {
        Sound::Pitch(p) => {
            let hits = recipe.hits(octave_in(p, (lo, hi))?);
            hits.first().map(|h| h.1)
        }
        Sound::Stroke(word) => {
            let hits = recipe.hits(0.5 * (lo + hi));
            hits.iter().find(|h| h.0 == word).map(|h| h.1)
        }
    }
}

/// One row of the catalogue, erased.
pub trait Entry: Send + Sync {
    fn name(&self) -> &'static str;
    fn says(&self) -> &'static str;
    /// The node kind the row is a preset of (`Synth`, `Cello`...).
    fn kind(&self) -> &'static str;
    /// The shape the kind sits on.
    fn shape(&self) -> &'static str;
    /// Its role in a band.
    fn role(&self) -> Role;
    /// The kinds of hit it plays, by name.
    fn hits(&self) -> Vec<&'static str>;
    /// Whether a note is there for as long as it is held, or dies away by itself.
    fn lasts(&self) -> bool;
    /// Whether a note let go rings on over the next ones.
    fn rings(&self) -> bool {
        false
    }
    /// Its ports (unit, range, rate, scope, roles), in index order.
    fn ports(&self) -> &'static [PortSpec];
    /// Its own level on a strip (dB): authored a row
    /// ([`super::sounds::Row::level`]), so that rows of a role sound about as
    /// loud as each other; none for a row with none (whose tour is refused,
    /// and which the catalogue's law refuses).
    fn level(&self) -> Option<f32> {
        super::sounds::named(self.name()).map(|r| r.level)
    }
    /// Adds it (and the effects its row wires after it) with `notes` to play, and gives
    /// back what it sounds on: a pair, or a kit's pair for each group.
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String>;
    /// Adds it (and the effects its row wires after it), plays a phrase that suits it from sixteenth `at` at 120
    /// bpm, and routes it into a strip of `desk`. Gives back how many
    /// sixteenths the phrase is written for (to its last note's end; a tour
    /// gives every row [`PHRASE`], its ring after included). Refused, with
    /// nothing added, for a row with no authored level.
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String>;
}

/// Row `name`'s authored level (dB), or why it has none.
fn authored(name: &str) -> Result<f32, String> {
    super::sounds::book()?;
    let row = super::sounds::named(name);
    row.map(|r| r.level)
        .ok_or_else(|| format!("\"{name}\" has no authored level"))
}

/// Sixteenth `n` (at the song's tempo), as beats.
fn at(n: i64) -> Beat {
    Beat::parts::<4>(n)
}

/// A note `len` sixteenths long from sixteenth `from`.
fn note<K: Kind>(from: i64, len: i64, hit: K::Hit) -> Note<K> {
    Note::new(at(from), at(len), hit)
}

/// Sixteenths every tour phrase takes, rests after included.
pub const PHRASE: usize = 48;

/// A row of a family on the voices shape.
struct Row<F: Listed> {
    recipe: F,
    name: &'static str,
    says: &'static str,
    kind: &'static str,
    role: Role,
}

/// The phrase a role plays: (sixteenth, length, semitones over its root,
/// legato) for each note: a bass riff, a lead's line, a pad's chord, a
/// colour's arpeggio.
fn phrase(role: Role) -> &'static [(i64, i64, f32, bool)] {
    match role {
        Role::Bass => &[
            (0, 3, 0.0, false),
            (4, 2, 0.0, false),
            (6, 2, 0.0, false),
            (10, 4, 7.0, false),
            (14, 2, 5.0, true),
            (16, 3, 0.0, false),
            (20, 2, 0.0, false),
            (22, 6, 3.0, false),
            (28, 4, -2.0, true),
        ],
        Role::Lead => &[
            (0, 4, 0.0, false),
            (4, 2, 3.0, false),
            (6, 2, 5.0, true),
            (8, 6, 7.0, false),
            (14, 2, 10.0, true),
            (16, 4, 7.0, false),
            (20, 4, 5.0, false),
            (24, 8, 3.0, true),
        ],
        Role::Pad | Role::Chords => &[
            (0, 30, 0.0, false),
            (0, 30, 3.0, false),
            (0, 30, 7.0, false),
            (0, 30, 12.0, false),
        ],
        _ => &[
            (0, 2, 0.0, false),
            (2, 2, 3.0, false),
            (4, 2, 7.0, false),
            (6, 2, 10.0, false),
            (8, 2, 12.0, false),
            (10, 2, 10.0, false),
            (12, 4, 7.0, false),
            (16, 2, 0.0, false),
            (18, 2, 5.0, false),
            (20, 2, 8.0, false),
            (22, 6, 12.0, false),
        ],
    }
}

/// A row's root: two fifths of the way up its range (a bass's at C2), held so its phrase
/// (an octave and a fifth over it at most, a whole tone under) fits.
pub(crate) fn root(range: (f32, f32), role: Role) -> f32 {
    let (lo, hi) = range;
    // (A bass's phrase sits where a bass plays: C2, where the row reaches
    // it.)
    let at = match role {
        Role::Bass => 36.0,
        _ => (lo + 0.4 * (hi - lo)).round(),
    };
    at.clamp(lo + 2.0, (hi - 12.0).max(lo + 2.0))
}

impl<F: Listed> Entry for Row<F> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn says(&self) -> &'static str {
        self.says
    }

    fn kind(&self) -> &'static str {
        self.kind
    }

    fn shape(&self) -> &'static str {
        self.recipe.shape_name()
    }

    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        self.recipe.lasts()
    }
    fn rings(&self) -> bool {
        self.recipe.rings()
    }

    fn hits(&self) -> Vec<&'static str> {
        let (lo, hi) = self.recipe.range();
        self.recipe
            .hits(0.5 * (lo + hi))
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    }

    fn ports(&self) -> &'static [PortSpec] {
        F::PORTS
    }

    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let n = s.add(self.recipe.clone());
        write(s, n, (self.name, self.lasts()), notes, |sound| {
            plainly(&self.recipe, sound)
        })?;
        Ok(vec![n.pair()])
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        let n = s.add(self.recipe.clone());
        if self.role == Role::Drums {
            // (A drum row plays its strokes in turn, a sixteenth apart, twice.)
            let hits = self.recipe.hits(60.0);
            for k in 0..32 {
                if let Some((_, hit)) = hits.get(k % hits.len().max(1)) {
                    let v = if k % 4 == 0 { 0.95 } else { 0.7 };
                    s.note(n, note(at + k as i64, 1, *hit).velocity(v));
                }
            }
            route(desk, s, n.pair(), self.role, level);
            return Ok(32);
        }
        let r = root(self.recipe.range(), self.role);
        for &(from, len, up, slur) in phrase(self.role) {
            let pitch = r + up;
            let hits = self.recipe.hits(pitch);
            let plain = hits.first().map(|h| h.1);
            let slid = hits
                .iter()
                .find(|(_, h)| self.recipe.legato(h))
                .map(|h| h.1);
            let hit = if slur { slid.or(plain) } else { plain };
            if let Some(hit) = hit.filter(|h| self.recipe.plays(h)) {
                s.note(n, note(at + from, len, hit).velocity(0.8));
            }
        }
        route(desk, s, n.pair(), self.role, level);
        Ok(phrase(self.role)
            .iter()
            .map(|n| (n.0 + n.1) as usize)
            .max()
            .unwrap_or(0))
    }
}

/// `n`'s outputs 0 and 1 into a strip of `desk`, sitting as its role does,
/// at the row's own level (dB: [`super::levels`]).
fn route(desk: &mut Desk, s: &mut SongBuilder, n: Pair, role: Role, level: f32) {
    let track = match role {
        Role::Bass => Track::LOW,
        Role::Pad => Track {
            level: -6.0,
            room: Some(-10.0),
            ..Track::PLAIN
        },
        _ => Track {
            level: -3.0,
            room: Some(-14.0),
            ..Track::PLAIN
        },
    };
    let track = Track {
        level: track.level + level,
        ..track
    };
    desk.track(s, n, track);
}

/// The rows of a family on the voices shape.
fn rows<F: Listed, P>(
    presets: impl IntoIterator<Item = P>,
    kind: &'static str,
    of: impl Fn(P) -> (F, &'static str, &'static str, Role),
) -> Vec<Box<dyn Entry>> {
    presets
        .into_iter()
        .map(|p| {
            let (recipe, name, says, role) = of(p);
            Box::new(Row {
                recipe,
                name,
                says,
                kind,
                role,
            }) as Box<dyn Entry>
        })
        .collect()
}

/// A row of one of the families that are nodes of their own (the guitars,
/// the pads, the wobble basses, the kits): its recipe and its words.
struct Own<K> {
    recipe: K,
    name: &'static str,
    says: &'static str,
    kind: &'static str,
    role: Role,
}

impl Entry for Own<Guitar> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn says(&self) -> &'static str {
        self.says
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn shape(&self) -> &'static str {
        "strings: a string a note, an amp a take"
    }
    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        self.recipe.lasts()
    }
    fn hits(&self) -> Vec<&'static str> {
        vec!["picked", "harmonic", "up", "tremolo", "muted", "legato"]
    }
    fn ports(&self) -> &'static [PortSpec] {
        Guitar::PORTS
    }
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let n = s.add(self.recipe);
        write(s, n, (self.name, self.lasts()), notes, |sound| {
            plainly(&self.recipe, sound)
        })?;
        Ok(vec![n.pair()])
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        let g = s.add(self.recipe);
        let r = if self.role == Role::Bass { 28.0 } else { 40.0 };
        // (Chugs a sixteenth short with rests, a fifth let ring, an octave.)
        for (from, len, up) in [
            (0, 1, 0.0),
            (2, 1, 0.0),
            (4, 1, 0.0),
            (8, 4, 7.0),
            (12, 1, 0.0),
            (16, 8, 12.0),
        ] {
            s.note(g, note(at + from, len, Pick::at(r + up)).velocity(0.9));
        }
        route(desk, s, g.pair(), self.role, level);
        Ok(24)
    }
}

impl Entry for Own<CelloPreset> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn says(&self) -> &'static str {
        self.says
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn shape(&self) -> &'static str {
        "cello: a line read before it is played, four coupled strings on one body"
    }
    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        true
    }
    fn hits(&self) -> Vec<&'static str> {
        CelloPreset::strokes(60.0, 1.0).map(|s| s.0).to_vec()
    }
    fn ports(&self) -> &'static [PortSpec] {
        CellistPart::PORTS
    }
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let (lo, hi) = self.recipe.range();
        let mut line = Vec::new();
        for n in notes {
            let ask = match n.sound {
                Sound::Pitch(p) => {
                    octave_in(p, (lo, hi)).map(|p| CelloPreset::drawn(p, Bowing::Long, n.loud))
                }
                Sound::Stroke(word) => (CelloPreset::strokes(0.5 * (lo + hi), n.loud).iter())
                    .find(|s| s.0 == word)
                    .map(|s| s.1),
            };
            let ask = ask.ok_or_else(|| format!("\"{}\" has no {:?}", self.name, n.sound))?;
            line.push((sheet::beat(n.at), sheet::beat(n.len.max(1)), ask));
        }
        Ok(vec![self.recipe.plays(s, cello::SEED, line)?.pair()])
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, from: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        let r = root(self.recipe.range(), self.role);
        let phrase = phrase(self.role);
        let line = phrase.iter().map(|&(on, len, up, slur)| {
            let ask = CelloPreset::drawn(r + up, Bowing::Long, 0.8);
            (at(from + on), at(len), Ask { slur, ..ask })
        });
        let n = self.recipe.plays(s, cello::SEED, line.collect())?;
        route(desk, s, n.pair(), self.role, level);
        let ends = phrase.iter().map(|n| (n.0 + n.1) as usize);
        Ok(ends.max().unwrap_or(0))
    }
}

impl Entry for Own<Pad> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn says(&self) -> &'static str {
        self.says
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn shape(&self) -> &'static str {
        "pad: a voice a note, an ensemble after it"
    }
    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        self.recipe.lasts()
    }
    fn hits(&self) -> Vec<&'static str> {
        vec!["swell"]
    }
    fn ports(&self) -> &'static [PortSpec] {
        Pad::PORTS
    }
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let (n, sound) = pad::ensembled(s, self.recipe);
        write(s, n, (self.name, self.lasts()), notes, |sound| {
            plainly(&self.recipe, sound)
        })?;
        Ok(vec![sound])
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        let (p, e) = pad::ensembled(s, self.recipe);
        for up in [0.0, 3.0, 7.0, 10.0] {
            s.note(p, note(at, 30, Swell { pitch: 52.0 + up }).velocity(0.7));
        }
        route(desk, s, e, Role::Pad, level);
        Ok(30)
    }
}

impl Entry for Own<Wobble> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn says(&self) -> &'static str {
        self.says
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn shape(&self) -> &'static str {
        "wobble: one player, legato always"
    }
    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        self.recipe.lasts()
    }
    fn hits(&self) -> Vec<&'static str> {
        vec![
            "wub",
            "opening",
            "closing",
            "open",
            "shut",
            "swell",
            "two wubs",
            "speeding up",
            "slowing down",
        ]
    }
    fn ports(&self) -> &'static [PortSpec] {
        Wobble::PORTS
    }
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let n = s.add(self.recipe);
        write(s, n, (self.name, self.lasts()), notes, |sound| {
            plainly(&self.recipe, sound)
        })?;
        Ok(vec![n.pair()])
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        use dsp::wobble::Mouth;
        let w = s.add(self.recipe);
        for (from, len, pitch, mouth) in [
            (0, 8, 29.0, Mouth::TwoWubs),
            (8, 4, 29.0, Mouth::Wub),
            (12, 4, 32.0, Mouth::Opening),
            (16, 8, 27.0, Mouth::SlowToFast),
            (24, 8, 29.0, Mouth::FastToSlow),
        ] {
            s.note(w, note(at + from, len, Wub { pitch, mouth }).velocity(0.95));
        }
        route(desk, s, w.pair(), Role::Bass, level);
        Ok(32)
    }
}

impl Entry for Own<Kit> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn says(&self) -> &'static str {
        self.says
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn shape(&self) -> &'static str {
        "kit: pieces in six groups, a stereo pair each"
    }
    fn role(&self) -> Role {
        self.role
    }
    fn lasts(&self) -> bool {
        false
    }
    fn hits(&self) -> Vec<&'static str> {
        Drum::ALL.iter().map(|d| d.word()).collect()
    }
    fn ports(&self) -> &'static [PortSpec] {
        Kit::PORTS
    }
    fn play(&self, s: &mut SongBuilder, notes: &[sheet::Note]) -> Result<Vec<Pair>, String> {
        let k = s.add(self.recipe);
        write(s, k, (self.name, false), notes, |sound| match sound {
            Sound::Stroke(word) => Stroke::named(word),
            Sound::Pitch(_) => None,
        })?;
        let groups = 0..crate::instruments::storm::GROUPS as u16;
        Ok(groups.map(|g| k.channels(2 * g, 2 * g + 1)).collect())
    }
    fn tour(&self, s: &mut SongBuilder, desk: &mut Desk, at: i64) -> Result<usize, String> {
        let level = authored(self.name)?;
        let k = s.add(self.recipe);
        for bar in 0..2 {
            let b = at + 16 * bar;
            for (from, drum) in [
                (0, Drum::Kick),
                (3, Drum::Kick),
                (8, Drum::Snare),
                (10, Drum::Kick),
                (14, Drum::Ghost),
            ] {
                s.note(k, note(b + from, 1, Stroke::of(drum)).velocity(0.9));
            }
            for h in (0..16).step_by(2) {
                s.note(k, note(b + h, 1, Stroke::of(Drum::Hat)).velocity(0.6));
            }
        }
        s.note(k, note(at + 30, 2, Stroke::of(Drum::Crash)).velocity(0.9));
        for g in 0..crate::instruments::storm::GROUPS as u16 {
            let o = 2 * g;
            let level = Track::PLAIN.level + level;
            desk.track(
                s,
                k.channels(o, o + 1),
                Track {
                    level,
                    ..Track::PLAIN
                },
            );
        }
        Ok(32)
    }
}

/// Every row of every family that is a node, in the order a list shows
/// them: one line a family.
pub fn catalogue() -> Vec<Box<dyn Entry>> {
    let mut all: Vec<Box<dyn Entry>> = Vec::new();
    all.extend(rows(synth::FM_PRESETS, "FmSynth", |p| {
        (FmSynth::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(synth::WAVE_PRESETS, "WaveSynth", |p| {
        (WaveSynth::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(synth::ACID_PRESETS, "AcidSynth", |p| {
        (AcidSynth::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(band::PRESETS, "Band", |p| {
        (Band::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(eight::PRESETS, "Eights", |p| {
        (Eights::new(*p), p.name, p.says, EightPreset::KIND)
    }));
    all.extend(rows(band::SUPERSAWS, "Supersaws", |p| {
        (Supersaws::new(*p), p.name, p.says, p.kind)
    }));
    for p in cello::PRESETS {
        all.push(Box::new(Own {
            recipe: *p,
            name: p.name,
            says: p.says,
            kind: "Cello",
            role: p.kind,
        }));
    }
    all.extend(rows(blown::BRASS_PRESETS, "Brass", |p| {
        (Brass::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(blown::WOOD_PRESETS, "Woodwind", |p| {
        (Woodwind::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows([Pipes::new()], "Pipes", |p| {
        (p, p.preset.name, p.preset.says, p.preset.kind)
    }));
    all.extend(rows([PipePads::new()], "PipePads", |p| {
        (p, p.preset.name, p.preset.says, p.preset.kind)
    }));
    all.extend(rows([PipePedal::new()], "PipePedal", |p| {
        (p, p.preset.name, p.preset.says, p.preset.kind)
    }));
    all.extend(rows(sung::PRESETS, "Choirs", |p| {
        (Choirs::new(*p), p.name, p.says, p.kind())
    }));
    all.extend(rows(struck::LUTE_PRESETS, "Lutes", |p| {
        (Lutes::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(struck::STRUCK_PRESETS, "Bars", |p| {
        (Bars::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(tines::PRESETS, "Tines", |p| {
        (Tines::new(*p), p.name, p.says, p.kind)
    }));
    all.extend(rows(&played::HANDS, "Hands", |p| {
        (Hands::new(*p), p.name(), p.says(), p.kind())
    }));
    all.extend(rows([Tonewheels::new()], "Tonewheels", |t| {
        (t, Tonewheels::NAME, Tonewheels::SAYS, Tonewheels::ROLE)
    }));
    all.extend(rows(&modelled::PITCHED, "Modelled", |m| {
        let row = Modelled::new(*m);
        (row, row.name(), m.says(), m.role())
    }));
    all.extend(rows([Grand::new()], "Grand", |g| {
        let says = "a concert grand: felt hammers on long steel strings, pedal";
        (g, "grand piano", says, Role::Chords)
    }));
    all.extend(rows([Clavinet::new()], "Clavinet", |c| {
        (c, Clavinet::NAME, Clavinet::SAYS, Role::Chords)
    }));
    all.extend(rows([Harpsichord::new()], "Harpsichord", |h| {
        (h, Harpsichord::NAME, Harpsichord::SAYS, Role::Chords)
    }));
    all.extend(rows(ModelKit::all(), "ModelKit", |k| {
        (k, k.name, k.says, Role::Drums)
    }));
    all.extend(rows(gabber::PRESETS, "Gabber", |p| {
        (Gabber::new(*p), p.name, p.says, Role::Drums)
    }));
    all.extend(rows(riser::PRESETS, "Riser", |p| {
        (Riser::new(*p), p.name, p.says, Role::Colour)
    }));
    for p in guitar::PRESETS {
        all.push(Box::new(Own {
            recipe: Guitar::with(p.patch),
            name: p.name,
            says: p.says,
            kind: "Guitar",
            role: p.kind,
        }));
    }
    for p in pad::PRESETS {
        all.push(Box::new(Own {
            recipe: Pad::of(*p),
            name: p.name,
            says: p.says,
            kind: "Pad",
            role: Role::Pad,
        }));
    }
    for p in wobble::PRESETS {
        all.push(Box::new(Own {
            recipe: Wobble::new(*p),
            name: p.name,
            says: p.says,
            kind: "Wobble",
            role: Role::Bass,
        }));
    }
    for p in kit::PRESETS {
        all.push(Box::new(Own {
            recipe: Kit::new(*p),
            name: p.name,
            says: p.says,
            kind: "Kit",
            role: Role::Drums,
        }));
    }
    all
}

/// The row called `name`, if any.
pub fn named(name: &str) -> Option<Box<dyn Entry>> {
    catalogue().into_iter().find(|e| e.name() == name)
}

/// A port's line in a list: its name, unit, range, default, rate, scope
/// and roles.
pub fn describe(p: &PortSpec) -> String {
    let roles: Vec<String> = p.roles.iter().map(|r| format!("{r:?}")).collect();
    format!(
        "{} ({}) {}..{} = {}{} {:?} {:?} [{}]",
        p.name,
        p.unit,
        p.lo,
        p.hi,
        p.default,
        if p.dry_default.to_bits() == p.default.to_bits() {
            String::new()
        } else {
            format!(" (dry {})", p.dry_default)
        },
        p.rate,
        p.scope,
        roles.join(", ")
    )
}
