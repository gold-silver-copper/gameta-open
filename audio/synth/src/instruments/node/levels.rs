//! Every catalogue row's own level on a strip (dB), authored so that the
//! rows of a role sound about as loud as each other through the desk:
//! measured once on each row's tour phrase and set to bring it to the same
//! loudness ([`TARGET`]); the catalogue's law holds each role's spread. What a page
//! can hire is made loud enough to need no more than 10 dB here: a fader ends at 24,
//! and a page says its own level on top.

/// The loudness every row's tour phrase is brought near (LUFS, through a
/// strip and the master).
pub const TARGET: f32 = -20.0;

/// Each row's level, by its name.
pub const LEVELS: &[(&str, f32)] = &[
    ("harmonica", 2.8),
    ("sitar", 0.5),
    ("tanpura", 2.7),
    ("bass", -2.8),
    ("upright", -4.8),
    ("pluck", -2.8),
    ("strings", 4.7),
    ("glass", 1.4),
    ("sub", -6.4),
    ("subbass", -3.7),
    ("acid", -5.0),
    ("picked bass", 9.9),
    ("808 bass", -2.8),
    ("long 808", -2.8),
    ("808 spinz", -2.8),
    ("808 zay", -2.8),
    ("808 glide", -2.8),
    ("808 blown", -2.8),
    ("808 screw", -2.8),
    ("reese bass", -0.9),
    ("square lead", -4.5),
    ("saw lead", -1.2),
    ("harpsichord", 1.9),
    ("saw pluck", -0.1),
    ("clean keys", 6.9),
    ("supersaw lead", -1.9),
    ("supersaw pad", 5.0),
    ("violin", -1.0),
    ("viola", 8.2),
    ("cello", 3.0),
    ("double bass", -3.2),
    ("fiddle", -1.0),
    ("bowed low", 0.0),
    ("horn", 5.5),
    ("trumpet", 5.3),
    ("trombone", 7.1),
    ("tuba", 2.9),
    ("clarinet", 2.7),
    ("oboe", 4.7),
    ("flute", 3.6),
    ("bansuri", 4.6),
    ("ney", 4.1),
    ("gaida", 3.6),
    ("organ", -6.2),
    ("organ pads", 2.8),
    ("organ pedal", 4.8),
    ("choir", 6.1),
    ("choir pads", 5.6),
    ("chant", 0.9),
    ("diva", 7.2),
    ("deejay", 6.3),
    ("dark choir", 0.5),
    ("dub vocal", 1.5),
    ("howl", 6.4),
    ("monks", 2.1),
    ("witch voice", 0.1),
    ("chip pulse", -2.5),
    ("triangle bass", -0.1),
    ("oud", 8.4),
    ("kanun", 7.7),
    ("tres", 8.9),
    ("tambura", 5.7),
    ("nylon guitar", 9.5),
    ("marimba", 4.8),
    ("vibes", 2.6),
    ("glockenspiel", -4.5),
    ("balafon", 3.6),
    ("saron", 3.7),
    ("bonang", 3.8),
    ("kenong", -0.5),
    ("kempul", 0.3),
    ("gong", 1.0),
    ("tam-tam", 0.5),
    ("bell", 1.6),
    ("temple bell", -2.5),
    ("bowl", -5.7),
    ("epiano", -6.6),
    ("worn keys", -6.6),
    ("music box", -10.0),
    ("steel pan", 3.6),
    ("tubular bells", 1.7),
    ("kora", 2.6),
    ("koto", 3.3),
    ("clavinet", 2.5),
    ("accordion", 0.8),
    ("master accordion", 4.3),
    ("bandoneon", 4.5),
    ("erhu", 1.9),
    ("shakuhachi", 4.0),
    ("theremin", -3.9),
    ("talkbox", -2.9),
    ("fm bass", -2.8),
    ("tonewheels", -0.5),
    ("tumbao bass", -2.6),
    ("struck tanpura", 22.8),
    ("struck sitar", 19.3),
    ("struck acid", -5.5),
    ("stab", 8.4),
    ("struck sub", -7.7),
    ("struck pad", 13.6),
    ("struck reese", 2.3),
    ("synth lead", 0.0),
    ("timpani", -8.4),
    ("grand piano", 0.7),
    ("chip kit", -3.3),
    ("conga", -0.6),
    ("bongo", 1.8),
    ("cowbell", -3.2),
    ("clave", 0.3),
    ("guiro", 14.9),
    ("struck tabla", -6.1),
    ("kethuk", 3.8),
    ("kendang", -0.6),
    ("gankogui", -6.4),
    ("axatse", 12.2),
    ("kagan", -0.4),
    ("kidi", -1.7),
    ("sogo", -4.1),
    ("atsimevu", -4.0),
    ("kick", -6.3),
    ("clap", 7.2),
    ("hat", 7.8),
    ("open hat", 4.9),
    ("tapan", -3.3),
    ("struck darbuka", -0.2),
    ("cajon", 3.5),
    ("palmas", 15.2),
    ("surdo", -5.8),
    ("caixa", 5.2),
    ("tamborim", 3.9),
    ("agogo", -7.1),
    ("chocalho", 11.3),
    ("repinique", -3.8),
    ("woodblock", 5.9),
    ("mokugyo", 2.5),
    ("drum kit", -6.4),
    ("kettle drums", -7.5),
    ("deep kit", -7.1),
    ("snap kit", -5.4),
    ("break kit", -5.1),
    ("drum machine", -10.1),
    ("dark pads", 0.0),
    ("air pads", 0.0),
    ("gabber kick", -10.1),
    ("hard kick", -12.9),
    ("boom kick", -9.7),
    ("punch kick", -10.1),
    ("distorted punch kick", -13.0),
    ("speedcore kick", -13.0),
    ("terror kick", -9.9),
    ("noise riser", -8.5),
    ("whistle riser", -15.2),
    ("air-raid siren", 0.5),
    ("rave siren", -4.5),
    ("tabla", -14.4),
    ("darbuka", -10.3),
    ("bodhran", -6.8),
    ("kendhang", -9.7),
    ("guitar", -9.3),
    ("thall", -5.0),
    ("eight string", -9.9),
    ("baritone", -9.2),
    ("djent", -8.5),
    ("sludge", -9.5),
    ("scooped", -8.9),
    ("lead", -9.3),
    ("picked lead", -9.2),
    ("lead guitar", -9.3),
    ("clean", -9.9),
    ("bassgtr", -10.7),
    ("darkpad", -2.7),
    ("pad", -0.3),
    ("wobble bass", -12.7),
    ("growl bass", -15.1),
    ("kit", -3.0),
    ("tight kit", -3.5),
    ("metal kit", -3.0),
    ("garage kit", -6.7),
    ("studio kit", -3.3),
    ("808", -3.4),
    ("909", -4.2),
];

/// How much louder at the source some rows are than they were when tapes were first
/// made with them (dB). A take turns them down by it, so that how hard its compressor
/// grips is not up to how loud a row happens to be made.
pub const RAISED: &[(&str, f32)] = &[
    ("glass", 12.0),
    ("harpsichord", 12.0),
    ("clavinet", 12.0),
    ("tonewheels", 12.0),
    ("tambura", 6.0),
    ("nylon guitar", 12.0),
    ("organ", 12.0),
    ("organ pads", 12.0),
    ("choir pads", 12.0),
    ("chant", 12.0),
    ("dark choir", 12.0),
    ("dub vocal", 12.0),
    ("monks", 12.0),
    ("witch voice", 12.0),
];

/// How much louder row `name` is made than it was (dB).
pub fn raised(name: &str) -> f32 {
    let row = RAISED.iter().find(|(n, _)| *n == name);
    row.map_or(0.0, |(_, db)| *db)
}

/// How worn a tape is where [`OFF_TAPE`] says what it makes of a row.
pub const WORN: [f32; 3] = [0.3, 0.6, 0.85];

/// How much louder a row comes off a tape than a saw lead that went on as loud (dB), at
/// each of [`WORN`]: what is quiet for its notes is lifted by it, what is loud squashed.
/// (Measured on one tune, at ordinary strength. A row that is not here is as a saw.)
pub const OFF_TAPE: &[(&str, [f32; 3])] = &[];

/// The same at any wear: between two that were measured, in between.
pub fn off_tape(name: &str, worn: f32) -> f32 {
    let Some((_, [a, b, c])) = OFF_TAPE.iter().find(|(n, _)| *n == name) else {
        return 0.0;
    };
    let [x, y, z] = WORN;
    let between = |(x, a): (f32, f32), (y, b): (f32, f32)| {
        a + (b - a) * ((worn - x) / (y - x)).clamp(0.0, 1.0)
    };
    match worn < y {
        true => between((x, *a), (y, *b)),
        false => between((y, *b), (z, *c)),
    }
}

/// Row `name`'s level, if it has one.
pub fn of(name: &str) -> Option<f32> {
    LEVELS.iter().find(|(n, _)| *n == name).map(|(_, db)| *db)
}
