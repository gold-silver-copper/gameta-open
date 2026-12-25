//! Modal Section Picker & Search overlay for Movie Mode.
//!
//! Browse by Reel -> Chapter -> Section -> Lens, or type to search by title, pinned law,
//! AAMC code, or textbook section using `universe::relate::find`.

use crate::film::{Chapter, FilmAction, GRAND_TOUR_KEYS, ReelKind, Section, Shot};
use crate::text::Align;
use crate::view::{ACCENT, GOOD, HOVER, LINE, PANEL, RAISED, Ui, fill, short_title};
use crate::{Action, App};
use gpu::Rect;
use universe::{Level, Rgb, ink};

const NUMERALS: [&str; 6] = ["I", "II", "III", "IV", "V", "VI"];
const SEARCH_ROW_H: f32 = 50.;
const LENS_ROW_H: f32 = 34.;

fn numeral(chapter: usize) -> &'static str {
    NUMERALS.get(chapter).copied().unwrap_or("")
}

fn level_title(level: Level) -> &'static str {
    match level {
        Level::Mathematics => "Mathematics",
        Level::Physics => "Physics",
        Level::Chemistry => "Chemistry",
        Level::Biology => "Biology",
        Level::Psychology => "Psychology",
        Level::Sociology => "Sociology",
    }
}

fn cap_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn outline(ui: &mut Ui, r: Rect, c: Rgb, alpha: f32) {
    let pts = [
        [r.x, r.y],
        [r.right(), r.y],
        [r.right(), r.bottom()],
        [r.x, r.bottom()],
        [r.x, r.y],
    ];
    ui.over.path(&pts, 0.7, c, alpha, 0.);
}

fn over_button(ui: &mut Ui, r: Rect, label: &str, a: Action, lit: bool, size: f32) {
    let hot = ui.hovered(a);
    let bg = if hot { HOVER } else { RAISED };
    fill(&mut ui.over, r, 7., bg, 0.94, 0.);
    if lit {
        fill(&mut ui.over, r, 7., ACCENT, 0.22, 0.35);
    }
    let col = if lit || hot { ink::INK } else { ink::MUTED };
    let inner_w = (r.w - 10.).max(12.);
    let s = ui.shrink(label, size, inner_w);
    let text = ui.fit(label, s, inner_w);
    ui.text(
        &text,
        r.x + r.w * 0.5,
        r.y + (r.h - s * 1.45) * 0.5 + 1.,
        s,
        col,
        Align::Middle,
    );
    ui.hit(r, a);
}

/// Search across all lenses in `app.pack` using `universe::relate::find`, returning
/// `(lens_index, why_text)` pairs in ranked order.
pub(crate) fn search_results(app: &App, query: &str) -> Vec<(usize, String)> {
    universe::relate::find(&app.pack, query)
        .into_iter()
        .filter_map(|f| {
            let idx = app.index_of(f.lens.key)?;
            Some((idx, crate::way::why_text(&f.why)))
        })
        .collect()
}

struct PickerSnap {
    reel_kind: ReelKind,
    reel_len: usize,
    solid_in_reel: usize,
    current_lens: Option<usize>,
    query: String,
    all: bool,
    chapter: usize,
    section: usize,
    sel: usize,
    scroll: usize,
    focus_search: bool,
    chapters: Vec<Chapter>,
    sections: Vec<Section>,
    shots: Vec<Shot>,
}

fn snapshot(ui: &Ui) -> Option<PickerSnap> {
    let m = ui.app.movie()?;
    if !m.picker.open {
        return None;
    }
    let current_lens = m.current_shot().map(|s| s.lens);
    let solid_in_reel = m.reel.shots.iter().filter(|s| s.has_solid).count();
    Some(PickerSnap {
        reel_kind: m.reel.kind,
        reel_len: m.reel.len(),
        solid_in_reel,
        current_lens,
        query: m.picker.query.clone(),
        all: m.picker.all,
        chapter: m.picker.chapter,
        section: m.picker.section,
        sel: m.picker.sel,
        scroll: m.picker.scroll,
        focus_search: m.picker.focus_search,
        chapters: m.reel.chapters.clone(),
        sections: m.reel.sections.clone(),
        shots: m.reel.shots.clone(),
    })
}

pub(crate) fn draw(ui: &mut Ui) {
    let Some(snap) = snapshot(ui) else {
        if let Some(m) = ui.app.movie_mut() {
            m.picker_rect = None;
        }
        return;
    };

    let [w, h] = ui.app.size;
    // Full-viewport dimmed backdrop.
    ui.over
        .rect([0., 0.], [w, h], 0., [0.01, 0.015, 0.03], 0.72, 0.);

    let mw = (w - 64.).clamp(640., 1060.).min((w - 24.).max(320.));
    let mh = (h - 64.).clamp(440., 680.).min((h - 24.).max(300.));
    let modal = Rect::new((w - mw) * 0.5, (h - mh) * 0.5, mw, mh);
    if let Some(m) = ui.app.movie_mut() {
        m.picker_rect = Some(modal);
    }

    fill(&mut ui.over, modal, 14., PANEL, 0.97, 0.);
    outline(ui, modal, LINE, 0.95);

    // Top bar inside modal: Reel tabs + Search box + Close button.
    let top_y = modal.y + 14.;
    let top_h = 34.;
    let close_r = Rect::new(modal.right() - 46., top_y, 32., top_h);
    over_button(
        ui,
        close_r,
        "×",
        Action::Film(FilmAction::ClosePicker),
        false,
        16.,
    );

    let tour_count = if snap.reel_kind == ReelKind::GrandTour {
        snap.reel_len
    } else {
        GRAND_TOUR_KEYS
            .iter()
            .filter(|k| ui.app.index_of(k).is_some())
            .count()
    };
    let full_count = ui.app.lenses.len();
    let solid_label = match snap.reel_kind {
        ReelKind::Solid3D => format!("{} ({})", ReelKind::Solid3D.label(), snap.reel_len),
        ReelKind::Full => format!("{} ({})", ReelKind::Solid3D.label(), snap.solid_in_reel),
        ReelKind::GrandTour => ReelKind::Solid3D.label().to_owned(),
    };
    let tab_specs: [(ReelKind, String); 3] = [
        (
            ReelKind::Full,
            format!("{} ({full_count})", ReelKind::Full.label()),
        ),
        (ReelKind::Solid3D, solid_label),
        (
            ReelKind::GrandTour,
            format!("{} ({tour_count})", ReelKind::GrandTour.label()),
        ),
    ];

    let mut tx = modal.x + 16.;
    for (kind, label) in tab_specs {
        let tw = ui.width(&label, 12.5) + 20.;
        over_button(
            ui,
            Rect::new(tx, top_y, tw, top_h),
            &label,
            Action::Film(FilmAction::SetReel(kind)),
            snap.reel_kind == kind,
            12.5,
        );
        tx += tw + 6.;
    }

    // Live search box between Reel tabs and Close button.
    let search_x = tx + 8.;
    let search_w = (close_r.x - search_x - 10.).max(150.);
    let search_r = Rect::new(search_x, top_y, search_w, top_h);
    let search_lit = snap.focus_search || !snap.query.is_empty();
    fill(&mut ui.over, search_r, 8., RAISED, 0.98, 0.);
    if search_lit {
        fill(&mut ui.over, search_r, 8., ACCENT, 0.12, 0.2);
    }
    outline(
        ui,
        search_r,
        if search_lit { ACCENT } else { LINE },
        if search_lit { 0.8 } else { 0.6 },
    );
    ui.hit(search_r, Action::Film(FilmAction::PickerSearchFocus));

    let inner_search_w = (search_r.w - 26.).max(40.);
    let caret_x = if snap.query.is_empty() {
        let ph = "Search titles, laws, AAMC codes…";
        let ps = ui.shrink(ph, 13., inner_search_w);
        let ph_fit = ui.fit(ph, ps, inner_search_w);
        ui.text(
            &ph_fit,
            search_r.x + 12.,
            search_r.y + 8. + (13. - ps) * 0.5,
            ps,
            ink::DIM,
            Align::Left,
        );
        search_r.x + 12.
    } else {
        let qs = ui.shrink(&snap.query, 14., inner_search_w);
        let q_fit = ui.fit(&snap.query, qs, inner_search_w);
        let qw = ui.text(
            &q_fit,
            search_r.x + 12.,
            search_r.y + 7. + (14. - qs) * 0.5,
            qs,
            ink::INK,
            Align::Left,
        );
        if snap.all {
            fill(
                &mut ui.over,
                Rect::new(search_r.x + 9., search_r.y + 6., qw + 6., 22.),
                4.,
                ACCENT,
                0.35,
                0.,
            );
        }
        search_r.x + 14. + qw
    };
    if snap.focus_search {
        ui.over.line(
            [caret_x, search_r.y + 7.],
            [caret_x, search_r.bottom() - 7.],
            1.2,
            ink::INK,
            0.9,
            0.,
        );
    }

    let content_y = modal.y + 62.;
    ui.over.line(
        [modal.x + 14., content_y - 6.],
        [modal.right() - 14., content_y - 6.],
        0.5,
        LINE,
        0.75,
        0.,
    );

    let content_r = Rect::new(
        modal.x + 14.,
        content_y,
        modal.w - 28.,
        (modal.bottom() - content_y - 30.).max(120.),
    );

    if !snap.query.trim().is_empty() {
        draw_search_results(ui, &snap, content_r, modal);
    } else {
        draw_browse_columns(ui, &snap, content_r, modal);
    }
}

fn draw_search_results(ui: &mut Ui, snap: &PickerSnap, area: Rect, modal: Rect) {
    let results = search_results(ui.app, &snap.query);
    if results.is_empty() {
        ui.text(
            "No matching lenses found.",
            area.x + 8.,
            area.y + 12.,
            14.,
            ink::MUTED,
            Align::Left,
        );
        draw_footer(ui, modal, "Type to search · Esc closes", None);
        return;
    }

    let total = results.len();
    let room = (area.h / SEARCH_ROW_H).floor().max(1.) as usize;
    let sel = snap.sel.min(total.saturating_sub(1));
    let scroll = snap.scroll.min(total.saturating_sub(room));
    if let Some(m) = ui.app.movie_mut() {
        m.picker.scroll = scroll;
    }

    let shelves = universe::shelves();
    let mut y = area.y;
    for (k, (lens_idx, why)) in results.iter().enumerate().skip(scroll).take(room) {
        let Some(lens) = ui.app.lenses.get(*lens_idx).copied() else {
            continue;
        };
        let row_r = Rect::new(area.x, y, area.w, SEARCH_ROW_H - 4.);
        let exp_w = 68.;
        let exp_r = Rect::new(
            row_r.right() - exp_w - 6.,
            row_r.y + 8.,
            exp_w,
            row_r.h - 16.,
        );
        let play_r = Rect::new(row_r.x, row_r.y, (exp_r.x - row_r.x - 8.).max(80.), row_r.h);
        let play_act = Action::Film(FilmAction::PickerPlayLens(*lens_idx));
        let lit = k == sel;
        let hot = ui.hovered(play_act);
        if lit || hot {
            fill(
                &mut ui.over,
                row_r,
                8.,
                if lit { RAISED } else { HOVER },
                0.95,
                0.,
            );
        }
        if lit {
            fill(&mut ui.over, row_r, 8., ACCENT, 0.12, 0.25);
        }
        ui.hit(play_r, play_act);

        // Level dot.
        ui.over.disc(
            [row_r.x + 14., row_r.y + 17.],
            4.,
            lens.level.color(),
            1.,
            0.55,
        );

        // Right-aligned badges left of the Explore button.
        let has_solid = snap
            .shots
            .iter()
            .find(|s| s.lens == *lens_idx)
            .is_some_and(|s| s.has_solid);
        let has_formula = lens.formula.is_some();
        let assembled = ui.app.assembled.contains(lens.key);
        let badge_left = draw_badges(
            ui,
            exp_r.x - 10.,
            row_r.y + 14.,
            has_solid,
            has_formula,
            false,
            assembled,
        );

        let text_x = row_r.x + 28.;
        let title_w = (badge_left - text_x - 8.).max(80.);
        let raw_title = short_title(lens.title);
        let ts = ui.shrink(raw_title, 14.5, title_w);
        let title_fit = ui.fit(raw_title, ts, title_w);
        ui.text(
            &title_fit,
            text_x,
            row_r.y + 6. + (14.5 - ts) * 0.5,
            ts,
            ink::INK,
            Align::Left,
        );

        let ch_idx = Level::ALL
            .iter()
            .position(|&l| l == lens.level)
            .unwrap_or(0);
        let shelf_name = shelves
            .get(universe::shelf(lens))
            .map(|(_, n)| cap_first(n))
            .unwrap_or_default();
        let mut sub = if shelf_name.is_empty()
            || shelf_name.eq_ignore_ascii_case(lens.level.name())
        {
            format!("{} · {}", numeral(ch_idx), level_title(lens.level))
        } else {
            format!(
                "{} · {} · {shelf_name}",
                numeral(ch_idx),
                level_title(lens.level)
            )
        };
        if !why.is_empty() {
            sub.push_str(" · ");
            sub.push_str(why);
        }
        let sub_w = (exp_r.x - text_x - 10.).max(80.);
        let ss = ui.shrink(&sub, 11.5, sub_w);
        let sub_fit = ui.fit(&sub, ss, sub_w);
        ui.text(&sub_fit, text_x, row_r.y + 26., ss, ink::DIM, Align::Left);

        over_button(
            ui,
            exp_r,
            "Explore",
            Action::Film(FilmAction::PickerExploreLens(*lens_idx)),
            false,
            11.5,
        );
        y += SEARCH_ROW_H;
    }

    let range_note = (room < total).then(|| format!("{}–{} of {total}", scroll + 1, (scroll + room).min(total)));
    draw_footer(
        ui,
        modal,
        "Enter or click plays · Explore opens workbench · Esc closes",
        range_note.as_deref(),
    );
}

fn draw_browse_columns(ui: &mut Ui, snap: &PickerSnap, area: Rect, modal: Rect) {
    let gap = 12.;
    let w1 = (area.w * 0.23).clamp(165., 220.);
    let w2 = (area.w * 0.29).clamp(200., 280.);
    let w3 = (area.w - w1 - w2 - gap * 2.).max(220.);
    let x1 = area.x;
    let x2 = x1 + w1 + gap;
    let x3 = x2 + w2 + gap;

    // Column headers and vertical separators.
    ui.bold("CHAPTERS", x1 + 6., area.y, 11., ink::DIM, Align::Left);
    ui.bold("SECTIONS", x2 + 6., area.y, 11., ink::DIM, Align::Left);
    ui.bold("LENSES", x3 + 6., area.y, 11., ink::DIM, Align::Left);
    ui.over.line(
        [x2 - gap * 0.5, area.y],
        [x2 - gap * 0.5, area.bottom()],
        0.5,
        LINE,
        0.55,
        0.,
    );
    ui.over.line(
        [x3 - gap * 0.5, area.y],
        [x3 - gap * 0.5, area.bottom()],
        0.5,
        LINE,
        0.55,
        0.,
    );

    let list_y = area.y + 22.;
    let list_h = (area.bottom() - list_y).max(60.);

    // Column 1: Chapters.
    let active_ch = snap.chapter.min(snap.chapters.len().saturating_sub(1));
    let active_level = snap.chapters.get(active_ch).map(|c| c.level);
    let ch_row_h = 34.;
    for (ci, ch) in snap.chapters.iter().enumerate() {
        let r = Rect::new(x1, list_y + ci as f32 * ch_row_h, w1, ch_row_h - 4.);
        if r.bottom() > area.bottom() {
            break;
        }
        let act = Action::Film(FilmAction::PickerChapter(ci));
        let selected = ci == active_ch;
        let hot = ui.hovered(act);
        if selected || hot {
            fill(
                &mut ui.over,
                r,
                7.,
                if selected { RAISED } else { HOVER },
                0.95,
                0.,
            );
        }
        if selected {
            fill(&mut ui.over, r, 7., ACCENT, 0.14, 0.25);
        }
        ui.hit(r, act);

        let level = Level::ALL
            .get(ch.level)
            .copied()
            .unwrap_or(Level::Mathematics);
        ui.over
            .disc([r.x + 12., r.y + r.h * 0.5], 4., level.color(), 1., 0.55);
        let count_str = ch.shots.len().to_string();
        let cw = ui.text(
            &count_str,
            r.right() - 10.,
            r.y + 7.,
            12.,
            ink::DIM,
            Align::Right,
        );
        let label = format!("{}  {}", numeral(ch.level), level_title(level));
        let lw = (r.w - 34. - cw).max(40.);
        let ls = ui.shrink(&label, 13.5, lw);
        let l_fit = ui.fit(&label, ls, lw);
        ui.text(
            &l_fit,
            r.x + 24.,
            r.y + 6. + (13.5 - ls) * 0.5,
            ls,
            if selected || hot {
                ink::INK
            } else {
                ink::MUTED
            },
            Align::Left,
        );
    }

    // Column 2: Sections belonging to the selected chapter.
    let chapter_sections: Vec<(usize, &Section)> = snap
        .sections
        .iter()
        .enumerate()
        .filter(|(_, sec)| Some(sec.chapter) == active_level)
        .collect();
    let active_sec_idx = if chapter_sections
        .iter()
        .any(|(si, _)| *si == snap.section)
    {
        snap.section
    } else {
        chapter_sections.first().map_or(0, |(si, _)| *si)
    };
    let shelves = universe::shelves();
    let sec_count = chapter_sections.len().max(1);
    let sec_row_h = (list_h / sec_count as f32).clamp(24., 34.);
    let sec_font = (sec_row_h * 0.44).clamp(11.5, 13.5);
    for (row_i, (si, sec)) in chapter_sections.iter().enumerate() {
        let r = Rect::new(x2, list_y + row_i as f32 * sec_row_h, w2, sec_row_h - 3.);
        if r.bottom() > area.bottom() + 1. {
            break;
        }
        let act = Action::Film(FilmAction::PickerSection(*si));
        let selected = *si == active_sec_idx;
        let hot = ui.hovered(act);
        if selected || hot {
            fill(
                &mut ui.over,
                r,
                7.,
                if selected { RAISED } else { HOVER },
                0.95,
                0.,
            );
        }
        if selected {
            fill(&mut ui.over, r, 7., ACCENT, 0.14, 0.25);
        }
        ui.hit(r, act);

        let count_str = sec.shots.len().to_string();
        let cw = ui.text(
            &count_str,
            r.right() - 10.,
            r.y + (r.h - sec_font * 1.35) * 0.5,
            (sec_font - 1.).max(10.5),
            ink::DIM,
            Align::Right,
        );
        let base_name = shelves
            .get(sec.shelf)
            .map(|(_, n)| cap_first(n))
            .unwrap_or_default();
        let label = if sec.continued {
            format!("{base_name} (continued)")
        } else {
            base_name
        };
        let lw = (r.w - 22. - cw).max(40.);
        let ls = ui.shrink(&label, sec_font, lw);
        let l_fit = ui.fit(&label, ls, lw);
        ui.text(
            &l_fit,
            r.x + 10.,
            r.y + (r.h - ls * 1.4) * 0.5,
            ls,
            if selected || hot {
                ink::INK
            } else {
                ink::MUTED
            },
            Align::Left,
        );
    }

    // Column 3: Lenses in the selected section.
    let sec_shots: &[Shot] = snap
        .sections
        .get(active_sec_idx)
        .and_then(|s| snap.shots.get(s.shots.clone()))
        .unwrap_or(&[]);
    let total = sec_shots.len();
    let room = (list_h / LENS_ROW_H).floor().max(1.) as usize;
    let sel = snap.sel.min(total.saturating_sub(1));
    let scroll = snap.scroll.min(total.saturating_sub(room));
    if let Some(m) = ui.app.movie_mut() {
        m.picker.scroll = scroll;
    }

    for (k, shot) in sec_shots.iter().enumerate().skip(scroll).take(room) {
        let Some(lens) = ui.app.lenses.get(shot.lens).copied() else {
            continue;
        };
        let row_i = k - scroll;
        let row_r = Rect::new(x3, list_y + row_i as f32 * LENS_ROW_H, w3, LENS_ROW_H - 3.);
        let exp_r = Rect::new(row_r.right() - 30., row_r.y + 3., 26., row_r.h - 6.);
        let play_r = Rect::new(row_r.x, row_r.y, (exp_r.x - row_r.x - 6.).max(60.), row_r.h);
        let play_act = Action::Film(FilmAction::PickerPlayLens(shot.lens));
        let is_current = snap.current_lens == Some(shot.lens);
        let lit = k == sel;
        let hot = ui.hovered(play_act);
        if lit || hot || is_current {
            fill(
                &mut ui.over,
                row_r,
                7.,
                if lit { RAISED } else { HOVER },
                if is_current && !lit && !hot { 0.55 } else { 0.95 },
                0.,
            );
        }
        if is_current {
            ui.over.rect(
                [row_r.x, row_r.y + 5.],
                [row_r.x + 3., row_r.bottom() - 5.],
                1.5,
                lens.level.color(),
                0.95,
                0.4,
            );
        } else if lit {
            fill(&mut ui.over, row_r, 7., ACCENT, 0.12, 0.25);
        }
        ui.hit(play_r, play_act);

        let badge_left = draw_badges(
            ui,
            exp_r.x - 8.,
            row_r.y + 7.,
            shot.has_solid,
            lens.formula.is_some(),
            !lens.switches.is_empty(),
            ui.app.assembled.contains(lens.key),
        );

        let raw = short_title(lens.title);
        let label = if shot.linked {
            format!("↳ {raw}")
        } else {
            raw.to_owned()
        };
        let text_x = row_r.x + 10.;
        let lw = (badge_left - text_x - 8.).max(50.);
        let ls = ui.shrink(&label, 13.5, lw);
        let l_fit = ui.fit(&label, ls, lw);
        ui.text(
            &l_fit,
            text_x,
            row_r.y + (row_r.h - ls * 1.4) * 0.5,
            ls,
            if lit || hot || is_current {
                ink::INK
            } else {
                ink::MUTED
            },
            Align::Left,
        );

        over_button(
            ui,
            exp_r,
            "E",
            Action::Film(FilmAction::PickerExploreLens(shot.lens)),
            false,
            11.5,
        );
    }

    let range_note = (room < total).then(|| format!("{}–{} of {total}", scroll + 1, (scroll + room).min(total)));
    draw_footer(
        ui,
        modal,
        "Click or Enter to watch · E explores live · 3D / Σ / ⊘ / ★ · Esc closes",
        range_note.as_deref(),
    );
}

/// Draw compact right-aligned metadata badges leftward from `right_x`; returns the leftmost x used.
fn draw_badges(
    ui: &mut Ui,
    right_x: f32,
    y: f32,
    has_solid: bool,
    has_formula: bool,
    has_switches: bool,
    assembled: bool,
) -> f32 {
    let mut x = right_x;
    let mut put_badge = |ui: &mut Ui, tag: &str, col: Rgb| {
        let tw = ui.width(tag, 11.5);
        x -= tw;
        ui.bold(tag, x, y, 11.5, col, Align::Left);
        x -= 7.;
    };
    if assembled {
        put_badge(ui, "★", GOOD);
    }
    if has_switches {
        put_badge(ui, "⊘", ink::WARM);
    }
    if has_formula {
        put_badge(ui, "Σ", ink::MUTED);
    }
    if has_solid {
        put_badge(ui, "3D", ACCENT);
    }
    x
}

fn draw_footer(ui: &mut Ui, modal: Rect, hint: &str, right_note: Option<&str>) {
    let fy = modal.bottom() - 22.;
    let mut max_w = modal.w - 32.;
    if let Some(note) = right_note {
        let nw = ui.text(note, modal.right() - 16., fy, 11.5, ink::DIM, Align::Right);
        max_w -= nw + 12.;
    }
    let hs = ui.shrink(hint, 11.5, max_w.max(80.));
    let h_fit = ui.fit(hint, hs, max_w.max(80.));
    ui.text(&h_fit, modal.x + 16., fy, hs, ink::DIM, Align::Left);
}
