//! Whoever is hired brings a sound of their own: what their row may be set to
//! ([`synth::instruments::node::sounds`]) is drawn by song and by player, and
//! stands on the page as if it were written there. What the page says itself is
//! left alone, and a page that no book wrote says all there is.

use super::chance;
use super::play::instrument;
use super::read::{Fault, Form, Node, read};
use super::turned::knobs;
use synth::instruments::node::sounds::{Draw, of};

/// The song being written: its book, and its number there.
#[derive(Clone, Copy)]
pub struct Song {
    pub book: u64,
    pub number: u64,
}

/// Who draws: for which player of which song, and whether for another sound
/// than the first.
#[derive(Clone, Copy)]
struct Hand<'a> {
    song: Song,
    who: &'a str,
    again: bool,
}

impl Hand<'_> {
    /// Dealt as every choice is: the songs beside this one are far from it.
    fn dealt(self, what: &str) -> f64 {
        chance::share(self.choice(what), self.song.number)
    }

    fn choice(self, what: &str) -> u64 {
        let which = seed::from_text(&format!("the sound of {}: {what}", self.who));
        seed::mix(self.song.book, which)
    }

    /// How far along, 0..1; again: a third of the way from there at the least,
    /// whichever way it goes.
    fn along(self, what: &str) -> f64 {
        let off = 0.35 + 0.3 * self.dealt(&format!("{what} again"));
        (self.dealt(what) + if self.again { off } else { 0.0 }).fract()
    }

    /// Which of so many; again: another.
    fn which(self, what: &str, of: usize) -> usize {
        let one = |what: &str, of: usize| chance::one_of(self.choice(what), self.song.number, of);
        let first = one(what, of);
        if self.again && of > 1 {
            (first + 1 + one(&format!("{what} again"), of - 1)) % of
        } else {
            first
        }
    }

    /// `(drive 2.1) (fold 0.3)`: what is drawn of a row, but for the words that
    /// are said already.
    fn settings(self, draws: &[Draw], pinned: &[&str]) -> String {
        let mut out = String::new();
        for (k, draw) in draws.iter().enumerate() {
            let line = match draw {
                Draw::Word(word, from, to) => &[(*word, *from, *to)][..],
                Draw::Of(all) => {
                    let which = self.which(&format!("character {k}"), all.len());
                    all.get(which).map_or(&[][..], |c| c.1)
                }
            };
            let along = self.along(line.first().map_or("", |l| l.0));
            for l in line.iter().filter(|l| !pinned.contains(&l.0)) {
                out += &setting(l, along);
            }
        }
        out
    }
}

/// `(drive 2.1)`: so far from its first number to its second, as shortly as it is
/// heard.
fn setting((word, from, to): &(&str, f32, f32), along: f64) -> String {
    let (from, to) = (f64::from(*from), f64::from(*to));
    let places = match (to - from).abs() {
        far if far >= 100.0 || (far == 0.0 && from.fract() == 0.0) => 0,
        far if far >= 5.0 => 1,
        _ => 2,
    };
    format!(" ({word} {:.places$})", from + (to - from) * along)
}

/// A page whose players each have a sound of their own.
pub fn dressed(page: &[Node], song: Song) -> Result<Vec<Node>, Fault> {
    let inside = |n: &Node, head: &str, with: &dyn Fn(&Node) -> Result<Node, Fault>| {
        let Some(l) = n.list().filter(|_| n.head() == Some(head)) else {
            return Ok(n.clone());
        };
        let made: Result<Vec<Node>, Fault> = l.iter().map(with).collect();
        Ok(n.saying(Form::List(made?.into())))
    };
    let players = |n: &Node| inside(n, "players", &|p| hired(p, song));
    page.iter().map(|n| inside(n, "song", &players)).collect()
}

/// `(growl smooth-growl (level 11) (drive 2 5) (then full))`: a player as they
/// come. A setting of two numbers is the page's own range for it; and in every
/// other scene of that role they have another sound. (What is played from tape
/// was turned as it was taken, or not at all.)
fn hired(p: &Node, song: Song) -> Result<Node, Fault> {
    let Some([name, what, said @ ..]) = p.list() else {
        return Ok(p.clone());
    };
    let (Some(who), Some(word)) = (name.word(), what.word()) else {
        return Ok(p.clone());
    };
    let pinned: Vec<&str> = said.iter().filter_map(Node::head).collect();
    let Some((row, _)) = instrument(word).filter(|_| !pinned.contains(&"tape")) else {
        return Ok(p.clone());
    };
    let words: Vec<&str> = knobs(row).iter().map(|k| k.word).collect();
    // (The ranges the page has of its own.)
    let own = |s: &Node| match s.list() {
        Some([w, a, b]) => (w.word().filter(|w| words.contains(w)))
            .zip(number(a).zip(number(b)))
            .map(|(w, (a, b))| (w.to_owned(), a, b)),
        _ => None,
    };
    let hand = |again: bool| Hand { song, who, again };
    let within = |(w, a, b): (String, f32, f32), again: bool| {
        setting(&(w.as_str(), a, b), hand(again).along(&w))
    };
    let made = |text: String| read(&p.at.file, &text);
    let mut out = vec![name.clone(), what.clone()];
    out.extend(made(hand(false).settings(of(word), &pinned))?);
    for s in said {
        let its = s.list().unwrap_or_default();
        if let Some(range) = own(s) {
            out.extend(made(within(range, false))?);
        } else if s.head() == Some("then") {
            let there: Vec<&str> = its.iter().filter_map(Node::head).collect();
            let ranges = said.iter().filter_map(own);
            let ranges = ranges.filter(|r| !there.contains(&r.0.as_str()));
            let mut text = hand(true).settings(of(word), &[&pinned[..], &there].concat());
            text.extend(ranges.map(|r| within(r, true)));
            let all = [its, &made(text)?].concat();
            out.push(s.saying(Form::List(all.into())));
        } else {
            out.push(s.clone());
        }
    }
    Ok(p.saying(Form::List(out.into())))
}

fn number(n: &Node) -> Option<f32> {
    match n.form {
        Form::Num(q, _) => Some(q.to_f64() as f32),
        _ => None,
    }
}
