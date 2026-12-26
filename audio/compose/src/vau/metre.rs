//! A page written in the metre it is played in.
//!
//! A bar of three, or of seven eighths, is a bar of four that ends early
//! (`(meter 3/4)`). What a book writes for four would lose whatever falls
//! where there is no time left: here it is made to fit first, so that every
//! note on the page is one that is heard.

use super::read::{Form, Node};
use crate::pattern::time::Q;
use std::rc::Rc;

/// Beats of a whole bar, and its strokes.
const BEATS: f64 = 4.0;
const SLOTS: usize = 16;

/// `page` (its song says its metre) with its tunes and strokes made to fit.
pub fn fitted(page: Vec<Node>) -> Vec<Node> {
    let keep = page.iter().find_map(|n| {
        let song = n.list().filter(|_| n.head() == Some("song"))?;
        let meter = song.iter().find(|l| l.head() == Some("meter"))?;
        match meter.list()? {
            [
                _,
                Node {
                    form: Form::Num(q, _),
                    ..
                },
            ] => Some(q.to_f64()),
            _ => None,
        }
    });
    match keep.filter(|k| *k > 0.0 && *k < 1.0) {
        Some(keep) => page.iter().map(|n| fit(n, keep)).collect(),
        None => page,
    }
}

/// What an edit made of `first`, made to fit the metre as its page was: of an
/// expression that fits already nothing is changed. (A page that was not
/// fitted, being written past its bars, is let be, and so is what it becomes.)
/// Else the first note there is no time for, and it is left as it was.
pub fn refitted(now: &Node, first: &Node, keep: f64) -> Result<Node, Node> {
    if keep <= 0.0 || keep >= 1.0 || fit(first, keep) != *first {
        return Ok(now.clone());
    }
    let new = refit(now, keep);
    match lost(&new, keep) {
        Some(note) => Err(note),
        None => Ok(new),
    }
}

/// As [`fit`], but a tune all of whose notes are heard is let be: its last one
/// may be short, and nothing before it need give way.
fn refit(n: &Node, keep: f64) -> Node {
    match n.list() {
        Some(l) if n.head() == Some("tune") => match (lost(n, keep), l.split_first()) {
            (Some(_), Some((head, notes))) => Node {
                at: n.at.clone(),
                form: Form::List(
                    std::iter::once(head.clone())
                        .chain(bar_by_bar(notes, keep))
                        .collect::<Vec<Node>>()
                        .into(),
                ),
            },
            _ => n.clone(),
        },
        Some(l) if n.head() != Some("use") => {
            let part = |x: &Node| match &x.form {
                Form::Text(t) => Form::Text(strokes(t, keep).into()),
                _ => refit(x, keep).form,
            };
            let all: Vec<Node> = (l.iter())
                .map(|x| Node {
                    at: x.at.clone(),
                    form: part(x),
                })
                .collect();
            Node {
                at: n.at.clone(),
                form: Form::List(all.into()),
            }
        }
        _ => fit(n, keep),
    }
}

/// The notes of a tune, only those bars fitted that would lose one; the others
/// to the letter. (One that goes over a bar's end is let be, with all of it.)
fn bar_by_bar(notes: &[Node], keep: f64) -> Vec<Node> {
    let mut bars: Vec<Vec<Node>> = Vec::new();
    let mut at = 0.0;
    for n in notes {
        let long = beats(n);
        let bar = ((at + 1e-6) / BEATS) as usize;
        if at + long > (bar + 1) as f64 * BEATS + 1e-6 {
            return notes.to_vec();
        }
        if bars.len() <= bar {
            bars.push(Vec::new());
        }
        if let Some(last) = bars.last_mut() {
            last.push(n.clone());
        }
        at += long;
    }
    let cut = BEATS * (1.0 - keep);
    let heard = |bar: &[Node]| {
        let mut at = 0.0;
        bar.iter().all(|n| {
            let from = at;
            at += beats(n);
            is_rest(n) || from + 1e-6 < keep * BEATS
        })
    };
    (bars.into_iter())
        .flat_map(|bar| match heard(&bar) {
            true => bar,
            false => tune(&bar, cut, 48).unwrap_or(bar),
        })
        .collect()
}

/// How many beats a note of a tune has: one, if it does not say.
fn beats(n: &Node) -> f64 {
    match n.list() {
        Some([_, long, ..]) => match &long.form {
            Form::Num(q, _) => q.to_f64(),
            _ => 1.0,
        },
        _ => 1.0,
    }
}

fn is_rest(n: &Node) -> bool {
    n.list().and_then(<[Node]>::first).unwrap_or(n).word() == Some("-")
}

/// The first note of a tune in `n` that begins where a bar has ended.
fn lost(n: &Node, keep: f64) -> Option<Node> {
    let l = n.list()?;
    if n.head() != Some("tune") {
        return l.iter().find_map(|x| lost(x, keep));
    }
    let mut at = 0.0;
    for x in l.iter().skip(1) {
        // (Thirds do not add up to whole beats, but for a hair.)
        if !is_rest(x) && (at + 1e-6) % BEATS >= keep * BEATS {
            return Some(x.clone());
        }
        at += beats(x);
    }
    None
}

fn fit(n: &Node, keep: f64) -> Node {
    // (The name of a book is no line of strokes, however long it is.)
    let Some(l) = n.list().filter(|_| n.head() != Some("use")) else {
        return n.clone();
    };
    let list = |l: Vec<Node>| Node {
        at: n.at.clone(),
        form: Form::List(l.into()),
    };
    if let (Some("tune"), Some((head, notes))) = (n.head(), l.split_first()) {
        let sung = tune(notes, BEATS * (1.0 - keep), 48).unwrap_or_else(|| notes.to_vec());
        return list(std::iter::once(head.clone()).chain(sung).collect());
    }
    let struck = |x: &Node| match &x.form {
        Form::Text(t) => Node {
            at: x.at.clone(),
            form: Form::Text(strokes(t, keep).into()),
        },
        _ => fit(x, keep),
    };
    list(l.iter().map(struck).collect())
}

/// A line of strokes, bars of sixteen: one that falls where there is no time
/// left comes as much sooner, if nothing is there. (A line in a length of
/// its own goes its own way.)
fn strokes(line: &str, keep: f64) -> String {
    let flat: Vec<char> = line.chars().filter(|c| *c != '|').collect();
    let strikes = |c: &char| c.is_ascii_alphanumeric() || *c == '#';
    let known = |c: &char| strikes(c) || matches!(c, '-' | '.' | ',' | '_');
    if flat.is_empty() || !flat.len().is_multiple_of(SLOTS) || !flat.iter().all(known) {
        return line.to_owned();
    }
    let left = (keep * SLOTS as f64).round() as usize;
    let by = SLOTS - left;
    // (Less than a beat is a limp, and all limp alike: feet stay with their
    // riff. A whole one takes the backbeat with it.)
    if by < SLOTS / 4 {
        return line.to_owned();
    }
    let bars: Vec<String> = (flat.chunks(SLOTS))
        .map(|bar| {
            let mut bar = bar.to_vec();
            for at in left..SLOTS {
                let c = bar.get(at).copied().unwrap_or('-');
                let to = at.checked_sub(by).and_then(|to| bar.get_mut(to));
                if let Some(to) = to.filter(|to| strikes(&c) && !strikes(to)) {
                    *to = c;
                }
                if let Some(x) = bar.get_mut(at) {
                    *x = '-';
                }
            }
            bar.into_iter().collect()
        })
        .collect();
    bars.join("|")
}

/// A note: what it is, its beats, and how it is meant.
type Sung = (Node, f64, Vec<Node>);

/// A tune whose every bar is `cut` beats shorter; its last note is written
/// on into what is not played. None if a note goes over a bar's end, or if
/// they are so already: what fits is let be, as it is written.
fn tune(notes: &[Node], cut: f64, parts: i64) -> Option<Vec<Node>> {
    let mut bars: Vec<Vec<Sung>> = Vec::new();
    let mut at = 0.0;
    for n in notes {
        let (what, len, marks) = match n.list() {
            None => (n.clone(), 1.0, Vec::new()),
            Some([what]) => (what.clone(), 1.0, Vec::new()),
            Some([what, second, marks @ ..]) => match &second.form {
                Form::Num(q, _) => (what.clone(), q.to_f64(), marks.to_vec()),
                _ => return None,
            },
            Some([]) => return None,
        };
        let bar = (at / BEATS + 1e-9) as usize;
        if at + len > (bar + 1) as f64 * BEATS + 1e-9 {
            return None;
        }
        bars.resize_with(bars.len().max(bar + 1), Vec::new);
        bars.get_mut(bar)?.push((what, len, marks));
        at += len;
    }
    let was: Vec<f64> = bars.iter().flatten().map(|n| n.1).collect();
    let mut out: Vec<Sung> = Vec::new();
    for mut bar in bars {
        shorten(&mut bar, cut);
        if let Some(last) = bar.last_mut() {
            last.1 += cut;
        }
        out.append(&mut bar);
    }
    let same = |(a, b): (&Sung, &f64)| (a.1 - b).abs() < 1e-9;
    if out.len() == was.len() && out.iter().zip(&was).all(same) {
        return None;
    }
    Some(out.into_iter().map(|n| written(n, parts)).collect())
}

/// `bar`, `cut` beats shorter: the last note long enough gives them up; if
/// none is, the last goes, and what it leaves over goes to the one before.
fn shorten(bar: &mut Vec<Sung>, mut cut: f64) {
    while cut > 1e-9 {
        if let Some(long) = bar.iter_mut().rev().find(|n| n.1 >= cut + 0.5 - 1e-9) {
            long.1 -= cut;
            return;
        }
        let Some(gone) = bar.pop() else {
            return;
        };
        cut -= gone.1;
        if cut < 0.0
            && let Some(last) = bar.last_mut()
        {
            last.1 -= cut;
        }
    }
}

fn written((what, len, marks): Sung, parts: i64) -> Node {
    if (len - 1.0).abs() < 1e-9 && marks.is_empty() {
        return what;
    }
    let at = what.at.clone();
    // (To so many parts of a beat: sixteenths, as pages have always been, or
    // forty-eighths, which thirds are too.)
    let beats = Q::bars((len * parts as f64).round() as i64)
        .over(Q::bars(parts))
        .unwrap_or(Q::BAR);
    let spelt: Rc<str> = match beats.den() % 3 {
        0 => format!("{}/{}", beats.num(), beats.den()).into(),
        _ => beats.to_f64().to_string().into(),
    };
    let len = Node {
        at: at.clone(),
        form: Form::Num(beats, spelt),
    };
    Node {
        at,
        form: Form::List([what, len].into_iter().chain(marks).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vau::read::{page, read};

    fn of(meter: &str, line: &str) -> String {
        let text = format!("(phrase a {line})\n(song t (meter {meter}))");
        let all = fitted(read("t", &text).unwrap());
        page(&all[..1]).trim().to_owned()
    }

    #[test]
    fn a_tune_fits_its_metre() {
        let three = of("3/4", "(tune (1 2) (2 2) 1 2 3 4 (5 3 hard) 4 (6 4))");
        assert_eq!(
            three,
            "(phrase a (tune (1 2) (2 2) 1 2 (3 2) (5 2 hard) (4 2) (6 4)))"
        );
        let seven = of("7/8", "(tune (1 2) (2 2) 1 2 3 4)");
        assert_eq!(seven, "(phrase a (tune (1 2) (2 2) 1 2 3 4))");
        let fits = "(tune (1 1) (2 1) (3 2) (5 2) (4 2))";
        assert_eq!(of("3/4", fits), format!("(phrase a {fits})"));
        // In four it is let be, and so is what goes over the bar.
        let long = "(tune (1 6) (5 10))";
        assert_eq!(of("3/4", long), format!("(phrase a {long})"));
        let four = "(tune (1 2) (2 2))";
        assert_eq!(of("1", four), format!("(phrase a {four})"));
    }

    #[test]
    fn a_stroke_with_no_time_left_comes_sooner() {
        let back = of("3/4", "(grid (snare \"----X-------X---\"))");
        assert_eq!(back, "(phrase a (grid (snare \"----X---X-------\")))");
        let seven = of("7/8", "(grid (kick \"X-----x-------x-\"))");
        assert_eq!(seven, "(phrase a (grid (kick \"X-----x-------x-\")))");
        // (Sixteen letters, as a bar has strokes.)
        let book = read("t", "(use \"baroque-concerto\") (song t (meter 3/4))").unwrap();
        assert_eq!(fitted(book)[0].to_string(), "(use \"baroque-concerto\")");
        let own = "(pulse \"X.xx..X\" way)";
        assert_eq!(of("7/8", own), format!("(phrase a {own})"));
    }

    /// Thirds of a beat add up to whole bars, and what comes after them is in
    /// its bar; and what is not is still told.
    #[test]
    fn a_bar_of_thirds_is_a_bar() {
        let one = |s: &str| read("t", s).unwrap()[0].clone();
        let first = fit(&one("(tune (1 4) (5 4))"), 0.75);
        let thirds = "(0 1/3) (1 1/3) (0 1/3) (2 1/3) (0 1/3) (1 1/3) (0 1/3) (2 1/3) (1 4/3)";
        let now = one(&format!(
            "(tune {thirds} {thirds} {thirds} {thirds} (7 1/4) (4 15/4))"
        ));
        let now = refitted(&now, &first, 0.75);
        assert!(now.is_ok(), "{:?}", now.err().map(|n| n.to_string()));
        // (A grace before the last note, both of them heard: let be.)
        let graced = one("(seq (tune (1 5/2) (2 1/4) (1 5/4)) (tune (1 2) (2 1) (3 1)))");
        let got = refitted(&graced, &first, 0.75).unwrap().to_string();
        assert!(
            got.starts_with("(seq (tune (1 5/2) (2 1/4) (1 5/4)) (tune "),
            "{got}"
        );
        assert!(!got.contains("(3 1)"), "{got}");
        // Of a bar that loses a note the others keep their thirds.
        let losing = one(&format!(
            "(tune {thirds} (1 1) (2 1/3) (3 5/3) (4 1/2) (5 1/2) {thirds})"
        ));
        let got = refitted(&losing, &first, 0.75).unwrap().to_string();
        assert!(got.contains(&format!("(tune {thirds} ")), "{got}");
        assert!(got.ends_with(&format!(" {thirds})")), "{got}");
        assert!(!got.contains("(5 1/2)") && got.contains("(2 1/3)"), "{got}");
        // (Over the end of its bar: nothing can be fitted, and the 3 is lost.)
        let over = one("(tune (1 2) (2 3/2) (3 5/2) (4 2))");
        let lost = refitted(&over, &first, 0.75).unwrap_err();
        assert_eq!(lost.to_string(), "(3 5/2)");
    }
}
