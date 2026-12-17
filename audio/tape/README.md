# tape

Tape in the song engine. Std, `dsp`, `song` and `mixer` only.

- **`Deck`**: a node whose plays are notes. Its reel is given (`Reel`, or `capture` of a song rendered off the audio
  thread, which a seek finds whole), or recorded inside the song from its two inputs by a note of its own (read, then
  write, every frame; a seek clears it, as a fresh deck has heard nothing). A play (`Take`) reads a stretch of the reel
  forward or reversed, at its speed and the fit (the song's tempo over the material's), with a speed shape
  (`Speed::Steady`, a `Bend` of up to eight points, a `Brake` that ends in silence), struck once, evenly or as a drill,
  gated, in a grain cloud (`Cloud`: size, density, spray, pitch, alignment), by a sinc whose cut-off follows the speed
  or by the one cubic, with soft edges by default and a choke group. Every shape is a closed form of the play's age,
  so a play entered late is exactly that play at its age. Ports per play: `PITCH` (semitones, read at the strike),
  `GAIN` (dB) and `SCRUB` (seconds of reel), both through the release. Class: an effect, whose dry self plays each
  play straight.
- **`Material`**: a reel on a deck with its own clock (`TapeBeat`) and its strokes (the notes that performed it, each
  named). `grid` cuts it into `Slice`s that start on their strokes; `straight` makes a `Phrase` that plays them a step
  each; pure operations (`take`, `swap`, `hold`, `reverse`, `pitch`, `repeat`, `drill`, `brake`, `bend`, `grains`,
  `gate`, `rest`, `layer`) change it; `write` places it in a song, fitted, and returns what is `Heard` (each play's
  place, what was struck on it, and its `Move`s) for the rest of the band to answer. Writing refuses a cut of another
  material and a play of material not recorded when it starts.

The laws are in `src/tests.rs`.
