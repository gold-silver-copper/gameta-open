# substrate-lab

The audio substrate's lab, with no window. Etudes are data
(`src/etudes.rs`): a score of bars on a sixteenth grid, written by hand, and
what each etude puts the band through. Each is made a song of the new engine:
every part an instrument node (`instruments::node`), a strip each and the
master after them (`fx::desk`).

```text
cargo run --release -p substrate-lab -- --list
cargo run --release -p substrate-lab -- --render it-plays it-plays.wav
cargo run --release -p substrate-lab -- --render through-effects:dry dry.wav
cargo run --release -p substrate-lab -- --render tour tour.wav      # every catalogue row in turn, and tour.txt
cargo run --release -p substrate-lab -- --contact-sheet sheet.wav   # and sheet.txt
cargo run --release -p substrate-lab -- --cost                      # what playing costs
```

The contact sheet holds, per etude, from its drop: the dry clip
(`song::Song::dry`), 0.7 s of silence, the wet clip, 1.5 s of silence. The two
clips of a pair are matched to -20 LUFS; where that would put either over
-1 dBTP, both are lowered together and the pair is flagged in the table
(`dsp::measure::match_pair`). The table beside the WAV gives each clip's
etude, start, duration, loudness before matching, gain, true peak, flag and
the bars it holds. Nothing the lab writes overwrites a file.

The etudes:
- `it-plays`: thall at 130 bpm in half time, eight bars from the drop: two
  eight-string guitars (one a side) chugging palm-muted on the low F# with
  rests, an open accent chord a minor ninth wide, a kick on every chug and
  accent, the snare on three with ghost notes before it, a china on the
  quarters, a growl bass under the riff and then wubbing, a dark pad; strips,
  a room, the master.
- `through-effects`: the same band through a parallel drive on the guitars
  beside its dry twin, gate chops on the guitars in the last two bars, echo
  throws on the last beat of bars 6 and 10, and a room swell on the pad.
- `dubstep`: 140 bpm in half time, F minor, ten bars: two in (a dark pad, the
  growl held shut, a kick and hats), two of build (a snare roll speeding up to
  a rush of 32nds rising in pitch, the growl's mouth on a beat oscillator
  stepping 1/2, 1/4, 1/8T, 1/16 as its fold, throat and drive climb, the pad
  swelling into the room, a dive into a half bar's rest with the last snare
  thrown into the echo and the hall cut dead before the downbeat), six of drop
  (a growl answering itself bar by bar, each bar opening on a stutter, its
  mouth's rate stepping through it, pitch dives and octave chops, pumped by
  the kick, wide above 120 Hz, the master's soft clip driven). Its sheet clips
  are bars 4 to 10 (the last build bar, the rest and all six drop bars); its
  measure is the timbre's movement at a wub's speed (`dsp::measure::wub`), the
  wet's at least 1.6 times the dry's, and the dry clip brightened statically
  stays under that (the measure is not blind to a static boost of what moves,
  so this is checked on the clip itself).
- `thall`: 125 bpm, an eight-string tuned to F#, nine bars: a dissonant open
  chord dived on the bar, a riff in sevens (a cell of seven sixteenths of
  chugs and rests) against a half-time kit, then held chords that a gate cuts
  into a written stutter (the bass through it too) answered by a high lead
  bent into its notes and swelling into a long room, and a hard cut to the
  room's tail. Wet, each guitar take is placed hard left or right by an
  balance a dry song drops (`SongBuilder::drop_bound_dry`), so dry they are both
  in the middle; a grit drive beside
  them over 600 Hz; the strip mono under 120 Hz. Its sheet clips are bars 4 to
  9; its measure is the side over the middle above 120 Hz, an octave at a time
  (`dsp::measure::side_over_mid`), the wet's at least twice the dry's.
- `black-metal`: 200 bpm, E minor, thirteen bars: two guitars tremolo-picking
  one line a third apart (a stroke a sixteenth) over a blast and a cold pad,
  four bars in half time under a lead guitar that scoops into its notes, the
  blast again, the last chord. Wet, the room swells through the half time
  until the band drowns, then the whole mix collapses on the mix bus
  (`fx::desk::Desk::insert`): folded to the middle, crushed and closed down.
  Its sheet clips are bars 5 to 12; its measure is how far its top closes
  down against its bottom from the clip's first half to its second, octave by
  octave so a static EQ cancels (`dsp::measure::closing`), the wet's at least
  1.5 times the dry's.
