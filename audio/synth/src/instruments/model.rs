//! The modelled instruments, as a song names them: each one's name, its
//! strokes (the letters patterns write them with) and whether it plays
//! the scale. What a stroke sounds like is in `modelled` (the struck,
//! plucked and blown bodies).

/// The words the rack's drums speak, each paired with the name a player
/// says (`(word, name)`), in order: a drum stroke of a rack kit is its
/// place here.
pub const KIT_PIECES: [(&str, &str); 45] = [
    ("k", "kick"),
    ("s", "snare"),
    ("h", "hat"),
    ("o", "open hat"),
    ("b", "brush"),
    ("c", "cowbell"),
    ("rd", "ride"),
    ("cl", "clap"),
    ("sh", "shaker"),
    ("cr", "crash"),
    ("ch", "china"),
    ("t1", "high tom"),
    ("t2", "middle tom"),
    ("t3", "floor tom"),
    ("boom", "boom"),
    ("g", "ghost snare"),
    ("ak", "break kick"),
    ("as", "break snare"),
    ("ag", "break ghost"),
    ("ar", "break ride"),
    ("timp", "kettle drum"),
    ("war", "war drum"),
    ("dha", "dha"),
    ("dhin", "dhin"),
    ("na", "na"),
    ("tin", "tin"),
    ("ta", "ta"),
    ("tun", "tun"),
    ("ge", "ge"),
    ("ke", "ke"),
    ("dhi", "dhi"),
    ("ti", "ti"),
    ("te", "te"),
    ("re", "re"),
    ("dum", "doum"),
    ("tek", "tek"),
    ("ka", "ka"),
    ("sl", "darbuka slap"),
    ("bom", "bodhran"),
    ("tap", "bodhran tap"),
    ("rim", "bodhran rim"),
    ("dhe", "dhe"),
    ("tak", "tak"),
    ("dung", "dung"),
    ("ket", "ket"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Conga,
    Bongo,
    Cowbell,
    Clave,
    Guiro,
    Bass,
    Tabla,
    Tanpura,
    Sitar,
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
    Acid,
    Stab,
    Sub,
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
    Pad,
    Kit,
    Reese,
    Lead,
    Timpani,
    /// Orchestral kettle drums (timpani + war drum), addressed by piece
    /// without rock-kit drums.
    Kettles,
}

impl Model {
    /// Every modelled instrument, in the order the list shows them.
    pub const ALL: [Model; 42] = [
        Model::Conga,
        Model::Bongo,
        Model::Cowbell,
        Model::Clave,
        Model::Guiro,
        Model::Bass,
        Model::Tabla,
        Model::Tanpura,
        Model::Sitar,
        Model::Kethuk,
        Model::Kendang,
        Model::Gankogui,
        Model::Axatse,
        Model::Kagan,
        Model::Kidi,
        Model::Sogo,
        Model::Atsimevu,
        Model::Kick,
        Model::Clap,
        Model::Hat,
        Model::OpenHat,
        Model::Acid,
        Model::Stab,
        Model::Sub,
        Model::Tapan,
        Model::Darbuka,
        Model::Cajon,
        Model::Palmas,
        Model::Surdo,
        Model::Caixa,
        Model::Tamborim,
        Model::Agogo,
        Model::Chocalho,
        Model::Repinique,
        Model::Woodblock,
        Model::Mokugyo,
        Model::Pad,
        Model::Kit,
        Model::Reese,
        Model::Lead,
        Model::Timpani,
        Model::Kettles,
    ];

    pub fn name(self) -> &'static str {
        use Model::*;
        match self {
            Conga => "conga",
            Bongo => "bongo",
            Cowbell => "cowbell",
            Clave => "clave",
            Guiro => "guiro",
            Bass => "bass",
            Tabla => "tabla",
            Tanpura => "tanpura",
            Sitar => "sitar",
            Kethuk => "kethuk",
            Kendang => "kendang",
            Gankogui => "gankogui",
            Axatse => "axatse",
            Kagan => "kagan",
            Kidi => "kidi",
            Sogo => "sogo",
            Atsimevu => "atsimevu",
            Kick => "kick",
            Clap => "clap",
            Hat => "hat",
            OpenHat => "open hat",
            Acid => "acid",
            Stab => "stab",
            Sub => "sub",
            Tapan => "tapan",
            Darbuka => "darbuka",
            Cajon => "cajon",
            Palmas => "palmas",
            Surdo => "surdo",
            Caixa => "caixa",
            Tamborim => "tamborim",
            Agogo => "agogo",
            Chocalho => "chocalho",
            Repinique => "repinique",
            Woodblock => "woodblock",
            Mokugyo => "mokugyo",
            Pad => "pad",
            Kit => "drum kit",
            Reese => "reese bass",
            Lead => "synth lead",
            Timpani => "timpani",
            Kettles => "kettle drums",
        }
    }

    /// The family of what it models ([`crate::instruments::Family`]), if it plays the
    /// scale. What plays strokes only (None) is a kit or percussion by
    /// its pieces.
    pub fn family(self) -> Option<crate::instruments::Family> {
        use crate::instruments::Family as F;
        use Model::*;
        Some(match self {
            Conga | Bongo | Cowbell | Clave | Guiro | Tabla | Kethuk | Kendang | Gankogui
            | Axatse | Kagan | Kidi | Sogo | Atsimevu | Kick | Clap | Hat | OpenHat | Tapan
            | Darbuka | Cajon | Palmas | Surdo | Caixa | Tamborim | Agogo | Chocalho
            | Repinique | Woodblock | Mokugyo | Kit | Kettles => return None,
            Timpani => F::Membrane,
            Bass => F::Plucked,
            Tanpura | Sitar => F::Jawari,
            Acid | Stab | Sub | Pad | Reese | Lead => F::Synth,
        })
    }

    /// How many strokes it has.
    pub fn stroke_count(self) -> usize {
        self.strokes().chars().count().max(1)
    }

    /// Its strokes, one letter each, as patterns write them (uppercase = accented).
    pub fn strokes(self) -> &'static str {
        use Model::*;
        match self {
            Conga | Bongo => "osmht",
            Cowbell => "mb",
            Guiro => "ls",
            Bass => "xm",
            Tabla => "ahtingke",
            Kendang => "dtkb",
            Gankogui | Agogo => "lh",
            Axatse => "xd",
            Kagan | Kidi => "op",
            Sogo => "opb",
            Atsimevu => "ospgk",
            Hat => "xo",
            Acid => "xa",
            Tapan => "bs",
            Darbuka => "dtk",
            Cajon => "bst",
            Palmas => "fs",
            Surdo => "om",
            Caixa => "xg",
            Tamborim => "xm",
            Repinique => "os",
            Woodblock => "hl",
            Kit => "ksghorcxt",
            Timpani => "xrm",
            Kettles => "krw",
            _ => "x",
        }
    }

    pub fn stroke_name(self, stroke: u8) -> char {
        self.strokes()
            .chars()
            .nth(usize::from(stroke))
            .unwrap_or('x')
    }

    /// Stroke `stroke` in a word a player would say ("snare", "open hat",
    /// "slap").
    pub fn stroke_word(self, stroke: u8) -> &'static str {
        use Model::*;
        let c = self.stroke_name(stroke);
        match (self, c) {
            (Kit, 'k') => "kick",
            (Kit, 's') => "snare",
            (Kit, 'g') => "ghost",
            (Kit, 'h') | (Hat, 'x') => "hat",
            (Kit, 'o') | (Hat, 'o') => "open hat",
            (Kit, 'r') => "ride",
            (Kit, 'c') => "crash",
            (Kit, 'x') => "china",
            (Kit, 't') => "tom",
            (Timpani, 'x') => "hit",
            (Timpani, 'r') => "roll",
            (Timpani, 'm') => "muted",
            (Kettles, 'k') => "kettle drum",
            (Kettles, 'r') => "kettle roll",
            (Kettles, 'w') => "war drum",
            (Tabla, 'a') => "dha",
            (Tabla, 'h') => "dhin",
            (Tabla, 't') => "ta",
            (Tabla, 'i') => "tin",
            (Tabla, 'n') => "na",
            (Tabla, 'g') => "ge",
            (Tabla, 'k') => "ke",
            (Tabla, 'e') => "te",
            (Conga | Bongo, 'o') => "open",
            (Conga | Bongo, 's') => "slap",
            (Conga | Bongo, 'm') => "muted",
            (Conga | Bongo, 'h') => "heel",
            (Conga | Bongo, 't') => "tip",
            (Cowbell, 'm') => "mouth",
            (Cowbell, 'b') => "body",
            (Guiro, 'l') => "long",
            (Guiro, 's') => "short",
            (Kendang, 'd') => "dhe",
            (Kendang, 't') => "tak",
            (Kendang, 'k') => "ket",
            (Kendang, 'b') => "bass",
            (Gankogui | Agogo, 'l') => "low bell",
            (Gankogui | Agogo, 'h') => "high bell",
            (Axatse, 'x') => "shake",
            (Axatse, 'd') => "down",
            (Kagan | Kidi | Sogo | Atsimevu | Surdo | Repinique, 'o') => "open",
            (Kagan | Kidi | Sogo, 'p') => "press",
            (Sogo, 'b') => "bounce",
            (Atsimevu, 's') => "slap",
            (Atsimevu, 'p') => "press",
            (Atsimevu, 'g') => "shell",
            (Atsimevu, 'k') => "rim",
            (Acid, 'a') => "accent",
            (Tapan, 'b') => "boom",
            (Tapan, 's') => "switch",
            (Darbuka, 'd') => "doum",
            (Darbuka, 't') => "tek",
            (Darbuka, 'k') => "ka",
            (Cajon, 'b') => "bass",
            (Cajon, 's') => "slap",
            (Cajon, 't') => "tip",
            (Palmas, 'f') => "loud clap",
            (Palmas, 's') => "soft clap",
            (Surdo, 'm') => "muted",
            (Caixa, 'g') => "ghost",
            (Tamborim, 'm') => "muted",
            (Repinique, 's') => "slap",
            (Woodblock, 'h') => "high",
            (Woodblock, 'l') => "low",
            (_, 'm') => "muted",
            _ if self.pitched() => "note",
            _ => "hit",
        }
    }

    /// What it is, in plain words (at most [`crate::instruments::SAYS_MAX`] letters).
    pub fn says(self) -> &'static str {
        match self {
            Model::Conga => "a tall Cuban hand drum: open tones, slaps and muffled taps",
            Model::Bongo => "small high Cuban hand drums: quick open tones and slaps",
            Model::Cowbell => "a metal clank, open at the mouth or short on the body",
            Model::Clave => "two hardwood sticks knocked together: one high sharp click",
            Model::Guiro => "a ridged gourd scraped with a stick: long or short rasps",
            Model::Bass => "a plucked low string with a round hum under it, or muted",
            Model::Tabla => "Indian hand drums: one high and ringing, one low and bending",
            Model::Tanpura => "a long buzzing drone string, plucked and left for seconds",
            Model::Sitar => "a buzzing plucked Indian string, monophonic",
            Model::Kethuk => "a small flat pot gong of the gamelan: a short dull tok",
            Model::Kendang => "a two-headed gamelan hand drum: low thuds and sharp slaps",
            Model::Gankogui => "a Ghanaian iron double bell: a low and a high clang",
            Model::Axatse => "a Ghanaian gourd rattle wrapped in beads, shaken or struck",
            Model::Kagan => "the smallest, highest Ghanaian stick drum, short and dry",
            Model::Kidi => "a mid-sized Ghanaian stick drum: open or pressed notes",
            Model::Sogo => "a lower Ghanaian stick drum: open, pressed or bounced",
            Model::Atsimevu => "the tall Ghanaian master drum: hands, rim taps, rising notes",
            Model::Kick => "a low electronic thud that drops in pitch fast",
            Model::Clap => "a machine's hands struck together, several a moment apart",
            Model::Hat => "a short metallic tick, or a longer hiss played open",
            Model::OpenHat => "a metallic hiss that rings on for a moment",
            Model::Acid => "a squelchy synth line: each note snaps open, more on accents",
            Model::Stab => "a short bright synth chord, hit and gone",
            Model::Sub => "a pure deep hum held for the note's length, no edge at all",
            Model::Tapan => "a big two-sided Balkan drum: a deep boom and a thin tick",
            Model::Darbuka => "a goblet hand drum: a deep centre note and sharp rim snaps",
            Model::Cajon => "a wooden box sat on and slapped: a low thud, a snappy crack",
            Model::Palmas => "flamenco handclaps: one loud and bright, one soft and hollow",
            Model::Surdo => "the big low samba drum: a long boom or a muffled thud",
            Model::Caixa => "a samba snare drum: a buzzing crack and soft ghost taps",
            Model::Tamborim => "a tiny high samba frame drum hit with a stick, very short",
            Model::Agogo => "a Brazilian pair of iron bells, low and high, pitched up",
            Model::Chocalho => "a samba shaker of metal jingles: a bright rattle",
            Model::Repinique => "a high samba drum played with a stick: open notes and slaps",
            Model::Woodblock => "a hollow block of wood: a high or a low knock, very short",
            Model::Mokugyo => "a hollow wooden fish from Buddhist temples: a round knock",
            Model::Pad => "a soft synth chord wash: slow attack, long release",
            Model::Kit => "a studio set of drums: full kick, mid snare, clear cymbals",
            Model::Reese => "a low growl that opens a little at the start of each note",
            Model::Lead => "a bright hollow lead voice with strong vibrato",
            Model::Timpani => "a kettle drum tuned to a note: a deep round boom or roll",
            Model::Kettles => "orchestral timpani and war drum, tuned, no rock kit",
        }
    }

    /// What it is for in a band.
    pub fn role(self) -> crate::instruments::Kind {
        use crate::instruments::Kind;
        match self {
            m if !m.pitched() => Kind::Drums,
            Model::Bass | Model::Sub | Model::Reese | Model::Acid => Kind::Bass,
            Model::Lead | Model::Sitar => Kind::Lead,
            Model::Pad | Model::Tanpura => Kind::Pad,
            m if m.chordal() => Kind::Chords,
            _ => Kind::Colour,
        }
    }

    /// Whether it plays the piece's scale.
    pub fn pitched(self) -> bool {
        self.family().is_some()
    }

    /// It plays chords rather than single notes.
    pub fn chordal(self) -> bool {
        matches!(self, Model::Stab | Model::Pad)
    }
}
