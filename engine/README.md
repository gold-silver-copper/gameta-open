# engine

The engine is eight crates: a window and its loop, views, wgpu, widgets, background work, one sound output, sound
building blocks and seeded randomness. Pixels reach a window only through wgpu (engine/gpu). The physics engines and
ratatui (engine/tui) are opt-in.

```text
engine/window   the window and its loop (winit), input, pointer capture, a fixed-step clock, pacing,
                gamepads (feature "pads"), a headless runner, launch and script mode; window::data: the data
                folder and the cache, kept files (`name value` lines, numbers in range, written whole or not
                at all) and save slots (every file of a kind in one folder, newest first); it draws nothing
engine/view     where a game looks from, on glam and window: one eye (+Y up, yaw 0 along -z turning right,
                pitch up, held short of straight up and down), the mouse's turn with one sensitivity and
                invert (a drag where the platform refuses to hold the pointer), the free-fly camera every
                game has on F10 (view::FLY_KEY), and a chase camera
engine/gpu      wgpu on top of window: a device, a window surface that survives loss, a 2D batch, pictures,
                and helpers (the GPU's time in each pass, frame-time numbers, uploads by byte budget,
                pipelines made off the drawing thread)
audio/play      one sound output per process (play::Out) on the system's audio device (cpal), and WAV files: a
                game's music (play::Render) rendered ahead on its own thread, sound effects (play::Clip) and the game's own synths (play::Source, play::Knob)
audio/dsp       the building blocks of sound, std only: oscillators, noise, filters, reverbs, instruments, ...,
                and the one sample rate (dsp::SR, also play::SR)
engine/ui       widgets on window and gpu, clickable by construction (a widget that draws records its click in
                the same call): text that fits (shrinks or wraps, never cut), button, slider, stepper, list,
                a list and a help sheet over the screen; ui::keep: undo/redo
engine/seed     seeded randomness, no dependencies: one random generator (seed::Rng), a grid cell's own draws
                (seed::cell), value and gradient noise with its slope and layers of it (seed::Noise,
                seed::Fractal), and the small numbers (seed::num: smoothstep, lerp, angles, sRGB, hex colours)
engine/work     work off the drawing thread, no dependencies: a nearest-first build pool (`work::Pool`), one
                thread budget for the process, a value built later on its own thread (`work::Later`), and a
                parallel map

opt-in:
engine/board    the kit for strategy games, on engine/stage's globe and maps: a host with a camera, picking and
                strokes, an embedded Earth, text and widgets over the map, region and field layers, and evidence
                that choices matter (its README)
physics/*       voxphys and xpbd, each standing on its own; vehicles (soft-body bike, buggy, coupé) on xpbd
engine/tui      ratatui in a window, on window and gpu, beside engine/ui: a ratatui backend whose grid of
                cells is one draw call and sends only the cells that changed, keys and mouse as crossterm
                events in cells, and the pixel rect of any ratatui Rect, for raw drawing under or over the text
```

window and gpu make no sound and know no physics: a game takes sound from `audio/play` and builds it from
`audio/dsp`, and picks `physics/voxphys` or `physics/xpbd` itself.

## The loop (engine/window)

A game implements `window::Game` and starts with `window::launch`: it takes `--seed N` and `--script WxH[@S]` off the
command line (`window::Launch`, the rest is the game's) and runs the game in a window, or from commands on stdin with
its frames drawn offscreen (`window::script`) on `WxH` physical pixels of a display of scale `S` (`window::Pixels`;
1 when left out: `--script 3456x2234@2` is a HiDPI laptop's whole screen, with no display). `ui::shot` is one
picture of a `ui::Screen` on such pixels as PNG bytes, with no window, no loop and no script. A scripted game is made inside its run, so it and every thread it
starts have no data folder (`window::data_dir`), and `window::scripted()` is true; a scripted run in which any
command was answered `err` ends in an error. Each frame runs, in order:

1. `frame` once, with the real time since the last frame (at most 0.1 s): menus, camera, HUD.
2. `step` as many times as the game's `window::Clock` says (none without one), at a fixed rate with a limit on how
   many a frame may catch up.
3. `render`, when the window allows a frame: never while it is out of sight, so a hidden window can't stall the
   loop, and the game keeps updating anyway.

Input reaches `frame` and `step` separately: a press stays until a step has read it, so a quick tap is never lost and
never read twice; a press the frame uses up (`Input::take`) never reaches the steps. Key repeat never counts as a
press; typed text and logical keys keep repeats. Mouse motion is two fields: `Input::look` (raw, only while the
pointer is held: what turns a view) and `Input::cursor_delta` (a free cursor's: what moves a hover), so a cursor
crossing the window turns nothing. A press the system makes up as focus comes back is dropped. Losing
focus lets go of everything held. Keys are named by `window::keys` (the code's name, `KeyW`, and a label, `W`).

Pacing (`window::Pace`): a frame timer (eyrie's 60 Hz, keeps its rate and keeps running while hidden), continuous (the compositor sets
the rate), or on demand (the editor: a frame for input, for `Ctx::redraw`, or at a deadline from `Ctx::wake_at`
that holds until it is reached or cancelled).

### Guarantees: frames and their time

What every game on `window` and `gpu` may rely on. Each has a test that fails when it stops holding.

- **The loop never waits for drawing.** Updates run whether or not the window can be drawn; a hidden window is
  never presented to. A stall owes at most the clock's limit of steps and 0.1 s of frame time.
- **A frame timer keeps its rate.** `Pace::Timer` runs an update a period after the last was *due*, so updates
  that start late do not add up to a slower rate; after a stall it goes on from there, with no burst.
- **A game can ask the time a frame has**: `Ctx::budget()`, the display's period (or the game's own timer's when
  longer); 60 Hz in a script. Nothing in the engine assumes 60 Hz.
- **A GPU reading says which frame it is of** (`FrameClock::reading`), on any device and however late it lands;
  the clock never waits for one, and a frame that was begun and dropped costs one reading, not the clock.
- **One control keeps the GPU within a frame**: `gpu::Budget` (below). It begins at the least a game can draw,
  steps up a little at a time, comes down at once when the GPU's clock shows a frame over its share, and acts
  on no reading from before its last change. Without a GPU clock it goes by the frame's time against
  `Ctx::budget()`. A slow machine gets a softer picture, not a long frame. In a scripted run it reads no GPU clock,
  so two runs of one script draw the same frames.
- **Work is sent a slice a frame**: `gpu::Uploads` sends at most its byte budget each frame and hands nothing
  over half sent; `work::Later` makes pipelines off the drawing thread.

What the engine does not do: it cannot split a game's own pass. A pass that can take longer than a frame at its
least (a far march over a whole picture) is the game's to cut into parts, with `gpu::Budget` choosing how many.

`window::Headless` runs the same game with no window on a clock the test moves; `gpu::Picture` renders offscreen
for pictures and tests.

## Helpers for every game (engine/gpu, engine/window)

Small things every game with its own renderer ends up writing. Each is used by at least one game today, named with it.

### Depth for a 3D view: `gpu::depth`

One setup for every game's 3D view: reversed 32-bit float depth with the far plane at infinity (the near plane is
depth 1, the horizon 0), so precision goes where the distance is. A surface lifted a few millimetres off another
(`mesh::lift`) stays in front of it tens of kilometres away; what still fights for depth is two faces in one plane,
which `mesh::check::surface` finds in a test.

```rust
let view_proj = gpu::depth::projection(fov_y, aspect, near) * view;
let depth = gpu::depth::texture(&device, [w, h], samples, wgpu::TextureUsages::empty());
// pipeline: depth_stencil: Some(gpu::depth::state(true, gpu::depth::NEARER)),
// pass:     depth_stencil_attachment: Some(gpu::depth::cleared(&depth)),
let frustum = mesh::Frustum::new(view_proj);  // shapes/mesh: what can be in view
```

`NEARER_OR_SAME` is for a second pass over what is drawn, and for the sky at infinity. Shadow maps keep their own
(ordinary) depth. Used by eyrie.

### The GPU's time in each pass: `gpu::FrameClock`

How long the GPU worked on a frame and on each pass the game names, read back a frame or two later without ever
waiting. Begin the frame's passes through the clock instead of the encoder:

```rust
let mut clock = gpu::FrameClock::new(&gpu.device, &gpu.queue);   // once
// a frame:
clock.begin(&gpu.device, &mut encoder);                           // first in the encoder
let mut pass = clock.render_pass(&mut encoder, "march", &desc);   // was encoder.begin_render_pass(&desc)
// ... draw, drop the pass, more passes (`clock.compute_pass(&mut encoder, "name")` for compute) ...
clock.submit(&gpu, encoder);                                      // was gpu.queue.submit([encoder.finish()])
clock.frame_ms();   // Some(12.1): the whole frame, passes drawn by others (the 2D batch) included
clock.spans_ms();   // [("march", 11.2), ("resolve", 0.6), ("finish", 0.2)]
```

Ask for `wgpu::Features::TIMESTAMP_QUERY` in `Options::optional_features`. Where the device has none, the same calls
begin the same passes and time nothing (`frame_ms` is `None`), so a game has one code path. At most 16 named passes a
frame are timed; passes of one name add up. Used by fractal surf (seven passes; its far march's share of a frame is
held by the march's time) and gunfight (the whole frame).

### How much to draw, to keep within a frame: `gpu::Budget`

A game that can draw less (a smaller picture, fewer rays) asks each frame how much to draw. The budget goes by the
GPU's clock where the device has timestamps and by the frame's time where it has none, against the time a frame
has on this display.

```rust
let mut budget = gpu::Budget::new(0.07);                    // once: the least share the game can draw; it begins there
// each frame drawn (and only those), before drawing:
let load = budget.frame(&clock, ctx.now(), ctx.budget());
let scale = load.sqrt();                                     // a picture `scale` of its full size each side
budget.set_room(0.7);                                        // the GPU's share of a frame (default 0.8)
budget.used();                                               // Some(0.74): the share the last frame read back took
```

Used by fractal surf (the title's march scale; before, its own `Pace`, which counted late against 60 Hz on every
display and took the clock's latest reading on every frame).

### Frame-time numbers and an overlay line: `gpu::Times`

One recorder for whatever a game times: the middle (p50), the slow end (p95) and the worst of each name's last N
values, and one line of text with all of them.

```rust
let mut times = gpu::Times::new(240);          // the last 240 frames
let t = std::time::Instant::now();
// ... the frame's drawing ...
times.since("draw", t);                         // a part of the frame on the CPU
times.push("frame", ms_since_the_last_frame);   // any number of milliseconds
times.gpu(&clock);                              // "gpu" and each named pass, once for each frame read back
paint.text(8.0, 8.0, &times.line(), gpu::rgb(0xffffff));
// ms p50/p95/worst: draw 0.08/0.10/0.95  frame 12.41/13.39/14.22  gpu 12.05/13.05/13.28  march 11.15/12.15/12.38
```

`times.stat("gpu")` gives one name's numbers. Used by fractal surf: with `FRACTAL_SURF_PROF` set it prints the line
every 300 frames, the CPU's parts of a frame beside the GPU's passes.

### A scripted run splits each frame into CPU and GPU (engine/window)

`game --script WxH` answers `frames N` with the whole frame's times as before, then the same frames in two parts:

```text
before  ok frames 300 ms p50 12.28 p95 13.00 max 13.27
after   ok frames 300 ms p50 12.23 p95 12.94 max 13.27 cpu p50 0.18 p95 0.21 max 0.98 gpu p50 12.05 p95 12.74 max 13.09
```

`cpu` is the frame until the game handed its picture over (its update and its drawing calls); `gpu` is the wait from
there until the GPU had finished it. The first three numbers have not moved, so whatever reads `p50`/`p95`/`max` after
`ms` reads what it always did. Every game that draws through `gpu::Surface` gets the split with no change; a run that
draws no pictures answers as before.

### Buffers sent a byte budget a frame: `gpu::Uploads`

A game queues the meshes it has built and sends at most so many bytes of the queue each frame, the most urgent first,
so a big mesh arrives over a few short frames instead of one long one. A queued thing's buffers stay inside the queue
until every byte is written; only then are they handed over, so nothing half sent can be drawn.

```rust
struct Chunk { key: Key, vertices: Vec<Vertex>, indices: Vec<u32> }
impl gpu::Upload for Chunk {
    fn parts(&self) -> impl Iterator<Item = (wgpu::BufferUsages, &[u8])> {   // asked every frame: no allocation
        [(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.vertices)),
         (wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&self.indices))].into_iter()
    }
}
let mut uploads = gpu::Uploads::new();
uploads.push(&gpu.device, distance_to_the_player, chunk);          // a lower rank goes sooner
for (chunk, buffers) in uploads.drain(&gpu.queue, 4 << 20) {       // each frame: up to 4 MB
    // buffers[0] the vertices, buffers[1] the indices (None for a part with no bytes): all there, draw them
}
uploads.retain(|chunk| still_wanted(chunk.key));                   // drop what the player left behind
uploads.rank(|chunk| distance_now(chunk.key));                     // the player moved
```

Writes are whole words (4 bytes): a part's last odd bytes go up, and count against the budget, as one word. No
pooling: making a buffer was measured at about a microsecond (GTX 1060); the bytes are the cost. Used by cathedra (its cells, 4 MB a frame).

### Pipelines made off the drawing thread: `work::Later`

A pass's shaders can take seconds to compile the first time a machine sees them. Made in `open` or in a frame they
freeze the picture that long; made on a thread of their own, the game draws its menu and asks each frame.

```rust
// before, in open:   let renderer = Renderer::new(&gpu, format, size);
let theirs = gpu.clone();
let mut renderer = work::Later::new("world passes", move || Renderer::new(&theirs, format, size));
// each frame:
match renderer.get() {                  // never waits
    Some(r) => r.draw(..),
    None => { /* the menu or a loading screen; `renderer.failed()` says it will never come */ }
}
```

`wait()` is for a run that must show the same picture every time. Used by fractal surf: the title is drawn while the
world's passes are made, and a picture of a world (a script's shot) waits for them. wgpu's own pipeline cache (saved to disk for drivers that keep none) is
not here: making one is an `unsafe` call, which the workspace forbids.

## ratatui in a window (engine/tui)

An app or a game that asks for `tui` lays its screen out with ratatui's widgets and draws it in its own window.
ratatui and crossterm's event types come from it
(`tui::ratatui`, `tui::crossterm`).

```rust
// open:   a terminal for the surface, its grid fitted to the window at a dot of 2 pixels
let mut terminal = tui::terminal(&gpu, surface.format(), tui::Theme::default());
tui::fit(&mut terminal, gpu::Rect::new(0.0, 0.0, w, h), 2);           // again in `resized`
// frame:  what the player did, as a terminal reports it, into the app's own list; a click is tested
//         against the areas laid out
terminal.backend_mut().events(input, &mut events);
for event in &events {
    if let Event::Mouse(m) = event
        && m.kind == MouseEventKind::Down(MouseButton::Left)
        && play.contains((m.column, m.row).into()) { /* play */ }
}
// render: a ratatui frame, then raw drawing under it, the grid, raw drawing over it
let _ = terminal.draw(|f| f.render_widget(Paragraph::new("play").block(Block::bordered()), play));
let lanes = terminal.backend().pixels(timeline);                      // a ratatui Rect in pixels
painter.draw(&gpu, &mut encoder, target, Some(background), &[&notes_and_playhead]);
terminal.backend_mut().render(&mut encoder, target, false);           // one pass, one draw call
painter.draw(&gpu, &mut encoder, target, None, &[&drag_ghost]);
```

- The grid is a texture a cell a texel beside an atlas of glyphs, drawn as one triangle. `Terminal::draw` hands
  over only the cells that changed; each run of rows with changes goes up in one write (a counter at the top and
  a playhead at the bottom are two small writes), and an unchanged screen sends nothing.
- Letters are the engine's 5x9 font in a 6x11-dot cell at a whole dot size; blocks, box-drawing lines and braille
  are drawn in pixels and meet with no seam; what the font cannot show whole (a letter with a combining mark) is `?`.
  A cell with no background (`Color::Reset`) shows what is under the text; a `tui::Theme` says what the named and
  the indexed colours are, each with its own opacity (a tinted panel over a 3D view).
- Keys come going down, repeating and coming up (`KeyEventKind`: act on `Press`); a mouse press is reported at the
  cell it was made on. `Tui::pointer()` is the pointer in cells with the part of a cell, for a fader or a scrub
  that moves by pixels, and `None` once it has left the window.

- With no GPU (a test, a script that takes no pictures) an app lays the same frame out on ratatui's own
  `TestBackend` and reads its events from a `tui::Cells`: the grid's place in the window and the player's input in
  cells, as a `Tui` has them, so a click lands on the cell it would land on in a window.

- `tui::Canvas` is what a `window::Game` drawn in cells holds for all of that: it opens the surface (or, with no
  GPU, the test backend), sizes the grid to the window, gives the frame's events and draws a frame (`cells`, then
  `present` with what is drawn in pixels under and over the text). `tui::roles` is one palette for such apps: every
  colour a role that means one thing in each of them (surfaces, text, the accent, a key, live, hot, danger, mute, solo).

`cargo run --release -p desk` (apps/desk) shows all of it: a table, a list, a meter, a fader, a text field, a
timeline drawn in pixels inside a ratatui block, and a text panel over a 3D view. `cargo run --release -p desk --
--cost` prints what a frame costs.

Details: each crate's `src/lib.rs`.
