//! What is written, taken apart by what it looks like: parameter trees,
//! `match` and `fold`.

use super::super::books::shelf;
use super::super::music::What;
use super::super::song;

/// What a lead sings of a tune made by these operators.
fn sung(ops: &str, made: &str) -> Result<Vec<f32>, String> {
    let page = format!(
        "(use \"rewriting\") {ops}
         (song t (bpm 120) (key c major) (players (lead cello))
           (section 4 full (lead (eval {made} (here-of)))))"
    );
    let page = format!("(op here-of () here here) {page}");
    let s = song("page", &page, shelf).map_err(|e| e.to_string())?;
    let of = |e: &super::super::music::Event| match e.what {
        What::Note { pitch, .. } => Some(pitch),
        _ => None,
    };
    Ok(s.music.events.iter().filter_map(of).collect())
}

#[test]
fn an_operand_is_taken_apart_where_it_is_named() {
    // (Its numerals are numbers, and what is left is a list.)
    let up = "(op up ((d beats ...marks) by) here '(tune (,(+ d by) ,beats ,@marks)))";
    assert_eq!(sung(up, "(up '(1 2 short) 2)").unwrap(), [64.0]);
    assert_eq!(sung(up, "(up '(1 2) 2)").unwrap(), [64.0]);
    // Unplayed, and one in another; `item-by-item` hands its parts over so too.
    let pair = "(op two ('((a x) (b y)) c) here '(tune (,b ,x) (,a ,y) (,c 1)))";
    assert_eq!(
        sung(pair, "(two ((1 1) (3 1)) 5)").unwrap(),
        [64.0, 60.0, 67.0]
    );
    let each =
        "(op ups (m) here (item-by-item (vau ((d beats) k all) there '(,(+ d k) ,beats)) m))";
    assert_eq!(
        sung(each, "(ups '(tune (1 1) (1 1)))").unwrap(),
        [62.0, 64.0]
    );
    // What is not so is refused, and it is said what was asked for.
    let e = sung(up, "(up '(1) 2)").unwrap_err();
    assert!(
        e.contains("up takes (d beats ...marks), and (1) is not so"),
        "{e}"
    );
    for (bad, said) in [
        ("(op bad ((a a)) here a)", "`a` stands twice"),
        ("(op bad ((...a b)) here a)", "it stands last in a list"),
        ("(op bad (('(a) b)) here b)", "only a word is quoted"),
    ] {
        let e = sung(bad, "'(tune (1 1))").unwrap_err();
        assert!(e.contains(said), "{bad}: {e}");
    }
}

#[test]
fn a_match_goes_by_the_first_pattern_that_fits() {
    let kind = "(op kind (x) here '(tune (,(match x ('- 1) (7 2) (\"x\" 3) ((d) 4) (('low d) 5) ((d beats ...marks) (+ d 5)) (other 8)) 1)))";
    for (x, pitch) in [
        ("'-", 60.0),
        ("7", 62.0),
        ("'7", 62.0),
        ("\"x\"", 64.0),
        ("'(3)", 65.0),
        ("'(low 3)", 67.0),
        ("'(1 1 hard)", 69.0),
        ("'word", 72.0),
    ] {
        assert_eq!(sung(kind, &format!("(kind {x})")).unwrap(), [pitch], "{x}");
    }
    let none = "(op none (x) here (match x ('- 1)))";
    let e = sung(none, "(none '(1 2))").unwrap_err();
    assert!(e.contains("no pattern here is that of (1 2)"), "{e}");
    // What a way calls something is so in that way alone.
    let own = "(op own (d) here '(tune (,(+ (match '(1 1) ((d x) d)) d) 1)))";
    assert_eq!(sung(own, "(own 4)").unwrap(), [67.0]);
}

#[test]
fn a_list_is_folded_from_its_first_part_to_its_last() {
    let last = "(op ends (m) here '(tune ,@(fold (vau (so-far (d beats)) there '(l (,d ,beats) ,@so-far)) '(l) m)))";
    let got = sung(last, "(ends '(tune (1 1) (2 1) (3 1)))").unwrap();
    assert_eq!(got, [64.0, 62.0, 60.0]);
    // Which one it is; two things kept at once; and nothing in it is `from`.
    let where_ =
        "(op places (m) here '(tune (,(fold (vau (so-far x k) there (+ so-far k)) 0 m) 1)))";
    assert_eq!(sung(where_, "(places '(l a b))").unwrap(), [64.0]);
    assert!(sung(where_, "(+ 0 (places '(l a)))").is_err());
    let both = "(op both-of (m) here (match (fold (vau ((s sum many) x) there '(s ,(+ sum x) ,(+ many 1))) '(s 0 0) m) ((s sum many) '(tune (,sum 1) (,many 1)))))";
    assert_eq!(sung(both, "(both-of '(l 2 3))").unwrap(), [67.0, 62.0]);
    let e = sung("", "(fold (vau (one) here one) 0 '(l 1))").unwrap_err();
    assert!(e.contains("folded by an operator of (so-far one)"), "{e}");
}

/// A name stands once among all that an operator is given, its place too.
#[test]
fn no_name_is_given_twice() {
    for bad in [
        "(op bad ((a) a) here a)",
        "(op bad (a a) here a)",
        "(op bad ((here)) here here)",
        "(op bad (here) here here)",
        "(op bad ((a) ...a) here a)",
        "(op bad ((a ...b) (c (b))) here a)",
    ] {
        let e = sung(bad, "'(tune (1 1))").unwrap_err();
        assert!(e.contains("stands twice"), "{bad}: {e}");
    }
}

/// Remarks are for who reads, wherever they stand; and a numeral is a number
/// however the list it is in came.
#[test]
fn a_remark_changes_nothing() {
    for (ops, made) in [
        (
            "(op up ((d ; the degree\n beats) ; and how far\n by) here '(tune (,(+ d by) ,beats)))",
            "(up '(1 1) 2)",
        ),
        (
            "(op kind (x) here '(tune (,(match x ('- 1) ((; one\n d beats ; more\n) (+ d 2) ; so\n)) 1)))",
            "(kind '(1 1))",
        ),
        (
            "(op all-of (m) here '(tune (,(fold (vau (s x) there (+ s x)) 0 m) 1)))",
            "(all-of '(; first\n l 1 ; then\n 2))",
        ),
        (
            "(op rest-of ('...all) here '(tune (,(match all ((a b) (+ a b))) 1)))",
            "(rest-of 1 2)",
        ),
        (
            "(op rest-of ('...all) here '(tune (,(fold (vau (s x) there (+ s x)) 0 all) 1)))",
            "(rest-of 1 2)",
        ),
    ] {
        assert_eq!(sung(ops, made).unwrap(), [64.0], "{ops}");
    }
}

/// What grows by itself is refused before it is read, not after.
#[test]
fn what_an_operator_writes_has_an_end() {
    let of = |how: &str, times: u32| {
        let page = format!("(match (fold (vau (s x) there {how}) 'z (each k {times} k)) (0 1))");
        sung("", &page).unwrap_err()
    };
    for (how, times) in [
        ("'(pair ,s ,s)", 30),
        ("'(pair ,s)", 1000),
        ("(each k 2 s)", 40),
        ("(each k 1 s)", 1000),
        ("(handed 's s)", 1000),
    ] {
        let e = of(how, times);
        assert!(e.contains("too long or too deep"), "{how}: {e}");
    }
    // What is only long is said shortly.
    let e = of("'(l ,x ,@(match s ('z '(l)) (all all)))", 500);
    assert!(e.contains("no pattern here") && e.len() < 400, "{e}");
}
