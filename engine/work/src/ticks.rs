//! Loops that run beside the game: a thread each, or, in a browser (which
//! has no threads), a timer of the page.

use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Runs `tick` at once and again after each wait it answers, until it
/// answers none: on a thread called `name`, or on the page's timer in a
/// browser (there `tick` holds up the frame while it runs, and the page may
/// call it late). False when the thread could not start.
#[cfg(not(target_family = "wasm"))]
pub fn again(name: &str, mut tick: impl FnMut() -> Option<Duration> + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name(crate::thread_name(name))
        .spawn(move || {
            while let Some(wait) = tick() {
                std::thread::sleep(wait);
            }
        })
        .is_ok()
}

/// Gives `job` each thing sent to `jobs` until it says false or the sender
/// is gone: on a thread called `name`, or one at a time between the page's
/// frames in a browser. False when the thread could not start.
#[cfg(not(target_family = "wasm"))]
pub fn serve<T: Send + 'static>(
    name: &str,
    jobs: Receiver<T>,
    mut job: impl FnMut(T) -> bool + Send + 'static,
) -> bool {
    std::thread::Builder::new()
        .name(crate::thread_name(name))
        .spawn(move || while jobs.recv().is_ok_and(&mut job) {})
        .is_ok()
}

#[cfg(target_family = "wasm")]
pub fn again(_: &str, tick: impl FnMut() -> Option<Duration> + Send + 'static) -> bool {
    page::again(tick)
}

/// As [`again`], for what lives on the page itself and never leaves its
/// thread.
#[cfg(target_family = "wasm")]
pub fn on_page(tick: impl FnMut() -> Option<Duration> + 'static) -> bool {
    page::again(tick)
}

#[cfg(target_family = "wasm")]
pub fn serve<T: Send + 'static>(
    _: &str,
    jobs: Receiver<T>,
    mut job: impl FnMut(T) -> bool + Send + 'static,
) -> bool {
    use std::sync::mpsc::TryRecvError;
    page::again(move || {
        let more = match jobs.try_recv() {
            Ok(thing) => job(thing),
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        };
        more.then_some(Duration::from_millis(20))
    })
}

#[cfg(target_family = "wasm")]
mod page {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;
    use wasm_bindgen::prelude::*;

    type Kept = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

    /// `setTimeout(tick, ms)`; false when the page has none.
    fn later(tick: &Kept, wait: Duration) -> bool {
        let ms = wait.as_secs_f64() * 1000.0;
        let tick = tick.borrow();
        let Some(tick) = tick.as_ref() else {
            return false;
        };
        let global = js_sys::global();
        js_sys::Reflect::get(&global, &JsValue::from_str("setTimeout"))
            .and_then(|f| f.dyn_into::<js_sys::Function>())
            .and_then(|f| f.call2(&global, tick.as_ref(), &JsValue::from_f64(ms)))
            .is_ok()
    }

    /// Each call asks for the next, so a slow tick never piles calls up.
    pub fn again(mut tick: impl FnMut() -> Option<Duration> + 'static) -> bool {
        let kept: Kept = Rc::default();
        let next = Rc::clone(&kept);
        *kept.borrow_mut() = Some(Closure::new(move || {
            // (Once it answers none nothing calls it again. It is not dropped:
            // it would be dropping itself.)
            if let Some(wait) = tick() {
                later(&next, wait);
            }
        }));
        later(&kept, Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    /// A loop runs until it answers no wait, and not after.
    #[test]
    fn a_loop_runs_until_it_answers_none() {
        let (said, heard) = channel();
        let mut n = 0;
        assert!(super::again("count", move || {
            n += 1;
            said.send(n).ok()?;
            (n < 3).then_some(Duration::ZERO)
        }));
        assert_eq!(heard.iter().collect::<Vec<u32>>(), [1, 2, 3]);
    }

    /// Everything sent is done, in order, and the server ends with its sender.
    #[test]
    fn everything_sent_is_done_in_order() {
        let (ask, jobs) = channel::<u32>();
        let (said, heard) = channel();
        assert!(super::serve("double", jobs, move |n| said
            .send(n * 2)
            .is_ok()));
        for n in 1..=3 {
            assert!(ask.send(n).is_ok());
        }
        drop(ask);
        assert_eq!(heard.iter().collect::<Vec<u32>>(), [2, 4, 6]);
    }
}
