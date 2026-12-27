# What a player turns while playing

26 December 2026. Built, but for `following`, which is only kept a place.

## Three places, one name

Whatever a player or a builder would turn on an instrument has one name, one
range and one default, and can be said in three places:

    (cello (bow-force 1.2))              ; the player: so for the whole song
    (shaped bow-force bowing MUSIC)      ; the music: a gesture, beat by beat
    (5 1 (bow-force 1.8))                ; the note: this one alone

The nearer one wins: the note before the gesture, the gesture before the
player's setting, the setting before the instrument's default. A page that says
none of them is played exactly as it is today.

## A gesture is a list

    (phrase bowing (shape 0.6 1 1.6 (1.6 0.6)))

- One item a beat, always, round and round from where the music begins, so no
  edit of the list moves the bar.
- `1.6`: there for that beat. `(1.6 0.6)`: from the one to the other over it.
- `-`: the player's own, as if nothing were said.
- `(shaped (bow-force 4) bowing MUSIC)`: each item lasts four beats; `1/4` is a
  sixteenth.
- Each item is lit while it sounds, in a version made by an edit too.
- From one item to the next it goes in 1/64 bar, never quicker than 5 ms: no
  value on a page can make a click.

It is a phrase like any other, and rewritten like any other: `turned-round`,
`(traded 1 3)`, `(said-twice 2)`, `(piece-at 4 1.8)`, `as-written`. Two new
edits belong to it: `wider` and `narrower` (its values further from their middle,
or nearer).

A number a page says beyond what the instrument has is refused, with the bounds.
One that an edit made (`wider` twice over) stays at the end, as a hand would.

## Other hands on the same knob

What stands in the place of the list says how the knob is moved:

    (shape 0.6 1 1.6)          ; put there by hand
    (rates 1 2 4)              ; swung so many times a beat
    (following drums 0.2 1)    ; as loud as somebody else is just then

`following` goes from its first number, where the other is silent, to its second,
where they are loudest, and falls back within a beat. It hears what is played in
this song, as `just-played` does.

`(wobbled sway MUSIC)` stays as a word and becomes `(shaped mouth sway MUSIC)`:
the same mechanism, the mouth being the knob. Its songs may not move by it.

## What moves, and what is only struck

The engine knows two sorts, and the port says which:

- MOVING (`Held`, `Audio`, `Block`): it goes on turning while a note sounds
  (bow force, vibrato, breath, palm, pedal, drawbars).
- STRUCK (`Strike`): it is read where a note begins (which string, how hard the
  mallet is, where the head is hit). A gesture over it is read at each stroke.

Both are said in all three places, with the same words.

## The table is the port itself

A port already has its range, unit and default beside the physics. What a page
calls it, and what it does, stand on the same line:

    crate::song::kind!(Cello {
        ports: {
            FORCE: Ratio = Held(0.4, 2.2, 1.0) [Drive, Timbre]
                as "bow-force": "how hard the bow leans on the string: 1 is the player's own",
            VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
            GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],      // no word: no page turns it
        },

Where a player goes by habit there is no number for "as it stands" (a short note
is muted, a long one is not). Then the port's default lies under all that a page
can say, and `own` says from where a page may, and what the player does unasked:

            PALM: Ratio = Held(-1.0, 1.0, -1.0) [Timbre]
                as "palm" own 0.0 "a short note is muted, a long one is not":
                "how much of the palm lies on the strings",

The node reads anything under 0 as "as I am used to". `-` in a shape says it, and
so does saying nothing; between habit and a number there is no way, only a step.

A part that is planned ahead has no port to move. Its words stand in `planned`,
and its player is given their lines before anything is planned:

        planned: {
            "bow-place": Ratio = (-1.0, 1.0, 0.0): "where it is drawn: ...",
        },

From that one line follow, without another anywhere: the setting, the gesture and
the mark; the refusal, at its place (`lead's bow-force goes from 0.4 to 2.2, not
3`); for a wrong name the names there are; the list a writer asks for (`--example
vau -- --turns cello`); and the laws.

## Words that mean the same everywhere

`synth/src/instruments/words.rs` has the words more than one instrument uses,
each with one unit and one meaning: vibrato, vibrato-speed, slide, breath, air,
embouchure, growl, mute, damp, ring, bright, bite, opens, drive, tune, attack, release, spread,
unsteady, away, pedal, hammer (or mallet, or stick), strike, knock, age, tremolo,
tremolo-speed. (A word of one family's instruments alone need not be there; it
says the same sentence on each of them.) An instrument that has one
says the word and no more (`as "vibrato"`). A second meaning, or another unit, is
refused by a law; so is a word of two instruments that is not in the list. If you
need a new common word, send its line to L.

## A page that uses it

(`palm` is the guitar family's to make, and `following` is not built yet.)

    ; one-bow: a cello that leans harder each time, and guitars that open their
    ; palm where the drums are loud
    (use "forms")
    (phrase line (seq (tune (1 2) (3 1) (2 1)) (tune (5 3) (4 1)) (tune (3 2) (2 1) (1 1)) (tune (-2 4))))
    (phrase way (chords (1 1) (6 1) (4 1) (5 1)))
    (phrase bowing (shape 0.6 0.8 1.4 (1.4 0.6)))
    (phrase shaking (shape - - (0 2) 2))
    (phrase sung (shaped bow-force bowing (shaped vibrato shaking (free line))))
    (phrase riff (pulse "X--X--X-X--X-X--" (low (low way))))
    (phrase groove (grid (kick "X-----X---X-----") (snare "----X-------X---") (hats "x-")))
    (song one-bow
      (bpm 92) (key d minor) (hall 2.6 1.2)
      (players (lead cello (bow-place -0.3)) (guitars djent) (drums kit))
      (section 8 open 0.3 (over way) (lead (loop sung)))
      (rewrite bowing turned-round) (rewrite shaking turned-round)
      (section 8 full 0.7 (over way)
        (lead (loop sung)) (drums (loop groove))
        (guitars (shaped palm (following drums 0.9 0.2) (loop riff))))
      (rewrite bowing (traded 1 3) (said-twice 3))
      (section 8 full 1 (over way)
        (lead (loop sung)) (drums (loop groove))
        (guitars (shaped palm (following drums 0.9 0) (loop riff))))
      (rewrite bowing as-written)
      (section 8 close 0.2 (over way) (lead (leave 4 (loop (shaped bow-place (shape (0 1)) sung))))))

## What each family does

1. Name what a player would turn, in a player's words. Few good ones before many.
2. Give it a port in the instrument's `kind!`: `Strike` if it is read where a note
   begins, else `Held` (each note's own), `Block` or `Audio` (the whole
   instrument's). Its default is the instrument as it stands. Wire it to the
   physics.
3. Put `as "word": "what it does"` behind it (`as "word"` if it is common).
4. Run `test(shapes::)`. The laws ask every word of every instrument: is it heard,
   is it sound at both ends, does it not click when it is swept and put from end
   to end. They need no line from you.

If your instrument is a part planned ahead, or has a player of its own (not one of
the `row!`s in `tower/presets.rs`), look at `PerformedCello::sound_turned` in
`tower/cello.rs`: thirty lines.
