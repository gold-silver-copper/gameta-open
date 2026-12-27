//! Who can play what: every instrument there is, asked what can be heard of it,
//! and every chair of a band, what it asks. A book hires for a chair, `(whoever
//! 'lead)`, and says only what is special: who stays out and why, who is likelier.
//! A new row is in every chair it can play by itself.

use super::eval::{Eval, Here, R, Value};
use super::play::{Instrument, compass, instrument, instruments, row_of};
use super::read::{Form, Node};
use crate::pattern::time::Q;
use crate::pattern::tower::genre::Sound;
use std::collections::BTreeSet;
use std::sync::OnceLock;
use synth::instruments::node::catalogue;
use synth::instruments::{Family, Kind};

/// What can be heard of an instrument.
#[derive(Clone, Debug)]
pub(super) struct Row {
    pub name: String,
    pub role: Kind,
    /// Whom it belongs to: the word a book leaves them all out by.
    pub kin: &'static str,
    /// The lowest and the highest note it has.
    pub reach: Option<(f32, f32)>,
    /// Whether a note is there as long as it is written, or dies away by itself.
    pub lasts: bool,
    /// Whether a note let go rings on over the next ones.
    pub rings: bool,
    /// Whether a chord is so many of them, a body a note (a bow, a horn), and not one.
    pub bodies: bool,
    /// Whether it speaks at once, or swells.
    pub quick: bool,
    /// Whether it plays more notes than one at a time.
    pub many: bool,
    /// Whether its kick is heard by its click.
    pub clicks: bool,
    /// How long its kick is (s), where its row says so.
    pub kick: Option<f32>,
}

impl Row {
    fn is(&self, kin: &[&str]) -> bool {
        kin.contains(&self.kin)
    }
}

/// Whose it is, whether it is quick, and plays many at once. (Without a rest arm: a
/// new sound has to say.)
fn heard(i: Instrument) -> (&'static str, bool, bool) {
    let s = match i {
        Instrument::Kit(k) if k.is_acoustic() => return ("kits", true, true),
        Instrument::Kit(_) => return ("machines", true, true),
        Instrument::Gabber(_) => return ("kicks", true, false),
        Instrument::Noise(_) => return ("winds", true, false),
        Instrument::Deck => return ("decks", true, true),
        Instrument::Brass(_) => return ("brass", true, true),
        Instrument::Sound(s) => s,
    };
    match s {
        Sound::Tone(p) if p.family == Family::Guitar => ("guitars", true, false),
        Sound::Tone(p) => ("synths", true, p.kind == Kind::Colour),
        Sound::Eight(_) => ("808s", true, false),
        Sound::Guitar(g) if g.kind == Kind::Chords && g.patch.voicing.is_some() => {
            ("amps", true, true)
        }
        Sound::Guitar(_) => ("guitars", true, true),
        Sound::Wub(_) | Sound::Formant(..) => ("wobbles", true, false),
        Sound::Cloud(_) => ("pads", false, true),
        Sound::SawPad => ("synths", false, true),
        Sound::Wave(p) => ("synths", p.preset.name == "glass", true),
        Sound::SawLead => ("synths", true, true),
        Sound::Acid | Sound::Chip(_) => ("synths", true, false),
        Sound::Struck(m) => ("synths", true, m.chordal()),
        Sound::Pluck => ("synths", true, true),
        Sound::Lute(_) | Sound::Sitar => ("plucked", true, true),
        Sound::Bars(p) if p.family == Family::Gong => ("gongs", true, true),
        Sound::Bars(p) if p.family == Family::Keys => ("keys", true, true),
        Sound::Bars(_) => ("bars", true, true),
        Sound::Harpsichord | Sound::Clavinet | Sound::Grand | Sound::Tines(_) => {
            ("keys", true, true)
        }
        Sound::Choir(_) => ("singers", false, true),
        Sound::PipePad => ("organs", false, true),
        Sound::Pipes | Sound::Wheels => ("organs", true, true),
        Sound::Wood(_) => ("woods", true, true),
        Sound::Hand(p) => ("hands", true, !p.mono()),
        Sound::Violin | Sound::Viola | Sound::Cello | Sound::Upright => ("bowed", true, true),
        Sound::BowedLow => ("bowed", false, true),
    }
}

/// Every instrument there is, once.
pub(super) fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let all = catalogue();
        let held = all.iter().filter(|e| e.lasts());
        let lasts: BTreeSet<&str> = held.map(|e| e.name()).collect();
        (instruments().into_iter())
            .filter_map(|name| {
                let (i, role) = instrument(&name)?;
                let (kin, quick, many) = heard(i);
                let rings = all.iter().any(|e| e.name() == row_of(i) && e.rings());
                Some(Row {
                    rings,
                    bodies: name == "bowed-low"
                        || all.iter().any(|e| e.name() == row_of(i) && e.mono()),
                    role,
                    kin,
                    reach: compass(i, role),
                    // (The low strings together are no row of the catalogue: cellos.)
                    lasts: lasts.contains(row_of(i)) || name == "bowed-low",
                    quick,
                    many,
                    clicks: matches!(i, Instrument::Kit(k) if k.clicks()),
                    kick: match i {
                        Instrument::Gabber(g) => Some(g.hold + g.decay),
                        _ => None,
                    },
                    name,
                })
            })
            .collect()
    })
}

/// A chair: its word, the lowest and the highest note its line has where a book does
/// not say (`reaching`), and what else it asks of whoever sits in it.
pub(super) type Chair = (&'static str, Option<(f32, f32)>, fn(&Row) -> bool);

pub(super) const CHAIRS: &[Chair] = &[
    // The low line of a band, note by note, each over before the next. (A gong rings
    // on, a mouth wobbles.)
    ("bass", Some((36.0, 48.0)), |r| {
        r.quick && !r.is(&["gongs", "wobbles", "amps", "singers"])
    }),
    // Under the bass: a low note that stands, or an 808's long fall.
    ("sub", Some((30.0, 45.0)), |r| {
        let held = r.role == Kind::Bass && r.lasts && r.is(&["synths"]);
        held || r.is(&["808s"]) || r.name == "deep-bass"
    }),
    // A mouth that opens and shuts.
    ("growl", None, |r| r.is(&["wobbles"])),
    // A riff through an amp.
    ("riff", None, |r| r.is(&["amps"])),
    // A tune: at once, and an octave and more over the middle.
    ("lead", Some((62.0, 76.0)), |r| {
        r.quick && r.role != Kind::Bass && !r.is(&["amps", "wobbles"])
    }),
    // A tune of long notes: they last, and may swell.
    ("singer", Some((62.0, 74.0)), |r| {
        r.lasts && r.role != Kind::Bass && !r.is(&["amps", "wobbles"])
    }),
    // Chords that stand.
    ("pad", Some((48.0, 64.0)), |r| {
        r.lasts && r.many && !r.is(&["amps", "guitars", "woods"])
    }),
    // Chords and figures that are struck.
    ("keys", Some((48.0, 72.0)), |r| {
        r.quick && r.many && r.is(&["keys", "organs", "plucked", "bars"])
    }),
    // Metal that rings.
    ("bell", None, |r| {
        r.is(&["gongs", "bars"]) || r.name == "tubular-bells"
    }),
    ("kit", None, |r| r.is(DRUMS) && !one_piece(r)),
    // Somebody with sticks; one who walks, whose kick is no click; and one in the dark
    // (its hats are brought down there: `BROUGHT`).
    ("drummer", None, |r| r.is(&["kits"])),
    ("marcher", None, |r| r.is(&["kits"]) && !r.clicks),
    ("dark-kit", None, |r| {
        r.is(DRUMS) && !one_piece(r) && !r.clicks
    }),
    ("kick", None, |r| {
        r.is(DRUMS) && !one_piece(r) || r.is(&["kicks"])
    }),
    // A kick alone, driven until it is a tone.
    ("gabber", None, |r| r.is(&["kicks"])),
    // (A dull hat has the 808's clap.)
    ("clap", None, |r| r.is(DRUMS)),
    ("hats", None, |r| r.is(DRUMS) && r.name != "low-clap"),
    // A rise, a fall, a wind.
    ("riser", None, |r| r.is(&["winds"])),
];

/// Whoever has a kit's pieces.
const DRUMS: &[&str] = &["kits", "machines"];

/// What a chair asks of how they play in it: a word they have, and where it is, unless
/// the book says it itself.
const BROUGHT: &[(&str, &str, &str)] = &[
    ("dark-kit", "hats-tune", "-4"),
    ("dark-kit", "hammer", "0.65"),
    ("dark-kit", "age", "0.5"),
];

/// A machine that is one of its pieces.
fn one_piece(r: &Row) -> bool {
    ["low-clap", "dull-hat"].contains(&&*r.name)
}

/// Who is in no chair, whatever a book says, and why.
pub(super) const KEPT_OUT: &[(&str, &str)] = &[
    ("tape-deck", "it plays what others put on tape"),
    ("harmonica", "it clicks where a note ends"),
    ("brostep-bass", "the owner decides on harsh basses"),
    ("riddim-bass", "the owner decides on harsh basses"),
    ("tearout-bass", "the owner decides on harsh basses"),
    ("colorbass-bass", "the owner decides on harsh basses"),
];

/// Who can sit in a chair, with a line from its lowest note to its highest that is
/// played as it is written or so many octaves up: the chair's own, or a book's.
pub(super) fn who_can(
    chair: &Chair,
    line: Option<(f32, f32)>,
    ups: (i64, i64),
) -> Vec<&'static Row> {
    let line = line.or(chair.1);
    let has = |r: &&Row| match (line, r.reach) {
        (None, _) => true,
        (Some((least, most)), Some(reach)) => octaves(reach, least, most, ups).is_some(),
        (Some(_), None) => false,
    };
    let kept = |r: &&Row| KEPT_OUT.iter().any(|k| k.0 == r.name);
    (rows().iter())
        .filter(|r| chair.2(r) && !kept(r) && has(r))
        .collect()
}

/// Who a page's players are, where it names them itself: they are in the band, and
/// nobody hires them a second time.
pub(super) fn seat_named(ev: &mut Eval, players: &[Node]) {
    for p in players.iter().skip(1) {
        let who = p.list().and_then(|l| l.get(1));
        let Some(name) = who.and_then(|w| w.word().or(w.head())) else {
            continue;
        };
        if rows().iter().any(|r| r.name == name) {
            ev.hired.push(name.to_owned());
        }
    }
}

/// How many octaves up a part from `least` to `most` has to go to be all there, of
/// those from the first of `ups` to the second: the fewest, down before up.
fn octaves(reach: (f32, f32), least: f32, most: f32, ups: (i64, i64)) -> Option<i64> {
    let there = |up: &i64| {
        let by = 12.0 * *up as f32;
        reach.0 <= least + by && most + by <= reach.1
    };
    (0..=9)
        .flat_map(|n| [-n, n])
        .filter(|up| (ups.0..=ups.1).contains(up))
        .find(there)
}

/// `(hired '808s)` (or an instrument's own name): how many of that kin (or that
/// instrument) are already in the band: whom the page names itself, and whoever was
/// hired before this is asked. (Who is hired after it is not counted: the order counts.)
pub(super) fn hired(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [who] = x else {
        return call.fault("(hired who)");
    };
    let word = match ev.eval(who, here)? {
        Value::Code(n) => n.to_string(),
        _ => String::new(),
    };
    if !rows().iter().any(|r| r.name == word || r.kin == word) {
        return who.fault(format!("`{word}` is no instrument, and nobody's kin"));
    }
    let is = |h: &&String| {
        let mut all = rows().iter();
        all.any(|r| r.name == **h && (r.name == word || r.kin == word))
    };
    Ok(Value::Num(Q::bars(
        ev.hired.iter().filter(is).count() as i64
    )))
}

/// `(octaves-to horn 57 74)`: how many octaves up an instrument has a part between
/// these two notes, the fewest there are; 9 if in none.
/// `(octaves-to horn 57 74 69)`: of those in which nothing is over the last, if there
/// are any.
pub(super) fn octaves_to(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [who, least, most, top @ ..] = x else {
        return call.fault("(octaves-to who least most) or (octaves-to who least most top)");
    };
    let word = match ev.eval(who, here)? {
        Value::Code(n) => n.head().or(n.word()).unwrap_or_default().to_owned(),
        _ => String::new(),
    };
    let Some(row) = rows().iter().find(|r| r.name == word) else {
        return who.fault(format!("`{word}` is no instrument"));
    };
    let least = ev.num(least, here)?.to_f64() as f32;
    let most = ev.num(most, here)?.to_f64() as f32;
    // (Under `top`, if they have it there: a low part is low, whoever plays it.)
    let under = match top {
        [t] => (((ev.num(t, here)?.to_f64() as f32 - most) / 12.0).floor() as i64).min(2),
        _ => 2,
    };
    let in_reach = |ups| row.reach.and_then(|r| octaves(r, least, most, ups));
    let up = in_reach((-3, under)).or_else(|| in_reach((-3, 2)));
    Ok(Value::Num(Q::bars(up.unwrap_or(9))))
}

/// `(whoever 'lead (except brass "why") (likelier cello) (reaching 57 74) (singers 1/6)
/// (cello (bow-force 1.4)))`: one of all who can sit in that chair and is not in the
/// band yet (any, if all are), with what is said of how they play here.
///   `(except who... "why")`: not they, or all of their kin; `(guess "why")` where it
///   is one, and `(when (< 160 bpm))` before it where it hangs on something;
///   `(likelier who...)`: twice as likely, and no more: a chance is not a fence;
///   `(reaching 43 69)`: the line's own lowest and highest note, in the place of the
///   chair's: only who has all of it as it is written, or `(reaching 43 69 -1 2)` in
///   the nearest octave from one down to two up (the book moves it: `octaves-to`);
///   `(let-go)`: only whose note is over when it is let go: a bell's tune is a cluster;
///   `(lasts)`: only whose note is there as long as it is written;
///   `(one-body)`: only who plays a chord alone (four horns cost four times one);
///   `(singers 1/6)`: real voices, in one song of six, and else in none;
///   `(kicks-every 0.5)`: so many seconds from kick to kick, and a kick that sounds
///   for two fifths of them is twice as likely.
pub(super) fn whoever(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((seat, said)) = x.split_first() else {
        return call.fault("(whoever chair ...)");
    };
    let word = match ev.eval(seat, here)? {
        Value::Code(n) => n.to_string(),
        _ => String::new(),
    };
    let Some(chair) = CHAIRS.iter().find(|c| c.0 == word) else {
        let all: Vec<&str> = CHAIRS.iter().map(|c| c.0).collect();
        return seat.fault(format!(
            "`{word}` is no chair: there are {}",
            all.join(", ")
        ));
    };
    let (mut out, mut twice, mut pinned) = (Vec::new(), Vec::new(), Vec::new());
    let (mut line, mut ups) = (None, (0, 0));
    let (mut voices, mut let_go, mut lasts, mut one) = (false, false, false, false);
    for s in said {
        match (s.head(), s.list()) {
            (Some("except"), Some([_, who @ .., why])) => {
                if !is_reason(why) {
                    return s.fault("a reason one can hear stands last: (except who \"why\")");
                }
                let (hangs, who) = match who.split_last() {
                    Some((w, who)) if w.head() == Some("when") => (Some(w), who),
                    _ => (None, who),
                };
                let names = named(s, who)?;
                let so = match hangs.and_then(Node::list) {
                    Some([_, on]) => ev.num(on, here)?.num() != 0,
                    Some(_) => return s.fault("(when condition)"),
                    None => true,
                };
                if so {
                    out.extend(names);
                }
            }
            (Some("likelier"), Some([_, who @ ..])) => twice.extend(named(s, who)?),
            (Some("reaching"), Some([_, least, most, over @ ..])) => {
                let (least, most) = (ev.num(least, here)?, ev.num(most, here)?);
                line = Some((least.to_f64() as f32, most.to_f64() as f32));
                ups = match over {
                    [] => (0, 0),
                    [a, b] => (ev.whole(a, here)?, ev.whole(b, here)?),
                    _ => return s.fault("(reaching least most) or (reaching least most -1 2)"),
                };
            }
            (Some("kicks-every"), Some([_, apart])) => {
                let apart = ev.num(apart, here)?.to_f64() as f32;
                let fills = |r: &&Row| r.kick.is_some_and(|k| k >= 0.4 * apart);
                twice.extend(rows().iter().filter(fills).map(|r| &*r.name));
            }
            (Some("let-go"), Some([_])) => let_go = true,
            (Some("lasts"), Some([_])) => lasts = true,
            (Some("one-body"), Some([_])) => one = true,
            (Some("singers"), Some([_, share])) => {
                let share = ev.num(share, here)?.to_f64();
                voices = ev.draw_as(&format!("singers in {call}")) < share;
            }
            (Some(name), Some(_)) if instrument(name).is_some() => pinned.push(s),
            _ => {
                return s.fault(
                    "(whoever chair (except who \"why\") (likelier who) (reaching least most) \
                     (let-go) (lasts) (one-body) (singers 1/6) (kicks-every 0.5) (instrument (setting 1)))",
                );
            }
        }
    }
    let is = |all: &[&str], r: &Row| all.iter().any(|n| *n == r.name || *n == r.kin);
    let mut can = who_can(chair, line, ups);
    can.retain(|r| !is(&out, r) && !(let_go && r.rings) && (r.lasts || !lasts));
    can.retain(|r| !(one && r.bodies));
    // (Real voices, if any have the line: else it is somebody else's.)
    let voices = voices && can.iter().any(|r| r.kin == "singers");
    can.retain(|r| (r.kin == "singers") == voices);
    if can.iter().any(|r| !ev.hired.contains(&r.name)) {
        can.retain(|r| !ev.hired.contains(&r.name));
    }
    let more: Vec<&Row> = can.iter().copied().filter(|r| is(&twice, r)).collect();
    can.extend(more);
    let k = (ev.draw(call) * can.len() as f64) as usize;
    let Some(row) = can.get(k) else {
        return call.fault(format!("nobody can sit in this `{word}`"));
    };
    ev.hired.push(row.name.clone());
    let plain = call.saying(Form::Word(row.name.as_str().into()));
    let so = pinned
        .into_iter()
        .find(|s| s.head() == Some(row.name.as_str()));
    let so = so.cloned().unwrap_or(plain);
    let mut said = so.list().map_or(vec![so.clone()], <[Node]>::to_vec);
    for (_, word, at) in BROUGHT.iter().filter(|b| b.0 == chair.0) {
        if !said.iter().any(|s| s.head() == Some(*word)) {
            said.extend(super::read::read("chairs", &format!("({word} {at})"))?);
        }
    }
    Ok(Value::Code(match said.len() {
        1 => so,
        _ => call.saying(Form::List(said.into())),
    }))
}

/// `"why"`, or `(guess "why")`.
fn is_reason(why: &Node) -> bool {
    let text = |n: &Node| matches!(&n.form, Form::Text(t) if !t.is_empty());
    match why.list() {
        Some([g, t]) => g.word() == Some("guess") && text(t),
        _ => text(why),
    }
}

/// These names, each an instrument or all of a kin.
fn named<'a>(said: &Node, who: &'a [Node]) -> R<Vec<&'a str>> {
    let mut out = Vec::new();
    for w in who {
        let name = w.word().unwrap_or_default();
        if !rows().iter().any(|r| r.name == name || r.kin == name) {
            return w.fault(format!("`{w}` is no instrument, and nobody's kin"));
        }
        out.push(name);
    }
    if out.is_empty() {
        return said.fault("who?");
    }
    Ok(out)
}
