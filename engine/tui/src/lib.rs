//! ratatui in a gameta window: a ratatui [`Backend`] that draws its cells
//! with engine/gpu, for an app that is a screen of text or a game that
//! wants a text panel over its world.
//!
//! The grid lives on the GPU as one small texture (a cell is its glyph, its
//! two colours and its marks) beside an atlas of glyphs, and the whole grid
//! is one triangle: one draw call, whatever is on it. ratatui hands
//! [`Backend::draw`] only the cells that changed; they are written to a copy
//! on the CPU, and [`Backend::flush`] sends them: each run of rows with
//! changes, from its first changed column to its last. A screen that did
//! not change sends nothing. Nothing here allocates once every glyph in
//! use has been seen.
//!
//! # An app
//!
//! ```no_run
//! # use tui::ratatui::widgets::{Block, Paragraph};
//! # use tui::crossterm::event::{Event, MouseButton, MouseEventKind};
//! # fn f(ctx: &mut window::Ctx, input: &window::Input) -> Result<(), gpu::GpuError> {
//! // In `Game::open`:
//! let (gpu, mut surface) = gpu::Surface::open(ctx, &gpu::Options::default())?;
//! let mut terminal = tui::terminal(&gpu, surface.format(), tui::Theme::default());
//! let [w, h] = surface.size().map(|v| v as f32);
//! tui::fit(&mut terminal, gpu::Rect::new(0.0, 0.0, w, h), 2); // again when the window is resized
//! let mut events = Vec::new(); // kept by the app
//!
//! // In `Game::frame`: what the player did, as a terminal reports it. A
//! // click is tested against the areas the last frame laid out.
//! let mut button = tui::ratatui::layout::Rect::default();
//! terminal.backend_mut().events(input, &mut events);
//! for event in &events {
//!     if let Event::Mouse(m) = event
//!         && m.kind == MouseEventKind::Down(MouseButton::Left)
//!         && button.contains((m.column, m.row).into())
//!     { /* play */ }
//! }
//!
//! // In `Game::render`: a ratatui frame, then the grid into the window.
//! let _ = terminal.draw(|frame| {
//!     button = tui::ratatui::layout::Rect::new(2, 1, 8, 3);
//!     frame.render_widget(Paragraph::new("play").block(Block::bordered()), button);
//! });
//! let Some(frame) = surface.frame(&gpu)? else { return Ok(()) };
//! let mut encoder = gpu.device.create_command_encoder(&Default::default());
//! terminal.backend_mut().render(&mut encoder, (&frame.view, surface.size()), true);
//! gpu.queue.submit([encoder.finish()]);
//! frame.present(&gpu);
//! # Ok(()) }
//! ```
//!
//! # The rules
//!
//! - **Cells**: the engine's 5x9 font in a cell 6 dots wide and 11 high
//!   ([`CELL`]), a dot a whole number of pixels ([`fit`]), so letters
//!   are sharp at any size. Blocks, box-drawing lines and braille are
//!   drawn in pixels and meet from cell to cell with no seam. What the
//!   font cannot show whole is `?`: a character it lacks, and a letter
//!   with a combining mark (never the bare letter). A character two cells
//!   wide takes two.
//! - **Colours**: a [`Theme`] says what `Color::Reset`, the sixteen named
//!   colours and the indexed ones are, each with its own opacity
//!   ([`set_theme`] changes it). Bold, dim, underlined, crossed out,
//!   reversed and hidden are drawn; italic and blinking are not.
//! - **Not everything is cells**: a cell with no background
//!   (`Color::Reset`) is see-through; one with an opaque background hides
//!   what is under it, whatever its text's opacity. Reversed text there
//!   has its letters in the theme's background, as in a terminal. [`Tui::render`] draws over what the
//!   picture holds (a 3D view, a `gpu::Paint` of smooth meters and
//!   waveforms) unless it is asked to clear it, and more can be drawn over
//!   the text afterwards. [`Tui::pixels`] gives the pixel rect of any area
//!   ratatui laid out, so raw drawing lines up with the text.
//! - **The flat look** ([`flat`]): surfaces told apart by tone, buttons as
//!   filled runs of cells, a dialog raised over a dimmed screen, and the
//!   codes of a hint mode, made from what each place is. No borders. Its
//!   colours are roles ([`roles`]): one palette for every app drawn so.
//! - **An app in a window** ([`Canvas`]): what a `window::Game` drawn in
//!   cells holds to open, size, read and draw them, with a GPU or (a
//!   test, a script that takes no pictures) with none.
//!   An app that is one screen of cells says so ([`App`]) and is a
//!   `window::Game` as it is ([`Shell`]).
//! - **Input** ([`Tui::events`]): crossterm's `Event`s made from the
//!   window's input: keys going down, repeating and coming up (handle
//!   `KeyEventKind::Press`), mouse presses and releases where they were
//!   made, moves, drags and the wheel, a new size, focus. An app tests a
//!   click against the `Rect`s it laid out, as in a terminal.
//!   [`Tui::pointer`] is the pointer in cells with the part of a cell,
//!   for a fader or a scrub that moves by pixels, and `None` once the
//!   pointer has left the window (nothing is hovered). crossterm is here
//!   for these types alone, built without its `derive-more` and
//!   `bracketed-paste` features: match on the variants (`Event::is_key`
//!   and `Event::Paste` are not there).

mod app;
mod canvas;
#[cfg(target_family = "wasm")]
pub mod crossterm;
mod events;
pub mod flat;
mod glyphs;
mod grid;
pub mod roles;

pub use app::{App, Shell};
pub use canvas::Canvas;
#[cfg(not(target_family = "wasm"))]
pub use crossterm;
pub use glyphs::{CELL, MAX_DOT};
pub use grid::Theme;
pub use ratatui;

use crate::crossterm::event::Event;
use glyphs::Atlas;
use gpu::{Gpu, post, wgpu};
use grid::Grid;
use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Rect, Size};
use std::convert::Infallible;

const SHADER: &str = include_str!("tui.wgsl");

/// A ratatui terminal on a [`Tui`].
pub type Terminal = ratatui::Terminal<Tui>;

/// A ratatui terminal that draws into pictures of `format` (a surface's)
/// in `theme`'s colours. It has no cells until [`fit`].
pub fn terminal(gpu: &Gpu, format: wgpu::TextureFormat, theme: Theme) -> Terminal {
    let Ok(terminal) = ratatui::Terminal::new(Tui::new(gpu, format, theme));
    terminal
}

/// Lays `terminal`'s grid over `area` of the picture it is drawn into
/// (pixels), with dots of `dot` pixels (1..=[`MAX_DOT`]): as many whole
/// cells as fit, centred in what is left over. Call it when the window
/// opens, when it is resized, and when the dot changes. When the number of
/// columns or rows changes every cell is blank, and ratatui draws them all
/// at its next `draw` (also when the size is back to what it last saw).
pub fn fit(terminal: &mut Terminal, area: gpu::Rect, dot: u32) {
    if terminal.backend_mut().fit(area, dot) {
        again(terminal);
    }
}

/// Changes `terminal`'s colours; ratatui draws every cell at its next `draw`.
pub fn set_theme(terminal: &mut Terminal, theme: Theme) {
    terminal.backend_mut().grid.set_theme(theme);
    again(terminal);
}

/// Has ratatui forget what it drew, so its next frame sends every cell.
fn again(terminal: &mut Terminal) {
    let Ok(()) = terminal.clear();
}

/// A grid's place in a window and what the player did on it, with no GPU
/// and no picture: for an app run where nothing is drawn (a test, a script
/// that takes no pictures). The app lays its frame out on one of ratatui's
/// own backends of [`Cells::size`] (`ratatui::backend::TestBackend`) and
/// reads its events here, as it reads them from a [`Tui`] in a window.
pub struct Cells {
    grid: Grid,
    events: events::Events,
}

impl Default for Cells {
    fn default() -> Cells {
        Cells {
            grid: Grid::new(Theme::default()),
            events: events::Events::default(),
        }
    }
}

impl Cells {
    /// As [`fit`]: the grid over `area` (pixels) with dots of `dot`
    /// pixels. True when the number of columns or rows changed.
    pub fn fit(&mut self, area: gpu::Rect, dot: u32) -> bool {
        self.grid.fit(area, dot)
    }

    /// Columns and rows.
    pub fn size(&self) -> Size {
        let [cols, rows] = self.grid.size();
        Size::new(cols, rows)
    }

    /// As [`Tui::pixels`].
    pub fn pixels(&self, area: Rect) -> gpu::Rect {
        self.grid.pixels(area)
    }

    /// As [`Tui::events`].
    pub fn events(&mut self, input: &window::Input, out: &mut Vec<Event>) {
        self.events.read(input, &self.grid, out);
    }

    /// As [`Tui::pointer`].
    pub fn pointer(&self) -> Option<[f32; 2]> {
        self.events.pointer(&self.grid)
    }
}

/// The ratatui backend: the grid of cells, its glyphs, and their copies on
/// the GPU. Reached through [`ratatui::Terminal::backend_mut`].
pub struct Tui {
    gpu: Gpu,
    grid: Grid,
    atlas: Atlas,
    events: events::Events,
    cursor: Position,
    cursor_shown: bool,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    /// The uniform's words as last sent.
    sent: [u32; 8],
    cells: wgpu::TextureView,
    glyphs: wgpu::TextureView,
    bind: wgpu::BindGroup,
    srgb: bool,
    uploaded: u64,
}

impl Tui {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, theme: Theme) -> Tui {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tui"),
            entries: &[
                post::uniform(0),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    ..post::picture(1, false)
                },
                post::picture(2, false),
            ],
        });
        let module = gpu::wgsl::module(device, "tui", &[SHADER]);
        let target = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipeline = post::pipeline(device, "tui", &layout, &module, "fs", target);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tui grid"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grid = Grid::new(theme);
        let atlas = Atlas::new(1);
        let cells = cells_texture(device, grid.size());
        let glyphs = glyphs_texture(device, atlas.size());
        let bind = bind(device, &layout, &uniform, &cells, &glyphs);
        Tui {
            gpu: gpu.clone(),
            grid,
            atlas,
            events: events::Events::default(),
            cursor: Position::ORIGIN,
            cursor_shown: false,
            pipeline,
            layout,
            uniform,
            // No grid has a dot of 0: the first flush sends the uniform.
            sent: [0; 8],
            cells,
            glyphs,
            bind,
            srgb: format.is_srgb(),
            uploaded: 0,
        }
    }

    /// [`fit`]'s work here; true when the number of columns or rows changed.
    fn fit(&mut self, area: gpu::Rect, dot: u32) -> bool {
        let device = &self.gpu.device;
        let was = self.atlas.size();
        self.atlas.set_dot(dot);
        let resized = self.grid.fit(area, dot);
        if resized {
            self.cells = cells_texture(device, self.grid.size());
        }
        if self.atlas.size() != was {
            self.glyphs = glyphs_texture(device, self.atlas.size());
        }
        if resized || self.atlas.size() != was {
            self.bind = bind(
                device,
                &self.layout,
                &self.uniform,
                &self.cells,
                &self.glyphs,
            );
        }
        resized
    }

    pub fn theme(&self) -> &Theme {
        self.grid.theme()
    }

    /// The size of a dot in pixels.
    pub fn dot(&self) -> u32 {
        self.grid.dot()
    }

    /// The pixels `area` covers in the picture the grid is drawn into:
    /// where raw drawing under or over the text goes to line up with what
    /// ratatui laid out.
    pub fn pixels(&self, area: Rect) -> gpu::Rect {
        self.grid.pixels(area)
    }

    /// The pixel `px` in cells, with the part of a cell (2.5 is the
    /// middle of the third column or row); outside the grid it is under 0
    /// or past the grid's size.
    pub fn at(&self, px: [f32; 2]) -> [f32; 2] {
        self.grid.at(px)
    }

    /// What `input` (a frame's) says happened, into `out` (emptied
    /// first; an app keeps one list and hands it in each frame, so reading
    /// events allocates nothing), in order, as a terminal reports it:
    ///
    /// - `Resize`, `FocusGained`, `FocusLost`.
    /// - `Key`, with its `kind`: `Press`, `Repeat` while it is held, and
    ///   `Release`. **Act on `Press` (and `Repeat` where holding should
    ///   repeat)**: a handler that ignores `kind` sees every key three
    ///   ways. A key that types gives the character typed (a composed one
    ///   whole); any other its name.
    /// - Each key and click carries the modifiers held at its moment.
    /// - `Mouse`: `Down` and `Up` at the cell where the button went down
    ///   or up, `Moved`, `Drag` while a button is down, `ScrollUp`,
    ///   `ScrollDown`, `ScrollLeft` and `ScrollRight` a line. A press
    ///   outside the grid is not reported; a drag that began inside goes
    ///   on along the grid's edge until its `Up`.
    ///
    /// Call it once a frame.
    pub fn events(&mut self, input: &window::Input, out: &mut Vec<Event>) {
        self.events.read(input, &self.grid, out);
    }

    /// Where the pointer is, in cells with the part of a cell (see
    /// [`Tui::at`]): what a fader or a scrub follows between cells, and
    /// `None` when it is not over the window. Outside the grid it is under
    /// 0 or past the size: for the cell under it use [`Tui::hovered`]. A
    /// fader that should not jump under the pointer keeps its grab: on
    /// `Down` remember its value less the pointer's place along it, and in
    /// a drag set it to the pointer's place plus that.
    pub fn pointer(&self) -> Option<[f32; 2]> {
        self.events.pointer(&self.grid)
    }

    /// The cell under the pointer, for what is hovered; `None` when the
    /// pointer is over no cell (off the grid or off the window).
    pub fn hovered(&self) -> Option<Position> {
        self.events.hovered(&self.grid)
    }

    /// Draws the cell in column `x` of row `y` `by` eighths of a dot off
    /// its place, across and down, at the most its own size, until it is
    /// told otherwise; the cells it covers show round it. Clicks land
    /// where the cell belongs.
    pub fn nudge(&mut self, x: u16, y: u16, by: [i32; 2]) {
        self.grid.nudge(x, y, by);
    }

    /// Every byte sent to the GPU so far (cells, glyphs, the grid's place).
    pub fn uploaded(&self) -> u64 {
        self.uploaded
    }

    /// Sends what changed since the last time: new glyphs, the box round
    /// the changed cells, and the grid's place if it moved.
    fn upload(&mut self) {
        let queue = &self.gpu.queue;
        let mut write =
            |picture: &wgpu::TextureView, bytes: &[u8], row: u32, at: [u32; 2], size: [u32; 2]| {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: picture.texture(),
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: at[0],
                            y: at[1],
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                );
                self.uploaded += bytes.len() as u64;
            };
        let [across, down] = self.atlas.size();
        let glyph = self.grid.cell();
        for fresh in self.atlas.fresh() {
            let (at, size) = match fresh {
                None => ([0; 2], [across, down]),
                Some(slot) => (self.atlas.origin(*slot), glyph),
            };
            let first = (at[1] * across + at[0]) as usize;
            let last = first + ((size[1] - 1) * across + size[0]) as usize;
            let bytes = self.atlas.pixels().get(first..last).unwrap_or_default();
            write(&self.glyphs, bytes, across, at, size);
        }
        self.atlas.sent();
        let row = u32::from(self.grid.size()[0]) * 16;
        while let Some(span) = self.grid.sent() {
            let bytes = bytemuck::cast_slice(self.grid.words(span));
            let (at, size) = (
                [span.x, span.y].map(u32::from),
                [span.w, span.h].map(u32::from),
            );
            write(&self.cells, bytes, row, at, size);
        }
        let [x, y] = self.grid.origin();
        let [w, h] = self.grid.cell();
        let cursor = if self.cursor_shown {
            [self.cursor.x, self.cursor.y].map(u32::from)
        } else {
            [u32::MAX; 2]
        };
        let words = [
            x,
            y,
            w,
            h,
            cursor[0],
            cursor[1],
            self.grid.dot(),
            u32::from(self.srgb) | (u32::from(self.grid.moving()) << 1),
        ];
        if words != self.sent {
            self.sent = words;
            queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&words));
            self.uploaded += 32;
        }
    }

    /// Records drawing the grid into `view` (`size` pixels): over what is
    /// there, or with `clear` over the theme's background. One pass, one
    /// draw call. Cells with no background show what is under them.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (view, size): (&wgpu::TextureView, [u32; 2]),
        clear: bool,
    ) {
        self.upload();
        let clear = clear.then(|| {
            let c = self.grid.theme().background;
            let [r, g, b, a] = if self.srgb { c.linear() } else { c.encoded() }.map(f64::from);
            wgpu::Color { r, g, b, a }
        });
        let mut pass = post::pass(encoder, "tui", view, clear);
        // The grid's pixels that are in the picture.
        let [x, y] = self.grid.origin();
        let [cols, rows] = self.grid.size().map(u32::from);
        let [cw, ch] = self.grid.cell();
        let w = (cols * cw).min(size[0].saturating_sub(x));
        let h = (rows * ch).min(size[1].saturating_sub(y));
        if w == 0 || h == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_scissor_rect(x, y, w, h);
        pass.draw(0..3, 0..1);
    }
}

/// A texture to read in the shader and to write bytes into.
fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    gpu::texture(device, label, size, 1, format, usage)
}

/// A texel a cell: the four words of [`grid::Word`].
fn cells_texture(device: &wgpu::Device, size: [u16; 2]) -> wgpu::TextureView {
    let size = size.map(u32::from);
    texture(device, "tui cells", size, wgpu::TextureFormat::Rgba32Uint)
}

/// The atlas's coverage, a byte a pixel.
fn glyphs_texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    texture(device, "tui glyphs", size, wgpu::TextureFormat::R8Unorm)
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    cells: &wgpu::TextureView,
    glyphs: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let resources = [
        uniform.as_entire_binding(),
        wgpu::BindingResource::TextureView(cells),
        wgpu::BindingResource::TextureView(glyphs),
    ];
    post::bind(device, "tui", layout, &resources)
}

impl Backend for Tui {
    type Error = Infallible;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Infallible>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        for (x, y, cell) in content {
            self.grid.put(x, y, cell, &mut self.atlas);
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Infallible> {
        self.cursor_shown = false;
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Infallible> {
        self.cursor_shown = true;
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Infallible> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Infallible> {
        self.cursor = position.into();
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Infallible> {
        self.grid.clear();
        Ok(())
    }

    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Infallible> {
        let [cols, rows] = self.grid.size();
        let Position { x, y } = self.cursor;
        let cells = (0..rows).flat_map(|r| (0..cols).map(move |c| (c, r)));
        let erased: &dyn Fn(u16, u16) -> bool = match clear_type {
            ClearType::All => &|_, _| true,
            ClearType::AfterCursor => &|c, r| r > y || (r == y && c >= x),
            ClearType::BeforeCursor => &|c, r| r < y || (r == y && c <= x),
            ClearType::CurrentLine => &|_, r| r == y,
            ClearType::UntilNewLine => &|c, r| r == y && c >= x,
        };
        for (c, r) in cells.filter(|&(c, r)| erased(c, r)) {
            self.grid.erase(c, r);
        }
        Ok(())
    }

    fn size(&self) -> Result<Size, Infallible> {
        let [cols, rows] = self.grid.size();
        Ok(Size::new(cols, rows))
    }

    fn window_size(&mut self) -> Result<WindowSize, Infallible> {
        let [cols, rows] = self.grid.size();
        let [w, h] = self.grid.cell();
        let pixels = |cells: u16, px: u32| (u32::from(cells) * px).min(u32::from(u16::MAX)) as u16;
        Ok(WindowSize {
            columns_rows: Size::new(cols, rows),
            pixels: Size::new(pixels(cols, w), pixels(rows, h)),
        })
    }

    fn flush(&mut self) -> Result<(), Infallible> {
        self.upload();
        Ok(())
    }
}

/// The cells of `buffer` as text: its rows, top to bottom, a line each.
/// What a test reads a screen laid out on ratatui's test backend by.
pub fn text(buffer: &ratatui::buffer::Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            out += buffer.cell((x, y)).map_or(" ", |c| c.symbol());
        }
        out.push('\n');
    }
    out
}
