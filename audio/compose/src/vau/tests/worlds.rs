//! The shelf: the genres' books, and the songs they write.

use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::read::{Fault, Form, Node, page, read};
use std::rc::Rc;

use crate::vau::books::shelf;

/// A song without the players that never play in it.
fn hired(song: &Node) -> Node {
    let Some(lines) = song.list().filter(|_| song.head() == Some("song")) else {
        return song.clone();
    };
    fn says(n: &Node, who: &str) -> bool {
        n.word() == Some(who) || n.list().is_some_and(|l| l.iter().any(|x| says(x, who)))
    }
    let plays = |p: &Node| {
        let sections = lines.iter().filter(|l| l.head() == Some("section"));
        p.head()
            .is_none_or(|who| sections.clone().any(|s| says(s, who)))
    };
    let with = |n: &Node, l: Vec<Node>| Node {
        at: n.at.clone(),
        form: Form::List(l.into()),
    };
    let kept = |l: &Node| match l.list() {
        Some(all) if l.head() == Some("players") => {
            with(l, all.iter().filter(|p| plays(p)).cloned().collect())
        }
        _ => l.clone(),
    };
    with(song, lines.iter().map(kept).collect())
}

/// The page of song `number` of a genre, as its book writes it.
pub fn write(genre: &str, number: u64) -> Result<String, String> {
    let book = genre.replace(' ', "-");
    let text = r###"; Breakcore.
(use "craft")
(op a-name () here
  (title (drowned salt iron hollow black broken velvet burnt winter red glass low last)
         (signal cathedral teeth harbour mercy engine garden halo ribs letter orchard)))
(op write () here
  (let way (progress))
  (let meter (pick 1 1 1 1 1 1 7/8))
  (let way2 (progress other))
  (let snarled (kicks (pick 3 4 5) 'half))
  ; How long its sections are.
  (let size (if (= meter 1) (pick 4 4 4 8) 8))
  (let bpm (pick (between 172 186) (between 150 166) (between 190 212) (between 164 178)))
  '(page
    (phrase way ,way)
    (phrase hook ,(invent way (pick 'plain 'quick) snarled))
    (phrase other-way ,way2)
    (phrase other-hook ,(invent way2 (pick 'quick 'broad 'plain)))
    (phrase groove ,(a-groove))
    (phrase stomp ,(a-stomp))
    (phrase deep (bottom (low (low (low way)))))
    (phrase other-deep (bottom (low (low (low other-way)))))
    (phrase snarl ,snarled)
    (song ,(a-name)
      (bpm ,bpm)
      (key ,(pick 'd 'e 'f 'c 'g 'eb 'a 'f# 'bb) ,(pick 'minor 'phrygian 'dorian 'harmonic 'locrian 'hijaz 'minor))
      (swing ,(between 50 57))
      (seed ,(between 1 9999))
      (hall ,(pick 1.2 1.8 2.6 3.4) ,(pick 0.7 1 1.4))
      (press ,(pick 3 2.0 3.5) ,(pick 0.4 0.2 0.56))
      (meter ,meter)
      ,(a-world)
      (players
        ,(a-drummer break bpm 6)
        ,(a-drummer other bpm 6)
        (sub ,(pick 'long-808 'long-808 '808-bass) (level 5))
        (growl ,(hire 'reese-bass 'double-bass 'bassgtr 'deep-bass) (level 4) (cut 70) (room -20))
        (lead ,(hire 'violin 'cello 'epiano 'picked-lead 'viola 'clean 'lead-guitar) (level 3) (pan ,(pick 0 0 0.15 -0.15 0.3 -0.3)) (room ,(between -18 -4)) (echo ,(between -30 -12)))
        (upper ,(hire 'violin 'viola 'clean 'air-pads 'epiano 'cello) (level ,(between -1 3)) (pan ,(pick 0.35 -0.35 0.55 -0.2)) (room -9))
        (held ,(hire 'dark-pads 'pad 'darkpad 'air-pads 'cello 'viola 'dark-choir 'pipe-pad) (level ,(between 0 4)) (room -8))
        (keys ,(hire 'grand 'epiano 'harpsichord 'pipes 'clean-keys) (level ,(between -1 3)) (pan ,(pick -0.3 0.3 -0.55 0.15)) (room -10))
        (wind noise (level -6) (room -12)))
      ,@(unfold (pick 88 96 104) size (* 2 size)
        (bridge (way other-way) (hook other-hook) (deep other-deep))
        (0.28 break (mangle ,(pick 0.5 0.7) groove) (loop (ring ,(between 0 9) groove)) (loop (unravel ,(between 1 20) groove)) (mangle 0.6 (half-time groove)) (loop (ring ,(between 3 12) (double-time stomp))) (loop (seq (take 3 groove) (take 1 (double-time groove)))) (mangle ,(pick 0.3 0.9) (seq (take 2 groove) (take 2 stomp))) (loop (seq (take 2 groove) (take 2 (half-time stomp)))))
        (0.74 other (mangle 0.5 stomp) (loop (ring ,(between 0 13) stomp)) (loop (seq (rest 12) (mangle 1 stomp))))
        (0.46 sub (loop (pulse ,(euclid (pick 3 5) 16 0) deep)) (loop deep) (loop (pulse ,(euclid (pick 7 9) 32 0) deep)) (loop (bend ,(pick -12 -5 7) (pulse ,(pick "X--x--x-X-------" "X-----X---------" "X---------X-X---") deep))) (loop (alive ,(pick 18 90 146) ,(between 1 900) deep)))
        (0.68 growl (loop (alive ,(pick 90 30 110) ,(between 1 900) (low (low (roots way))))) (loop (phase ,(pick 5 7) 16 0 (low (low (roots way))))) (loop (pulse snarl (low (low (roots way))))))
        (0.3 lead (loop hook) (loop (seq (take 4 hook) (rest 16))) (loop (far hook)) (loop (canon ,(pick 1/2 1 3/2) ,(pick -12 12) hook)) (loop (wander ,(pick 1 2 3) hook)) (loop (pulse ,(euclid (pick 5 7 9 11) 16 0) hook)) (loop (tide hook)) (loop (par hook (after ,(pick 2 4) (far hook)))) (loop (mirror hook)) (loop (backwards hook)) (loop (half-time hook)) (loop (canon ,(pick 1 3/2 2) ,(pick -5 7) hook)) (loop (answered hook)))
        (0.8 upper (loop (high hook)) (loop (far (high hook))) (loop (canon ,(pick 1/2 1 3/2) ,(pick -12 12) (high hook))) (loop (wander ,(pick 1 2 3) (high hook))) (loop (pulse ,(euclid (pick 5 7 9 11) 16 0) (high hook))) (loop (tide (high hook))) (loop (par (high hook) (after ,(pick 2 4) (far (high hook))))) (loop (mirror (high hook))) (loop (backwards (high hook))) (loop (half-time (high hook))) (loop (canon ,(pick 1 3/2 2) ,(pick -5 7) (high hook))) (loop (answered (high hook))))
        (0.2 held (loop (low way)) (moving 0.7 (loop way)) (loop (pulse "X-----x---x-----" (low way))) (loop way) (moving ,(pick 0.3 0.5 0.9) (loop (low way))) (loop (pulse ,(euclid (pick 3 4 5 6 7 9) 16 (pick 0 0 1 2)) (low way))) (loop (pulse ,(pick "X---------------|--------X-------" "X-------X---X---" "X-----------X---") way)) (loop (phase ,(pick 3 7 9) 16 0 (low way))))
        (0.24 keys (loop (arp 1/2 way)) (loop (phase 5 16 0 way)) (loop (arp 1 way)) (loop (arp ,(pick 1/4 3/4 3/2 2) way)) (loop (phase ,(pick 7 9 11) 16 0 way)) (loop (pulse ,(euclid (pick 3 4 5 6 7 9) 16 (pick 0 0 1 2)) way)) (loop (high (arp 1/2 way))) (loop (canon ,(pick 1/2 1 3/4) 12 (arp 1 way))))
        (0.62 wind (fall ,(pick 1 2 4)) (last 4 (rise 4)) (last 2 (rise 2)))))))
"###;
    let told = |f: Fault| format!("{genre} {number}: {f}");
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text(genre), number);
    ev.number = number;
    ev.book = seed::from_text(genre);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(crate::vau::WORDS, &here).map_err(told)?;
    ev.text(&book, text, &here).map_err(told)?;
    let call: Vec<Node> = read(&book, "(write)").map_err(told)?;
    let Some(call) = call.first() else {
        return Err("no call to write".into());
    };
    match ev.eval(call, &here).map_err(told)? {
        Value::Code(c) => {
            let all: Vec<Node> = (c.list().unwrap_or_default().iter().skip(1))
                .map(hired)
                .collect();
            Ok(page(&crate::vau::metre::fitted(all)))
        }
        other => Err(format!("{genre} {number}: its book wrote {}", other.kind())),
    }
}

#[test]
fn dispatch_preserves_the_original_book() {
    let mut different = 0;
    for n in 500..700 {
        let original = write("breakcore", n).expect("original");
        let now = crate::vau::page("breakcore", n).expect("dispatch");
        let mark = "  (style original)\n";
        different += usize::from(now.matches(mark).count() != 1 || now.replace(mark, "") != original);
    }
    assert_eq!(different, 0);
}
