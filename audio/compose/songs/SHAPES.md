# What a player turns while playing

The form, 26 December 2026. A proposal: nothing here is built yet.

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
edits belong to it: `wider` and `narrower` (its values further from the default,
or nearer).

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

Every knob is of one of two sorts, and its table says which:

- MOVING: it goes on turning while a note sounds (bow force, vibrato, breath,
  palm, pedal, drawbars).
- STRUCK: it is read where a note begins (which string, how hard the mallet is,
  where the head is hit). A gesture over it is read at each stroke.

Both can be said in all three places. A list of what a player does or does not
do is marked on the note by its name alone: `(5 1 harmonic)`.

## The table, beside the physics

An engine port already has its range, unit and default. The table adds the word a
player uses and what it does, and nothing is written twice:

    crate::turns!(CellistPart {
        moving {
            "bow-force": FORCE, "how hard the bow leans on the string; 1 is the player's own";
            "bow-place": PLACE, "from over the fingerboard, -1, to by the bridge, 1";
            "vibrato": VIBRATO, "how wide the finger rocks; 0 is still";
        }
        struck {
            "string": (0, 3), "the string it is fingered on, 0 the lowest", |ask, x| ask.string = Some(x as u8);
        }
    });

From it follow, without another line anywhere:

- the setting, the gesture and the mark, on every page;
- the refusal, at its place: `cello's bow-force goes from 0.4 to 2.2, not 3`;
- for a wrong name, the names there are, the nearest first;
- the list a writer asks for: `--example vau -- --turns cello`;
- the laws, for every row of every table: at its ends and its middle it changes
  what is heard; swept end to end in a beat it does not click; there is no NaN;
  at its default the song is what it is without it.

## A page that uses it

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
      (players (lead cello (bow-place -0.3)) (guitars djent (palm 0.7)) (drums kit))
      (section 8 open 0.3 (over way) (lead (loop sung)))
      (rewrite bowing wider) (rewrite shaking turned-round)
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

1. Name what a player would turn, in a player's words, and whether it is moving
   or struck. Few good ones before many.
2. Give it a port in the instrument's `kind!` (range, unit, default: the
   instrument as it stands) and wire that to the physics.
3. Add its line to the instrument's `turns!`.
4. Run the laws. They need no line from you.
