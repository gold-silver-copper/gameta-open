//! Scratch: what the three red laws of the release saw.
use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::View;
use compose::pattern::score::Part;
use std::sync::Arc;
use tui::ratatui::Terminal;
use tui::ratatui::backend::TestBackend;
use tui::ratatui::layout::Rect;

#[test]
fn looked_drums() {
    let (genre, number, at) = ("breakcore", 1u64, 20.0);
    let piece = compose::vau::piece(genre, number).unwrap();
    let page = Arc::new(Page::of(Tune { genre, number }, &piece));
    for (i, l) in page.lines.iter().enumerate() {
        println!("L{i:>3} {}", l.chars.iter().collect::<String>());
    }
    println!("meter {} bars {} players {:?}", page.meter, page.bars, page.players);
    let ink = page.players.iter().position(|p| p == "drums").unwrap() as u8;
    let near = |a: f64, b: f64| b > at - 8.0 && a < at + 5.0;
    for l in page.lits.iter().filter(|l| l.ink == Some(ink) && near(l.from, l.to)) {
        println!("LIT {:.3}..{:.3} depth {} L{} {}..{}", l.from, l.to, l.depth, l.start.line, l.start.col, l.end.col);
    }
    for s in page.shifts.iter().filter(|s| s.ink == Some(ink) && near(s.from, s.to)) {
        println!("SHIFT {:.3}..{:.3} under L{}", s.from, s.to, s.under);
    }
    for b in page.beats.iter().filter(|b| b.ink == ink && near(b.at, b.at + f64::from(b.len))) {
        println!("BEAT {:.3} len {:.3} {:?}", b.at, b.len, b.what);
    }
    for s in &page.sections {
        println!("SECTION {s:?}");
    }
    let parts = piece.score.parts();
    for (k, (name, part)) in parts.iter().enumerate() {
        println!("PART {k} {name}");
        if !name.starts_with("drums") {
            continue;
        }
        let m = page.meter;
        match part {
            Part::Tape { tape, .. } => {
                println!("  tape grid {:?} fit {:?} inside {} take {} bpm {:?}", tape.grid, tape.fit, tape.inside, tape.take.marks.len(), tape.take.bpm);
                for c in &tape.phrases {
                    let (a, step) = (c.at.to_f64() / m, c.step.to_f64() / m);
                    let ends = a + step * c.ground.len() as f64;
                    let plays = c.plays.iter().map(|p| f64::from(p.step + p.steps)).fold(0.0, f64::max) * step + a;
                    println!("  CUTS {a:.3} ground {} to {ends:.3}, {} plays to {plays:.3}", c.ground.len(), c.plays.len());
                }
            }
            Part::Kit(kit) => {
                for n in kit.notes.iter().filter(|n| near(n.at.to_f64() / m, n.at.to_f64() / m)) {
                    println!("  KIT {:.3} len {:.3}", n.at.to_f64() / m, n.len.to_f64() / m);
                }
            }
            Part::Voiced { voice, .. } => {
                let all = voice.placed();
                println!("  voiced, {} notes", all.len());
                for (a, l, _) in all.iter().filter(|(a, ..)| near(a.to_f64() / m, a.to_f64() / m)) {
                    println!("  VOICED {:.3} len {:.3}", a.to_f64() / m, l.to_f64() / m);
                }
            }
            _ => println!("  other"),
        }
    }
    // Each part's own meter.
    let slots: Vec<Option<u16>> = (0..parts.len()).map(|k| (k < 16).then_some(k as u16)).collect();
    let tap = |s: &mut synth::song::SongBuilder, sound: synth::song::Pair, k: usize| crate::meter::tap(&slots, s, sound, k);
    let (song, _) = compose::pattern::lower::lower_seen(&piece.score, Some(&tap as compose::pattern::lower::PartTap<'_>), &mut compose::pattern::lower::Tapes::default()).unwrap();
    let rate = compose::pattern::lower::RATE;
    let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap();
    host.seek_at(&song, synth::song::EngineFrame(0), synth::song::SongFrame(0)).unwrap();
    let mut render = synth::mixer::Render::new(engine);
    let fpb = radio::Sheet::frames_per_bar(page.as_ref());
    println!("latency {} fpb {fpb:.1}", song.latency());
    let mut block = vec![0.0f32; 2 * (fpb / 8.0) as usize];
    for k in 0..((at + 4.0) * 8.0) as usize {
        crate::meter::reset();
        render.pull(&mut block, 2);
        host.drain();
        let p: Vec<String> = (0..parts.len().min(16)).map(|s| format!("{:.2}", crate::meter::take_peak(s))).collect();
        if k as f64 / 8.0 >= at - 7.0 {
            println!("METER bar {:.3}: {}", k as f64 * (block.len() / 2) as f64 / fpb, p.join(" "));
        }
    }
    panic!("looked");
}

#[test]
fn looked_jumps() {
    for (genre, n, unfolded, bars) in [
        ("breakcore", 58003u64, false, vec![15.2]),
        ("breakcore", 58001, false, vec![72.3]),
        ("dubstep", 58000, true, vec![19.9]),
        ("dubstep", 58003, false, vec![75.4, 75.7]),
        ("baroque", 58000, true, vec![21.7]),
        ("living", 58008, false, vec![36.9]),
    ] {
        let piece = compose::vau::piece(genre, n).unwrap();
        let page = Arc::new(Page::of(Tune { genre, number: n }, &piece));
        let bar_secs = page.seconds() / page.bars;
        println!("JUMP {genre} {n} unfolded {unfolded} bar {bar_secs:.2} s, players {:?}", page.players);
        for s in &page.sections {
            println!("  SECTION {s:?}");
        }
        for (k, p) in page.phrases.iter().enumerate() {
            for v in p.versions.iter().filter(|v| bars.iter().any(|b| (v.from - b).abs() < 4.0)) {
                println!("  PHRASE {k} v from {:.2} anim {:.2}..{:.2} rows {}", v.from, v.anim_start, v.anim_end, v.rows.len());
            }
        }
        let mut view = View::new(Selection::Any, page.clone());
        view.unfolded = unfolded;
        let mut terminal = Terminal::new(TestBackend::new(106, 36)).unwrap();
        terminal.draw(|f| view.draw(f)).unwrap();
        let mut before = None;
        for k in 0..(page.seconds() * 20.0) as usize {
            let bar = k as f64 / 20.0 / bar_secs;
            view.bar = bar;
            view.listen(0.05);
            terminal.draw(|f| view.draw(f)).unwrap();
            if !bars.iter().any(|b| bar > b - 2.5 / bar_secs && bar < b + 1.2 / bar_secs) {
                continue;
            }
            let heard: Vec<u8> = {
                let mut v: Vec<u8> = page.beats.iter().filter(|b| b.at <= bar && bar < b.at + f64::from(b.len).max(0.125)).map(|b| b.ink).collect();
                v.sort_unstable();
                v.dedup();
                v
            };
            let places: Vec<String> = view.places().iter().enumerate().filter_map(|(k, p)| p.map(|p| format!("{k}@{}", p.0))).collect();
            let now = (view.top(), view.pinned_height(), view.rows().len(), view.holds(), places.join(" "), heard);
            if before.as_ref() != Some(&now) {
                println!("  {:.2} s bar {bar:.2}: top {} pinned {} rows {} holds {:?} places {} heard {:?}", k as f64 / 20.0, now.0, now.1, now.2, now.3, now.4, now.5);
                before = Some(now);
            }
        }
    }
    panic!("looked");
}

#[test]
fn looked_chord() {
    let (genre, number) = ("trap", 57011u64);
    let piece = compose::vau::piece(genre, number).unwrap();
    let page = Page::of(Tune { genre, number }, &piece);
    let bar = (page.bars * 0.45).max(2.0);
    println!("trap 57011 of {} bars at {bar:.2}", page.bars);
    for (k, p) in page.phrases.iter().enumerate() {
        for v in &p.versions {
            println!("  PHRASE {k} from {:.2} anim {:.2}..{:.2} rows {}", v.from, v.anim_start, v.anim_end, v.rows.len());
        }
    }
    let silent = Arc::new(Page { chords: Vec::new(), ..page });
    let mut v = View::new(Selection::Any, silent);
    v.bar = bar;
    v.listen(0.0);
    let mut terminal = Terminal::new(TestBackend::new(106, 36)).unwrap();
    terminal.draw(|f| v.draw(f)).unwrap();
    let px = |r: Rect| gpu::Rect::new(f32::from(r.x) * 12.0, f32::from(r.y) * 22.0, f32::from(r.width) * 12.0, f32::from(r.height) * 22.0);
    let mut paint = gpu::Paint::new(px(Rect::new(0, 0, 106, 36)), 2.0);
    v.under(&px, &mut paint);
    println!("body {:?} pinned {}", v.body, v.pinned_height());
    for m in &paint.marks {
        if let gpu::Shape::Rect([x0, y0, x1, y1]) = m.shape
            && m.color[3] > 0.0
            && y1 - y0 >= 8.0
        {
            println!("MARK x {x0:.0}..{x1:.0} y {y0:.0}..{y1:.0} ({:.0} by {:.0}) colour {:.2?}", x1 - x0, y1 - y0, m.color);
        }
    }
    panic!("looked");
}
