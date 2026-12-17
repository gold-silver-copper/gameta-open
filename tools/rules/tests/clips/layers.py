#!/usr/bin/env python3
"""A stand-in for the layers app in the tests of scripts/clips.py: the
command line the script uses, and tiny recordings (8000 samples a second,
one channel) made of what songs.json beside it says, so that a test says
exactly which samples a commit records.

songs.json: {"can": [what this commit's app can do: "genres", "band",
"solo" (one --solo), "solos" (several heard together), "phrases", "tracks"
(its band has chairs, not layers: --solo takes a track's number, and --band
prints each track's number and its chair before it)],
"genres": {NAME: {"layers": {LAYER: [four samples, played over and over],
or LAYER: {TRACK: [four samples]} where several tracks play there; one
track is called what its layer is. With "tracks" a layer's word is said
nowhere: its tracks play for the chair of its place, counted from 1, and
those of the layer "-" for no chair},
"notes": N, "nudge": N (added to one sample), "spike": N (one sample is N), "dies": true (an export
kills itself: this process and no other), "slow": N (an export first says
it has begun, by making the file $CLIPS_TEST_MARK names, then takes N
seconds)}}, "instruments": {NAME: {"note": N, "deaf": true (it
plays its own note whatever is asked), "sounds": N (its phrases are N
sounds in turn; 1 if not given)}}}."""
import array, json, os, signal, sys, time, wave

RATE = 8000


def fail(text):
    sys.exit(text)


def written(path, samples):
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(array.array("h", samples).tobytes())


def main():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "songs.json")) as f:
        all = json.load(f)
    can, args = all["can"], sys.argv[1:]
    asked, solos, flags = {}, [], set()
    while args:
        arg = args.pop(0)
        if arg in ("--genre", "--seed", "--seconds", "--export"):
            asked[arg] = args.pop(0)
        elif arg == "--solo" and ("solo" in can or "solos" in can):
            solo = args.pop(0)
            if "tracks" in can and not (solo.isdigit() and int(solo) > 0):
                fail(f"--solo {solo!r}: a track is named by its number, counted from 1 as --band prints them")
            if "tracks" not in can and solo not in ("drums", "bass", "guitars", "pad", "lead"):
                fail(f"--solo {solo!r}: no such layer")
            solos.append(solo)
        elif arg in ("--words",) or arg[2:] in can and arg in ("--genres", "--band"):
            flags.add(arg)
        elif arg == "--phrases" and "phrases" in can:
            return phrases(all, args.pop(0), args)
        else:
            fail(f"unknown argument {arg}")
    if "--genres" in flags:
        print("\n".join(all["genres"]))
        return
    names = {name.lower(): name for name in all["genres"]}
    if asked.get("--genre", "").lower() not in names:
        # (As the app says it, the genres it has with it.)
        fail(f"no genre {asked.get('--genre')!r} (there are: {', '.join(all['genres'])})")
    name = names[asked["--genre"].lower()]
    song = all["genres"][name]
    if "--words" in flags:
        print(f"{name} {asked['--seed']}: {song.get('notes', 4)} notes a part")
        return
    if solos and "solos" not in can:
        solos = solos[-1:]
    # The tracks, in the band's order: what --solo calls each (its number,
    # or its layer's word), where --band says it plays, its name, its samples.
    tracks, chairs = [], [layer for layer in song["layers"] if layer != "-"]
    for layer, of in song["layers"].items():
        for name, pattern in of.items() if isinstance(of, dict) else [(layer, of)]:
            if "tracks" in can:
                place = "-" if layer == "-" else f"chair {chairs.index(layer) + 1}"
                tracks.append((str(len(tracks) + 1), place, name, pattern))
            else:
                tracks.append((layer, layer, name, pattern))
    for solo in solos:
        if "tracks" in can and int(solo) > len(tracks):
            fail(f"--solo {solo}: the song has {len(tracks)} tracks, numbered from 1 (--band prints them)")
    heard = [track for track in tracks if not solos or track[0] in solos]
    if "--band" in flags:
        for track in tracks:
            called, place, name, pattern = track
            state = "not soloed" if track not in heard else "sounds" if any(pattern) else "rests"
            notes = song.get("notes", 4) if any(pattern) else 0
            number = f"{called}\t" if "tracks" in can else ""
            print(f"{number}{place}\t{name}\tsynth\t{notes}\t{state}")
    if "--export" in asked:
        if song.get("dies"):
            # (Itself: never a process it did not start.)
            os.kill(os.getpid(), signal.SIGKILL)
        if song.get("slow"):
            if os.environ.get("CLIPS_TEST_MARK"):
                open(os.environ["CLIPS_TEST_MARK"], "w").close()
            time.sleep(song["slow"])
        count = int(float(asked.get("--seconds", "2")) * RATE)
        samples = [sum(track[3][i % 4] for track in heard) for i in range(count)]
        samples[100] += song.get("nudge", 0)
        samples[200] = song.get("spike", samples[200])
        written(asked["--export"], samples)


def phrases(all, folder, names):
    name, _, note = names[0].partition("@")
    instrument = all["instruments"].get(name)
    if instrument is None:
        fail(f"no instrument called {name!r} (there are: {', '.join(all['instruments'])})")
    if instrument.get("deaf") or not note:
        note = str(instrument["note"])
    os.makedirs(folder)
    step = int(note) * 100
    sounds = instrument.get("sounds", 1)
    written(os.path.join(folder, f"{name}.wav"), [step, step, -step, -step] * 500 * sounds)
    with open(os.path.join(folder, "phrases.txt"), "w") as f:
        f.write(f"{name}.wav: {name}\n" + f"  0:00.0  {name}: MIDI note {note}\n" * sounds)
    print(f"{name}\t{note}\t{name}.wav")


main()
