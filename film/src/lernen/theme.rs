//! LERNEN's leitmotif, and the melodic idea each scene makes of it. The
//! theme grows through the film as the network does: the title's one
//! neuron sings its single note, each later scene knows more of the theme
//! (more still as its accuracy rises), and the finale plays it whole.

/// The leitmotif: (semitones over the root, beats). Two phrases of two
/// bars: a question that climbs to the octave and falls back to the fifth,
/// and an answer that climbs past it and comes home on the octave.
pub const THEME: [(f32, f32); 15] = [
    (0.0, 1.0),
    (7.0, 1.0),
    (12.0, 1.5),
    (10.0, 0.5),
    (7.0, 1.0),
    (3.0, 1.0),
    (5.0, 1.0),
    (7.0, 1.0),
    (0.0, 1.0),
    (7.0, 1.0),
    (12.0, 1.5),
    (15.0, 0.5),
    (14.0, 1.0),
    (10.0, 1.0),
    (12.0, 2.0),
];

/// The question (the first phrase) and the answer.
const QUESTION: usize = 8;

/// A scene's melodic idea: its notes (semitones over the root, beats),
/// how many of them it knows at the start and once it has learned, and
/// the octave it sings in (semitones over the root).
pub struct Idea {
    pub notes: Vec<(f32, f32)>,
    pub first: usize,
    pub last: usize,
    pub octave: f32,
    /// A finale's: its last note falls on the shot's final downbeat, and holds.
    pub finale: bool,
}

impl Idea {
    /// The notes it plays at `accuracy` 0..1: the rest are rests.
    pub fn known(&self, accuracy: f32) -> usize {
        let grow = self.last.saturating_sub(self.first) as f32 * accuracy.clamp(0.0, 1.0);
        (self.first + grow.round() as usize).min(self.notes.len())
    }

    /// Its length in beats, whole bars of four.
    pub fn cycle(&self) -> f32 {
        let beats: f32 = self.notes.iter().map(|n| n.1).sum();
        (beats / 4.0).ceil().max(1.0) * 4.0
    }
}

/// The idea of instrument `scene` in its film's scene `index`: LERNEN's
/// (0..12), QUANTEN's and KOSMOS's of their own themes; None for another film's.
pub fn idea(scene: usize, index: usize) -> Option<Idea> {
    match scene {
        super::QUANTEN => quanten(index),
        super::KOSMOS => kosmos(index),
        _ => lernen(scene),
    }
}

fn make(notes: Vec<(f32, f32)>, first: usize, last: usize, octave: f32) -> Option<Idea> {
    Some(Idea { notes, first, last, octave, finale: false })
}

fn finale(notes: Vec<(f32, f32)>, octave: f32) -> Option<Idea> {
    let n = notes.len();
    Some(Idea { notes, first: n, last: n, octave, finale: true })
}

fn lernen(scene: usize) -> Option<Idea> {
    let question = || THEME.iter().take(QUESTION).copied();
    let answer = || THEME.iter().skip(QUESTION).copied();
    match scene {
        // The title: one neuron, one note, held a bar every two.
        0 => make(vec![(0.0, 4.0), (0.0, 4.0)], 1, 1, 12.0),
        // The Mark I: the theme's head, relay by relay.
        1 => make(question().take(3).map(|(n, _)| (n, 1.0)).collect(), 1, 3, 12.0),
        // The loss landscape: the question, slow as the land, low.
        2 => make(question().map(|(n, d)| (n, 2.0 * d)).collect(), 2, 8, 0.0),
        // The neural field: the choir sings the question.
        3 => make(question().collect(), 3, 8, 12.0),
        // The galaxies: the question upside down (about the octave),
        // twinkling slowly, high.
        4 => make(question().map(|(n, d)| (12.0 - n, 2.0 * d)).collect(), 3, 8, 24.0),
        // The cathedral: the whole theme as a chorale, two beats a note.
        5 => make(THEME.iter().map(|(n, _)| (*n, 2.0)).collect(), 6, 15, 12.0),
        // The cloth: the answer, plucked in eighths.
        6 => make(answer().map(|(n, _)| (n, 0.5)).collect(), 3, 7, 12.0),
        // The creatures: the question, syncopated.
        7 => make(question().zip([0.75, 0.75, 0.5, 1.0, 0.75, 0.75, 0.5, 1.0]).map(|((n, _), d)| (n, d)).collect(), 3, 8, 12.0),
        // The race: the answer in eighths, the engines' gears.
        8 => make(answer().map(|(n, _)| (n, 0.5)).collect(), 3, 7, 12.0),
        // The transformer: the whole theme, a syllable a note.
        9 => make(THEME.to_vec(), 4, 15, 12.0),
        // Diffusion: the whole theme, coming out of the noise.
        10 => make(THEME.to_vec(), 0, 15, 12.0),
        // Lenia: the whole theme, always.
        11 => finale(THEME.to_vec(), 12.0),
        _ => None,
    }
}

/// QUANTEN's leitmotif, for pure sines and bells: a question that rises
/// by the overtones to the ninth and settles on the third, and an answer
/// that climbs to the twelfth and comes home on the octave. Four bars.
pub const QUANTEN_THEME: [(f32, f32); 15] = [
    (0.0, 1.0),
    (7.0, 0.5),
    (12.0, 0.5),
    (14.0, 1.0),
    (12.0, 1.0),
    (7.0, 1.0),
    (9.0, 1.0),
    (4.0, 2.0),
    (0.0, 1.0),
    (7.0, 0.5),
    (12.0, 0.5),
    (16.0, 1.0),
    (19.0, 1.0),
    (14.0, 1.0),
    (12.0, 3.0),
];

/// Each QUANTEN scene's idea of its theme, after what its physics does.
fn quanten(index: usize) -> Option<Idea> {
    let theme = QUANTEN_THEME;
    let question = || theme.iter().take(QUESTION).copied();
    let answer = || theme.iter().skip(QUESTION).copied();
    match index {
        // The title: one pure tone, a state not yet anything else.
        0 => make(vec![(0.0, 4.0), (12.0, 4.0)], 1, 1, 12.0),
        // The double slit: the head through two slits, each note twice,
        // an octave apart, the fringes.
        1 => make(question().take(4).flat_map(|(n, d)| [(n, 0.5 * d), (n + 12.0, 0.5 * d)]).collect(), 2, 8, 12.0),
        // The wave packet: the question, spreading (each note longer).
        2 => make(question().enumerate().map(|(i, (n, d))| (n, d * (1.0 + 0.25 * i as f32))).collect(), 2, 8, 12.0),
        // The box: only its levels, n squared (semitones), up and down.
        3 => make([0.0, 3.0, 8.0, 15.0, 24.0, 15.0, 8.0, 3.0].into_iter().map(|n| (n, 1.0)).collect(), 2, 8, 12.0),
        // The oscillator: the question there and back, an even ladder.
        4 => make(question().chain(question().collect::<Vec<_>>().into_iter().rev()).collect(), 3, 16, 12.0),
        // The tunnel: the question, then the answer from beyond the wall, an octave down.
        5 => make(question().chain(answer().map(|(n, d)| (n - 12.0, d))).collect(), 3, 15, 12.0),
        // Spin: each note of the answer up, then down.
        6 => make(answer().flat_map(|(n, _)| [(n, 0.5), (n - 12.0, 0.5)]).collect(), 3, 14, 12.0),
        // Uncertainty: the question, its rhythm smeared.
        7 => make(question().zip([0.75, 0.75, 0.5, 1.0, 1.25, 0.25, 0.75, 0.75]).map(|((n, _), d)| (n, d)).collect(), 3, 8, 12.0),
        // Entanglement: the question and its mirror, note for note.
        8 => make(question().flat_map(|(n, d)| [(n, 0.5 * d), (19.0 - n, 0.5 * d)]).collect(), 4, 16, 12.0),
        // The qubit: the whole theme, turning on its sphere.
        9 => make(theme.to_vec(), 4, 15, 12.0),
        // Grover: the whole theme, its amplitude found out of all of them.
        10 => make(theme.to_vec(), 0, 15, 12.0),
        // The finale: the whole theme, every cloud settled, the last note held.
        11 => finale(theme.to_vec(), 12.0),
        _ => None,
    }
}

/// KOSMOS's leitmotif: wide and slow, a question of open fifths that
/// reaches the ninth, and an answer that climbs to the twelfth and comes home.
pub const KOSMOS_THEME: [(f32, f32); 12] = [
    (0.0, 2.0),
    (7.0, 1.0),
    (12.0, 1.0),
    (14.0, 2.0),
    (7.0, 2.0),
    (5.0, 1.5),
    (9.0, 0.5),
    (12.0, 1.0),
    (19.0, 2.0),
    (17.0, 1.0),
    (14.0, 1.0),
    (12.0, 4.0),
];

/// Where KOSMOS's question ends and its answer begins.
const KOSMOS_QUESTION: usize = 5;

/// Each KOSMOS scene's idea of its theme: it grows from one note in the
/// first instant to the whole theme at the finale.
fn kosmos(index: usize) -> Option<Idea> {
    let theme = KOSMOS_THEME;
    let question = || theme.iter().take(KOSMOS_QUESTION).copied();
    let answer = || theme.iter().skip(KOSMOS_QUESTION).copied();
    match index {
        // The first instant: one note.
        0 => make(vec![(0.0, 8.0)], 1, 1, 0.0),
        // Inflation: the head, each note longer than the last, space growing.
        1 => make(question().take(3).zip([1.0, 2.0, 4.0]).map(|((n, _), d)| (n, d)).collect(), 1, 3, 0.0),
        // The background light: the question, slow, low.
        2 => make(question().map(|(n, d)| (n, 2.0 * d)).collect(), 2, 5, -12.0),
        // The web: the question, its notes joined by fifths.
        3 => make(question().flat_map(|(n, d)| [(n, 0.5 * d), (n + 7.0, 0.5 * d)]).collect(), 3, 10, 0.0),
        // The first stars: the question, high, lit one by one.
        4 => make(question().collect(), 2, 5, 12.0),
        // Collision: the question and its mirror passing through each other.
        5 => make(question().flat_map(|(n, d)| [(n, 0.5 * d), (14.0 - n, 0.5 * d)]).collect(), 3, 10, 0.0),
        // A star forms: the answer, gathering (shorter and shorter notes).
        6 => make(answer().zip([2.0, 1.5, 1.0, 1.0, 0.5, 0.5, 1.5]).map(|((n, _), d)| (n, d)).collect(), 2, 7, 0.0),
        // Planets: the answer in orbits, eighths.
        7 => make(answer().map(|(n, _)| (n, 0.5)).collect(), 3, 7, 12.0),
        // The rings: the answer, each note and its octave.
        8 => make(answer().flat_map(|(n, _)| [(n, 0.5), (n + 12.0, 0.5)]).collect(), 4, 14, 0.0),
        // The supernova: the whole theme, blazing.
        9 => make(theme.to_vec(), 5, 12, 0.0),
        // The pulsar: the whole theme in exact eighths.
        10 => make(theme.iter().map(|(n, _)| (*n, 0.5)).collect(), 6, 12, 12.0),
        // The finale: the whole theme, its last note held.
        11 => finale(theme.to_vec(), 0.0),
        _ => None,
    }
}

/// How sure a measurement is at `accuracy` 0..1: 1 once it has learned.
pub fn certainty(accuracy: f32) -> f32 {
    accuracy.clamp(0.0, 1.0).powf(1.5)
}

/// Which of `count` notes a measurement finds, the true one `at` or,
/// while it is unsure, another drawn by `draw` 0..1 (with `roll` 0..1
/// deciding whether it is sure this time).
pub fn measure(at: usize, count: usize, accuracy: f32, roll: f32, draw: f32) -> usize {
    if roll < certainty(accuracy) || count == 0 { at } else { ((draw * count as f32) as usize).min(count - 1) }
}

/// A note of an idea starting now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Which of the idea's notes, and in which repeat of it.
    pub index: usize,
    pub cycle: i64,
    /// Semitones over the root (the octave included), and its length in beats.
    pub pitch: f32,
    pub beats: f32,
}

/// Plays an idea in time: which of its notes starts at `beats` (since
/// `offset` beats), if any, once.
#[derive(Default)]
pub struct Player {
    last: Option<(i64, usize)>,
}

impl Player {
    pub fn next(&mut self, idea: &Idea, known: usize, beats: f32, offset: f32) -> Option<Note> {
        let cycle_len = idea.cycle();
        let pos = beats - offset;
        let cycle = (pos / cycle_len).floor();
        let within = pos - cycle * cycle_len;
        let mut start = 0.0;
        for (index, (pitch, len)) in idea.notes.iter().enumerate() {
            if within >= start && within < start + len {
                let id = (cycle as i64, index);
                // Only at its start: a part that begins mid-note waits.
                if index >= known || self.last == Some(id) || within - start > 0.25 {
                    return None;
                }
                self.last = Some(id);
                return Some(Note { index, cycle: cycle as i64, pitch: pitch + idea.octave, beats: *len });
            }
            start += len;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The theme grows through the film: the title knows one note, every
    /// scene at least as much as the one before it once learned, and
    /// the finale the whole theme from its first beat.
    #[test]
    fn lernen_the_leitmotif_grows_through_the_film() {
        let title = idea(0, 0).map(|i| (i.known(0.0), i.known(1.0)));
        assert_eq!(title, Some((1, 1)), "the title is one note");
        let finale = idea(11, 11).map(|i| (i.known(0.0), i.notes.len()));
        assert_eq!(finale, Some((THEME.len(), THEME.len())), "the finale is the whole theme");
        for scene in 1..11 {
            let i = idea(scene, scene);
            let (start, end) = i.as_ref().map_or((0, 0), |i| (i.known(0.0), i.known(1.0)));
            assert!(end > start, "scene {scene}: learns no more of the theme");
        }
        assert!(idea(12, 0).is_none());
    }

    /// A player plays each note once at its start, in order, and rests
    /// where the idea is not yet known.
    #[test]
    fn lernen_a_player_plays_the_known_notes_once() {
        let Some(idea) = idea(3, 3) else { return };
        let mut player = Player::default();
        let mut heard = Vec::new();
        let mut beats = 0.0;
        while beats < idea.cycle() * 2.0 {
            if let Some(n) = player.next(&idea, 4, beats, 0.0) {
                heard.push((n.cycle, n.index));
            }
            beats += 0.01;
        }
        assert_eq!(heard, vec![(0, 0), (0, 1), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2), (1, 3)]);
    }

    /// QUANTEN's and KOSMOS's themes grow through their films too: the
    /// title one note, every scene learning more, the finale whole.
    #[test]
    fn lernen_the_quanten_and_kosmos_themes_grow() {
        for (scene, len) in [(super::super::QUANTEN, QUANTEN_THEME.len()), (super::super::KOSMOS, KOSMOS_THEME.len())] {
            assert_eq!(idea(scene, 0).map(|i| (i.known(0.0), i.known(1.0))), Some((1, 1)), "{scene}: the title is one note");
            let last = idea(scene, 11);
            assert!(last.as_ref().is_some_and(|i| i.finale && i.known(0.0) == len && i.notes.len() == len), "{scene}: the finale is the whole theme");
            for index in 1..11 {
                let i = idea(scene, index);
                let (start, end) = i.as_ref().map_or((0, 0), |i| (i.known(0.0), i.known(1.0)));
                assert!(end > start, "{scene}.{index}: learns no more of the theme");
            }
        }
    }

    /// A measurement is a draw while unsure, and certain once learned.
    #[test]
    fn lernen_measurements_become_certain() {
        let draws = |acc: f32| (0..1000u32).filter(|k| measure(3, 8, acc, super::super::hash(*k, 1), super::super::hash(*k, 2)) == 3).count();
        assert_eq!(draws(1.0), 1000, "learned, every measurement finds the note");
        assert!(draws(0.0) < 300, "unsure, most find another ({})", draws(0.0));
        assert!(draws(0.6) > draws(0.2), "surer as it learns");
    }
}
