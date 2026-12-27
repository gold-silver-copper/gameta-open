//! Instrument catalogue and zero-allocation `crate::song::Node` voice runner backed by
//! gameta's latest `audio/instruments/src/node`.

use crate::instruments::node::{
    AcidSynth, Band, BandPreset, Bars, Blow, Brass, BrassPreset, CellistNode, CellistPart, CelloPreset, ChoirPreset,
    Choirs, FmSynth, Grand, Guitar, GuitarPreset, Harpsichord, Key, Keyed, Kit, KitPreset,
    LutePreset, Lutes, Machine, MachinePreset, ModelKit, Modelled, Pad, PadPreset, Pick, PipePedal,
    Pipes, Plucked, Sounded, Stroke as KitStroke, Struck, StruckPreset, Sung, Supersaws, Swell,
    SynthPreset, Tines, TinesPreset, Tone, WaveSynth, WoodPreset, Woodwind, Word, band, blown,
    cello, guitar, kit, machine, modelled, pad, struck, sung, synth, tines,
};
use crate::instruments::rack::{fm::Fm, patch::Acid as AcidPatch, wavetable::Wave};
use crate::instruments::{KIT_PIECES, Model};
use crate::song::{
    Context, EngineFrame, Event, HitRef, Kind, Node, NodeId, Occurrence, Plain, PortSpec, Prepare,
    Q, Run, Value, What,
};
use dsp::SR;
use dsp::cello::Ask;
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
    /// Taken up `seconds` into what it was given to read whole (nothing for one
    /// that is struck note by note).
    fn take_up(&mut self, _seconds: f64) {}
    /// Whether it reads its line whole, and plays it from there on by itself.
    fn reads(&self) -> bool {
        false
    }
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
        self.entry().0
    }

    /// Whether this instrument sustains notes over their duration.
    pub fn holds(self) -> bool {
        self.entry().1
    }

    /// Resolves a stroke or piece word for this instrument to its index.
    pub fn drum(self, word: &str) -> Option<u8> {
        match self.entry().2 {
            Recipe::Kit(_) | Recipe::Machine(_) => {
                let idx = KIT_PIECES.iter().position(|(w, name)| {
                    w.eq_ignore_ascii_case(word) || name.eq_ignore_ascii_case(word)
                })?;
                u8::try_from(idx).ok()
            }
            Recipe::Model(model) => (0..model.stroke_count())
                .filter_map(|i| u8::try_from(i).ok())
                .find(|&i| model.stroke_word(i).eq_ignore_ascii_case(word)),
            _ if matches!(self, Instrument::Gong | Instrument::BigGong) => {
                word.eq_ignore_ascii_case("hit").then_some(0)
            }
            _ => None,
        }
    }

    /// This instrument's one row: its display name, whether it holds its
    /// notes, and what sounds it.
    fn entry(self) -> Entry {
        use Instrument as I;
        use Recipe as R;
        match self {
            I::Pad | I::WarmPad => Entry("warm pad", HOLDS, R::Pad(pad::WARM, "warm pad")),
            I::DarkPad => Entry("dark pad", HOLDS, R::Pad(pad::DARK, "dark pad")),
            I::GlassPad => Entry("glass pad", HOLDS, R::Pad(pad::AIR_PADS, "air pads")),
            I::Strings => Entry("strings", HOLDS, R::Wave(synth::STRINGS, 16)),
            I::Fiddle => Entry("fiddle", HOLDS, R::Bowed(cello::FIDDLE)),
            I::Brass => Entry("brass", HOLDS, R::Brass(blown::TRUMPET)),
            I::Horn => Entry("horn", HOLDS, R::Brass(blown::HORN)),
            I::Flute => Entry("flute", HOLDS, R::Wood(blown::FLUTE)),
            I::Bansuri => Entry("bansuri", HOLDS, R::Wood(blown::BANSURI)),
            I::Ney => Entry("ney", HOLDS, R::Wood(blown::NEY)),
            I::Gaida => Entry("gaida", HOLDS, R::Wood(blown::GAIDA)),
            I::Reed => Entry("oboe", HOLDS, R::Wood(blown::OBOE)),
            I::Organ | I::ChurchOrgan => Entry("organ", HOLDS, R::Pipes),
            I::OrganPedal => Entry("organ pedal", HOLDS, R::PipePedal),
            I::Choir => Entry("choir", HOLDS, R::Choir(sung::CHOIR)),
            I::DarkChoir => Entry("dark choir", HOLDS, R::Choir(sung::DARK_CHOIR)),
            I::Chant => Entry("chant", HOLDS, R::Choir(sung::CHANT)),
            I::Piano => Entry("grand piano", STRIKES, R::Grand),
            I::Harpsichord | I::CourtHarpsichord => Entry("harpsichord", STRIKES, R::Harpsichord),
            I::Epiano => Entry("epiano", STRIKES, R::Tines(tines::EPIANO)),
            I::MusicBox => Entry("music box", STRIKES, R::Bars(struck::MUSIC_BOX, 16)),
            I::Keys => Entry("clean keys", STRIKES, R::Tines(tines::CLEAN_KEYS)),
            I::Glass => Entry("glass", STRIKES, R::Wave(synth::GLASS, 16)),
            I::Marimba | I::SoftMarimba => Entry("marimba", STRIKES, R::Bars(struck::MARIMBA, 16)),
            I::Vibes => Entry("vibes", STRIKES, R::Bars(struck::VIBES, 16)),
            I::Balafon => Entry("balafon", STRIKES, R::Bars(struck::BALAFON, 16)),
            I::Saron | I::BrightSaron => Entry("saron", STRIKES, R::Bars(struck::SARON, 16)),
            I::Bonang | I::BrightBonang => Entry("bonang", STRIKES, R::Bars(struck::BONANG, 16)),
            I::Kenong => Entry("kenong", STRIKES, R::Bars(struck::KENONG, 12)),
            I::Kempul => Entry("kempul", STRIKES, R::Bars(struck::KEMPUL, 12)),
            I::Gong => Entry("gong", STRIKES, R::Bars(struck::GONG, 8)),
            I::BigGong => Entry("tam-tam", STRIKES, R::Bars(struck::TAM_TAM, 8)),
            I::Bell => Entry("bell", STRIKES, R::Bars(struck::BELL, 12)),
            I::TempleBell => Entry("temple bell", STRIKES, R::Bars(struck::TEMPLE_BELL, 12)),
            I::Bowl => Entry("bowl", STRIKES, R::Bars(struck::BOWL, 12)),
            I::Timpani => Entry("timpani", STRIKES, R::Model(Model::Timpani)),
            I::Oud => Entry("oud", STRIKES, R::Lute(struck::OUD, 12)),
            I::Kanun => Entry("kanun", STRIKES, R::Lute(struck::KANUN, 16)),
            I::Tres => Entry("tres", STRIKES, R::Lute(struck::TRES, 12)),
            I::Tambura => Entry("tambura", STRIKES, R::Lute(struck::TAMBURA, 8)),
            I::Sitar | I::RingSitar => Entry("sitar", STRIKES, R::Fm(synth::SITAR, 12)),
            I::Tanpura | I::DroneTanpura => Entry("tanpura", HOLDS, R::Fm(synth::TANPURA, 8)),
            I::Harmonica => Entry("harmonica", HOLDS, R::Fm(synth::HARMONICA, 8)),
            I::Upright => Entry("upright", STRIKES, R::Fm(synth::UPRIGHT, 8)),
            I::Bass => Entry("bass", STRIKES, R::Fm(synth::BASS, 8)),
            I::SubBass => Entry("subbass", HOLDS, R::Wave(synth::SUBBASS, 8)),
            I::Sub | I::SineSub => Entry("sub", HOLDS, R::Wave(synth::SUB, 8)),
            I::SynthBass => Entry("picked bass", STRIKES, R::Band(band::PICKED_BASS, 8)),
            I::BassGuitar => Entry(
                "bass guitar",
                STRIKES,
                R::Guitar(guitar::BASSGTR, "bass guitar"),
            ),
            I::Acid | I::AcidLine => Entry("acid", STRIKES, R::Acid(synth::ACID)),
            I::Reese => Entry("reese bass", HOLDS, R::Band(band::REESE, 8)),
            I::Lead => Entry("saw lead", STRIKES, R::Band(band::SAW_LEAD, 12)),
            I::Mono => Entry("square lead", STRIKES, R::Band(band::SQUARE_LEAD, 8)),
            I::Pluck => Entry("pluck", STRIKES, R::Fm(synth::PLUCK, 12)),
            I::Stab => Entry("stab", STRIKES, R::Pitched(Model::Stab)),
            I::Guitar | I::Riff => Entry("guitar", STRIKES, R::Guitar(guitar::GUITAR, "guitar")),
            I::Thall => Entry("thall", STRIKES, R::Guitar(guitar::THALL, "thall")),
            I::Clean => Entry("clean", STRIKES, R::Guitar(guitar::CLEAN, "clean")),
            I::LeadGuitar => Entry(
                "lead guitar",
                STRIKES,
                R::Guitar(guitar::LEAD_GUITAR, "lead guitar"),
            ),
            I::Tremolo => Entry("lead guitar", STRIKES, R::Supersaws(band::SUPERSAW_LEAD)),
            I::Drums | I::Kit => Entry("stage kit", STRIKES, R::Kit(kit::STAGE)),
            I::TightKit => Entry("tight kit", STRIKES, R::Kit(kit::TIGHT)),
            I::Bodhran => Entry("bodhran", STRIKES, R::Machine(machine::BODHRAN)),
            I::Conga => Entry("conga", STRIKES, R::Model(Model::Conga)),
            I::Bongo => Entry("bongo", STRIKES, R::Model(Model::Bongo)),
            I::Cowbell => Entry("cowbell", STRIKES, R::Model(Model::Cowbell)),
            I::Clave => Entry("clave", STRIKES, R::Model(Model::Clave)),
            I::Guiro => Entry("guiro", STRIKES, R::Model(Model::Guiro)),
            I::Tabla => Entry("tabla", STRIKES, R::Model(Model::Tabla)),
            I::Kethuk => Entry("kethuk", STRIKES, R::Model(Model::Kethuk)),
            I::Kendang => Entry("kendang", STRIKES, R::Model(Model::Kendang)),
            I::Gankogui => Entry("gankogui", STRIKES, R::Model(Model::Gankogui)),
            I::Axatse => Entry("axatse", STRIKES, R::Model(Model::Axatse)),
            I::Kagan => Entry("kagan", STRIKES, R::Model(Model::Kagan)),
            I::Kidi => Entry("kidi", STRIKES, R::Model(Model::Kidi)),
            I::Sogo => Entry("sogo", STRIKES, R::Model(Model::Sogo)),
            I::Atsimevu => Entry("atsimevu", STRIKES, R::Model(Model::Atsimevu)),
            I::Kick => Entry("kick", STRIKES, R::Model(Model::Kick)),
            I::Clap => Entry("clap", STRIKES, R::Model(Model::Clap)),
            I::Hat => Entry("hat", STRIKES, R::Model(Model::Hat)),
            I::OpenHat => Entry("open hat", STRIKES, R::Model(Model::OpenHat)),
            I::Tapan => Entry("tapan", STRIKES, R::Model(Model::Tapan)),
            I::Darbuka => Entry("darbuka", STRIKES, R::Model(Model::Darbuka)),
            I::Cajon => Entry("cajon", STRIKES, R::Model(Model::Cajon)),
            I::Palmas => Entry("palmas", STRIKES, R::Model(Model::Palmas)),
            I::Surdo => Entry("surdo", STRIKES, R::Model(Model::Surdo)),
            I::Caixa => Entry("caixa", STRIKES, R::Model(Model::Caixa)),
            I::Tamborim => Entry("tamborim", STRIKES, R::Model(Model::Tamborim)),
            I::Agogo => Entry("agogo", STRIKES, R::Model(Model::Agogo)),
            I::Chocalho => Entry("chocalho", STRIKES, R::Model(Model::Chocalho)),
            I::Repinique => Entry("repinique", STRIKES, R::Model(Model::Repinique)),
            I::Woodblock => Entry("woodblock", STRIKES, R::Model(Model::Woodblock)),
            I::Mokugyo => Entry("mokugyo", STRIKES, R::Model(Model::Mokugyo)),
            I::Model(m) => Entry(m.name(), STRIKES, R::Model(m)),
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

    /// The voice of one who reads the whole line first (none for an instrument
    /// that is struck note by note): `line` is each note's start and length
    /// (seconds), pitch and loudness. Planned here, off the audio thread, and at
    /// the tempo these seconds were counted at: another tempo is another voice.
    pub fn reads(self, line: &[(f64, f64, f32, f32)]) -> Option<Box<dyn Voice>> {
        let Entry(_, _, Recipe::Bowed(preset)) = self.entry() else {
            return None;
        };
        let (lo, hi) = preset.sings();
        let mut asks: Vec<Ask> = Vec::with_capacity(line.len());
        for &(at, len, pitch, loud) in line {
            // (One bow: a note ends where the next begins, and of those that
            // begin together the last is played.)
            if let Some(last) = asks.last_mut() {
                last.len = last.len.min(at - last.at);
            }
            asks.retain(|a| a.len > 0.0);
            asks.push(Ask {
                loud: cello::loud(loud),
                vibrato: 0.5,
                ..Ask::new(at, len.max(0.03), fold_pitch(pitch, Some((lo, hi))))
            });
        }
        let node = CellistNode::new(&CellistPart::new(preset, asks), SR);
        Some(Box::new(Line {
            node,
            gain: level_gain(preset.name),
            frame: 0,
            enters: Some(0),
        }))
    }
}

const HOLDS: bool = true;
const STRIKES: bool = false;

/// An instrument's row: display name, whether it holds its notes, and what
/// sounds it.
struct Entry(&'static str, bool, Recipe);

/// The node an [`Instrument`] sounds through: a family's preset, with the
/// voices it keeps where the family varies them.
enum Recipe {
    /// A pad, and the level row it reads (not always its preset's name).
    Pad(PadPreset, &'static str),
    Wave(SynthPreset<Wave>, usize),
    Fm(SynthPreset<Fm>, usize),
    Acid(SynthPreset<AcidPatch>),
    Band(BandPreset, usize),
    Supersaws(BandPreset),
    /// A line, read whole before it is played ([`Line`]).
    Bowed(CelloPreset),
    Brass(BrassPreset),
    Wood(WoodPreset),
    Pipes,
    PipePedal,
    Choir(ChoirPreset),
    Grand,
    Harpsichord,
    Tines(TinesPreset),
    Bars(StruckPreset, usize),
    Lute(LutePreset, usize),
    /// A guitar, and the level row it reads (not always its preset's name).
    Guitar(GuitarPreset, &'static str),
    Kit(KitPreset),
    Machine(MachinePreset),
    /// A pitched model that names no strokes of its own.
    Pitched(Model),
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
            Recipe::Supersaws(p) => {
                make_node(Supersaws::new(p), 12, Adapter::Tone, level_gain(p.name))
            }
            // (One who was given no line to read plays nothing.)
            Recipe::Bowed(p) => make_node(CellistPart::new(p, []), 1, Adapter::Key, 1.0),
            Recipe::Brass(p) => make_node(Brass::new(p), 8, Adapter::Brass, level_gain(p.name)),
            Recipe::Wood(p) => make_node(Woodwind::new(p), 8, Adapter::Wind, level_gain(p.name)),
            Recipe::Pipes => make_node(Pipes::new(), 12, Adapter::Key, level_gain("organ")),
            Recipe::PipePedal => {
                make_node(PipePedal::new(), 8, Adapter::Key, level_gain("organ pedal"))
            }
            Recipe::Choir(p) => make_node(Choirs::new(p), 12, Adapter::Sung, level_gain(p.name)),
            Recipe::Grand => make_node(Grand::new(), 16, Adapter::Keyed, level_gain("grand piano")),
            Recipe::Harpsichord => make_node(
                Harpsichord::new(),
                16,
                Adapter::Keyed,
                level_gain("harpsichord"),
            ),
            Recipe::Tines(p) => make_node(Tines::new(p), 16, Adapter::Keyed, level_gain(p.name)),
            Recipe::Bars(p, n) => make_node(Bars::new(p), n, Adapter::Struck, level_gain(p.name)),
            Recipe::Lute(p, n) => make_node(Lutes::new(p), n, Adapter::Plucked, level_gain(p.name)),
            Recipe::Guitar(p, level) => {
                make_node(Guitar::with(p.patch), 8, Adapter::Pick, level_gain(level))
            }
            Recipe::Kit(p) => make_node(Kit::new(p), 16, Adapter::Kit, 1.0),
            Recipe::Machine(p) => make_node(Machine::new(p), 16, Adapter::Word, 1.0),
            Recipe::Model(Model::Kit) => Recipe::Machine(machine::MACHINE).build(),
            Recipe::Pitched(m) | Recipe::Model(m) if modelled::PITCHED.contains(&m) => {
                let row = Modelled::new(m);
                make_node(row, 12, Adapter::Sounded, level_gain(row.name()))
            }
            Recipe::Pitched(m) | Recipe::Model(m) => {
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

/// One who plays a line read beforehand ([`Instrument::reads`]).
struct Line {
    node: CellistNode,
    gain: f32,
    frame: u64,
    /// How far into the line it is to be taken up, before the next sample.
    enters: Option<u64>,
}

impl Voice for Line {
    fn strike(&mut self, _: Sound, _: f32, _: u64) {}

    fn render(&mut self, out: &mut [f32]) {
        for part in out.chunks_mut(2 * Q) {
            let on = self.enters.take().map(|elapsed| Event {
                node: NodeId(1),
                at: 0,
                occ: Occurrence(1),
                what: What::On {
                    hit: HitRef::Written(0),
                    velocity: 1.0,
                    elapsed,
                    span: u64::MAX,
                },
            });
            let ctx = SliceContext {
                ports: CellistPart::PORTS,
                hits: Vec::new(),
            };
            let mut heard = [[0.0; Q]; 2];
            let (now, n) = (EngineFrame(self.frame), part.len() / 2);
            let mut run = Run::new(now, 0, n, on.as_slice(), &[], &mut heard, 2, &ctx);
            let _ = self.node.run(&mut run);
            self.frame += n as u64;
            for (k, d) in part.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                for (d, side) in d.iter_mut().zip(&heard) {
                    *d += self.gain * side.get(k).copied().unwrap_or(0.0);
                }
            }
        }
    }

    fn hush(&mut self) {
        self.node.reset();
    }

    fn reads(&self) -> bool {
        true
    }

    fn take_up(&mut self, seconds: f64) {
        self.enters = Some((seconds.max(0.0) * f64::from(SR)) as u64);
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
        let Entry(_, holds, recipe) = inst.entry();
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
