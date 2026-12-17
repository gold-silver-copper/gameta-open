//! Keeping work: undo and redo over a value. (Save slots, every file of a
//! kind in one folder, are `window::data::Slots`.)

/// The most steps kept to undo.
pub const DEPTH: usize = 200;

/// Undo and redo over a value the app can copy (its save text, say). Each
/// step carries `W`, what the app says of it (its words, or nothing).
#[derive(Clone, Debug)]
pub struct History<T, W = ()> {
    undo: Vec<(T, W)>,
    redo: Vec<(T, W)>,
    /// The last step may still be added to (a drag going on).
    open: bool,
}

impl<T, W> Default for History<T, W> {
    fn default() -> History<T, W> {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            open: false,
        }
    }
}

impl<T> History<T> {
    /// A history whose steps say nothing of themselves.
    pub fn new() -> History<T> {
        History::default()
    }
}

impl<T, W> History<T, W> {
    /// A change, `what`, was made to the value that was `before`: a step,
    /// whatever the value is now. `more` (a slider dragged on, the same
    /// button pressed again) adds to the step before it, if nothing was
    /// undone since, instead of making another.
    pub fn step(&mut self, before: T, what: W, more: bool) {
        if more && self.open {
            return;
        }
        if self.undo.len() == DEPTH {
            self.undo.remove(0);
        }
        self.undo.push((before, what));
        self.redo.clear();
        self.open = true;
    }

    /// The value went from `before` to `after`. A change that changed
    /// nothing is no step; `more` is as [`History::step`] has it.
    pub fn note(&mut self, before: T, after: &T, more: bool)
    where
        T: PartialEq,
        W: Default,
    {
        if !more {
            self.open = false;
        }
        if before != *after {
            self.step(before, W::default(), more);
        }
    }

    /// The value before the last step, given the value now (kept for redo).
    pub fn undo(&mut self, now: T) -> Option<T> {
        let (back, what) = self.undo.pop()?;
        self.redo.push((now, what));
        self.open = false;
        Some(back)
    }

    /// The value the last undo left, given the value now.
    pub fn redo(&mut self, now: T) -> Option<T> {
        let (ahead, what) = self.redo.pop()?;
        self.undo.push((now, what));
        self.open = false;
        Some(ahead)
    }

    /// The step an undo would take back: the value it would give, and
    /// what the step was.
    pub fn back(&self) -> Option<(&T, &W)> {
        self.undo.last().map(|(before, what)| (before, what))
    }

    /// The step a redo would make again: the value it would give, and
    /// what the step was.
    pub fn ahead(&self) -> Option<(&T, &W)> {
        self.redo.last().map(|(ahead, what)| (ahead, what))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
