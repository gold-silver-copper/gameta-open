//! The menus: the world live behind, and type on it. No panels, boxes or
//! tabs: a screen is a handful of words set in the game's own stroked
//! type, the one under the pointer lit. Everything is done by clicking a
//! word; nothing is typed.
//!
//! A screen is laid out as words with the place each takes (`layout`),
//! which is both what is drawn (`draw`) and what a click is tested
//! against, so the two cannot disagree.

use crate::body::{Convars, Tickrate};
use crate::ui;
use gpu::{Color, Paint, Rect, rgb};
use world_cpu::Coast;
use world_gen::content::BiomeKit;

pub const PRACTICE: [BiomeKit; 3] = [BiomeKit::Silk, BiomeKit::Volute, BiomeKit::Pleat];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Before play: the world turning slowly behind.
    Title,
    /// Escape, in play.
    Pause,
    Fractals,
    Landfalls,
    Practice,
    Movement,
    Settings,
    /// What each key does; a click and a key press changes one.
    Keys,
    How,
}

/// A number a click nudges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Gravity,
    Accelerate,
    AirAccelerate,
    Friction,
    Aim,
    View,
    Picture,
    Volume,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Into the world behind the title.
    Start,
    Resume,
    /// Leave for a fresh world, with the given landscape or a random one.
    NewWorld(Option<BiomeKit>),
    /// Another launch in this same atlas, keeping the seed and terrain.
    Land(Coast),
    Go(Screen),
    Back,
    Quit,
    Preset(usize),
    Nudge(Knob, f32),
    Tick,
    Mute,
    AutoHop,
    /// Surf everything, or CS:S and nothing else.
    Purist,
    /// Wait for the key or button this action is to have.
    Bind(crate::binds::Action),
}

/// What the screens show of the game.
pub struct Shown<'a> {
    pub cv: &'a Convars,
    /// Degrees a mouse count.
    pub aim: f32,
    /// The view's width, degrees.
    pub view: f32,
    /// The picture's sharpness, a share of its sharpest.
    pub picture: f32,
    pub volume: u8,
    pub muted: bool,
    /// The world's first chunks are still being built.
    pub loading: bool,
    pub kit: Option<BiomeKit>,
    pub coast: Coast,
    /// Where `Back` leads (the title or the pause).
    pub playing: bool,
    pub binds: &'a crate::binds::Binds,
    /// The action waiting for its new key.
    pub binding: Option<crate::binds::Action>,
}

pub struct Word {
    pub rect: Rect,
    pub text: String,
    pub act: Option<Act>,
    /// Its height, pixels.
    pub size: f32,
    /// Lit as the chosen one of several.
    pub on: bool,
}

fn word(x: f32, y: f32, size: f32, text: &str, act: Option<Act>, on: bool) -> Word {
    let w = ui::numerals_width(size, text);
    Word {
        // A little room round the letters so a click need not be exact.
        rect: Rect::new(x - size * 0.3, y - size * 0.25, w + size * 0.6, size * 1.5),
        text: text.to_string(),
        act,
        size,
        on,
    }
}

/// Where the foot's running line is drawn in a window `h` tall: its top
/// and its letters' height. It runs the window's whole width, so no word
/// of a screen may reach down into it.
pub fn foot_line(h: f32) -> (f32, f32) {
    let size = (h * 0.022).max(10.0);
    (h - size * 2.4, size)
}

/// The rows the title and the pause end with: the sheets, and the way out.
const SHEETS: [(&str, Act); 5] = [
    ("movement", Act::Go(Screen::Movement)),
    ("settings", Act::Go(Screen::Settings)),
    ("keys", Act::Go(Screen::Keys)),
    ("how", Act::Go(Screen::How)),
    ("quit", Act::Quit),
];

/// A screen's words, each where it is drawn and clicked.
pub fn layout(screen: Screen, w: f32, h: f32, s: &Shown) -> Vec<Word> {
    let x = (w * 0.08).round();
    // (Sized by the window's height, and by its width where it is narrow:
    // 4:3 and taller.)
    let h_for = h.min(w * 0.5625);
    let big = (h_for * 0.105).round();
    let word_height = if screen == Screen::Keys { 0.037 } else { 0.042 };
    let size = (h_for * word_height).max(12.0).round();
    // The fuller screens are set tighter, so every one fits a small window.
    let dense = matches!(
        screen,
        Screen::Movement | Screen::How | Screen::Keys | Screen::Fractals
    );
    let line = size
        * match screen {
            Screen::Keys => 1.5,
            _ if dense => 1.62,
            _ => 2.05,
        };
    let mut out = Vec::new();
    // (They start higher too: the foot's line runs under every word.)
    let mut y = (h * if dense { 0.09 } else { 0.16 }).round();
    let title = |out: &mut Vec<Word>, text: &str, y: &mut f32| {
        out.push(word(x, *y, big, text, None, false));
        *y += big * if dense { 1.4 } else { 1.7 };
    };
    let rows = |out: &mut Vec<Word>, y: &mut f32, items: &[(&str, Act)]| {
        for (text, act) in items {
            out.push(word(x, *y, size, text, Some(*act), false));
            *y += line;
        }
    };
    // A row of a name, its value, and - and + to click.
    let knob = |out: &mut Vec<Word>, y: &mut f32, name: &str, value: String, k: Knob, step: f32| {
        out.push(word(x, *y, size, name, None, false));
        let vx = x + size * 13.0;
        out.push(word(vx, *y, size, &value, None, true));
        out.push(word(
            vx + size * 5.5,
            *y,
            size,
            "-",
            Some(Act::Nudge(k, -step)),
            false,
        ));
        out.push(word(
            vx + size * 7.5,
            *y,
            size,
            "+",
            Some(Act::Nudge(k, step)),
            false,
        ));
        *y += line;
    };
    let back = if s.playing {
        Screen::Pause
    } else {
        Screen::Title
    };
    let destinations = |out: &mut Vec<Word>, y: &mut f32| {
        if s.kit == Some(BiomeKit::Atlas) {
            out.push(word(
                w * 0.38,
                *y,
                size,
                "landfalls",
                Some(Act::Go(Screen::Landfalls)),
                false,
            ));
        }
        if s.kit != Some(BiomeKit::Planets) {
            let other = BiomeKit::Planets;
            out.push(word(
                w * 0.67,
                *y,
                size,
                other.def().name,
                Some(Act::NewWorld(Some(other))),
                false,
            ));
        }
        rows(out, y, &[("fractals", Act::Go(Screen::Fractals))]);
    };
    match screen {
        Screen::Title => {
            title(&mut out, "fractal surf", &mut y);
            let name = if s.coast == Coast::Lagoon {
                s.kit.map_or("world", |kit| kit.def().name)
            } else {
                s.coast.name()
            };
            let start = if s.loading {
                format!("weaving {name}")
            } else {
                format!("explore {name}")
            };
            out.push(word(
                x,
                y,
                size,
                &start,
                (!s.loading).then_some(Act::Start),
                !s.loading,
            ));
            y += line;
            destinations(&mut out, &mut y);
            rows(&mut out, &mut y, &SHEETS);
        }
        Screen::Pause => {
            title(&mut out, "paused", &mut y);
            rows(&mut out, &mut y, &[("resume", Act::Resume)]);
            destinations(&mut out, &mut y);
            rows(&mut out, &mut y, &SHEETS);
        }
        Screen::Landfalls => {
            title(&mut out, "landfalls", &mut y);
            for coast in Coast::ALL {
                let hint = match coast {
                    Coast::Lagoon => "home. swing over the pearls",
                    Coast::Sunwheel => "north. dive between the teeth",
                    Coast::Grove => "east. take either root",
                    Coast::Rime => "west. aim for the pale shard",
                    Coast::Loom => "south. ride the braid",
                };
                let land = Some(Act::Land(coast));
                out.push(word(x, y, size, coast.name(), land, s.coast == coast));
                out.push(word(
                    w * 0.39,
                    y + size * 0.14,
                    size * 0.70,
                    hint,
                    land,
                    false,
                ));
                y += line;
            }
            rows(&mut out, &mut y, &[("back", Act::Go(back))]);
        }
        Screen::Fractals | Screen::Practice => {
            let practice = screen == Screen::Practice;
            let (heading, kits): (_, &[BiomeKit]) = if practice {
                ("practice", &PRACTICE)
            } else {
                ("fractals", &BiomeKit::FRACTALS)
            };
            title(&mut out, heading, &mut y);
            // The three mixed visits first, then the eight singles.
            for (i, &kit) in kits.iter().enumerate() {
                let right = !practice && i % 2 == 1;
                out.push(word(
                    if right { w * 0.38 } else { x },
                    if right { y - line } else { y },
                    size,
                    kit.def().name,
                    Some(Act::NewWorld(Some(kit))),
                    s.kit == Some(kit),
                ));
                if !right {
                    y += line;
                }
            }
            if practice {
                rows(&mut out, &mut y, &[("back", Act::Go(Screen::Fractals))]);
            } else {
                rows(
                    &mut out,
                    &mut y,
                    &[
                        ("random fractal", Act::NewWorld(None)),
                        ("practice ramps", Act::Go(Screen::Practice)),
                        ("back", Act::Go(back)),
                    ],
                );
            }
        }
        Screen::Movement => {
            title(&mut out, "movement", &mut y);
            // The presets, in two rows of three.
            let chosen = s.cv.preset();
            // (Surf everything is the player's choice beside any preset.)
            let exact = Convars::PRESETS.get(chosen).is_some_and(|p| {
                Convars {
                    surf_everything: s.cv.surf_everything,
                    ..p.1
                } == *s.cv
            });
            for (k, (name, _)) in Convars::PRESETS.iter().enumerate() {
                let (col, row) = ((k % 3) as f32, (k / 3) as f32);
                out.push(word(
                    x + col * size * 9.5,
                    y + row * line,
                    size,
                    name,
                    Some(Act::Preset(k)),
                    exact && k == chosen,
                ));
            }
            y += line * 2.3;
            // The one choice that is not a convar of CS:S.
            out.push(word(
                x,
                y,
                size,
                "surf everything",
                Some(Act::Purist),
                s.cv.surf_everything,
            ));
            out.push(word(
                x + size * 13.0,
                y,
                size,
                "css purist",
                Some(Act::Purist),
                !s.cv.surf_everything,
            ));
            y += line * 1.15;
            knob(
                &mut out,
                &mut y,
                "gravity",
                format!("{:.0}", s.cv.gravity),
                Knob::Gravity,
                50.0,
            );
            knob(
                &mut out,
                &mut y,
                "air accelerate",
                format!("{:.0}", s.cv.airaccelerate),
                Knob::AirAccelerate,
                10.0,
            );
            knob(
                &mut out,
                &mut y,
                "accelerate",
                format!("{:.1}", s.cv.accelerate),
                Knob::Accelerate,
                0.5,
            );
            knob(
                &mut out,
                &mut y,
                "friction",
                format!("{:.1}", s.cv.friction),
                Knob::Friction,
                0.5,
            );
            let tick = match s.cv.tickrate {
                Tickrate::Stock => "tick 66",
                Tickrate::Hundred => "tick 100",
            };
            out.push(word(x, y, size, tick, Some(Act::Tick), false));
            let hop = if s.cv.autobunnyhop {
                "held jump hops"
            } else {
                "one jump a press"
            };
            out.push(word(
                x + size * 9.5,
                y,
                size,
                hop,
                Some(Act::AutoHop),
                false,
            ));
            y += line * 1.3;
            rows(&mut out, &mut y, &[("back", Act::Go(back))]);
        }
        Screen::Settings => {
            title(&mut out, "settings", &mut y);
            knob(
                &mut out,
                &mut y,
                "aim",
                format!("{:.3}", s.aim),
                Knob::Aim,
                1.0,
            );
            knob(
                &mut out,
                &mut y,
                "view",
                format!("{:.0}", s.view),
                Knob::View,
                2.0,
            );
            knob(
                &mut out,
                &mut y,
                "picture",
                format!("{:.0}", s.picture * 100.0),
                Knob::Picture,
                1.0,
            );
            knob(
                &mut out,
                &mut y,
                "volume",
                s.volume.to_string(),
                Knob::Volume,
                5.0,
            );
            rows(
                &mut out,
                &mut y,
                &[(if s.muted { "unmute" } else { "mute" }, Act::Mute)],
            );
            y += line * 0.3;
            rows(&mut out, &mut y, &[("back", Act::Go(back))]);
        }
        Screen::Keys => {
            use crate::binds::{Action, label};
            title(&mut out, "keys", &mut y);
            for a in Action::ALL {
                out.push(word(x, y, size, a.name(), None, false));
                let waiting = s.binding == Some(a);
                let key = if waiting {
                    "press a key".to_owned()
                } else {
                    label(s.binds.of(a)).unwrap_or_else(|| "none".into())
                };
                out.push(word(
                    x + size * 13.0,
                    y,
                    size,
                    &key,
                    Some(Act::Bind(a)),
                    waiting,
                ));
                y += line;
            }
            y += line * 0.2;
            rows(&mut out, &mut y, &[("back", Act::Go(back))]);
        }
        Screen::How => {
            use crate::binds::{Action, label};
            title(&mut out, "how", &mut y);
            let key = |a: Action| label(s.binds.of(a)).unwrap_or_else(|| "none".into());
            let lines = [
                format!(
                    "{} {} {} {} and the mouse",
                    key(Action::Forward),
                    key(Action::Left),
                    key(Action::Back),
                    key(Action::Right)
                ),
                format!("{}: jump. held, it hops", key(Action::Jump)),
                format!("{}: duck", key(Action::Duck)),
                "surf: strafe into a steep face,".to_string(),
                "steer down it. never forward".to_string(),
                "air: turn, and hold that side's key".to_string(),
                format!(
                    "{}: the hook. {}: let go",
                    key(Action::Throw),
                    key(Action::LetGo)
                ),
                format!("{}: zoom. the ring says if it bites", key(Action::Zoom)),
                format!("{}: return to start", key(Action::Relaunch)),
                "escape: pause".to_string(),
            ];
            for text in &lines {
                // Small enough that the longest line fits the window.
                let small = (size * 0.8).min(w / 30.0);
                out.push(word(x, y, small, text, None, false));
                y += line * 0.74;
            }
            y += line * 0.3;
            rows(&mut out, &mut y, &[("back", Act::Go(back))]);
        }
    }
    out
}

/// The word under the pointer that does something.
pub fn hit(words: &[Word], cursor: Option<[f32; 2]>) -> Option<Act> {
    let [cx, cy] = cursor?;
    words
        .iter()
        .find(|w| w.act.is_some() && w.rect.contains((cx, cy)))
        .and_then(|w| w.act)
}

/// Draws a screen's words: the one under the pointer lit and nudged, the
/// chosen ones in the region's accent, and a line running along the foot.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    p: &mut Paint,
    words: &[Word],
    cursor: Option<[f32; 2]>,
    w: f32,
    h: f32,
    hue: f32,
    time: f32,
    foot: &str,
) {
    let white: Color = rgb(0xf6f2ff);
    let accent = ui::accent(hue);
    // Keep the type readable even in front of sunlit facets. Leave
    // the right side clear for the moving view of the selected field.
    let ink = rgb(0x050410);
    let left = ink.with_alpha(0.92);
    let mid = ink.with_alpha(0.76);
    let clear = ink.with_alpha(0.0);
    // The two-column picker can put pale type over a sunlit bank.
    let shade = words
        .iter()
        .filter(|word| {
            matches!(
                word.act,
                Some(Act::NewWorld(_) | Act::Go(Screen::Landfalls) | Act::Land(_))
            )
        })
        .map(|word| word.rect.x + word.rect.w)
        .fold(w * 0.3, f32::max)
        .min(w);
    p.rect_grad(Rect::new(0., 0., shade, h), [left, mid, mid, left]);
    p.rect_grad(
        Rect::new(shade, 0., (w - shade).min(w * 0.45), h),
        [mid, clear, clear, mid],
    );
    for word in words {
        let over =
            word.act.is_some() && cursor.is_some_and(|[cx, cy]| word.rect.contains((cx, cy)));
        let colour = if over || word.on {
            accent
        } else if word.act.is_some() {
            white.with_alpha(0.86)
        } else {
            white.with_alpha(0.6)
        };
        let weight = if over { 1.5 } else { 1.0 };
        let x = word.rect.x + word.size * 0.3 + if over { word.size * 0.25 } else { 0.0 };
        let y = word.rect.y + word.size * 0.25;
        ui::numerals_weighted(p, x, y, word.size, &word.text, colour, weight);
    }
    // The foot: one line running right to left, as demos credit themselves.
    let (top, size) = foot_line(h);
    let run = ui::numerals_width(size, foot) + w;
    let x = w - (time * size * 4.0) % run.max(1.0);
    ui::numerals(p, x, top, size, foot, white.with_alpha(0.5));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The movement screen lights the preset in force in either mode: surf
    /// everything is not a preset's to say. (In the default mode none lit.)
    #[test]
    fn the_preset_in_force_is_lit_in_both_modes() {
        for surf_everything in [false, true] {
            for (k, (name, preset)) in Convars::PRESETS.iter().enumerate() {
                let cv = Convars {
                    surf_everything,
                    ..*preset
                };
                let words = layout(
                    Screen::Movement,
                    1280.0,
                    720.0,
                    &Shown {
                        cv: &cv,
                        aim: 0.05,
                        view: 106.0,
                        picture: 1.0,
                        volume: 100,
                        muted: true,
                        loading: false,
                        kit: Some(BiomeKit::Atlas),
                        coast: Coast::Lagoon,
                        playing: true,
                        binds: &crate::binds::Binds::default(),
                        binding: None,
                    },
                );
                let lit: Vec<_> = words
                    .iter()
                    .filter(|w| matches!(w.act, Some(Act::Preset(_))) && w.on)
                    .map(|w| w.act)
                    .collect();
                assert_eq!(
                    lit,
                    [Some(Act::Preset(k))],
                    "{name}, surf everything {surf_everything}"
                );
            }
        }
    }

    /// Every screen fits every window: each word wholly on screen, none
    /// over another, and every screen but the title has a way back.
    #[test]
    fn every_screen_fits_and_leads_back() {
        let cv = Convars::surf();
        for [w, h] in [
            [640.0f32, 360.0],
            [640.0, 480.0],
            [1024.0, 768.0],
            [1280.0, 720.0],
            [1920.0, 1080.0],
            [3024.0, 1964.0],
        ] {
            for screen in [
                Screen::Title,
                Screen::Pause,
                Screen::Fractals,
                Screen::Practice,
                Screen::Landfalls,
                Screen::Movement,
                Screen::Settings,
                Screen::Keys,
                Screen::How,
            ] {
                let words = layout(
                    screen,
                    w,
                    h,
                    &Shown {
                        cv: &cv,
                        aim: 0.05,
                        view: 106.0,
                        picture: 1.0,
                        volume: 100,
                        muted: true,
                        loading: false,
                        kit: Some(BiomeKit::Atlas),
                        coast: Coast::Lagoon,
                        playing: true,
                        binds: &crate::binds::Binds::default(),
                        binding: None,
                    },
                );
                let (foot, _) = foot_line(h);
                for (i, a) in words.iter().enumerate() {
                    assert!(
                        a.rect.x >= 0.0 && a.rect.x + a.rect.w <= w && a.rect.y + a.rect.h <= h,
                        "{screen:?} at {w}x{h}: {:?} runs off",
                        a.text
                    );
                    // The foot's line runs under every word, through none
                    // (it ran through BACK on the keys screen).
                    assert!(
                        a.rect.y + a.rect.h <= foot,
                        "{screen:?} at {w}x{h}: {:?} reaches {} and the foot's line starts at {foot}",
                        a.text,
                        a.rect.y + a.rect.h
                    );
                    for b in words.iter().skip(i + 1) {
                        let apart = a.rect.x + a.rect.w <= b.rect.x
                            || b.rect.x + b.rect.w <= a.rect.x
                            || a.rect.y + a.rect.h <= b.rect.y + 1.0
                            || b.rect.y + b.rect.h <= a.rect.y + 1.0;
                        // (No word on another, clickable or not: a
                        // value touched the - beside it at 4:3.)
                        assert!(
                            apart,
                            "{screen:?} at {w}x{h}: {:?} over {:?}",
                            a.text, b.text
                        );
                    }
                }
                let leads = words.iter().any(|w| {
                    matches!(
                        w.act,
                        Some(Act::Go(_) | Act::Resume | Act::Start | Act::Back)
                    )
                });
                assert!(leads, "{screen:?} has no way on");
            }
        }
    }
}
