//! Instrument catalogue and zero-allocation `crate::song::Node` voice runner backed by
//! gameta's latest `audio/instruments/src/node`.

use dsp::SR;
use crate::instruments::node::{
    AcidSynth, Band, Bars, Blow, Bow, Brass, Choirs, FmSynth, Grand, Guitar, Key, Keyed, Kit,
    Lutes, Machine, ModelKit, Modelled, Pad, Pick, PipePads, PipePedal, Pipes, Plucked, Sounded,
    Strings, Stroke as KitStroke, Struck, Sung, Supersaws, Swell, Tone, WaveSynth, Woodwind, Word,
    band, blown, bowed, guitar, kit, machine, organ, pad, struck, sung, synth,
};
use crate::instruments::{KIT_PIECES, Model};
use crate::song::{
    Context, EngineFrame, Event, HitRef, Kind, Node, NodeId, Occurrence, Plain, PortSpec, Prepare,
    Q, Run, Value, What,
};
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

/// Every built-in instrument available to composed scores, mapped directly to
/// gameta's `audio/instruments/src/node`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Instrument {
    #[default]
    Pad,
    WarmPad,
    DarkPad,
    GlassPad,
    Strings,
    Fiddle,
    Brass,
    Horn,
    Flute,
    Bansuri,
    Ney,
    Gaida,
    Reed,
    Organ,
    ChurchOrgan,
    OrganPedal,
    Choir,
    DarkChoir,
    Chant,
    Piano,
    Harpsichord,
    CourtHarpsichord,
    Epiano,
    MusicBox,
    Keys,
    Glass,
    Marimba,
    SoftMarimba,
    Vibes,
    Balafon,
    Saron,
    BrightSaron,
    Bonang,
    BrightBonang,
    Kenong,
    Kempul,
    Gong,
    BigGong,
    Bell,
    TempleBell,
    Bowl,
    Timpani,
    Oud,
    Kanun,
    Tres,
    Tambura,
    Sitar,
    RingSitar,
    Tanpura,
    DroneTanpura,
    Harmonica,
    Upright,
    Bass,
    SubBass,
    Sub,
    SineSub,
    SynthBass,
    BassGuitar,
    Acid,
    AcidLine,
    Reese,
    Lead,
    Mono,
    Pluck,
    Stab,
    Guitar,
    Riff,
    Thall,
    Clean,
    LeadGuitar,
    Tremolo,
    Drums,
    Kit,
    TightKit,
    Bodhran,
    Conga,
    Bongo,
    Cowbell,
    Clave,
    Guiro,
    Tabla,
    Kethuk,
    Kendang,
    Gankogui,
    Axatse,
    Kagan,
    Kidi,
    Sogo,
    Atsimevu,
    Kick,
    Clap,
    Hat,
    OpenHat,
    Tapan,
    Darbuka,
    Cajon,
    Palmas,
    Surdo,
    Caixa,
    Tamborim,
    Agogo,
    Chocalho,
    Repinique,
    Woodblock,
    Mokugyo,
    Model(Model),
}

impl Instrument {
    /// Looks up an instrument by human-readable name.
    pub fn named(name: &str) -> Option<Instrument> {
        let lower = name.trim().to_ascii_lowercase();
        let inst = match lower.as_str() {
            "pad" | "warm pad" | "warmpad" | "pads" => Instrument::WarmPad,
            "dark pad" | "darkpad" | "dark pads" => Instrument::DarkPad,
            "glass pad" | "glasspad" | "air pads" => Instrument::GlassPad,
            "strings" | "violin" | "viola" | "cello" | "double bass" => Instrument::Strings,
            "fiddle" => Instrument::Fiddle,
            "brass" | "trumpet" | "trombone" | "tuba" => Instrument::Brass,
            "horn" | "french horn" => Instrument::Horn,
            "flute" => Instrument::Flute,
            "bansuri" => Instrument::Bansuri,
            "ney" => Instrument::Ney,
            "gaida" => Instrument::Gaida,
            "reed" | "oboe" | "clarinet" => Instrument::Reed,
            "organ" | "church organ" | "pipe organ" | "struck organ" => Instrument::ChurchOrgan,
            "organ pedal" => Instrument::OrganPedal,
            "choir" | "choir pads" => Instrument::Choir,
            "dark choir" => Instrument::DarkChoir,
            "chant" => Instrument::Chant,
            "piano" | "grand piano" => Instrument::Piano,
            "harpsichord" | "harpsichord keys" | "court harpsichord" => Instrument::Harpsichord,
            "epiano" | "e-piano" | "electric piano" => Instrument::Epiano,
            "music box" => Instrument::MusicBox,
            "keys" | "clean keys" => Instrument::Keys,
            "glass" | "struck glass" => Instrument::Glass,
            "marimba" | "struck marimba" | "soft marimba" => Instrument::Marimba,
            "vibes" | "vibraphone" => Instrument::Vibes,
            "balafon" => Instrument::Balafon,
            "saron" | "bright saron" | "struck saron" => Instrument::Saron,
            "bonang" | "bright bonang" | "struck bonang" => Instrument::Bonang,
            "kenong" => Instrument::Kenong,
            "kempul" => Instrument::Kempul,
            "gong" | "struck gong" => Instrument::Gong,
            "big gong" | "tam-tam" => Instrument::BigGong,
            "bell" | "tubular bells" => Instrument::Bell,
            "temple bell" => Instrument::TempleBell,
            "bowl" | "singing bowl" => Instrument::Bowl,
            "timpani" | "kettles" => Instrument::Timpani,
            "oud" => Instrument::Oud,
            "kanun" => Instrument::Kanun,
            "tres" => Instrument::Tres,
            "tambura" => Instrument::Tambura,
            "sitar" | "ring sitar" | "struck sitar" => Instrument::Sitar,
            "tanpura" | "drone tanpura" | "struck tanpura" => Instrument::Tanpura,
            "harmonica" => Instrument::Harmonica,
            "upright" | "upright bass" => Instrument::Upright,
            "bass" | "fm bass" => Instrument::Bass,
            "subbass" | "sub bass" | "808 bass" => Instrument::SubBass,
            "tumbao bass" => Instrument::Model(Model::Bass),
            "sub" | "sine sub" | "struck sub" => Instrument::Sub,
            "synth bass" | "picked bass" => Instrument::SynthBass,
            "bass guitar" => Instrument::BassGuitar,
            "acid" | "acid line" | "struck acid" => Instrument::Acid,
            "reese" | "reese bass" | "struck reese" => Instrument::Reese,
            "lead" | "saw lead" | "synth lead" | "supersaw lead" => Instrument::Lead,
            "mono" | "square lead" => Instrument::Mono,
            "pluck" | "saw pluck" => Instrument::Pluck,
            "stab" => Instrument::Stab,
            "guitar" | "riff" | "guitars" => Instrument::Guitar,
            "thall" => Instrument::Thall,
            "clean" | "clean guitar" => Instrument::Clean,
            "lead guitar" => Instrument::LeadGuitar,
            "tremolo" => Instrument::Tremolo,
            "drums" | "drum kit" | "kit" | "stage kit" | "storm kit" => Instrument::Kit,
            "tight kit" => Instrument::TightKit,
            "bodhran" => Instrument::Bodhran,
            "conga" => Instrument::Conga,
            "bongo" => Instrument::Bongo,
            "cowbell" => Instrument::Cowbell,
            "clave" => Instrument::Clave,
            "guiro" => Instrument::Guiro,
            "tabla" | "struck tabla" => Instrument::Tabla,
            "kethuk" => Instrument::Kethuk,
            "kendang" => Instrument::Kendang,
            "gankogui" => Instrument::Gankogui,
            "axatse" => Instrument::Axatse,
            "kagan" => Instrument::Kagan,
            "kidi" => Instrument::Kidi,
            "sogo" => Instrument::Sogo,
            "atsimevu" => Instrument::Atsimevu,
            "kick" => Instrument::Kick,
            "clap" => Instrument::Clap,
            "hat" => Instrument::Hat,
            "open hat" => Instrument::OpenHat,
            "tapan" => Instrument::Tapan,
            "darbuka" | "struck darbuka" => Instrument::Darbuka,
            "cajon" => Instrument::Cajon,
            "palmas" => Instrument::Palmas,
            "surdo" => Instrument::Surdo,
            "caixa" => Instrument::Caixa,
            "tamborim" => Instrument::Tamborim,
            "agogo" => Instrument::Agogo,
            "chocalho" => Instrument::Chocalho,
            "repinique" => Instrument::Repinique,
            "woodblock" => Instrument::Woodblock,
            "mokugyo" => Instrument::Mokugyo,
            _ => return None,
        };
        Some(inst)
    }

    /// Canonical display name.
    pub fn name(self) -> &'static str {
        match self {
            Instrument::Pad | Instrument::WarmPad => "warm pad",
            Instrument::DarkPad => "dark pad",
            Instrument::GlassPad => "glass pad",
            Instrument::Strings => "strings",
            Instrument::Fiddle => "fiddle",
            Instrument::Brass => "brass",
            Instrument::Horn => "horn",
            Instrument::Flute => "flute",
            Instrument::Bansuri => "bansuri",
            Instrument::Ney => "ney",
            Instrument::Gaida => "gaida",
            Instrument::Reed => "oboe",
            Instrument::Organ | Instrument::ChurchOrgan => "organ",
            Instrument::OrganPedal => "organ pedal",
            Instrument::Choir => "choir",
            Instrument::DarkChoir => "dark choir",
            Instrument::Chant => "chant",
            Instrument::Piano => "grand piano",
            Instrument::Harpsichord | Instrument::CourtHarpsichord => "harpsichord",
            Instrument::Epiano => "epiano",
            Instrument::MusicBox => "music box",
            Instrument::Keys => "clean keys",
            Instrument::Glass => "glass",
            Instrument::Marimba | Instrument::SoftMarimba => "marimba",
            Instrument::Vibes => "vibes",
            Instrument::Balafon => "balafon",
            Instrument::Saron | Instrument::BrightSaron => "saron",
            Instrument::Bonang | Instrument::BrightBonang => "bonang",
            Instrument::Kenong => "kenong",
            Instrument::Kempul => "kempul",
            Instrument::Gong => "gong",
            Instrument::BigGong => "tam-tam",
            Instrument::Bell => "bell",
            Instrument::TempleBell => "temple bell",
            Instrument::Bowl => "bowl",
            Instrument::Timpani => "timpani",
            Instrument::Oud => "oud",
            Instrument::Kanun => "kanun",
            Instrument::Tres => "tres",
            Instrument::Tambura => "tambura",
            Instrument::Sitar | Instrument::RingSitar => "sitar",
            Instrument::Tanpura | Instrument::DroneTanpura => "tanpura",
            Instrument::Harmonica => "harmonica",
            Instrument::Upright => "upright",
            Instrument::Bass => "bass",
            Instrument::SubBass => "subbass",
            Instrument::Sub | Instrument::SineSub => "sub",
            Instrument::SynthBass => "picked bass",
            Instrument::BassGuitar => "bass guitar",
            Instrument::Acid | Instrument::AcidLine => "acid",
            Instrument::Reese => "reese bass",
            Instrument::Lead => "saw lead",
            Instrument::Mono => "square lead",
            Instrument::Pluck => "pluck",
            Instrument::Stab => "stab",
            Instrument::Guitar | Instrument::Riff => "guitar",
            Instrument::Thall => "thall",
            Instrument::Clean => "clean",
            Instrument::LeadGuitar | Instrument::Tremolo => "lead guitar",
            Instrument::Drums | Instrument::Kit => "stage kit",
            Instrument::TightKit => "tight kit",
            Instrument::Bodhran => "bodhran",
            Instrument::Conga => "conga",
            Instrument::Bongo => "bongo",
            Instrument::Cowbell => "cowbell",
            Instrument::Clave => "clave",
            Instrument::Guiro => "guiro",
            Instrument::Tabla => "tabla",
            Instrument::Kethuk => "kethuk",
            Instrument::Kendang => "kendang",
            Instrument::Gankogui => "gankogui",
            Instrument::Axatse => "axatse",
            Instrument::Kagan => "kagan",
            Instrument::Kidi => "kidi",
            Instrument::Sogo => "sogo",
            Instrument::Atsimevu => "atsimevu",
            Instrument::Kick => "kick",
            Instrument::Clap => "clap",
            Instrument::Hat => "hat",
            Instrument::OpenHat => "open hat",
            Instrument::Tapan => "tapan",
            Instrument::Darbuka => "darbuka",
            Instrument::Cajon => "cajon",
            Instrument::Palmas => "palmas",
            Instrument::Surdo => "surdo",
            Instrument::Caixa => "caixa",
            Instrument::Tamborim => "tamborim",
            Instrument::Agogo => "agogo",
            Instrument::Chocalho => "chocalho",
            Instrument::Repinique => "repinique",
            Instrument::Woodblock => "woodblock",
            Instrument::Mokugyo => "mokugyo",
            Instrument::Model(m) => m.name(),
        }
    }

    /// Whether this instrument sustains notes over their duration.
    pub fn holds(self) -> bool {
        matches!(
            self,
            Instrument::Pad
                | Instrument::WarmPad
                | Instrument::DarkPad
                | Instrument::GlassPad
                | Instrument::Strings
                | Instrument::Fiddle
                | Instrument::Brass
                | Instrument::Horn
                | Instrument::Flute
                | Instrument::Bansuri
                | Instrument::Ney
                | Instrument::Gaida
                | Instrument::Reed
                | Instrument::Organ
                | Instrument::ChurchOrgan
                | Instrument::OrganPedal
                | Instrument::Choir
                | Instrument::DarkChoir
                | Instrument::Chant
                | Instrument::Tanpura
                | Instrument::DroneTanpura
                | Instrument::Harmonica
                | Instrument::Reese
                | Instrument::Sub
                | Instrument::SineSub
                | Instrument::SubBass
        )
    }

    fn to_model(self) -> Option<Model> {
        let m = match self {
            Instrument::Conga => Model::Conga,
            Instrument::Bongo => Model::Bongo,
            Instrument::Cowbell => Model::Cowbell,
            Instrument::Clave => Model::Clave,
            Instrument::Guiro => Model::Guiro,
            Instrument::Tabla => Model::Tabla,
            Instrument::Kethuk => Model::Kethuk,
            Instrument::Kendang => Model::Kendang,
            Instrument::Gankogui => Model::Gankogui,
            Instrument::Axatse => Model::Axatse,
            Instrument::Kagan => Model::Kagan,
            Instrument::Kidi => Model::Kidi,
            Instrument::Sogo => Model::Sogo,
            Instrument::Atsimevu => Model::Atsimevu,
            Instrument::Kick => Model::Kick,
            Instrument::Clap => Model::Clap,
            Instrument::Hat => Model::Hat,
            Instrument::OpenHat => Model::OpenHat,
            Instrument::Tapan => Model::Tapan,
            Instrument::Darbuka => Model::Darbuka,
            Instrument::Cajon => Model::Cajon,
            Instrument::Palmas => Model::Palmas,
            Instrument::Surdo => Model::Surdo,
            Instrument::Caixa => Model::Caixa,
            Instrument::Tamborim => Model::Tamborim,
            Instrument::Agogo => Model::Agogo,
            Instrument::Chocalho => Model::Chocalho,
            Instrument::Repinique => Model::Repinique,
            Instrument::Woodblock => Model::Woodblock,
            Instrument::Mokugyo => Model::Mokugyo,
            Instrument::Timpani => Model::Timpani,
            Instrument::Model(m) => m,
            _ => return None,
        };
        Some(m)
    }

    /// Resolves a stroke or piece word for this instrument to its index.
    pub fn drum(self, word: &str) -> Option<u8> {
        match self {
            Instrument::Drums | Instrument::Kit | Instrument::TightKit | Instrument::Bodhran => {
                let idx = KIT_PIECES
                    .iter()
                    .position(|(w, name)| {
                        w.eq_ignore_ascii_case(word) || name.eq_ignore_ascii_case(word)
                    })?;
                u8::try_from(idx).ok()
            }
            Instrument::Gong | Instrument::BigGong => {
                word.eq_ignore_ascii_case("hit").then_some(0)
            }
            other => {
                let model = other.to_model()?;
                for i in 0..model.stroke_count() {
                    if let Ok(idx) = u8::try_from(i)
                        && model.stroke_word(idx).eq_ignore_ascii_case(word)
                    {
                        return Some(idx);
                    }
                }
                None
            }
        }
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

/// Typed hit payload stored inline so audio rendering never allocates.
#[derive(Clone, Copy)]
enum HitPayload {
    Tone(Tone),
    Bow(Bow),
    Brass(Blow<dsp::Breath>),
    Wind(Blow<dsp::Blowing>),
    Sung(Sung),
    Plucked(Plucked),
    Struck(Struck),
    Swell(Swell),
    Pick(Pick),
    Kit(KitStroke),
    Key(Key),
    Keyed(Keyed),
    Sounded(Sounded),
    Piece(crate::instruments::node::Piece),
    Word(Word),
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
            HitPayload::Pick(h) => h,
            HitPayload::Kit(h) => h,
            HitPayload::Key(h) => h,
            HitPayload::Keyed(h) => h,
            HitPayload::Sounded(h) => h,
            HitPayload::Piece(h) => h,
            HitPayload::Word(h) => h,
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
    Pick,
    Kit,
    Key,
    Keyed,
    Sounded,
    Piece { pieces: u8 },
    Word,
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
        !matches!(self, Adapter::Kit | Adapter::Piece { .. } | Adapter::Word)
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
            Adapter::Bow => HitPayload::Bow(Bow::at(pitch)),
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
            Adapter::Pick => HitPayload::Pick(Pick::at(pitch)),
            Adapter::Kit => {
                let stroke = match sound {
                    Sound::Drum(idx) => KIT_PIECES
                        .get(usize::from(idx))
                        .and_then(|(w, _)| KitStroke::named(w))
                        .unwrap_or_else(|| KitStroke::of(crate::instruments::node::Drum::Kick)),
                    Sound::Stroke(s) => KIT_PIECES
                        .get(usize::from(s))
                        .and_then(|(w, _)| KitStroke::named(w))
                        .unwrap_or_else(|| KitStroke::of(crate::instruments::node::Drum::Kick)),
                    Sound::Pitch(_) => KitStroke::of(crate::instruments::node::Drum::Kick),
                };
                HitPayload::Kit(stroke)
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
            Adapter::Word => {
                let word = match sound {
                    Sound::Drum(d) => d,
                    Sound::Stroke(s) => s,
                    Sound::Pitch(_) => 0,
                };
                HitPayload::Word(Word { word, tune: 0.0 })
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
        let holds = inst.holds();
        let BuiltNode {
            node,
            audio_out,
            adapter,
            ports,
            range,
            gain,
        } = match inst {
            Instrument::Pad | Instrument::WarmPad => {
                make_node(Pad::of(pad::WARM), 16, Adapter::Swell, level_gain("warm pad"))
            }
            Instrument::DarkPad => {
                make_node(Pad::of(pad::DARK), 16, Adapter::Swell, level_gain("dark pad"))
            }
            Instrument::GlassPad => {
                make_node(Pad::of(pad::AIR_PADS), 16, Adapter::Swell, level_gain("air pads"))
            }
            Instrument::Strings => {
                make_node(WaveSynth::new(synth::STRINGS), 16, Adapter::Tone, level_gain("strings"))
            }
            Instrument::Fiddle => {
                make_node(Strings::new(bowed::FIDDLE), 8, Adapter::Bow, level_gain("fiddle"))
            }
            Instrument::Brass => {
                make_node(Brass::new(blown::TRUMPET), 8, Adapter::Brass, level_gain("trumpet"))
            }
            Instrument::Horn => {
                make_node(Brass::new(blown::HORN), 8, Adapter::Brass, level_gain("horn"))
            }
            Instrument::Flute => {
                make_node(Woodwind::new(blown::FLUTE), 8, Adapter::Wind, level_gain("flute"))
            }
            Instrument::Bansuri => {
                make_node(Woodwind::new(blown::BANSURI), 8, Adapter::Wind, level_gain("bansuri"))
            }
            Instrument::Ney => {
                make_node(Woodwind::new(blown::NEY), 8, Adapter::Wind, level_gain("ney"))
            }
            Instrument::Gaida => {
                make_node(Woodwind::new(blown::GAIDA), 8, Adapter::Wind, level_gain("gaida"))
            }
            Instrument::Reed => {
                make_node(Woodwind::new(blown::OBOE), 8, Adapter::Wind, level_gain("oboe"))
            }
            Instrument::Organ | Instrument::ChurchOrgan => {
                make_node(Pipes::new(), 12, Adapter::Key, level_gain("organ"))
            }
            Instrument::OrganPedal => {
                make_node(PipePedal::new(), 8, Adapter::Key, level_gain("organ pedal"))
            }
            Instrument::Choir => {
                make_node(Choirs::new(sung::CHOIR), 12, Adapter::Sung, level_gain("choir"))
            }
            Instrument::DarkChoir => {
                make_node(Choirs::new(sung::DARK_CHOIR), 12, Adapter::Sung, level_gain("dark choir"))
            }
            Instrument::Chant => {
                make_node(Choirs::new(sung::CHANT), 12, Adapter::Sung, level_gain("chant"))
            }
            Instrument::Piano => {
                make_node(Grand::new(), 16, Adapter::Keyed, level_gain("grand piano"))
            }
            Instrument::Harpsichord | Instrument::CourtHarpsichord => {
                make_node(Band::new(band::HARPSICHORD), 16, Adapter::Tone, level_gain("harpsichord"))
            }
            Instrument::Epiano => {
                make_node(Bars::new(struck::EPIANO), 16, Adapter::Struck, level_gain("epiano"))
            }
            Instrument::MusicBox => {
                make_node(Bars::new(struck::MUSIC_BOX), 16, Adapter::Struck, level_gain("music box"))
            }
            Instrument::Keys => {
                make_node(Band::new(band::CLEAN_KEYS), 16, Adapter::Tone, level_gain("clean keys"))
            }
            Instrument::Glass => {
                make_node(WaveSynth::new(synth::GLASS), 16, Adapter::Tone, level_gain("glass"))
            }
            Instrument::Marimba | Instrument::SoftMarimba => {
                make_node(Bars::new(struck::MARIMBA), 16, Adapter::Struck, level_gain("marimba"))
            }
            Instrument::Vibes => {
                make_node(Bars::new(struck::VIBES), 16, Adapter::Struck, level_gain("vibes"))
            }
            Instrument::Balafon => {
                make_node(Bars::new(struck::BALAFON), 16, Adapter::Struck, level_gain("balafon"))
            }
            Instrument::Saron | Instrument::BrightSaron => {
                make_node(Bars::new(struck::SARON), 16, Adapter::Struck, level_gain("saron"))
            }
            Instrument::Bonang | Instrument::BrightBonang => {
                make_node(Bars::new(struck::BONANG), 16, Adapter::Struck, level_gain("bonang"))
            }
            Instrument::Kenong => {
                make_node(Bars::new(struck::KENONG), 12, Adapter::Struck, level_gain("kenong"))
            }
            Instrument::Kempul => {
                make_node(Bars::new(struck::KEMPUL), 12, Adapter::Struck, level_gain("kempul"))
            }
            Instrument::Gong => {
                make_node(Bars::new(struck::GONG), 8, Adapter::Struck, level_gain("gong"))
            }
            Instrument::BigGong => {
                make_node(Bars::new(struck::TAM_TAM), 8, Adapter::Struck, level_gain("tam-tam"))
            }
            Instrument::Bell => {
                make_node(Bars::new(struck::BELL), 12, Adapter::Struck, level_gain("bell"))
            }
            Instrument::TempleBell => {
                make_node(Bars::new(struck::TEMPLE_BELL), 12, Adapter::Struck, level_gain("temple bell"))
            }
            Instrument::Bowl => {
                make_node(Bars::new(struck::BOWL), 12, Adapter::Struck, level_gain("bowl"))
            }
            Instrument::Timpani => {
                make_node(Modelled::new(Model::Timpani), 12, Adapter::Sounded, level_gain("timpani"))
            }
            Instrument::Oud => {
                make_node(Lutes::new(struck::OUD), 12, Adapter::Plucked, level_gain("oud"))
            }
            Instrument::Kanun => {
                make_node(Lutes::new(struck::KANUN), 16, Adapter::Plucked, level_gain("kanun"))
            }
            Instrument::Tres => {
                make_node(Lutes::new(struck::TRES), 12, Adapter::Plucked, level_gain("tres"))
            }
            Instrument::Tambura => {
                make_node(Lutes::new(struck::TAMBURA), 8, Adapter::Plucked, level_gain("tambura"))
            }
            Instrument::Sitar | Instrument::RingSitar => {
                make_node(FmSynth::new(synth::SITAR), 12, Adapter::Tone, level_gain("sitar"))
            }
            Instrument::Tanpura | Instrument::DroneTanpura => {
                make_node(FmSynth::new(synth::TANPURA), 8, Adapter::Tone, level_gain("tanpura"))
            }
            Instrument::Harmonica => {
                make_node(FmSynth::new(synth::HARMONICA), 8, Adapter::Tone, level_gain("harmonica"))
            }
            Instrument::Upright => {
                make_node(FmSynth::new(synth::UPRIGHT), 8, Adapter::Tone, level_gain("upright"))
            }
            Instrument::Bass => {
                make_node(FmSynth::new(synth::BASS), 8, Adapter::Tone, level_gain("bass"))
            }
            Instrument::SubBass => {
                make_node(WaveSynth::new(synth::SUBBASS), 8, Adapter::Tone, level_gain("subbass"))
            }
            Instrument::Sub | Instrument::SineSub => {
                make_node(WaveSynth::new(synth::SUB), 8, Adapter::Tone, level_gain("sub"))
            }
            Instrument::SynthBass => {
                make_node(Band::new(band::PICKED_BASS), 8, Adapter::Tone, level_gain("picked bass"))
            }
            Instrument::BassGuitar => {
                make_node(Guitar::with(guitar::BASSGTR.patch), 8, Adapter::Pick, level_gain("bass guitar"))
            }
            Instrument::Acid | Instrument::AcidLine => {
                make_node(AcidSynth::new(synth::ACID), 8, Adapter::Tone, level_gain("acid"))
            }
            Instrument::Reese => {
                make_node(Band::new(band::REESE), 8, Adapter::Tone, level_gain("reese bass"))
            }
            Instrument::Lead => {
                make_node(Band::new(band::SAW_LEAD), 12, Adapter::Tone, level_gain("saw lead"))
            }
            Instrument::Mono => {
                make_node(Band::new(band::SQUARE_LEAD), 8, Adapter::Tone, level_gain("square lead"))
            }
            Instrument::Pluck => {
                make_node(FmSynth::new(synth::PLUCK), 12, Adapter::Tone, level_gain("pluck"))
            }
            Instrument::Stab => {
                make_node(Modelled::new(Model::Stab), 12, Adapter::Sounded, level_gain("stab"))
            }
            Instrument::Guitar | Instrument::Riff => {
                make_node(Guitar::with(guitar::GUITAR.patch), 8, Adapter::Pick, level_gain("guitar"))
            }
            Instrument::Thall => {
                make_node(Guitar::with(guitar::THALL.patch), 8, Adapter::Pick, level_gain("thall"))
            }
            Instrument::Clean => {
                make_node(Guitar::with(guitar::CLEAN.patch), 8, Adapter::Pick, level_gain("clean"))
            }
            Instrument::LeadGuitar => {
                make_node(Guitar::with(guitar::LEAD_GUITAR.patch), 8, Adapter::Pick, level_gain("lead guitar"))
            }
            Instrument::Tremolo => {
                make_node(Supersaws::new(band::SUPERSAW_LEAD), 12, Adapter::Tone, level_gain("supersaw lead"))
            }
            Instrument::Drums | Instrument::Kit => {
                make_node(Kit::new(kit::STAGE), 16, Adapter::Kit, 1.0)
            }
            Instrument::TightKit => {
                make_node(Kit::new(kit::TIGHT), 16, Adapter::Kit, 1.0)
            }
            Instrument::Bodhran => {
                make_node(Machine::new(machine::BODHRAN), 16, Adapter::Word, 1.0)
            }
            other => {
                let model = match other {
                    Instrument::Conga => Model::Conga,
                    Instrument::Bongo => Model::Bongo,
                    Instrument::Cowbell => Model::Cowbell,
                    Instrument::Clave => Model::Clave,
                    Instrument::Guiro => Model::Guiro,
                    Instrument::Tabla => Model::Tabla,
                    Instrument::Kethuk => Model::Kethuk,
                    Instrument::Kendang => Model::Kendang,
                    Instrument::Gankogui => Model::Gankogui,
                    Instrument::Axatse => Model::Axatse,
                    Instrument::Kagan => Model::Kagan,
                    Instrument::Kidi => Model::Kidi,
                    Instrument::Sogo => Model::Sogo,
                    Instrument::Atsimevu => Model::Atsimevu,
                    Instrument::Kick => Model::Kick,
                    Instrument::Clap => Model::Clap,
                    Instrument::Hat => Model::Hat,
                    Instrument::OpenHat => Model::OpenHat,
                    Instrument::Tapan => Model::Tapan,
                    Instrument::Darbuka => Model::Darbuka,
                    Instrument::Cajon => Model::Cajon,
                    Instrument::Palmas => Model::Palmas,
                    Instrument::Surdo => Model::Surdo,
                    Instrument::Caixa => Model::Caixa,
                    Instrument::Tamborim => Model::Tamborim,
                    Instrument::Agogo => Model::Agogo,
                    Instrument::Chocalho => Model::Chocalho,
                    Instrument::Repinique => Model::Repinique,
                    Instrument::Woodblock => Model::Woodblock,
                    Instrument::Mokugyo => Model::Mokugyo,
                    Instrument::Model(m) => m,
                    _ => Model::Kit,
                };
                if model == Model::Kit {
                    make_node(Machine::new(machine::MACHINE), 16, Adapter::Word, 1.0)
                } else if crate::instruments::node::modelled::PITCHED.contains(&model) {
                    let row = Modelled::new(model);
                    let g = level_gain(row.name());
                    make_node(row, 12, Adapter::Sounded, g)
                } else {
                    let kit_node = ModelKit::new(model);
                    let pieces = u8::try_from(model.stroke_count().max(1)).unwrap_or(1);
                    let g = level_gain(kit_node.name);
                    make_node(kit_node, 16, Adapter::Piece { pieces }, g)
                }
            }
        };

        let _ = (organ::ORGAN, PipePads::new());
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
            holds,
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
                        let s = self.outs.first().and_then(|c| c.get(i)).copied().unwrap_or(0.0);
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

    #[global_allocator]
    static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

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
        let mut voice = NodeVoice::new(Instrument::Pad);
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
            (Instrument::ChurchOrgan, Sound::Pitch(48.0)),
            (Instrument::OrganPedal, Sound::Pitch(36.0)),
            (Instrument::Horn, Sound::Pitch(55.0)),
            (Instrument::Brass, Sound::Pitch(62.0)),
            (Instrument::Flute, Sound::Pitch(72.0)),
            (Instrument::Ney, Sound::Pitch(64.0)),
            (Instrument::Choir, Sound::Pitch(88.0)),
            (Instrument::Strings, Sound::Pitch(60.0)),
            (Instrument::Glass, Sound::Pitch(72.0)),
            (Instrument::Bowl, Sound::Pitch(38.0)),
            (Instrument::Kempul, Sound::Pitch(35.0)),
            (Instrument::Gong, Sound::Pitch(60.0)),
            (Instrument::TempleBell, Sound::Pitch(80.0)),
            (Instrument::MusicBox, Sound::Pitch(72.0)),
            (Instrument::Bodhran, Sound::Drum(38)),
        ];
        for (inst, sound) in cases {
            let mut v = inst.voice();
            v.strike(sound, 0.85, (SR * 0.5) as u64);
            let mut buf = vec![0.0f32; (SR as usize) * 2];
            v.render(&mut buf);
            assert!(buf.iter().all(|x| x.is_finite()), "{inst:?} non-finite");
            let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01, "{inst:?} ({sound:?}) too quiet: peak={peak}");
        }
    }
}
