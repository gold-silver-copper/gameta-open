//! Instrument catalogue and zero-allocation `crate::song::Node` voice runner backed by
//! [`crate::instruments::node`].

use crate::instruments::node::{
    AcidSynth, Band, BandPreset, Bars, Blow, Brass, BrassPreset, Cello, CelloPreset, ChoirPreset,
    Choirs, Drawn, FmSynth, Harpsichord, Key, Keyed, Kit, KitPreset, LutePreset, Lutes, ModelKit,
    Modelled, Pad, PadPreset, PipePedal, Pipes, Plucked, Sounded, Stroke as KitStroke, Struck,
    StruckPreset, Sung, Swell, SynthPreset, Tines, TinesPreset, Tone, WaveSynth, WoodPreset,
    Woodwind, band, blown, cello, kit, modelled, pad, struck, sung, synth, tines,
};
use crate::instruments::rack::{fm::Fm, patch::Acid as AcidPatch, wavetable::Wave};
use crate::instruments::{KIT_PIECES, Model};
use crate::song::{
    Context, EngineFrame, Event, HitRef, Kind, Node, NodeId, Occurrence, Plain, PortSpec, Prepare,
    Q, Run, Value, What,
};
use dsp::SR;
use std::any::Any;

/// What a note asks an instrument to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// A pitched note, MIDI note number (69.0 = A440; fractions bend).
    Pitch(f32),
    /// A kit drum piece, index into [`crate::instruments::KIT_PIECES`].
    Drum(u8),
    /// A modelled instrument's stroke index (0 is the plain strike).
    Stroke(u8),
}

/// Resolves a drum word ("k", "s", "h", "o", "cr", "rd", "t1"...) to a [`Sound`].
pub fn drum(word: &str) -> Option<Sound> {
    let idx = KIT_PIECES.iter().position(|(w, _)| *w == word)?;
    u8::try_from(idx).ok().map(Sound::Drum)
}

/// A real-time stereo instrument voice driven by [`crate::score::seq::Seq`].
pub trait Voice: Send {
    /// Starts `sound` at `loud` (0..1), lasting `frames` samples.
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64);
    /// Adds its next interleaved stereo samples into `out`.
    fn render(&mut self, out: &mut [f32]);
    /// Silences all sounding voices immediately.
    fn hush(&mut self);
    /// Whether notes sustain for their written duration (pads, strings, winds,
    /// brass, organs, choirs) so seeking mid-note re-triggers the remainder.
    fn holds(&self) -> bool {
        false
    }
}

/// An instrument a score names: its place in [`ROWS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Instrument(usize);

/// An instrument's names (its own first, any case), whether it holds its notes,
/// and what sounds it.
struct Row(&'static [&'static str], bool, Recipe);

const HOLDS: bool = true;
const STRIKES: bool = false;

/// Every instrument a score can name.
#[rustfmt::skip]
static ROWS: [Row; 77] = {
    use Recipe as R;
    [
        Row(&["warm pad", "pad"], HOLDS, R::Pad(pad::WARM, "warm pad")),
        Row(&["dark pad", "dark pads"], HOLDS, R::Pad(pad::DARK, "dark pad")),
        Row(&["glass pad", "air pads"], HOLDS, R::Pad(pad::AIR_PADS, "air pads")),
        Row(&["strings", "violin", "viola", "cello", "double bass"], HOLDS, R::Wave(synth::STRINGS, 16)),
        Row(&["fiddle"], HOLDS, R::Bowed(cello::FIDDLE)),
        Row(&["brass"], HOLDS, R::Brass(blown::TRUMPET)),
        Row(&["horn"], HOLDS, R::Brass(blown::HORN)),
        Row(&["flute"], HOLDS, R::Wood(blown::FLUTE)),
        Row(&["bansuri"], HOLDS, R::Wood(blown::BANSURI)),
        Row(&["ney"], HOLDS, R::Wood(blown::NEY)),
        Row(&["oboe", "reed"], HOLDS, R::Wood(blown::OBOE)),
        Row(&["organ", "struck organ"], HOLDS, R::Pipes),
        Row(&["organ pedal"], HOLDS, R::PipePedal),
        Row(&["choir", "choir pads"], HOLDS, R::Choir(sung::CHOIR)),
        Row(&["dark choir"], HOLDS, R::Choir(sung::DARK_CHOIR)),
        Row(&["chant"], HOLDS, R::Choir(sung::CHANT)),
        Row(&["harpsichord", "harpsichord keys"], STRIKES, R::Harpsichord),
        Row(&["epiano"], STRIKES, R::Tines(tines::EPIANO)),
        Row(&["music box"], STRIKES, R::Bars(struck::MUSIC_BOX, 16)),
        Row(&["clean keys", "keys"], STRIKES, R::Tines(tines::CLEAN_KEYS)),
        Row(&["glass", "struck glass"], STRIKES, R::Wave(synth::GLASS, 16)),
        Row(&["marimba", "struck marimba"], STRIKES, R::Bars(struck::MARIMBA, 16)),
        Row(&["vibes"], STRIKES, R::Bars(struck::VIBES, 16)),
        Row(&["balafon"], STRIKES, R::Bars(struck::BALAFON, 16)),
        Row(&["saron", "struck saron"], STRIKES, R::Bars(struck::SARON, 16)),
        Row(&["bonang", "struck bonang"], STRIKES, R::Bars(struck::BONANG, 16)),
        Row(&["kenong"], STRIKES, R::Bars(struck::KENONG, 12)),
        Row(&["kempul"], STRIKES, R::Bars(struck::KEMPUL, 12)),
        Row(&["gong", "struck gong"], STRIKES, R::Bars(struck::GONG, 8)),
        Row(&["bell"], STRIKES, R::Bars(struck::BELL, 12)),
        Row(&["tubular bells"], STRIKES, R::Bars(struck::TUBULAR_BELLS, 12)),
        Row(&["steel pan"], STRIKES, R::Bars(struck::STEEL_PAN, 16)),
        Row(&["temple bell"], STRIKES, R::Bars(struck::TEMPLE_BELL, 12)),
        Row(&["bowl"], STRIKES, R::Bars(struck::BOWL, 12)),
        Row(&["timpani"], STRIKES, R::Model(Model::Timpani)),
        Row(&["oud"], STRIKES, R::Lute(struck::OUD, 12)),
        Row(&["kanun"], STRIKES, R::Lute(struck::KANUN, 16)),
        Row(&["kora"], STRIKES, R::Lute(struck::KORA, 21)),
        Row(&["koto"], STRIKES, R::Lute(struck::KOTO, 13)),
        Row(&["sitar"], STRIKES, R::Fm(synth::SITAR, 12)),
        Row(&["tanpura"], HOLDS, R::Fm(synth::TANPURA, 8)),
        Row(&["harmonica"], HOLDS, R::Fm(synth::HARMONICA, 8)),
        Row(&["upright", "upright bass"], STRIKES, R::Fm(synth::UPRIGHT, 8)),
        Row(&["bass"], STRIKES, R::Fm(synth::BASS, 8)),
        Row(&["subbass", "808 bass"], HOLDS, R::Wave(synth::SUBBASS, 8)),
        Row(&["tumbao bass"], STRIKES, R::Model(Model::Bass)),
        Row(&["sub"], HOLDS, R::Wave(synth::SUB, 8)),
        Row(&["acid"], STRIKES, R::Acid(synth::ACID)),
        Row(&["reese bass", "reese"], HOLDS, R::Band(band::REESE, 8)),
        Row(&["saw lead", "lead", "synth lead"], STRIKES, R::Band(band::SAW_LEAD, 12)),
        Row(&["square lead"], STRIKES, R::Band(band::SQUARE_LEAD, 8)),
        Row(&["pluck", "saw pluck"], STRIKES, R::Fm(synth::PLUCK, 12)),
        Row(&["stab"], STRIKES, R::Model(Model::Stab)),
        Row(&["stage kit", "drums", "kit", "storm kit"], STRIKES, R::Kit(kit::STAGE)),
        Row(&["tight kit"], STRIKES, R::Kit(kit::TIGHT)),
        Row(&["bodhran"], STRIKES, R::Model(Model::Bodhran)),
        Row(&["clave"], STRIKES, R::Model(Model::Clave)),
        Row(&["kethuk"], STRIKES, R::Model(Model::Kethuk)),
        Row(&["gankogui"], STRIKES, R::Model(Model::Gankogui)),
        Row(&["axatse"], STRIKES, R::Model(Model::Axatse)),
        Row(&["kagan"], STRIKES, R::Model(Model::Kagan)),
        Row(&["kidi"], STRIKES, R::Model(Model::Kidi)),
        Row(&["sogo"], STRIKES, R::Model(Model::Sogo)),
        Row(&["atsimevu"], STRIKES, R::Model(Model::Atsimevu)),
        Row(&["kick"], STRIKES, R::Model(Model::Kick)),
        Row(&["clap"], STRIKES, R::Model(Model::Clap)),
        Row(&["hat"], STRIKES, R::Model(Model::Hat)),
        Row(&["open hat"], STRIKES, R::Model(Model::OpenHat)),
        Row(&["tapan"], STRIKES, R::Model(Model::Tapan)),
        Row(&["darbuka", "struck darbuka"], STRIKES, R::Model(Model::Darbuka)),
        Row(&["cajon"], STRIKES, R::Model(Model::Cajon)),
        Row(&["surdo"], STRIKES, R::Model(Model::Surdo)),
        Row(&["caixa"], STRIKES, R::Model(Model::Caixa)),
        Row(&["tamborim"], STRIKES, R::Model(Model::Tamborim)),
        Row(&["chocalho"], STRIKES, R::Model(Model::Chocalho)),
        Row(&["woodblock"], STRIKES, R::Model(Model::Woodblock)),
        Row(&["mokugyo"], STRIKES, R::Model(Model::Mokugyo)),
    ]
};

impl Instrument {
    /// The instrument called `name`.
    pub fn named(name: &str) -> Option<Instrument> {
        let is = |n: &&str| n.eq_ignore_ascii_case(name.trim());
        ROWS.iter()
            .position(|row| row.0.iter().any(is))
            .map(Instrument)
    }

    fn row(self) -> &'static Row {
        ROWS.get(self.0).unwrap_or(&ROWS[0])
    }

    /// Its own name.
    pub fn name(self) -> &'static str {
        self.row().0.first().copied().unwrap_or("")
    }

    /// The place of a stroke or piece word among this instrument's.
    pub fn drum(self, word: &str) -> Option<u8> {
        let is = |w: &str| w.eq_ignore_ascii_case(word);
        let place = match self.row().2 {
            Recipe::Kit(_) => KIT_PIECES.iter().position(|(w, name)| is(w) || is(name)),
            Recipe::Model(m) => (0..m.stroke_count()).position(|i| is(m.stroke_word(i as u8))),
            Recipe::Bars(..) => is("hit").then_some(0),
            _ => None,
        };
        u8::try_from(place?).ok()
    }

    /// Builds a real-time [`Voice`] backed by gameta's `audio/instruments/src/node`.
    ///
    /// Between nonempty stereo pulls the first 32 valid strikes are queued.
    /// Expired gates don't count toward the 64 concurrent gates. If full,
    /// close the oldest remaining gates to admit new strikes. At each frame
    /// all releases run in occurrence order before any new attacks.
    /// The instrument itself can have fewer voices and its own stealing rules.
    pub fn voice(self) -> Box<dyn Voice> {
        Box::new(NodeVoice::new(self))
    }
}

/// The node an [`Instrument`] sounds through: a family's preset, with the
/// voices it keeps where the family varies them.
#[derive(Clone, Copy)]
enum Recipe {
    /// A pad, and the level row it reads (not always its preset's name).
    Pad(PadPreset, &'static str),
    Wave(SynthPreset<Wave>, usize),
    Fm(SynthPreset<Fm>, usize),
    Acid(SynthPreset<AcidPatch>),
    Band(BandPreset, usize),
    Bowed(CelloPreset),
    Brass(BrassPreset),
    Wood(WoodPreset),
    Pipes,
    PipePedal,
    Choir(ChoirPreset),
    Harpsichord,
    Tines(TinesPreset),
    Bars(StruckPreset, usize),
    Lute(LutePreset, usize),
    Kit(KitPreset),
    /// A model: a pitched one is a row of [`Modelled`], the rest kits.
    Model(Model),
}

impl Recipe {
    fn build(self) -> BuiltNode {
        match self {
            Recipe::Pad(p, level) => make_node(Pad::of(p), 16, Adapter::Swell, level_gain(level)),
            Recipe::Wave(p, n) => {
                make_node(WaveSynth::new(p), n, Adapter::Tone, level_gain(p.name))
            }
            Recipe::Fm(p, n) => make_node(FmSynth::new(p), n, Adapter::Tone, level_gain(p.name)),
            Recipe::Acid(p) => make_node(AcidSynth::new(p), 8, Adapter::Tone, level_gain(p.name)),
            Recipe::Band(p, n) => make_node(Band::new(p), n, Adapter::Tone, level_gain(p.name)),
            Recipe::Bowed(p) => make_node(Cello::new(p), 8, Adapter::Bow, level_gain(p.name)),
            Recipe::Brass(p) => make_node(Brass::new(p), 8, Adapter::Brass, level_gain(p.name)),
            Recipe::Wood(p) => make_node(Woodwind::new(p), 8, Adapter::Wind, level_gain(p.name)),
            Recipe::Pipes => make_node(Pipes::new(), 12, Adapter::Key, level_gain("organ")),
            Recipe::PipePedal => {
                make_node(PipePedal::new(), 8, Adapter::Key, level_gain("organ pedal"))
            }
            Recipe::Choir(p) => make_node(Choirs::new(p), 12, Adapter::Sung, level_gain(p.name)),
            Recipe::Harpsichord => make_node(
                Harpsichord::new(),
                16,
                Adapter::Keyed,
                level_gain("harpsichord"),
            ),
            Recipe::Tines(p) => make_node(Tines::new(p), 16, Adapter::Keyed, level_gain(p.name)),
            Recipe::Bars(p, n) => make_node(Bars::new(p), n, Adapter::Struck, level_gain(p.name)),
            Recipe::Lute(p, n) => make_node(Lutes::new(p), n, Adapter::Plucked, level_gain(p.name)),
            Recipe::Kit(p) => make_node(Kit::new(p), 16, Adapter::Kit, 1.0),
            Recipe::Model(m) if modelled::PITCHED.contains(&m) => {
                let row = Modelled::new(m);
                make_node(row, 12, Adapter::Sounded, level_gain(row.name()))
            }
            Recipe::Model(m) => {
                let kit_node = ModelKit::new(m);
                let pieces = u8::try_from(m.stroke_count().max(1)).unwrap_or(1);
                let g = level_gain(kit_node.name);
                make_node(kit_node, 16, Adapter::Piece { pieces }, g)
            }
        }
    }
}
/// Typed hit payload stored inline so audio rendering never allocates.
#[derive(Clone, Copy)]
enum HitPayload {
    Tone(Tone),
    Bow(Drawn),
    Brass(Blow<dsp::Breath>),
    Wind(Blow<dsp::Blowing>),
    Sung(Sung),
    Plucked(Plucked),
    Struck(Struck),
    Swell(Swell),
    Kit(KitStroke),
    Key(Key),
    Keyed(Keyed),
    Sounded(Sounded),
    Piece(crate::instruments::node::Piece),
}

impl HitPayload {
    fn as_any(&self) -> &(dyn Any + Send + Sync) {
        match self {
            HitPayload::Tone(h) => h,
            HitPayload::Bow(h) => h,
            HitPayload::Brass(h) => h,
            HitPayload::Wind(h) => h,
            HitPayload::Sung(h) => h,
            HitPayload::Plucked(h) => h,
            HitPayload::Struck(h) => h,
            HitPayload::Swell(h) => h,
            HitPayload::Kit(h) => h,
            HitPayload::Key(h) => h,
            HitPayload::Keyed(h) => h,
            HitPayload::Sounded(h) => h,
            HitPayload::Piece(h) => h,
        }
    }
}

#[derive(Clone, Copy)]
enum Adapter {
    Tone,
    Bow,
    Brass,
    Wind,
    Sung,
    Plucked,
    Struck,
    Swell,
    Kit,
    Key,
    Keyed,
    Sounded,
    Piece { pieces: u8 },
}

fn fold_pitch(mut p: f32, range: Option<(f32, f32)>) -> f32 {
    if !p.is_finite() {
        p = 60.0;
    }
    let Some((lo, hi)) = range else {
        return p.clamp(12.0, 120.0);
    };
    if hi < lo {
        return p.clamp(12.0, 120.0);
    }
    while p < lo {
        p += 12.0;
    }
    while p > hi {
        p -= 12.0;
    }
    p.clamp(lo, hi)
}

impl Adapter {
    fn is_pitched(self) -> bool {
        !matches!(self, Adapter::Kit | Adapter::Piece { .. })
    }

    fn make_hit(self, sound: Sound, range: Option<(f32, f32)>) -> Option<HitPayload> {
        let raw_pitch = match sound {
            Sound::Pitch(p) => p,
            Sound::Stroke(s) => 48.0 + f32::from(s),
            Sound::Drum(d) => 36.0 + f32::from(d),
        };
        let pitch = fold_pitch(raw_pitch, range);
        let payload = match self {
            Adapter::Tone => HitPayload::Tone(Tone::at(pitch)),
            Adapter::Bow => HitPayload::Bow(Drawn::at(pitch)),
            Adapter::Brass => HitPayload::Brass(Blow {
                pitch,
                breath: dsp::Breath::Long,
            }),
            Adapter::Wind => HitPayload::Wind(Blow {
                pitch,
                breath: dsp::Blowing::Long,
            }),
            Adapter::Sung => HitPayload::Sung(Sung::at(pitch)),
            Adapter::Plucked => HitPayload::Plucked(Plucked {
                pitch,
                pluck: dsp::Pluck::Note,
            }),
            Adapter::Struck => HitPayload::Struck(Struck {
                pitch,
                stroke: dsp::Stroke::Note,
            }),
            Adapter::Swell => HitPayload::Swell(Swell { pitch }),
            Adapter::Kit => {
                let piece = match sound {
                    Sound::Drum(i) | Sound::Stroke(i) => usize::from(i),
                    Sound::Pitch(_) => 0,
                };
                HitPayload::Kit(KitStroke::named(KIT_PIECES.get(piece)?.0)?)
            }
            Adapter::Key => HitPayload::Key(Key::at(pitch)),
            Adapter::Keyed => HitPayload::Keyed(Keyed {
                pitch,
                touch: dsp::Keystroke::Note,
            }),
            Adapter::Sounded => {
                let (p, stroke) = match sound {
                    Sound::Pitch(p) => (fold_pitch(p, range), 0),
                    Sound::Stroke(s) => (fold_pitch(48.0, range), s),
                    Sound::Drum(d) => (fold_pitch(48.0, range), d),
                };
                HitPayload::Sounded(Sounded { pitch: p, stroke })
            }
            Adapter::Piece { pieces } => {
                let count = pieces.max(1);
                let piece = match sound {
                    Sound::Stroke(s) => s % count,
                    Sound::Drum(d) => d % count,
                    Sound::Pitch(p) => (p.max(0.0) as u8) % count,
                };
                HitPayload::Piece(crate::instruments::node::Piece { piece, tune: 0.0 })
            }
        };
        Some(payload)
    }
}

const MAX_PENDING: usize = 32;
const MAX_ACTIVE: usize = 64;
const MAX_OUTS: usize = 12;

struct Release {
    occ: Occurrence,
    remaining: u64,
}

struct SliceContext {
    ports: &'static [PortSpec],
    hits: Vec<HitPayload>,
}

impl Context for SliceContext {
    fn value(&self, port: u16) -> Option<Value<'_>> {
        self.ports
            .get(usize::from(port))
            .map(|spec| Value::One(Plain::Static(spec.default)))
    }

    fn note_value(&self, _occ: Occurrence, port: u16) -> Option<Value<'_>> {
        self.ports
            .get(usize::from(port))
            .map(|spec| Value::One(Plain::Static(spec.default)))
    }

    fn note_overrides(&self, _occ: Occurrence, _port: u16) -> bool {
        false
    }

    fn hit(&self, hit: HitRef) -> Option<&(dyn Any + Send + Sync)> {
        let idx = match hit {
            HitRef::Written(i) | HitRef::Injected(i) => i as usize,
        };
        self.hits.get(idx).map(HitPayload::as_any)
    }
}

/// Zero-allocation wrapper driving any `crate::instruments::node` [`crate::song::Node`].
struct NodeVoice {
    node: Box<dyn Node>,
    adapter: Adapter,
    ctx: SliceContext,
    range: Option<(f32, f32)>,
    audio_out: usize,
    gain: f32,
    holds: bool,
    frame: u64,
    next_occ: u64,
    releases: Vec<Release>,
    events: Vec<Event>,
    outs: [[f32; Q]; MAX_OUTS],
}

fn prep(pool: usize) -> Prepare {
    Prepare {
        rate: SR as u32,
        pool,
    }
}

struct BuiltNode {
    node: Box<dyn Node>,
    audio_out: usize,
    adapter: Adapter,
    ports: &'static [PortSpec],
    range: Option<(f32, f32)>,
    gain: f32,
}

fn make_node<K: Kind>(recipe: K, pool: usize, adapter: Adapter, gain: f32) -> BuiltNode {
    let shape = recipe.shape();
    let audio_out = usize::from(shape.audio_out).clamp(1, MAX_OUTS);
    let mut lo = None;
    let mut hi = None;
    if adapter.is_pitched() {
        for midi in 0u8..=127 {
            let p = f32::from(midi);
            if let Some(payload) = adapter.make_hit(Sound::Pitch(p), None)
                && let Some(hit) = payload.as_any().downcast_ref::<K::Hit>()
                && K::playable(hit)
                && recipe.plays(hit)
            {
                if lo.is_none() {
                    lo = Some(p);
                }
                hi = Some(p);
            }
        }
    }
    BuiltNode {
        node: recipe.make(prep(pool)),
        audio_out,
        adapter,
        ports: K::PORTS,
        range: lo.zip(hi),
        gain,
    }
}

fn level_gain(name: &str) -> f32 {
    let db = crate::instruments::node::levels::of(name).unwrap_or(0.0);
    // Keep catalogue levels reasonable inside composed scores.
    10.0f32.powf((db.clamp(-12.0, 12.0)) / 20.0)
}

impl NodeVoice {
    fn new(inst: Instrument) -> NodeVoice {
        let Row(_, holds, recipe) = inst.row();
        let BuiltNode {
            node,
            audio_out,
            adapter,
            ports,
            range,
            gain,
        } = recipe.build();
        NodeVoice {
            node,
            adapter,
            ctx: SliceContext {
                ports,
                hits: Vec::with_capacity(MAX_PENDING),
            },
            range,
            audio_out,
            gain,
            holds: *holds,
            frame: 0,
            next_occ: 1,
            // At most one On and one release per pending hit, plus one
            // release per carried note. Even if all fire, no Vec can grow.
            releases: Vec::with_capacity(MAX_ACTIVE + MAX_PENDING),
            events: Vec::with_capacity(MAX_ACTIVE + 2 * MAX_PENDING),
            outs: [[0.0; Q]; MAX_OUTS],
        }
    }
}

impl Voice for NodeVoice {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        let i = self.ctx.hits.len();
        if i >= MAX_PENDING {
            return;
        }
        let Some(hit) = self.adapter.make_hit(sound, self.range) else {
            return;
        };
        let loud = if loud.is_finite() {
            loud.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let occ = Occurrence(self.next_occ);
        self.next_occ = self.next_occ.saturating_add(1);
        let span = frames.max(1);
        self.ctx.hits.push(hit);
        self.events.push(Event {
            node: NodeId(1),
            at: 0,
            occ,
            what: What::On {
                hit: HitRef::Written(i as u32),
                velocity: loud,
                elapsed: 0,
                span,
            },
        });
        self.releases.push(Release {
            occ,
            remaining: span,
        });
    }

    fn render(&mut self, out: &mut [f32]) {
        let total_frames = out.len() / 2;
        let mut done = 0usize;
        while done < total_frames {
            let chunk = (total_frames - done).min(Q);
            // Enforce polyphony at the strike, not the end of this arbitrary
            // chunk. Natural Offs at zero free their slots first; steal the
            // oldest still sounding notes in admission order, never orphan them.
            let mut steals = if self.releases.len() > MAX_ACTIVE {
                self.releases
                    .iter()
                    .filter(|r| r.remaining != 0)
                    .count()
                    .saturating_sub(MAX_ACTIVE)
            } else {
                0
            };
            // New and carried notes share the same half-open interval.
            // Exactly `chunk` frames left means Off at zero next time.
            self.releases.retain_mut(|release| {
                if steals > 0 && release.remaining != 0 {
                    steals -= 1;
                    release.remaining = 0;
                }
                if release.remaining >= chunk as u64 {
                    release.remaining -= chunk as u64;
                    return true;
                }
                self.events.push(Event {
                    node: NodeId(1),
                    at: release.remaining as u32,
                    occ: release.occ,
                    what: What::Off,
                });
                false
            });
            self.events
                .sort_unstable_by_key(|e| (e.at, matches!(e.what, What::On { .. }), e.occ));

            // Zero output channels before running the node.
            for ch in self.outs.iter_mut().take(self.audio_out) {
                if let Some(s) = ch.get_mut(..chunk) {
                    s.fill(0.0);
                }
            }

            if let Some(outs_slice) = self.outs.get_mut(..self.audio_out) {
                let mut run = Run::new(
                    EngineFrame(self.frame),
                    0,
                    chunk,
                    &self.events,
                    &[],
                    outs_slice,
                    self.audio_out,
                    &self.ctx,
                );
                let _ = self.node.run(&mut run);
            }

            let pairs = (self.audio_out / 2).max(1);
            let gain = self.gain;
            if let Some(dst) = out.get_mut(done * 2..(done + chunk) * 2) {
                for (i, [dl, dr]) in dst.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let (mut l, mut r) = (0.0f32, 0.0f32);
                    if self.audio_out == 1 {
                        let s = self
                            .outs
                            .first()
                            .and_then(|c| c.get(i))
                            .copied()
                            .unwrap_or(0.0);
                        l = s;
                        r = s;
                    } else {
                        for g in 0..pairs {
                            l += self
                                .outs
                                .get(g * 2)
                                .and_then(|c| c.get(i))
                                .copied()
                                .unwrap_or(0.0);
                            r += self
                                .outs
                                .get(g * 2 + 1)
                                .and_then(|c| c.get(i))
                                .copied()
                                .unwrap_or(0.0);
                        }
                    }
                    *dl += l * gain;
                    *dr += r * gain;
                }
            }

            self.events.clear();
            self.ctx.hits.clear();
            self.frame = self.frame.saturating_add(chunk as u64);
            done += chunk;
        }
    }

    fn hush(&mut self) {
        self.events.clear();
        self.ctx.hits.clear();
        self.releases.clear();
        self.node.reset();
    }

    fn holds(&self) -> bool {
        self.holds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Absolute frame, occurrence, and (gate, pitch, velocity) or None for Off.
    // Consume a trace at the Node boundary; hush checks for missing events.
    type Edge = (u64, u64, Option<(u64, f32, f32)>);

    fn on(span: u64) -> Option<(u64, f32, f32)> {
        Some((span, 60.0, 0.8))
    }

    struct Check(std::collections::VecDeque<Edge>);

    impl Node for Check {
        fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
            for event in cx.events() {
                assert!((event.at as usize) < cx.frames());
                let attack = match event.what {
                    What::On {
                        hit,
                        span,
                        velocity,
                        ..
                    } => {
                        let payload = cx.hit::<Swell>(hit);
                        assert!(payload.is_some());
                        payload.map(|p| (span, p.pitch, velocity))
                    }
                    What::Off => None,
                    What::Onset { .. } => panic!("unexpected onset"),
                };
                let frame = cx.now().0 + u64::from(event.at);
                assert_eq!(self.0.pop_front(), Some((frame, event.occ.0, attack)));
            }
            crate::song::Activity::Advance
        }

        fn reset(&mut self) {
            assert!(self.0.is_empty(), "missing events: {:?}", self.0);
        }
    }

    fn checking(edges: impl IntoIterator<Item = Edge>) -> NodeVoice {
        let mut voice = NodeVoice::new(Instrument::default());
        voice.node = Box::new(Check(edges.into_iter().collect()));
        voice
    }

    #[test]
    fn release_frame_is_independent_of_render_partitions() {
        for duration in 0..=2 * Q as u64 + 1 {
            let span = duration.max(1);
            for block in [1, Q - 1, Q, 3 * Q] {
                let mut v = checking([(0, 1, on(span)), (span, 1, None)]);
                v.strike(Sound::Pitch(60.0), 0.8, duration);
                v.render(&mut []);
                for out in [0.0; 6 * Q].chunks_mut(2 * block) {
                    v.render(out);
                }
                v.hush();
            }
        }
    }

    #[test]
    fn an_off_before_a_chord_does_not_reassign_its_hits() {
        let mut v = checking([
            (0, 1, on(1)),
            (1, 1, None),
            (1, 2, Some((3, 62.0, 0.25))),
            (1, 3, Some((1, 67.0, 0.75))),
            (2, 3, None),
            (4, 2, None),
        ]);
        v.strike(Sound::Pitch(60.0), 0.8, 1);
        v.render(&mut [0.0; 2]);
        v.strike(Sound::Pitch(62.0), 0.25, 3);
        v.strike(Sound::Pitch(67.0), 0.75, 1);
        v.render(&mut [0.0; 8]);
        v.hush();
    }

    #[test]
    fn full_chunk_of_old_offs_new_ons_and_new_offs_never_grows_buffers() {
        // Two batches fill the 64 slots, all due when batch three arrives.
        let mut edges = Vec::new();
        edges.extend((1..=32).map(|id| (0, id, on(2))));
        edges.extend((33..=64).map(|id| (1, id, on(1))));
        edges.extend((1..=64).map(|id| (2, id, None)));
        edges.extend((65..=96).map(|id| (2, id, on(1))));
        edges.extend((65..=96).map(|id| (3, id, None)));
        let mut v = checking(edges);
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for (span, frames) in [(2, 1), (1, 1), (1, Q)] {
                for _ in 0..33 {
                    v.strike(Sound::Pitch(60.0), 0.8, span);
                }
                v.render(&mut [0.0; 2 * Q][..2 * frames]);
            }
            v.hush();
        });
        assert_eq!(assert_no_alloc::violation_count(), before);
    }

    #[test]
    fn overflow_releases_only_the_oldest_excess_after_natural_offs() {
        // #2 expires at the strike; only #1 needs stealing. The other
        // carried notes end one frame later, even in a single large render.
        for block in [1, Q] {
            let mut edges = Vec::new();
            edges.extend((1..=32).map(|id| (0, id, on(if id == 2 { 2 } else { 3 }))));
            edges.extend((33..=64).map(|id| (1, id, on(2))));
            edges.extend([(2, 1, None), (2, 2, None), (2, 65, on(1)), (2, 66, on(1))]);
            edges.extend((3..=66).map(|id| (3, id, None)));
            let mut v = checking(edges);
            for id in 1..=32 {
                v.strike(Sound::Pitch(60.0), 0.8, if id == 2 { 2 } else { 3 });
            }
            v.render(&mut [0.0; 2]);
            for _ in 0..32 {
                v.strike(Sound::Pitch(60.0), 0.8, 2);
            }
            v.render(&mut [0.0; 2]);
            for _ in 0..2 {
                v.strike(Sound::Pitch(60.0), 0.8, 1);
            }
            for out in [0.0; 2 * Q].chunks_mut(2 * block) {
                v.render(out);
            }
            v.hush();
        }
    }

    #[test]
    fn physical_instruments_and_out_of_range_pitches_sound_audibly() {
        let cases = [
            ("organ", Sound::Pitch(48.0)),
            ("organ pedal", Sound::Pitch(36.0)),
            ("horn", Sound::Pitch(55.0)),
            ("brass", Sound::Pitch(62.0)),
            ("flute", Sound::Pitch(72.0)),
            ("ney", Sound::Pitch(64.0)),
            ("choir", Sound::Pitch(88.0)),
            ("strings", Sound::Pitch(60.0)),
            ("glass", Sound::Pitch(72.0)),
            ("bowl", Sound::Pitch(38.0)),
            ("kempul", Sound::Pitch(35.0)),
            ("gong", Sound::Pitch(60.0)),
            ("temple bell", Sound::Pitch(80.0)),
            ("music box", Sound::Pitch(72.0)),
            ("bodhran", Sound::Drum(0)),
        ];
        for (inst, sound) in cases {
            let mut v = Instrument::named(inst).unwrap().voice();
            v.strike(sound, 0.85, (SR * 0.5) as u64);
            let mut buf = vec![0.0f32; (SR as usize) * 2];
            v.render(&mut buf);
            assert!(buf.iter().all(|x| x.is_finite()), "{inst:?} non-finite");
            let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01, "{inst:?} ({sound:?}) too quiet: peak={peak}");
        }
    }
}
