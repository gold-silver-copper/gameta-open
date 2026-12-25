//! One slow thing made on a thread of its own.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread::JoinHandle;

/// Something slow (a pass's pipelines, whose shaders a driver may take
/// seconds to compile the first time) made on a thread of its own while
/// the game goes on drawing and asks each frame whether it is there.
///
/// Dropping it waits for its thread: a game quit while the thing is being
/// made must not end under that thread (a driver unloaded under its
/// compiler crashed once).
///
/// ```no_run
/// # struct WorldPass;
/// # fn world_pass() -> WorldPass { WorldPass }
/// let mut world = work::Later::new("world passes", world_pass);
/// // each frame:
/// match world.get() {
///     Some(pass) => { /* draw the world with it */ }
///     None => { /* not yet: draw the loading screen */ }
/// }
/// ```
pub struct Later<T> {
    now: Now<T>,
    thread: Option<JoinHandle<()>>,
}

type Make<T> = Box<dyn FnOnce() -> T + Send>;

enum Now<T> {
    /// No thread makes it (a browser): the one who asks does, the second
    /// time, so the frame that says it is coming is seen first.
    Mine {
        make: Make<T>,
        asked: bool,
    },
    Coming(Receiver<T>),
    Here(T),
    /// The thread could not start, or panicked: it will never come.
    Never,
}

impl<T: Send + 'static> Later<T> {
    /// Starts `make` on a thread called `name`.
    pub fn new(name: &str, make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
        if cfg!(target_family = "wasm") {
            return Later::here_on_asking(make);
        }
        let (send, coming) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name(crate::thread_name(name))
            .spawn(move || {
                // (Nobody to tell when the Later is gone.)
                let _ = send.send(make());
            });
        match started {
            Ok(thread) => Later {
                now: Now::Coming(coming),
                thread: Some(thread),
            },
            Err(_) => Later {
                now: Now::Never,
                thread: None,
            },
        }
    }

    /// Made with no thread, by whoever asks for it the second time.
    fn here_on_asking(make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
        Later {
            now: Now::Mine {
                make: Box::new(make),
                asked: false,
            },
            thread: None,
        }
    }

    /// Makes it here if nobody else will.
    fn make(&mut self) {
        if matches!(self.now, Now::Mine { .. })
            && let Now::Mine { make, .. } = std::mem::replace(&mut self.now, Now::Never)
        {
            self.now = Now::Here(make());
        }
    }

    /// The thing once made, None until then. Never waits (where there are
    /// threads).
    pub fn get(&mut self) -> Option<&mut T> {
        if let Now::Mine { asked, .. } = &mut self.now {
            if !std::mem::replace(asked, true) {
                return None;
            }
            self.make();
        }
        if let Now::Coming(coming) = &self.now {
            match coming.try_recv() {
                Ok(thing) => self.now = Now::Here(thing),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.now = Now::Never,
            }
        }
        self.here()
    }

    /// The thing, waited for; None only when it will never come.
    pub fn wait(&mut self) -> Option<&mut T> {
        self.make();
        if let Now::Coming(coming) = &self.now {
            self.now = coming.recv().map_or(Now::Never, Now::Here);
        }
        self.here()
    }

    /// The thing, waited for and handed over (what [`Later::wait`] lends);
    /// None only when it will never come.
    pub fn into_inner(mut self) -> Option<T> {
        self.wait()?;
        match std::mem::replace(&mut self.now, Now::Never) {
            Now::Here(thing) => Some(thing),
            _ => None,
        }
    }

    /// Lets go of it without waiting for its thread, which ends on its own
    /// and drops what it made.
    pub fn leave(mut self) {
        drop(self.thread.take());
    }

    /// Making it failed (its thread panicked or could not start): the game
    /// should say so rather than wait for ever.
    pub fn failed(&self) -> bool {
        matches!(self.now, Now::Never)
    }

    fn here(&mut self) -> Option<&mut T> {
        match &mut self.now {
            Now::Here(thing) => Some(thing),
            _ => None,
        }
    }
}

impl<T> Drop for Later<T> {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            // (A maker that panicked is what `failed` says.)
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Later;

    /// With no thread, the first ask says it is coming and the next has it;
    /// a wait has it at once.
    #[test]
    fn with_no_thread_the_one_who_asks_makes_it() {
        let mut later = Later::here_on_asking(|| 7);
        assert_eq!(later.get(), None);
        assert!(!later.failed());
        assert_eq!(later.get(), Some(&mut 7));
        assert_eq!(Later::here_on_asking(|| 7).into_inner(), Some(7));
    }
}
