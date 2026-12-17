//! The JSON reader reads what `cargo metadata` writes, whatever is in it,
//! and refuses what is not JSON without panicking.

mod dice;

use dice::Dice;
use rules::json::{Json, parse};

/// A value read whole: nothing but spaces after it.
fn whole(text: &str) -> Option<Json> {
    parse(text)
        .filter(|(_, rest)| rest.trim().is_empty())
        .map(|(v, _)| v)
}

fn text(s: &str) -> Json {
    Json::Str(s.to_string())
}

#[test]
fn reads_what_cargo_writes() {
    let metadata = r#" {
        "packages": [
            {"name": "seed", "id": "path+file:///w/engine/seed#0.1.0", "source": null,
             "manifest_path": "C:\\gameta\\engine\\seed\\Cargo.toml", "dependencies": [],
             "description": "says \"hi\"\n\ton two lines \u00e9\u0041 \/ caf\u00e9 – ok", "features": {}},
            {"name": "glam", "optional": true, "dev": false, "size": -12.5e+3, "edition": 2024}
        ],
        "version" : 1 ,
        "version": 2
    } trailing"#;
    let Some((value, rest)) = parse(metadata) else {
        panic!("not read");
    };
    assert_eq!(rest, " trailing");
    let packages = value.get("packages").map_or(&[][..], Json::list);
    let [seed, glam] = packages else {
        panic!("{packages:?}");
    };
    assert_eq!(seed.get("name").and_then(Json::str), Some("seed"));
    assert_eq!(seed.get("source"), Some(&Json::Null));
    assert_eq!(
        seed.get("manifest_path").and_then(Json::str),
        Some("C:\\gameta\\engine\\seed\\Cargo.toml")
    );
    assert_eq!(seed.get("dependencies"), Some(&Json::List(vec![])));
    assert_eq!(seed.get("features"), Some(&Json::Map(vec![])));
    assert_eq!(
        seed.get("description").and_then(Json::str),
        Some("says \"hi\"\n\ton two lines éA / café – ok")
    );
    assert_eq!(glam.get("optional"), Some(&Json::Bool(true)));
    assert_eq!(glam.get("dev"), Some(&Json::Bool(false)));
    assert_eq!(glam.get("size"), Some(&Json::Num));
    assert_eq!(glam.get("edition"), Some(&Json::Num));
    // A key given twice: the first.
    assert_eq!(value.get("version"), Some(&Json::Num));
    assert_eq!(value.get("nothing"), None);
    // Asked for what it is not, a value is nothing; no list is an empty one.
    assert_eq!(glam.get("name").and_then(|n| n.get("x")), None);
    assert_eq!(value.str(), None);
    assert_eq!(glam.get("optional").and_then(Json::str), None);
    assert_eq!(value.list(), &[]);
    assert_eq!(text("x").list(), &[]);
}

#[test]
fn every_escape_is_the_character_it_stands_for() {
    let read = whole(r#""\" \\ \/ \b \f \n \r \t \u0041 \u00e9 \u20ac \ud83d\ude00 é 😀""#);
    assert_eq!(
        read,
        Some(text("\" \\ / \u{8} \u{c} \n \r \t A é € 😀 é 😀"))
    );
    assert_eq!(whole(r#""""#), Some(text("")));
    // Escapes that stand for nothing are refused, not read past.
    for bad in [
        r#""\u12""#,
        r#""\uzzzz""#,
        r#""\ud83d""#,
        r#""\ud83d\u0041""#,
        r#""\ude00""#,
        r#""\x41""#,
        r#""\"#,
        r#""\u"#,
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
}

#[test]
fn what_is_not_json_is_refused() {
    for bad in [
        "",
        "   ",
        "[",
        "]",
        "{",
        "}",
        "[1,",
        "[1,]",
        "[,1]",
        "[1 2]",
        "{\"a\"}",
        "{\"a\":}",
        "{\"a\":1,}",
        "{a:1}",
        "{1:2}",
        "{\"a\" 1}",
        "\"abc",
        "nul",
        "tru",
        "fals",
        "none",
        "-",
        "+",
        ".",
        "e",
        "--",
        "+-",
        "'a'",
        "[\"a\", nul]",
        "{\"a\":[}",
        ",",
        ":",
        "\u{feff}1",
    ] {
        assert_eq!(parse(bad), None, "{bad:?}");
    }
    // What follows a value is handed back, not read.
    assert_eq!(parse("null,"), Some((Json::Null, ",")));
    assert_eq!(parse("truetrue"), Some((Json::Bool(true), "true")));
    assert_eq!(parse(" 12 ]"), Some((Json::Num, " ]")));
    assert_eq!(parse("\"a\"\"b\""), Some((text("a"), "\"b\"")));
    for number in ["0", "-1", "12.5", "1e9", "-0.5E-3", "6.02e+23"] {
        assert_eq!(whole(number), Some(Json::Num), "{number}");
    }
}

#[test]
fn nesting_too_deep_to_read_is_refused_not_fallen_into() {
    let deep = |depth: usize| format!("{}null{}", "[".repeat(depth), "]".repeat(depth));
    assert!(whole(&deep(40)).is_some());
    assert_eq!(parse(&deep(200_000)), None);
    assert_eq!(parse(&"[".repeat(200_000)), None);
    assert_eq!(parse(&"{\"a\":".repeat(200_000)), None);
}

/// A value of some depth, from the dice.
fn value(dice: &mut Dice, depth: usize) -> Json {
    let words = [
        "",
        "a",
        "name",
        "é–😀",
        "back\\slash",
        "\"quoted\"",
        "line\nbreak\ttab\r",
        "\u{8}\u{c}\u{1}",
        "/x//y/*z*/",
    ];
    match dice.below(if depth == 0 { 4 } else { 6 }) {
        0 => Json::Null,
        1 => Json::Bool(dice.chance(50)),
        2 => Json::Num,
        3 => text(dice.pick(&words)),
        4 => Json::List((0..dice.below(4)).map(|_| value(dice, depth - 1)).collect()),
        _ => Json::Map(
            (0..dice.below(4))
                .map(|k| (format!("{}{k}", dice.pick(&words)), value(dice, depth - 1)))
                .collect(),
        ),
    }
}

/// A value written as JSON, with spaces and escapes as the dice fall.
fn written(v: &Json, dice: &mut Dice, out: &mut String) {
    let gap = |dice: &mut Dice, out: &mut String| {
        out.push_str(dice.pick(&["", "", " ", "\n", "\t ", "\r\n"]))
    };
    let string = |s: &str, dice: &mut Dice, out: &mut String| {
        out.push('"');
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                c if c.is_control() || dice.chance(20) => {
                    let mut units = [0u16; 2];
                    for unit in c.encode_utf16(&mut units) {
                        out.push_str(&format!("\\u{unit:04x}"));
                    }
                }
                '/' if dice.chance(50) => out.push_str("\\/"),
                c => out.push(c),
            }
        }
        out.push('"');
    };
    gap(dice, out);
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num => out.push_str(dice.pick(&["0", "-7", "3.25", "1e-9", "42", "-0.0E+2"])),
        Json::Str(s) => string(s, dice, out),
        Json::List(items) => {
            out.push('[');
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                written(item, dice, out);
            }
            gap(dice, out);
            out.push(']');
        }
        Json::Map(fields) => {
            out.push('{');
            for (k, (key, item)) in fields.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                gap(dice, out);
                string(key, dice, out);
                gap(dice, out);
                out.push(':');
                written(item, dice, out);
            }
            gap(dice, out);
            out.push('}');
        }
    }
    gap(dice, out);
}

#[test]
fn any_value_written_is_read_back_the_same() {
    let mut dice = Dice::new(1);
    for round in 0..400 {
        let v = value(&mut dice, 4);
        let mut json = String::new();
        written(&v, &mut dice, &mut json);
        assert_eq!(whole(&json), Some(v.clone()), "round {round}: {json}");
        // Cut short or spoiled, it is read or refused, never fallen over;
        // what is handed back is the end of what was given.
        let chars: Vec<char> = json.chars().collect();
        for _ in 0..8 {
            let mut spoiled = chars.clone();
            match dice.below(3) {
                0 => spoiled.truncate(dice.below(chars.len() + 1)),
                1 => {
                    let at = dice.below(spoiled.len() + 1);
                    spoiled.insert(
                        at.min(spoiled.len()),
                        dice.pick(&['"', '\\', '[', '}', ',', 'u', '9', ' ', 'é']),
                    );
                }
                _ => {
                    if !spoiled.is_empty() {
                        spoiled.remove(dice.below(spoiled.len()));
                    }
                }
            }
            let spoiled: String = spoiled.into_iter().collect();
            if let Some((_, rest)) = parse(&spoiled) {
                assert!(
                    spoiled.ends_with(rest) && rest.len() < spoiled.len(),
                    "round {round}: {spoiled:?}"
                );
            }
        }
    }
}

#[test]
fn any_characters_at_all_are_read_or_refused() {
    let mut dice = Dice::new(2);
    let alphabet = [
        '{', '}', '[', ']', '"', '\\', ',', ':', ' ', '\n', 'n', 'u', 'l', 't', 'r', 'e', 'f', 'a',
        's', '0', '9', '-', '+', '.', 'E', 'd', '8', 'é', '😀', '\0',
    ];
    for _ in 0..3_000 {
        let soup: String = (0..dice.below(40)).map(|_| dice.pick(&alphabet)).collect();
        if let Some((_, rest)) = parse(&soup) {
            assert!(soup.ends_with(rest) && rest.len() < soup.len(), "{soup:?}");
        }
    }
}
