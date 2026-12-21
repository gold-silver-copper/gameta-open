//! A film as text: a title, whether the clock ticks under the score, and its
//! shots in order, one a line.
//!
//! ```text
//! # a comment
//! title STUNDE NULL
//! tick on
//! bpm 125
//! music electro
//! # set                | bars | mood  | tint  | sepia | cut      | year | title              | line
//! zero.clock           | 4    | clock | steel | 0.6   | fade     |      | S T U N D E  N U L L | Germany, 1939 - 1945
//! borrego.afrika       | 4    | march | sepia | 0.4   | dissolve | 1941 | Afrika             | a panzer column halts at dusk
//! ```
//!
//! `grade clean` shows every shot as drawn (no newsreel wear or letterbox);
//! `music chip` plays the tracker score. A `cut` of `cut` is a hard cut.
//! `readout on` (or `off`) shows (or hides) the science films' live metrics.
//! An optional tenth field names the act's musical style (`music werk`).
//! `cut` may also be `morph` or `morphN`: the machines of two raymarched
//! shots blend over 2 (or N) bars while the camera glides between them.
//!
//! `bars` are the score's (72 bpm, 4/4); `mood` is one of clock, lament,
//! morning, dawn, elegy, march, battle, requiem, triumph; `tint` one of sepia,
//! steel, ash, ember; `cut` fade (up from black) or dissolve (from the shot
//! before). Fields are trimmed; the last three may be empty.

use cratesynth::score::Mood;
use crate::stage;

pub struct Shot {
    pub set: String,
    pub bars: u32,
    pub mood: Mood,
    pub tint: [f32; 3],
    pub sepia: f32,
    pub dissolve: bool,
    pub year: String,
    pub title: String,
    pub line: String,
    /// The act's musical style for scores that have them (`music werk`):
    /// the optional tenth field.
    pub style: String,
    /// Bars of shape-morph from the shot before (cut `morph` is 2 bars,
    /// `morph4` is 4): both shots' machines blend while the camera glides.
    pub morph: u32,
    /// `cut`: straight on from the shot before, no fade (the shot makes
    /// its own transition).
    pub hard: bool,
}

pub struct Movie {
    pub title: String,
    pub tick: bool,
    /// The score's tempo (`bpm 125`): a bar lasts 240 / bpm seconds.
    pub bpm: f32,
    /// Which score plays: the orchestra (the default) or `music electro`.
    pub electro: bool,
    /// `music werk`: DAS WERK's long score, by each shot's style.
    pub werk: bool,
    /// `music schwingung`: the score that sounds the scenes' own voices.
    pub schwingung: bool,
    /// `music lernen`: the score that hears the learning.
    pub lernen: bool,
    /// `music chip`: the tracker score of TERMINAL COLLECTIVE.
    pub chip: bool,
    /// `grade clean`: no newsreel wear.
    pub clean: bool,
    /// `readout on|off`: the science films' live metrics in the corner
    /// (None: each film's own default).
    pub readout: Option<bool>,
    pub shots: Vec<Shot>,
}

fn mood(s: &str) -> Result<Mood, String> {
    Ok(match s {
        "clock" => Mood::Clock,
        "lament" => Mood::Lament,
        "morning" => Mood::Morning,
        "dawn" => Mood::Dawn,
        "elegy" => Mood::Elegy,
        "march" => Mood::March,
        "battle" => Mood::Battle,
        "requiem" => Mood::Requiem,
        "triumph" => Mood::Triumph,
        _ => return Err(format!("no mood {s:?}")),
    })
}

fn tint(s: &str) -> Result<[f32; 3], String> {
    Ok(match s {
        "sepia" => stage::SEPIA,
        "steel" => stage::STEEL,
        "ash" => stage::ASH,
        "ember" => stage::EMBER,
        _ => return Err(format!("no tint {s:?}")),
    })
}

pub fn parse(text: &str) -> Result<Movie, String> {
    let mut movie = Movie { title: "film".into(), tick: false, bpm: cratesynth::score::BPM, electro: false, werk: false, schwingung: false, lernen: false, chip: false, clean: false, readout: None, shots: vec![] };
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let at = |e: String| format!("line {}: {e}", n + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(t) = line.strip_prefix("title ") {
            movie.title = t.trim().into();
            continue;
        }
        if let Some(t) = line.strip_prefix("bpm ") {
            movie.bpm = t.trim().parse().map_err(|_| at(format!("bpm {t:?}")))?;
            continue;
        }
        if let Some(t) = line.strip_prefix("music ") {
            movie.electro = t.trim() == "electro";
            movie.werk = t.trim() == "werk";
            movie.schwingung = t.trim() == "schwingung";
            movie.lernen = t.trim() == "lernen";
            movie.chip = t.trim() == "chip";
            continue;
        }
        if let Some(t) = line.strip_prefix("grade ") {
            movie.clean = t.trim() == "clean";
            continue;
        }
        if let Some(t) = line.strip_prefix("readout ") {
            movie.readout = Some(t.trim() == "on");
            continue;
        }
        if let Some(t) = line.strip_prefix("tick ") {
            movie.tick = t.trim() == "on";
            continue;
        }
        let f: Vec<&str> = line.split('|').map(str::trim).collect();
        let get = |i: usize| f.get(i).copied().unwrap_or("");
        if f.len() < 6 {
            return Err(at(format!("a shot needs at least 6 fields, not {}", f.len())));
        }
        movie.shots.push(Shot {
            set: get(0).into(),
            bars: get(1).parse().map_err(|_| at(format!("bars {:?}", get(1))))?,
            mood: mood(get(2)).map_err(at)?,
            tint: tint(get(3)).map_err(at)?,
            sepia: get(4).parse().map_err(|_| at(format!("sepia {:?}", get(4))))?,
            dissolve: get(5) == "dissolve",
            morph: match get(5) {
                "dissolve" | "fade" | "cut" => 0,
                "morph" => 2,
                c => match c.strip_prefix("morph").and_then(|n| n.parse().ok()) {
                    Some(n) => n,
                    None => return Err(at(format!("cut {c:?}: fade, dissolve, cut, morph or morphN"))),
                },
            },
            hard: get(5) == "cut",
            year: get(6).into(),
            title: get(7).into(),
            line: get(8).into(),
            style: get(9).into(),
        });
    }
    Ok(movie)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_film_in_movies_parses_and_names_real_sets() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("movies");
        let mut seen = 0;
        for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.extension().is_none_or(|x| x != "film") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            let movie = super::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            for s in &movie.shots {
                assert!(crate::sets::find(&s.set).is_some(), "{}: no set {}", path.display(), s.set);
            }
            seen += 1;
        }
        assert!(seen >= 2);
    }
}
