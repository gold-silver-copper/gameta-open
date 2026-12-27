//! Laws of self-writing pages: in-place token-diff rewrites, pinned phrases
//! and rule near the playing section, versioned note/grid/pulse lighting,
//! layout-rate and chrome guards, and photosensitivity compliance.

use crate::band::{Selection, Tune};
use crate::page::{Page, diff_versions};
use crate::read::Read;
use crate::view::{Row, View, ink};
use compose::vau::{GENRES, Piece, Version};
use gpu::{Paint, Shape};
use std::sync::Arc;
use tui::ratatui::Terminal;
use tui::ratatui::backend::TestBackend;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::style::{Color, Modifier};

fn living_page(number: u64) -> (Piece, Page) {
    let piece = compose::vau::living(number).unwrap_or_else(|e| panic!("living {number}: {e}"));
    let page = Page::of(
        Tune {
            genre: "living",
            number,
        },
        &piece,
    );
    (piece, page)
}

fn living_of_style(style: &str, from: u64) -> (u64, Piece, Page) {
    let number = (from..from + 200)
        .find(|&n| compose::vau::style("living", n).as_deref() == Some(style))
        .unwrap_or_else(|| panic!("no living song of kind `{style}` in {from}..{}", from + 200));
    let (piece, page) = living_page(number);
    (number, piece, page)
}

fn render_text(buf: &Buffer, area: Rect) -> Vec<String> {
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf.cell((x, y)).map_or(" ", |c| c.symbol()))
                .collect::<String>()
        })
        .collect()
}

fn to_rows(s: &str) -> Vec<Vec<char>> {
    s.lines().map(|l| l.chars().collect()).collect()
}

#[test]
fn token_diff_matches_by_token_never_by_letter() {
    // Distinct words sharing letters ('e', 'd') must never diff letter-by-letter.
    let old_r = to_rows("lifted");
    let new_r = to_rows("crowned");
    let d = diff_versions(
        &old_r,
        &Read::of(&old_r).class,
        &new_r,
        &Read::of(&new_r).class,
    );
    assert!(
        d.kept.is_empty(),
        "lifted->crowned must not share letters: {:?}",
        d.kept
    );
    assert_eq!(d.gone.len(), 6);
    assert_eq!(d.added.len(), 7);

    // Appending an edit to `(then ...)` keeps the whole prefix in place and slides `))` right.
    let old_rule = to_rows("(phrase rule (then (lifted 2) turned-round))");
    let new_rule = to_rows("(phrase rule (then (lifted 2) turned-round crowned))");
    let dr = diff_versions(
        &old_rule,
        &Read::of(&old_rule).class,
        &new_rule,
        &Read::of(&new_rule).class,
    );
    let added_text: String = dr.added.iter().map(|c| c.ch).collect();
    assert_eq!(added_text, "crowned");
    assert!(dr.gone.is_empty(), "nothing removed when appending edit");
    assert!(
        dr.kept.iter().any(|k| k.ch == ')' && k.new_col > k.old_col),
        "closing parens must slide right to make room"
    );

    // Paired same-length drum/pulse strings keep unchanged steps in place.
    let old_p = to_rows("(pulse \"X-----X---------\" (high way))");
    let new_p = to_rows("(pulse \"X--x--X---------\" (high way))");
    let dp = diff_versions(
        &old_p,
        &Read::of(&old_p).class,
        &new_p,
        &Read::of(&new_p).class,
    );
    let gone_s: String = dp.gone.iter().map(|c| c.ch).collect();
    let add_s: String = dp.added.iter().map(|c| c.ch).collect();
    assert_eq!(gone_s, "-");
    assert_eq!(add_s, "x");
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn in_place_rewrite_morphs_before_beat_and_finishes_on_from() {
    let (_, page) = living_page(81000);
    let page = Arc::new(page);
    let theme_idx = page
        .phrases
        .iter()
        .position(|p| p.name == "theme")
        .expect("living song has theme phrase");
    let theme = &page.phrases[theme_idx];
    assert!(theme.versions.len() >= 3, "theme rewrites multiple times");

    let target_v = theme
        .versions
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, v)| v.anim_end > v.anim_start + 0.05)
        .expect("theme has an animated rewrite")
        .0;
    let pv = &theme.versions[target_v];
    let prev = &theme.versions[target_v - 1];
    assert!(
        pv.anim_start < pv.from && pv.anim_end <= pv.from,
        "rewrite must begin before `from` and finish on or before `from`"
    );

    let mut view = View::new(Selection::Any, Arc::clone(&page));
    let mut term = Terminal::new(TestBackend::new(106, 36)).unwrap();

    // Before animation starts: previous version settled, no morph.
    view.bar = (pv.anim_start - 0.1).max(0.0);
    view.listen(0.0);
    let _ = term.draw(|fr| view.draw(fr)).unwrap();
    view.listen(0.0);
    let st_before = view.phrase_state(theme_idx as u32).unwrap();
    assert_eq!(st_before.ver, target_v - 1);
    assert!(st_before.morph.is_none());
    let old_first: String = prev.rows[0].iter().collect();
    let frame = term.draw(|fr| view.draw(fr)).unwrap();
    let joined_before = collapse_ws(&render_text(frame.buffer, frame.area).join(" "));
    let want_before = collapse_ws(&old_first);
    assert!(
        joined_before.contains(&want_before),
        "old theme text visible (unclipped, even when wrapped) before rewrite:\nwant: {want_before}\ngot: {joined_before}"
    );

    // Mid-morph: actively morphing in place.
    view.bar = (pv.anim_start + pv.anim_end) * 0.5;
    view.listen(0.0);
    let st_mid = view.phrase_state(theme_idx as u32).unwrap();
    assert_eq!(st_mid.ver, target_v);
    let t = st_mid.morph.expect("mid-rewrite must be morphing");
    assert!((0.1..0.9).contains(&t));
    let _ = term.draw(|fr| view.draw(fr)).unwrap();

    // Exactly on `v.from`: animation is finished and new version stands cleanly
    // with ZERO right-edge clipping and ZERO vertical overlap at rest.
    view.bar = pv.from;
    view.listen(0.0);
    let _ = term.draw(|fr| view.draw(fr)).unwrap();
    view.listen(0.0);
    let st_at = view.phrase_state(theme_idx as u32).unwrap();
    assert_eq!(st_at.ver, target_v);
    assert!(st_at.morph.is_none(), "rewrite must finish by `v.from`");
    let new_all: String = pv
        .rows
        .iter()
        .map(|r| r.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let frame = term.draw(|fr| view.draw(fr)).unwrap();
    let joined_after = collapse_ws(&render_text(frame.buffer, frame.area).join(" "));
    assert!(
        joined_after.contains(&collapse_ws(&new_all)),
        "entire rewritten theme (including trailing notes) must stand visible without right-edge clipping"
    );
    // Settled pinned phrase rows must never have large vertical nudges that overlap adjacent rows.
    for y in view.body.y..view.body.y + view.pinned_height() {
        for x in 0..106u16 {
            let [_, dy] = view.nudge(x, y);
            assert!(
                dy.abs() <= 10,
                "settled pinned row y={y} x={x} vertical nudge {dy} too large"
            );
        }
    }
}

#[test]
fn growing_phrase_slides_lines_below_smoothly() {
    let (number, mut piece, _) = living_of_style("razor", 81001);
    // Guarantee a clear multi-line growth on `theme` at bar 12.0.
    let theme_v = piece
        .versions
        .iter()
        .find(|v| v.phrase == "theme")
        .cloned()
        .expect("living song rewrites theme");
    let grow_bar = 12.0;
    piece.versions = vec![Version {
        phrase: theme_v.phrase.clone(),
        from: grow_bar,
        line: theme_v.line,
        col: theme_v.col,
        text: "(seq\n  (tune (1 1) (2 1))\n  (tune (3 1) (4 1))\n  (tune (5 1) (6 1))\n  (tune (7 1) (8 1)))"
            .into(),
        said: "(rewrite theme (lifted 2))".into(),
        by: theme_v.by,
        within: None,
    }];
    let page = Arc::new(Page::of(
        Tune {
            genre: "living",
            number,
        },
        &piece,
    ));
    let theme_idx = page.phrases.iter().position(|p| p.name == "theme").unwrap();
    let pv = &page.phrases[theme_idx].versions[1];
    let old_h = page.phrases[theme_idx].versions[0].rows.len();
    assert!(
        pv.rows.len() > old_h,
        "expected growth: {} -> {}",
        old_h,
        pv.rows.len()
    );

    let mut view = View::new(Selection::Any, Arc::clone(&page));
    let mut term = Terminal::new(TestBackend::new(106, 36)).unwrap();

    // Sample across the slide window: `below_dy` eases monotonically from negative toward 0.
    let mut dys = Vec::new();
    for k in 1..=6 {
        let frac = f64::from(k) / 7.0;
        view.bar = pv.anim_start + (pv.anim_end - pv.anim_start) * frac;
        view.listen(0.0);
        let st = view.phrase_state(theme_idx as u32).unwrap();
        dys.push(st.below_dy);
        let _ = term.draw(|fr| view.draw(fr)).unwrap();
        // Chrome boundary guard: header/strip and footer must never be nudged.
        for y in 0..view.body.y {
            assert!((0..106).all(|x| view.nudge(x, y) == [0, 0]));
        }
        for y in view.body.bottom()..36 {
            assert!((0..106).all(|x| view.nudge(x, y) == [0, 0]));
        }
        assert!((0..106).all(|x| view.nudge(x, view.body.y)[1] >= 0));
        assert!((0..106).all(|x| view.nudge(x, view.body.bottom() - 1)[1] <= 0));
    }
    assert!(dys[0] < -20.0, "slide starts negative: {dys:?}");
    assert!(
        dys.windows(2).all(|w| w[1] >= w[0] - 1e-3),
        "slide must ease smoothly toward 0: {dys:?}"
    );
    assert!(dys.last().copied().unwrap_or(-99.0).abs() < 2.0, "{dys:?}");
}

#[test]
fn where_he_looks_pins_rewritten_phrases_above_current_section_on_all_sizes() {
    for (idx, style) in ["razor", "weight", "night", "tide", "iron"]
        .into_iter()
        .enumerate()
    {
        let (number, _, page) = living_of_style(style, 81000 + idx as u64 * 20);
        let theme_idx = page
            .phrases
            .iter()
            .position(|p| p.name == "theme")
            .unwrap_or_else(|| panic!("{style}: living song has theme"));
        // Before first rewrite, bare aliases like `(phrase theme motif)` must
        // show the actual notes of `motif`, never a meaningless alias line,
        // and idle secondary aliases like `(phrase shadow motif)` stay hidden.
        let v0_text: String = page.phrases[theme_idx].versions[0]
            .rows
            .iter()
            .flat_map(|r| r.iter())
            .collect();
        assert!(
            v0_text.contains("(tune "),
            "{style} {number}: theme v0 must show real notes, got: {v0_text}"
        );
        if let Some(shadow) = page.phrases.iter().find(|p| p.name == "shadow") {
            assert!(
                shadow.versions[0].rows.is_empty(),
                "{style} {number}: idle secondary alias `shadow` must stay hidden before rewrite"
            );
        }
        let theme_rw = page.phrases[theme_idx]
            .versions
            .iter()
            .skip(1)
            .find(|v| v.anim_end > v.anim_start)
            .unwrap_or_else(|| panic!("{style}: theme rewrites"))
            .clone();

        let page = Arc::new(page);
        for (cols, rows) in [(106u16, 36u16), (80u16, 24u16)] {
            let mut view = View::new(Selection::Any, page.clone());
            let mut term = Terminal::new(TestBackend::new(cols, rows)).unwrap();

            // Check early, middle, and late sections: pinned phrases stay above section.
            for &frac in &[0.08, 0.45, 0.82] {
                view.bar = page.bars * frac;
                view.listen(0.0);
                let _ = term.draw(|fr| view.draw(fr)).unwrap();
                view.listen(0.0);
                let frame = term.draw(|fr| view.draw(fr)).unwrap();
                let screen = render_text(frame.buffer, frame.area);

                assert!(
                    !view.pinned().is_empty(),
                    "{style} {number} {cols}x{rows}: pinned block present"
                );
                assert_eq!(view.pinned().last(), Some(&Row::Rule));
                // Current section sits below the pinned block.
                let scroll_text: String = screen
                    .iter()
                    .skip(usize::from(view.body.y + view.pinned_height()))
                    .take(usize::from(
                        view.body.height.saturating_sub(view.pinned_height()),
                    ))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                assert!(
                    scroll_text.contains("(section ")
                        || scroll_text.contains("(lead ")
                        || scroll_text.contains("(drums ")
                        || scroll_text.contains("(break ")
                        || scroll_text.contains("(guitars ")
                        || scroll_text.contains("(hats ")
                        || scroll_text.contains("(figures ")
                        || scroll_text.contains("(held "),
                    "{style} {number} {cols}x{rows} bar {:.1}: playing section visible under pinned block:\n{scroll_text}",
                    view.bar
                );
            }

            // Mid-rewrite: morphing theme stays pinned and its `(rewrite ...)` line glows.
            view.bar = (theme_rw.anim_start + theme_rw.anim_end) * 0.5;
            view.listen(0.0);
            let _ = term.draw(|fr| view.draw(fr)).unwrap();
            view.listen(0.0);
            assert!(
                view.pinned()
                    .iter()
                    .any(|r| matches!(*r, Row::Phrase(p, 0) if p == theme_idx as u32)),
                "{style} {number} {cols}x{rows}: morphing theme must be pinned"
            );
            if let Some(site) = theme_rw.by_site
                && site.within.is_none()
            {
                assert!(
                    view.glow(site.start).heat > 0.3,
                    "{style} {number}: `(rewrite ...)` line on page must glow"
                );
            }
        }
    }
}

#[test]
fn where_he_looks_keeps_rule_pinned_and_lit_even_when_two_phrases_grow_on_small_window() {
    let (mut piece, _) = living_page(81002);
    // Append a rule phrase to the page so existing line numbers stay intact.
    let rule_line = piece.page.lines().count() as u32 + 1;
    piece
        .page
        .push_str("\n(phrase rule (then (lifted 2) turned-round))\n");
    let first_v = piece.versions[0].clone();
    let other_v = piece
        .versions
        .iter()
        .find(|v| v.phrase != first_v.phrase)
        .cloned()
        .expect("living song rewrites at least two phrases");
    let big_a = "(seq\n  (tune (1 1) (2 1))\n  (tune (3 1) (4 1))\n  (tune (5 1) (6 1))\n  (tune (7 1) (8 1))\n  (tune (1 2) (5 2)))";
    let big_b = "(grid\n  (kick \"X---X---X---X---\")\n  (snare \"----X-------X---\")\n  (hats \"x-x-x-x-x-x-x-x-\")\n  (ride \"x---x---x---x---\"))";
    piece.versions = vec![
        Version {
            phrase: "rule".into(),
            from: 16.0,
            line: rule_line,
            col: 14,
            text: "(then (lifted 2) turned-round crowned)".into(),
            said: "(rewrite rule (and-then crowned))".into(),
            by: first_v.by,
            within: None,
        },
        Version {
            phrase: first_v.phrase.clone(),
            from: 16.0,
            line: first_v.line,
            col: first_v.col,
            text: big_a.into(),
            said: format!("(rewrite {} rule)", first_v.phrase),
            by: first_v.by,
            within: None,
        },
        Version {
            phrase: other_v.phrase.clone(),
            from: 16.0,
            line: other_v.line,
            col: other_v.col,
            text: big_b.into(),
            said: format!("(rewrite {} rule)", other_v.phrase),
            by: other_v.by,
            within: None,
        },
    ];
    let page = Arc::new(Page::of(
        Tune {
            genre: "living",
            number: 81002,
        },
        &piece,
    ));
    let rule_idx = page
        .phrases
        .iter()
        .position(|p| p.name == "rule" && p.is_rule)
        .expect("rule phrase detected");
    let first_idx = page
        .phrases
        .iter()
        .position(|p| p.name == first_v.phrase)
        .unwrap();
    let rw = &page.phrases[first_idx].versions[1];
    assert_eq!(rw.uses_rule, Some(rule_idx as u32));

    for (cols, rows) in [(106u16, 36u16), (80u16, 24u16)] {
        let mut view = View::new(Selection::Any, Arc::clone(&page));
        let mut term = Terminal::new(TestBackend::new(cols, rows)).unwrap();
        // Mid-morph when BOTH large phrases are morphing simultaneously on 80x24:
        // the rule MUST stay pinned and its active edit MUST glow.
        view.bar = (rw.anim_start + rw.anim_end) * 0.5;
        view.listen(0.0);
        let _ = term.draw(|fr| view.draw(fr)).unwrap();
        view.listen(0.0);
        assert!(
            view.pinned()
                .iter()
                .any(|r| matches!(*r, Row::Phrase(p, 0) if p == rule_idx as u32)),
            "{cols}x{rows}: rule must stay pinned even when two large phrases morph at once"
        );
        let rule_st = view.phrase_state(rule_idx as u32).unwrap();
        let (edit_idx, _, _) = rule_st
            .active_rule_edit
            .expect("rule edit must light while rewriting target phrase");
        let edit_span = page.phrases[rule_idx].versions[rule_st.ver].rule_edits[edit_idx];
        assert!(
            view.phrase_glow(rule_idx as u32, edit_span.0).heat > 0.3,
            "{cols}x{rows}: active edit span inside rule must glow"
        );
    }
}

#[test]
fn every_note_stroke_and_pulse_lights_in_new_versions() {
    let mut checked_tune = 0usize;
    let mut checked_grid = 0usize;
    let mut checked_pulse = 0usize;

    for (idx, style) in ["razor", "weight", "night", "tide", "iron"]
        .into_iter()
        .enumerate()
    {
        let (number, _, page) = living_of_style(style, 81100 + idx as u64 * 20);
        let page = Arc::new(page);
        let mut view = View::new(Selection::Any, page.clone());

        // 1. Rewritten tune (`theme` v >= 1): distinct leaf notes light up as the melody plays.
        let theme_idx = page.phrases.iter().position(|p| p.name == "theme").unwrap();
        let theme_v = page.phrases[theme_idx]
            .versions
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, v)| !v.lits.is_empty())
            .unwrap_or_else(|| panic!("{style}: rewritten theme has version lits"))
            .0;
        let tv = &page.phrases[theme_idx].versions[theme_v];
        let min_depth = tv.lits.iter().map(|l| l.depth).min().unwrap_or(0);
        let mut lit_note_starts = std::collections::BTreeSet::new();
        for lit in &tv.lits {
            if lit.depth > min_depth {
                view.bar = (lit.from + lit.to) * 0.5;
                view.listen(0.0);
                let g = view.phrase_glow(theme_idx as u32, lit.start);
                if g.leaf && g.heat > 0.85 {
                    lit_note_starts.insert(lit.start);
                }
            }
        }
        assert!(
            lit_note_starts.len() >= 3,
            "{style} {number}: expected >= 3 distinct notes lit in rewritten theme v{theme_v}, got {}",
            lit_note_starts.len()
        );
        checked_tune += 1;

        // 2 & 3. Rewritten grids & pulses: step cells light across their strings.
        for (pi, phrase) in page.phrases.iter().enumerate() {
            let Some((vi, pv)) = phrase
                .versions
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, v)| !v.lits.is_empty() && !v.steps.is_empty())
            else {
                continue;
            };
            let text: String = pv.rows.iter().flat_map(|r| r.iter()).collect();
            let is_grid = text.contains("(grid ");
            let is_pulse = text.contains("(pulse ");
            if !is_grid && !is_pulse {
                continue;
            }
            let Some(first_lit) = pv.lits.iter().find(|l| {
                pv.steps
                    .iter()
                    .any(|s| Some(l.depth) == s.depth && l.holds(s.pos()))
            }) else {
                continue;
            };
            let mut cells = std::collections::BTreeSet::new();
            for s in 0..16 {
                view.bar = first_lit.from + (f64::from(s) + 0.5) / 16.0;
                view.listen(0.0);
                for &(p_idx, pos, _) in view.phrase_lit_letters() {
                    if p_idx == pi as u32 {
                        cells.insert(pos);
                    }
                }
            }
            assert!(
                cells.len() >= 8,
                "{style} {number} phrase {} v{vi}: expected >= 8 step cells lit, got {}",
                phrase.name,
                cells.len()
            );
            if is_grid {
                checked_grid += 1;
            }
            if is_pulse {
                checked_pulse += 1;
            }
        }
    }
    assert_eq!(checked_tune, 5, "all 5 styles light rewritten tune notes");
    assert!(
        checked_grid >= 2,
        "rewritten grid strokes checked: {checked_grid}"
    );
    assert!(
        checked_pulse >= 2,
        "rewritten pulse strokes checked: {checked_pulse}"
    );
}

/// A page that rewrites nothing is shown as plain lines, with nothing kept at
/// the top and no place held for it. (One is made of each genre's: what stands
/// on its page, and nothing it becomes.)
#[test]
fn a_page_that_rewrites_nothing_is_plain_lines() {
    for genre in GENRES {
        let whole = compose::vau::piece(genre, 1).unwrap();
        let view = |piece: &Piece| {
            let page = Page::of(Tune { genre, number: 1 }, piece);
            let mut view = View::new(Selection::Genre(genre), Arc::new(page));
            view.bar = 8.0;
            view.listen(0.0);
            view
        };
        let mut still = whole.clone();
        still.versions.clear();
        still.lit.retain(|l| l.version.is_none());
        still.steps.retain(|s| s.version.is_none());
        let shown = view(&still);
        assert!(shown.page.phrases.is_empty(), "{genre}");
        assert!(shown.pinned().is_empty() && shown.pinned_height() == 0);
        assert!(!shown.rows().is_empty(), "{genre}: nothing is shown");
        // (And one that does has them.)
        let phrases = !view(&whole).page.phrases.is_empty();
        assert_eq!(phrases, !whole.versions.is_empty(), "{genre}");
    }
}

/// Pages set short phrases side by side: each is shown without the others,
/// from its first version to its last, and none that stood there is lost.
#[test]
fn a_phrase_is_shown_without_what_stands_beside_it() {
    let mut beside = 0;
    for genre in GENRES {
        for (style, number) in super::styles(genre) {
            let piece = compose::vau::piece(genre, number).unwrap();
            let page = Page::of(Tune { genre, number }, &piece);
            for p in &page.phrases {
                for v in p.versions.iter().filter(|v| !v.rows.is_empty()) {
                    let text: Vec<String> = v.rows.iter().map(|r| r.iter().collect()).collect();
                    let text = text.join("\n");
                    let opens = text.matches("(phrase ").count();
                    assert_eq!(opens, 1, "{genre} {style} {number}:\n{text}");
                    for l in &v.lits {
                        let row = &v.rows[l.start.line as usize];
                        let c = row.get(l.start.col as usize);
                        assert!(c.is_some_and(|c| !c.is_whitespace()), "{text}\n{l:?}");
                    }
                }
            }
            beside += (piece.page.lines())
                .filter(|l| l.matches("(phrase ").count() > 1)
                .count();
        }
    }
    println!("{beside} lines with more than one phrase");
    assert!(beside > 0);
}

#[test]
fn living_layout_changes_at_most_five_per_second_and_stays_in_bounds() {
    const FPS: usize = 60;
    const SECONDS: usize = 20;
    for number in [81000u64, 81001] {
        let (_, page) = living_page(number);
        let page = Arc::new(page);
        let step = page.bars / (page.seconds() * FPS as f64);
        let start = (page.bars * 0.25).min((page.bars - 16.0).max(0.0));
        for unfolded in [false, true] {
            let mut view = View::new(Selection::Any, page.clone());
            view.unfolded = unfolded;
            let mut term = Terminal::new(TestBackend::new(106, 36)).unwrap();
            let mut prev_layout: Option<(Vec<Row>, Vec<Row>)> = None;
            let mut change_frames: Vec<usize> = Vec::new();
            for f in 0..SECONDS * FPS {
                view.bar = start + f as f64 * step;
                view.listen(1.0 / FPS as f32);
                let _ = term.draw(|fr| view.draw(fr)).unwrap();
                let cur = (view.pinned().to_vec(), view.rows().to_vec());
                if let Some(prev) = &prev_layout
                    && *prev != cur
                {
                    change_frames.push(f);
                }
                prev_layout = Some(cur);
                // Chrome boundary invariant on every frame.
                for y in 0..view.body.y {
                    assert!((0..106).all(|x| view.nudge(x, y) == [0, 0]));
                }
                for y in view.body.bottom()..36 {
                    assert!((0..106).all(|x| view.nudge(x, y) == [0, 0]));
                }
            }
            // No 1-second sliding window may have more than 5 discrete layout changes.
            for (i, &t0) in change_frames.iter().enumerate() {
                let in_sec = change_frames[i..]
                    .iter()
                    .take_while(|&&t| t < t0 + FPS)
                    .count();
                assert!(
                    in_sec <= 5,
                    "living {number} unfolded={unfolded}: {in_sec} layout changes in 1s"
                );
            }
        }
    }
}

// Mirror of the photosensitivity law in `tests/flash.rs` for living songs
// (folded and unfolded) across active rewrite windows.
#[test]
fn living_playback_passes_photosensitivity_flash_law_folded_and_unfolded() {
    const FPS: usize = 60;
    const SECONDS: usize = 20;
    const COLS: usize = 100;
    const ROWS: usize = 34;
    const X: usize = window::font::ADVANCE;
    const Y: usize = window::font::LINE;
    const STRIDE: usize = 5;
    const WIDTH: usize = (COLS * X).div_ceil(STRIDE);
    const HEIGHT: usize = (ROWS * Y).div_ceil(STRIDE);
    const AREA: usize = WIDTH * HEIGHT;

    #[derive(Clone, Copy, Default)]
    struct Sample {
        low: f32,
        high: f32,
        changes: u64,
    }
    impl Sample {
        fn see(&mut self, y: f32, first: bool) -> bool {
            if first {
                self.low = y;
                self.high = y;
            }
            if self.low.is_finite() {
                self.low = self.low.min(y);
            }
            if self.high.is_finite() {
                self.high = self.high.max(y);
            }
            let up = self.low < 0.8 && y - self.low >= 0.10;
            let down = y < 0.8 && self.high - y >= 0.10;
            if up {
                self.low = f32::INFINITY;
                self.high = y;
            }
            if down {
                self.high = f32::NEG_INFINITY;
                self.low = y;
            }
            self.changes = ((self.changes << 1) | u64::from(up || down)) & ((1 << FPS) - 1);
            self.changes.count_ones() >= 8
        }
    }

    fn lum([r, g, b]: [f32; 3]) -> f32 {
        let dec = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * dec(r) + 0.7152 * dec(g) + 0.0722 * dec(b)
    }

    fn tri([[x, y], [u, v], [s, t]]: [[f32; 2]; 3], [a, b, c]: [f32; 3], px: f32, py: f32) -> f32 {
        let (dx, dy) = (px - x, py - y);
        let (ux, uy, sx, sy) = (u - x, v - y, s - x, t - y);
        let det = ux * sy - uy * sx;
        if det.abs() < f32::EPSILON {
            return 0.0;
        }
        let p = (dx * sy - dy * sx) / det;
        let q = (dy * ux - dx * uy) / det;
        if p >= 0. && q >= 0. && p + q <= 1. {
            a * (1. - p - q) + b * p + c * q
        } else {
            0.
        }
    }

    let pixels = |r: Rect| {
        gpu::Rect::new(
            f32::from(r.x) * X as f32,
            f32::from(r.y) * Y as f32,
            f32::from(r.width) * X as f32,
            f32::from(r.height) * Y as f32,
        )
    };
    let area = pixels(Rect::new(0, 0, COLS as u16, ROWS as u16));
    let [r, g, b, _] = gpu::rgb(ink::PAPER).encoded();
    let paper = lum([r, g, b]);

    for number in [81000u64, 81001] {
        let (_, page) = living_page(number);
        let page = Arc::new(page);
        let step = page.bars / (page.seconds() * FPS as f64);
        // Start just before the first multi-phrase rewrite so several rewrites occur inside the 20s window.
        let at = page
            .phrases
            .iter()
            .flat_map(|p| p.versions.iter().skip(1))
            .map(|v| (v.anim_start - 0.5).max(0.0))
            .fold(f64::INFINITY, f64::min);
        let at = if at.is_finite() { at } else { 0.0 };

        for unfolded in [false, true] {
            let mut term = Terminal::new(TestBackend::new(COLS as u16, ROWS as u16)).unwrap();
            let mut view = View::new(Selection::Any, page.clone());
            view.unfolded = unfolded;
            view.player_levels = vec![1.; view.page.players.len()];
            view.level = 1.;
            let mut px_buf = vec![0.0f32; AREA];
            let mut samples = vec![Sample::default(); AREA];

            let layer = |px_buf: &mut [f32], paint: &Paint| {
                let first = |p: f32| (p / STRIDE as f32 - 0.5).ceil().max(0.0) as usize;
                let center = |i: usize| (i as f32 + 0.5) * STRIDE as f32;
                for batch in &paint.batches {
                    for mark in &paint.marks[batch.start..batch.end] {
                        let [r, g, b, _] = mark.color;
                        let light = lum([r, g, b]);
                        let mut left = f32::INFINITY;
                        let mut top = left;
                        let mut right = f32::NEG_INFINITY;
                        let mut bottom = right;
                        for [x, y] in mark.corners() {
                            left = left.min(x);
                            top = top.min(y);
                            right = right.max(x);
                            bottom = bottom.max(y);
                        }
                        let rect = gpu::Rect::new(left, top, right - left, bottom - top)
                            .intersect(&batch.clip);
                        for row in first(rect.y)..first(rect.bottom()).min(HEIGHT) {
                            for col in first(rect.x)..first(rect.right()).min(WIDTH) {
                                let (x, y) = (center(col), center(row));
                                let alpha = match mark.shape {
                                    Shape::Rect(_) => mark.color[3],
                                    Shape::Tri(v) => tri(v, [mark.color[3]; 3], x, y),
                                    Shape::Shaded(v, c) => tri(v, c.map(|rgba| rgba[3]), x, y),
                                };
                                let p = &mut px_buf[row * WIDTH + col];
                                *p += (light - *p) * alpha;
                            }
                        }
                    }
                }
            };

            let text = |px_buf: &mut [f32], view: &View, buf: &Buffer| {
                let start = |p: i32| ((STRIDE / 2) as i32 - p).rem_euclid(STRIDE as i32);
                for foreground in [false, true] {
                    for (index, cell) in buf.content.iter().enumerate() {
                        let ch = cell.symbol().chars().next().unwrap_or(' ');
                        if foreground && ch == ' ' {
                            continue;
                        }
                        let Color::Rgb(r, g, b) = (if foreground { cell.fg } else { cell.bg })
                        else {
                            continue;
                        };
                        let light = lum([r, g, b].map(|c| f32::from(c) / 255.));
                        let col = index % COLS;
                        let row = index / COLS;
                        let [dx, dy] = view
                            .nudge(col as u16, row as u16)
                            .map(|n| (n as f32 / 8.).round_ties_even() as i32);
                        let x = (col * X) as i32 + dx;
                        let y = (row * Y) as i32 + dy;
                        let bold = cell.modifier.contains(Modifier::BOLD);
                        let glyph = window::font::glyph(ch);
                        for j in (start(y)..Y as i32).step_by(STRIDE) {
                            for i in (start(x)..X as i32).step_by(STRIDE) {
                                let ink_px = |i: i32| {
                                    glyph
                                        .get((j - 1) as usize)
                                        .and_then(|s| s.as_bytes().get(i as usize))
                                        == Some(&b'#')
                                };
                                if foreground && !(ink_px(i) || bold && ink_px(i - 1)) {
                                    continue;
                                }
                                let (ax, ay) = (x + i, y + j);
                                if ax >= 0 && ay >= 0 {
                                    let (a, b) = (ax as usize / STRIDE, ay as usize / STRIDE);
                                    if a < WIDTH && b < HEIGHT {
                                        px_buf[b * WIDTH + a] = light;
                                    }
                                }
                            }
                        }
                    }
                }
            };

            for f in 0..SECONDS * FPS {
                view.bar = at + f as f64 * step;
                view.listen(1. / FPS as f32);
                let frame = term.draw(|fr| view.draw(fr)).unwrap();
                let mut below = Paint::new(area, 1.);
                let mut above = Paint::new(area, 1.);
                view.under(&pixels, &mut below);
                view.over(&pixels, &mut above);
                px_buf.fill(paper);
                layer(&mut px_buf, &below);
                text(&mut px_buf, &view, frame.buffer);
                layer(&mut px_buf, &above);
                let count: usize = samples
                    .iter_mut()
                    .zip(&px_buf)
                    .map(|(s, &y)| usize::from(s.see(y, f == 0)))
                    .sum();
                assert!(
                    count * 4 < AREA,
                    "living {number} unfolded={unfolded} bar {:.3}: {count}/{AREA} samples flashing",
                    view.bar
                );
            }
        }
    }
}

#[test]
fn named_section_phrases_and_small_window_wrapping_stay_clean() {
    // Verify the new short-page living songs (`(phrase drop (section ...))`)
    // keep their playing section phrase visible below the pinned block,
    // never clip wrapped pinned rows at 640x400 (54x20), and never overlap at rest.
    for number in [81000u64, 81001, 81002, 81003] {
        let (_, page) = living_page(number);
        let page = Arc::new(page);
        let theme_idx = page
            .phrases
            .iter()
            .position(|p| p.name == "theme")
            .expect("living song has theme");
        for (cols, rows) in [(106u16, 36u16), (54u16, 20u16)] {
            let mut view = View::new(Selection::Any, Arc::clone(&page));
            let mut term = Terminal::new(TestBackend::new(cols, rows)).unwrap();
            for &bar in &[2.5, 16.0, 20.0] {
                if bar >= page.bars {
                    continue;
                }
                view.bar = bar;
                view.listen(0.0);
                let frame = term.draw(|fr| view.draw(fr)).unwrap();
                let screen = render_text(frame.buffer, frame.area);
                let pin_h = view.pinned_height();
                assert!(
                    pin_h > 0,
                    "{number} {cols}x{rows} bar {bar}: pinned block present"
                );
                // No bare alias like `(phrase theme motif)` or `(phrase shadow motif)` in pinned block.
                let pin_text: String = screen
                    .iter()
                    .skip(usize::from(view.body.y))
                    .take(usize::from(pin_h))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                assert!(
                    !pin_text.contains("(phrase theme motif)")
                        && !pin_text.contains("(phrase shadow motif)"),
                    "{number} {cols}x{rows} bar {bar}: bare alias leaked into pinned block:\n{pin_text}"
                );
                // Settled pinned rows never have large vertical nudges that overlap neighbors.
                let morphing_any = (0..page.phrases.len()).any(|pi| {
                    view.phrase_state(pi as u32)
                        .is_some_and(|st| st.morph.is_some())
                });
                if !morphing_any {
                    for y in view.body.y..view.body.y + pin_h {
                        for x in 0..cols {
                            let [_, dy] = view.nudge(x, y);
                            assert!(
                                dy.abs() <= 10,
                                "{number} {cols}x{rows} bar {bar}: rest vertical nudge {dy} at ({x},{y})"
                            );
                        }
                    }
                }
            }
        }
        // Theme is never a section phrase.
        assert!(page.phrases[theme_idx].pinned);
    }
}
