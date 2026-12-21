//! What is written over the picture: at the turntable a panel down the
//! left side (presets, and one of three tabs: the body, which is its
//! measures and bearing, skin, hair, beard and age; the face, which is
//! its bone, its eyes, what marks it and what is worn before the eyes; or
//! the wardrobe, which is the slots, a hood's way of being worn, a slot's
//! kinds, a part's materials, what the thing made is called and weighs),
//! and in the yard a few lines on what is held and looked at. Every control is
//! an `ui` widget, so what is drawn is what a click reaches.

use crate::studio::{Action, Mode, Step, Studio, Tab, appearance, features};
use crate::folk::{Item, MaterialId, Ramp, Slot, palette};
use gpu::{Color, Paint, Rect, rgb};
use ui::{Align, Theme, Ui};

/// The panel's width and a row's height, in dots of the type.
const WIDE: f32 = 236.0;
const ROW: f32 = 13.0;
/// How many materials a column of the list shows, at most.
const LISTED: usize = 10;
/// How many rows the panel has room for at least, as long as the window
/// is high enough for that many lines of the type: the wardrobe's rows
/// that are clicked, with five of materials (four, under a hood's own
/// button).
const ROWS_AT_LEAST: f32 = 17.0;
/// How many rows are under every tab and clicked: the light, the view
/// and the close-up.
const UNDER: f32 = 3.0;

/// How the panel's rows are laid: how high one is, and how much air is
/// under what is in it. A window high enough has rows of [`ROW`] dots;
/// a lower one has them as low as it takes for [`ROWS_AT_LEAST`] of them
/// to be in it, with no air between, and then each tab gives up what is
/// only read (and a tab's steppers stand two abreast where there are
/// more of them than rows) so that all that is clicked is still there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rows {
    high: f32,
    air: f32,
}

impl Rows {
    /// For a column `high` pixels high, at a dot of `u`.
    fn of(high: f32, u: f32) -> Rows {
        let each = high.max(0.0) / ROWS_AT_LEAST;
        if each >= ROW * u {
            return Rows {
                high: ROW * u,
                air: u,
            };
        }
        // Whole pixels, where there is one at least.
        let high = if each >= 1.0 { each.floor() } else { each };
        Rows { high, air: 0.0 }
    }
}

fn ink(ramp: Ramp, shade: u8) -> Color {
    let [r, g, b] = palette::rgb(ramp, shade);
    rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
}

/// The panel's colours: the palette's own.
pub fn theme() -> Theme {
    Theme {
        panel: ink(Ramp::Stone, 1),
        line: ink(Ramp::Stone, 3),
        text: ink(Ramp::Lime, 7),
        dim: ink(Ramp::Stone, 5),
        accent: ink(Ramp::Gold, 4),
    }
}

/// The size of a dot of the type for a window `size` pixels: whole, and
/// such that the panel's rows fit its height (a window too low for them
/// at a dot of one pixel has its rows laid closer: [`Rows`]).
pub fn dot(size: [u32; 2]) -> f32 {
    (size[1] as f32 / 440.0).floor().max(1.0)
}

/// How many pixels of the window's left the panel covers: whole ones.
pub fn width(mode: Mode, size: [u32; 2]) -> f32 {
    match mode {
        Mode::Turntable => (WIDE * dot(size)).min((size[0] as f32 * 0.6).floor()),
        Mode::FirstPerson => 0.0,
    }
}

/// The frame's writing. `held` is whether the window holds the pointer
/// (the walker's mouse look): then nothing is there to click.
pub fn draw(ui: &mut Ui<Action>, studio: &Studio, size: [u32; 2], held: bool) -> Paint {
    let [w, h] = size.map(|v| v as f32);
    let mut p = Paint::new(Rect::new(0.0, 0.0, w, h), dot(size));
    ui.begin();
    match studio.mode {
        Mode::Turntable => creator(ui, &mut p, studio, size),
        Mode::FirstPerson => yard(ui, &mut p, studio, size, held),
    }
    p
}

/// `text` on a dark plate, so that it reads over the picture.
fn plated(ui: &mut Ui<Action>, p: &mut Paint, r: Rect, text: &str, color: Color) {
    let u = p.dot;
    let wide = (p.text_width(text) + 3.0 * u).min(r.w + 4.0 * u);
    p.rect(
        Rect::new(r.x - 2.0 * u, r.y, wide, r.h),
        ui.theme.panel.with_alpha(0.75),
    );
    ui.label(p, r, text, color, Align::Left);
}

/// The next `count` rows of `column`, with a little air under them.
fn take(column: &mut Rect, count: f32, rows: Rows) -> Rect {
    let mut band = column.take_top(count * rows.high);
    band.take_bottom(rows.air);
    band
}

/// `text` in `r`, where `r` is as high as a line of the type at least:
/// words that are only read are left out where there is no room.
fn note(ui: &mut Ui<Action>, p: &mut Paint, r: Rect, text: &str, color: Color) {
    if r.h >= p.line_height() - 2.0 * p.dot {
        ui.label(p, r, text, color, Align::Left);
    }
}

/// `band` cut into `n` equal buttons side by side.
fn across(band: Rect, n: usize, u: f32) -> Vec<Rect> {
    let each = (band.w + u) / n.max(1) as f32;
    (0..n)
        .map(|k| Rect::new(band.x + k as f32 * each, band.y, each - u, band.h))
        .collect()
}

fn creator(ui: &mut Ui<Action>, p: &mut Paint, s: &Studio, size: [u32; 2]) {
    let (t, u) = (ui.theme, p.dot);
    let [w, h] = size.map(|v| v as f32);
    let panel = Rect::new(0.0, 0.0, width(s.mode, size), h);
    p.rect(panel, t.panel);
    p.rect(Rect::new(panel.w - u, 0.0, u, h), t.accent);
    let mut column = panel.shrink(4.0 * u);
    column.take_right(u);
    let rows = Rows::of(column.h, u);

    let mut head = take(&mut column, 1.0, rows);
    let mode = head.take_right(head.w * 0.55);
    ui.label(p, head, "WARDROBE", t.accent, Align::Left);
    ui.button(p, mode, "First person (Tab)", false, Action::ToggleMode);

    let band = take(&mut column, 1.0, rows);
    ui.stepper(
        p,
        band,
        "Preset",
        &s.who.name,
        Action::Preset(-1),
        Action::Preset(1),
    );
    let band = across(take(&mut column, 1.0, rows), 3, u);
    let buttons = [
        ("Randomize", false, Action::Randomize),
        ("Walk (W)", s.walking, Action::Walk),
        ("Use (Space)", s.using.is_some(), Action::Use),
    ];
    ui.buttons(
        p,
        band.into_iter()
            .zip(buttons)
            .map(|(r, (l, on, a))| (r, l, on, a)),
    );

    let band = across(take(&mut column, 1.0, rows), Tab::ALL.len(), u);
    ui.buttons(
        p,
        band.into_iter()
            .zip(Tab::ALL)
            .map(|(r, tab)| (r, tab.name(), tab == s.tab, Action::Tab(tab))),
    );
    match s.tab {
        // Each a stepper; the face has a button for another face too.
        Tab::Body => steppers(ui, p, &mut column, rows, &appearance(&s.who), None),
        Tab::Face => {
            let again = ("Randomize face", Action::RandomFace);
            steppers(
                ui,
                p,
                &mut column,
                rows,
                &features(&s.who.face),
                Some(again),
            );
        }
        Tab::Wardrobe => wardrobe(ui, p, s, &mut column, rows),
    }

    let band = take(&mut column, 1.0, rows);
    ui.stepper(
        p,
        band,
        "Light (L)",
        s.mood().name,
        Action::Mood(-1),
        Action::Mood(1),
    );
    let facing = format!("{} {} deg", s.dir().name(), s.dir().degrees());
    let band = take(&mut column, 1.0, rows);
    ui.stepper(
        p,
        band,
        "View (A D)",
        &facing,
        Action::Turn(-1),
        Action::Turn(1),
    );
    let band = across(take(&mut column, 1.0, rows), 3, u);
    let style = format!("{} (M)", s.style.name());
    let views = [
        (style.as_str(), false, Action::Style),
        ("Close-up (F)", s.close && !s.sheet, Action::CloseUp),
        ("Sheet (C)", s.sheet, Action::Sheet),
    ];
    ui.buttons(
        p,
        band.into_iter()
            .zip(views)
            .map(|(r, (l, on, a))| (r, l, on, a)),
    );
    let said = take(&mut column, 2.0, rows);
    note(ui, p, said, &s.message, t.accent);

    // Over the picture: which side is seen, and the keys.
    let view = Rect::new(panel.w, 0.0, w - panel.w, h).shrink(4.0 * u);
    let mut top = view;
    let seen = if s.sheet {
        let (_, grid) = s.sheet_layout(size, panel.w);
        let (cw, ch) = (grid.w / 8.0, grid.h / 5.0);
        let selected = s.dir();
        let mut focus = selected;
        for (i, dir) in crate::folk::ViewDir::views().enumerate() {
            let cell = Rect::new(
                grid.x + (i % 8) as f32 * cw,
                grid.y + (i / 8) as f32 * ch,
                cw,
                ch,
            );
            ui.area(cell, Action::Inspect(dir));
            let hot = ui.hovered(cell);
            if hot {
                focus = dir;
            }
            if dir == selected || hot {
                p.outline(cell, 2.0 * u, t.panel);
                p.outline(cell.shrink(u), u, if hot { t.text } else { t.accent });
            }
        }
        format!(
            "{}   Yaw {} deg   Elevation {:+} deg",
            focus.name(),
            focus.degrees(),
            focus.elevation() as i8
        )
    } else {
        format!(
            "Camera {:.0}/{:+.0} deg   Sprite {} {}/{:+} deg{}",
            s.orbit.to_degrees(),
            s.elevation.to_degrees(),
            s.dir().name(),
            s.dir().degrees(),
            s.dir().elevation() as i8,
            if s.close { ", close-up" } else { "" }
        )
    };
    plated(ui, p, top.take_top(ROW * u), &seen, t.text);
    let mut bottom = view;
    let keys = if s.sheet {
        "Click a view to open it, or arrows then Enter. C / Esc: return"
    } else {
        "Right-drag: orbit, arrows: step, R: level, C: sheet, wheel: zoom, Space: use, W: walk, Tab: yard"
    };
    plated(ui, p, bottom.take_bottom(ROW * u), keys, t.dim);
}

/// `steps` one under another, and `button` (what it says and asks for)
/// under them: where the tab has fewer rows than that takes, two
/// abreast, the button beside the last. Nothing that is clicked is ever
/// left out.
fn steppers(
    ui: &mut Ui<Action>,
    p: &mut Paint,
    column: &mut Rect,
    rows: Rows,
    steps: &[Step],
    button: Option<(&str, Action)>,
) {
    let u = p.dot;
    let cells = steps.len() + usize::from(button.is_some());
    let room = (column.h - UNDER * rows.high) / rows.high.max(f32::MIN_POSITIVE);
    let abreast = if room < cells as f32 { 2 } else { 1 };
    let mut steps = steps.iter();
    // The button is laid once: a last row of two has it in one cell.
    let mut button = button;
    for _ in 0..cells.div_ceil(abreast) {
        let band = take(column, 1.0, rows);
        let bands = match abreast {
            1 => vec![band],
            n => across(band, n, 4.0 * u),
        };
        for cell in bands {
            match (steps.next(), button) {
                (Some((name, value, step)), _) => {
                    ui.stepper(p, cell, name, value, step(-1), step(1));
                }
                (None, Some((says, asks))) => {
                    ui.button(p, cell, says, false, asks);
                    button = None;
                }
                (None, None) => {}
            }
        }
    }
}

/// The wardrobe's tab: the slots, a button to pull a hood up or push it
/// back while one is worn, the kinds the slot shown takes, the parts of
/// the thing in it and what each can be made of, and what the thing and
/// all that is worn come to. Where the window is too low for
/// all of it, the list has fewer rows and more columns, and what is only
/// read is left out before anything that is clicked.
fn wardrobe(ui: &mut Ui<Action>, p: &mut Paint, s: &Studio, column: &mut Rect, rows: Rows) {
    let (t, u) = (ui.theme, p.dot);
    // The slots, three to a row; one that holds something is marked.
    for slots in Slot::ALL.chunks(3) {
        let band = across(take(column, 1.0, rows), 3, u);
        let labels: Vec<String> = slots
            .iter()
            .map(|slot| match s.who.wardrobe.get(*slot) {
                Some(_) => format!("{} *", slot.name()),
                // Kept empty by what the main hand holds in both.
                None if *slot == Slot::OffHand && s.both_hands().is_some() => {
                    format!("{} x", slot.name())
                }
                None => slot.name().to_owned(),
            })
            .collect();
        let items = band.into_iter().zip(slots).zip(&labels);
        ui.buttons(
            p,
            items.map(|((r, slot), l)| (r, l.as_str(), *slot == s.slot, Action::Slot(*slot))),
        );
    }

    // A hood is worn up or down: whichever slot is shown.
    if let Some(down) = s.hood() {
        let band = take(column, 1.0, rows);
        let says = if down {
            "Hood: down (H)"
        } else {
            "Hood: up (H)"
        };
        ui.button(p, band, says, down, Action::Hood);
    }

    let item = s.who.wardrobe.get(s.slot);
    // The off hand is locked while the main hand's thing takes both.
    let locked = s.both_hands().filter(|_| s.slot == Slot::OffHand);
    let kind = match (item, locked) {
        (Some(item), _) => item.kind().name(),
        (None, Some(_)) => "locked",
        (None, None) => "nothing",
    };
    let band = take(column, 1.0, rows);
    ui.stepper(
        p,
        band,
        s.slot.name(),
        kind,
        Action::Kind(-1),
        Action::Kind(1),
    );
    // The rows there are over what is under the tab: the parts and as
    // many rows of their materials as there is room for first, then what
    // the thing is called and comes to, then what all that is worn does.
    let room = ((column.h - UNDER * rows.high) / rows.high)
        .floor()
        .max(0.0) as usize;
    let listed = room.saturating_sub(1).clamp(1, LISTED);
    let list = column.take_top((1 + listed) as f32 * rows.high);
    let room = room.saturating_sub(1 + listed);
    let said = (room >= 3).then(|| take(column, 3.0, rows));
    let sum = (room >= 4).then(|| take(column, 1.0, rows));
    if let Some(item) = item {
        parts(ui, p, s, &item, list, (listed, rows));
        if let Some(mut said) = said {
            let stats = said.take_bottom(rows.high);
            ui.label(p, said, &item.display_name(), t.text, Align::Left);
            ui.label(p, stats, &item.stats(), t.dim, Align::Left);
        }
    } else if let Some(tool) = locked {
        let why = format!(
            "Locked: both hands hold the {}. A one-handed thing in the main hand frees it.",
            tool.kind().name()
        );
        note(ui, p, list, &why, t.accent);
    } else {
        let hint = "Nothing in this slot: + crafts something for it.";
        note(ui, p, list, hint, t.dim);
    }

    let worn = &s.who.wardrobe;
    let carried = format!(
        "Carried {:.0} kg  warmth {:.0}  armour {:.0}",
        worn.weight(),
        worn.warmth(),
        worn.armor()
    );
    if let Some(sum) = sum {
        ui.label(p, sum, &carried, t.text, Align::Left);
    }
}

/// The parts of `item` as tabs, and the materials the part shown can be
/// made of: those and no others, all of them, `listed` to a column in as
/// many columns as that takes (two at least).
fn parts(
    ui: &mut Ui<Action>,
    p: &mut Paint,
    s: &Studio,
    item: &Item,
    mut area: Rect,
    (listed, rows): (usize, Rows),
) {
    let u = p.dot;
    let specs = item.kind().part_specs();
    let shown = s.part.min(specs.len().saturating_sub(1));
    let mut tabs = area.take_top(rows.high);
    tabs.take_bottom(rows.air);
    let made = item.materials();
    let labels: Vec<String> = specs
        .iter()
        .zip(made)
        .map(|(spec, of)| match of {
            Some(_) => spec.name.to_owned(),
            None => format!("+ {}", spec.name),
        })
        .collect();
    let items = across(tabs, specs.len(), u)
        .into_iter()
        .zip(&labels)
        .enumerate();
    ui.buttons(
        p,
        items.map(|(k, (r, l))| (r, l.as_str(), k == shown, Action::Part(k))),
    );
    let Some(spec) = specs.get(shown) else { return };
    let mut offered: Vec<(String, Option<MaterialId>)> = Vec::new();
    if spec.optional {
        offered.push(("none".to_owned(), None));
    }
    offered.extend(spec.materials().map(|m| (m.name.to_owned(), Some(m.id))));
    let now = made.get(shown).copied().flatten();
    let listed = listed.max(1);
    let wide = area.w / offered.len().div_ceil(listed).max(2) as f32;
    for (k, some) in offered.chunks(listed).enumerate() {
        let column = Rect::new(area.x + k as f32 * wide, area.y, wide, area.h);
        let names: Vec<&str> = some.iter().map(|(name, _)| name.as_str()).collect();
        let picked = some.iter().position(|(_, id)| *id == now);
        let choose = |k: usize| Action::Material(some.get(k).and_then(|(_, id)| *id));
        ui.list(p, column, rows.high, &names, picked, choose);
    }
}

fn yard(ui: &mut Ui<Action>, p: &mut Paint, s: &Studio, size: [u32; 2], held: bool) {
    let (t, u) = (ui.theme, p.dot);
    let [w, h] = size.map(|v| v as f32);
    // A cross where the walker looks, lit when something is in reach.
    let aim = s.aim();
    let mark = if aim.is_some() { t.accent } else { t.text };
    let (cx, cy) = ((w / 2.0).round(), (h / 2.0).round());
    p.rect(Rect::new(cx - 4.0 * u, cy - u / 2.0, 8.0 * u, u), mark);
    p.rect(Rect::new(cx - u / 2.0, cy - 4.0 * u, u, 8.0 * u), mark);

    let mut top = Rect::new(0.0, 0.0, w, h).shrink(4.0 * u);
    let mut first = top.take_top(ROW * u);
    let back = first.take_right(110.0 * u);
    let hold = s
        .who
        .wardrobe
        .main_hand()
        .map_or("empty hands".to_owned(), |t| t.display_name());
    let line = match aim {
        Some(target) => format!("{hold}  >  {}", target.name()),
        None => hold,
    };
    plated(ui, p, first, &line, t.text);
    if !held {
        ui.button(p, back, "Wardrobe (Tab)", false, Action::ToggleMode);
    }
    let mut bottom = top;
    let keys = if held {
        "WASD: walk, mouse: look, click or Space: use, Esc: free the mouse, Tab: wardrobe"
    } else {
        "Click the picture to look with the mouse. WASD: walk, Space: use, L: light, R: mend the yard"
    };
    plated(ui, p, bottom.take_bottom(ROW * u), keys, t.dim);
    bottom.take_bottom(u);
    plated(ui, p, bottom.take_bottom(ROW * u), &s.message, t.accent);
}
