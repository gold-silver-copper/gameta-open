//! What the game keeps between runs, in one small file in its data folder
//! (`window::data_dir`, `kept.txt`): whether the controls card has
//! been shown (it opens at the first start), the best time a run was
//! cleared in, and the profile's settings (`Prefs`: they are the player's,
//! not any world's). A line a key and its value; a file that can't be read
//! is left alone for the rest of the session.

use std::path::PathBuf;

/// The profile's settings, changed on the title's settings screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prefs {
    /// The whole mix's loudness, 0 to 1.
    pub volume: f32,
    /// The camera stays on the player: it does not lead toward the cursor.
    pub steady: bool,
    /// How many times the interface is enlarged; 0, as the window's own
    /// scale factor says.
    pub scale: u32,
    /// The interface brighter, on solid backing.
    pub contrast: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            volume: 1.0,
            steady: false,
            scale: 0,
            contrast: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Kept {
    pub seen_card: bool,
    /// The best cleared time (s).
    pub best_s: Option<f32>,
    pub prefs: Prefs,
    pub(crate) read_only: bool,
}

fn path() -> Option<PathBuf> {
    Some(window::data_dir("gunfight")?.join("kept.txt"))
}

impl Kept {
    pub fn load() -> Self {
        path().map_or_else(Self::read_only, |p| Self::load_at(&p))
    }

    fn load_at(p: &std::path::Path) -> Self {
        match window::data::read_known(p) {
            Ok(Some(text)) => Self::read(&text),
            Ok(None) => Self::default(),
            Err(e) => {
                eprintln!("gunfight: cannot read {e}; preferences will not be saved");
                Self::read_only()
            }
        }
    }

    fn read_only() -> Self {
        Self {
            read_only: true,
            ..Self::default()
        }
    }

    /// What `text` keeps; a value that is not one is the default's.
    fn read(text: &str) -> Self {
        let mut kept = Self::default();
        let prefs = &mut kept.prefs;
        for (name, v) in window::data::pairs(text) {
            match name {
                "seen_card" => kept.seen_card = v == "true",
                // A time that is not one (NaN, infinite, not above none) is none.
                "best_s" => {
                    kept.best_s = window::data::number(v, f32::MIN_POSITIVE..=f32::MAX);
                }
                "volume" => {
                    prefs.volume = window::data::number(v, 0.0..=1.0).unwrap_or(prefs.volume);
                }
                "steady" => prefs.steady = v == "true",
                "scale" => prefs.scale = v.parse().ok().filter(|n| *n <= 4).unwrap_or(0),
                "contrast" => prefs.contrast = v == "true",
                _ => {}
            }
        }
        kept
    }

    fn text(&self) -> String {
        let Prefs {
            volume,
            steady,
            scale,
            contrast,
        } = self.prefs;
        let mut text = format!(
            "seen_card {}\nvolume {volume}\nsteady {steady}\nscale {scale}\ncontrast {contrast}\n",
            self.seen_card
        );
        if let Some(best) = self.best_s {
            text.push_str(&format!("best_s {best}\n"));
        }
        text
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        self.save_at(&path);
    }

    fn save_at(&self, path: &std::path::Path) {
        if !self.read_only
            && let Err(why) = window::data::write_whole(path, self.text().as_bytes())
        {
            eprintln!("gunfight: {}: {why} (nothing kept)", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_preferences_survive_a_settings_change() {
        let path = std::env::temp_dir().join(format!("gunfight-kept-{}", std::process::id()));
        let mut kept = Kept::load_at(&path);
        kept.best_s = Some(42.0);
        kept.save_at(&path);
        assert_eq!(Kept::load_at(&path), kept);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.push(0xff);
        std::fs::write(&path, &bytes).unwrap();
        let mut fallback = Kept::load_at(&path);
        fallback.prefs.steady = true;
        fallback.save_at(&path);
        let after = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(after, bytes);
    }

    #[test]
    fn what_is_kept_reads_back_and_nonsense_is_the_default() {
        let kept = Kept {
            seen_card: true,
            best_s: Some(61.5),
            read_only: false,
            prefs: Prefs {
                volume: 0.3,
                steady: true,
                scale: 2,
                contrast: true,
            },
        };
        assert_eq!(Kept::read(&kept.text()), kept);
        assert_eq!(Kept::read(&Kept::default().text()), Kept::default());
        let odd = Kept::read("volume NaN\nscale 99\nsteady maybe\nvolume 7\n");
        assert_eq!(odd, Kept::default());
    }
}
