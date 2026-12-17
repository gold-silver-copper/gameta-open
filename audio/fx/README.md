# fx

Effect nodes for the song engine. One generic adapter, `Fx<R>`, turns any
DSP part (`dsp::Part`) into a node: its ports are the part's parameter table
(audio-rate parameters read a value a frame, block-rate ones one a quantum),
its latency is the part's (the song's graph aligns every other path to it), it
reports dormant when the part is quiet (so skipping it is unobservable), a part
that makes a control signal (the follower) has it as a modulation output, a
keyed part (the compressor, the gate) takes a sidechain on the inputs past its
own when built `keyed()`, and onset edges reach the part on their own frame,
after that frame's clock and values (the ducker). The part is driven by
`dsp::Driven`, which holds every value to its range, so a node and a direct
caller hear the same part.

Each node has a class, kept in the song's compiled graph (`song::Class`) for a
render with the effects left out (`song::Song::dry`): a stage that sets the
balance (level and pan, width, dynamics, equalisation) is `Mix` and stays; one
that colours, moves, cuts or places the sound (drive, filters, gates, delays,
rooms, modulation, tape, amps, sends) is `Effect` and is left out. Left out,
an effect is its part's dry twin (below): what passes it, late by its latency,
turned as its crossover turns; a send's twin is silence, so a return it feeds
is silent. A song keeps an effect that is part of an instrument's sound (a
guitar's amp) with `SongBuilder::keep_dry`.

Parts with a free-running clock (the room's wander; the chorus's, phaser's and
ensemble's sweeps) run on engine time: on through a seek or a loop, as a
hardware unit's would. A sweep locked to the song is a song-clock source (a
curve or an oscillator) bound to a port.

Registering an effect is one line, in any crate, of any part, a composition of
other crates' parts included. It defines a recipe type with the node's typed
ports:

```rust
use song::{Curve, NodeId, SongBuilder};

fx::effect!(pub Room = dsp::Reverb, Effect, dsp::Reverb::new; DECAY: Seconds, SIZE: Ratio);
fx::effect!(
    WetDrive = dsp::WetDry<dsp::Drive>, Effect, |r| dsp::WetDry::new(dsp::Drive::new(r));
    DRIVE: Ratio = dsp::WetDry::inner(dsp::Drive::DRIVE),
    MIX: Ratio = dsp::WetDry::<dsp::Drive>::MIX
);

fn add_room(s: &mut SongBuilder) {
    let room = s.add_as(NodeId(3), Room::new());
    s.bind(room, Room::DECAY, Curve::constant(4.0));
}
```

A port in the wrong unit does not compile. A part inside a composition that
the registration does not name is still reachable: `fx::port::<R, _>(key)`.

A path beside a drive or a width that is to sum with it (the parallel drive
bus: `source -> Drive` and `source -> DriveDry` into one sum) goes through the
part's **dry twin**, registered as a node of its own: `DriveDry`,
`StereoDriveDry`, `WidthDry`, each given the part's `CROSSOVER`. Their
crossovers turn the phase even when neutral (an all-pass); a plain dry path
beside them cancels at the crossover, and the twin sums with them coherently
there and everywhere (a neutral drive is its twin, bit for bit). Every other
part's twin is a plain delay of its latency, which the graph adds by itself.
`dsp::WetDry` mixes a part with its twin for the same reason.

The desk (`fx::desk`) is ordinary graph made of these nodes, in library
functions: `master(...)` (low cut, low shelf, glue, a clip at twice the rate,
a true-peak limiter at the ceiling), and `Desk`: the master, a room and an
echo returning into it, and a strip a track (`Desk::track`): low-mono under
120 Hz (the side's low band taken out), a ducker that onsets press down with
no lag (`Desk::duck_by`: a kick's on a bass), a fader (level, pan), then sends
into the room and the echo. Every piece is a node the song can drive, replace
or take out.

| Node | Part | Channels | Class |
|---|---|---|---|
| `Drive`, `StereoDrive` | `dsp::Drive` | 1, 2 | effect |
| `Filter` | `dsp::Svf` (low-pass) | 1 | effect |
| `Ladder` | `dsp::Ladder` | 1 | effect |
| `Echo` | `dsp::Echo` | 2 | effect |
| `Room` | `dsp::Reverb` | 2 | effect |
| `Crush` | `dsp::Crush` | 1 | effect |
| `Both<R>` | `dsp::Stereo<R's part>`: any mono kind on a stereo pair, its ports `Both::port(R::KEY)` | 2 | `R`'s |
| `Phaser`, `Chorus`, `Ensemble` | `dsp::Phaser`, `dsp::Chorus`, `dsp::Ensemble` | 2 | effect |
| `Tape` | `dsp::Tape` | 1 | effect |
| `Amp`, `Rig` | `dsp::Amp`, `dsp::Rig` (amp into cab) | 1 | effect |
| `DriveDry`, `StereoDriveDry`, `WidthDry` | the dry twins `dsp::DriveDry`, `dsp::Stereo<DriveDry>`, `dsp::WidthDry` | 1, 2, 2 | mix |
| `Band` | `dsp::Biquad` (a bell) | 1 | mix |
| `Gate` | `dsp::Gate` (keyable) | 2 | effect |
| `Width` | `dsp::Width` | 2 | mix |
| `Compressor` | `dsp::Compressor` (keyable) | 2 | mix |
| `Follower` | `dsp::Follower` (a control signal) | 2 | mix |
| `Ducker` | `dsp::Ducker` (onsets) | 2 | mix |
| `Utility` | `dsp::Utility` | 2 | mix |
| `Limiter` | `dsp::Limiter` | 2 | mix |
| `Master` | `dsp::Master` (the master chain) | 2 | mix |
| `Send` | `dsp::Send` (a utility whose dry twin is silence) | 2 | effect |
| `StereoRig` | `dsp::Stereo<dsp::Rig>` (an amp and cab a side) | 2 | effect |
