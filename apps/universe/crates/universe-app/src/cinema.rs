//! Full-bleed cinema stage, lower-third title & honest live law/beat pill,
//! auto-hiding top & bottom transport chrome, chaptered scrubber, end card, and key help.
//!
//! Zero `crate::say` calls occur here so Movie Mode never spawns background `Work::start` tasks.

use crate::Action;
use crate::film::{Beat, BeatKind, Cue, FilmAction, ReelKind};
use crate::text::Align;
use crate::view::{
    ACCENT, BAD, GOOD, HOVER, INK_LINEAR, LINE, PANEL, RAISED, Ui, fill, picture, short_title,
};
use gpu::Rect;
use universe::{Lens, Level, Rgb, ink};

const TOP_BAR_H: f32 = 48.;
const BOTTOM_BAR_H: f32 = 86.;
const GLASS: Rgb = [0.022, 0.032, 0.064];
const NUMERALS: [&str; 6] = ["I", "II", "III", "IV", "V", "VI"];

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

fn format_speed(speed: f32) -> String {
    if (speed - 0.5).abs() < 0.05 {
        "0.5×".to_owned()
    } else if (speed - 1.0).abs() < 0.05 {
        "1×".to_owned()
    } else if (speed - 1.5).abs() < 0.05 {
        "1.5×".to_owned()
    } else if (speed - 2.0).abs() < 0.05 {
        "2×".to_owned()
    } else {
        format!("{speed:.1}×")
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

/// Overlay button rendered into `ui.over` so it sits above 2D stages and 3D raymarched scenes.
fn over_button(ui: &mut Ui, r: Rect, label: &str, a: Action, lit: bool, size: f32) {
    let hot = ui.hovered(a);
    let bg = if hot { HOVER } else { RAISED };
    fill(&mut ui.over, r, 7., bg, 0.90, 0.);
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

struct MovieSnap {
    reel_kind: ReelKind,
    reel_len: usize,
    displayed_cue: Cue,
    cue: Cue,
    beats: Vec<Beat>,
    beat_elapsed: f32,
    speed: f32,
    hold: bool,
    is_playing: bool,
    is_ended: bool,
    chrome_visible: bool,
    picker_open: bool,
    help: bool,
    pending: bool,
    scrubbing: bool,
    banner: Option<(String, f32)>,
    shot_has_solid: bool,
    shot_chapter: usize,
    shot_lens: usize,
    section_shelf: Option<usize>,
    chapters: Vec<(usize, usize, usize)>,
    section_starts: Vec<usize>,
}

fn snapshot(ui: &Ui) -> Option<MovieSnap> {
    let m = ui.app.movie()?;
    let displayed_cue = m.displayed_cue();
    let shot = m.reel.shot(displayed_cue.shot);
    let sec = m.reel.section_of(displayed_cue.shot);
    let chapters = m
        .reel
        .chapters
        .iter()
        .map(|c| (c.level, c.shots.start, c.shots.end))
        .collect();
    let section_starts = m
        .reel
        .sections
        .iter()
        .map(|s| s.shots.start)
        .filter(|&start| start > 0)
        .collect();
    Some(MovieSnap {
        reel_kind: m.reel.kind,
        reel_len: m.reel.len(),
        displayed_cue,
        cue: m.cue,
        beats: m.beats.clone(),
        beat_elapsed: m.beat_elapsed,
        speed: m.speed,
        hold: m.hold,
        is_playing: m.is_playing(),
        is_ended: m.is_ended(),
        chrome_visible: m.chrome_visible(),
        picker_open: m.picker.open,
        help: m.help,
        pending: m.pending.is_some(),
        scrubbing: m.scrubbing,
        banner: m.banner.clone(),
        shot_has_solid: shot.is_some_and(|s| s.has_solid),
        shot_chapter: shot.map_or(0, |s| s.chapter),
        shot_lens: shot.map_or(0, |s| s.lens),
        section_shelf: sec.map(|s| s.shelf),
        chapters,
        section_starts,
    })
}

pub(crate) fn draw(ui: &mut Ui) {
    let [w, h] = ui.app.size;
    let frame = Rect::new(0., 0., w, h);
    let Some(snap) = snapshot(ui) else {
        return;
    };

    // Draw the live World full-bleed first.
    let (rows, live_lens) = if let Some(world) = ui.app.world.take() {
        let is_solid = ui.app.view3d && world.model.solid().is_some();
        let is_board = world.path.is_empty() && world.model.algebra().is_some() && !is_solid;
        let stage_r = if is_solid {
            frame
        } else if is_board {
            // Keep algebra boards cleanly framed between the top bar and lower-third safe zone.
            Rect::new(
                16.,
                TOP_BAR_H + 8.,
                (w - 32.).max(320.),
                (h - TOP_BAR_H - BOTTOM_BAR_H - 108.).max(160.),
            )
        } else {
            let fw = w.min(h * 1.6);
            let fh = fw / 1.6;
            Rect::new((w - fw) * 0.5, (h - fh) * 0.5, fw, fh)
        };
        picture(ui, &world, stage_r, frame, &[], false);
        ui.app.stage_rect = if ui.solid.is_some() { frame } else { stage_r };
        ui.app.frame_rect = frame;
        let rows = world.rows();
        let live_lens = Some(world.lens);
        ui.app.world = Some(world);
        (rows, live_lens)
    } else {
        ui.app.stage_rect = frame;
        ui.app.frame_rect = frame;
        ((0, 0, 0), None)
    };

    // While the Section Picker modal is open, suppress cinema HUD & hits so picker owns the layer.
    if snap.picker_open {
        if let Some(m) = ui.app.movie_mut() {
            m.scrub_rect = None;
        }
        return;
    }

    // Register StageClick BEFORE chrome hits so chrome wins when visible and hidden chrome adds
    // zero extra hit rects.
    ui.hit(frame, Action::Film(FilmAction::StageClick));

    let display_lens = ui
        .app
        .lenses
        .get(snap.shot_lens)
        .copied()
        .or(live_lens);

    // Lower-third title & honest live law/beat corner pill (hidden during the centered end card).
    if !snap.is_ended
        && let Some(lens) = display_lens
    {
        draw_lower_third(ui, &snap, lens, rows, w, h);
    }

    // Transient opening/resume banner.
    if !snap.is_ended
        && !snap.help
        && let Some((ref text, rem)) = snap.banner
        && rem > 0.
    {
        draw_banner(ui, text, rem, snap.chrome_visible, w);
    }

    // End card over dimmed last frame (drawn before chrome so chrome stays crisp on top).
    if snap.is_ended {
        draw_end_card(ui, &snap, w, h);
    }

    // Auto-hiding chrome: top bar + bottom transport bar with chaptered scrubber.
    let mut scrub_rect = None;
    if snap.chrome_visible {
        draw_top_bar(ui, &snap, display_lens, w);
        scrub_rect = Some(draw_bottom_bar(ui, &snap, w, h));
    }
    if let Some(m) = ui.app.movie_mut() {
        m.scrub_rect = scrub_rect;
    }

    // Key help overlay.
    if snap.help {
        draw_help(ui, w, h);
    }
}

fn section_label(shelf: Option<usize>, level: Level) -> String {
    let shelves = universe::shelves();
    let Some(name) = shelf.and_then(|s| shelves.get(s)).map(|(_, n)| *n) else {
        return String::new();
    };
    if name.eq_ignore_ascii_case(level.name()) {
        return String::new();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn draw_lower_third(
    ui: &mut Ui,
    snap: &MovieSnap,
    lens: &'static Lens,
    rows: (usize, usize, usize),
    w: f32,
    h: f32,
) {
    let bottom_anchor = if snap.chrome_visible {
        h - BOTTOM_BAR_H - 12.
    } else {
        h - 22.
    };
    let level_col = lens.level.color();
    let num = numeral(snap.shot_chapter);
    let sec_name = section_label(snap.section_shelf, lens.level);
    let mut eyebrow = if sec_name.is_empty() {
        format!("{num} · {}", level_title(lens.level))
    } else {
        format!("{num} · {} · {sec_name}", level_title(lens.level))
    };
    if snap.pending {
        eyebrow.push_str(" · seeking…");
    }

    // Left lower-third card: sized cleanly to content up to half the viewport.
    let max_left_w = (w * 0.48).clamp(140., 540.);
    let title_nat = ui.app.words.width(lens.title, 28., true);
    let eye_nat = ui.app.words.width(&eyebrow, 13., true);
    let left_lo = 240f32.min(max_left_w);
    let left_w = (title_nat.max(eye_nat) + 36.).clamp(left_lo, max_left_w);
    let left_h = 72.;
    let left_r = Rect::new(20., bottom_anchor - left_h, left_w, left_h);
    fill(&mut ui.over, left_r, 10., GLASS, 0.80, 0.);
    ui.over.rect(
        [left_r.x, left_r.y + 8.],
        [left_r.x + 3.5, left_r.bottom() - 8.],
        2.,
        level_col,
        0.95,
        0.4,
    );

    let inner_left_w = left_w - 28.;
    let eye_s = ui.shrink_bold(&eyebrow, 13., inner_left_w);
    let eye_fit = ui.fit(&eyebrow, eye_s, inner_left_w);
    ui.bold(
        &eye_fit,
        left_r.x + 14.,
        left_r.y + 10.,
        eye_s,
        level_col,
        Align::Left,
    );

    let mut title_s = ui.shrink_bold(lens.title, 28., inner_left_w);
    let measured = ui.app.words.width(lens.title, title_s, true);
    if measured > inner_left_w && measured > 0. {
        title_s = (title_s * 0.98 * inner_left_w / measured).max(15.);
    }
    let title_fit = ui.fit(lens.title, title_s, inner_left_w);
    ui.bold(
        &title_fit,
        left_r.x + 14.,
        left_r.y + 30. + (28. - title_s) * 0.4,
        title_s,
        ink::INK,
        Align::Left,
    );

    // Right lower-third corner pill: pinned equation + honest live row health + beat caption.
    let max_right_w = (w - 20. - left_r.right() - 16.).clamp(140., 460.);
    let (caption, caption_col) = beat_caption(snap, lens, rows);
    let hold_w = if snap.hold { 54. } else { 0. };
    let show_dots = !snap.pending && rows.0 > 0;
    let dots_w = if !show_dots {
        0.
    } else if rows.0 <= 8 {
        rows.0 as f32 * 10. + 8.
    } else {
        ui.width(&format!("{}/{}", rows.1, rows.0), 12.) + 12.
    };
    let cap_nat = ui.width(&caption, 13.);
    let status_need = 28. + dots_w + cap_nat + hold_w;

    let eq_entry = lens
        .formula
        .and_then(|key| ui.app.pack.formula_index(key).map(|(i, f)| (i, f.equation.clone())));
    let pill_w = if eq_entry.is_some() {
        let lo = 240f32.min(max_right_w);
        status_need.max(280.).clamp(lo, max_right_w)
    } else {
        let lo = 180f32.min(max_right_w);
        status_need.clamp(lo, max_right_w)
    };
    let pill_x = w - 20. - pill_w;
    let beat_y = bottom_anchor - 26.;

    let pill_top = if let Some((eq_idx, ref eq)) = eq_entry {
        let eq_y = beat_y - 46.;
        ui.app.words.equation(
            eq_idx,
            eq,
            [pill_x + 14., eq_y],
            13.,
            (pill_w - 28.).max(120.),
            INK_LINEAR,
        );
        eq_y - 8.
    } else {
        bottom_anchor - 38.
    };

    let right_r = Rect::new(pill_x, pill_top, pill_w, bottom_anchor - pill_top);
    fill(&mut ui.over, right_r, 10., GLASS, 0.80, 0.);
    outline(ui, right_r, LINE, 0.55);

    let mut cx = right_r.x + 14.;
    let dot_y = beat_y + 9.;
    if show_dots {
        if rows.0 <= 8 {
            for k in 0..rows.0 {
                let at = [cx + k as f32 * 10. + 3.5, dot_y];
                if k < rows.1 {
                    ui.over.disc(at, 3.2, GOOD, 0.95, 0.45);
                } else if k < rows.2 {
                    ui.over.disc(at, 3.2, ink::GOLD, 0.95, 0.35);
                } else {
                    ui.over.ring(at, 3.2, 1.3, BAD, 0.95, 0.35);
                }
            }
            cx += rows.0 as f32 * 10. + 8.;
        } else {
            let ratio = format!("{}/{}", rows.1, rows.0);
            let col = if rows.1 == rows.0 { GOOD } else { BAD };
            cx += ui.bold(&ratio, cx, beat_y + 1., 12., col, Align::Left) + 10.;
        }
    }

    let cap_avail = (right_r.right() - 12. - hold_w - cx).max(60.);
    let cap_s = ui.shrink(&caption, 13., cap_avail);
    let cap_fit = ui.fit(&caption, cap_s, cap_avail);
    ui.text(
        &cap_fit,
        cx,
        beat_y + (13. - cap_s) * 0.5,
        cap_s,
        caption_col,
        Align::Left,
    );

    if snap.hold {
        let hr = Rect::new(right_r.right() - 52., beat_y - 1., 42., 20.);
        fill(&mut ui.over, hr, 5., ink::GOLD, 0.22, 0.2);
        outline(ui, hr, ink::GOLD, 0.65);
        ui.bold(
            "HOLD",
            hr.x + hr.w * 0.5,
            hr.y + 3.,
            10.5,
            ink::GOLD,
            Align::Middle,
        );
    }
}

fn beat_caption(
    snap: &MovieSnap,
    lens: &'static Lens,
    rows: (usize, usize, usize),
) -> (String, Rgb) {
    if snap.pending {
        return ("Seeking…".to_owned(), ink::MUTED);
    }
    let kind = snap
        .beats
        .get(snap.cue.beat)
        .map_or(BeatKind::Run, |b| b.kind);
    match kind {
        BeatKind::Run => {
            let parents: Vec<&str> = lens
                .built_from
                .iter()
                .filter(|k| !universe::gate::HELPERS.contains(k))
                .filter_map(|k| universe::lens(k).map(|l| short_title(l.title)))
                .take(2)
                .collect();
            if parents.is_empty() {
                ("Running whole".to_owned(), ink::MUTED)
            } else {
                (format!("Built from: {}", parents.join(", ")), ink::MUTED)
            }
        }
        BeatKind::Formula(_) => {
            let total_f = snap
                .beats
                .iter()
                .filter(|b| matches!(b.kind, BeatKind::Formula(_)))
                .count()
                .max(1);
            let ord_f = snap
                .beats
                .iter()
                .take(snap.cue.beat + 1)
                .filter(|b| matches!(b.kind, BeatKind::Formula(_)))
                .count()
                .max(1);
            (format!("Formula {ord_f} / {total_f}"), ACCENT)
        }
        BeatKind::Away(sw) => {
            let name = lens.switches.get(sw).map_or("ingredient", |s| s.name);
            if rows.0 > 0 && rows.1 < rows.0 {
                (format!("Without {name} — law breaks"), BAD)
            } else {
                (format!("Without {name}"), ink::GOLD)
            }
        }
        BeatKind::Back(sw) => {
            let name = lens.switches.get(sw).map_or("ingredient", |s| s.name);
            if rows.0 > 0 && rows.1 == rows.0 {
                (format!("{name} restored — law holds"), GOOD)
            } else {
                (format!("{name} restored"), ink::INK)
            }
        }
    }
}

fn draw_banner(ui: &mut Ui, text: &str, rem: f32, chrome_visible: bool, w: f32) {
    let alpha = (rem / 0.8).clamp(0., 1.);
    let y = if chrome_visible { TOP_BAR_H + 12. } else { 20. };
    let max_w = (w - 80.).max(180.);
    let s = ui.shrink(text, 13., max_w - 28.);
    let fit = ui.fit(text, s, max_w - 28.);
    let bw = (ui.width(&fit, s) + 28.).min(max_w);
    let r = Rect::new((w - bw) * 0.5, y, bw, 30.);
    fill(&mut ui.over, r, 15., GLASS, 0.84 * alpha, 0.);
    outline(ui, r, ACCENT, 0.45 * alpha);
    let col = ink::mix(GLASS, ink::INK, alpha);
    ui.text(&fit, w * 0.5, r.y + 7., s, col, Align::Middle);
}

fn draw_top_bar(ui: &mut Ui, snap: &MovieSnap, display_lens: Option<&'static Lens>, w: f32) {
    ui.over
        .rect([0., 0.], [w, TOP_BAR_H], 0., GLASS, 0.84, 0.);
    ui.over
        .line([0., TOP_BAR_H], [w, TOP_BAR_H], 0.5, LINE, 0.7, 0.);

    let by = 9.;
    let bh = 30.;

    // Lay out top-right cluster first (right-to-left) so the left breadcrumb never overlaps it.
    let mut rx = w - 16.;
    let push_right = |ui: &mut Ui, rx: &mut f32, label: &str, a: FilmAction, lit: bool| {
        let bw = (ui.width(label, 12.5) + 20.).max(30.);
        *rx -= bw;
        over_button(ui, Rect::new(*rx, by, bw, bh), label, Action::Film(a), lit, 12.5);
        *rx -= 6.;
    };

    push_right(ui, &mut rx, "?", FilmAction::ToggleHelp, snap.help);
    push_right(ui, &mut rx, "Fullscreen (F)", FilmAction::ToggleFullscreen, false);
    let muted = ui.app.sound.muted;
    push_right(
        ui,
        &mut rx,
        if muted { "Muted (M)" } else { "Mute (M)" },
        FilmAction::ToggleMute,
        muted,
    );
    if snap.shot_has_solid {
        let view3d = ui.app.view3d;
        push_right(
            ui,
            &mut rx,
            if view3d { "3D (V)" } else { "2D (V)" },
            FilmAction::ToggleView3d,
            view3d,
        );
    }
    push_right(ui, &mut rx, "Explore (E)", FilmAction::Explore, false);
    push_right(
        ui,
        &mut rx,
        "Sections (C)",
        FilmAction::TogglePicker,
        snap.picker_open,
    );

    // Top-left: Reel quick-switcher pills + clickable chapter/section breadcrumb pill.
    let mut lx = 16.;
    let reel_pills: [(ReelKind, &str); 3] = [
        (ReelKind::GrandTour, "Grand Tour"),
        (ReelKind::Full, "Full"),
        (ReelKind::Solid3D, "3D"),
    ];
    for (kind, label) in reel_pills {
        let bw = ui.width(label, 12.5) + 18.;
        over_button(
            ui,
            Rect::new(lx, by, bw, bh),
            label,
            Action::Film(FilmAction::SetReel(kind)),
            snap.reel_kind == kind,
            12.5,
        );
        lx += bw + 6.;
    }

    lx += 4.;
    let crumb_max = (rx - lx - 8.).max(72.);
    if let Some(lens) = display_lens {
        let num = numeral(snap.shot_chapter);
        let sec = section_label(snap.section_shelf, lens.level);
        let place = if sec.is_empty() {
            level_title(lens.level).to_owned()
        } else {
            sec
        };
        let crumb = format!(
            "{num} · {place} · {}/{} ▾",
            snap.displayed_cue.shot + 1,
            snap.reel_len.max(1)
        );
        let bw = (ui.width(&crumb, 12.5) + 22.).min(crumb_max);
        over_button(
            ui,
            Rect::new(lx, by, bw, bh),
            &crumb,
            Action::Film(FilmAction::TogglePicker),
            false,
            12.5,
        );
    }
}

fn draw_bottom_bar(ui: &mut Ui, snap: &MovieSnap, w: f32, h: f32) -> Rect {
    let top = h - BOTTOM_BAR_H;
    ui.over.rect([0., top], [w, h], 0., GLASS, 0.86, 0.);
    ui.over.line([0., top], [w, top], 0.5, LINE, 0.7, 0.);

    // Row 1: Global chaptered scrubber.
    let scrub_r = Rect::new(20., top + 8., (w - 40.).max(120.), 20.);
    ui.hit(scrub_r, Action::Film(FilmAction::Scrub));

    let n_shots = snap.reel_len.max(1);
    let total_dur: f32 = snap.beats.iter().map(|b| b.duration.max(0.1)).sum();
    let shot_frac = if snap.pending {
        0.5
    } else if snap.is_ended {
        1.0
    } else if total_dur > 0. {
        let before: f32 = snap
            .beats
            .iter()
            .take(snap.cue.beat)
            .map(|b| b.duration.max(0.1))
            .sum();
        let cur_dur = snap
            .beats
            .get(snap.cue.beat)
            .map_or(0., |b| b.duration.max(0.1));
        ((before + snap.beat_elapsed.clamp(0., cur_dur)) / total_dur).clamp(0., 1.)
    } else {
        0.
    };
    let prog = ((snap.displayed_cue.shot as f32 + shot_frac) / n_shots as f32).clamp(0., 1.);
    let play_x = scrub_r.x + scrub_r.w * prog;
    let ty = scrub_r.y + 10.;

    for &(lvl, start, end) in &snap.chapters {
        let x0 = scrub_r.x + scrub_r.w * (start as f32 / n_shots as f32);
        let x1 = scrub_r.x + scrub_r.w * (end as f32 / n_shots as f32);
        let col = Level::ALL
            .get(lvl)
            .copied()
            .unwrap_or(Level::Mathematics)
            .color();
        let right = (x1 - 1.).max(x0 + 2.);
        ui.over
            .rect([x0 + 1., ty - 2.], [right, ty + 2.], 2., col, 0.30, 0.);
        if play_x > x0 + 1. {
            let fill_x = play_x.min(right).max(x0 + 1.5);
            ui.over
                .rect([x0 + 1., ty - 2.5], [fill_x, ty + 2.5], 2., col, 0.95, 0.45);
        }
    }
    for &start in &snap.section_starts {
        let sx = scrub_r.x + scrub_r.w * (start as f32 / n_shots as f32);
        ui.over
            .line([sx, ty - 4.5], [sx, ty + 4.5], 0.8, GLASS, 0.95, 0.);
    }
    let scrub_hot = snap.scrubbing || ui.hovered(Action::Film(FilmAction::Scrub));
    let head_r = if scrub_hot { 6.5 } else { 5. };
    ui.over.disc([play_x, ty], head_r, ink::INK, 1., 0.8);

    // Zero-allocation hover tooltip over scrubber (metadata lookup only).
    if !snap.help && !snap.is_ended {
        let hover_meta = ui.app.cursor.and_then(|[cx, cy]| {
            if !(scrub_r.contains((cx, cy)) || snap.scrubbing) {
                return None;
            }
            let frac = ((cx - scrub_r.x) / scrub_r.w.max(1.)).clamp(0., 0.9999);
            let idx = ((frac * n_shots as f32) as usize).min(n_shots.saturating_sub(1));
            let m = ui.app.movie()?;
            let shot = m.reel.shot(idx)?;
            let sec = m.reel.section_of(idx);
            let lens = ui.app.lenses.get(shot.lens).copied()?;
            Some((
                cx,
                shot.chapter,
                sec.map(|s| s.shelf),
                shot.has_solid,
                lens,
            ))
        });
        if let Some((cx, ch, shelf, has_solid, lens)) = hover_meta {
            let num = numeral(ch);
            let sec = section_label(shelf, lens.level);
            let mut tip = if sec.is_empty() {
                format!("{num} · {}", short_title(lens.title))
            } else {
                format!("{num} · {sec} · {}", short_title(lens.title))
            };
            if has_solid {
                tip.push_str(" · 3D");
            }
            if lens.formula.is_some() {
                tip.push_str(" · Σ");
            }
            let tip_max = (w - 40.).min(420.);
            let ts = ui.shrink(&tip, 12., tip_max - 20.);
            let tip_fit = ui.fit(&tip, ts, tip_max - 20.);
            let tip_w = (ui.width(&tip_fit, ts) + 20.).min(tip_max);
            let tip_x = (cx - tip_w * 0.5).clamp(20., (w - 20. - tip_w).max(20.));
            // Position cleanly above the lower-third cards so tooltip text never collides.
            let tip_y = top - 124.;
            let tip_r = Rect::new(tip_x, tip_y, tip_w, 26.);
            ui.over.line([cx, ty - 7.], [cx, ty + 7.], 0.8, ink::INK, 0.7, 0.);
            fill(&mut ui.over, tip_r, 6., PANEL, 0.95, 0.);
            outline(ui, tip_r, lens.level.color(), 0.75);
            ui.text(
                &tip_fit,
                tip_r.x + tip_r.w * 0.5,
                tip_r.y + 5.,
                ts,
                ink::INK,
                Align::Middle,
            );
        }
    }

    // Row 2: Transport controls on the left + current-lens beat pills on the right.
    let ry = top + 38.;
    let rh = 32.;
    let mut lx = 20.;
    let step_btns: [(&str, f32, FilmAction, bool); 5] = [
        ("|◀", 36., FilmAction::PrevSection, false),
        ("◀", 32., FilmAction::PrevShot, false),
        (
            if snap.is_playing { "||" } else { "▶" },
            38.,
            FilmAction::TogglePlay,
            snap.is_playing,
        ),
        ("▶", 32., FilmAction::NextShot, false),
        ("▶|", 36., FilmAction::NextSection, false),
    ];
    for (label, bw, act, lit) in step_btns {
        over_button(ui, Rect::new(lx, ry, bw, rh), label, Action::Film(act), lit, 14.);
        lx += bw + 4.;
    }

    lx += 4.;
    let spd = format_speed(snap.speed);
    let spd_w = (ui.width(&spd, 12.5) + 18.).max(44.);
    over_button(
        ui,
        Rect::new(lx, ry, spd_w, rh),
        &spd,
        Action::Film(FilmAction::CycleSpeed),
        (snap.speed - 1.0).abs() > 0.05,
        12.5,
    );
    lx += spd_w + 6.;

    let hold_label = "Hold (L)";
    let hold_w = ui.width(hold_label, 12.5) + 18.;
    over_button(
        ui,
        Rect::new(lx, ry, hold_w, rh),
        hold_label,
        Action::Film(FilmAction::ToggleHold),
        snap.hold,
        12.5,
    );
    lx += hold_w + 12.;

    let counter = format!("{} / {}", snap.displayed_cue.shot + 1, n_shots);
    let cw = ui.text(&counter, lx, ry + 7., 13., ink::MUTED, Align::Left);
    let beats_left_bound = lx + cw + 14.;

    // Beat pills on the right of Row 2.
    draw_beat_pills(ui, snap, beats_left_bound, w - 20., ry, rh);

    scrub_r
}

fn draw_beat_pills(ui: &mut Ui, snap: &MovieSnap, min_x: f32, right_x: f32, y: f32, h: f32) {
    let avail = (right_x - min_x).max(0.);
    if snap.pending || avail < 60. || snap.beats.is_empty() {
        return;
    }
    let formula_total = snap
        .beats
        .iter()
        .filter(|b| matches!(b.kind, BeatKind::Formula(_)))
        .count();

    // Build individual pill specs: (label, target_beat_idx, active, progress).
    let mut pills: Vec<(String, usize, bool, f32)> = Vec::new();
    let mut f_ord = 0usize;
    for (i, b) in snap.beats.iter().enumerate() {
        let label = match b.kind {
            BeatKind::Run => "Run".to_owned(),
            BeatKind::Formula(_) => {
                f_ord += 1;
                if formula_total > 1 {
                    format!("F{f_ord}")
                } else {
                    "Formula".to_owned()
                }
            }
            BeatKind::Away(_) => "Without".to_owned(),
            BeatKind::Back(_) => "Restored".to_owned(),
        };
        let active = !snap.pending && i == snap.cue.beat;
        let prog = if active && b.duration > 0. {
            (snap.beat_elapsed / b.duration).clamp(0., 1.)
        } else {
            0.
        };
        pills.push((label, i, active, prog));
    }

    let measure = |ui: &mut Ui, items: &[(String, usize, bool, f32)]| -> f32 {
        let sum: f32 = items
            .iter()
            .map(|(l, _, _, _)| ui.width(l, 12.) + 18. + 5.)
            .sum();
        (sum - 5.).max(0.)
    };

    // Collapse multiple Formula pills into one summary pill when individual pills overflow.
    if measure(ui, &pills) > avail && formula_total > 1 {
        let mut collapsed: Vec<(String, usize, bool, f32)> = Vec::new();
        let mut seen_formula = false;
        for (i, b) in snap.beats.iter().enumerate() {
            if matches!(b.kind, BeatKind::Formula(_)) {
                if !seen_formula {
                    seen_formula = true;
                    let active_f = !snap.pending
                        && snap
                            .beats
                            .get(snap.cue.beat)
                            .is_some_and(|cb| matches!(cb.kind, BeatKind::Formula(_)));
                    let k = snap
                        .beats
                        .iter()
                        .take(snap.cue.beat + 1)
                        .filter(|x| matches!(x.kind, BeatKind::Formula(_)))
                        .count()
                        .max(1);
                    let label = if active_f {
                        format!("Formulas {k}/{formula_total}")
                    } else {
                        format!("Formulas ({formula_total})")
                    };
                    let target = if active_f {
                        snap.beats
                            .get(snap.cue.beat + 1)
                            .filter(|x| matches!(x.kind, BeatKind::Formula(_)))
                            .map_or(i, |_| snap.cue.beat + 1)
                    } else {
                        i
                    };
                    let prog = if active_f {
                        k as f32 / formula_total as f32
                    } else {
                        0.
                    };
                    collapsed.push((label, target, active_f, prog));
                }
            } else {
                let active = !snap.pending && i == snap.cue.beat;
                let prog = if active && b.duration > 0. {
                    (snap.beat_elapsed / b.duration).clamp(0., 1.)
                } else {
                    0.
                };
                collapsed.push((b.kind.pill_label().to_owned(), i, active, prog));
            }
        }
        pills = collapsed;
    }

    let total_w = measure(ui, &pills);
    let mut x = (right_x - total_w).max(min_x);
    for (label, target, active, prog) in pills {
        let bw = ui.width(&label, 12.) + 18.;
        if x + bw > right_x + 1. {
            break;
        }
        let r = Rect::new(x, y + 2., bw, h - 4.);
        over_button(
            ui,
            r,
            &label,
            Action::Film(FilmAction::SeekBeat(target)),
            active,
            12.,
        );
        if active && prog > 0.01 {
            ui.over.rect(
                [r.x + 3., r.bottom() - 2.5],
                [r.x + 3. + (r.w - 6.) * prog, r.bottom() - 0.5],
                1.,
                ACCENT,
                0.9,
                0.4,
            );
        }
        x += bw + 5.;
    }
}

fn draw_end_card(ui: &mut Ui, snap: &MovieSnap, w: f32, h: f32) {
    ui.over
        .rect([0., 0.], [w, h], 0., [0.01, 0.015, 0.03], 0.60, 0.);
    let cw = 440f32.min(w - 40.);
    let ch = 186.;
    let card = Rect::new((w - cw) * 0.5, (h - ch) * 0.5 - 16., cw, ch);
    fill(&mut ui.over, card, 14., PANEL, 0.95, 0.);
    outline(ui, card, LINE, 0.9);

    ui.bold(
        "END OF REEL",
        card.x + card.w * 0.5,
        card.y + 22.,
        11.5,
        ACCENT,
        Align::Middle,
    );
    let title = format!("End of {}", snap.reel_kind.label());
    let ts = ui.shrink_bold(&title, 24., cw - 36.);
    let title_fit = ui.fit(&title, ts, cw - 36.);
    ui.bold(
        &title_fit,
        card.x + card.w * 0.5,
        card.y + 44.,
        ts,
        ink::INK,
        Align::Middle,
    );
    let sub = format!("{} scenes · replay, jump to a section, or explore live", snap.reel_len);
    let ss = ui.shrink(&sub, 13., cw - 36.);
    let sub_fit = ui.fit(&sub, ss, cw - 36.);
    ui.text(
        &sub_fit,
        card.x + card.w * 0.5,
        card.y + 82.,
        ss,
        ink::MUTED,
        Align::Middle,
    );

    let btns: [(&str, FilmAction, bool); 3] = [
        ("Replay (Space)", FilmAction::Replay, true),
        ("Sections (C)", FilmAction::TogglePicker, false),
        ("Explore (E)", FilmAction::Explore, false),
    ];
    let gap = 10.;
    let widths: Vec<f32> = btns
        .iter()
        .map(|(l, _, _)| ui.width(l, 13.) + 24.)
        .collect();
    let sum_w: f32 = widths.iter().sum::<f32>() + gap * 2.;
    let mut bx = card.x + (card.w - sum_w) * 0.5;
    let by = card.bottom() - 54.;
    for ((label, act, lit), bw) in btns.into_iter().zip(widths) {
        over_button(ui, Rect::new(bx, by, bw, 36.), label, Action::Film(act), lit, 13.);
        bx += bw + gap;
    }
}

fn draw_help(ui: &mut Ui, w: f32, h: f32) {
    let cw = 560f32.min(w - 40.);
    let ch = 264.;
    let safe_top = TOP_BAR_H + 14.;
    let safe_bot = h - BOTTOM_BAR_H - 104.;
    let cy = (safe_top + (safe_bot - safe_top - ch) * 0.5).max(safe_top);
    let card = Rect::new((w - cw) * 0.5, cy, cw, ch);
    fill(&mut ui.over, card, 14., PANEL, 0.95, 0.);
    outline(ui, card, ACCENT, 0.55);
    // Absorb clicks on the help card body so they do not fall through to StageClick.
    ui.hit(card, Action::Stage);

    ui.bold(
        "Keyboard Shortcuts",
        card.x + 20.,
        card.y + 16.,
        16.,
        ink::INK,
        Align::Left,
    );
    over_button(
        ui,
        Rect::new(card.right() - 40., card.y + 12., 28., 26.),
        "×",
        Action::Film(FilmAction::ToggleHelp),
        false,
        15.,
    );
    ui.over.line(
        [card.x + 16., card.y + 46.],
        [card.right() - 16., card.y + 46.],
        0.5,
        LINE,
        0.7,
        0.,
    );

    let left_col: [(&str, &str); 6] = [
        ("Space", "Play / Pause"),
        ("← / →", "Previous / Next lens"),
        ("Shift+← / →", "Previous / Next beat"),
        ("PgUp / PgDn", "Previous / Next section"),
        ("1–6", "Jump to Act I–VI"),
        ("− / +", "Slower / Faster"),
    ];
    let right_col: [(&str, &str); 7] = [
        ("C  or  /", "Sections & Search"),
        ("L", "Hold current lens"),
        ("V", "Toggle 2D / 3D"),
        ("M", "Mute / Unmute"),
        ("F", "Fullscreen"),
        ("E", "Explore live workbench"),
        ("?", "Toggle shortcuts"),
    ];

    let col_w = (cw - 56.) * 0.5;
    let key_w = 104.;
    let draw_col = |ui: &mut Ui, x0: f32, rows: &[(&str, &str)]| {
        let mut y = card.y + 58.;
        for &(k, desc) in rows {
            ui.bold(k, x0, y, 12.5, ACCENT, Align::Left);
            let avail = (col_w - key_w).max(60.);
            let s = ui.shrink(desc, 12.5, avail);
            let d = ui.fit(desc, s, avail);
            ui.text(&d, x0 + key_w, y + (12.5 - s) * 0.5, s, ink::MUTED, Align::Left);
            y += 28.;
        }
    };
    draw_col(ui, card.x + 20., &left_col);
    draw_col(ui, card.x + 36. + col_w, &right_col);
}
