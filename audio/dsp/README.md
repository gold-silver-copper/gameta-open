# dsp

The building blocks of sound for the new engine. The instruments in
`audio/instruments` use these parts. This crate uses only the standard library.

Every block:
- works in `f32` at a sample rate you give it (`rate`, Hz), so it sounds the
  same at 44.1, 48 or 96 kHz;
- takes or makes one sample per call and **never allocates while
  processing** (buffers are made when the block is built);
- is deterministic: anything random takes a seed and repeats exactly.

Every processor (filters, shapers, delays, dynamics, reverbs, the amp) has one
shape, the **part** (`Part`): a sample type (mono `f32` or a
coupled stereo `[f32; 2]`), a parameter table (name, unit, range, default and
rate class each: `Audio`, may change every sample; `Block`, its cost paid at
most once a call), `set` and `track` to take values (finite and in range: the
caller cleans them once), `run` for one frame, `reset` to clear every bit of
state in place, `quiet` (every bit of state is zero), and `LATENCY` in whole
frames, true by measurement. Free-running clocks (a reverb's wander, a
chorus's sweep) are functions of the absolute frame `clock` gives. `Driven`
runs a part over a slice of any length with each parameter a constant (a
comparison a call, then a bare loop) or one value a frame. Parts combine:
`Stereo`, `Series`, `WetDry` (the dry path delayed by the part's latency),
`Oversampled` (the one resampler, a stated decimation phase, 48 whole frames
of latency), their parameter tables joined. There is one delay ring (`Ring`,
mirrored so every window is one slice) with one fractional reader (four-point
Lagrange, the one cubic, which the reader of recorded sound shares), and one resampler.

| Module | Blocks | What for |
|---|---|---|
| `osc` | `Phase` (one phase read as any wave), `Osc` + `Wave::{Sine, Saw, Square, Pulse, Triangle}`, `saw`/`square`/`pulse`/`triangle`/`blep`/`blamp`, `sin_turns`, `Unison` | Band-limited (PolyBLEP) classic waves; a cheap accurate sine; a drifting stereo unison of two to seven voices (seeded start phases, power-curve detune, slow analog drift, mono under 150 Hz) |
| `noise` | `White`, `Pink` | Seeded noise: flat, -3 dB/octave |
| `env` | `Adsr` | ADSR (linear or exponential, retimable, readable level), timed to the sample |
| `part` | `Part`, `Frame`, `Param`, `Rate`, `Table`, `Key`, `params!`, `Driven`, `Control`, `Io` | The one shape of DSP and the one way to drive it over a slice (see above) |
| `ring` | `Ring` | The one delay ring: mirrored, so every window is one slice; written ahead and into the past for waveguides; the one fractional reader |
| `read` | `cubic`, `Sinc` | The one reader of recorded sound: a channel read between its frames by the one cubic, or by a Kaiser-windowed sinc (32 taps) whose cut-off falls with the speed it is read at (up to 8×), so a tape sped up does not fold its top back; both exact on the frames |
| `resample` | `Resampler` | The one resampler: N times up and back down through one Kaiser-windowed sinc, 48 whole frames, decimation phase 0 |
| `combine` | `Stereo`, `Series`, `WetDry`, `Oversampled`, `Identity`, `Late` | Parts made of parts, their tables joined and their latencies added |
| `filter` | `Biquad` (every RBJ response and a Linkwitz-Riley all-pass, by `Mode`; `gain_at`; a bell is a parametric EQ band), `KWeighting`, `OnePole`, `Svf` (`SvfMode`; `outputs` gives every mode), `Ladder`, `DiodeLadder`, `Acid` | RBJ biquads in double precision; a state-variable filter and the zero-delay-feedback transistor and TB-303 diode ladders whose cutoff and resonance move every sample; the 303's accent and slide |
| `smooth` | `Smoother`, `coef`, `lerp` | Parameter glides that never click |
| `delay` | `Echo` | A stereo echo: smoothed time, a high- and low-passed feedback path, repeats kept on their side or bounced between them |
| `reverb` | `Reverb` | A 16-line feedback delay network, stereo in and out, with a pre-delay, eight early reflections, diffusion, lines wandering as a function of the frame, decay times of its own for its lows, middle and highs (two first-order shelves a line: a decay change is 48 exponentials), and freeze |
| `modulate` | `Vibrato` | A player's delayed vibrato |
| `tape` | `Tape` | A tape's colour: lost top end, loud parts squashed through a tanh that does not alias |
| `amp` | `Amp`, `Cab`, `Triodes` | A high-gain guitar amp (tight boost, three asymmetric triode stages at 4× the rate, tone stack, power stage) and a 4×12 cabinet made of filters, outside the oversampled path |
| `guitar` | `Guitar`, `Patch`, `Rig`, `Voicing`, `Touch` | The metal guitar: a pool of strings a take, played one way, as a song's node plays them (`Guitar::start` a note for its occurrence, `Guitar::release` it, `Guitar::run_takes` each take dry for a rig after it: `Rig`, an amp into a cab, a take a side), palm-muted by note length (as hard as the patch's `mute` says), eight voicings (`RHYTHM`, `HEAVY`, `LOW`, `WIDE`, `TIGHT`, `LOOSE`, `SCOOPED`, `LEAD`), strummed chords (the strings in their order, a few ms apart), slides and vibrato, the picking hand's strokes and the fretting hand's (`Guitar::start` with a `Touch`: a note is a downstroke; an upstroke is the wave the other way up, softer and sharper, and strums from the highest string; a stroke of tremolo picking is open however short, goes the other way to the last and holds the string to the next, a little after its place and never the same little (a row of them is a tremolo in the song's time; one left long is picked by the hand itself, twelve strokes a second); fingerstyle is a fingertip, rounder and further from the bridge; a dead note is the string damped by the fretting hand, a harmonic the string touched at a node, a bend or a fret-by-fret slide struck is its own string, moved so many semitones over the note's stated time, below the open string too), and double-tracking (two takes a few ms and cents apart, each through a rig after it, a take a side) |
| `cello` | `Cello`, `Size` (`VIOLIN`, `VIOLA`, `CELLO`, `BASS`, `LOW`), `Cellist`, `Ask`, `Bow`, `Hand`, `Bowing`, `Pluck` | Bowed strings, one model in every size: four coupled strings, each two lines of travelling waves with a twist of its own under a ribbon of rosined hair that sticks and slips (friction solved every sample, so the sawtooth at the bridge is what the string does), over a bridge on a body of some hundreds of modes that moves the other strings too. The bow has a speed, a weight, a place, an angle across the strings; fingers land, slide, rock and lift; a finger may pull a string aside and let it go. `Cellist` is a player who reads a whole part (`Ask`s) and plans it: strings, positions, bows. `Bowing` names the ways a note is drawn: a long bow, a short stroke, a tremolo, pizzicato, sul ponticello, sul tasto, a slide |
| `brass` | `Brass`, `Patch` (`TRUMPET`, `TROMBONE`, `HORN`, `TUBA`), `Breath` | Brass, one model in four sizes: lips (a mass on a spring that the pressure in the mouthpiece swings, the air through them what the breath drives through their opening) on a mouthpiece (a cup and a throat) on a tube that carries a wave out and back, ending in a flaring bell worked out from its shape when the instrument is made: what it sends back into the tube (long waves) and what it lets out at its rim, which is what is heard. A note is the length of tube and the resonance of it the lips are set to; the player's ear leans the lips and the tube until it is in tune. Louder is brighter: the lips swing harder and the wave steepens on its way down the tube (a rise to a shock, a fall drawn out). `Brass::play` with a `Breath`: a tongued note, a short one, a swell, a fall, a rip, a slur, a note sung (begun gently, vibrato once held) |
| `wind` | `Wind`, `WindPatch` (`CLARINET`, `OBOE`, `CHANTER`, `FLUTE`, `BANSURI`, `NEY`), `Mouth`, `Bore`, `Blowing` | Woodwinds, one tube and two ways of sounding it. The tube carries a wave out and back; its far end is the first open tone hole (the row of holes sends long waves back and lets out what is over its cutoff, which is what is heard), and a register hole part way down spoils the lowest resonance so the tube speaks the next. A reed (`Mouth::Reed`) is a valve the breath pushes shut, its flow solved every sample against the wave that comes back: on a cylinder a clarinet (odd harmonics, a twelfth to the next register), on a cone cut short an oboe or a chanter (every harmonic, an octave; the player's lips hold the reed where the tube's first resonance speaks). A jet (`Mouth::Jet`) is a flute: the tube's air pushes the jet where it leaves the lips, the push rides the jet to the edge, and there it goes into the tube or past it; the noise of the breath is the jet's own. The player sets the softest breath from what each note's tube loses, and the ear trims the tube until the note is in tune. Louder is brighter. `Wind::play` with a `Blowing`: a tongued note, a cut (begun on the hole above), a short one, a swell, a slur, a note sung (begun gently, the breath rocking once held), a rolling tongue; a chanter is blown from its bag |
| `wobble` | `Wobble`, `WobblePatch` (`WOBBLE`, `GROWL`), `Wobbling` | A bass synthesiser whose sound moves, one model in two settings, two players of it a side detuned apart (stereo unison): three sawtooths beside a feedback-FM sine and a breath of noise, through a resonant low-pass the mouth opens, a soft clip crossfaded with a wavefolder at 4× the rate with a clean chest under it, the throat's two formants added after the drive (so the vowel talks over the grit), a resonant low-pass after it that the mouth opens too under a soft ceiling, and a sine sub with a little second harmonic under it all, mono. One number, the mouth (0 shut to 1 open), moves every filter, the push of the phase and the vowel, and makes the voice louder as it opens. `Wobble::play` with a `Wobbling` says how the mouth moves over the note's own length; `Wobble::express` adds a mouth from outside (sample-true), `Wobble::handoff` crossfades a change of what drives it. One note at a time: a note played while another sounds takes the voice over with no click |
| `organ` | `Organ`, `Registration` (`ORGAN`, `PADS`, `PEDAL`), `Stop`, `Rank` (`GEDACKT`, `PRINCIPAL`, `STRING`, `SUBBASS`, `MIXTURE`, `TRUMPET`), `Pipe`, `Press` | A pipe organ: ranks of pipes on one wind, a pipe a note. A flue pipe is a flute's jet across a lip on a tube with no holes, open (every harmonic) or stopped (the odd ones, an octave under its length); how wide it is for its length and how high its mouth is cut make it a flute, a principal or a string. A reed pipe is a brass tongue (a mass on a spring) beating on its shallot, the wind through it into a cone. A stop is a rank at a pitch (8' the key, 4' an octave over, a mixture's ranks breaking back at the top); a registration is the stops drawn, and that is all the loudness and colour there is: no playing harder. A pipe speaks as its wind arrives (the jet's noise, then the tone growing over ten to twenty periods, the pitch settling) and then holds; each pipe is a cent or so off, its own, always the same. `Organ::play` with a `Press`: a key held, a key let go at once, the swell box opening, the tremulant |
| `sung` | `Singers`, `Choir` (`CHOIR`, `PADS`, `CHANT`), `VoicePart` (`BASS`, `TENOR`, `ALTO`, `SOPRANO`, `MEN`), `Vowel`, `Sing` | Sung voices: singers, each with folds and a vocal tract of its own. The tract is a tube of some twenty sections of different width from the folds to the lips (Kelly and Lochbaum: at every joint part of each wave goes on and part turns back); its shape is the vowel (aah, ooh, eeh, oh: a row of widths each), and going from one to another is the widths moving, so the formants glide. The folds let the breath through in a pulse a period, open for less of it and shutting more sharply the harder it is sung (pressed and bright; soft is open longer, with breath hissing through). A note begins with breath before the folds catch and ends with the breath running out; vibrato is each singer's, once a note is held. A choir is parts by range and length of tract, three singers a part, no two with the same tract, vibrato, tuning or start. `Singers::play` with a `Sing`: a note, legato (glided to: nothing begins), a short "ha", a swell, a vowel, "aah" turned to "ooh". Who sings what: a part is its three singers, who divide over the notes it sings at once; notes struck together are a chord, settled together; a note glided to (legato, or in a chant a note begun as another ends) is sung by all who sang the note it follows, the nearest of those that end, while their part has the note; a note after a written rest or a hush is a new breath, and one on the same pitch is sung again by the same singers. Each vowel is evened in loudness by how its singer's tract rings. `Singers::let_go` lets go of every note it holds (a node sings a note a `Singers`, so that is the note's own `Off`). No consonants and no nose |
| `plucked` | `Plucked`, `Lute` (`OUD`, `KANUN`, `TRES`, `TAMBURA`), `Course`, `Neck`, `Pluck` | Plucked strings in courses on a body. The string is the guitar's (`KsString`). A course is one to three strings a few cents apart on one bridge: every sample the bridge takes what they bring it together and gives each its share back turned over, so the note falls fast at first and rings on softer, beating (no detuned second voice, no chorus). A course has one note at a time. A note is plucked on the highest course whose open string is at or under it; on a fretless neck (the oud) a stopped string ends at flesh (duller, shorter, any pitch: a quarter tone is a place), on frets nearly as an open one; a kanun has one course for a pitch (played again, the same strings). A slide or a hammered note goes on with the nearest note that rings, on that note's course; a strum goes up by pitch; a note's first stroke always lands and it is held from then; a hush or a note's end stops a slide. `Plucked::release_note` stops one owner's course; `held_by`, `express_course` and `steals` let a node keep the courses as its table of who holds what (the nylon guitar's). The plectrum pulls the string aside at its place and lets go (`KsString::pulse`): the partials that stand still there are missing, and the box is knocked. The body is a few fixed resonances and the rest with its top off. `Plucked::play` with a `Pluck`: a note, a tremolo, a slide, a hammered note, a muted one, over the fingerboard (tasto), by the bridge (ponticello), a rest stroke, an upstroke, a rasgueado; notes of one sample are strummed; `Plucked::knock` is a golpe |
| `struck` | `Struck`, `Idiophone` (`MARIMBA`, `VIBES`, `GLOCKENSPIEL`, `BALAFON`, `SARON`, `BONANG`, `KENONG`, `KEMPUL`, `GONG`, `TAM_TAM`, `BELL`, `TEMPLE_BELL`, `BOWL`, `TOOTH`, `TIMPANI`), `Stroke` | Bars, bells, kettles, gongs, a bowl, a music box's teeth and timpani: each thing's own modes (a free beam's for a bar, moved by its arch; a bell's five and the ones over them, in pairs that beat), rung by a mallet that is a mass on a stiffening spring (Hertz), so a harder stroke is a shorter contact and brighter and a soft mallet leaves the high modes out. A tube under a bar is one resonance tied both ways to the bar's lowest mode (louder, shorter); a vibraphone's motor opens and shuts it. A gong's plate stiffens as it swings (it starts sharp), and a tam-tam's low modes feed its high ones after a hard stroke (a rule on their energies that adds none, not the plate's equation). One bar a semitone, all there from the start: struck again it is the same bar and the stroke is added; a note's end damps its bar only while no later note has it |
| `tines` | `Tines`, `TineSetup` (`STAGE`), `TinePress`, `Tremolo` | An electric piano of the Rhodes kind: rubber hammers on steel tines, each before a magnetic pickup, dampers that brush the tines at half a pedal, a preamplifier and a stereo tremolo. The tines' modes, their ring, how far each key swings in its pickup's field and how far off its middle it rests are measured on a 1977 Mark I; the bark and the slow bloom of a hard low note follow from that one field (`1 / (1 + w²)`). `TineSetup` is what its player and technician turn: hammers, striking place, pickups near or far, voicing, ring, dampers, knock, age, drive, tone, tremolo |
| `master` | `Master`, `master`, `MasterSettings`, `Glue`, `Clip` | The last stage of a mix as a series of parts: low cut, low shelf, a soft-knee glue compressor that hears the band without its lows, a soft clip at twice the rate (none at all undriven) and the true-peak limiter |
| `drum` | `Kick`, `Drum`, `DrumTone` (`SNARE`, `TOM`, `KICK`, any tuning and size), `MEMBRANE`, `Cymbal` (`hat`, `crash`, `ride`), `Metal`, `MetalTone` (`HAT`, `RIDE`, `CRASH`, `CHINA`, any size) | Punchy kick (pitch-drop sine, click, drive), a struck drum (the modes of a round head, a few hundredths sharp while the stroke stretches it and no more, the stick's own sound, a snare's wires kept going by the head), metallic cymbals and hats of six square waves with choke, and a plate of metal: wandering modes beating on each other and noise, no pitch in it, the top dying first |
| `harpsichord` | `Harpsichord`, `HarpsichordPluck` (`PLAIN`), `HarpsichordStops`, `HarpsichordStand` | A harpsichord: up to three wire strings a key (8', a second 8' plucked further in, 4'), each drawn or not, a buff stop, all on one bridge and one soundboard whose resonances were measured. A quill bends its string and slips off it at one force, so it is bright in its pluck and not after; from leather to metal, with as much of the finger's force as is asked; the key, its jack and the jack's fall are heard |
| `instrument` | `Pad`, `Supersaw` | Ready voices: a dark breathing pad and a supersaw, each a drifting stereo unison through transistor ladders |
| `chorus` | `Ensemble`, `Chorus`, `Phaser` | A string machine's three-phase bucket-brigade ensemble (after Plaits, MIT); a stereo chorus that is a flanger with a short delay and feedback; a six-stage stereo phaser |
| `drive` | `Drive` | An oversampled antialiased tanh on what lies over a crossover, tilted by a tone, so heavy drive keeps its sub; identity at no drive |
| `gate` | `Gate`, `Follower`, `Ducker` | A sample-true gate (hysteresis, hold, straight-line ramps, exact silence shut, a sidechain); an envelope follower (peak or RMS) with a control signal; a ducker driven by onsets with no lag |
| `width` | `Width`, `Crush`, `Utility` | Width over a crossover (mono-compatible under it) and a mono source made wide; sample-rate and bit-depth reduction; gain, balance and a mono sum |
| `string` | `KsString` | A Karplus-Strong waveguide string, tuned to a fraction of a sample, ringing as long as asked at any pitch; pluck it, pick it at a place on the string (as a soundboard gives it to the air, or as a pickup hears it: a pulse), lay a palm on it, touch it at a node (a harmonic), or drive it |
| `modal` | `Modal<N>` | N decaying resonances (exact phasors in double precision): bells, bars, plates, bodies; strike, damp, bend, read the level |
| `shape` | `soft`, `fold`, `AdaaTanh`, `AdaaSoftClip` | Soft clipping (a cheap tanh), a wavefolder, and a tanh and a soft clip that do not alias (antiderivative antialiasing) |
| `truepeak` | `TruePeak` | Reads a sound's true peak a sample at a time: four points a sample from the one resampler, and the crests between them, as ITU-R BS.1770 reads it |
| `dynamics` | `Compressor`, `Limiter` | A stereo compressor with a soft knee and a sidechain; a look-ahead true-peak limiter that lets nothing past its ceiling, on the samples or between them |
| `pan` | `equal_power` | Panning that keeps loudness |
| `measure` | `power`, `rms`, `peak`, `true_peak`, `true_peak_at_most`, `db`, `amp_db`, `level`, `fft`, `hann`, `spectra`, `band_power`, `levels`, `steepest`, `onset` | Measuring sound, for tests, reports and tools (these read whole buffers and may allocate): loudness in dB with a -120 dB floor, an FFT and short spectra, the power in frequency bands, the level over short windows, its steepest step, and how long a change takes to be heard |
| (root) | `hz` | MIDI note to Hz |

## An instrument in ten lines

A plucky synth voice: a saw through a resonant low-pass whose cutoff
follows an envelope, into a room.

```rust
use dsp::{Adsr, Osc, Part, Reverb, Svf, Wave, hz};

let rate = 48_000.0;
let (mut osc, mut filter) = (Osc::new(rate, Wave::Saw), Svf::new(rate, 800.0, 2.0));
let (mut amp, mut sweep) = (Adsr::new(rate, 0.005, 0.3, 0.4, 0.2), Adsr::new(rate, 0.001, 0.15, 0.0, 0.1));
let mut room = Reverb::new(rate);
amp.gate(true);
sweep.gate(true);
let out: Vec<[f32; 2]> = (0..rate as usize).map(|_| {
    filter.track(&[200.0 + 4000.0 * sweep.sample(), 2.0]);
    let dry = filter.run(osc.next(hz(57.0))) * amp.sample();
    let [l, r] = room.run([dry, dry]);
    [dry + 0.3 * l, dry + 0.3 * r]
}).collect();
```

## A metal guitar

```rust
use dsp::{Amp, Cab, KsString, Part, hz};

let rate = 48_000.0;
let (mut amp, mut cab) = (Amp::new(rate), Cab::new(rate));
let mut string = KsString::new(rate, 30.0, hz(28.0), 1.5, 0.8, 1); // low E of a 7-string, dropped
string.palm(Some(600.0)); // the hand on the strings: a chug
string.pulse(1.0, 0.12, 0.9); // a pick, as the pickup hears it
let chug: Vec<f32> = (0..rate as usize / 4).map(|_| cab.run(amp.run(string.run(0.0)))).collect();
```
