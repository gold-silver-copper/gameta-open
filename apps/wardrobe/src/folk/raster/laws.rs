//! What holds however a body is carried and whatever its hips, and of
//! hair that is streaked: laws of what is seen, never the texels it
//! happens to be. (What tells one hair, beard, colour, posture or
//! eyewear from another is with the other laws, in `tests.rs`.)

use super::*;
use crate::folk::character::{BeardStyle, Body, EyeColor, HairColor, HairStyle, Posture, SkinTone};
use crate::folk::item::{CraftedTool, Item, ItemKind, ToolKind};
use crate::folk::palette::Ramp;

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

fn tool(kind: ToolKind) -> CraftedTool {
    match ItemKind::Tool(kind).plain() {
        Ok(Item::Tool(made)) => made,
        other => panic!("{kind:?} made {other:?}"),
    }
}

/// Someone bare, bald and clean-shaven, with `change` made to them.
fn someone(change: impl Fn(&mut Character)) -> Character {
    let mut who = Character::bare("someone");
    (who.hair, who.beard) = (HairStyle::Bald, BeardStyle::None);
    change(&mut who);
    who
}

/// The texels of a sprite that `is` holds of (its ramp and its shade).
fn texels(s: &SpriteSurface, is: impl Fn(u8, u8) -> bool) -> Vec<(u32, u32)> {
    let all = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y)));
    all.filter(|(x, y)| s.texel(*x, *y).is_some_and(|(a, _)| is(a[0], a[1])))
        .collect()
}

/// Salt and pepper is streaked: strands of dark and of grey both, in
/// the hair, in the beard and in the brows. And a hood's way of being
/// worn is a hood's: kept on a wardrobe with no hood, it draws nothing.
#[test]
fn salt_and_pepper_is_streaked_and_a_hood_s_way_is_only_a_hood_s() {
    let stone = Ramp::Stone.index();
    let streaked_diff =
        |with: &Character, without: Option<&Character>, dir: ViewDir, what: &str| {
            let s = figure::head_alone(with, dir);
            let base = without.map(|w| figure::head_alone(w, dir));
            let changed =
                |x: u32, y: u32| base.as_ref().is_none_or(|b| s.texel(x, y) != b.texel(x, y));
            let dark = texels(&s, |ramp, shade| ramp == stone && shade < 110)
                .into_iter()
                .filter(|&(x, y)| changed(x, y))
                .count();
            let grey = texels(&s, |ramp, shade| {
                ramp == stone && (146..=235).contains(&shade)
            })
            .into_iter()
            .filter(|&(x, y)| changed(x, y))
            .count();
            assert!(dark >= 2 && grey >= 2, "{what}: {dark} dark, {grey} grey");
        };
    // A tan skin and brown eyes: nothing else on the head is stone but
    // the whites of the eyes, which are paler than any strand.
    let grizzled = |hair: HairStyle, beard: BeardStyle| {
        someone(|w| {
            (w.hair, w.beard, w.skin) = (hair, beard, SkinTone::Tan);
            (w.hair_color, w.face.eye_color) = (HairColor::SaltAndPepper, EyeColor::Brown);
        })
    };
    let bare = grizzled(HairStyle::Bald, BeardStyle::None);
    streaked_diff(
        &grizzled(HairStyle::Long, BeardStyle::None),
        Some(&bare),
        ViewDir::BACK,
        "the hair",
    );
    streaked_diff(
        &grizzled(HairStyle::Bald, BeardStyle::Full),
        Some(&bare),
        ViewDir::FRONT,
        "the beard",
    );
    streaked_diff(&bare, None, ViewDir::FRONT, "the brows");
    let mut flagged = someone(|_| ());
    flagged.wardrobe.set_hood_down(true);
    let plain = someone(|_| ());
    for dir in ViewDir::ALL {
        let draw = |who: &Character| render_character(who, dir, Pose::Idle, 0);
        assert_eq!(draw(&flagged), draw(&plain));
    }
}

/// Whatever the posture and the hips, a figure is one piece from every
/// side in every pose, and nothing it holds is cut off.
#[test]
fn every_posture_and_hips_keep_the_figure_whole_and_its_things_in_the_picture() {
    let [w, h] = SPRITE_SIZE.map(|v| v as i32);
    let mut folk = Vec::new();
    for posture in Posture::ALL {
        for hips in [0.0, 1.0] {
            for kind in [ToolKind::Spear, ToolKind::Shortbow, ToolKind::Lantern] {
                let mut who = Character::bare(kind.name());
                (who.posture, who.body) = (posture, Body::new(0.5, 0.5, 0.5, hips));
                who.wardrobe.hold(tool(kind));
                folk.push(who);
            }
        }
        for mut who in Character::presets() {
            who.posture = posture;
            folk.push(who);
        }
    }
    for who in &folk {
        for dir in ViewDir::ALL {
            for pose in POSES {
                let what = format!("{} {:?} {} {pose:?}", who.name, who.posture, dir.name());
                let s = render_character(who, dir, pose, 1);
                assert_eq!(pieces(&s), 1, "{what}");
                let Some([left, top, right, bottom]) = figure::things_extent(who, dir, pose, 1)
                else {
                    panic!("{what}: nothing is held");
                };
                assert!(
                    left >= 0 && top >= 0 && right <= w && bottom <= h,
                    "{what} is cut off: columns {left}..{right}, rows {top}..{bottom}"
                );
            }
        }
    }
}

/// How many pieces a picture is in: texels that touch by a side or a
/// corner are one piece.
fn pieces(s: &SpriteSurface) -> usize {
    let (w, h) = (s.width as i32, s.height as i32);
    let drawn = |x: i32, y: i32| x >= 0 && y >= 0 && s.texel(x as u32, y as u32).is_some();
    let mut seen = vec![false; (w * h).max(0) as usize];
    let mut count = 0;
    for start in 0..w * h {
        let (x, y) = (start % w, start / w);
        if !drawn(x, y) || seen.get(start as usize).copied().unwrap_or(true) {
            continue;
        }
        count += 1;
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h || !drawn(nx, ny) {
                    continue;
                }
                if let Some(mark) = seen.get_mut((ny * w + nx) as usize)
                    && !*mark
                {
                    *mark = true;
                    stack.push((nx, ny));
                }
            }
        }
    }
    count
}
