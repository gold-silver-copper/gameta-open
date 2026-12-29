use crate::glyphs::{Face, Type};
use crate::lexicon::{BITE, Ground, IRON_SWORD, PARTS, SLASH, Thing, Who, number};
use crate::look::LOOKS;
use crate::say::{Line, death, strike};
use crate::scene::Scene;
use crate::story::{LONG, Sky, Story};
use crate::world::World;

fn both(line: &Line) -> (String, String) {
    let flat = |side: &[(String, _)]| side.iter().map(|(t, _)| t.as_str()).collect();
    (flat(&line.zh), flat(&line.en))
}

#[test]
fn a_blow_reads_as_a_sentence_in_both_languages() {
    let mine = strike(Who::Me, SLASH, Who::Tiger, PARTS[1], Some(IRON_SWORD));
    let (zh, en) = both(&mine);
    assert_eq!(zh, "你用铁剑砍中了老虎的肩膀。");
    assert_eq!(en, "You slash the tiger's shoulder with your iron sword.");
    let (zh, en) = both(&strike(Who::Tiger, BITE, Who::Me, PARTS[0], None));
    assert_eq!(zh, "老虎咬伤了你的左臂。");
    assert_eq!(en, "The tiger bites your left arm.");
    assert_eq!(both(&death(Who::Tiger)).1, "The tiger dies.");
}

#[test]
fn a_meaning_has_one_colour_in_both_languages() {
    let line = strike(Who::Me, SLASH, Who::Tiger, PARTS[1], Some(IRON_SWORD));
    let tones = |side: &[(String, crate::say::Tone)]| {
        let mut t: Vec<_> = side.iter().map(|(_, t)| format!("{t:?}")).collect();
        t.sort();
        t.dedup();
        t
    };
    assert_eq!(tones(&line.zh), tones(&line.en));
}

#[test]
fn numbers_are_said_as_they_are_spoken() {
    for (n, said) in [
        (0, "零"),
        (7, "七"),
        (10, "十"),
        (12, "十二"),
        (20, "二十"),
        (35, "三十五"),
    ] {
        assert_eq!(number(n), said);
    }
}

#[test]
fn every_word_has_its_reading_and_its_english() {
    let nouns = Ground::ALL.iter().map(|g| g.noun());
    let nouns = nouns.chain(Thing::ALL.iter().map(|t| t.noun()));
    for noun in nouns.chain(Who::ALL.iter().map(|w| w.noun())).chain(PARTS) {
        assert!(!noun.zh.is_empty() && !noun.pinyin.is_empty() && !noun.en.is_empty());
        let toned = "āáǎàēéěèīíǐìōóǒòūúǔùǖǘǚǜ";
        assert!(
            noun.pinyin.chars().any(|c| toned.contains(c)),
            "{} has no tone",
            noun.pinyin
        );
    }
}

#[test]
fn every_character_on_the_map_is_in_every_look_s_face_or_a_fallback() {
    let mut glyphs = Type::default();
    let things = Thing::ALL.iter().filter_map(|t| t.noun().zh.chars().next());
    let drawn = Ground::ALL.iter().flat_map(|g| g.drawn().iter().copied());
    let own = "雨丶花烟萤鳞爪尾命".chars();
    let all: Vec<char> = drawn
        .chain(things)
        .chain(Who::ALL.map(Who::glyph))
        .chain(own)
        .collect();
    for face in Face::ALL {
        glyphs.clear();
        for c in &all {
            let g = glyphs.single(*face, *c, 36.0);
            assert!(
                g.is_some_and(|g| g.size[0] > 0),
                "{face:?} cannot draw {c} (fonts/subset.sh)"
            );
        }
    }
}

#[test]
fn the_same_seed_and_moves_make_the_same_world() {
    let play = || {
        let mut story = Story::new(3);
        story.play(LONG);
        let at: Vec<_> = story.world.actors.iter().map(|a| (a.at, a.life)).collect();
        (
            at,
            story
                .world
                .log
                .iter()
                .map(|(_, l)| both(l))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(play(), play());
}

#[test]
fn nobody_ever_stands_where_they_cannot() {
    for seed in 0..6 {
        let mut world = World::new(seed);
        for turn in 0..300i32 {
            let ways = [(1, 0), (0, 1), (1, 0), (0, -1), (-1, 0)];
            let (dx, dy) = ways[(turn as usize * 7 + seed as usize) % ways.len()];
            world.go(dx, dy, turn as f32);
            for (i, a) in world.actors.iter().enumerate().filter(|(_, a)| a.life > 0) {
                let tile = world.tile(a.at).expect("on the map");
                assert!(
                    a.who == Who::Fish || !tile.blocks(),
                    "{:?} in {tile:?}",
                    a.who
                );
                let same = world
                    .actors
                    .iter()
                    .skip(i + 1)
                    .any(|b| b.life > 0 && b.at == a.at);
                assert!(!same, "two at {:?}", a.at);
            }
        }
    }
}

/// The film shows what it is there to show, in the time it has.
#[test]
fn the_walk_fights_the_tiger_and_comes_to_the_temple() {
    let mut story = Story::new(8);
    story.play(LONG);
    let world = &story.world;
    assert_eq!(world.my_place(), (66, 21));
    let tiger = world
        .actors
        .iter()
        .find(|a| a.who == Who::Tiger)
        .expect("a tiger");
    assert!(tiger.life <= 0 && !world.pops.is_empty());
}

#[test]
fn every_look_s_shader_is_valid() {
    for look in LOOKS {
        if let Err(e) = gpu::wgsl::check(&crate::render::source(look)) {
            panic!("{}: {e}", look.key);
        }
    }
}

/// A look with ground and figures the same colour hides the game: creatures
/// must stand out from every ground they walk on, by far more than the
/// ground's own characters do.
#[test]
fn creatures_stand_out_and_the_ground_does_not() {
    let light = |hex: u32| {
        let [r, g, b] = seed::num::linear(hex);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let contrast = |a: u32, b: u32| {
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    };
    for look in LOOKS {
        for ground in [
            Ground::Grass,
            Ground::Sand,
            Ground::Road,
            Ground::Moss,
            Ground::Floor,
        ] {
            let (bg, fg) = (look.ground)(ground);
            let quiet = contrast(bg, fg);
            assert!(quiet < 2.6, "{}: {ground:?} shouts ({quiet:.2})", look.key);
            for who in [Who::Me, Who::Tiger] {
                let (color, back) = (look.who)(who);
                let loud = contrast(color, bg).max(contrast(color, back));
                assert!(
                    loud > 3.0,
                    "{}: {who:?} is lost on {ground:?} ({loud:.2})",
                    look.key
                );
            }
        }
    }
}

#[test]
fn every_moment_of_the_film_fits_the_atlas() {
    for look in LOOKS {
        let (mut story, mut glyphs, mut scene) = (Story::new(8), Type::default(), Scene::default());
        for i in 0..17 {
            let now = i as f32;
            story.play(now);
            scene.build(&story.world, Sky::filmed(now), look, &mut glyphs, now, 1.0);
        }
        let big = glyphs.single(look.map, '龙', 91.0);
        assert!(big.is_some(), "{}: the atlas is full", look.key);
    }
}
