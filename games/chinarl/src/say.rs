//! Sentences in Chinese and English made from one meaning, so the two
//! always say the same thing. The parts that carry the meaning are marked
//! alike in both ([`Tone`]): the tiger is one colour wherever it is named,
//! which lets a reader line the languages up without being taught to.

use crate::lexicon::{Noun, Verb, Who};
use english::{English, Form, Number, Person, Tense};

/// What a run of words is about; an art direction gives each its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Foe,
    Friend,
    Gear,
    Body,
    Deed,
    Place,
}

pub type Run = (String, Tone);

/// One thing said, in both languages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub zh: Vec<Run>,
    pub en: Vec<Run>,
}

fn run(text: impl Into<String>, tone: Tone) -> Run {
    (text.into(), tone)
}

fn tone(who: Who) -> Tone {
    match who {
        Who::Me => Tone::Plain,
        _ if who.hostile() => Tone::Foe,
        _ => Tone::Friend,
    }
}

fn verb(who: Who, base: &str) -> String {
    let person = if who == Who::Me {
        Person::Second
    } else {
        Person::Third
    };
    English::verb(
        base,
        &person,
        &Number::Singular,
        &Tense::Present,
        &Form::Finite,
    )
}

fn the(who: Who) -> String {
    match who {
        Who::Me => "you".into(),
        _ => format!("the {}", who.noun().en),
    }
}

fn whose(who: Who) -> String {
    match who {
        Who::Me => "your".into(),
        _ => English::add_possessive(&the(who)),
    }
}

/// The first letter of the English made a capital.
fn begun(mut runs: Vec<Run>) -> Vec<Run> {
    if let Some((first, _)) = runs.first_mut() {
        *first = English::capitalize_first(first);
    }
    runs
}

/// A blow: 你用铁剑砍中了老虎的肩膀。 "You slash the tiger's shoulder with
/// your iron sword."
pub fn strike(who: Who, deed: Verb, whom: Who, part: Noun, with: Option<Noun>) -> Line {
    let mut zh = vec![run(who.noun().zh, tone(who))];
    if let Some(gear) = with {
        zh.push(run("用", Tone::Plain));
        zh.push(run(gear.zh, Tone::Gear));
    }
    zh.extend([
        run(deed.zh, Tone::Deed),
        run("了", Tone::Plain),
        run(whom.noun().zh, tone(whom)),
        run("的", Tone::Plain),
        run(part.zh, Tone::Body),
        run("。", Tone::Plain),
    ]);
    let mut en = vec![
        run(the(who), tone(who)),
        run(format!(" {} ", verb(who, deed.en)), Tone::Deed),
        run(whose(whom), tone(whom)),
        run(format!(" {}", part.en), Tone::Body),
    ];
    if let Some(gear) = with {
        en.push(run(format!(" with {} ", whose(who)), Tone::Plain));
        en.push(run(gear.en, Tone::Gear));
    }
    en.push(run(".", Tone::Plain));
    Line { zh, en: begun(en) }
}

/// 老虎死了。 "The tiger dies."
pub fn death(who: Who) -> Line {
    Line {
        zh: vec![run(who.noun().zh, tone(who)), run("死了。", Tone::Deed)],
        en: begun(vec![
            run(the(who), tone(who)),
            run(format!(" {}.", verb(who, "die")), Tone::Deed),
        ]),
    }
}

/// 你看见一只老虎。 "You see a tiger." `measure` is the counting word.
pub fn sight(whom: Who, measure: &str) -> Line {
    let name = whom.noun();
    let article = if name.en.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    Line {
        zh: vec![
            run(format!("你看见一{measure}"), Tone::Plain),
            run(name.zh, tone(whom)),
            run("。", Tone::Plain),
        ],
        en: vec![
            run(format!("You see {article} "), Tone::Plain),
            run(name.en, tone(whom)),
            run(".", Tone::Plain),
        ],
    }
}

/// 你走上石桥。 "You step onto the stone bridge."
pub fn arrive(zh: (&str, &str), en: (&str, &str)) -> Line {
    Line {
        zh: vec![
            run(zh.0, Tone::Plain),
            run(zh.1, Tone::Place),
            run("。", Tone::Plain),
        ],
        en: vec![
            run(en.0, Tone::Plain),
            run(en.1, Tone::Place),
            run(".", Tone::Plain),
        ],
    }
}

/// A sentence with no parts of its own (the weather, the hour).
pub fn plain(zh: &str, en: &str) -> Line {
    Line {
        zh: vec![run(zh, Tone::Plain)],
        en: vec![run(en, Tone::Plain)],
    }
}
