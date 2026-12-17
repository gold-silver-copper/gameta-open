//! What `window::Launch` takes off a game's command line: `--seed N` and
//! `--script WxH[@S]`, everything else left to the game in order.
// Tests may panic: that is how they fail.
#![allow(clippy::panic, clippy::unwrap_used)]

use window::{Launch, Pixels, Seeded};

fn parse(line: &str) -> Result<Launch, String> {
    Launch::parse(line.split_whitespace().map(String::from), Seeded::Yes)
}

/// A game with no seed refuses `--seed`, wherever it stands, rather than
/// take it and ignore it; everything else is as for any game.
#[test]
fn a_game_with_no_seed_refuses_one() {
    let unseeded =
        |line: &str| Launch::parse(line.split_whitespace().map(String::from), Seeded::No);
    for line in [
        "--seed 3",
        "--lap --seed 3",
        "--script 64x48 --seed 3 --lap",
        "--seed",
    ] {
        let e = unseeded(line)
            .err()
            .unwrap_or_else(|| panic!("{line} was taken"));
        assert!(e.contains("--seed"), "{line}: {e}");
    }
    let l = unseeded("--script 64x48 --lap").unwrap();
    assert_eq!(l.script, Pixels::new([64, 48], 1.0).ok());
    assert_eq!(l.args, ["--lap"]);
    assert_eq!(l.seed::<u64>(), Ok(None));
}

/// The engine's flags come out wherever they stand; the game's arguments
/// stay, in their order.
#[test]
fn the_engines_flags_come_out_and_the_rest_stays_in_order() {
    let l = parse("--hour 9 --seed 42 --at 1,2 --script 1280x720 --lap").unwrap();
    assert_eq!(l.seed::<u64>(), Ok(Some(42)));
    assert_eq!(l.script, Pixels::new([1280, 720], 1.0).ok());
    assert_eq!(l.args, ["--hour", "9", "--at", "1,2", "--lap"]);
    let none = parse("--lap").unwrap();
    assert_eq!(none.seed::<u32>(), Ok(None));
    assert_eq!(none.script, None);
    assert_eq!(parse("").unwrap(), Launch::default());
    // The last given wins, as a game's own flags do.
    assert_eq!(
        parse("--seed 1 --seed 2").unwrap().seed::<u64>(),
        Ok(Some(2))
    );
}

/// A flag without its value, or with one that is not one, is refused,
/// naming it.
#[test]
fn a_flag_without_a_good_value_is_refused() {
    for (line, says) in [
        ("--seed", "--seed"),
        ("--seed -3", "-3"),
        ("--seed 1.5", "1.5"),
        ("--seed x", "\"x\""),
        ("--script", "--script"),
        ("--script 1280", "1280"),
        ("--script 0x720", "0x720"),
        ("--script 1280x0", "1280x0"),
        ("--script x720", "x720"),
        ("--script 1280x720x2", "1280x720x2"),
        ("--script -1x2", "-1x2"),
        ("--script 9000x720", "9000x720"),
        ("--script 1280x720@", "1280x720@"),
        ("--script 1280x720@0", "1280x720@0"),
        ("--script 1280x720@-1", "1280x720@-1"),
        ("--script 1280x720@nan", "1280x720@nan"),
        ("--script 1280x720@inf", "1280x720@inf"),
        ("--script 1280x720@1e9", "1280x720@1e9"),
        ("--script 1280x720@2@2", "1280x720@2@2"),
        ("--script 1280x720@minor", "minor"),
    ] {
        let e = parse(line)
            .err()
            .unwrap_or_else(|| panic!("{line} was taken"));
        assert!(e.contains(says), "{line}: {e}");
    }
}

/// A scripted run's display scale rides in its size (`WxH@S`, 1 when left
/// out), so it takes no flag of a game's: a game's own `--scale` stays the
/// game's, before the script's size and after it.
#[test]
fn a_scripts_scale_rides_in_its_size_and_takes_no_flag_of_the_games() {
    let hidpi = Pixels::new([3456, 2234], 2.0).unwrap();
    assert_eq!((hidpi.size(), hidpi.scale()), ([3456, 2234], 2.0));
    assert_eq!(parse("--script 3456x2234@2").unwrap().script, Some(hidpi));
    assert_eq!(
        parse("--script 1920x1200@1.5").unwrap().script,
        Pixels::new([1920, 1200], 1.5).ok()
    );
    assert_eq!(
        parse("--script 64x48").unwrap().script,
        parse("--script 64x48@1").unwrap().script
    );
    for line in [
        "--script 1280x720 --scale minor",
        "--scale minor --script 1280x720@2",
    ] {
        let l = parse(line).unwrap();
        assert_eq!(l.script.map(|p| p.size()), Some([1280, 720]), "{line}");
        assert_eq!(l.args, ["--scale", "minor"], "{line}");
    }
    assert_eq!(parse("--scale 2").unwrap().script, None);
    // The bounds hold however the pixels are made.
    let (sides, scales) = (Pixels::SIDES, Pixels::SCALES);
    assert!(Pixels::new([*sides.end(), *sides.start()], *scales.end()).is_ok());
    assert!(Pixels::new([*sides.end() + 1, 1], 1.0).is_err());
    assert!(Pixels::new([1, 0], 1.0).is_err());
    for scale in [0.0, -2.0, f64::NAN, f64::INFINITY, scales.end() * 2.0] {
        assert!(Pixels::new([64, 48], scale).is_err(), "{scale}");
    }
    assert!(Pixels::try_from([0, 48]).is_err());
    assert_eq!(Pixels::try_from([64, 48]), Pixels::new([64, 48], 1.0));
}

/// Pixels print as they are parsed: whatever is made reads back as itself,
/// and a scale of 1 is left out, as `--script WxH` leaves it out.
#[test]
fn pixels_print_as_they_are_parsed() {
    let (sides, scales) = (Pixels::SIDES, Pixels::SCALES);
    for size in [[1280, 720], [3456, 2234], [*sides.start(), *sides.end()]] {
        for scale in [1.0, 1.5, 2.0, 1.0 / 3.0, *scales.start(), *scales.end()] {
            let pixels = Pixels::new(size, scale).unwrap();
            assert_eq!(pixels.to_string().parse(), Ok(pixels), "{pixels}");
        }
    }
    assert_eq!(Pixels::new([64, 48], 1.0).unwrap().to_string(), "64x48");
    assert!(
        Pixels::new([64, 48], 2.0)
            .unwrap()
            .to_string()
            .contains('@')
    );
}

/// The seed is had in the game's own type, refused when it does not fit.
#[test]
fn the_seed_comes_in_the_games_own_type() {
    let big = parse("--seed 5000000000").unwrap();
    assert_eq!(big.seed::<u64>(), Ok(Some(5_000_000_000)));
    let e = big.seed::<u32>().unwrap_err();
    assert!(e.contains("5000000000"), "{e}");
    assert_eq!(
        parse("--seed 4294967295").unwrap().seed::<u32>(),
        Ok(Some(u32::MAX))
    );
    assert_eq!(
        parse("--seed 300").unwrap().seed::<u8>().map_err(drop),
        Err(())
    );
}
