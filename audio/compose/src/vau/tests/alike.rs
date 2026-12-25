use crate::vau::{self, Beat, Sound};
use ear::{NAMES, Print, answer, distance, hear};

#[path = "../../../examples/alike/ear.rs"]
mod ear;

// Chords higher than the melody, and a lower line that never changes
// between the songs, should have no say in comparing the tunes.
fn plant(who: &str, key: f32, mut at: f64, speed: f64, tune: &[i32]) -> Print {
    let mut beats = Vec::new();
    for (i, &p) in tune.iter().enumerate() {
        let mut add = |who: &str, n| {
            beats.push(Beat {
                at,
                who: who.to_string(),
                what: Sound::Note(key + n),
            })
        };
        add(who, p as f32);
        add("bass", -24. + (i % 3) as f32);
        add("keys", 12.);
        add("keys", 16. + (i % 3) as f32);
        at += if i % 3 == 0 { 0.5 } else { 0.25 } / speed;
    }
    hear(&beats)
}

#[test]
fn a_new_key_player_or_pace_is_not_a_new_tune() {
    let tune = [0, 2, -2, 1, 0, 2, -2, 1, 0, 2, 4, 6, 4, 2, 0, -2];
    let other = [0, -5, 2, -3, 5, 0, 7, 2, 10, 5, 12, 7, 15, 10, 17, 12];
    let a = plant("flute", 60., 0., 1., &tune);
    let b = plant("bow", 67., 7., 0.5, &tune);
    let c = plant("flute", 60., 0., 1., &other);
    assert_eq!(a.player, "flute");
    assert_eq!(b.player, "bow");
    assert_eq!(answer(&a.line, 0).unwrap(), [1, 1, 1, -1, -1, -1, -1]);
    assert_eq!(ear::turns(answer(&a.line, 3).unwrap()), [1, -1]);
    assert_eq!(answer(&c.line, 3), None);
    assert_eq!(a.patterns[0], b.patterns[0], "{}", NAMES[0]);
    assert_ne!(a.patterns[0], c.patterns[0]);
    assert_eq!(a.patterns[1], c.patterns[1], "{}", NAMES[1]);
    assert_ne!(a.patterns[1], b.patterns[1]);
    assert!(distance(&a, &b).unwrap() < 0.01);
    assert!(distance(&a, &c).unwrap() > 0.5);
}
