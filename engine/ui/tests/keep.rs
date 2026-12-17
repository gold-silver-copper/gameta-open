//! Keeping work: undo and redo over a value.
#![allow(clippy::unwrap_used)]

mod kit;

use kit::{Dice, Rng};

use ui::keep::{DEPTH, History};

/// A new history has nothing to undo or redo, and says so without a value.
#[test]
fn a_new_history_has_nothing_to_undo() {
    for mut h in [History::new(), History::default()] {
        assert!(!h.can_undo() && !h.can_redo());
        assert_eq!(h.undo(1), None);
        assert_eq!(h.redo(1), None);
        assert!(!h.can_undo() && !h.can_redo(), "asking kept nothing");
    }
}

/// Undo gives the value before the last step and keeps the value now for
/// redo; redo gives that back. Through any number of steps, back and forth.
#[test]
fn undo_goes_back_a_step_and_redo_comes_forward_again() {
    let mut h = History::new();
    let mut now = 0;
    for next in 1..=5 {
        h.note(now, &next, false);
        now = next;
    }
    for want in (0..5).rev() {
        assert!(h.can_undo());
        now = h.undo(now).unwrap();
        assert_eq!(now, want);
        assert!(h.can_redo());
    }
    assert!(!h.can_undo());
    assert_eq!(h.undo(now), None);
    for want in 1..=5 {
        now = h.redo(now).unwrap();
        assert_eq!(now, want);
    }
    assert!(!h.can_redo() && h.can_undo());
    assert_eq!(h.redo(now), None);
    assert_eq!(h.undo(now), Some(4));
}

/// A change that changed nothing is no step.
#[test]
fn a_change_that_changed_nothing_is_no_step() {
    let mut h = History::new();
    h.note("a", &"a", false);
    h.note("a", &"a", true);
    assert!(!h.can_undo());
    h.note("a", &"b", false);
    h.note("b", &"b", false);
    assert_eq!(h.undo("b"), Some("a"));
    assert!(!h.can_undo());
}

/// A new step after an undo is a new future: there is nothing to redo.
/// A change that changed nothing leaves what could be redone.
#[test]
fn a_new_step_forgets_what_was_undone() {
    let mut h = History::new();
    h.note(1, &2, false);
    h.note(2, &3, false);
    assert_eq!(h.undo(3), Some(2));
    h.note(2, &2, false);
    assert!(h.can_redo(), "nothing changed, nothing forgotten");
    h.note(2, &7, false);
    assert!(!h.can_redo());
    assert_eq!(h.undo(7), Some(2));
    assert_eq!(h.undo(2), Some(1));
}

/// A slider dragged on (`more`) adds to the step its press began: one undo
/// takes the whole drag back. The next press begins a new step.
#[test]
fn a_drag_adds_to_the_step_its_press_began() {
    let mut h = History::new();
    h.note(10, &11, false);
    for v in 11..40 {
        h.note(v, &(v + 1), true);
    }
    h.note(40, &50, false);
    h.note(50, &51, true);
    assert_eq!(h.undo(51), Some(40));
    assert_eq!(h.undo(40), Some(10));
    assert!(!h.can_undo());
}

/// A press that changed nothing still begins a step: the drag after it is
/// one step back to where the press found the value.
#[test]
fn a_drag_after_a_press_that_changed_nothing_is_one_step() {
    let mut h = History::new();
    h.note(1, &2, false);
    h.note(2, &2, false);
    h.note(2, &3, true);
    h.note(3, &4, true);
    assert_eq!(h.undo(4), Some(2));
    assert_eq!(h.undo(2), Some(1));
}

/// A drag adds only to a step that is still open: after an undo or a redo
/// it begins a step of its own.
#[test]
fn a_drag_after_an_undo_begins_its_own_step() {
    let mut h = History::new();
    h.note(1, &2, false);
    h.note(2, &3, false);
    assert_eq!(h.undo(3), Some(2));
    h.note(2, &5, true);
    h.note(5, &6, true);
    assert_eq!(h.undo(6), Some(2));
    assert_eq!(h.redo(2), Some(6));
    h.note(6, &8, true);
    assert_eq!(h.undo(8), Some(6), "a drag after a redo is its own step");
    assert_eq!(h.undo(6), Some(2));
    assert_eq!(h.undo(2), Some(1));
}

/// The history keeps the last `DEPTH` steps: older ones are dropped, the
/// newest are all there in order.
#[test]
fn the_oldest_steps_are_dropped_past_the_depth() {
    let mut h = History::new();
    let steps = DEPTH + 57;
    for v in 0..steps {
        h.note(v, &(v + 1), false);
    }
    let mut now = steps;
    let mut undone = 0;
    while let Some(back) = h.undo(now) {
        assert_eq!(back, now - 1);
        now = back;
        undone += 1;
    }
    assert_eq!(undone, DEPTH);
    assert_eq!(now, 57);
    // All of it can be redone.
    while let Some(ahead) = h.redo(now) {
        now = ahead;
    }
    assert_eq!(now, steps);
}

/// Any run of edits, undos and redos behaves as a list of values with a
/// place in it: undo steps back, redo forward, an edit cuts off what was
/// ahead.
#[test]
fn a_history_is_a_line_of_values_with_a_place_in_it() {
    let mut rng = Rng::new(808);
    let mut h = History::new();
    let (mut line, mut at) = (vec![0_u64], 0);
    for _ in 0..3000 {
        let now = line[at];
        match rng.int(0, 5) {
            0..=2 => {
                let got = h.undo(now);
                assert_eq!(got.is_some(), at > 0);
                if let Some(v) = got {
                    at -= 1;
                    assert_eq!(v, line[at]);
                }
            }
            3 => {
                let got = h.redo(now);
                assert_eq!(got.is_some(), at + 1 < line.len());
                if let Some(v) = got {
                    at += 1;
                    assert_eq!(v, line[at]);
                }
            }
            _ => {
                let next = now + rng.int(1, 9);
                h.note(now, &next, false);
                line.truncate(at + 1);
                line.push(next);
                at += 1;
            }
        }
        assert!(at < DEPTH, "the walk went deeper than the history keeps");
        assert_eq!(h.can_undo(), at > 0);
        assert_eq!(h.can_redo(), at + 1 < line.len());
    }
}

/// A step is what the app says it is: it is kept whatever the value is
/// now, with its words. What going back or forward would give, and the
/// words of the step it would cross, can be read without going.
#[test]
fn a_step_carries_its_words_back_and_forth() {
    let mut h: History<u32, &str> = History::default();
    assert_eq!((h.back(), h.ahead()), (None, None));
    h.step(1, "the first", false);
    h.step(1, "one that changed nothing the history can see", false);
    h.step(2, "the third", false);
    assert_eq!(h.back(), Some((&2, &"the third")));
    assert_eq!(h.back(), Some((&2, &"the third")), "looking took it");
    assert_eq!(h.undo(3), Some(2));
    assert_eq!(
        (h.back(), h.ahead()),
        (
            Some((&1, &"one that changed nothing the history can see")),
            Some((&3, &"the third"))
        )
    );
    assert_eq!(h.undo(2), Some(1));
    assert_eq!(h.undo(1), Some(1));
    assert_eq!((h.back(), h.ahead()), (None, Some((&1, &"the first"))));
    assert_eq!(h.redo(1), Some(1));
    assert_eq!(h.back(), Some((&1, &"the first")));
    assert_eq!(h.redo(1), Some(2));
    assert_eq!(h.redo(2), Some(3));
    assert_eq!((h.back(), h.ahead()), (Some((&2, &"the third")), None));
    // A new step cuts off what was ahead; one that goes on adds to the
    // step before it, but never to a step that was undone and made again.
    assert_eq!(h.undo(3), Some(2));
    h.step(2, "another", false);
    h.step(5, "more of another", true);
    assert_eq!((h.back(), h.ahead()), (Some((&2, &"another")), None));
    assert_eq!(h.undo(9), Some(2));
    assert_eq!(h.redo(2), Some(9));
    h.step(9, "after coming forward", true);
    assert_eq!(h.back(), Some((&9, &"after coming forward")));
}
