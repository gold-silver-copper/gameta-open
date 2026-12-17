//! A ratatui screen in a gameta window, with raw drawing under and over
//! the text: a table, a list, a meter, a sparkline, a fader, a text field
//! and a timeline whose notes and playhead are drawn in pixels under the
//! text. The second tab is a text panel over a 3D view.
//!
//! The look is flat (`tui::flat`): each part is a surface told from the
//! next by its tone, painted in pixels under the text; a button is a filled
//! run of cells; nothing has a line round it.
//!
//! `cargo run --release -p desk` (`-- --cost` prints what a frame costs
//! and opens no window: see `cost.rs`).
//!
//! Click a tab, a row, the play button or the name field (then type); drag
//! the fader or the timeline; the wheel scrolls the tracks. Space plays,
//! Tab changes the tab, Escape leaves the field, then the window.
//!
//! The name field is here to show keys and typed text arriving, not as a
//! pattern: the owner's apps are worked by clicking, with keys as shortcuts.
mod cost;

use gpu::{Gpu, Options, Paint, Painter, Surface, post, rgb, wgpu};
use tui::crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use tui::ratatui::Frame;
use tui::ratatui::layout::{Constraint, Layout, Position, Rect};
use tui::ratatui::style::{Color, Style, Stylize as _};
use tui::ratatui::widgets::{Gauge, List, ListState, Paragraph, Row, Sparkline, Table, TableState};
use tui::{Terminal, Theme, flat};
use window::{Config, Ctx, Game, Input, Launch, Seeded};

/// The colours, each by what it means: the window, a surface on it, the
/// surface that has the keyboard, a button and one that is on (the accent:
/// what is selected), the text and what explains, sound, a well.
const BASE: u32 = 0x0B0D12;
const SURFACE: u32 = 0x12151D;
const FOCUSED: u32 = 0x1A1F2B;
const BUTTON: u32 = 0x262D3D;
const ACCENT: u32 = 0xD6A84C;
const TEXT: u32 = 0xC8CEDA;
const MUTED: u32 = 0x8A93A6;
const LIVE: u32 = 0x7FB77E;
const WELL: u32 = 0x0E1117;
const GRID: u32 = 0x2A3140;
const NOTE: u32 = 0x7F9BC9;
const PLAYHEAD: u32 = 0xE6EAF2;

/// A colour as a cell's.
const fn cell(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color::Rgb(r, g, b)
}

/// A surface's title in its first row, and what is left of it inside a
/// cell's margin at each side.
fn pane(f: &mut Frame, area: Rect, title: &str) -> Rect {
    let style = Style::new().fg(cell(MUTED)).bold();
    f.buffer_mut().set_string(area.x + 1, area.y, title, style);
    Rect::new(
        area.x + 1,
        area.y + 1,
        area.width.saturating_sub(2),
        area.height.saturating_sub(1),
    )
}
const BEATS: f32 = 16.0;
const KINDS: [&str; 6] = ["drums", "bass", "guitar", "pad", "lead", "voice"];
const GENRES: [&str; 4] = ["black metal", "thall", "breakcore", "dungeon synth"];

/// What a press can land on: where each was laid out in the last frame.
#[derive(Clone, Copy, Default)]
struct Areas {
    tabs: [Rect; 2],
    play: Rect,
    table: Rect,
    list: Rect,
    /// The fader's track and the timeline's lanes: what is drawn in pixels.
    fader: Rect,
    timeline: Rect,
    name: Rect,
    /// Every surface of the frame: painted under the text.
    surfaces: [Rect; 7],
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Fader,
    Scrub,
}

struct Desk {
    gfx: Option<(Gpu, Surface, Painter, Terminal, World)>,
    areas: Areas,
    world: bool,
    playing: bool,
    beat: f32,
    time: f32,
    tracks: TableState,
    genres: ListState,
    gain: f32,
    name: String,
    typing: bool,
    drag: Option<Drag>,
    levels: Vec<u64>,
    clicks: u32,
    /// This frame's events: one list, handed to the terminal each frame.
    events: Vec<Event>,
}

impl Desk {
    fn new() -> Desk {
        Desk {
            gfx: None,
            areas: Areas::default(),
            world: false,
            playing: true,
            beat: 0.0,
            time: 0.0,
            tracks: TableState::default().with_selected(Some(0)),
            genres: ListState::default().with_selected(Some(0)),
            gain: 0.6,
            name: "untitled".into(),
            typing: false,
            drag: None,
            levels: (0..64).map(|i| 25 + i * 37 % 60).collect(),
            clicks: 0,
            events: Vec::new(),
        }
    }

    /// How loud the song is now, 0..1: a made-up wave that follows the beat.
    fn level(&self) -> f32 {
        let pulse = 1.0 - (self.beat.fract() * 2.0).min(1.0);
        (0.25 + 0.6 * pulse + 0.15 * (self.time * 3.1).sin()).clamp(0.0, 1.0) * self.gain
    }

    fn fit(&mut self) {
        if let Some((_, surface, _, terminal, _)) = &mut self.gfx {
            let [w, h] = surface.size().map(|v| v as f32);
            // The layers app's size: a dot of 2 pixels at 1280 x 720.
            let dot = (2.0 * (w / 1280.0).min(h / 720.0)).round().max(1.0) as u32;
            tui::fit(terminal, gpu::Rect::new(0.0, 0.0, w, h), dot);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event, pointer: Option<[f32; 2]>) {
        let a = self.areas;
        // How far along `area` the pointer is, 0..1, by the pixel; `was`
        // while the pointer is off the window.
        let along = |area: Rect, was: f32| {
            let Some([x, _]) = pointer else { return was };
            ((x - f32::from(area.x)) / f32::from(area.width.max(1))).clamp(0.0, 1.0)
        };
        match event {
            // A key is acted on when it goes down; a held key repeats only
            // where that is wanted (typing, stepping through the tracks).
            Event::Key(key) if key.kind == KeyEventKind::Release => {}
            Event::Key(key) if self.typing => match key.code {
                KeyCode::Char(c) if self.name.chars().count() < 24 => self.name.push(c),
                KeyCode::Backspace => drop(self.name.pop()),
                KeyCode::Enter | KeyCode::Esc => self.typing = false,
                _ => {}
            },
            Event::Key(key) => match (key.code, key.kind) {
                (KeyCode::Down, _) => self.tracks.select_next(),
                (KeyCode::Up, _) => self.tracks.select_previous(),
                (_, KeyEventKind::Repeat) => {}
                (KeyCode::Char(' '), _) => self.playing = !self.playing,
                (KeyCode::Tab, _) => self.world = !self.world,
                (KeyCode::Esc | KeyCode::Char('q'), _) => ctx.exit(),
                _ => {}
            },
            Event::Mouse(m) => {
                let at = Position::new(m.column, m.row);
                match m.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        self.clicks += 1;
                        self.typing = a.name.contains(at);
                        if let Some(tab) = a.tabs.iter().position(|t| t.contains(at)) {
                            self.world = tab == 1;
                        } else if a.play.contains(at) {
                            self.playing = !self.playing;
                        } else if a.fader.contains(at) {
                            (self.drag, self.gain) = (Some(Drag::Fader), along(a.fader, self.gain));
                        } else if a.timeline.contains(at) {
                            (self.drag, self.beat) = (
                                Some(Drag::Scrub),
                                along(a.timeline, self.beat / BEATS) * BEATS,
                            );
                        } else if a.table.contains(at) && m.row >= a.table.y + 2 {
                            // Under the border and the header, a row a track.
                            let row = usize::from(m.row - a.table.y - 2) + self.tracks.offset();
                            self.tracks.select(Some(row.min(TRACKS - 1)));
                        } else if a.list.contains(at) && m.row > a.list.y {
                            let row = usize::from(m.row - a.list.y - 1) + self.genres.offset();
                            self.genres.select(Some(row.min(GENRES.len() - 1)));
                        }
                    }
                    MouseEventKind::Drag(MouseButton::Left) => match self.drag {
                        Some(Drag::Fader) => self.gain = along(a.fader, self.gain),
                        Some(Drag::Scrub) => {
                            self.beat = along(a.timeline, self.beat / BEATS) * BEATS;
                        }
                        None => {}
                    },
                    MouseEventKind::Up(MouseButton::Left) => self.drag = None,
                    MouseEventKind::ScrollDown if a.table.contains(at) => self.tracks.select_next(),
                    MouseEventKind::ScrollUp if a.table.contains(at) => {
                        self.tracks.select_previous();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The frame's cells, and where its parts are.
    fn draw(&mut self, f: &mut Frame) {
        let [top, body, foot] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(f.area());
        let [desk, world, play, _, title] = Layout::horizontal([
            Constraint::Length(9),
            Constraint::Length(10),
            Constraint::Length(9),
            Constraint::Length(2),
            Constraint::Min(0),
        ])
        .areas(top);
        // A tab and the play button are buttons: filled runs of cells,
        // the one that is on in the accent (playing, in the colour of
        // sound).
        let button = |f: &mut Frame, at: Rect, label: &str, on: Option<u32>| {
            let words = match on {
                Some(fill) => Style::new().bg(cell(fill)).fg(cell(BASE)).bold(),
                None => Style::new().bg(cell(BUTTON)).fg(cell(TEXT)),
            };
            let at_cell = (at.x, at.y);
            flat::button(
                f.buffer_mut(),
                at_cell,
                at.right(),
                ("", label),
                (words, words),
            );
        };
        button(f, desk, " desk ", (!self.world).then_some(ACCENT));
        button(f, world, " world ", self.world.then_some(ACCENT));
        let (label, on) = if self.playing {
            (" stop ", Some(LIVE))
        } else {
            (" play ", None)
        };
        button(f, play, label, on);
        f.render_widget(
            Paragraph::new(format!("{}  beat {:5.2}", self.name, self.beat + 1.0)).dim(),
            title,
        );
        let help = "click, drag, wheel, type  |  space plays  tab changes the tab  esc leaves";
        f.render_widget(Paragraph::new(help).dim(), foot);
        self.areas = Areas {
            tabs: [desk, world],
            play,
            ..Areas::default()
        };
        if self.world {
            self.draw_world(f, body);
        } else {
            self.draw_desk(f, body);
        }
    }

    fn draw_desk(&mut self, f: &mut Frame, body: Rect) {
        let [main, timeline, name] = Layout::vertical([
            Constraint::Min(6),
            Constraint::Length(KINDS.len() as u16 + 3),
            Constraint::Length(3),
        ])
        .areas(body);
        let [table, list, side] = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(22),
            Constraint::Min(20),
        ])
        .areas(main);
        let [meter, spark, fader] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .areas(side);

        let rows = (0..TRACKS).map(|i| {
            let kind = KINDS.get(i % KINDS.len()).copied().unwrap_or_default();
            let genre = GENRES
                .get(i * 3 % GENRES.len())
                .copied()
                .unwrap_or_default();
            // A made-up level, in eighths of a cell: whole blocks and a part of one.
            let level = (i * 11 + 7) % 64;
            let part = " ▏▎▍▌▋▊▉".chars().nth(level % 8).unwrap_or(' ');
            let bars = format!("{}{part}", "█".repeat(level / 8));
            Row::new([format!("{:02}", i + 1), kind.into(), genre.into(), bars])
        });
        let widths = [
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Min(10),
            Constraint::Length(8),
        ];
        // The selected row is filled with the accent, and has its mark.
        let selected = Style::new().bg(cell(ACCENT)).fg(cell(BASE));
        let tracks_table = Table::new(rows, widths)
            .header(Row::new(["no", "layer", "player", "level"]).dim())
            .row_highlight_style(selected);
        let inner = pane(f, table, "tracks");
        let [list_of, bar] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
        f.render_stateful_widget(tracks_table, list_of, &mut self.tracks);
        // (Under the header: the rows shown, of all there are.)
        let rows_of = Rect::new(bar.x, bar.y + 1, 1, bar.height.saturating_sub(1));
        let place = (TRACKS, usize::from(rows_of.height), self.tracks.offset());
        flat::scrollbar(f.buffer_mut(), rows_of, place, (cell(BUTTON), cell(WELL)));

        let genres = List::new(GENRES)
            .highlight_style(Style::new().fg(cell(ACCENT)).bold())
            .highlight_symbol("> ");
        let inner = pane(f, list, "players");
        f.render_stateful_widget(genres, inner, &mut self.genres);

        let level = self.level();
        let gauge = Gauge::default()
            .ratio(f64::from(level))
            .label(format!("{:3.0}%", level * 100.0))
            .use_unicode(true)
            .gauge_style(Style::new().fg(cell(LIVE)).bg(cell(WELL)));
        let inner = pane(f, meter, "level");
        f.render_widget(gauge, inner);
        // The newest bars, as many as there are columns.
        let inner = pane(f, spark, "last bars");
        let old = self.levels.len().saturating_sub(usize::from(inner.width));
        let history = Sparkline::default()
            .data(self.levels.iter().skip(old).copied())
            .max(100)
            .style(Style::new().fg(cell(MUTED)));
        f.render_widget(history, inner);

        // The fader and the timeline are surfaces with text; what moves in
        // them is drawn in pixels under the text (`Desk::under`).
        let gain = format!("gain {:4.2}", self.gain);
        let fader_track = pane(f, fader, &gain);
        let title = "timeline: notes and playhead drawn in pixels";
        let inner = pane(f, timeline, title);
        let [_, lanes] =
            Layout::horizontal([Constraint::Length(8), Constraint::Min(0)]).areas(inner);
        let beats = (0..BEATS as u16).map(|b| (b, lanes.x + b * lanes.width / BEATS as u16));
        for (beat, x) in beats.filter(|(b, _)| b % 4 == 0) {
            f.buffer_mut()
                .set_string(x, lanes.y, format!("{}", beat / 4 + 1), Style::new().dim());
        }
        for (kind, y) in KINDS.iter().zip(inner.y + 1..inner.bottom()) {
            f.buffer_mut()
                .set_string(inner.x, y, kind, Style::new().bold());
        }

        let inner = pane(f, name, "name (click, then type)");
        f.render_widget(Paragraph::new(self.name.as_str()), inner);
        if self.typing {
            let x = inner.x + self.name.chars().count() as u16;
            f.set_cursor_position(Position::new(
                x.min(inner.right().saturating_sub(1)),
                inner.y,
            ));
        }
        self.areas = Areas {
            table,
            list,
            fader: fader_track,
            timeline: lanes,
            name,
            surfaces: [table, list, meter, spark, fader, timeline, name],
            ..self.areas
        };
    }

    /// A panel over the 3D view: its black is the theme's, three quarters
    /// opaque, and every cell outside it has no background at all.
    fn draw_world(&mut self, f: &mut Frame, body: Rect) {
        let [_, column] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(34)]).areas(body);
        let [_, hud, _] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(9),
            Constraint::Min(0),
        ])
        .areas(column);
        // (No line round it: the tint is the panel.)
        flat::fill(f.buffer_mut(), hud, Color::Black);
        let inner = pane(f, hud, "a text panel over a 3D view");
        let [_, text, meter, _] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        let lines = format!(
            "orbit {:6.1}°\nbeat  {:5.2}\ncells with no background\nshow the world under them",
            (self.time * 17.0) % 360.0,
            self.beat + 1.0
        );
        f.render_widget(Paragraph::new(lines), text);
        let gauge = Gauge::default()
            .ratio(f64::from(self.level()))
            .use_unicode(true)
            .gauge_style(Style::new().fg(cell(ACCENT)));
        f.render_widget(gauge, meter);
        f.buffer_mut().set_string(
            body.x + 2,
            body.bottom().saturating_sub(2),
            "text straight on the world",
            Style::new().bold(),
        );
    }

    /// What is drawn in pixels under the text: the fader's fill, the
    /// timeline's notes and its playhead, which glides between cells.
    fn under(&self, tui: &tui::Tui, paint: &mut Paint) {
        if self.world {
            return;
        }
        // The surfaces, each a little inside its cells so that two that
        // touch are seen apart; the one typed into is a step lighter.
        let dot = tui.dot() as f32;
        for area in self.areas.surfaces {
            let r = tui.pixels(area);
            let tone = if self.typing && area == self.areas.name {
                FOCUSED
            } else {
                SURFACE
            };
            let inside = gpu::Rect::new(r.x + dot, r.y + dot, r.w - 2.0 * dot, r.h - 2.0 * dot);
            paint.rect(inside, rgb(tone));
        }
        let mut fader = tui.pixels(self.areas.fader);
        paint.rect(fader, rgb(WELL));
        fader.w *= self.gain;
        paint.rect(fader, rgb(ACCENT).with_alpha(0.55));

        let lanes = tui.pixels(self.areas.timeline);
        let lane = tui.pixels(Rect::new(0, 0, 1, 1)).h;
        let x_of = |beat: f32| lanes.x + beat / BEATS * lanes.w;
        for beat in 0..BEATS as u32 {
            let strong = if beat % 4 == 0 { 0.9 } else { 0.35 };
            paint.rect(
                gpu::Rect::new(x_of(beat as f32), lanes.y, 1.0, lanes.h),
                rgb(GRID).with_alpha(strong),
            );
        }
        for track in 0..KINDS.len() as u32 {
            // Each layer's own made-up pattern, in sixteenths of a beat.
            let y = lanes.y + (track + 1) as f32 * lane;
            for step in (0..BEATS as u32 * 4).filter(|s| (s * (track + 2) + track * 5) % 7 < 2) {
                let (from, long) = (step as f32 / 4.0, 0.22 + 0.1 * (step % 3) as f32);
                let lit = (from..from + long).contains(&self.beat);
                let color = if lit {
                    rgb(LIVE)
                } else {
                    rgb(NOTE).with_alpha(0.8)
                };
                let note =
                    gpu::Rect::new(x_of(from), y + lane * 0.2, x_of(long) - lanes.x, lane * 0.6);
                paint.rect(note.intersect(&lanes), color);
            }
        }
        paint.rect(
            gpu::Rect::new(x_of(self.beat) - 1.0, lanes.y, 2.0, lanes.h),
            rgb(PLAYHEAD),
        );
    }

    /// What is drawn over the text: a mark that follows a drag by the pixel.
    fn over(&self, tui: &tui::Tui, paint: &mut Paint) {
        let (Some(drag), Some([x, y])) = (self.drag, tui.pointer()) else {
            return;
        };
        let cell = tui.pixels(Rect::new(0, 0, 1, 1));
        let origin = tui.pixels(Rect::default());
        let at = (origin.x + x * cell.w, origin.y + y * cell.h);
        let color = if drag == Drag::Fader {
            rgb(ACCENT)
        } else {
            rgb(PLAYHEAD)
        };
        paint.disc(at, cell.w, color.with_alpha(0.35));
        paint.outline(
            gpu::Rect::new(at.0 - cell.w, at.1 - cell.w, 2.0 * cell.w, 2.0 * cell.w),
            1.0,
            color,
        );
    }
}

const TRACKS: usize = 24;

impl Game for Desk {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let options = Options {
            label: "desk",
            ..Options::default()
        };
        let (gpu, surface) = Surface::open(ctx, &options)?;
        let painter = Painter::new(&gpu.device, surface.format());
        let mut theme = Theme::default();
        // The panels' black is three quarters opaque: a tint over the 3D view.
        if let Some(black) = theme.colors.first_mut() {
            *black = black.with_alpha(0.75);
        }
        let terminal = tui::terminal(&gpu, surface.format(), theme);
        let world = World::new(&gpu, surface.format());
        self.gfx = Some((gpu, surface, painter, terminal, world));
        self.fit();
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some((gpu, surface, ..)) = &mut self.gfx
            && let Err(e) = surface.resize(gpu, size)
        {
            eprintln!("desk: {e}");
        }
        self.fit();
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.time += dt;
        if self.playing && self.drag != Some(Drag::Scrub) {
            // Two beats a second.
            let before = self.beat;
            self.beat = (self.beat + 2.0 * dt) % BEATS;
            if self.beat.floor() != before.floor() {
                self.levels.rotate_left(1);
                let level = (self.level() * 100.0 + 20.0 * (self.time * 1.7).sin().abs()) as u64;
                if let Some(last) = self.levels.last_mut() {
                    *last = level;
                }
            }
        }
        let Some((.., terminal, _)) = &mut self.gfx else {
            return;
        };
        // The list is taken out while its events are handled, and kept.
        let mut events = std::mem::take(&mut self.events);
        let tui = terminal.backend_mut();
        tui.events(input, &mut events);
        let pointer = tui.pointer();
        for event in &events {
            self.event(ctx, event, pointer);
        }
        self.events = events;
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        // Taken out for the frame: drawing reads the desk while the terminal is written.
        let Some((gpu, mut surface, mut painter, mut terminal, world)) = self.gfx.take() else {
            return Ok(());
        };
        let drawn = terminal.draw(|f| self.draw(f)).map(drop);
        let size = surface.size();
        let screen = gpu::Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32);
        let (mut under, mut over) = (Paint::new(screen, 1.0), Paint::new(screen, 1.0));
        self.under(terminal.backend(), &mut under);
        self.over(terminal.backend(), &mut over);
        let shown = surface.frame(&gpu);
        if let Ok(Some(frame)) = &shown {
            let target = (&frame.view, size);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            if self.world {
                world.draw(&gpu, &mut encoder, target, self.time);
            } else {
                let back = terminal.backend().theme().background;
                painter.draw(&gpu, &mut encoder, target, Some(back), &[&under]);
            }
            terminal.backend_mut().render(&mut encoder, target, false);
            painter.draw(&gpu, &mut encoder, target, None, &[&over]);
            gpu.queue.submit([encoder.finish()]);
        }
        let shown = shown.map(|frame| match frame {
            Some(frame) => frame.present(&gpu),
            None => ctx.retry_later(),
        });
        self.gfx = Some((gpu, surface, painter, terminal, world));
        match drawn {
            Ok(()) => Ok(shown?),
            Err(never) => match never {},
        }
    }

    fn status(&self) -> String {
        format!(
            "tab={} playing={} track={} player={} gain={:.2} name={:?} typing={} clicks={}",
            if self.world { "world" } else { "desk" },
            self.playing,
            self.tracks.selected().map_or(0, |t| t + 1),
            self.genres
                .selected()
                .and_then(|g| GENRES.get(g))
                .copied()
                .unwrap_or("none"),
            self.gain,
            self.name,
            self.typing,
            self.clicks
        )
    }
}

/// A 3D view to put text over: a sphere over a chequered plain, marched
/// in the fragment shader, the eye going round it.
struct World {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    srgb: bool,
}

const WORLD: &str = "
struct View { time: f32, aspect: f32, srgb: f32, height: f32 }
@group(0) @binding(0) var<uniform> view: View;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let res = vec2<f32>(view.height * view.aspect, view.height);
    let uv = (p.xy / res * 2.0 - 1.0) * vec2<f32>(view.aspect, -1.0);
    let turn = view.time * 0.3;
    let eye = vec3<f32>(4.0 * sin(turn), 1.6, 4.0 * cos(turn));
    let fwd = normalize(vec3<f32>(0.0, 0.6, 0.0) - eye);
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let dir = normalize(fwd * 1.6 + right * uv.x + cross(right, fwd) * uv.y);
    let sun = normalize(vec3<f32>(0.5, 0.8, 0.3));
    var color = mix(vec3<f32>(0.55, 0.65, 0.8), vec3<f32>(0.1, 0.2, 0.5), clamp(dir.y, 0.0, 1.0));
    // The sphere, radius 1, a little over the plain.
    let centre = vec3<f32>(0.0, 1.0 + 0.2 * sin(view.time), 0.0);
    let oc = eye - centre;
    let b = dot(oc, dir);
    let h = b * b - (dot(oc, oc) - 1.0);
    let ground = -eye.y / dir.y;
    if h > 0.0 {
        let n = normalize(oc + dir * (-b - sqrt(h)));
        color = vec3<f32>(0.84, 0.66, 0.3) * (0.15 + 0.85 * max(dot(n, sun), 0.0));
    } else if dir.y < 0.0 {
        let at = eye + dir * ground;
        let check = (i32(floor(at.x)) + i32(floor(at.z))) & 1;
        let shade = mix(0.12, 0.3, f32(check)) * exp(-0.03 * ground);
        color = mix(color, vec3<f32>(shade, shade, shade * 1.2), exp(-0.02 * ground));
    }
    return vec4<f32>(select(srgb_encode(color), color, view.srgb == 1.0), 1.0);
}";

impl World {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> World {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[post::uniform(0)],
        });
        let module = gpu::wgsl::module(device, "world", &[WORLD]);
        let pipeline = post::pipeline(device, "world", &layout, &module, "fs", format.into());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = post::bind(device, "world", &layout, &[uniform.as_entire_binding()]);
        World {
            pipeline,
            uniform,
            bind,
            srgb: format.is_srgb(),
        }
    }

    fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (view, [w, h]): (&wgpu::TextureView, [u32; 2]),
        time: f32,
    ) {
        let words = [
            time,
            w as f32 / h.max(1) as f32,
            f32::from(u8::from(self.srgb)),
            h as f32,
        ];
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&words));
        let mut pass = post::pass(encoder, "world", view, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::No)?;
    match launch.args.as_slice() {
        [] => {}
        [flag] if flag == "-h" || flag == "--help" => {
            println!(
                "desk [--script WxH[@S]] [--cost]\n--script WxH[@S]: no window and no sound; commands on stdin, frames drawn offscreen on WxH pixels at display scale S, 1 if left out (see window::script).\n--cost: no window and no sound; times the desk's frame stages."
            );
            return Ok(());
        }
        [flag] if flag == "--cost" => return cost::run(),
        [arg, ..] => return Err(format!("unknown argument {arg:?} (try --help)")),
    }
    let config = Config {
        size: [1280.0, 720.0],
        ..Config::new("desk")
    };
    window::launch(config, &launch, || Ok(Desk::new()))
}
