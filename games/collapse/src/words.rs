//! What the game says: the chronicle of a year, a tablet in words, and what the archaeologists
//! make of what they find beside what it was.

use crate::sim::remains::{Find, Ground, What};
use crate::sim::{Clay, Deed, End, Event, FIRST_YEAR, Good, Load, Pact, Seat, Tablet, World};

/// A year of the simulation as BC.
pub fn bc(year: u16) -> u16 {
    FIRST_YEAR.saturating_sub(year)
}

/// People in tens of thousands, as a number to read.
pub fn people(tens_of_thousands: f32) -> String {
    let hundreds = (tens_of_thousands * 100.0).round().max(0.0) as u32;
    match hundreds {
        0 => "a few".into(),
        1..=9 => format!("{hundreds}00"),
        _ => format!("{},{}00", hundreds / 10, hundreds % 10),
    }
}

pub fn load(l: Load) -> String {
    match (l.good, l.amount) {
        (_, 0) => "nothing".into(),
        (Good::Water, _) => "the river's water".into(),
        (good, amount) => format!("{amount} {}", good.name()),
    }
}

/// A tablet as one court reads it.
pub fn pact(t: &Tablet, me: Seat) -> String {
    let other = t.other(me).name();
    match (t.gives(me), t.takes(me)) {
        (Some(gives), Some(takes)) => {
            format!("Each year {} to {other} for {}", load(gives), load(takes))
        }
        _ => format!("Brotherhood with {other}: bread in hunger, spears in war"),
    }
}

pub fn clay(t: &Tablet) -> &'static str {
    match t.clay {
        Clay::Offered => "unsealed",
        Clay::Wet => "wet",
        Clay::Fired(_) => "fired",
    }
}

/// One line of the chronicle. `me` is told of its own affairs as "you".
pub fn event(e: &Event, me: Seat) -> String {
    let n = |s: Seat| {
        if s == me {
            "you".to_string()
        } else {
            s.name().to_string()
        }
    };
    let cap = |s: String| {
        let mut c = s.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    };
    // "you have", "Ugarit has".
    let have = |s: Seat| {
        if s == me {
            "you have".to_string()
        } else {
            format!("{} has", s.name())
        }
    };
    let whose = |s: Seat| {
        if s == me {
            "your".to_string()
        } else {
            format!("{}'s", s.name())
        }
    };
    let of = |many: f32, from: Seat| {
        if from == me {
            format!("{} of your people", people(many))
        } else {
            format!("{} people of {}", people(many), from.name())
        }
    };
    let line = match *e {
        Event::Offered(a, b) => format!("{} sent a tablet to {}", n(a), n(b)),
        Event::Sealed(a, b) => format!("{} and {} sealed a tablet", n(a), n(b)),
        Event::Fired(a, b) => format!("{} and {} fired their tablet", n(a), n(b)),
        Event::Married(a, b) => format!("{} house married into {} house", whose(a), whose(b)),
        Event::Missed(a, b) => format!("{} did not deliver what was promised to {}", n(a), n(b)),
        Event::Ended(a, b, end) => {
            let between = format!("between {} and {}", n(a), n(b));
            match end {
                End::Kept => format!("a tablet {between} ran its years"),
                End::Unanswered => format!("{} left the tablet from {} unsealed", n(b), n(a)),
                End::Wiped(who) => format!("{} wiped a wet tablet {between}", n(who)),
                End::Broken(who) => format!("{} broken the fired oath {between}", have(who)),
                End::Fell(who) => format!("{} fall ended the tablet {between}", whose(who)),
            }
        }
        Event::SkimFound(thief, a, b) => {
            format!(
                "{} caught changing the figures between {} and {}",
                if thief == me {
                    "you were".into()
                } else {
                    format!("{} was", thief.name())
                },
                n(a),
                n(b)
            )
        }
        Event::Quake(a) => format!("the ground shook under {}", n(a)),
        Event::Plague(a) => format!("plague came to {}", n(a)),
        Event::Hunger(a, share) => format!(
            "{} no bread for {:.0} in 100 people",
            have(a),
            share * 100.0
        ),
        Event::Rising(a, _) => format!("one of {} provinces rose", whose(a)),
        Event::Admitted(host, from, many) => format!("{} gave land to {}", n(host), of(many, from)),
        Event::Fed(host, from, many) => {
            format!("{} fed {} and sent them on", n(host), of(many, from))
        }
        Event::TurnedAway(host, from, many) => {
            format!("{} shut the gates on {}", n(host), of(many, from))
        }
        Event::Repelled(host, from) => format!(
            "{} held the walls against the people of {}",
            n(host),
            from.name()
        ),
        Event::Plundered(host, from) => {
            format!("the people of {} plundered {}", from.name(), n(host))
        }
        Event::Burned(host, from) => format!(
            "{} burned. The people of {} did it",
            if host == me {
                "your palace".into()
            } else {
                n(host)
            },
            from.name()
        ),
        Event::Abandoned(a) => format!(
            "{} left empty",
            if a == me {
                "your palace was".into()
            } else {
                format!("{} was", n(a))
            }
        ),
        Event::Settled(place, from, many) => {
            format!(
                "{} settled in the ruins of {}",
                of(many, from),
                place.name()
            )
        }
        Event::Aided(a, b, much) => {
            let much = if much < 1.0 {
                "a little".into()
            } else {
                format!("{much:.0}")
            };
            format!("{} sent {much} grain to {} as a brother", n(a), n(b))
        }
        Event::Marched(a, b) => format!("{} sent an army against {}", n(a), n(b)),
        Event::Raised(a, d) => format!("{} raised a stone: {}", n(a), deed(d)),
        Event::TornDown(a) => format!("{} pulled down a monument for the wall", n(a)),
    };
    cap(line) + "."
}

/// Whether an event is one to stop for: a palace lost, an oath broken, or anything grave at home.
pub fn grave(e: &Event, me: Seat) -> bool {
    match e {
        Event::Burned(..) | Event::Abandoned(_) | Event::Ended(_, _, End::Broken(_)) => true,
        Event::Hunger(a, share) => *a == me && *share > 0.1,
        Event::Rising(a, _) | Event::Quake(a) | Event::Plague(a) => *a == me,
        Event::Plundered(a, _) => *a == me,
        Event::Marched(_, b) => *b == me,
        _ => false,
    }
}

pub fn deed(d: Deed) -> String {
    match d {
        Deed::Ancestors => "an old king's name".into(),
        Deed::Victory => "\u{201c}I smote the wretched enemy\u{201d}".into(),
        Deed::FedTheHungry => "\u{201c}I gave bread to the hungry\u{201d}".into(),
        Deed::Brotherhood(s) => format!("\u{201c}{} is my brother for ever\u{201d}", s.name()),
        Deed::Endured => "\u{201c}In the evil years I endured\u{201d}".into(),
    }
}

/// How one find is told twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Telling {
    pub title: String,
    /// What the diggers write.
    pub reading: String,
    /// What happened.
    pub truth: String,
    /// The two disagree.
    pub wrong: bool,
}

/// What is read in a find of `me`'s and what it was. The errors are the kind real excavations
/// have made and mended: a boast taken at its word, a gift for tribute, a storeroom for a temple.
pub fn telling(w: &World, me: Seat, find: &Find) -> Telling {
    let year = bc(find.year);
    let place = me.name();
    let t = |title: String, reading: String, truth: String, wrong: bool| Telling {
        title,
        reading,
        truth,
        wrong,
    };
    match &find.what {
        What::Stone(m) => match (m.deed, m.honest) {
            (Deed::Ancestors, _) => t(
                "Worn stelae".into(),
                "The founders of the dynasty, probably.".into(),
                "Older than your reign. Nobody at your court could read it either.".into(),
                true,
            ),
            (d, true) => t(
                "A royal inscription".into(),
                format!(
                    "The king says: {}. Historians doubt it: kings always say so.",
                    deed(d)
                ),
                format!("It was true. You had it carved in {year} BC."),
                true,
            ),
            (d, false) => t(
                "A royal inscription".into(),
                format!("The king says: {}. It is in every textbook.", deed(d)),
                format!("It never happened. You had it carved in {year} BC all the same."),
                true,
            ),
        },
        What::Spolia(n) => t(
            "Carved blocks, upside down in a wall".into(),
            format!("{n} courses, built in haste. Fragments of older inscriptions face inwards."),
            "Stone that could have been a name. It held a gate instead.".into(),
            false,
        ),
        What::Tablet { tablet, copy } => {
            let other = tablet.other(me).name();
            let title = match (copy, tablet.fired()) {
                (Some(at), _) => format!("Your treaty, found at {}", at.name()),
                (None, true) => "A fired tablet".into(),
                (None, false) => "A tablet baked by the fire".into(),
            };
            match (tablet.pact, tablet.end) {
                (_, Some((_, End::Broken(who)))) if who == me => t(
                    title,
                    format!("A complaint. {place} is called faithless; the rest of {place}'s history is read in its light."),
                    format!("You broke your oath to {other}."),
                    false,
                ),
                (_, Some((when, End::Broken(_)))) => t(
                    title,
                    format!("An alliance of {place} and {other}, thought to have lasted for generations."),
                    format!("{other} broke it in {} BC.", bc(when)),
                    true,
                ),
                (Pact::Brothers, _) => t(
                    title,
                    format!("A marriage between {place} and {other}. The bride's name is broken away."),
                    "Sealed for bread and spears. The child who was sent was real; the clay kept only that she went.".into(),
                    false,
                ),
                (Pact::Trade { give, take }, _) if give.amount == 0 || take.amount == 0 => {
                    let giver = if give.amount == 0 { tablet.to } else { tablet.from };
                    t(
                        title,
                        format!("Tribute: {} was the vassal.", giver.name()),
                        format!("A gift. {} asked nothing for it.", giver.name()),
                        true,
                    )
                }
                (Pact::Trade { give, take }, _) => {
                    let deal = format!("{} against {}, each year", load(give), load(take));
                    if tablet.fired() {
                        t(title, format!("{deal}. {place} and {other} traded as equals."), format!("Fired in {year} BC, and it held as long as both did."), false)
                    } else {
                        t(
                            title,
                            format!("{deal}. The last letters of {place}, still in the kiln when the enemy came."),
                            "There was no kiln. It was soft clay on a shelf, and the palace burned round it.".into(),
                            true,
                        )
                    }
                }
            }
        }
        What::Letter(at) => t(
            format!("A letter found at {}", at.name()),
            String::from(
                "\u{201c}The enemy's ships are here. They have burned my towns.\u{201d} The enemy is not named; perhaps a natural disaster.",
            ),
            format!(
                "It was you. {} was writing to anyone who would read.",
                at.name()
            ),
            true,
        ),
        What::Mud(n) => t(
            "Grey mud".into(),
            "Nothing to report.".into(),
            format!("{n} tablets you never fired. Every promise in them was real."),
            true,
        ),
        What::Ash(when) => {
            let by = w.log.iter().find_map(|(y, e)| match e {
                Event::Burned(at, by) if at == &me && y == when => Some(*by),
                _ => None,
            });
            t(
                "A layer of ash".into(),
                "Destroyed by the Sea Peoples, whoever they were.".into(),
                by.map_or("Your palace burned.".into(), |by| {
                    format!("They were people of {}, and they were hungry.", by.name())
                }),
                true,
            )
        }
    }
}

/// What each measure must reach for a century to be called well spent.
pub const ENOUGH: f32 = 55.0;

/// The last page: what the two measures say together.
pub fn verdict(lived: f32, remembered: f32, ground: Ground) -> (&'static str, &'static str) {
    let stood = ground == Ground::LivedOn;
    match (lived >= ENOUGH, remembered >= ENOUGH) {
        (true, true) if stood => (
            "Remembered by the living",
            "Your people never left, and somebody can still read who they were.",
        ),
        (true, true) => (
            "The palace fell; the people did not",
            "They went on elsewhere, and the ruins still say who they were.",
        ),
        (true, false) if stood => (
            "The happy have no history",
            "They lived, and forgot, and were built over. No one will know how near it was.",
        ),
        (true, false) => (
            "Somebody's grandmother",
            "They live on in other people's towns, under other people's names.",
        ),
        (false, true) => (
            "A name in a museum",
            "The case is well lit. Few of the people it speaks of had grandchildren.",
        ),
        (false, false) => ("Dust", "A mound that a road was cut through."),
    }
}

/// What the ground did to a place.
pub fn ground(g: Ground) -> &'static str {
    match g {
        Ground::Burned => "Fire baked the archive, and the fallen roof kept it.",
        Ground::Empty => "The wind buried it slowly. Fired clay and stone came through.",
        Ground::LivedOn => {
            "People never left. Each generation dug through the one before and reused its stones."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{company, play};
    use crate::sim::Rules;

    #[test]
    fn every_event_and_find_has_words() {
        for seed in 0..6 {
            let w = play(World::new(seed, Rules::default()), &company(seed), |_| {});
            for seat in Seat::ALL {
                for (_, e) in &w.log {
                    let line = event(e, seat);
                    assert!(
                        line.ends_with('.') && !line.starts_with(char::is_lowercase),
                        "{line}"
                    );
                }
                for f in w.finds(seat) {
                    let told = telling(&w, seat, &f);
                    assert!(
                        !told.title.is_empty()
                            && !told.reading.is_empty()
                            && !told.truth.is_empty()
                    );
                }
            }
        }
    }

    #[test]
    fn every_ending_is_told_apart() {
        let mut names: Vec<&str> = Vec::new();
        for ground in [Ground::LivedOn, Ground::Burned] {
            for (l, r) in [(80.0, 80.0), (80.0, 20.0), (20.0, 80.0), (20.0, 20.0)] {
                names.push(verdict(l, r, ground).0);
            }
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 6);
    }

    #[test]
    fn people_are_counted_in_hundreds() {
        assert_eq!(people(8.0), "80,000");
        assert_eq!(people(1.25), "12,500");
        assert_eq!(people(0.05), "500");
    }
}
