//! Instrument catalogue: every built-in instrument a score names, laid into a
//! song as gameta's `audio/instruments/src/node` node it is.

use crate::instruments::node::{
    AcidSynth, Band, Bars, Blow, Bow, Brass, Choirs, FmSynth, Grand, Guitar, Key, Keyed, Kit,
    Lutes, Machine, ModelKit, Modelled, Pad, Pick, PipePedal, Pipes, Plucked, Sounded, Strings,
    Stroke as KitStroke, Struck, Sung, Supersaws, Swell, Tone, WaveSynth, Woodwind, Word, band,
    blown, bowed, guitar, kit, machine, pad, struck, sung, synth,
};
use crate::instruments::{KIT_PIECES, Model};
use crate::score::mix::Channel;
use crate::song::{Beat, Kind, Note, NodeRef, SongBuilder};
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

/// A custom real-time stereo voice: a track plays one through [`crate::score::Own`].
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

    /// Lays this instrument into a song: its node, `lay`'s notes on it and
    /// its outputs summed in pairs into the track's channel.
    pub(crate) fn lay(self, lay: &mut Lay<'_>) -> Laid {
        match self {
            Instrument::Pad | Instrument::WarmPad => {
                lay.node(Pad::of(pad::WARM), 16, Adapter::Swell, level_gain("warm pad"))
            }
            Instrument::DarkPad => {
                lay.node(Pad::of(pad::DARK), 16, Adapter::Swell, level_gain("dark pad"))
            }
            Instrument::GlassPad => {
                lay.node(Pad::of(pad::AIR_PADS), 16, Adapter::Swell, level_gain("air pads"))
            }
            Instrument::Strings => {
                lay.node(WaveSynth::new(synth::STRINGS), 16, Adapter::Tone, level_gain("strings"))
            }
            Instrument::Fiddle => {
                lay.node(Strings::new(bowed::FIDDLE), 8, Adapter::Bow, level_gain("fiddle"))
            }
            Instrument::Brass => {
                lay.node(Brass::new(blown::TRUMPET), 8, Adapter::Brass, level_gain("trumpet"))
            }
            Instrument::Horn => {
                lay.node(Brass::new(blown::HORN), 8, Adapter::Brass, level_gain("horn"))
            }
            Instrument::Flute => {
                lay.node(Woodwind::new(blown::FLUTE), 8, Adapter::Wind, level_gain("flute"))
            }
            Instrument::Bansuri => {
                lay.node(Woodwind::new(blown::BANSURI), 8, Adapter::Wind, level_gain("bansuri"))
            }
            Instrument::Ney => {
                lay.node(Woodwind::new(blown::NEY), 8, Adapter::Wind, level_gain("ney"))
            }
            Instrument::Gaida => {
                lay.node(Woodwind::new(blown::GAIDA), 8, Adapter::Wind, level_gain("gaida"))
            }
            Instrument::Reed => {
                lay.node(Woodwind::new(blown::OBOE), 8, Adapter::Wind, level_gain("oboe"))
            }
            Instrument::Organ | Instrument::ChurchOrgan => {
                lay.node(Pipes::new(), 12, Adapter::Key, level_gain("organ"))
            }
            Instrument::OrganPedal => {
                lay.node(PipePedal::new(), 8, Adapter::Key, level_gain("organ pedal"))
            }
            Instrument::Choir => {
                lay.node(Choirs::new(sung::CHOIR), 12, Adapter::Sung, level_gain("choir"))
            }
            Instrument::DarkChoir => {
                lay.node(Choirs::new(sung::DARK_CHOIR), 12, Adapter::Sung, level_gain("dark choir"))
            }
            Instrument::Chant => {
                lay.node(Choirs::new(sung::CHANT), 12, Adapter::Sung, level_gain("chant"))
            }
            Instrument::Piano => {
                lay.node(Grand::new(), 16, Adapter::Keyed, level_gain("grand piano"))
            }
            Instrument::Harpsichord | Instrument::CourtHarpsichord => {
                lay.node(Band::new(band::HARPSICHORD), 16, Adapter::Tone, level_gain("harpsichord"))
            }
            Instrument::Epiano => {
                lay.node(Bars::new(struck::EPIANO), 16, Adapter::Struck, level_gain("epiano"))
            }
            Instrument::MusicBox => {
                lay.node(Bars::new(struck::MUSIC_BOX), 16, Adapter::Struck, level_gain("music box"))
            }
            Instrument::Keys => {
                lay.node(Band::new(band::CLEAN_KEYS), 16, Adapter::Tone, level_gain("clean keys"))
            }
            Instrument::Glass => {
                lay.node(WaveSynth::new(synth::GLASS), 16, Adapter::Tone, level_gain("glass"))
            }
            Instrument::Marimba | Instrument::SoftMarimba => {
                lay.node(Bars::new(struck::MARIMBA), 16, Adapter::Struck, level_gain("marimba"))
            }
            Instrument::Vibes => {
                lay.node(Bars::new(struck::VIBES), 16, Adapter::Struck, level_gain("vibes"))
            }
            Instrument::Balafon => {
                lay.node(Bars::new(struck::BALAFON), 16, Adapter::Struck, level_gain("balafon"))
            }
            Instrument::Saron | Instrument::BrightSaron => {
                lay.node(Bars::new(struck::SARON), 16, Adapter::Struck, level_gain("saron"))
            }
            Instrument::Bonang | Instrument::BrightBonang => {
                lay.node(Bars::new(struck::BONANG), 16, Adapter::Struck, level_gain("bonang"))
            }
            Instrument::Kenong => {
                lay.node(Bars::new(struck::KENONG), 12, Adapter::Struck, level_gain("kenong"))
            }
            Instrument::Kempul => {
                lay.node(Bars::new(struck::KEMPUL), 12, Adapter::Struck, level_gain("kempul"))
            }
            Instrument::Gong => {
                lay.node(Bars::new(struck::GONG), 8, Adapter::Struck, level_gain("gong"))
            }
            Instrument::BigGong => {
                lay.node(Bars::new(struck::TAM_TAM), 8, Adapter::Struck, level_gain("tam-tam"))
            }
            Instrument::Bell => {
                lay.node(Bars::new(struck::BELL), 12, Adapter::Struck, level_gain("bell"))
            }
            Instrument::TempleBell => {
                lay.node(Bars::new(struck::TEMPLE_BELL), 12, Adapter::Struck, level_gain("temple bell"))
            }
            Instrument::Bowl => {
                lay.node(Bars::new(struck::BOWL), 12, Adapter::Struck, level_gain("bowl"))
            }
            Instrument::Timpani => {
                lay.node(Modelled::new(Model::Timpani), 12, Adapter::Sounded, level_gain("timpani"))
            }
            Instrument::Oud => {
                lay.node(Lutes::new(struck::OUD), 12, Adapter::Plucked, level_gain("oud"))
            }
            Instrument::Kanun => {
                lay.node(Lutes::new(struck::KANUN), 16, Adapter::Plucked, level_gain("kanun"))
            }
            Instrument::Tres => {
                lay.node(Lutes::new(struck::TRES), 12, Adapter::Plucked, level_gain("tres"))
            }
            Instrument::Tambura => {
                lay.node(Lutes::new(struck::TAMBURA), 8, Adapter::Plucked, level_gain("tambura"))
            }
            Instrument::Sitar | Instrument::RingSitar => {
                lay.node(FmSynth::new(synth::SITAR), 12, Adapter::Tone, level_gain("sitar"))
            }
            Instrument::Tanpura | Instrument::DroneTanpura => {
                lay.node(FmSynth::new(synth::TANPURA), 8, Adapter::Tone, level_gain("tanpura"))
            }
            Instrument::Harmonica => {
                lay.node(FmSynth::new(synth::HARMONICA), 8, Adapter::Tone, level_gain("harmonica"))
            }
            Instrument::Upright => {
                lay.node(FmSynth::new(synth::UPRIGHT), 8, Adapter::Tone, level_gain("upright"))
            }
            Instrument::Bass => {
                lay.node(FmSynth::new(synth::BASS), 8, Adapter::Tone, level_gain("bass"))
            }
            Instrument::SubBass => {
                lay.node(WaveSynth::new(synth::SUBBASS), 8, Adapter::Tone, level_gain("subbass"))
            }
            Instrument::Sub | Instrument::SineSub => {
                lay.node(WaveSynth::new(synth::SUB), 8, Adapter::Tone, level_gain("sub"))
            }
            Instrument::SynthBass => {
                lay.node(Band::new(band::PICKED_BASS), 8, Adapter::Tone, level_gain("picked bass"))
            }
            Instrument::BassGuitar => {
                lay.node(Guitar::with(guitar::BASSGTR.patch), 8, Adapter::Pick, level_gain("bass guitar"))
            }
            Instrument::Acid | Instrument::AcidLine => {
                lay.node(AcidSynth::new(synth::ACID), 8, Adapter::Tone, level_gain("acid"))
            }
            Instrument::Reese => {
                lay.node(Band::new(band::REESE), 8, Adapter::Tone, level_gain("reese bass"))
            }
            Instrument::Lead => {
                lay.node(Band::new(band::SAW_LEAD), 12, Adapter::Tone, level_gain("saw lead"))
            }
            Instrument::Mono => {
                lay.node(Band::new(band::SQUARE_LEAD), 8, Adapter::Tone, level_gain("square lead"))
            }
            Instrument::Pluck => {
                lay.node(FmSynth::new(synth::PLUCK), 12, Adapter::Tone, level_gain("pluck"))
            }
            Instrument::Stab => {
                lay.node(Modelled::new(Model::Stab), 12, Adapter::Sounded, level_gain("stab"))
            }
            Instrument::Guitar | Instrument::Riff => {
                lay.node(Guitar::with(guitar::GUITAR.patch), 8, Adapter::Pick, level_gain("guitar"))
            }
            Instrument::Thall => {
                lay.node(Guitar::with(guitar::THALL.patch), 8, Adapter::Pick, level_gain("thall"))
            }
            Instrument::Clean => {
                lay.node(Guitar::with(guitar::CLEAN.patch), 8, Adapter::Pick, level_gain("clean"))
            }
            Instrument::LeadGuitar => {
                lay.node(Guitar::with(guitar::LEAD_GUITAR.patch), 8, Adapter::Pick, level_gain("lead guitar"))
            }
            Instrument::Tremolo => {
                lay.node(Supersaws::new(band::SUPERSAW_LEAD), 12, Adapter::Tone, level_gain("supersaw lead"))
            }
            Instrument::Drums | Instrument::Kit => {
                lay.node(Kit::new(kit::STAGE), 16, Adapter::Kit, 1.0)
            }
            Instrument::TightKit => {
                lay.node(Kit::new(kit::TIGHT), 16, Adapter::Kit, 1.0)
            }
            Instrument::Bodhran => {
                lay.node(Machine::new(machine::BODHRAN), 16, Adapter::Word, 1.0)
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
                    lay.node(Machine::new(machine::MACHINE), 16, Adapter::Word, 1.0)
                } else if crate::instruments::node::modelled::PITCHED.contains(&model) {
                    let row = Modelled::new(model);
                    let g = level_gain(row.name());
                    lay.node(row, 12, Adapter::Sounded, g)
                } else {
                    let kit_node = ModelKit::new(model);
                    let pieces = u8::try_from(model.stroke_count().max(1)).unwrap_or(1);
                    let g = level_gain(kit_node.name);
                    lay.node(kit_node, 16, Adapter::Piece { pieces }, g)
                }
            }
        }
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
/// A note as the song plays it: where it strikes and how long it lasts,
/// already on the frames the score has always played it on.
pub(crate) struct Timed {
    pub at: Beat,
    pub len: Beat,
    pub sound: Sound,
    /// 0..1.
    pub loud: f32,
}

/// One track's instrument being laid into a song: the builder and its notes.
pub(crate) struct Lay<'a> {
    pub s: &'a mut SongBuilder,
    pub notes: &'a [Timed],
}

/// A way to connect a track's instrument node to a channel.
pub(crate) type Plug = Box<dyn Fn(&mut SongBuilder, NodeRef<Channel>)>;

/// What laying an instrument leaves for its channel: the catalogue gain,
/// how to wire its outputs into the channel, and how to send its onsets to
/// a channel its notes duck.
pub(crate) struct Laid {
    pub gain: f32,
    pub wire: Plug,
    pub onsets: Plug,
}

/// The most output channels an instrument's node is heard on.
const MAX_OUTS: usize = 12;

impl Lay<'_> {
    /// `recipe` as a node of `pool` voices, each note's sound made its hit
    /// by `adapter` (a pitch folded by octaves into what it plays; a note it
    /// cannot play left out), its outputs in pairs into the channel it is wired to.
    fn node<K: Kind>(&mut self, recipe: K, pool: usize, adapter: Adapter, gain: f32) -> Laid
    where
        K::Hit: Clone,
    {
        let shape = recipe.shape();
        let audio_out = usize::from(shape.audio_out).clamp(1, MAX_OUTS);
        let typed = |payload: HitPayload| payload.as_any().downcast_ref::<K::Hit>().cloned();
        let mut lo = None;
        let mut hi = None;
        if adapter.is_pitched() {
            for midi in 0u8..=127 {
                let p = f32::from(midi);
                if let Some(hit) = adapter.make_hit(Sound::Pitch(p), None).and_then(typed)
                    && K::playable(&hit)
                    && recipe.plays(&hit)
                {
                    if lo.is_none() {
                        lo = Some(p);
                    }
                    hi = Some(p);
                }
            }
        }
        let range = lo.zip(hi);
        let notes: Vec<(&Timed, K::Hit)> = self
            .notes
            .iter()
            .filter_map(|n| Some((n, adapter.make_hit(n.sound, range).and_then(typed)?)))
            .filter(|(_, hit)| recipe.plays(hit))
            .collect();
        let node = self.s.add(recipe);
        self.s.voices(node, u32::try_from(pool).unwrap_or(u32::MAX));
        for (n, hit) in notes {
            self.s.note(node, Note::new(n.at, n.len, hit).velocity(n.loud));
        }
        Laid {
            gain,
            wire: Box::new(move |s: &mut SongBuilder, to: NodeRef<Channel>| {
                let pairs = (audio_out / 2).max(1);
                for g in 0..pairs {
                    let (l, r) = if audio_out == 1 { (0, 0) } else { (2 * g, 2 * g + 1) };
                    for (out, input) in [(l, 0), (r, 1)] {
                        s.audio(node, u16::try_from(out).unwrap_or(0), to, input);
                    }
                }
            }),
            onsets: Box::new(move |s: &mut SongBuilder, to: NodeRef<Channel>| {
                s.onsets(node, to, |_| true);
            }),
        }
    }
}

fn level_gain(name: &str) -> f32 {
    let db = crate::instruments::node::levels::of(name).unwrap_or(0.0);
    // Keep catalogue levels reasonable inside composed scores.
    10.0f32.powf((db.clamp(-12.0, 12.0)) / 20.0)
}
