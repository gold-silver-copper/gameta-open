//! The pages over the fight, on the interface's grid: a panel in the
//! picture's middle over the world dimmed, a title, lines, and the choices,
//! each with its key from the bindings (pressed, or clicked). The pause
//! page, the death page, the cleared page and the controls card (closed
//! by its own choice, clicked, or its keys), and the field journal (a
//! paper sheet on the panel, turned a page at a time).

use glam::{Vec2, vec2};

use gunfight_draw::Quad;

use crate::{
    bindings::{self, Action, Section, TABLE},
    hud::{DIM, GRID, INK, LINE, inside, words},
};

/// A choice's place on the screen (picture pixels: top left, size).
pub type Choices = Vec<(Action, Vec2, Vec2)>;

const VEIL: [f32; 4] = [0.0, 0.0, 0.0, 0.45];
const PANEL: [f32; 4] = [0.05, 0.05, 0.05, 0.85];
const HOVER: [f32; 4] = [1.0, 1.0, 1.0, 0.08];
/// The panel's padding (grid cells), and the title's scale.
const PAD: f32 = 10.0;
const TITLE: f32 = 3.0;

/// What a page says.
pub struct Page<'a> {
    pub title: &'a str,
    pub lines: &'a [String],
    pub choices: &'a [Action],
}

/// `page` in the middle of a picture of `size`, the cursor at `cursor`
/// lighting the choice under it; where each choice is.
pub fn page(quads: &mut Vec<Quad>, page: &Page, cursor: Option<Vec2>, size: [u32; 2], sandbox: bool) -> Choices {
    let rows: Vec<(Action, String)> = page
        .choices
        .iter()
        .map(|a| {
            // Esc is a choice only on the pause page, where it resumes.
            let what = match *a {
                Action::Pause => "resume",
                Action::Menu if sandbox => "edit setup",
                _ => name(*a),
            };
            (*a, format!("{:<6} {what}", bindings::shown(*a)))
        })
        .collect();
    let widest = page
        .lines
        .iter()
        .map(|l| gunfight_draw::text_width(l, GRID))
        .chain(rows.iter().map(|(_, r)| gunfight_draw::text_width(r, GRID)))
        .chain([gunfight_draw::text_width(page.title, GRID * TITLE)])
        .fold(0.0, f32::max);
    let tall = 7.0 * GRID * TITLE + LINE * (page.lines.len() + rows.len() + 2) as f32;
    let at = frame(quads, vec2(widest, tall), size);
    let mut y = at.y;
    words(quads, vec2(at.x, y), TITLE, INK, page.title);
    y += 7.0 * GRID * TITLE + LINE;
    for line in page.lines {
        words(quads, vec2(at.x, y), 1.0, INK, line);
        y += LINE;
    }
    y += LINE;
    let mut choices = Vec::new();
    for (action, row) in rows {
        choices.push(choice(quads, (action, &row), vec2(at.x, y), widest, cursor));
        y += LINE;
    }
    choices
}

/// A choice's row at `at`, `wide` (pixels), lit under the cursor; where
/// it is.
fn choice(
    quads: &mut Vec<Quad>,
    (action, row): (Action, &str),
    at: Vec2,
    wide: f32,
    cursor: Option<Vec2>,
) -> (Action, Vec2, Vec2) {
    let (top, size) = (at - Vec2::splat(2.0 * GRID), vec2(wide + 4.0 * GRID, LINE));
    if cursor.is_some_and(|c| inside(c, top, size)) {
        quads.push(Quad::rect(top, size, HOVER));
    }
    words(quads, at, 1.0, INK, row);
    (action, top, size)
}

/// The world veiled and a panel of `inner` (pixels) in the middle; the
/// panel's inner top left.
fn frame(quads: &mut Vec<Quad>, inner: Vec2, [w, h]: [u32; 2]) -> Vec2 {
    let screen = vec2(w as f32, h as f32);
    quads.push(Quad::rect(Vec2::ZERO, screen, VEIL));
    let pad = Vec2::splat(PAD * GRID);
    let outer = inner + 2.0 * pad;
    let corner = crate::hud::snap((screen - outer) / 2.0);
    quads.push(Quad::rect(corner, outer, PANEL));
    corner + pad
}

const PAPER: [f32; 4] = [0.84, 0.78, 0.63, 0.96];
const RULE: [f32; 4] = [0.25, 0.35, 0.5, 0.3];
const PENCIL: [f32; 4] = [0.14, 0.12, 0.1, 1.0];
const HEADING: [f32; 4] = [0.3, 0.06, 0.04, 1.0];
/// The sheet's own padding (pixels), and the most it holds.
const SHEET: f32 = 3.0 * GRID;
const MOST: (f32, f32) = (46.0, 16.0);

/// `text` broken at its spaces into lines of `cols` characters at most (a
/// longer word cut), the lines after the first indented.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0usize;
    for mut word in text.split_whitespace() {
        let mut wlen = word.chars().count();
        while wlen > 0 {
            let Some(line) = lines.last_mut() else { break };
            let blank = line.trim().is_empty();
            let gap = usize::from(used > 0 && !blank);
            if used + gap + wlen <= cols {
                if gap > 0 {
                    line.push(' ');
                }
                line.push_str(word);
                used += gap + wlen;
                break;
            } else if blank {
                let take = cols.saturating_sub(used).clamp(1, wlen);
                let cut = word.char_indices().nth(take).map_or(word.len(), |(i, _)| i);
                line.push_str(word.get(..cut).unwrap_or_default());
                word = word.get(cut..).unwrap_or_default();
                used += take;
                wlen -= take;
            } else {
                lines.push("  ".to_owned());
                used = 2;
            }
        }
    }
    lines
}

/// The field journal: `sections` written on a paper sheet, the `page`th
/// sheetful of as many as the picture of `size` needs, under a heading
/// that says the world is held; its choices in a row at the foot (the
/// pages turned if there are more than one, and `back`, what leaving does).
/// Where each choice is, and how many pages there are (one at least).
pub fn journal(
    quads: &mut Vec<Quad>,
    sections: &[gunfight_sim::journal::Section],
    (page, back): (usize, &str),
    cursor: Option<Vec2>,
    size: [u32; 2],
) -> (Choices, usize) {
    let em = gunfight_draw::text_width("MM", GRID) - gunfight_draw::text_width("M", GRID);
    let room = vec2(size[0] as f32, size[1] as f32) - Vec2::splat(2.0 * (PAD * GRID + SHEET));
    let cols = (room.x / em).floor().clamp(24.0, MOST.0);
    let rows = ((room.y - 2.0 * LINE - SHEET) / LINE)
        .floor()
        .clamp(3.0, MOST.1) as usize;
    // A section starts a line under the last, or on the next page if its
    // heading would be left alone at the foot of this one.
    let mut body: Vec<(bool, String)> = Vec::new();
    for section in sections {
        let used = body.len() % rows;
        let skip = match used {
            0 => 0,
            _ if used + 3 > rows => rows - used,
            _ => 1,
        };
        body.extend((0..skip).map(|_| (false, String::new())));
        body.push((true, section.title.to_owned()));
        let lines = section.lines.iter().flat_map(|l| wrap(l, cols as usize));
        body.extend(lines.map(|l| (false, l)));
    }
    let pages = body.len().div_ceil(rows).max(1);
    let page = page.min(pages - 1);
    let sheet = vec2(cols * em, rows as f32 * LINE) + Vec2::splat(2.0 * SHEET);
    let at = frame(quads, sheet + vec2(0.0, 2.0 * LINE + SHEET), size);
    let heading = if cols < 30.0 {
        "JOURNAL"
    } else {
        "FIELD JOURNAL"
    };
    words(quads, at, 1.0, INK, heading);
    let held = format!("PAUSED  {}/{pages}", page + 1);
    let x = at.x + sheet.x - gunfight_draw::text_width(&held, GRID);
    words(quads, vec2(x, at.y), 1.0, DIM, &held);
    let top = at + vec2(0.0, LINE);
    quads.push(Quad::rect(top, sheet, PAPER));
    for (i, (heading, line)) in body.iter().skip(page * rows).take(rows).enumerate() {
        let y = top.y + SHEET + i as f32 * LINE;
        let rule = vec2(top.x, y + LINE - 2.0 * GRID);
        quads.push(Quad::rect(rule, vec2(sheet.x, GRID / 2.0), RULE));
        let ink = if *heading { HEADING } else { PENCIL };
        quads.push(Quad::text(vec2(top.x + SHEET, y), GRID, ink, line));
    }
    let turns = [(Action::Earlier, "prev"), (Action::Later, "next")];
    let mut foot = vec2(at.x, top.y + sheet.y + SHEET);
    let mut choices = Vec::new();
    for (action, what) in turns
        .into_iter()
        .filter(|_| pages > 1)
        .chain([(Action::Pause, back)])
    {
        let row = format!("{} {what}", bindings::shown(action));
        let wide = gunfight_draw::text_width(&row, GRID);
        choices.push(choice(quads, (action, &row), foot, wide, cursor));
        foot.x += wide + 2.0 * em;
    }
    (choices, pages)
}

/// What the card and the pages call `action`.
fn name(action: Action) -> &'static str {
    TABLE
        .iter()
        .find(|(a, ..)| *a == action)
        .map_or("", |(_, _, n, _)| *n)
}

/// Actions listed together on the card, one row for the lot.
const GROUPS: [(&str, &[Action]); 3] = [
    (
        "move",
        &[Action::Up, Action::Left, Action::Down, Action::Right],
    ),
    (
        "weapon slots",
        &[Action::Slot1, Action::Slot2, Action::Slot3],
    ),
    (
        "quick slots (hold to use)",
        &[
            Action::Quick4,
            Action::Quick5,
            Action::Quick6,
            Action::Quick7,
            Action::Quick8,
            Action::Quick9,
            Action::Quick0,
        ],
    ),
];

/// The controls card: every action of the fight as it is bound now, in
/// two columns by section, the screen's keys last; under them its one
/// choice, close (the cursor at `cursor` lighting it), and where it is.
pub fn card(quads: &mut Vec<Quad>, cursor: Option<Vec2>, size: [u32; 2]) -> Choices {
    let mut rows: Vec<(String, String, bool)> = Vec::new();
    for section in [
        Section::Move,
        Section::Fight,
        Section::Hands,
        Section::Inventory,
        Section::Screen,
    ] {
        for &(action, _, name, s) in &TABLE {
            if s != section {
                continue;
            }
            match GROUPS.iter().find(|(_, g)| g.contains(&action)) {
                Some((name, group)) if group.first() == Some(&action) => {
                    let keys: Vec<String> = group.iter().map(|a| bindings::shown(*a)).collect();
                    rows.push(((*name).to_owned(), keys.join(" "), false));
                }
                Some(_) => {}
                None => rows.push((name.to_owned(), bindings::shown(action), false)),
            }
        }
        rows.push((String::new(), String::new(), true));
    }
    rows.pop();
    let half = rows.len().div_ceil(2);
    let key_x = 26.0 * 6.0 * GRID;
    let column = key_x + 16.0 * 6.0 * GRID;
    let tall = 7.0 * GRID * TITLE + LINE * (half + 5) as f32;
    let at = frame(quads, vec2(2.0 * column, tall), size);
    words(quads, at, TITLE, INK, "CONTROLS");
    let top = at.y + 7.0 * GRID * TITLE + 2.0 * LINE;
    for (i, (name, keys, _)) in rows.iter().enumerate() {
        let (col, row) = (i / half, i % half);
        let x = at.x + col as f32 * column;
        let y = top + row as f32 * LINE;
        words(quads, vec2(x, y), 1.0, INK, name);
        words(quads, vec2(x + key_x, y), 1.0, DIM, keys);
    }
    let close = format!("{:<6} close", bindings::shown(Action::Controls));
    let y = top + (half + 1) as f32 * LINE;
    vec![choice(
        quads,
        (Action::Controls, &close),
        vec2(at.x, y),
        2.0 * column,
        cursor,
    )]
}
