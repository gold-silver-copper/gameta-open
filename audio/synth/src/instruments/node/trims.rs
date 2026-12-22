//! A kit's own trims, piece by piece: each piece's level (dB) and tuning
//! (semitones), by its place among the kit's pieces, set when the kit is
//! made ([`PieceTrims::set`], through each kit's `trim`). Constant for the
//! song, and on top of the kit's group ports (which move a whole group).

/// The most pieces a kit has a trim for: every drum word of the machine
/// ([`crate::instruments::KIT_PIECES`], 45) and every piece of a modelled kit.
pub const MOST_PIECES: usize = 64;

/// The loudest and softest a piece is trimmed (dB), and the furthest it is
/// tuned (semitones).
pub const LEVELS: (f32, f32) = (-60.0, 12.0);
pub const TUNES: f32 = 24.0;

/// Every piece's level and tuning: none moved as made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceTrims {
    level: [f32; MOST_PIECES],
    tune: [f32; MOST_PIECES],
}

impl PieceTrims {
    pub const NONE: PieceTrims = PieceTrims {
        level: [0.0; MOST_PIECES],
        tune: [0.0; MOST_PIECES],
    };

    /// Piece `at` (called `name`, for the refusal) at `db` and `semitones`;
    /// refused in words where there is no such place or a value is out of
    /// range.
    pub fn set(
        mut self,
        at: usize,
        name: &str,
        db: f32,
        semitones: f32,
    ) -> Result<PieceTrims, String> {
        if !(db.is_finite() && (LEVELS.0..=LEVELS.1).contains(&db)) {
            return Err(format!(
                "a piece's level is {} to {} dB: \"{name}\" at {db}",
                LEVELS.0, LEVELS.1
            ));
        }
        if !(semitones.is_finite() && semitones.abs() <= TUNES) {
            return Err(format!(
                "a piece's tuning is -{TUNES} to {TUNES} semitones: \"{name}\" at {semitones}"
            ));
        }
        let (Some(l), Some(t)) = (self.level.get_mut(at), self.tune.get_mut(at)) else {
            return Err(format!("no piece \"{name}\" to trim"));
        };
        (*l, *t) = (db, semitones);
        Ok(self)
    }

    /// Piece `at`'s level and tuning (dB, semitones).
    pub fn of(&self, at: usize) -> (f32, f32) {
        (
            self.level.get(at).copied().unwrap_or(0.0),
            self.tune.get(at).copied().unwrap_or(0.0),
        )
    }

    /// Piece `at`'s level as a gain.
    pub fn gain(&self, at: usize) -> f32 {
        super::gain(self.of(at).0)
    }

    /// Piece `at`'s tuning in semitones.
    pub fn semitones(&self, at: usize) -> f32 {
        self.of(at).1
    }
}

/// A kit's group ports as given (the levels in dB, the tunings in
/// semitones, block rate): each group's level as a factor into `levels` and
/// its tuning, -12 to 12 semitones (none for no number: 0) as `tuned` has
/// it, into `tunes`. One home for every kit kind's groups.
pub(super) fn groups(
    (db, semitones): (&[f32], &[f32]),
    (levels, tunes): (&mut [f32], &mut [f32]),
    tuned: impl Fn(f32) -> f32,
) {
    for (l, db) in levels.iter_mut().zip(db) {
        *l = super::gain(*db);
    }
    for (t, st) in tunes.iter_mut().zip(semitones) {
        let st = if st.is_finite() {
            st.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        *t = tuned(st);
    }
}

/// A tuning in semitones as a ratio of frequencies.
pub(super) fn ratio(semitones: f32) -> f32 {
    (semitones / 12.0).exp2()
}
