//! The worlds of worlds-a: each a kind of song, told from the others by
//! what is played, and no worse played for it.

use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::read::{page, read};
use crate::vau::{books, play, song};
use std::rc::Rc;

const MINE: [&str; 1] = ["metal"];

/// The shelf with the world drawn already.
fn shelf_for(world: String) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| match name {
        "worlds" => Some(format!("(let dialect '{world})")),
        _ => books::shelf(name),
    }
}

/// The page breakcore song `number` is when its world is `world`.
fn written(world: &str, number: u64) -> Result<String, String> {
    let shelf = shelf_for(world.to_owned());
    let text = books::shelf("breakcore").ok_or("no breakcore")?;
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text("breakcore"), number);
    ev.number = number;
    ev.book = seed::from_text("breakcore");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let told = |f: crate::vau::read::Fault| format!("{world} {number}: {f}");
    ev.learn(crate::vau::WORDS, &here).map_err(told)?;
    ev.text("breakcore", &text, &here).map_err(told)?;
    let call = read("breakcore", "(write)").map_err(told)?;
    match ev.eval(&call[0], &here).map_err(told)? {
        Value::Code(c) => {
            let all = c.list().unwrap_or_default().iter().skip(1).cloned();
            Ok(page(&crate::vau::metre::fitted(all.collect())))
        }
        other => Err(format!("{world} {number}: wrote {}", other.kind())),
    }
}

fn played(world: &str, number: u64) -> Result<(String, play::Song), String> {
    let p = written(world, number)?;
    let s = song("page", &p, shelf_for(world.to_owned()))
        .map_err(|e| format!("{world} {number}: {e}"))?;
    play::score(&s).map_err(|e| format!("{world} {number}: {}", e.0))?;
    Ok((p, s))
}

#[test]
fn worlds_a_report() {
    let mut out = Vec::new();
    let mut faults = 0;
    for w in MINE {
        for n in 500..506 {
            match played(w, n) {
                Ok((p, _)) if n == 500 => out.push(p),
                Ok(_) => {}
                Err(e) => {
                    faults += 1;
                    out.push(e);
                }
            }
        }
    }
    panic!("{faults} faults\n{}", out.join("\n"));
}
