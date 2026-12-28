//! A scratch clock: what each layer of writing a song takes by itself. (Whoever is
//! on top of the stack is paid; the same one again costs no look at the clock.)
use std::cell::RefCell;
use web_time::Instant;

#[derive(Default)]
struct State {
    level: u8,
    phase: &'static str,
    last: Option<Instant>,
    stack: Vec<usize>,
    sums: Vec<(&'static str, &'static str, f64, u64)>,
    looks: u64,
    counts: Vec<(&'static str, &'static str, u64)>,
}

thread_local! { static CLOCK: RefCell<State> = RefCell::default(); }

pub struct On(bool);
pub struct Phase(&'static str);

pub fn start(level: u8) {
    CLOCK.with_borrow_mut(|c| *c = State { level, phase: "-", ..State::default() });
}

fn pay(c: &mut State) {
    let now = Instant::now();
    c.looks += 1;
    if let (Some(last), Some(top)) = (c.last, c.stack.last())
        && let Some(s) = c.sums.get_mut(*top)
    {
        s.2 += (now - last).as_secs_f64() * 1e3;
    }
    c.last = Some(now);
}

pub fn on(name: &'static str, level: u8) -> On {
    CLOCK.with_borrow_mut(|c| {
        if c.level < level {
            return On(false);
        }
        let phase = c.phase;
        if let Some(top) = c.stack.last().copied()
            && let Some(s) = c.sums.get(top)
            && std::ptr::eq(s.1, name) && std::ptr::eq(s.0, phase)
        {
            c.stack.push(top);
            return On(true);
        }
        pay(c);
        let known = c.sums.iter().position(|s| s.0 == phase && s.1 == name);
        let k = known.unwrap_or_else(|| {
            c.sums.push((phase, name, 0.0, 0));
            c.sums.len() - 1
        });
        if let Some(s) = c.sums.get_mut(k) {
            s.3 += 1;
        }
        c.stack.push(k);
        On(true)
    })
}

impl Drop for On {
    fn drop(&mut self) {
        if self.0 {
            CLOCK.with_borrow_mut(|c| {
                let under = c.stack.len().checked_sub(2).and_then(|k| c.stack.get(k));
                if under != c.stack.last() {
                    pay(c);
                }
                c.stack.pop();
            });
        }
    }
}

pub fn phase(name: &'static str) -> Phase {
    CLOCK.with_borrow_mut(|c| Phase(std::mem::replace(&mut c.phase, name)))
}

impl Drop for Phase {
    fn drop(&mut self) {
        CLOCK.with_borrow_mut(|c| c.phase = self.0);
    }
}

pub fn count(name: &'static str, n: u64) {
    CLOCK.with_borrow_mut(|c| {
        let phase = c.phase;
        c.counts.push((phase, name, n));
    });
}

pub fn said() -> String {
    CLOCK.with_borrow_mut(|c| {
        let mut out = format!("looks={}", c.looks);
        for (p, n, k) in &c.counts {
            out += &format!("|#{p}/{n}={k}");
        }
        for (p, n, ms, k) in &c.sums {
            out += &format!("|{p}/{n}={ms:.4}:{k}");
        }
        out
    })
}

pub fn tell(text: &str) {
    work::tell(text);
}

pub fn bow(clock: &dyn Fn() -> f64) {
    dsp::cello::split(clock, &mut |x| tell(&x));
}
