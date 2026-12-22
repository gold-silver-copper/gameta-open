//! What holds of every sprite, whoever is drawn: laws of the rasterizer,
//! never the texels it happens to give.

use super::*;
use crate::folk::character::Body;
use crate::folk::item::{CraftedGarment, CraftedTool, GarmentKind, Item, ItemKind, Slot, ToolKind};
use crate::folk::material::MaterialId as M;
use crate::folk::palette::unpack_normal;

const POSES: [Pose; 8] = [
    Pose::Idle,
    Pose::Walk(0),
    Pose::Walk(1),
    Pose::Walk(2),
    Pose::Walk(3),
    Pose::Use(0),
    Pose::Use(1),
    Pose::Use(2),
];

fn garment(kind: GarmentKind, parts: &[M]) -> CraftedGarment {
    let parts: Vec<_> = parts.iter().copied().map(Some).collect();
    match CraftedGarment::craft(kind, &parts) {
        Ok(made) => made,
        Err(e) => panic!("{e}"),
    }
}

fn tool(kind: ToolKind) -> CraftedTool {
    match ItemKind::Tool(kind).plain() {
        Ok(Item::Tool(made)) => made,
        other => panic!("{kind:?} made {other:?}"),
    }
}

fn cloaked(body: M) -> Character {
    let mut who = Character::bare("cloaked");
    who.wardrobe.wear(garment(GarmentKind::Cloak, &[body]));
    who
}

fn preset(name: &str) -> Character {
    match Character::presets().into_iter().find(|c| c.name == name) {
        Some(who) => who,
        None => panic!("no preset called {name}"),
    }
}

/// Where something is drawn, texel by texel.
fn mask(s: &SpriteSurface) -> Vec<bool> {
    s.albedo.iter().map(|a| a[3] > 0).collect()
}

fn mirrored(s: &SpriteSurface) -> SpriteSurface {
    let mut out = s.clone();
    for row in out.albedo.chunks_mut(s.width as usize) {
        row.reverse();
    }
    for row in out.normal.chunks_mut(s.width as usize) {
        row.reverse();
        for texel in row {
            texel[0] = 255 - texel[0];
        }
    }
    out
}

fn glowing(s: &SpriteSurface) -> Vec<(u32, u32)> {
    let all = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y)));
    all.filter(|(x, y)| s.texel(*x, *y).is_some_and(|(_, n)| n[3] > 0))
        .collect()
}

#[test]
fn every_preset_from_every_side_in_every_pose_is_a_whole_figure() {
    for who in Character::presets() {
        for dir in ViewDir::ALL {
            for pose in POSES {
                let s = render_character(&who, dir, pose, 1);
                let what = format!("{} {} {pose:?}", who.name, dir.name());
                assert_eq!([s.width, s.height], SPRITE_SIZE);
                let texels = (s.width * s.height) as usize;
                assert_eq!(s.albedo.len(), texels);
                assert_eq!(s.normal.len(), texels);
                assert!(s.coverage() > 1100, "{what}: {} texels", s.coverage());
                assert!(s.coverage() < texels * 7 / 10, "{what} fills the picture");
                let Some([left, top, right, bottom]) = s.bounds() else {
                    panic!("{what} is empty");
                };
                assert!(bottom + 4 >= s.height, "{what} stands on the ground");
                assert!(
                    top < s.height / 3 && right - left >= 18,
                    "{what} is a standing figure"
                );
                assert_eq!(s, render_character(&who, dir, pose, 1), "{what} twice");
            }
        }
    }
}

#[test]
fn every_texel_drawn_can_be_lit() {
    let who = preset("Ironclad Knight");
    let mut sprites: Vec<_> = ViewDir::ALL
        .into_iter()
        .map(|dir| render_character(&who, dir, Pose::Idle, 0))
        .collect();
    sprites.push(render_first_person(&who, 0.4, true));
    for s in &sprites {
        for (albedo, normal) in s.albedo.iter().zip(&s.normal) {
            if albedo[3] == 0 {
                continue;
            }
            assert_eq!(albedo[3], 255, "a texel is there or it is not");
            assert!(albedo[0] < 8, "a ramp of the palette");
            let n = unpack_normal([normal[0], normal[1], normal[2]]);
            assert!(n[2] > -0.05, "{n:?} faces away from the eye");
        }
        let lit = s.lit(&Light::NOON);
        for (texel, albedo) in lit.iter().zip(&s.albedo) {
            assert_eq!(texel[3] > 0, albedo[3] > 0);
            let [r, g, b, a] = *texel;
            assert!(
                a == 0 || palette::holds([r, g, b]),
                "{texel:?} is off the palette"
            );
        }
        // A light from the left and one from the right show it differently.
        let from = |x: f32| Light {
            toward: [x, 0.3, 0.5],
            ..Light::NOON
        };
        assert_ne!(s.lit(&from(-1.0)), s.lit(&from(1.0)));
    }
}

#[test]
fn the_eight_sides_are_eight_pictures() {
    let who = preset("Ironclad Knight");
    let sides: Vec<_> = ViewDir::ALL
        .into_iter()
        .map(|dir| render_character(&who, dir, Pose::Idle, 0))
        .collect();
    for (a, first) in sides.iter().enumerate() {
        for (b, second) in sides.iter().enumerate().skip(a + 1) {
            assert_ne!(first, second, "sides {a} and {b} are one picture");
        }
    }
    for k in 0..16 {
        let dir = ViewDir::new(k);
        assert_eq!(dir.index(), k % 8);
        assert_eq!(
            ViewDir::from_angle(f32::from(dir.degrees()).to_radians()),
            dir
        );
    }
    assert_eq!(ViewDir::from_angle(-0.8), ViewDir::new(7));
    assert_eq!(ViewDir::from_angle(f32::NAN), ViewDir::FRONT);
}

/// No side is another turned over: the body is turned, and each side is
/// drawn of it. With empty hands a body is the same on both hands, so its
/// left sides have the outline of its right sides turned over; what a hand
/// holds stays in that hand, which the turned-over picture would not show.
#[test]
fn left_views_are_drawn_of_the_same_body_and_keep_each_hand_its_own() {
    let bare = Character::bare("bare");
    let mut armed = bare.clone();
    armed.wardrobe.hold(tool(ToolKind::Torch));
    for (right, left) in [(1, 7), (2, 6), (3, 5)] {
        let (right, left) = (ViewDir::new(right), ViewDir::new(left));
        let draw = |who: &Character, dir| render_character(who, dir, Pose::Idle, 0);
        for who in [&bare, &cloaked(M::Wool), &cloaked(M::BearFur)] {
            assert_eq!(
                mask(&draw(who, left)),
                mask(&mirrored(&draw(who, right))),
                "{}",
                left.name()
            );
        }
        assert_ne!(draw(&armed, left), mirrored(&draw(&armed, right)));
    }
    // Seen from two opposite sides a figure has one outline, turned over,
    // whatever it wears and holds: the same solids are looked at from
    // before and from behind. What differs is which of them is seen.
    for who in Character::presets() {
        for (near, far) in [(0, 4), (1, 5), (2, 6), (3, 7)] {
            let draw = |dir| render_character(&who, ViewDir::new(dir), Pose::Use(1), 0);
            let (near, far) = (draw(near), draw(far));
            assert_eq!(mask(&near), mask(&mirrored(&far)), "{}", who.name);
            assert_ne!(near, mirrored(&far), "{}", who.name);
        }
    }
    // From the front the main hand is on the picture's left; from behind,
    // on its right.
    let middle = |dir| {
        let lit = glowing(&render_character(&armed, dir, Pose::Idle, 0));
        assert!(!lit.is_empty(), "a torch burns");
        lit.iter().map(|(x, _)| *x as f32).sum::<f32>() / lit.len() as f32
    };
    let half = SPRITE_SIZE[0] as f32 / 2.0;
    assert!(middle(ViewDir::FRONT) < half - 3.0);
    assert!(middle(ViewDir::BACK) > half + 3.0);
    // And from its own side the torch is in front of the body, whole;
    // from the other side the body hides some or none of it, never more
    // than is there.
    let seen = |dir| glowing(&render_character(&armed, dir, Pose::Idle, 0)).len();
    assert!(seen(ViewDir::RIGHT) >= seen(ViewDir::LEFT));
}

#[test]
fn a_cloak_shows_what_it_is_made_of() {
    let luster = |s: &SpriteSurface| {
        let sum: u32 = s.albedo.iter().map(|a| u32::from(a[2])).sum();
        sum as f32 / s.coverage().max(1) as f32
    };
    let width = |s: &SpriteSurface| s.bounds().map_or(0, |[l, _, r, _]| r - l);
    for dir in ViewDir::ALL {
        let draw = |body| render_character(&cloaked(body), dir, Pose::Idle, 0);
        let (bear, mail, silk, hide) = (
            draw(M::BearFur),
            draw(M::IronMail),
            draw(M::Silk),
            draw(M::HorseLeather),
        );
        let bare = render_character(&Character::bare("bare"), dir, Pose::Idle, 0);
        let side = dir.name();
        assert_ne!(bear, mail, "{side}");
        assert_ne!(
            mask(&bear),
            mask(&mail),
            "{side}: a pelt's edge is not mail's"
        );
        assert_ne!(
            mask(&silk),
            mask(&hide),
            "{side}: silk hangs, leather stands off"
        );
        assert!(
            luster(&mail) > luster(&bear) + 10.0,
            "{side}: mail glints, fur does not"
        );
        for cloak in [&bear, &mail, &silk, &hide] {
            assert!(
                cloak.coverage() > bare.coverage() + 90,
                "{side}: a cloak is seen"
            );
        }
        // A thick pelt is the widest of them; stiff leather wider than silk.
        assert!(
            width(&bear) >= width(&hide) && width(&hide) >= width(&silk),
            "{side}"
        );
    }
    // The stiffer the cloak the more it spreads at the hem.
    let back = |body| {
        width(&render_character(
            &cloaked(body),
            ViewDir::BACK,
            Pose::Idle,
            0,
        ))
    };
    assert!(back(M::HorseLeather) > back(M::Silk));
    assert!(back(M::BearFur) > back(M::Linen));
}

#[test]
fn a_clasp_and_a_trim_are_seen() {
    let plain = cloaked(M::Wool);
    let with = |parts: &[M]| {
        let mut who = Character::bare("cloaked");
        who.wardrobe.wear(garment(GarmentKind::Cloak, parts));
        who
    };
    let draw = |who: &Character, dir| render_character(who, dir, Pose::Idle, 0);
    let clasped = with(&[M::Wool, M::Gold]);
    assert_ne!(draw(&plain, ViewDir::FRONT), draw(&clasped, ViewDir::FRONT));
    assert_eq!(
        draw(&plain, ViewDir::BACK),
        draw(&clasped, ViewDir::BACK),
        "a clasp is at the throat"
    );
    let mut trimmed = Character::bare("cloaked");
    let cloak = CraftedGarment::craft(GarmentKind::Cloak, &[Some(M::Wool), None, Some(M::FoxFur)]);
    match cloak {
        Ok(cloak) => trimmed.wardrobe.wear(cloak),
        Err(e) => panic!("{e}"),
    }
    for dir in ViewDir::ALL {
        assert_ne!(
            draw(&plain, dir),
            draw(&trimmed, dir),
            "{}: a trim runs round the hem",
            dir.name()
        );
    }
}

/// Everything that can be worn or held is seen: putting it on changes the
/// picture from the front, and from most sides (a small thing in the far
/// hand may be behind the body).
#[test]
fn everything_worn_or_held_shows() {
    let bare = Character::bare("bare");
    for slot in Slot::ALL {
        for kind in ItemKind::for_slot(slot) {
            let mut who = bare.clone();
            match kind.plain() {
                Ok(item) => assert!(who.wardrobe.put(slot, item)),
                Err(e) => panic!("{e}"),
            }
            let differs = |dir| {
                let draw = |who| render_character(who, dir, Pose::Idle, 0);
                draw(&who) != draw(&bare)
            };
            let seen = ViewDir::ALL.into_iter().filter(|d| differs(*d)).count();
            let what = format!("{} in {}", kind.name(), slot.name());
            assert!(differs(ViewDir::FRONT), "{what} from the front");
            assert!(seen >= 6, "{what} shows from {seen} sides");
            if slot.is_hand() {
                let outline = |who| mask(&render_character(who, ViewDir::FRONT, Pose::Idle, 0));
                assert_ne!(outline(&who), outline(&bare), "{what} is in the outline");
            }
        }
    }
}

#[test]
fn a_body_s_build_and_face_show() {
    let draw = |who: &Character| render_character(who, ViewDir::FRONT, Pose::Idle, 0);
    let base = Character::bare("base");
    let width = |who: &Character| draw(who).bounds().map_or(0, |[l, _, r, _]| r - l);
    let top = |who: &Character| draw(who).bounds().map_or(0, |[_, t, _, _]| t);
    let with = |change: &dyn Fn(&mut Character)| {
        let mut who = base.clone();
        change(&mut who);
        who
    };
    let stout = with(&|w| w.body = Body::new(0.5, 1.0, 1.0, 0.5));
    let slight = with(&|w| w.body = Body::new(0.5, 0.0, 0.0, 0.5));
    assert!(width(&stout) > width(&slight));
    let tall = with(&|w| w.body.height = 1.0);
    let short = with(&|w| w.body.height = 0.0);
    assert!(top(&tall) < top(&short), "a taller body reaches higher");
    let mut seen = vec![draw(&base)];
    for hair in HairStyle::ALL {
        for beard in BeardStyle::ALL {
            let who = with(&|w| (w.hair, w.beard) = (hair, beard));
            let sprite = draw(&who);
            if (hair, beard) != (base.hair, base.beard) {
                assert!(
                    !seen.contains(&sprite),
                    "{hair:?} {beard:?} looks like another"
                );
                seen.push(sprite);
            }
        }
    }
    for skin in SkinTone::ALL.into_iter().filter(|s| *s != base.skin) {
        assert_ne!(draw(&with(&|w| w.skin = skin)), draw(&base));
    }
    for colour in HairColor::ALL.into_iter().filter(|c| *c != base.hair_color) {
        assert_ne!(draw(&with(&|w| w.hair_color = colour)), draw(&base));
    }
}

/// A body whose measures are no numbers is drawn as the middle body, and
/// one past the ends as the end: whole, from every side, in every pose.
#[test]
fn a_body_that_is_no_number_is_drawn_whole() {
    let with = |body: Body| Character {
        body,
        ..preset("Northern Trapper")
    };
    let made = with(Body::new(
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ));
    let set = with(Body {
        height: f32::NAN,
        build: f32::INFINITY,
        shoulders: f32::NEG_INFINITY,
        hips: f32::NAN,
    });
    let middle = with(Body::default());
    let beyond = with(Body {
        height: 9.0,
        build: -9.0,
        shoulders: 9.0,
        hips: 9.0,
    });
    let end = with(Body::new(1.0, 0.0, 1.0, 1.0));
    for dir in ViewDir::ALL {
        for pose in POSES {
            let draw = |who: &Character| render_character(who, dir, pose, 0);
            let whole = draw(&middle);
            assert!(whole.coverage() > 600, "{dir:?} {pose:?}");
            assert_eq!(draw(&made), whole, "{dir:?} {pose:?}");
            assert_eq!(draw(&set), whole, "{dir:?} {pose:?}");
            assert_eq!(draw(&beyond), draw(&end), "{dir:?} {pose:?}");
        }
    }
    let hand = render_first_person(&set, f32::NAN, true);
    assert_eq!(hand, render_first_person(&set, f32::NAN, true));
    assert!(hand.coverage() > 600);
}

/// A surface whose size was set to anything reads no texel it does not
/// hold, and says so instead of failing.
#[test]
fn a_surface_of_any_size_reads_only_its_own_texels() {
    let mut s = render_character(&preset("Northern Trapper"), ViewDir::FRONT, Pose::Idle, 0);
    let drawn = s.coverage();
    let count = |s: &SpriteSurface| {
        let all = (0..s.height.min(256)).flat_map(|y| (0..s.width.min(256)).map(move |x| (x, y)));
        all.filter(|(x, y)| s.texel(*x, *y).is_some()).count()
    };
    assert_eq!(count(&s), drawn);
    (s.width, s.height) = (u32::MAX, u32::MAX);
    for (x, y) in [
        (u32::MAX, u32::MAX),
        (u32::MAX - 1, u32::MAX - 1),
        (0, u32::MAX - 1),
        (u32::MAX - 1, 1),
        (1 << 16, 1 << 16),
    ] {
        assert_eq!(s.texel(x, y), None, "{x},{y}");
    }
    // The first row is still there to read; nothing past the layers is.
    assert!(count(&s) <= drawn);
    (s.width, s.height) = (0, 0);
    assert_eq!(s.texel(0, 0), None);
    assert_eq!(s.bounds(), None);
}

#[test]
fn walking_and_using_move_the_figure() {
    let who = preset("Northern Trapper");
    for dir in ViewDir::ALL {
        let draw = |pose| render_character(&who, dir, pose, 0);
        let idle = draw(Pose::Idle);
        let side = dir.name();
        assert_ne!(
            draw(Pose::Walk(0)),
            draw(Pose::Walk(2)),
            "{side}: the legs change over"
        );
        assert_ne!(draw(Pose::Walk(1)), idle, "{side}: a step lifts the body");
        // From behind and from the far side the body and the cloak are
        // between the eye and the working arm.
        if (3..=6).contains(&dir.index()) {
            continue;
        }
        for n in 0..3 {
            assert_ne!(draw(Pose::Use(n)), idle, "{side}: use {n}");
        }
        assert_ne!(
            draw(Pose::Use(0)),
            draw(Pose::Use(1)),
            "{side}: drawn back, then the blow"
        );
    }
    // A flame moves by itself; a figure without one stands still.
    let mut lit = Character::bare("lit");
    lit.wardrobe.hold(tool(ToolKind::Torch));
    let at = |who: &Character, frame| render_character(who, ViewDir::FRONT, Pose::Idle, frame);
    assert_ne!(at(&lit, 0), at(&lit, 1));
    assert_eq!(at(&who, 0), at(&who, 1));
}

#[test]
fn the_first_person_hand_holds_every_thing() {
    let bare = Character::bare("bare");
    let empty = render_first_person(&bare, 0.0, false);
    assert_eq!([empty.width, empty.height], FIRST_PERSON_SIZE);
    assert!(empty.coverage() > 600, "an empty hand is still a hand");
    let mut seen = vec![empty.clone()];
    for kind in ToolKind::ALL {
        let mut who = bare.clone();
        who.wardrobe.hold(tool(kind));
        let idle = render_first_person(&who, 0.0, false);
        let name = kind.name();
        let texels = (idle.width * idle.height) as usize;
        assert_eq!(idle.albedo.len(), texels);
        assert!(idle.coverage() > 600, "{name}: {}", idle.coverage());
        assert!(idle.coverage() < texels * 3 / 4, "{name} fills the view");
        assert!(!seen.contains(&idle), "{name} looks like another thing");
        assert_eq!(idle, render_first_person(&who, 0.0, false), "{name} twice");
        // Using it moves it, and the move goes somewhere.
        let moving: Vec<_> = [0.2, 0.5, 0.8]
            .map(|phase| render_first_person(&who, phase, true))
            .into();
        assert!(moving.iter().all(|m| m.coverage() > 500), "{name} in use");
        assert!(moving.iter().any(|m| *m != idle), "{name} does not move");
        assert_eq!(
            !glowing(&idle).is_empty(),
            kind.emits_light().is_some(),
            "{name}"
        );
        // The off hand shows it too, on the picture's left: unless it
        // takes both hands, and then the off hand will not have it.
        let mut other = bare.clone();
        assert_eq!(other.wardrobe.hold_off(tool(kind)), !kind.two_handed());
        let off = render_first_person(&other, 0.0, false);
        if kind.two_handed() {
            assert_eq!(off, empty, "{name} is not held in the off hand");
            seen.push(idle);
            continue;
        }
        let left = |s: &SpriteSurface| {
            let rows = s.albedo.chunks(s.width as usize);
            rows.flat_map(|r| r.iter().take(s.width as usize / 2))
                .filter(|a| a[3] > 0)
                .count()
        };
        assert!(left(&off) > left(&empty) + 200, "{name} in the off hand");
        seen.push(idle);
    }
    for phase in [f32::NAN, -3.0, 7.0] {
        assert!(render_first_person(&bare, phase, true).coverage() > 600);
    }
}

#[test]
fn the_first_person_arm_wears_the_character_s_sleeve_and_glove() {
    let bare = Character::bare("bare");
    let mut sleeved = bare.clone();
    sleeved
        .wardrobe
        .wear(garment(GarmentKind::Tunic, &[M::CrimsonWool]));
    let mut gloved = sleeved.clone();
    gloved
        .wardrobe
        .wear(garment(GarmentKind::Gloves, &[M::SteelMail]));
    let ramps = |who: &Character| {
        let s = render_first_person(who, 0.0, false);
        let mut count = [0usize; 8];
        for a in s.albedo.iter().filter(|a| a[3] > 0) {
            if let Some(n) = count.get_mut(usize::from(a[0])) {
                *n += 1;
            }
        }
        count
    };
    let ruby = usize::from(Ramp::Ruby.index());
    let stone = usize::from(Ramp::Stone.index());
    assert_eq!(ramps(&bare)[ruby], 0);
    assert!(
        ramps(&sleeved)[ruby] > 100,
        "the sleeve is the tunic's wool"
    );
    assert!(
        ramps(&gloved)[stone] > ramps(&sleeved)[stone] + 40,
        "the glove is mail"
    );
    // A lock takes both hands.
    let mut picking = bare.clone();
    picking.wardrobe.hold(tool(ToolKind::Lockpick));
    let hands = render_first_person(&picking, 0.0, false);
    let rows = hands.albedo.chunks(hands.width as usize);
    let left = rows.flat_map(|r| r.iter().take(hands.width as usize * 2 / 5));
    assert!(left.filter(|a| a[3] > 0).count() > 200);
}

/// The pieces a picture is in (its drawn texels, joined to their
/// neighbours on all eight sides): how many, and how many of them do not
/// reach the bottom row.
fn pieces(s: &SpriteSurface) -> (usize, usize) {
    let (w, h) = (s.width as i32, s.height as i32);
    let mut todo = mask(s);
    let (mut count, mut floating) = (0, 0);
    for start in 0..todo.len() {
        if !todo[start] {
            continue;
        }
        count += 1;
        todo[start] = false;
        let mut stack = vec![start as i32];
        let mut lowest = 0;
        while let Some(k) = stack.pop() {
            let (x, y) = (k % w, k / w);
            lowest = lowest.max(y);
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                let (nx, ny) = (x + dx, y + dy);
                let next = (ny * w + nx) as usize;
                if nx >= 0 && ny >= 0 && nx < w && ny < h && todo[next] {
                    todo[next] = false;
                    stack.push(next as i32);
                }
            }
        }
        if lowest + 1 < h {
            floating += 1;
        }
    }
    (count, floating)
}

/// Where two pictures differ, texel by texel.
fn differing(a: &SpriteSurface, b: &SpriteSurface) -> Vec<bool> {
    let all = (0..a.height).flat_map(|y| (0..a.width).map(move |x| (x, y)));
    all.map(|(x, y)| a.texel(x, y) != b.texel(x, y)).collect()
}

/// The cloak hangs behind the back, and what is nearer the eye is what is
/// seen: from behind, the knight's cloak hides the breastplate, the sword
/// and the shield wherever it hangs between them and the eye. Over the
/// middle of the back the armed and armoured knight is, texel for texel,
/// a body in that cloak and nothing else.
///
/// Each of those is shown to be the cloak's doing by changing one thing
/// and nothing else, the armour and the pose staying as they are: with
/// the cloak off, taking a hand's thing away changes the picture from
/// behind (it was seen); with the cloak on, some of those same texels are
/// the cloak's, and do not change (it is hidden there).
#[test]
fn from_behind_a_cloak_hides_the_body_and_what_the_hands_hold() {
    let knight = preset("Ironclad Knight");
    let Some(cloak) = knight.wardrobe.cloak().copied() else {
        panic!("the knight wears a cloak");
    };
    assert!(knight.wardrobe.main_hand().is_some() && knight.wardrobe.off_hand().is_some());
    assert!(knight.wardrobe.armour().is_some());
    // The knight less what is in some slots, all else as it is.
    let without = |slots: &[Slot]| {
        let mut who = knight.clone();
        for slot in slots {
            who.wardrobe.clear(*slot);
        }
        who
    };
    let bare = Character {
        body: knight.body,
        posture: knight.posture,
        ..Character::bare("bare")
    };
    let mut only_cloak = bare.clone();
    only_cloak.wardrobe.wear(cloak);
    let no_cloak = without(&[Slot::Cloak]);
    assert!(no_cloak.wardrobe.armour().is_some() && no_cloak.wardrobe.main_hand().is_some());
    let [w, h] = SPRITE_SIZE;
    // The middle of the back, from under the collar to the hips.
    let back = |s: &SpriteSurface| -> Vec<_> {
        let columns = w / 2 - 6..w / 2 + 6;
        let all = (h * 5 / 12..h * 2 / 3).flat_map(|y| columns.clone().map(move |x| (x, y)));
        all.map(|(x, y)| s.texel(x, y)).collect()
    };
    for pose in POSES {
        for dir in [ViewDir::BACK, ViewDir::new(3), ViewDir::new(5)] {
            let what = format!("{} {pose:?}", dir.name());
            let draw = |who: &Character| render_character(who, dir, pose, 0);
            let (whole, cloth) = (draw(&knight), draw(&only_cloak));
            let (seen, hung) = (back(&whole), back(&cloth));
            assert!(
                hung.iter().all(Option::is_some),
                "{what}: the cloak is there"
            );
            assert_eq!(seen, hung, "{what}: something shows through the cloak");
            // And it is the cloak that hides the armour: the same knight
            // without it, armed and armoured as before, shows his back.
            let uncloaked = draw(&no_cloak);
            assert_ne!(back(&uncloaked), seen, "{what}");
            // The cloak's own texels: where the knight is the bare body in
            // that cloak, and the cloak is what made it so.
            let of_cloak = differing(&cloth, &draw(&bare));
            let as_cloth = differing(&whole, &cloth);
            for hand in [Slot::MainHand, Slot::OffHand] {
                let what = format!("{what}, {}", hand.name());
                // Only this hand's thing is taken away.
                let shown = differing(&uncloaked, &draw(&without(&[Slot::Cloak, hand])));
                let through = differing(&whole, &draw(&without(&[hand])));
                let count = |hidden: bool| {
                    let texels = (0..shown.len()).filter(|k| shown[*k]);
                    texels
                        .filter(|k| !hidden || (of_cloak[*k] && !as_cloth[*k] && !through[*k]))
                        .count()
                };
                let (shown, hidden) = (count(false), count(true));
                assert!(shown > 0, "{what}: seen from behind with no cloak");
                assert!(hidden > 0, "{what}: the cloak hides none of it");
                // At rest, from straight behind, the cloak hides most of it.
                if pose == Pose::Idle && dir == ViewDir::BACK {
                    assert!(hidden * 2 > shown, "{what}: {hidden} of {shown} hidden");
                }
            }
        }
        // From the front the breastplate is before the cloak.
        let front = |who: &Character| back(&render_character(who, ViewDir::FRONT, pose, 0));
        assert_ne!(front(&knight), front(&only_cloak), "{pose:?}");
    }
}

/// The texels of a sprite that `is` holds of (its ramp and its shade).
fn texels(s: &SpriteSurface, is: impl Fn(u8, u8) -> bool) -> Vec<(u32, u32)> {
    let all = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y)));
    all.filter(|(x, y)| s.texel(*x, *y).is_some_and(|(a, _)| is(a[0], a[1])))
        .collect()
}

/// A blue-eyed head: nothing else on a bare body is of the blue ramp, so
/// what is blue is an eye: darkest its pupil, the rest its iris.
fn blue_eyed(change: impl Fn(&mut Character)) -> Character {
    let mut who = Character::bare("face");
    who.face.eye_color = EyeColor::Blue;
    change(&mut who);
    who
}

/// The pupils, the irises and the whites of a blue-eyed sprite: a pupil
/// is the darkest of the iris's ramp, a white the palest of stone.
fn eyes_of(s: &SpriteSurface) -> [Vec<(u32, u32)>; 3] {
    let (blue, stone) = (Ramp::Blue.index(), Ramp::Stone.index());
    [
        texels(s, |ramp, shade| ramp == blue && shade < 64),
        texels(s, |ramp, shade| ramp == blue && shade >= 64),
        texels(s, |ramp, shade| ramp == stone && shade > 200),
    ]
}

/// Whether two texels touch, by a side or a corner.
fn touching(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

/// A face keeps its eyes whatever body it is on, and whatever skull, jaw
/// and brow it has, whatever the eyes' shape and however they are set:
/// from the front two eyes with their pupils in one row, each pupil with
/// an iris of the eyes' colour touching it and a white near, and skin
/// between the two; from a corner both still; from the side, one; from
/// behind, none. A patch covers one eye and leaves the other; a blind
/// eye has no dark pupil.
#[test]
fn every_body_s_face_has_its_eyes() {
    // How far apart the pupils are and how far under the head's top.
    let eyes = |who: &Character, what: &str| -> (u32, u32) {
        let front = render_character(who, ViewDir::FRONT, Pose::Idle, 0);
        let [pupils, irises, whites] = eyes_of(&front);
        let [(ax, ay), (bx, by)] = pupils[..] else {
            panic!("{what}: {} pupils", pupils.len());
        };
        assert_eq!(ay, by, "{what}: the eyes are level");
        assert!(ay < front.height / 2, "{what}: the eyes are in the head");
        for pupil in [(ax, ay), (bx, by)] {
            let coloured = irises.iter().filter(|i| touching(**i, pupil)).count();
            assert!(coloured >= 1, "{what}: a pupil has no iris by it");
            let near = |w: &&(u32, u32)| w.0.abs_diff(pupil.0) <= 3 && w.1.abs_diff(pupil.1) <= 2;
            assert!(
                whites.iter().any(|w| near(&w)),
                "{what}: an eye has no white"
            );
        }
        assert!(
            irises
                .iter()
                .all(|i| touching(*i, (ax, ay)) || touching(*i, (bx, by)))
        );
        // Between the eyes is the bridge of the nose: skin, and no eye.
        assert!(bx - ax >= 5, "{what}: the eyes are apart");
        let skin = |x: u32| {
            let ramp = front.texel(x, ay).map(|(a, _)| a[0]);
            ramp == Some(Ramp::Lime.index())
        };
        let bridge = (ax + 1..bx).filter(|x| skin(*x)).count();
        assert!(
            bridge >= 2,
            "{what}: {bridge} texels of skin between the eyes"
        );
        let top = front.bounds().map_or(0, |[_, t, _, _]| t);
        for corner in [1, 7] {
            let s = render_character(who, ViewDir::new(corner), Pose::Idle, 0);
            let [mut pupils, irises, whites] = eyes_of(&s);
            assert_eq!(pupils.len(), 2, "{what} from corner {corner}");
            pupils.sort_unstable_by_key(|p| p.0);
            let [(lx, ly), (rx, ry)] = [pupils[0], pupils[1]];
            for (pupil, outward) in [((lx, ly), -1i32), ((rx, ry), 1i32)] {
                assert!(
                    irises.iter().any(|i| touching(*i, pupil)),
                    "{what} from corner {corner}: pupil {pupil:?} has no iris"
                );
                let is_outer_white = |w: &(u32, u32)| {
                    let dx = w.0 as i32 - pupil.0 as i32;
                    dx * outward > 0 && dx.abs() <= 3 && w.1.abs_diff(pupil.1) <= 2
                };
                assert!(
                    whites.iter().any(is_outer_white),
                    "{what} from corner {corner}: pupil {pupil:?} has no outward white"
                );
            }
        }
        for side in [ViewDir::RIGHT, ViewDir::LEFT] {
            let s = render_character(who, side, Pose::Idle, 0);
            let [pupils, irises, whites] = eyes_of(&s);
            assert_eq!(pupils.len(), 1, "{what} in profile");
            assert!(
                irises.iter().any(|i| touching(*i, pupils[0])),
                "{what} in profile"
            );
            assert!(!whites.is_empty(), "{what} in profile");
        }
        let behind = render_character(who, ViewDir::BACK, Pose::Idle, 0);
        assert!(
            eyes_of(&behind).iter().all(Vec::is_empty),
            "{what}: no eyes behind"
        );
        (bx - ax, ay - top)
    };
    // The head is the same size on every body.
    let mut faces = Vec::new();
    for height in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for build in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let who = blue_eyed(|w| w.body = Body::new(height, build, 0.5, 0.5));
            faces.push(eyes(&who, &format!("height {height} build {build}")));
        }
    }
    assert!(faces.windows(2).all(|pair| pair[0] == pair[1]), "{faces:?}");
    // Every skull, jaw and brow, on a slight body, a middling and a stout.
    let mut seen = 0;
    for skull in Skull::ALL {
        for jaw in Jaw::ALL {
            for brow in Brow::ALL {
                for size in [0.0, 0.5, 1.0] {
                    let who = blue_eyed(|w| {
                        w.hair = HairStyle::Bald;
                        w.body = Body::new(size, size, size, size);
                        (w.face.skull, w.face.jaw, w.face.brow) = (skull, jaw, brow);
                    });
                    eyes(&who, &format!("{skull:?} {jaw:?} {brow:?} on body {size}"));
                    seen += 1;
                }
            }
        }
        // Every shape of eye, however it is set: on no skull is an eye
        // off the head, and eyes set wider are further apart.
        for shape in EyeShape::ALL {
            let apart = EyeSpacing::ALL.map(|set| {
                let who = blue_eyed(|w| {
                    w.hair = HairStyle::Bald;
                    w.face.skull = skull;
                    (w.face.eyes, w.face.eye_spacing) = (shape, set);
                });
                eyes(
                    &who,
                    &format!("{shape:?} eyes set {set:?} in a {skull:?} skull"),
                )
                .0
            });
            assert!(
                apart[0] < apart[1] && apart[1] < apart[2],
                "{skull:?}: {apart:?}"
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 5 * 5 * 5 * 3 + 5 * 6);
    // A patch is over the right eye and the left is seen: from the front
    // and both corners one pupil, from the left side one, from the right
    // none. A blind eye is as often seen, and has no dark pupil.
    let counted = |mark: Mark, dir: ViewDir| {
        let who = blue_eyed(|w| w.face.mark = mark);
        eyes_of(&render_character(&who, dir, Pose::Idle, 0)).map(|found| found.len())
    };
    for mark in [Mark::Eyepatch, Mark::BlindEye] {
        for (dir, pupils) in [(0, 1), (1, 1), (7, 1), (6, 1), (2, 0), (4, 0)] {
            let [dark, ..] = counted(mark, ViewDir::new(dir));
            assert_eq!(dark, pupils, "{mark:?} from side {dir}");
        }
    }
    assert!(
        counted(Mark::BlindEye, ViewDir::RIGHT)[2] > counted(Mark::Eyepatch, ViewDir::RIGHT)[2]
    );
    // Default adult Dark eyes still distinguish dark iris from pupil.
    let mut dark_who = Character::bare("dark");
    dark_who.hair = HairStyle::Bald;
    dark_who.skin = SkinTone::Fair;
    assert_eq!(dark_who.face.eye_color, EyeColor::Dark);
    assert_eq!(dark_who.face.age, Age::Adult);
    for dir in [ViewDir::FRONT, ViewDir::new(1), ViewDir::new(7)] {
        let s = render_character(&dark_who, dir, Pose::Idle, 0);
        let stone = Ramp::Stone.index();
        let pupils = texels(&s, |ramp, shade| ramp == stone && shade < 20);
        let irises = texels(&s, |ramp, shade| {
            ramp == stone && (40..160).contains(&shade)
        });
        let whites = texels(&s, |ramp, shade| ramp == stone && shade > 200);
        assert_eq!(pupils.len(), 2, "default Dark eyes from {}", dir.name());
        for pupil in &pupils {
            assert!(
                irises.iter().any(|i| touching(*i, *pupil)),
                "default Dark eyes from {}: pupil {pupil:?} has no distinct dark iris",
                dir.name()
            );
            let near = |w: &&(u32, u32)| w.0.abs_diff(pupil.0) <= 3 && w.1.abs_diff(pupil.1) <= 2;
            assert!(
                whites.iter().any(|w| near(&w)),
                "default Dark eyes from {}: pupil {pupil:?} has no white",
                dir.name()
            );
        }
    }
    // A great helm hides the eyes behind its slit, and the slit is seen.
    let helmed = blue_eyed(|w| {
        w.wardrobe
            .wear(garment(GarmentKind::GreatHelm, &[M::Bronze]))
    });
    let s = render_character(&helmed, ViewDir::FRONT, Pose::Idle, 0);
    assert!(eyes_of(&s).iter().all(Vec::is_empty));
    let slit = texels(&s, |ramp, shade| ramp == Ramp::Stone.index() && shade == 0);
    assert!(slit.len() >= 4, "the slit is dark and wide");
}

/// The brows are the hair's: on a bald, clean-shaven head, where nothing
/// else is hair, another colour of hair is another picture from the
/// front, from a corner and from the side, and the same picture from
/// behind; and what differs is over the eyes. Each colour is told from
/// every other, on the fairest skin and the darkest.
#[test]
fn the_brows_are_the_colour_of_the_hair() {
    for skin in [SkinTone::Pale, SkinTone::Tan, SkinTone::Dark] {
        let head = |colour: HairColor, dir: ViewDir| {
            let mut who = bare_head(Face::default());
            (who.hair_color, who.skin) = (colour, skin);
            let [_, eyes] = head_middle(&who, dir);
            (figure::head_alone(&who, dir), eyes.round() as u32)
        };
        for dir in PORTRAITS {
            let drawn = HairColor::ALL.map(|colour| (colour, head(colour, dir)));
            for (k, (a, (first, eyes))) in drawn.iter().enumerate() {
                for (b, (second, _)) in drawn.iter().skip(k + 1) {
                    let what = format!("{a:?} and {b:?} on {skin:?} from the {}", dir.name());
                    let differ = differing(first, second);
                    let rows: Vec<u32> = (0..first.height)
                        .filter(|y| {
                            (0..first.width).any(|x| differ[(y * first.width + x) as usize])
                        })
                        .collect();
                    let texels = differ.iter().filter(|d| **d).count();
                    assert!(texels >= 2, "{what}: {texels} texels of brow differ");
                    // All of it over the eyes' row, and near it.
                    assert!(
                        rows.iter().all(|y| *y < *eyes && *y + 7 > *eyes),
                        "{what}: rows {rows:?}, eyes at {eyes}"
                    );
                }
            }
        }
        let behind = HairColor::ALL.map(|colour| head(colour, ViewDir::BACK).0);
        assert!(behind.windows(2).all(|pair| pair[0] == pair[1]), "{skin:?}");
    }
    // Blond, auburn and black brows are of the hair's own ramp.
    for (colour, ramp) in [
        (HairColor::Blond, Ramp::Gold),
        (HairColor::Auburn, Ramp::Ruby),
        (HairColor::Black, Ramp::Stone),
    ] {
        let mut who = bare_head(Face::default());
        who.hair_color = colour;
        let s = figure::head_alone(&who, ViewDir::FRONT);
        let brows = texels(&s, |of, shade| of == ramp.index() && shade < 200);
        assert!(
            brows.len() >= 6,
            "{colour:?}: {} texels of brow",
            brows.len()
        );
    }
}

/// An eyepatch is leather on a strap, and the strap goes round the
/// skull: whatever the hair, from all eight sides the head with a patch
/// is another picture than the head without, and what the patch adds is
/// dark leather: over the eye from the front, and a band of it across
/// the back of the head and each side. Under a great helm none of it is
/// seen.
#[test]
fn an_eyepatch_s_strap_goes_round_the_skull() {
    let leather = |s: &SpriteSurface, bare: &SpriteSurface| {
        let all = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y)));
        let added = all.filter(|(x, y)| s.texel(*x, *y) != bare.texel(*x, *y));
        let dark = |(x, y): &(u32, u32)| {
            s.texel(*x, *y)
                .is_some_and(|(a, _)| a[0] == Ramp::Wood.index() && a[1] <= 40)
        };
        added.filter(dark).collect::<Vec<_>>()
    };
    for hair in HairStyle::ALL {
        for skull in Skull::ALL {
            let head = |mark: Mark| {
                let mut who = bare_head(Face {
                    skull,
                    mark,
                    ..Face::default()
                });
                who.hair = hair;
                // Stone-ramp hair so dark Wood-ramp leather never collides with shaded brown hair.
                who.hair_color = HairColor::White;
                who
            };
            let mut round = Vec::new();
            for dir in ViewDir::ALL {
                let what = format!("{hair:?} hair, {skull:?} skull, from the {}", dir.name());
                let patched = figure::head_alone(&head(Mark::Eyepatch), dir);
                let bare = figure::head_alone(&head(Mark::None), dir);
                let strap = leather(&patched, &bare);
                assert!(
                    strap.len() >= 4,
                    "{what}: {} texels of leather",
                    strap.len()
                );
                // A continuous band across the head, not disconnected dots.
                let columns: std::collections::BTreeSet<u32> = strap.iter().map(|t| t.0).collect();
                assert!(columns.len() >= 4, "{what}: {} columns", columns.len());
                let mut left: std::collections::BTreeSet<(u32, u32)> =
                    strap.iter().copied().collect();
                let mut parts = 0usize;
                while let Some(seed) = left.pop_first() {
                    parts += 1;
                    let mut stack = vec![seed];
                    while let Some(at) = stack.pop() {
                        let near: Vec<_> =
                            left.iter().copied().filter(|o| touching(at, *o)).collect();
                        for n in near {
                            left.remove(&n);
                            stack.push(n);
                        }
                    }
                }
                // A continuous band across the head: one piece everywhere
                // except where the right ear tucks over the temple strap on
                // front/right views (at most 2 pieces, separated only by ear).
                let max_parts = if matches!(dir.index(), 0..=3) { 2 } else { 1 };
                assert!(
                    parts <= max_parts,
                    "{what}: strap split into {parts} pieces (max {max_parts}): {strap:?}"
                );
                round.push(strap.len());
            }
            // The patch itself is before the eye: more leather from the
            // front than from behind.
            assert!(round[0] > round[4], "{hair:?} {skull:?}: {round:?}");
        }
    }
    // On a Pageboy's bare forehead the strap stays flush on the skin
    // (matching Bald across the bare forehead), and in a full-body render
    // with a cloak no torso/cloak texel ever triggers stray strap pixels.
    let forehead_patch = |hair: HairStyle| {
        let mut who = bare_head(Face {
            mark: Mark::Eyepatch,
            ..Face::default()
        });
        who.hair = hair;
        who.hair_color = HairColor::White;
        figure::head_alone(&who, ViewDir::FRONT)
    };
    let pageboy = forehead_patch(HairStyle::Pageboy);
    let bald = forehead_patch(HairStyle::Bald);
    let [hx, hy] = head_middle(&bare_head(Face::default()), ViewDir::FRONT);
    for y in (hy as u32 - 8)..=(hy as u32 + 2) {
        for x in (hx as u32 - 4)..=(hx as u32 + 4) {
            assert_eq!(
                pageboy.texel(x, y),
                bald.texel(x, y),
                "Pageboy forehead strap drifted from Bald at ({x},{y})"
            );
        }
    }
    let full_cloaked = |mark: Mark| {
        let mut who = Character::bare("cloaked");
        who.hair = HairStyle::Pageboy;
        who.hair_color = HairColor::White;
        who.face.mark = mark;
        who.wardrobe
            .wear(garment(GarmentKind::Cloak, &[M::BearFur]));
        render_character(&who, ViewDir::FRONT, Pose::Idle, 0)
    };
    let cloaked_patched = full_cloaked(Mark::Eyepatch);
    let cloaked_bare = full_cloaked(Mark::None);
    let [hl, ht, hr, hb] = head_bounds(&bare_head(Face::default()), ViewDir::FRONT).unwrap();
    for (x, y) in leather(&cloaked_patched, &cloaked_bare) {
        assert!(
            x >= hl.saturating_sub(4) && x <= hr + 4 && y >= ht.saturating_sub(4) && y <= hb + 4,
            "eyepatch leaked outside head bounds onto torso/cloak at ({x},{y})"
        );
    }
    // Under partial headgear (a fur cap) every visible cap texel including
    // its brim stays unchanged, while the strap still shows over hair below.
    let cap = garment(GarmentKind::FurCap, &[M::WolfFur]);
    for dir in [ViewDir::FRONT, ViewDir::BACK] {
        let make = |mark: Mark, wear_cap: bool| {
            let mut who = bare_head(Face {
                mark,
                ..Face::default()
            });
            who.hair = HairStyle::Short;
            who.hair_color = HairColor::Blond;
            if wear_cap {
                who.wardrobe.wear(cap);
            }
            figure::head_alone(&who, dir)
        };
        let uncapped = make(Mark::None, false);
        let bare = make(Mark::None, true);
        let patched = make(Mark::Eyepatch, true);
        // Every visible WolfFur cap texel (crown and brim alike) is identical.
        for y in 0..bare.height {
            for x in 0..bare.width {
                if bare
                    .texel(x, y)
                    .is_some_and(|(a, _)| a[0] == Ramp::Stone.index())
                    && bare.texel(x, y) != uncapped.texel(x, y)
                {
                    assert_eq!(
                        patched.texel(x, y),
                        bare.texel(x, y),
                        "eyepatch overwrote fur cap texel ({x},{y}) from {}",
                        dir.name()
                    );
                }
            }
        }
        let strap = leather(&patched, &bare);
        assert!(
            strap.len() >= 4,
            "eyepatch under fur cap from {}: only {} leather texels",
            dir.name(),
            strap.len()
        );
        // On the back, the strap replaces visible blond hair under the cap.
        if dir == ViewDir::BACK {
            let over_hair = strap
                .iter()
                .filter(|&&(x, y)| {
                    bare.texel(x, y)
                        .is_some_and(|(a, _)| a[0] == Ramp::Gold.index())
                })
                .count();
            assert!(
                over_hair >= 4,
                "eyepatch strap did not show over blond hair under fur cap ({over_hair} texels)"
            );
        }
    }
    let helm = garment(GarmentKind::GreatHelm, &[M::Steel]);
    for dir in ViewDir::ALL {
        let helmed = |mark: Mark| {
            let mut who = bare_head(Face {
                mark,
                ..Face::default()
            });
            who.wardrobe.wear(helm);
            figure::head_alone(&who, dir)
        };
        assert_eq!(helmed(Mark::Eyepatch), helmed(Mark::None), "{}", dir.name());
    }
}

/// Nothing floats: whoever it is, from whichever side, doing whatever,
/// the picture is one piece. An arm is a chain from its shoulder, so no
/// pose can take a hand, or what it holds, off the body.
#[test]
fn every_figure_is_one_piece() {
    let mut folk = Character::presets();
    for (_, body) in Body::BUILDS {
        folk.push(Character {
            body,
            ..Character::bare("bare")
        });
    }
    for kind in ToolKind::ALL {
        let mut who = Character::bare(kind.name());
        who.body = Body::new(1.0, 0.0, 0.0, 0.5);
        who.wardrobe.hold(tool(kind));
        who.wardrobe.hold_off(tool(kind));
        folk.push(who);
    }
    for who in &folk {
        for dir in ViewDir::ALL {
            for pose in POSES {
                for frame in [0, 1] {
                    let s = render_character(who, dir, pose, frame);
                    let (n, _) = pieces(&s);
                    assert_eq!(n, 1, "{} {} {pose:?}: {n} pieces", who.name, dir.name());
                }
            }
        }
    }
}

/// How many texels of a picture are the thing itself: those drawn the
/// same when the thing is drawn alone, with no hand before it.
fn of_the_thing(whole: &SpriteSurface, alone: &SpriteSurface) -> usize {
    let all = (0..alone.height).flat_map(|y| (0..alone.width).map(move |x| (x, y)));
    all.filter(|(x, y)| alone.texel(*x, *y).is_some() && alone.texel(*x, *y) == whole.texel(*x, *y))
        .count()
}

/// What is held is big in the holder's own view, held, and seen: each
/// thing by itself spans a good part of the picture; with the hands drawn
/// every piece of the picture (an arm and what it holds; two, when both
/// hands are seen) runs off its bottom edge, where the arms come from;
/// and in either hand, at rest and all through its use, a good part of
/// the thing is before the hand that holds it, so the picture is not the
/// empty hand's.
#[test]
fn the_first_person_thing_is_big_and_in_its_hand() {
    let [w, h] = FIRST_PERSON_SIZE;
    let bare = Character::bare("holder");
    for kind in ToolKind::ALL {
        let mut who = bare.clone();
        who.wardrobe.hold(tool(kind));
        let name = kind.name();
        let alone = viewmodel::things_alone(&who, 0.0, false);
        let Some([left, top, right, bottom]) = alone.bounds() else {
            panic!("{name} is not drawn");
        };
        // How much of the picture it spans, across or up, in hundredths.
        let span = ((right - left) * 100 / w).max((bottom - top) * 100 / h);
        // A lockpick is a sliver of steel and a dagger is short; a tool
        // with a head on a haft is as big as anything.
        let (least_span, least_texels) = match kind {
            ToolKind::Lockpick => (30, 60),
            // A bow is tall and thin.
            ToolKind::Shortbow => (60, 250),
            ToolKind::Dagger => (30, 250),
            ToolKind::Pickaxe | ToolKind::WoodAxe | ToolKind::Hoe | ToolKind::ArmingSword => {
                (45, 500)
            }
            _ => (35, 400),
        };
        assert!(span >= least_span, "{name} spans {span} hundredths");
        assert!(
            alone.coverage() >= least_texels,
            "{name}: {} texels",
            alone.coverage()
        );
        if kind == ToolKind::Pickaxe {
            assert!((right - left) * 100 / w >= 35, "the pick's head is wide");
        }
        // The hand closes over a part of the thing, never most of it.
        let held = |who: &Character, phase: f32, active: bool, what: &str| {
            let s = render_first_person(who, phase, active);
            let alone = viewmodel::things_alone(who, phase, active);
            let (count, floating) = pieces(&s);
            assert_eq!(floating, 0, "{what}: something floats");
            assert!((1..=2).contains(&count), "{what}: {count} pieces");
            assert!(s.coverage() > 600, "{what}: a hand holds it");
            let seen = of_the_thing(&s, &alone);
            assert!(
                seen * 3 >= alone.coverage() && seen >= 60,
                "{what}: {seen} of its {} texels are seen",
                alone.coverage()
            );
            assert_ne!(s, render_first_person(&bare, phase, active), "{what}");
        };
        for (phase, active) in [
            (0.0, false),
            (0.5, false),
            (0.2, true),
            (0.5, true),
            (0.55, true),
            (0.8, true),
        ] {
            held(
                &who,
                phase,
                active,
                &format!("{name} at {phase} ({active})"),
            );
        }
        // The off hand's thing is as well held, and as well seen.
        let mut other = bare.clone();
        if !other.wardrobe.hold_off(tool(kind)) {
            continue;
        }
        held(&other, 0.0, false, &format!("{name} in the off hand"));
        held(
            &other,
            0.55,
            true,
            &format!("{name} in the off hand, in use"),
        );
    }
    let empty = render_first_person(&bare, 0.0, false);
    assert_eq!(pieces(&empty), (1, 0));
}

/// The phases a use is looked at: forty steps from its start to its end,
/// and the moments its stages change at.
fn phases() -> impl Iterator<Item = f32> {
    let stages = [0.3, 0.45, 0.5, 0.55, 0.6, 0.62, 0.64, 0.66, 0.75, 0.86];
    (0..=40).map(|k| k as f32 / 40.0).chain(stages)
}

/// Nothing held is cut off, whatever it is and wherever in its use: the
/// picture is as high as the view it is laid over, and from the start of
/// a swing to its end (and all through the idle sway) no texel of the
/// thing is on the picture's top row, its first column or its last, where
/// more of it would be out of sight. An overhead blow has the whole
/// height of the view to be raised in. The arms hold to the same law at
/// the sides: they leave the picture by its bottom edge and no other.
///
/// The thing is measured by all it asks the canvas for, on the picture
/// or off it, so a texel the picture has no room for is counted: none is
/// lost past the top or either side. (The bottom is the view's own edge,
/// where the arms come from: a long haft's butt goes down past it as
/// they do.)
#[test]
fn nothing_held_is_cut_off_at_any_phase_of_its_use() {
    let [w, h] = FIRST_PERSON_SIZE;
    // As high as it is wide by three to four: over a view's whole height
    // it is within the view's width.
    assert!(h >= 140 && w * 3 == h * 4, "{w} x {h}");
    let mut swung = 0;
    for kind in ToolKind::ALL {
        let mut who = Character::bare("holder");
        who.wardrobe.hold(tool(kind));
        let name = kind.name();
        let active = phases().map(|phase| (phase, true));
        let idle = (0..8).map(|k| (k as f32 / 8.0, false));
        let mut tops = Vec::new();
        for (phase, active) in active.chain(idle) {
            let what = format!("{name} at {phase} ({active})");
            let Some([left, top, right, _]) = viewmodel::things_extent(&who, phase, active) else {
                panic!("{what} is not drawn");
            };
            assert!(
                left >= 1 && top >= 1 && right < w as i32,
                "{what} is cut off: columns {left}..{right} from row {top}"
            );
            // And the picture has it: what is drawn starts at the row
            // that was asked for, within the columns asked for.
            let alone = viewmodel::things_alone(&who, phase, active);
            let Some(kept) = alone.bounds().map(|b| b.map(|v| v as i32)) else {
                panic!("{what} is not in the picture");
            };
            assert!(
                kept[1] == top && kept[0] >= left && kept[2] <= right,
                "{what}: {kept:?}"
            );
            let whole = render_first_person(&who, phase, active);
            let Some([left, top, right, bottom]) = whole.bounds() else {
                panic!("{what}: no hands");
            };
            assert!(
                left >= 1 && top >= 1 && right < w,
                "{what}: an arm is cut off: columns {left}..{right} from row {top}"
            );
            assert_eq!(bottom, h, "{what}: the arms come from the bottom edge");
            if active {
                tops.push(top);
            }
        }
        // A blow goes somewhere: the thing is higher at one moment of
        // its use than at another.
        if kind.action().strikes() {
            let (high, low) = (tops.iter().min(), tops.iter().max());
            assert!(high < low, "{name} does not move: {tops:?}");
            swung += 1;
        }
    }
    assert!(swung >= 10);
    // A sword in one hand and a shield in the other: both are held, the
    // picture has two arms in it, and neither thing is cut off.
    let mut who = Character::bare("holder");
    who.wardrobe.hold(tool(ToolKind::ArmingSword));
    assert!(who.wardrobe.hold_off(tool(ToolKind::KiteShield)));
    let mut sword_only = Character::bare("holder");
    sword_only.wardrobe.hold(tool(ToolKind::ArmingSword));
    let active = phases().map(|phase| (phase, true));
    for (phase, active) in active.chain((0..8).map(|k| (k as f32 / 8.0, false))) {
        let what = format!("sword and shield at {phase} ({active})");
        let Some([left, top, right, _]) = viewmodel::things_extent(&who, phase, active) else {
            panic!("{what} are not drawn");
        };
        assert!(
            left >= 1 && top >= 1 && right < w as i32,
            "{what} are cut off: columns {left}..{right} from row {top}"
        );
        assert_eq!(viewmodel::arms_in(&who, phase, active), 2, "{what}");
        // The shield is there beside the sword: more is held than the
        // sword, and further to the left.
        let pair = viewmodel::things_alone(&who, phase, active);
        let sword = viewmodel::things_alone(&sword_only, phase, active);
        assert!(pair.coverage() > sword.coverage(), "{what}");
        let first = |s: &SpriteSurface| s.bounds().map_or(w, |[left, ..]| left);
        assert!(first(&pair) < first(&sword), "{what}");
        let whole = render_first_person(&who, phase, active);
        let Some([left, top, right, bottom]) = whole.bounds() else {
            panic!("{what}: no hands");
        };
        assert!(left >= 1 && top >= 1 && right < w && bottom == h, "{what}");
    }
    // The blow carries the longest blade's point left of where it rests,
    // and not off the picture.
    let mut who = Character::bare("holder");
    who.wardrobe.hold(tool(ToolKind::Greatsword));
    let reach = |phase: f32| {
        let blow = viewmodel::things_alone(&who, phase, true);
        blow.bounds().map_or(0, |[left, ..]| left)
    };
    assert!((2..reach(0.0)).contains(&reach(0.55)), "{}", reach(0.55));
}

/// What takes both hands is held in both, all through its use: the left
/// arm comes up from the bottom edge beside the right, and the picture
/// has more of arms and hands in it than the same holder's with a thing
/// one hand is enough for. With a one-handed thing (but a lockpick, which
/// is worked with a bar in the other hand) there is one arm.
#[test]
fn what_takes_both_hands_is_in_both_hands() {
    let holding = |kind: ToolKind| {
        let mut who = Character::bare("holder");
        who.wardrobe.hold(tool(kind));
        who
    };
    // The texels of a picture that are arm or hand, not the thing held.
    let of_arms = |who: &Character, phase: f32, active: bool| {
        let whole = render_first_person(who, phase, active);
        let alone = viewmodel::things_alone(who, phase, active);
        whole.coverage() - of_the_thing(&whole, &alone)
    };
    let one_arm = of_arms(&holding(ToolKind::Hammer), 0.0, false);
    for kind in ToolKind::ALL {
        let mut who = holding(kind);
        let both = kind.two_handed() || kind == ToolKind::Lockpick;
        for (phase, active) in [(0.0, false), (0.3, true), (0.5, true), (0.9, true)] {
            let what = format!("{} at {phase}", kind.name());
            let arms = viewmodel::arms_in(&who, phase, active);
            assert_eq!(arms, if both { 2 } else { 1 }, "{what}");
        }
        if kind.two_handed() {
            let two_arms = of_arms(&who, 0.0, false);
            assert!(
                two_arms * 4 > one_arm * 5,
                "{}: {two_arms} texels of arms, {one_arm} of one arm",
                kind.name()
            );
        }
        // And nobody holds another thing beside it.
        assert_eq!(
            who.wardrobe.hold_off(tool(ToolKind::Lantern)),
            !kind.two_handed()
        );
    }
}

/// The proportions a body can have, end to end and in the middle.
fn bodies() -> impl Iterator<Item = Body> {
    let ends = [0.0, 0.5, 1.0];
    ends.into_iter().flat_map(move |height| {
        ends.into_iter()
            .flat_map(move |build| ends.map(|shoulders| Body::new(height, build, shoulders, build)))
    })
}

/// Nothing a figure holds is cut off by its picture: whatever it is, in
/// either hand, on any body, from all eight sides, standing, walking and
/// at every moment of its use, every texel of it is on the sprite. It is
/// measured by all the thing asks the canvas for, not by what the canvas
/// kept. A spear thrust level from the side is as long as the picture is
/// wide, and is in it.
#[test]
fn nothing_a_figure_holds_is_cut_off_from_any_side_in_any_pose() {
    let (mut seen, mut flames) = (0, 0);
    for kind in ToolKind::ALL {
        let lit = kind.emits_light().is_some();
        for off_hand in [false, true] {
            for body in bodies() {
                let mut who = Character::bare("holder");
                who.body = body;
                if !off_hand {
                    who.wardrobe.hold(tool(kind));
                } else if !who.wardrobe.hold_off(tool(kind)) {
                    continue;
                }
                for dir in ViewDir::views() {
                    let [w, h] = dir.size().map(|v| v as i32);
                    for pose in POSES {
                        // A flame moves by itself: every tick of it.
                        let ticks = if lit { 0..4 } else { 1..2 };
                        for tick in ticks {
                            let what =
                                format!("{} {dir:?} {pose:?} {body:?} tick {tick}", kind.name());
                            let Some([left, top, right, bottom]) =
                                figure::things_extent(&who, dir, pose, tick)
                            else {
                                panic!("{what}: nothing is held");
                            };
                            assert!(
                                left >= 0 && top >= 0 && right <= w && bottom <= h,
                                "{what} is cut off: columns {left}..{right}, rows {top}..{bottom}"
                            );
                            flames += usize::from(lit);
                        }
                        seen += 1;
                    }
                }
            }
        }
    }
    assert!(seen >= 18 * 8 * 8 * 27);
    // A torch in either hand, at each of its flame's four ticks.
    assert!(flames >= 2 * 4 * 8 * 8 * 27, "{flames} flames");
    let torch = ToolKind::Torch.emits_light();
    assert!(torch.is_some_and(|light| light.flicker > 0.0));
    // And the sprite has it: a spear's point from the side is drawn.
    let mut who = Character::bare("holder");
    who.wardrobe.hold(tool(ToolKind::Spear));
    let (dir, pose) = (ViewDir::RIGHT, Pose::Use(1));
    let Some([left, _, right, _]) = figure::things_extent(&who, dir, pose, 1) else {
        panic!("a spear is held");
    };
    let sprite = render_character(&who, dir, pose, 1);
    let drawn = |x: i32| (0..sprite.height).any(|y| sprite.texel(x as u32, y).is_some());
    assert!(drawn(left) && drawn(right - 1), "{left}..{right}");
}

/// How far `p` is from the line from `a` to `b`.
fn off_the_line(p: [f32; 3], (a, b): ([f32; 3], [f32; 3])) -> f32 {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (way, to) = (sub(b, a), sub(p, a));
    let t = if dot(way, way) > 0.0 {
        (dot(to, way) / dot(way, way)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = sub(to, way.map(|v| v * t));
    dot(off, off).sqrt()
}

/// On the figure, the other hand is on what takes both: whatever the
/// body (the shortest, broadest and stoutest has the least arm for the
/// most chest), at every moment of the use and from every side, the
/// wrist of the hand that helps is on the haft's own length (on a bow's
/// string; having let go, where it left it), and in the sprite that hand
/// and the thing touch. No arm is left short of what it is said to hold.
#[test]
fn a_figure_s_other_hand_is_on_what_takes_both() {
    let mut seen = 0;
    for kind in ToolKind::ALL.into_iter().filter(|k| k.two_handed()) {
        for body in bodies() {
            let mut who = Character::bare("holder");
            who.body = body;
            who.wardrobe.hold(tool(kind));
            for dir in ViewDir::ALL {
                assert!(figure::support(&who, dir, Pose::Idle).is_none());
                for moment in 0..3 {
                    let what = format!("{} {} at {moment} {body:?}", kind.name(), dir.name());
                    let Some(support) = figure::support(&who, dir, Pose::Use(moment)) else {
                        panic!("{what}: one hand");
                    };
                    let off = off_the_line(support.wrist, support.on);
                    assert!(off < 0.05, "{what}: the wrist is {off} texels off it");
                    seen += 1;
                    // A bow's string, let go, has sprung away from the hand.
                    if kind == ToolKind::Shortbow && moment == 2 {
                        continue;
                    }
                    let (hand, thing) = (&support.hand, &support.thing);
                    assert!(hand.coverage() >= 12, "{what}: no hand");
                    let near = |x: u32, y: u32| {
                        let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
                        around.into_iter().any(|(dx, dy)| {
                            let at = (x.checked_add_signed(dx), y.checked_add_signed(dy));
                            matches!(at, (Some(x), Some(y)) if thing.texel(x, y).is_some())
                        })
                    };
                    let all = (0..hand.height).flat_map(|y| (0..hand.width).map(move |x| (x, y)));
                    let touching = all
                        .filter(|(x, y)| hand.texel(*x, *y).is_some() && near(*x, *y))
                        .count();
                    assert!(touching >= 3, "{what}: the hand is off the thing");
                }
            }
        }
    }
    assert_eq!(seen, 9 * 27 * 8 * 3);
}

/// A bow is drawn and let go. At rest both hands are on it, an arrow on
/// the string. At full draw the string is a V: the right hand has taken
/// its middle back and to the right, and the stave is bent deeper. Just
/// after it is let go the arrow is gone, the string is straight again,
/// and the right hand is still where it let go; and then it brings
/// another arrow. On the figure the same three moments are three
/// pictures, the bow held out in the left hand.
#[test]
fn a_bow_is_drawn_to_a_v_and_let_go() {
    let [w, h] = FIRST_PERSON_SIZE;
    let mut archer = Character::bare("archer");
    archer.wardrobe.hold(tool(ToolKind::Shortbow));
    let stone = Ramp::Stone.index();
    // The arrow's head is the only steel there: the stave is wood and
    // the string and the shaft are pale.
    let steel = |s: &SpriteSurface| {
        s.albedo
            .iter()
            .filter(|a| a[3] > 0 && a[0] == stone)
            .count()
    };
    let right_edge = |s: &SpriteSurface| s.bounds().map_or(0, |[_, _, right, _]| right);
    let at = |phase: f32, active: bool| {
        (
            render_first_person(&archer, phase, active),
            viewmodel::things_alone(&archer, phase, active),
        )
    };
    let (idle, idle_bow) = at(0.0, false);
    let (drawn, drawn_bow) = at(0.5, true);
    let (loosed, loosed_bow) = at(0.68, true);
    assert!(idle != drawn && drawn != loosed && idle != loosed);
    // Both hands, each from the bottom edge on its own side of the bow.
    for (name, whole) in [("idle", &idle), ("drawn", &drawn), ("loosed", &loosed)] {
        let drawn = |x: u32| usize::from(whole.texel(x, h - 1).is_some());
        let left: usize = (0..w / 2).map(drawn).sum();
        let right: usize = (w / 2..w).map(drawn).sum();
        assert!(left > 8 && right > 8, "{name}: {left} and {right}");
    }
    // The bow itself is in all three, tall in the picture.
    for bow in [&idle_bow, &drawn_bow, &loosed_bow] {
        let Some([_, top, _, bottom]) = bow.bounds() else {
            panic!("no bow");
        };
        assert!(bottom - top > h / 2, "the stave is {} rows", bottom - top);
    }
    // The arrow: nocked at rest and at full draw, gone when let go.
    assert!(steel(&idle_bow) >= 8 && steel(&drawn_bow) >= 8);
    assert_eq!(steel(&loosed_bow), 0, "the arrow has flown");
    // The string: back and to the right at full draw, straight after.
    assert!(
        right_edge(&drawn_bow) >= right_edge(&loosed_bow) + 12,
        "drawn to {}, let go at {}",
        right_edge(&drawn_bow),
        right_edge(&loosed_bow)
    );
    assert!(right_edge(&idle_bow) < right_edge(&drawn_bow));
    // The draw is smooth: the string's middle goes further right with
    // every step of it, and is held still at full draw.
    let reach: Vec<_> = (0..=9)
        .map(|k| right_edge(&viewmodel::things_alone(&archer, k as f32 * 0.05, true)))
        .collect();
    assert!(reach.windows(2).all(|pair| pair[0] <= pair[1]), "{reach:?}");
    assert_eq!(
        viewmodel::things_alone(&archer, 0.5, true),
        viewmodel::things_alone(&archer, 0.55, true),
        "held at full draw"
    );
    // In flight the arrow is still seen, smaller, a moment after.
    let flying = viewmodel::things_alone(&archer, 0.62, true);
    assert!(steel(&flying) > 0 && flying != drawn_bow);
    // Another arrow is brought and nocked: the use ends as it began.
    let again = viewmodel::things_alone(&archer, 0.97, true);
    assert!(steel(&again) >= 8, "a fresh arrow");
    // On the figure: nocked, drawn, let go; the bow in the left hand,
    // which from the front is on the picture's right.
    for dir in [
        ViewDir::FRONT,
        ViewDir::RIGHT,
        ViewDir::new(1),
        ViewDir::LEFT,
    ] {
        let draw = |pose| render_character(&archer, dir, pose, 0);
        let [nocked, full, gone] = [0, 1, 2].map(|n| draw(Pose::Use(n)));
        let side = dir.name();
        assert!(nocked != full && full != gone && nocked != gone, "{side}");
        assert_ne!(draw(Pose::Idle), full, "{side}");
        assert!(steel(&full) > steel(&gone), "{side}: the arrow is gone");
    }
    let bare = Character::bare("archer");
    let held = differing(
        &render_character(&archer, ViewDir::FRONT, Pose::Idle, 0),
        &render_character(&bare, ViewDir::FRONT, Pose::Idle, 0),
    );
    let columns = |half: std::ops::Range<u32>| {
        let all = (0..SPRITE_SIZE[1]).flat_map(|y| half.clone().map(move |x| (x, y)));
        all.filter(|(x, y)| held[(y * SPRITE_SIZE[0] + x) as usize])
            .count()
    };
    let half = SPRITE_SIZE[0] / 2;
    assert!(columns(half..SPRITE_SIZE[0]) > 3 * columns(0..half));
}

/// No leg shows through a robe. A robe's skirt hangs from under the belt
/// to the ankles, and at every step of the walk, from every side, it is
/// round both legs wherever the stride has put them: between its top and
/// its hem not one texel is hose or boot. (Under the hem the feet are
/// seen, as feet under a robe are.)
#[test]
fn no_leg_shows_through_a_robe_at_any_step() {
    let steps = [
        Pose::Idle,
        Pose::Walk(0),
        Pose::Walk(1),
        Pose::Walk(2),
        Pose::Walk(3),
    ];
    // A robe of blue wool over crimson hose and brown boots, on a bald
    // head: nothing but the legs is ruby, nothing but the boots wood.
    let mut robed = Character::bare("robed");
    robed.hair = HairStyle::Bald;
    for made in [
        garment(GarmentKind::Robe, &[M::CobaltWool]),
        garment(GarmentKind::Trousers, &[M::CrimsonWool]),
        garment(GarmentKind::Boots, &[M::HorseLeather]),
    ] {
        robed.wardrobe.wear(made);
    }
    let (ruby, wood) = (Ramp::Ruby.index(), Ramp::Wood.index());
    let mut folk = vec![(preset("Abbey Scribe"), vec![wood])];
    let bodies = Body::BUILDS.map(|(_, body)| body);
    for body in bodies.into_iter().chain([Body::default()]) {
        folk.push((
            Character {
                body,
                ..robed.clone()
            },
            vec![ruby, wood],
        ));
    }
    // However the body is carried, and whatever its hips.
    for posture in Posture::ALL {
        for hips in [0.0, 1.0] {
            folk.push((
                Character {
                    body: Body::new(0.5, 0.5, 0.5, hips),
                    posture,
                    ..robed.clone()
                },
                vec![ruby, wood],
            ));
        }
    }
    for (who, legs) in &folk {
        for pose in steps {
            let Some((top, hem)) = figure::skirt_rows(who, pose) else {
                panic!("{} wears no skirt", who.name);
            };
            // From the hips to the ankles: a long way, and to within a
            // few rows of the ground.
            assert!(hem > top + 32 && hem + 12 >= SPRITE_SIZE[1], "{top}..{hem}");
            for dir in ViewDir::ALL {
                let s = &render_character(who, dir, pose, 0);
                let of_leg = |y: u32| {
                    let row = (0..s.width).filter_map(|x| s.texel(x, y));
                    row.filter(|(albedo, _)| legs.contains(&albedo[0])).count()
                };
                let through: Vec<_> = (top..hem).filter(|y| of_leg(*y) > 0).collect();
                assert!(
                    through.is_empty(),
                    "{} {} {pose:?}: a leg shows through the robe on rows {through:?}",
                    who.name,
                    dir.name()
                );
                // The feet are under it all the same.
                let feet: usize = (hem..s.height).map(of_leg).sum();
                assert!(feet > 0, "{} {} {pose:?}: no feet", who.name, dir.name());
            }
        }
        // And the walk is a walk: the skirt moves with the legs in it.
        let side = |pose| render_character(who, ViewDir::RIGHT, pose, 0);
        assert_ne!(side(Pose::Walk(0)), side(Pose::Walk(2)), "{}", who.name);
        assert_ne!(mask(&side(Pose::Walk(0))), mask(&side(Pose::Idle)));
    }
}

/// A head by itself, bare, bald and clean-shaven, with `face`.
fn bare_head(face: Face) -> Character {
    let mut who = Character::bare("head");
    (who.hair, who.beard, who.face) = (HairStyle::Bald, BeardStyle::None, face);
    who
}

/// The sides a face is told apart from: the front, a corner, the side.
const PORTRAITS: [ViewDir; 3] = [ViewDir::FRONT, ViewDir::new(1), ViewDir::RIGHT];

/// Every shape of every part of a face is seen: on a bare, bald,
/// clean-shaven head, any two shapes of the skull, the jaw, the nose, the
/// brow, the cheeks, the mouth or the ears, any two shapes, colours or
/// sets of the eyes, any two ages and any two marks give pictures that
/// differ in more than a texel, from the front, from a corner and from
/// the side.
#[test]
fn every_face_trait_changes_the_portrait() {
    let mut pairs = 0;
    macro_rules! told_apart {
        ($kind:ident, $field:ident) => {
            for dir in PORTRAITS {
                let drawn: Vec<_> = $kind::ALL
                    .iter()
                    .map(|shape| {
                        let mut face = Face::default();
                        face.$field = *shape;
                        let who = bare_head(face);
                        // The head by itself, and the whole figure.
                        let whole = render_character(&who, dir, Pose::Idle, 0);
                        (*shape, figure::head_alone(&who, dir), whole)
                    })
                    .collect();
                for (k, (a, head_a, whole_a)) in drawn.iter().enumerate() {
                    for (b, head_b, whole_b) in drawn.iter().skip(k + 1) {
                        let what = format!("{a:?} and {b:?} from the {}", dir.name());
                        let count = |x: &SpriteSurface, y: &SpriteSurface| {
                            differing(x, y).into_iter().filter(|d| *d).count()
                        };
                        let (head, whole) = (count(head_a, head_b), count(whole_a, whole_b));
                        assert!(head >= 2, "{what}: {head} texels of the head differ");
                        assert!(whole >= 2, "{what}: {whole} texels of the figure differ");
                        pairs += 1;
                    }
                }
            }
        };
    }
    told_apart!(Skull, skull);
    told_apart!(Jaw, jaw);
    told_apart!(Nose, nose);
    told_apart!(Brow, brow);
    told_apart!(Cheeks, cheeks);
    told_apart!(Mouth, mouth);
    told_apart!(Ears, ears);
    // 10 pairs of five shapes, 15 of six, 6 of four; three sides each.
    assert_eq!(pairs, (10 * 4 + 15 + 6 * 2) * 3);
    pairs = 0;
    told_apart!(EyeShape, eyes);
    told_apart!(EyeColor, eye_color);
    told_apart!(EyeSpacing, eye_spacing);
    told_apart!(Age, age);
    told_apart!(Mark, mark);
    // 15 pairs of six shapes, 36 of nine colours, 3 of three sets, 6 of
    // four ages and 21 of seven marks; three sides each.
    assert_eq!(pairs, (15 + 36 + 3 + 6 + 21) * 3);
    // The same face is the same picture.
    let who = bare_head(Face::random(7));
    for dir in ViewDir::ALL {
        assert_eq!(figure::head_alone(&who, dir), figure::head_alone(&who, dir));
    }
}

/// The bone shows in the outline, not only in the shading: a broad skull
/// is wider than a narrow one and a high one taller than a round one; a
/// hooked or a long nose stands further out in profile than a button or
/// a broad one; a heavy jaw is further forward and wider under the mouth
/// than one that falls away or comes to a point; and ears that stand out
/// or are pointed make the head wider than small ones do.
#[test]
fn skull_jaw_nose_and_ears_change_the_silhouette() {
    let head = |change: &dyn Fn(&mut Face), dir: ViewDir| {
        let mut face = Face::default();
        change(&mut face);
        let who = bare_head(face);
        (figure::head_alone(&who, dir), head_middle(&who, dir))
    };
    let bounds = |s: &SpriteSurface| s.bounds().map_or([0; 4], |b| b.map(|v| v as i32));
    let wide = |change: &dyn Fn(&mut Face)| {
        let [left, _, right, _] = bounds(&head(change, ViewDir::FRONT).0);
        right - left
    };
    let high = |change: &dyn Fn(&mut Face)| {
        let [_, top, _, bottom] = bounds(&head(change, ViewDir::FRONT).0);
        bottom - top
    };
    // How far before the head's middle the face reaches, seen from the
    // character's right (they look to the picture's right) and from
    // their left: the same both ways.
    let forward = |change: &dyn Fn(&mut Face)| {
        let (right, [rx, _]) = head(change, ViewDir::RIGHT);
        let (left, [lx, _]) = head(change, ViewDir::LEFT);
        let ahead = bounds(&right)[2] as f32 - rx;
        assert_eq!(ahead, lx - bounds(&left)[0] as f32, "both profiles");
        ahead
    };
    // The lower face: the rows under the lips' row, where no nose is.
    let under = |s: &SpriteSurface, middle: [f32; 2]| {
        let from = middle[1].round() as u32 + 8;
        let rows = (from..s.height).map(|y| (0..s.width).filter(move |x| s.texel(*x, y).is_some()));
        let texels: usize = rows.clone().map(Iterator::count).sum();
        let front = rows.filter_map(Iterator::max).max().unwrap_or(0);
        (texels, front)
    };
    let jaw = |jaw: Jaw, dir: ViewDir| {
        let (s, middle) = head(&|f| f.jaw = jaw, dir);
        under(&s, middle)
    };

    let skull = |skull: Skull| move |f: &mut Face| f.skull = skull;
    assert!(wide(&skull(Skull::Broad)) > wide(&skull(Skull::Narrow)) + 2);
    assert!(wide(&skull(Skull::Broad)) > wide(&skull(Skull::Oval)));
    assert!(wide(&skull(Skull::Oval)) > wide(&skull(Skull::Narrow)));
    for tall in [Skull::Narrow, Skull::Domed] {
        assert!(high(&skull(tall)) > high(&skull(Skull::Round)), "{tall:?}");
        assert!(high(&skull(tall)) > high(&skull(Skull::Oval)), "{tall:?}");
    }

    let nose = |nose: Nose| move |f: &mut Face| f.nose = nose;
    for proud in [Nose::Aquiline, Nose::Long] {
        for low in [Nose::Button, Nose::Broad] {
            let (far, near) = (forward(&nose(proud)), forward(&nose(low)));
            assert!(far > near, "{proud:?} reaches {far}, {low:?} {near}");
        }
    }
    // Every nose stands out of the face it is on.
    let plain = forward(&|_| ());
    assert!(plain > 9.0, "a nose is before the skull: {plain}");

    for weak in [Jaw::Receding, Jaw::Pointed] {
        let (heavy, slight) = (jaw(Jaw::Heavy, ViewDir::RIGHT), jaw(weak, ViewDir::RIGHT));
        assert!(
            heavy.1 > slight.1,
            "{weak:?} in profile: {heavy:?} {slight:?}"
        );
        let (heavy, slight) = (jaw(Jaw::Heavy, ViewDir::FRONT), jaw(weak, ViewDir::FRONT));
        assert!(
            heavy.0 > slight.0,
            "{weak:?} from the front: {heavy:?} {slight:?}"
        );
    }

    let ears = |ears: Ears| move |f: &mut Face| f.ears = ears;
    for out in [Ears::Prominent, Ears::Pointed] {
        let (big, small) = (wide(&ears(out)), wide(&ears(Ears::Small)));
        assert!(
            big > small,
            "{out:?} ears are {big} wide, small ones {small}"
        );
    }
    assert!(wide(&ears(Ears::Average)) > wide(&ears(Ears::Small)));
}

/// A great helm is all there is to see of the head in it: whatever the
/// skull, the jaw, the nose, the brow and the ears, from all eight sides
/// no texel of skin is seen. A helmed head is the same picture whatever
/// the skin's colour is, and the bare head is not.
#[test]
fn a_great_helm_shows_no_skin_whatever_head_is_in_it() {
    let helm = garment(GarmentKind::GreatHelm, &[M::Steel]);
    let mut seen = 0;
    for skull in Skull::ALL {
        for jaw in Jaw::ALL {
            for nose in Nose::ALL {
                for (brow, ears, mouth) in [
                    (Brow::Heavy, Ears::Prominent, Mouth::Full),
                    (Brow::Level, Ears::Pointed, Mouth::Wide),
                ] {
                    let face = Face::new(skull, jaw, nose, brow, Cheeks::Full, mouth, ears);
                    let skins = [SkinTone::Pale, SkinTone::Dark].map(|skin| {
                        let mut who = bare_head(face);
                        who.skin = skin;
                        who
                    });
                    for dir in ViewDir::ALL {
                        let what = format!("{face:?} from the {}", dir.name());
                        let bare = skins.each_ref().map(|who| figure::head_alone(who, dir));
                        assert_ne!(bare[0], bare[1], "{what}: a bare head is skin");
                        let helmed = skins.each_ref().map(|who| {
                            let mut who = who.clone();
                            who.wardrobe.wear(helm);
                            figure::head_alone(&who, dir)
                        });
                        let shown = differing(&helmed[0], &helmed[1]);
                        let skin = shown.into_iter().filter(|d| *d).count();
                        assert_eq!(skin, 0, "{what}: {skin} texels of skin show");
                        seen += 1;
                    }
                }
            }
        }
    }
    assert_eq!(seen, 5 * 5 * 6 * 2 * 8);
}

/// A head, and all that is on it, is within [`HEAD_REACH`] of its middle
/// and has its middle in it: every preset and many who are anyone; and
/// the widest and the longest there are, on every body: a hood's cowl
/// over the broadest shoulders, a kettle helm's brim, a great helm, long
/// hair and a full or a forked beard, under an eyepatch's strap, on
/// every skull, from every side. A braid's length down the back is not
/// the head's: with it and without, the bounds are the same.
#[test]
fn a_head_is_within_reach_of_its_middle() {
    let mut seen = 0;
    let mut within = |who: &Character| {
        for model in [Model::Classic, Model::Anime] {
            let [across, down] = model.head_reach().map(|v| v as f32);
            for dir in ViewDir::ALL {
                let what = format!("{who:?} from the {}", dir.name());
                let bounds = model.head_bounds(who, dir).map(|b| b.map(|v| v as f32));
                let Some([left, top, right, bottom]) = bounds else {
                    panic!("{what}: no head");
                };
                let [x, y] = model.head_middle(who, dir).map(f32::round);
                assert!(left < x && x < right && top < y && y < bottom, "{what}");
                assert!(x - left <= across && right - x <= across, "{what}");
                assert!(y - top <= down && bottom - y <= down, "{what}");
                seen += 1;
            }
        }
    };
    let anyone = (0..200).map(Character::random);
    Character::presets()
        .iter()
        .chain(&anyone.collect::<Vec<_>>())
        .for_each(&mut within);
    let worn = [
        (GarmentKind::Hood, M::Wool),
        (GarmentKind::KettleHelm, M::Steel),
        (GarmentKind::GreatHelm, M::Steel),
    ];
    for body in bodies() {
        for skull in Skull::ALL {
            for (kind, of) in worn {
                for (hair, beard) in [
                    (HairStyle::Long, BeardStyle::Full),
                    (HairStyle::Braided, BeardStyle::Forked),
                ] {
                    let mut who = bare_head(Face {
                        skull,
                        jaw: Jaw::Heavy,
                        nose: Nose::Long,
                        brow: Brow::Heavy,
                        cheeks: Cheeks::Full,
                        ears: Ears::Prominent,
                        mark: Mark::Eyepatch,
                        ..Face::default()
                    });
                    (who.hair, who.beard, who.body) = (hair, beard, body);
                    who.wardrobe.wear(garment(kind, &[of]));
                    within(&who);
                    let unbraided = Character {
                        hair: HairStyle::Short,
                        ..who.clone()
                    };
                    if hair == HairStyle::Braided && kind == GarmentKind::GreatHelm {
                        for dir in ViewDir::ALL {
                            assert_eq!(
                                head_bounds(&who, dir),
                                head_bounds(&unbraided, dir),
                                "{who:?}: a braid is not the head's"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(seen > 8 * 200);
}

/// A crown sits on the hair, not in it: on every skull, under every way
/// of wearing hair, from all eight sides, the rows of its band (the lower
/// half of it, under its points) are the crown's metal from one side of
/// the head to the other. No texel of them is hair (they are the same
/// picture whatever the hair's colour is, which the rest of the head is
/// not), and none is left as the uncrowned head had it.
#[test]
fn a_crown_s_band_is_over_the_hair_from_every_side() {
    let crown = garment(GarmentKind::Crown, &[M::Gold]);
    let mut seen = 0;
    for skull in Skull::ALL {
        for hair in HairStyle::ALL {
            let head = |colour: HairColor, crowned: bool| {
                let mut who = bare_head(Face {
                    skull,
                    ..Face::default()
                });
                (who.hair, who.hair_color) = (hair, colour);
                if crowned {
                    who.wardrobe.wear(crown);
                }
                who
            };
            for dir in ViewDir::ALL {
                let what = format!("{skull:?} skull, {hair:?} hair, from the {}", dir.name());
                let draw = |colour, crowned| figure::head_alone(&head(colour, crowned), dir);
                let (dark, fair) = (draw(HairColor::Black, true), draw(HairColor::White, true));
                let bare = draw(HairColor::Black, false);
                let row = |y: u32| (0..bare.width).map(move |x| (x, y));
                // The crown's rows: where it makes the head another picture.
                let rows: Vec<u32> = (0..bare.height)
                    .filter(|y| row(*y).any(|(x, y)| dark.texel(x, y) != bare.texel(x, y)))
                    .collect();
                let band = rows.get(rows.len() / 2..).unwrap_or_default();
                assert!(band.len() >= 2, "{what}: a band of {} rows", band.len());
                for &y in band {
                    let hair = row(y)
                        .filter(|(x, y)| dark.texel(*x, *y) != fair.texel(*x, *y))
                        .count();
                    assert_eq!(hair, 0, "{what}: {hair} texels of hair in row {y}");
                    let kept = row(y)
                        .filter(|(x, y)| bare.texel(*x, *y).is_some())
                        .filter(|(x, y)| dark.texel(*x, *y) == bare.texel(*x, *y))
                        .count();
                    assert_eq!(kept, 0, "{what}: {kept} texels in row {y} are uncrowned");
                    let drawn = row(y).filter(|(x, y)| dark.texel(*x, *y).is_some());
                    let (first, last) = (drawn.clone().min(), drawn.clone().max());
                    let wide = last.zip(first).map_or(0, |(l, f)| l.0 - f.0 + 1) as usize;
                    assert_eq!(drawn.count(), wide, "{what}: row {y} is one run of metal");
                }
                // Where there is hair, it is seen elsewhere on the head; a
                // bald head has its brows, and from behind nothing.
                let shown = differing(&dark, &fair).into_iter().filter(|d| *d).count();
                let browed = (hair, dir.index()) == (HairStyle::Bald, 0);
                assert!(shown > 0 || !(browed || hair != HairStyle::Bald), "{what}");
                let behind = (3..=5).contains(&dir.index());
                assert!(
                    shown == 0 || !(behind && hair == HairStyle::Bald),
                    "{what}: {shown}"
                );
                seen += 1;
            }
        }
    }
    assert_eq!(seen, Skull::ALL.len() * HairStyle::ALL.len() * 8);
}

use crate::folk::character::{
    Age, BeardStyle, Brow, Cheeks, Ears, EyeColor, EyeShape, EyeSpacing, Eyewear, Face, HairColor,
    HairStyle, Jaw, Mark, Mouth, Nose, Posture, SkinTone, Skull,
};
use crate::folk::palette::Ramp;

/// How many texels of two pictures differ.
fn apart(a: &SpriteSurface, b: &SpriteSurface) -> usize {
    differing(a, b).into_iter().filter(|d| *d).count()
}

/// Every way of wearing hair is told from every other from the front, a
/// corner, the side and behind; every beard from the front, a corner and
/// the side; every colour of hair on the hair itself; every posture from
/// all four, and a hunched head is further forward than a proud one.
#[test]
fn hair_beards_colours_and_postures_are_told_apart() {
    let sides = [
        ViewDir::FRONT,
        ViewDir::new(1),
        ViewDir::RIGHT,
        ViewDir::BACK,
    ];
    let told = |drawn: &[(String, SpriteSurface)], dir: ViewDir| {
        for (k, (a, first)) in drawn.iter().enumerate() {
            for (b, second) in drawn.iter().skip(k + 1) {
                let texels = apart(first, second);
                assert!(texels >= 3, "{a} and {b} from the {}: {texels}", dir.name());
            }
        }
    };
    let with = |change: &dyn Fn(&mut Character), dir: ViewDir| {
        let mut who = Character::bare("told");
        change(&mut who);
        render_character(&who, dir, Pose::Idle, 0)
    };
    for dir in sides {
        let hair = HairStyle::ALL.map(|h| (format!("{h:?}"), with(&|w| w.hair = h, dir)));
        told(&hair, dir);
        let colours = HairColor::ALL.map(|c| {
            let long = |w: &mut Character| (w.hair, w.hair_color) = (HairStyle::Long, c);
            (format!("{c:?}"), with(&long, dir))
        });
        told(&colours, dir);
        let postures = Posture::ALL.map(|p| (format!("{p:?}"), with(&|w| w.posture = p, dir)));
        told(&postures, dir);
        if dir != ViewDir::BACK {
            let beards = BeardStyle::ALL.map(|b| (format!("{b:?}"), with(&|w| w.beard = b, dir)));
            told(&beards, dir);
        }
    }
    let forward = |posture: Posture| {
        let mut who = Character::bare("carried");
        who.posture = posture;
        head_middle(&who, ViewDir::RIGHT)[0]
    };
    assert!(forward(Posture::Hunched) >= forward(Posture::Proud) + 6.0);
    assert!(forward(Posture::Slouched) > forward(Posture::Upright));
}

/// What is worn before the eyes is seen and leaves the eyes as they
/// were; a great helm hides it, and all of the hair and the beard.
#[test]
fn eyewear_is_seen_and_a_great_helm_hides_it_and_the_hair() {
    // Check across every eye shape (not only Almond) that eyewear never
    // overwrites pupils, irises, whites, lids or lashes.
    let head = |shape: EyeShape, eyewear: Eyewear, dir: ViewDir| {
        let who = blue_eyed(|w| {
            w.hair = HairStyle::Bald;
            w.face.eyes = shape;
            w.face.eyewear = eyewear;
        });
        render_character(&who, dir, Pose::Idle, 0)
    };
    for shape in EyeShape::ALL {
        for dir in [
            ViewDir::FRONT,
            ViewDir::new(1),
            ViewDir::new(7),
            ViewDir::LEFT,
        ] {
            let drawn = Eyewear::ALL.map(|e| head(shape, e, dir));
            for (k, first) in drawn.iter().enumerate() {
                for second in drawn.iter().skip(k + 1) {
                    assert!(apart(first, second) >= 4, "{shape:?} {}", dir.name());
                }
                assert_eq!(
                    eyes_of(first),
                    eyes_of(&drawn[0]),
                    "{shape:?} {}",
                    dir.name()
                );
                // Every dark lid/lash texel (skin ramp darkened >= 3.5 shades,
                // i.e. shade < 140) near the pupils is preserved untouched.
                let [pupils, ..] = eyes_of(&drawn[0]);
                for (px, py) in pupils {
                    for dy in -2i32..=1 {
                        for dx in -3i32..=3 {
                            let (x, y) =
                                (px.saturating_add_signed(dx), py.saturating_add_signed(dy));
                            if let Some((a, _)) = drawn[0].texel(x, y)
                                && a[0] == Ramp::Lime.index()
                                && a[1] < 140
                            {
                                assert_eq!(
                                    first.texel(x, y),
                                    drawn[0].texel(x, y),
                                    "{shape:?} {k} overwrote lid/lash at ({x},{y}) from {}",
                                    dir.name()
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        apart(
            &head(EyeShape::Almond, Eyewear::Spectacles, ViewDir::RIGHT),
            &head(EyeShape::Almond, Eyewear::None, ViewDir::RIGHT)
        ) >= 4
    );
    let helm = garment(GarmentKind::GreatHelm, &[M::Steel]);
    for dir in ViewDir::ALL {
        let helmed = |change: &dyn Fn(&mut Character)| {
            let mut who = bare_head(Face::default());
            who.wardrobe.wear(helm);
            change(&mut who);
            figure::head_alone(&who, dir)
        };
        let plain = helmed(&|_| ());
        for eyewear in Eyewear::ALL {
            assert_eq!(helmed(&|w| w.face.eyewear = eyewear), plain, "{eyewear:?}");
        }
        for hair in HairStyle::ALL {
            for beard in BeardStyle::ALL {
                let grown = helmed(&|w| (w.hair, w.beard) = (hair, beard));
                assert_eq!(grown, plain, "{hair:?} {beard:?} from the {}", dir.name());
            }
        }
    }
}

/// Full hips are wider than narrow ones and wider than the waist over
/// them; a hood pushed back leaves the face as it was and lies on the
/// shoulders and behind the neck; and a bow's quiver is on the back,
/// seen from every side and all of it in the picture.
#[test]
fn hips_a_hood_pushed_back_and_a_quiver_are_seen() {
    let wide = |hips: f32, row: fn((u32, u32)) -> u32| {
        let mut who = Character::bare("hips");
        who.body = Body::new(0.5, 0.5, 0.5, hips);
        let s = figure::body_alone(&who, ViewDir::FRONT);
        let y = row(figure::waist_and_hips(&who));
        (0..s.width).filter(|x| s.texel(*x, y).is_some()).count()
    };
    let (narrow, full) = (wide(0.0, |r| r.1), wide(1.0, |r| r.1));
    assert!(full >= narrow + 6, "hips {narrow} and {full} texels wide");
    assert!(
        wide(1.0, |r| r.1) >= wide(1.0, |r| r.0) + 4,
        "full hips under a waist"
    );
    assert!(
        wide(0.0, |r| r.1) <= wide(0.0, |r| r.0),
        "narrow hips are straight"
    );

    let hooded = |down: Option<bool>, dir: ViewDir| {
        let mut who = blue_eyed(|_| ());
        if let Some(down) = down {
            who.wardrobe
                .wear(garment(GarmentKind::Hood, &[M::ForestWool]));
            who.wardrobe.set_hood_down(down);
        }
        (
            render_character(&who, dir, Pose::Idle, 0),
            head_middle(&who, dir),
        )
    };
    let green = |s: &SpriteSurface| texels(s, |ramp, _| ramp == Ramp::Green.index());
    for dir in ViewDir::ALL {
        let ((down, [_, middle]), (bare, _)) = (hooded(Some(true), dir), hooded(None, dir));
        let cloth = green(&down);
        assert!(
            cloth.len() >= 40,
            "{}: {} texels of hood",
            dir.name(),
            cloth.len()
        );
        // None of it over the eyes' row: the face and the hair are bare.
        assert!(
            cloth.iter().all(|(_, y)| *y as f32 > middle + 1.0),
            "{}",
            dir.name()
        );
        assert_eq!(eyes_of(&down), eyes_of(&bare), "{}", dir.name());
        assert_ne!(down, hooded(Some(false), dir).0, "{}", dir.name());
    }

    let mut archer = Character::bare("archer");
    assert!(figure::quiver_alone(&archer, ViewDir::BACK, Pose::Idle).is_none());
    archer.wardrobe.hold(tool(ToolKind::Shortbow));
    let [w, h] = SPRITE_SIZE.map(|v| v as i32);
    for body in bodies() {
        for posture in Posture::ALL {
            for cloaked in [false, true] {
                let mut who = Character {
                    body,
                    posture,
                    ..archer.clone()
                };
                if cloaked {
                    who.wardrobe
                        .wear(garment(GarmentKind::Cloak, &[M::BearFur]));
                }
                for dir in ViewDir::ALL {
                    for pose in [Pose::Idle, Pose::Walk(0), Pose::Use(1)] {
                        let what = format!(
                            "{body:?} {posture:?} cloak={cloaked} {} {pose:?}",
                            dir.name()
                        );
                        let Some((alone, [l, t, r, b])) = figure::quiver_alone(&who, dir, pose)
                        else {
                            panic!("{what}: no quiver");
                        };
                        assert!(l >= 0 && t >= 0 && r <= w && b <= h, "{what}: cut off");
                        // The quiver tube and its wrapped strap form one
                        // connected 3D object from every view angle.
                        let mut q_texels: std::collections::BTreeSet<(u32, u32)> = (0..alone
                            .height)
                            .flat_map(|y| (0..alone.width).map(move |x| (x, y)))
                            .filter(|&(x, y)| alone.texel(x, y).is_some())
                            .collect();
                        let mut q_parts = 0usize;
                        while let Some(seed) = q_texels.pop_first() {
                            q_parts += 1;
                            let mut stack = vec![seed];
                            while let Some(at) = stack.pop() {
                                let near: Vec<_> = q_texels
                                    .iter()
                                    .copied()
                                    .filter(|o| touching(at, *o))
                                    .collect();
                                for n in near {
                                    q_texels.remove(&n);
                                    stack.push(n);
                                }
                            }
                        }
                        assert_eq!(
                            q_parts, 1,
                            "{what}: quiver + strap split into {q_parts} pieces"
                        );
                        let full = render_character(&who, dir, pose, 0);
                        let seen = of_the_thing(&full, &alone);
                        assert!(seen >= 6, "{what}: {seen} texels of quiver seen");
                        // Quiver tube + arrows themselves (without chest strap)
                        // must be visibly seen from behind and the sides.
                        if matches!(dir.index(), 2..=6) {
                            let tube = figure::quiver_tube_alone(&who, dir, pose).unwrap();
                            let tube_seen = of_the_thing(&full, &tube);
                            assert!(tube_seen >= 6, "{what}: only {tube_seen} tube texels seen");
                        }
                        // On the left side (idle), the strap's flank wrap
                        // stays visible outside a BearFur cloak (not buried).
                        if cloaked && dir == ViewDir::LEFT && pose == Pose::Idle {
                            let tube = figure::quiver_tube_alone(&who, dir, pose).unwrap();
                            let strap_seen = (0..alone.height)
                                .flat_map(|y| (0..alone.width).map(move |x| (x, y)))
                                .filter(|&(x, y)| {
                                    alone.texel(x, y).is_some()
                                        && tube.texel(x, y).is_none()
                                        && full.texel(x, y) == alone.texel(x, y)
                                })
                                .count();
                            assert!(
                                strap_seen >= 6,
                                "{what}: only {strap_seen} flank strap texels visible outside cloak"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn orbit_selects_the_nearest_side_and_height_and_keeps_the_feet_anchored() {
    for elevation in Elevation::ALL {
        let (rise, radius) = elevation.radians().sin_cos();
        for side in ViewDir::ALL {
            let dir = side.at(elevation);
            let (s, c) = side.turn();
            assert_eq!(ViewDir::from_offset([radius * s, rise, radius * c]), dir);
            let projection = canvas::Projection::new(dir);
            let [cx, ground] = ViewDir::FRONT.anchor();
            let [x, y, z] = projection.point([cx, ground, 0.0]);
            assert_eq!([x, y], dir.anchor());
            assert!(z.is_finite());
        }
    }
    assert_eq!(
        ViewDir::from_offset([0.0, 1.0, 0.0]).elevation(),
        Elevation::Above
    );
    assert_eq!(
        ViewDir::from_offset([0.0, -1.0, 0.0]).elevation(),
        Elevation::Below
    );
}

#[test]
fn all_projections_are_bounded_lit_and_repeatable() {
    for (who, pose) in Character::presets().into_iter().zip([
        Pose::Idle,
        Pose::Walk(1),
        Pose::Use(1),
        Pose::Walk(2),
    ]) {
        for model in [Model::Classic, Model::Anime] {
            for dir in ViewDir::views() {
                let draw = || model.render(&who, dir, pose, 3);
                let sprite = draw();
                assert_eq!(sprite, draw());
                assert_eq!([sprite.width, sprite.height], dir.size());
                let [l, t, r, b] = sprite.bounds().unwrap();
                assert!(
                    l > 0
                        && t > 0
                        && r < sprite.width
                        && (b < sprite.height || dir.elevation() == Elevation::Level),
                    "{} {dir:?}: {:?}",
                    who.name,
                    sprite.bounds()
                );
                for (_, &[x, y, z, _]) in sprite
                    .albedo
                    .iter()
                    .zip(&sprite.normal)
                    .filter(|(a, _)| a[3] > 0)
                {
                    let n = unpack_normal([x, y, z]);
                    assert!(n.into_iter().all(f32::is_finite) && n[2] >= 0.0);
                }
            }
        }
    }
}
