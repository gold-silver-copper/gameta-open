//! What a page can turn on an instrument, by a player's words: those that mean
//! the same wherever they are, and how an instrument's own are looked up.
//!
//! An instrument says them on its ports (`FORCE: Ratio = Held(0.4, 2.2, 1.0)
//! as "bow-force": "how hard the bow leans on the string"`): from that one line
//! come the setting, the gesture, the mark on a note, its bounds and its laws.

use crate::song::PortSpec;

/// A word more than one instrument has: in what it is counted, and what it
/// does, everywhere. (An instrument that has one says the word and no more.)
pub const COMMON: &[(&str, &str, &str)] = &[
    (
        "vibrato",
        "Ratio",
        "how wide the pitch is rocked: 0 is still, 1 the player's own",
    ),
    (
        "vibrato-speed",
        "Ratio",
        "how quick the pitch is rocked, times the player's own",
    ),
    (
        "slide",
        "Seconds",
        "how long the way is from a note to one slurred to it",
    ),
    (
        "air",
        "Ratio",
        "how much breath or bow noise is heard, times the player's own",
    ),
    (
        "unsteady",
        "Ratio",
        "how far hands and lips drift, times the player's own: 0 is dead still",
    ),
    (
        "away",
        "Ratio",
        "how far it is turned from the listener: 0 at them, 1 behind",
    ),
    (
        "growl",
        "Ratio",
        "how much the throat rattles in it: 0 none, 1 all of it",
    ),
    (
        "breath",
        "Ratio",
        "how hard it is blown: 1 is the player's own",
    ),
    (
        "embouchure",
        "Ratio",
        "the lips: loose at -1, tight at 1, 0 the player's own",
    ),
    (
        "mute",
        "Ratio",
        "how much is laid on what sounds: 0 nothing, 1 all of it",
    ),
    (
        "damp",
        "Ratio",
        "how soon it is stopped from ringing: 0 rings on, 1 at once",
    ),
    ("ring", "Ratio", "how long it rings, times its own"),
    (
        "bright",
        "Ratio",
        "its top: dark at -1, 0 its own, bright at 1",
    ),
    (
        "pedal",
        "Ratio",
        "the right pedal: 0 up, 1 down, halfway the dampers brush",
    ),
    (
        "hammer",
        "Ratio",
        "how hard what strikes is, times its own: hammer, mallet or stick",
    ),
    (
        "knock",
        "Ratio",
        "how loud its mechanism is heard, times its own",
    ),
    ("age", "Ratio", "new at -1, 0 its own, worn out at 1"),
    (
        "tremolo",
        "Ratio",
        "how deep its loudness swings: 0 not at all, 1 to nothing",
    ),
    (
        "tremolo-speed",
        "Ratio",
        "how quick its loudness swings, times its own",
    ),
    (
        "strike",
        "Ratio",
        "where it is struck: -1 at its edge or end, thin, 0 its own, 1 further in, round",
    ),
    (
        "bite",
        "Ratio",
        "how sharply it rings where its top is cut: -1 not at all, 0 its own, 1 most",
    ),
    (
        "opens",
        "Ratio",
        "how far a stroke opens its top before it shuts again, times its own",
    ),
    (
        "drive",
        "Db",
        "how hard it is driven into what breaks it, from its own",
    ),
    ("tune", "Semitones", "half steps off its own tuning"),
    (
        "attack",
        "Ratio",
        "how a note begins: -1 let in softly, 0 its own way, 1 as hard as it goes",
    ),
    (
        "kick-tune",
        "Semitones",
        "half steps off the kick's own tuning",
    ),
    (
        "snare-tune",
        "Semitones",
        "half steps off the snare's own tuning",
    ),
    (
        "hats-tune",
        "Semitones",
        "half steps off the hi-hat's own tuning",
    ),
    (
        "toms-tune",
        "Semitones",
        "half steps off the toms' own tuning",
    ),
    (
        "cymbals-tune",
        "Semitones",
        "half steps off the cymbals' own tuning (low is big, high is small)",
    ),
    (
        "clap-tune",
        "Semitones",
        "half steps off the clap and hand drums' own tuning",
    ),
    ("kick-level", "Db", "how loud the kick sits in the kit"),
    ("snare-level", "Db", "how loud the snare sits in the kit"),
    ("hats-level", "Db", "how loud the hi-hat sits in the kit"),
    ("toms-level", "Db", "how loud the toms sit in the kit"),
    ("cymbals-level", "Db", "how loud the cymbals sit in the kit"),
    (
        "clap-level",
        "Db",
        "how loud the clap and hand drums sit in the kit",
    ),
    (
        "scoop",
        "Ratio",
        "how far from under a note it is come to, times its player's own",
    ),
    ("release", "Ratio", "how long it takes to go, times its own"),
    (
        "trim",
        "Db",
        "how loud it is against its own, after all it does",
    ),
    (
        "spread",
        "Ratio",
        "how far apart its voices are, times its own",
    ),
];

/// What a word on a port does, in a line.
pub fn says(p: &PortSpec) -> &'static str {
    let common = || COMMON.iter().find(|w| w.0 == p.word).map(|w| w.2);
    if p.says.is_empty() {
        common().unwrap_or("")
    } else {
        p.says
    }
}

/// What is wrong with a word on a port, if anything: one that is common has the
/// unit all others have, and no meaning of its own; any other says what it
/// does; and it is spelt as a page spells.
pub fn fault(p: &PortSpec) -> Option<String> {
    // (By habit is under all that a page can say, and only then.)
    if (p.default < p.least) != !p.habit.is_empty() {
        return Some(format!(
            "`{}`: its own is under {} and it says what a player does then, or neither",
            p.word, p.least
        ));
    }
    let spelt = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if !p.word.starts_with(|c: char| c.is_ascii_lowercase()) || !p.word.chars().all(spelt) {
        return Some(format!("`{}` is no word of a page", p.word));
    }
    match COMMON.iter().find(|w| w.0 == p.word) {
        Some((w, unit, _)) if *unit != p.unit => Some(format!(
            "`{w}` is counted in {unit} everywhere, not in {}",
            p.unit
        )),
        Some((w, _, says)) if !p.says.is_empty() => Some(format!(
            "`{w}` means \"{says}\" everywhere: it has no other meaning here"
        )),
        None if p.says.is_empty() => Some(format!("`{}` does not say what it does", p.word)),
        _ => None,
    }
}
