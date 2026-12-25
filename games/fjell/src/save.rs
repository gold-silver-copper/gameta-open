//! What fjell remembers between runs, in a small text file in the data
//! directory (`name value` lines, `window::data`): the seed, the settings
//! and the best runs.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub sensitivity: f32,
    pub invert: bool,
    pub fov: f32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            master: 0.8,
            music: 0.8,
            effects: 0.9,
            sensitivity: 1.0,
            invert: false,
            fov: 75.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub score: u32,
    pub summits: u32,
    pub climbed: f32,
    pub skied: f32,
    pub top_speed: f32,
    pub airtime: f32,
    pub seconds: f32,
    pub seed: u32,
    pub cause: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    pub seed: u32,
    pub settings: Settings,
    pub runs: Vec<Run>,
    storage: Storage,
}

#[derive(Clone, Debug, PartialEq)]
enum Storage {
    Memory,
    File(PathBuf),
    Unreadable,
}

/// Runs kept.
const KEEP: usize = 10;

impl Save {
    pub fn fresh(seed: u32) -> Save {
        Save {
            seed,
            settings: Settings::default(),
            runs: Vec::new(),
            storage: Storage::Memory,
        }
    }

    /// The state saved in the data directory, or a fresh one with `seed`
    /// when there is none. Never keep a write destination after a failed read.
    pub fn load(seed: u32) -> Save {
        match window::data_dir("fjell") {
            Some(dir) => Self::load_at(seed, dir.join("fjell.txt")),
            // (A browser keeps no files: there is nothing to fix or move.)
            None if window::scripted() || cfg!(target_family = "wasm") => Self::fresh(seed),
            None => Self::unreadable(seed),
        }
    }

    fn load_at(seed: u32, file: PathBuf) -> Save {
        let mut s = match window::data::read_known(&file) {
            Ok(Some(text)) => Self::parse(&text, seed),
            Ok(None) => Self::fresh(seed),
            Err(e) => {
                eprintln!("fjell: cannot read {e}");
                return Self::unreadable(seed);
            }
        };
        s.storage = Storage::File(file);
        s
    }

    fn unreadable(seed: u32) -> Save {
        Save {
            storage: Storage::Unreadable,
            ..Self::fresh(seed)
        }
    }

    pub fn read_failed(&self) -> bool {
        self.storage == Storage::Unreadable
    }

    pub fn parse(text: &str, seed: u32) -> Save {
        use window::data::number;
        let mut s = Save::fresh(seed);
        for (k, v) in window::data::pairs(text) {
            // A value that is not a number in its range (NaN, infinity,
            // nonsense) leaves the setting as it was: a broken file never
            // reaches the audio.
            let st = &mut s.settings;
            let f = |range, d: f32| number(v, range).unwrap_or(d);
            match k {
                "seed" => s.seed = v.parse().unwrap_or(seed),
                "master" => st.master = f(0.0..=1.0, st.master),
                "music" => st.music = f(0.0..=1.0, st.music),
                "effects" => st.effects = f(0.0..=1.0, st.effects),
                "sensitivity" => st.sensitivity = f(0.1..=4.0, st.sensitivity),
                "invert" => st.invert = v == "1",
                "fov" => st.fov = f(50.0..=110.0, st.fov),
                "run" => {
                    let parts: Vec<&str> = v.splitn(9, ' ').collect();
                    if let [score, summits, climbed, skied, top, air, secs, rseed, cause] =
                        parts.as_slice()
                    {
                        let n = |x: &str| number(x, 0.0..=f32::MAX).unwrap_or(0.0);
                        s.runs.push(Run {
                            score: score.parse().unwrap_or(0),
                            summits: summits.parse().unwrap_or(0),
                            climbed: n(climbed),
                            skied: n(skied),
                            top_speed: n(top),
                            airtime: n(air),
                            seconds: n(secs),
                            seed: rseed.parse().unwrap_or(0),
                            cause: cause.to_string(),
                        });
                    }
                }
                _ => {}
            }
        }
        s.runs.sort_by_key(|r| std::cmp::Reverse(r.score));
        s.runs.truncate(KEEP);
        s
    }

    pub fn text(&self) -> String {
        let st = &self.settings;
        let mut out = format!(
            "seed {}\nmaster {}\nmusic {}\neffects {}\nsensitivity {}\ninvert {}\nfov {}\n",
            self.seed,
            st.master,
            st.music,
            st.effects,
            st.sensitivity,
            u8::from(st.invert),
            st.fov
        );
        for r in &self.runs {
            out.push_str(&format!(
                "run {} {} {} {} {} {} {} {} {}\n",
                r.score,
                r.summits,
                r.climbed,
                r.skied,
                r.top_speed,
                r.airtime,
                r.seconds,
                r.seed,
                r.cause
            ));
        }
        out
    }

    /// Written whole or not at all: a crash while saving leaves the last save.
    pub fn store(&self) {
        if let Storage::File(p) = &self.storage
            && let Err(e) = window::data::write_whole(p, self.text().as_bytes())
        {
            eprintln!("fjell: cannot save to {}: {e}", p.display());
        }
    }

    /// Adds a finished run; earlier runs win ties, including at the cutoff.
    pub fn record(&mut self, run: Run) -> bool {
        let rank = self.runs.partition_point(|r| r.score >= run.score);
        if rank >= KEEP {
            return false;
        }
        self.runs.insert(rank, run);
        self.runs.truncate(KEEP);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_missing_or_readable_files_are_written() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("fjell-save-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("fjell.txt");
        let load = |seed| Save::load_at(seed, path.clone());
        load(42).store();
        let mut save = load(1);
        assert_eq!(save.seed, 42);
        save.settings.invert = true;
        save.store();
        assert_eq!(load(1), save);

        let mut bytes = fs::read(&path).unwrap();
        bytes.push(0xff);
        fs::write(&path, &bytes).unwrap();
        let mut fallback = load(1);
        assert!(fallback.read_failed());
        fallback.settings.music = 0.0;
        fallback.store();
        fallback.record(sample_run());
        fallback.store();
        let after = fs::read(&path).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(after, bytes);
    }

    #[test]
    fn earlier_runs_win_ties_at_the_cutoff() {
        let mut save = Save::fresh(42);
        for n in 0..=KEEP {
            let run = Run {
                cause: format!("run {n}"),
                ..sample_run()
            };
            let made_list = save.record(run.clone());
            assert_eq!(made_list, save.runs.contains(&run));
            assert_eq!(made_list, n < KEEP);
        }
    }

    #[test]
    fn round_trip() {
        let mut s = Save::fresh(42);
        s.settings.invert = true;
        s.record(sample_run());
        assert_eq!(Save::parse(&s.text(), 1), s);
    }

    fn sample_run() -> Run {
        Run {
            score: 900,
            summits: 3,
            climbed: 410.5,
            skied: 1200.0,
            top_speed: 31.0,
            airtime: 4.5,
            seconds: 600.0,
            seed: 42,
            cause: "buried by an avalanche".into(),
        }
    }

    /// A broken number in the file falls back to the default, never NaN.
    #[test]
    fn not_a_number_is_ignored() {
        let s = Save::parse("music NaN\neffects inf\nsensitivity -inf\nfov nan\n", 1);
        assert_eq!(s.settings, Settings::default());
    }
}
