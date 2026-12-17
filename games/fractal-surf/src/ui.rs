//! What is drawn over the world: in play, only the speed (a number and a
//! thin bar) and the region's name under it; in the menu, a panel of
//! clickable buttons over the dimmed world, with the controls; on the
//! title, the name over a composed view.

use crate::field::Spot;
use gpu::{Color, Paint, Rect, rgb};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Put(Spot),
    Sens(f32),
    Sharp(f32),
    /// The next movement preset.
    Preset,
    /// From the title: open the settings sheet.
    Settings,
    Play,
    Quit,
}

pub struct Button {
    pub rect: Rect,
    pub action: Action,
    pub label: &'static str,
    pub on: bool,
}

/// The font's dot for a window `h` pixels tall.
pub fn dot(h: f32) -> f32 {
    (h / 360.0).round().max(1.0)
}

/// The accent: the region's palette turned to its complement, light.
pub fn accent(hue: f32) -> Color {
    let m = crate::look::MATERIALS
        .get(crate::look::material(hue))
        .map(|m| m.3)
        .unwrap_or([1.0, 0.8, 0.5]);
    let c = glam::Vec3::from(m) * 0.6 + glam::Vec3::splat(0.38);
    rgb(((c.x.clamp(0.0, 1.0) * 255.0) as u32) << 16
        | ((c.y.clamp(0.0, 1.0) * 255.0) as u32) << 8
        | (c.z.clamp(0.0, 1.0) * 255.0) as u32)
}

/// fractal surf's type: each character a few strokes in a box 0.55 wide and 1
/// tall (y down). Digits, capitals and the punctuation the screens use.
type Strokes = &'static [&'static [(f32, f32)]];
const ROUND: &[(f32, f32)] = &[
    (0.0, 0.12),
    (0.1, 0.0),
    (0.45, 0.0),
    (0.55, 0.12),
    (0.55, 0.88),
    (0.45, 1.0),
    (0.1, 1.0),
    (0.0, 0.88),
    (0.0, 0.12),
];
fn strokes(c: char) -> Strokes {
    match c {
        '0' | 'O' => &[ROUND],
        '1' => &[&[(0.12, 0.2), (0.34, 0.0), (0.34, 1.0)]],
        '2' => &[&[
            (0.0, 0.14),
            (0.1, 0.0),
            (0.45, 0.0),
            (0.55, 0.12),
            (0.55, 0.36),
            (0.0, 1.0),
            (0.55, 1.0),
        ]],
        '3' => &[&[
            (0.02, 0.0),
            (0.53, 0.0),
            (0.22, 0.42),
            (0.44, 0.42),
            (0.55, 0.54),
            (0.55, 0.88),
            (0.45, 1.0),
            (0.1, 1.0),
            (0.0, 0.88),
        ]],
        '4' => &[&[(0.44, 1.0), (0.44, 0.0), (0.0, 0.68), (0.55, 0.68)]],
        '5' => &[&[
            (0.53, 0.0),
            (0.06, 0.0),
            (0.02, 0.45),
            (0.42, 0.42),
            (0.55, 0.54),
            (0.55, 0.88),
            (0.45, 1.0),
            (0.1, 1.0),
            (0.0, 0.88),
        ]],
        '6' => &[&[
            (0.48, 0.0),
            (0.16, 0.3),
            (0.0, 0.6),
            (0.0, 0.88),
            (0.1, 1.0),
            (0.45, 1.0),
            (0.55, 0.88),
            (0.55, 0.62),
            (0.45, 0.5),
            (0.1, 0.5),
            (0.0, 0.6),
        ]],
        '7' => &[&[(0.0, 0.0), (0.55, 0.0), (0.18, 1.0)]],
        '8' => &[&[
            (0.1, 0.47),
            (0.03, 0.36),
            (0.03, 0.1),
            (0.13, 0.0),
            (0.42, 0.0),
            (0.52, 0.1),
            (0.52, 0.36),
            (0.45, 0.47),
            (0.1, 0.47),
            (0.0, 0.6),
            (0.0, 0.88),
            (0.1, 1.0),
            (0.45, 1.0),
            (0.55, 0.88),
            (0.55, 0.6),
            (0.45, 0.47),
        ]],
        '9' => &[&[
            (0.07, 1.0),
            (0.39, 0.7),
            (0.55, 0.4),
            (0.55, 0.12),
            (0.45, 0.0),
            (0.1, 0.0),
            (0.0, 0.12),
            (0.0, 0.38),
            (0.1, 0.5),
            (0.45, 0.5),
            (0.55, 0.4),
        ]],
        'A' => &[
            &[(0.0, 1.0), (0.275, 0.0), (0.55, 1.0)],
            &[(0.1, 0.64), (0.45, 0.64)],
        ],
        'B' => &[&[
            (0.0, 0.5),
            (0.42, 0.5),
            (0.55, 0.62),
            (0.55, 0.88),
            (0.45, 1.0),
            (0.0, 1.0),
            (0.0, 0.0),
            (0.38, 0.0),
            (0.5, 0.1),
            (0.5, 0.38),
            (0.42, 0.5),
        ]],
        'C' => &[&[
            (0.55, 0.12),
            (0.45, 0.0),
            (0.1, 0.0),
            (0.0, 0.12),
            (0.0, 0.88),
            (0.1, 1.0),
            (0.45, 1.0),
            (0.55, 0.88),
        ]],
        'D' => &[&[
            (0.0, 0.0),
            (0.0, 1.0),
            (0.35, 1.0),
            (0.55, 0.75),
            (0.55, 0.25),
            (0.35, 0.0),
            (0.0, 0.0),
        ]],
        'E' => &[
            &[(0.55, 0.0), (0.0, 0.0), (0.0, 1.0), (0.55, 1.0)],
            &[(0.0, 0.5), (0.42, 0.5)],
        ],
        'F' => &[
            &[(0.55, 0.0), (0.0, 0.0), (0.0, 1.0)],
            &[(0.0, 0.5), (0.42, 0.5)],
        ],
        'G' => &[&[
            (0.55, 0.12),
            (0.45, 0.0),
            (0.1, 0.0),
            (0.0, 0.12),
            (0.0, 0.88),
            (0.1, 1.0),
            (0.45, 1.0),
            (0.55, 0.88),
            (0.55, 0.55),
            (0.3, 0.55),
        ]],
        'H' => &[
            &[(0.0, 0.0), (0.0, 1.0)],
            &[(0.55, 0.0), (0.55, 1.0)],
            &[(0.0, 0.5), (0.55, 0.5)],
        ],
        'I' => &[&[(0.275, 0.0), (0.275, 1.0)]],
        'J' => &[&[
            (0.55, 0.0),
            (0.55, 0.88),
            (0.45, 1.0),
            (0.1, 1.0),
            (0.0, 0.88),
        ]],
        'K' => &[
            &[(0.0, 0.0), (0.0, 1.0)],
            &[(0.55, 0.0), (0.0, 0.62)],
            &[(0.18, 0.47), (0.55, 1.0)],
        ],
        'L' => &[&[(0.0, 0.0), (0.0, 1.0), (0.55, 1.0)]],
        'M' => &[&[
            (0.0, 1.0),
            (0.0, 0.0),
            (0.275, 0.55),
            (0.55, 0.0),
            (0.55, 1.0),
        ]],
        'N' => &[&[(0.0, 1.0), (0.0, 0.0), (0.55, 1.0), (0.55, 0.0)]],
        'P' => &[&[
            (0.0, 1.0),
            (0.0, 0.0),
            (0.42, 0.0),
            (0.55, 0.13),
            (0.55, 0.37),
            (0.42, 0.5),
            (0.0, 0.5),
        ]],
        'Q' => &[ROUND, &[(0.33, 0.75), (0.6, 1.05)]],
        'R' => &[&[
            (0.0, 1.0),
            (0.0, 0.0),
            (0.42, 0.0),
            (0.55, 0.13),
            (0.55, 0.37),
            (0.42, 0.5),
            (0.0, 0.5),
            (0.2, 0.5),
            (0.55, 1.0),
        ]],
        'S' => &[&[
            (0.55, 0.12),
            (0.45, 0.0),
            (0.1, 0.0),
            (0.0, 0.12),
            (0.0, 0.36),
            (0.1, 0.47),
            (0.45, 0.53),
            (0.55, 0.64),
            (0.55, 0.88),
            (0.45, 1.0),
            (0.1, 1.0),
            (0.0, 0.88),
        ]],
        'T' => &[&[(0.0, 0.0), (0.55, 0.0)], &[(0.275, 0.0), (0.275, 1.0)]],
        'U' => &[&[
            (0.0, 0.0),
            (0.0, 0.88),
            (0.1, 1.0),
            (0.45, 1.0),
            (0.55, 0.88),
            (0.55, 0.0),
        ]],
        'V' => &[&[(0.0, 0.0), (0.275, 1.0), (0.55, 0.0)]],
        'W' => &[&[
            (0.0, 0.0),
            (0.12, 1.0),
            (0.275, 0.4),
            (0.43, 1.0),
            (0.55, 0.0),
        ]],
        'X' => &[&[(0.0, 0.0), (0.55, 1.0)], &[(0.55, 0.0), (0.0, 1.0)]],
        'Y' => &[
            &[(0.0, 0.0), (0.275, 0.5), (0.55, 0.0)],
            &[(0.275, 0.5), (0.275, 1.0)],
        ],
        'Z' => &[&[(0.0, 0.0), (0.55, 0.0), (0.0, 1.0), (0.55, 1.0)]],
        '-' => &[&[(0.1, 0.5), (0.45, 0.5)]],
        '+' => &[&[(0.1, 0.5), (0.45, 0.5)], &[(0.275, 0.32), (0.275, 0.68)]],
        '/' => &[&[(0.5, 0.0), (0.05, 1.0)]],
        '%' => &[
            &[(0.5, 0.0), (0.05, 1.0)],
            &[
                (0.05, 0.08),
                (0.18, 0.08),
                (0.18, 0.24),
                (0.05, 0.24),
                (0.05, 0.08),
            ],
            &[
                (0.37, 0.76),
                (0.5, 0.76),
                (0.5, 0.92),
                (0.37, 0.92),
                (0.37, 0.76),
            ],
        ],
        '.' => &[&[(0.25, 0.94), (0.3, 1.0)]],
        ',' => &[&[(0.3, 0.86), (0.2, 1.1)]],
        ':' => &[&[(0.25, 0.3), (0.3, 0.36)], &[(0.25, 0.94), (0.3, 1.0)]],
        ';' => &[&[(0.25, 0.3), (0.3, 0.36)], &[(0.3, 0.86), (0.2, 1.1)]],
        _ => &[],
    }
}

/// How far each character steps: narrow ones less.
fn advance(c: char, h: f32) -> f32 {
    match c {
        ' ' => h * 0.5,
        'I' | '.' | ',' | ':' | ';' => h * 0.5,
        _ => h * 0.78,
    }
}

/// Text in fractal surf's type (upper case), `h` pixels tall, its left edge at `x`.
pub(crate) fn numerals(p: &mut Paint, x: f32, y: f32, h: f32, text: &str, color: Color) {
    numerals_weighted(p, x, y, h, text, color, 1.0);
}

/// [`numerals`] with strokes `weight` times the usual.
pub(crate) fn numerals_weighted(
    p: &mut Paint,
    x: f32,
    y: f32,
    h: f32,
    text: &str,
    color: Color,
    weight: f32,
) {
    let stroke = (h * 0.075 * weight).max(1.5);
    let mut ox = x;
    for ch in text.chars().flat_map(char::to_uppercase) {
        let shift = if ch == 'I' { -0.14 * h } else { 0.0 };
        for line in strokes(ch) {
            let pts: Vec<(f32, f32)> = line
                .iter()
                .map(|&(gx, gy)| (ox + shift + gx * h, y + gy * h))
                .collect();
            p.polyline(&pts, stroke, color);
        }
        ox += advance(ch, h);
    }
}

pub(crate) fn numerals_width(h: f32, text: &str) -> f32 {
    let chars: Vec<char> = text.chars().flat_map(char::to_uppercase).collect();
    let n = chars.len();
    chars
        .iter()
        .take(n.saturating_sub(1))
        .map(|&c| advance(c, h))
        .sum::<f32>()
        + if n > 0 { 0.55 * h } else { 0.0 }
}

/// Let a boundary skim pass without flashing a name. A short shadow
/// keeps the text legible against both a dark bank and open sky.
pub fn island(p: &mut Paint, w: f32, h: f32, name: &str, age: f32) {
    let alpha = ((age - 0.25) * 4.).min(2.4 - age).min(1.);
    if alpha <= 0. {
        return;
    }
    let size = (h * 0.027).round();
    let x = w * 0.05;
    let y = h * 0.89;
    let shadow = rgb(0x0c0620).with_alpha(alpha * 0.70);
    let text = rgb(0xfffaf0).with_alpha(alpha * 0.88);
    numerals(p, x + 1., y + 1., size, name, shadow);
    numerals(p, x, y, size, name, text);
}

/// The speed in fractal surf's numerals over a thin bar.
pub fn play(small: &mut Paint, w: f32, h: f32, speed: f32, hue: f32, pulse: f32) {
    let white = rgb(0xf6f2ff).with_alpha(0.9);
    let acc = accent(hue);
    let number = format!("{:.0}", speed);
    let nh = (h * 0.034).round();
    let nw = numerals_width(nh, &number);
    let y = h - h * 0.085;
    numerals(small, (w - nw) * 0.5, y - nh, nh, &number, white);
    let bar_w = (w * 0.11).round();
    let bar = Rect::new(
        ((w - bar_w) * 0.5).round(),
        (y + nh * 0.35).round(),
        bar_w,
        2.0,
    );
    small.rect(bar, rgb(0xffffff).with_alpha(0.18));
    let fill = (speed / 2000.0).clamp(0.0, 1.0);
    small.rect(
        Rect::new(bar.x, bar.y, (bar.w * fill).round(), bar.h),
        acc.with_alpha(0.8 + 0.2 * pulse),
    );
}

/// No target is shorter than this (px).
const TARGET: f32 = 40.0;

/// The title's two targets: PLAY, and a small entry to the settings, low on
/// the left under the name.
fn title_buttons(w: f32, h: f32, d: f32) -> Vec<Button> {
    let x = (w * 0.07).round();
    let y = (h * 0.62).round();
    let bh = (24.0 * d).max(TARGET * 1.6).round();
    let pw = (120.0 * d).min(w * 0.45).round();
    vec![
        Button {
            rect: Rect::new(x, y, pw, bh),
            action: Action::Play,
            label: "PLAY",
            on: true,
        },
        Button {
            rect: Rect::new(
                x,
                y + bh + (6.0 * d).round(),
                (pw * 0.6).round(),
                (16.0 * d).max(TARGET).round(),
            ),
            action: Action::Settings,
            label: "settings",
            on: false,
        },
    ]
}

/// The buttons on screen: the title's two, or the settings sheet's.
pub fn buttons(
    w: f32,
    h: f32,
    d: f32,
    spot: Spot,
    title: bool,
    preset: &'static str,
) -> Vec<Button> {
    if title {
        return title_buttons(w, h, d);
    }
    let x = (w * 0.07).round();
    let pw = (170.0 * d).min(w * 0.5);
    let bh = (13.0 * d).max(TARGET);
    let gap = 3.0 * d;
    // The sheet's height (PLAY, the three rows, the gaps with their labels):
    // it starts a fifth of the way down, higher when that would push QUIT
    // off a small window.
    let tall = bh * 1.4 + 3.0 * (bh + gap * 4.0);
    let mut y = (h * 0.22).min(h - tall - 4.0 * d).max(4.0 * d);
    let mut out = Vec::new();
    out.push(Button {
        rect: Rect::new(x, y, pw, bh * 1.4),
        action: Action::Play,
        label: "PLAY",
        on: true,
    });
    y += bh * 1.4 + gap * 4.0;
    let half = (pw - gap) * 0.5;
    let third = (pw - 2.0 * gap) / 3.0;
    for (k, s) in Spot::ALL.into_iter().enumerate() {
        out.push(Button {
            rect: Rect::new(x + k as f32 * (third + gap), y, third, bh),
            action: Action::Put(s),
            label: s.name(),
            on: spot == s,
        });
    }
    y += bh + gap * 4.0;
    let quarter = (pw - 3.0 * gap) / 4.0;
    for (k, (a, label)) in [
        (Action::Sens(0.8), "aim -"),
        (Action::Sens(1.25), "aim +"),
        (Action::Sharp(0.85), "fast"),
        (Action::Sharp(1.0 / 0.85), "sharp"),
    ]
    .into_iter()
    .enumerate()
    {
        out.push(Button {
            rect: Rect::new(x + k as f32 * (quarter + gap), y, quarter, bh),
            action: a,
            label,
            on: false,
        });
    }
    y += bh + gap * 4.0;
    out.push(Button {
        rect: Rect::new(x, y, half, bh),
        action: Action::Quit,
        label: "quit",
        on: false,
    });
    // The movement preset: a click takes the next.
    out.push(Button {
        rect: Rect::new(x + half + gap, y, half, bh),
        action: Action::Preset,
        label: preset,
        on: true,
    });
    out
}

/// The title: the composed view, the name, PLAY and the way to the
/// settings. Nothing else.
fn title_screen(small: &mut Paint, h: f32, buttons: &[Button], hue: f32) {
    let d = small.dot;
    let acc = accent(hue);
    let white = rgb(0xf6f2ff);
    let Some(first) = buttons.first() else { return };
    let x = first.rect.x;
    let nh = (h * 0.11).round();
    let ty = first.rect.y - nh - 34.0 * d;
    // A soft shade behind the name so it holds over a bright sky.
    small.rect(
        Rect::new(
            0.0,
            ty - 14.0 * d,
            x * 2.0 + nh * 4.2,
            first.rect.y - ty + 60.0 * d + first.rect.h * 2.0,
        ),
        rgb(0x08060c).with_alpha(0.2),
    );
    numerals(small, x, ty, nh, "FRACTAL SURF", white);
    // The subtitle over a dark stroke of itself, so it reads over any sky.
    let sh = (6.0 * d).round();
    let sy = ty + nh + 9.0 * d;
    for (ox, oy) in [(d * 0.6, d * 0.6), (-d * 0.4, d * 0.6)] {
        numerals_weighted(
            small,
            x + d + ox,
            sy + oy,
            sh,
            "surf   hook   bunnyhop",
            rgb(0x08060c).with_alpha(0.75),
            2.0,
        );
    }
    numerals_weighted(small, x + d, sy, sh, "surf   hook   bunnyhop", acc, 1.3);
    for b in buttons {
        // Dark under the label whatever the sky, the accent round PLAY.
        small.rect(
            b.rect,
            rgb(0x08060c).with_alpha(if b.on { 0.66 } else { 0.5 }),
        );
        small.outline(
            b.rect,
            d,
            if b.on {
                acc
            } else {
                rgb(0xffffff).with_alpha(0.45)
            },
        );
        let l = title_label(b);
        numerals(
            small,
            l.x,
            l.y,
            l.h,
            b.label,
            if b.on { white } else { white.with_alpha(0.9) },
        );
    }
}

/// The settings sheet over the world (or, with `title`, the title screen).
#[allow(clippy::too_many_arguments)]
pub fn menu(
    small: &mut Paint,
    big: &mut Paint,
    w: f32,
    h: f32,
    buttons: &[Button],
    title: bool,
    hue: f32,
    info: &str,
) {
    if title {
        title_screen(small, h, buttons, hue);
        return;
    }
    let d = small.dot;
    let acc = accent(hue);
    let white = rgb(0xf6f2ff);
    let dim = rgb(0xe6e0f2).with_alpha(0.7);
    let Some(first) = buttons.first() else { return };
    let x = first.rect.x;
    let pw = buttons
        .iter()
        .map(|b| b.rect.right())
        .fold(0.0f32, f32::max)
        - x;
    // A soft panel down the left, under the buttons and the controls.
    let (hx, _, lh) = help_layout(w, h, d, buttons);
    let help_right = hx
        + HELP
            .iter()
            .map(|l| numerals_width(lh, l))
            .fold(0.0f32, f32::max);
    let panel = Rect::new(0.0, 0.0, (x + pw).max(help_right) + 14.0 * d, h);
    small.rect(panel, rgb(0x08060c).with_alpha(0.58));
    let ty = first.rect.y - 46.0 * d;
    // The name over the sheet, where there is room for it.
    let header = ty >= 0.0;
    // Everything in fractal surf's own type.
    let th = (5.0 * d).round();
    if header {
        numerals(
            small,
            x,
            ty,
            big.line_height() * 0.95,
            "FRACTAL SURF",
            white,
        );
        numerals(
            small,
            x + d,
            ty + big.line_height() + 4.0 * d,
            th,
            "surf   hook   bunnyhop",
            acc,
        );
    }
    for (k, label) in [(1usize, "go to"), (1 + Spot::ALL.len(), "settings")] {
        if let Some(b) = buttons.get(k) {
            numerals(small, x, b.rect.y - th - 2.5 * d, th, label, dim);
        }
    }
    for b in buttons {
        let fill = if b.on {
            acc.with_alpha(0.28)
        } else {
            rgb(0xffffff).with_alpha(0.07)
        };
        small.rect(b.rect, fill);
        small.outline(
            b.rect,
            d * 0.5,
            if b.on {
                acc
            } else {
                rgb(0xffffff).with_alpha(0.22)
            },
        );
        let l = sheet_label(b, d);
        numerals(small, l.x, l.y, l.h, b.label, white);
    }
    let (hx, hy, lh) = help_layout(w, h, d, buttons);
    for (k, l) in HELP.iter().enumerate() {
        numerals(small, hx, hy + k as f32 * lh * 1.9, lh, l, dim);
    }
    if !info.is_empty() {
        let l = info_line(w, h, d, x, info);
        numerals(small, l.x, l.y, l.h, info, dim.with_alpha(0.5));
    }
}

/// Where a button's label goes: `want` tall where the button is wide
/// enough, else as tall as fits with a margin each side; centred.
fn label_in(b: &Button, want: f32) -> Rect {
    let room = b.rect.w - b.rect.h * 0.4;
    let w = numerals_width(want, b.label);
    let lh = if w > room {
        (want * room / w).floor().max(1.0)
    } else {
        want
    };
    let lw = numerals_width(lh, b.label);
    Rect::new(
        b.rect.x + (b.rect.w - lw) * 0.5,
        b.rect.y + (b.rect.h - lh) * 0.5,
        lw,
        lh,
    )
}

/// A title button's label (PLAY's bigger).
fn title_label(b: &Button) -> Rect {
    label_in(b, (b.rect.h * if b.on { 0.42 } else { 0.34 }).round())
}

/// A settings sheet button's label.
fn sheet_label(b: &Button, d: f32) -> Rect {
    label_in(b, (b.rect.h * 0.36).round().min((5.0 * d).round() * 1.4))
}

/// The info line at the foot of the sheet, from `x`: smaller where the
/// window is too narrow for it (a portrait screen).
fn info_line(w: f32, h: f32, d: f32, x: f32, info: &str) -> Rect {
    let want = (4.2 * d).round();
    let room = w - x - 4.0 * d;
    let full = numerals_width(want, info);
    let lh = if full > room {
        (want * room / full).floor().max(1.0)
    } else {
        want
    };
    Rect::new(x, h - 14.0 * d, numerals_width(lh, info), lh)
}

/// The controls, shown on the sheet.
const HELP: [&str; 6] = [
    "hold SPACE to bunnyhop",
    "A / D and the mouse to air-strafe",
    "hold the strafe key into a steep face",
    "  to surf; steer with the mouse",
    "R  back to the last level ground",
    "ESC  this menu",
];

/// Where the controls go on the sheet: their left edge, first line's top
/// and type height. Under the buttons where they fit, else beside them,
/// smaller only if even that won't hold them (a small window).
fn help_layout(w: f32, h: f32, d: f32, buttons: &[Button]) -> (f32, f32, f32) {
    let left = buttons.iter().map(|b| b.rect.x).fold(f32::MAX, f32::min);
    let right = buttons
        .iter()
        .map(|b| b.rect.right())
        .fold(0.0f32, f32::max);
    let top = buttons.iter().map(|b| b.rect.y).fold(f32::MAX, f32::min);
    let bottom = buttons
        .iter()
        .map(|b| b.rect.bottom())
        .fold(0.0f32, f32::max);
    let lh = (4.2 * d).round();
    // Room for the info line at the foot of the window.
    let floor = h - 16.0 * d;
    let tall = |lh: f32| lh * 1.9 * (HELP.len() as f32 - 1.0) + lh;
    let wide = |lh: f32| {
        HELP.iter()
            .map(|l| numerals_width(lh, l))
            .fold(0.0f32, f32::max)
    };
    let under = bottom + 10.0 * d;
    if under + tall(lh) <= floor && left + wide(lh) <= w - 4.0 * d {
        return (left, under, lh);
    }
    let beside = right + 12.0 * d;
    let fit = lh
        .min((floor - top) / tall(1.0))
        .min((w - 4.0 * d - beside) / wide(1.0));
    (beside, top, fit.floor().max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At every window size (portrait too) the title's and the sheet's
    /// targets are inside the window, at least TARGET tall, don't overlap
    /// and hold their labels; the sheet's info line is inside the window.
    #[test]
    fn every_target_is_in_the_window_and_big_enough_at_every_size() {
        let sizes = [
            [640.0f32, 360.0],
            [800.0, 450.0],
            [1024.0, 768.0],
            [1280.0, 720.0],
            [1920.0, 1080.0],
            [2560.0, 1440.0],
            [3840.0, 2160.0],
            [3024.0, 1964.0],
            [1080.0, 1920.0],
        ];
        let info = "sierpinski octahedra, bone and cobalt, in the afternoon   mouse 0.022 deg/count   picture 100%";
        for [w, h] in sizes {
            for title in [true, false] {
                let bs = buttons(w, h, dot(h), Spot::Start, title, "surf aa100");
                if !title {
                    // The controls' text too: inside the window, clear of
                    // the buttons.
                    let (hx, hy, lh) = help_layout(w, h, dot(h), &bs);
                    for (k, l) in HELP.iter().enumerate() {
                        let r = Rect::new(hx, hy + k as f32 * lh * 1.9, numerals_width(lh, l), lh);
                        assert!(
                            r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h,
                            "{w}x{h} help {l:?}: {r:?}"
                        );
                        for b in &bs {
                            let q = b.rect;
                            let apart = r.right() <= q.x
                                || q.right() <= r.x
                                || r.bottom() <= q.y
                                || q.bottom() <= r.y;
                            assert!(apart, "{w}x{h}: help {l:?} over {}", b.label);
                        }
                    }
                }
                if !title {
                    let x = bs.iter().map(|b| b.rect.x).fold(f32::MAX, f32::min);
                    let r = info_line(w, h, dot(h), x, info);
                    assert!(
                        r.x >= 0.0 && r.right() <= w && r.bottom() <= h,
                        "{w}x{h} info line: {r:?}"
                    );
                }
                for (i, b) in bs.iter().enumerate() {
                    // Its label inside it.
                    let l = if title {
                        title_label(b)
                    } else {
                        sheet_label(b, dot(h))
                    };
                    assert!(
                        l.x >= b.rect.x && l.right() <= b.rect.right(),
                        "{w}x{h} {}: label {l:?} in {:?}",
                        b.label,
                        b.rect
                    );
                    let r = b.rect;
                    assert!(
                        r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h,
                        "{w}x{h} {}: {r:?}",
                        b.label
                    );
                    assert!(r.h >= TARGET, "{w}x{h} {}: {} tall", b.label, r.h);
                    for o in bs.iter().skip(i + 1) {
                        let q = o.rect;
                        let apart = r.right() <= q.x
                            || q.right() <= r.x
                            || r.bottom() <= q.y
                            || q.bottom() <= r.y;
                        assert!(apart, "{w}x{h}: {} overlaps {}", b.label, o.label);
                    }
                }
            }
        }
    }
}
