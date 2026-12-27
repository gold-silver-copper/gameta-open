//! Whoever is hired brings a sound of their own: what their row may be set to
//! ([`synth::instruments::node::sounds`]) is drawn by song and by player, and
//! stands on the page as a phrase, `(phrase sound-of-growl (smooth-growl (drive
//! 2.1)))`, which rules can rewrite as they do a tune. What the page says itself is
//! left alone, and a page that no book wrote says all there is.

use super::chance;
use super::eval::{Eval, Here, R, Value};
use super::play::instrument;
use super::prims::operands;
use super::read::{Fault, Form, Node, read};
use super::turned::knobs;
use std::collections::BTreeMap;
use synth::instruments::node::sounds::{Draw, Line, of};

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

    /// How far along, 0..1, the setting `what` is that is the first number's of so
    /// many; again: a third of the way from there at the least, whichever way it
    /// goes.
    fn along(self, what: &str, place: (usize, usize)) -> f64 {
        let off = 0.35 + 0.3 * self.dealt(&format!("{what} again"));
        let first = chance::along(self.choice(what), self.song.number, place);
        (first + if self.again { off } else { 0.0 }).fract()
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
            let along = self.along(line.first().map_or("", |l| l.0), (k, draws.len()));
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

/// A player as a book hires them: what stays on their line, and the sound they
/// get, if they get one.
struct Hired {
    line: Node,
    sound: Option<Sound>,
}

/// A phrase, and how every other scene of a role has it.
struct Sound {
    name: String,
    text: String,
    then: Option<(String, String)>,
}

/// A page whose players each have a sound of their own.
pub fn dressed(page: &[Node], song: Song) -> Result<Vec<Node>, Fault> {
    let mut out = Vec::new();
    for n in page {
        let Some(lines) = n.list().filter(|_| n.head() == Some("song")) else {
            out.push(n.clone());
            continue;
        };
        let (mut sounds, mut made) = (Vec::new(), Vec::new());
        for l in lines {
            let Some(all) = l.list().filter(|_| l.head() == Some("players")) else {
                made.push(l.clone());
                continue;
            };
            let mut players = Vec::new();
            for p in all {
                let Hired { line, sound } = hired(p, song)?;
                players.push(line);
                sounds.extend(sound);
            }
            made.push(l.saying(Form::List(players.into())));
        }
        for s in &sounds {
            out.extend(read(
                &n.at.file,
                &format!("(phrase {} {})", s.name, s.text),
            )?);
        }
        let made = in_other_scenes(made, page, &sounds)?;
        out.push(n.saying(Form::List(made.into())));
    }
    Ok(out)
}

/// The song's lines, and before every other scene of a role what gives the sounds
/// that have another there theirs; and before the next, what gives them back.
fn in_other_scenes(lines: Vec<Node>, page: &[Node], sounds: &[Sound]) -> Result<Vec<Node>, Fault> {
    let phrase = |w: &str| {
        let named = |n: &&Node| {
            n.head() == Some("phrase") && n.list().and_then(|l| l.get(1)?.word()) == Some(w)
        };
        page.iter().find(named).and_then(|n| n.list()?.get(2))
    };
    let role = |l: &Node| {
        let scene = l.word().and_then(phrase).unwrap_or(l);
        let role = scene
            .list()
            .filter(|_| scene.head() == Some("section"))?
            .get(2)?;
        role.word().map(str::to_owned)
    };
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for l in lines {
        if let Some(role) = role(&l) {
            let nth = seen.entry(role.clone()).or_default();
            *nth += 1;
            let theirs = sounds.iter().filter_map(|s| Some((s, s.then.as_ref()?)));
            for (s, (_, edits)) in theirs.filter(|(_, then)| then.0 == role) {
                let edits = match *nth % 2 {
                    0 => edits,
                    _ if *nth > 1 => " as-written",
                    _ => continue,
                };
                out.extend(read(&l.at.file, &format!("(rewrite {}{edits})", s.name))?);
            }
        }
        out.push(l);
    }
    Ok(out)
}

/// `(growl smooth-growl (level 11) (drive 2 5) (then full))`: a player as they
/// come. What is set on the instrument goes into their sound; a setting of two
/// numbers is the page's own range for it; and in every other scene of that role
/// they have another. (Who is
/// heard from tape is recorded with it; and whoever is hired by a phrase has a sound
/// already.)
fn hired(p: &Node, song: Song) -> Result<Hired, Fault> {
    let as_it_is = || Hired {
        line: p.clone(),
        sound: None,
    };
    let Some([name, what, said @ ..]) = p.list() else {
        return Ok(as_it_is());
    };
    // (`(lead (cello (bow-force 1.4)) (level 3))`: hired with what is said of how they
    // play here.)
    if let Some([row, own @ ..]) = what.list()
        && row.word().is_some_and(|w| instrument(w).is_some())
    {
        let all = [&[name.clone(), row.clone()], own, said].concat();
        return hired(&p.saying(Form::List(all.into())), song);
    }
    let (Some(who), Some(word)) = (name.word(), what.word()) else {
        return Ok(as_it_is());
    };
    let pinned: Vec<&str> = said.iter().filter_map(Node::head).collect();
    let Some((row, _)) = instrument(word) else {
        return Ok(as_it_is());
    };
    let words: Vec<&str> = knobs(row).iter().map(|k| k.word).collect();
    let hand = |again: bool| Hand { song, who, again };
    let mut sound = hand(false).settings(of(word), &pinned);
    let mut again = hand(true).settings(of(word), &pinned);
    let mut line = vec![name.clone(), what.clone()];
    let mut then = None;
    for (k, s) in said.iter().enumerate() {
        match s.list() {
            Some([t, role]) if t.word() == Some("then") => then = role.word(),
            Some([w, to @ ..]) if w.word().is_some_and(|w| words.contains(&w)) => {
                let two = (to.first().and_then(number), to.get(1).and_then(number));
                if let (Some(w), (Some(a), Some(b))) = (w.word(), two) {
                    let one = |again| setting(&(w, a, b), hand(again).along(w, (k, said.len())));
                    sound += &one(false);
                    again += &one(true);
                } else {
                    sound += &format!(" {s}");
                }
            }
            _ => line.push(s.clone()),
        }
    }
    if sound.is_empty() {
        return Ok(Hired {
            line: p.saying(Form::List(line.into())),
            sound: None,
        });
    }
    let named = format!("sound-of-{who}");
    if let Some(what) = line.get_mut(1) {
        *what = what.saying(Form::Word(named.as_str().into()));
    }
    // (` (drive 2.1)` is ` (set drive 2.1)`.)
    let then = then.filter(|_| !again.is_empty());
    Ok(Hired {
        line: p.saying(Form::List(line.into())),
        sound: Some(Sound {
            text: format!("({word}{sound})"),
            then: then.map(|role| (role.to_owned(), again.replace(" (", " (set "))),
            name: named,
        }),
    })
}

fn number(n: &Node) -> Option<f32> {
    match n.form {
        Form::Num(q, _) => Some(q.to_f64() as f32),
        _ => None,
    }
}

/// The kinds there are of an instrument, by the words a page has for them (`a hard
/// blow, then round` is `a-hard-blow-then-round`), and what makes each.
pub fn kinds(row: &str) -> Vec<(String, Line)> {
    let kinds = of(row).iter().flat_map(|d| match d {
        Draw::Of(all) => all.iter(),
        Draw::Word(..) => [].iter(),
    });
    let word = |name: &str| name.replace(',', "").replace(' ', "-");
    kinds.map(|k| (word(k.0), k.1)).collect()
}

/// `(rewrite yoi (turned-into torn))`: a sound as that kind of its instrument, one of
/// those its row has: what makes it is set, and all else is left as it was. (How
/// far along the kind it is, is the song's own.)
pub fn turned_into(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, sound] = operands(call, x, "(turned-into torn sound)")?;
    let Value::Code(sound) = ev.eval(sound, here)? else {
        return sound.fault("a sound is an instrument and its settings");
    };
    let row = sound.head().or(sound.word()).unwrap_or_default();
    let kinds = kinds(row);
    let Some((_, line)) = kinds.iter().find(|k| Some(&*k.0) == name.word()) else {
        let there: Vec<&str> = kinds.iter().map(|k| &*k.0).collect();
        return name.fault(match there.is_empty() {
            true => format!("`{row}` has no kinds"),
            false => format!(
                "`{row}` has no kind `{name}`: there are {}",
                there.join(", ")
            ),
        });
    };
    let along = ev.draw(call);
    let mut all: Vec<Node> = match sound.list() {
        Some(l) => l.to_vec(),
        None => vec![sound.clone()],
    };
    for l in *line {
        let new = read(&call.at.file, &setting(l, along))?;
        all.retain(|s| s.head() != Some(l.0));
        all.extend(new);
    }
    Ok(Value::Code(sound.saying(Form::List(all.into()))))
}
