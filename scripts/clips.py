#!/usr/bin/env python3
"""Before and after recordings of a change, to listen to: one command.

  scripts/clips.py --out DIR --against COMMIT
                   [--genres all|none|NAME,NAME] [--alone] [--seeds 1..3|1,4,9]
                   [--seconds 60] [--stems] [--core 1,2|LAYER,LAYER]
                   [--instruments NAME [NAME ...]] [--jobs 4] [--long]

Run it in a checkout at the head you want heard (your final head: commit
first). AFTER is that commit, BEFORE is COMMIT: both are built from what git
has of them, never from the folder, so a file git ignores is in neither and
goes nowhere. For every genre and seed it writes the song's first --seconds
through the app's own export (`layers --export`, the song's one master bus),
the whole band; with --stems each chair of its band alone too (a stem); and
with --core the chairs named there heard together with the rest not heard.
A stem or a core is one export of the song's mix with a --solo for each
thing heard: stems are never summed.

Chairs and layers. The app of a commit says its band in one of two ways,
and which is read off what its own `--band` prints, never off the commit:
  - chairs (a number before each line): a line a track, `N<tab>chair K<tab>
    name...`, and `--solo N` takes a track's number. A stem is a chair: one
    export with a --solo for each of its tracks, named by the chair's
    number and its first track (`chair-3-guitar-left+2`: two more tracks
    play there). Tracks that play for no chair (`-`) are one stem, `beside
    the chairs`. --core names chairs by number (1,2).
  - layers (no number): a line a part, `LAYER<tab>name...`, and `--solo
    LAYER` takes the layer's word. A stem is a layer that has a part,
    named by its word. --core names layers by word (drums,bass).
With one commit of each kind, a chair and a layer are a pair only in a song
where the two bands, as printed, come to as many chairs as layers holding
tracks of the same names in the same order: then they are paired in that
order. In any other song the stems are not paired: each side's are recorded
under its own names, the README says so and why, and a --core is recorded
for the side that names its members itself.
A core is recorded on a side where its band of the song has every chair
numbered, or (layers, by their words) one of the layers named at least; a
song where neither side's has is said in the README to have no core, and
one with nothing to hear alone to have no stems. A --core that no song of
the round has on either side (--core 9 where no band has nine chairs), and
--stems where no song has a stem, fail the round before anything is
recorded: nothing of what was asked for would be in it.
With --instruments, each instrument named alone: a scale, a long note at four
velocities and every stroke it has (a kit: each piece at four velocities),
BEFORE on the note AFTER played.

It writes a new folder DIR/round-N (N one more than any round there) and
prints its path. In it:
  README.md    the verdict of every pair (sample-identical or different), one
               `mpv NEW OLD` line a pair with absolute paths, what changed in
               the band of a pair that differs, and for every song the parts
               that sound in the recording, on what, and what the band left
               out (read from the score the recording was made of, by the
               same run of the app that made it)
  HEADS.txt    both commits, in full, and what was asked for
  SHA256SUMS   of every file (`sha256sum -c SHA256SUMS` in the folder)
  files.tsv    every recording: a hash of its samples, its true peak, its
               loudest sample, its length
  *-after.flac, *-before.flac, *.txt (each song in words, each instrument's
  phrases: what plays when), render.log

What it measures. Two recordings are the same when their samples are, every
one. A recording's true peak is the largest value of the curve through its
samples, read at the samples and at three points between each two (four
times oversampled, 24 samples of windowed sinc a point), in dBTP: a file
whose samples all stay under full scale can still go over it between two of
them, and this is where that shows. A recording that never rises above
-60 dBFS is silent.

A genre or an instrument that AFTER has and BEFORE has not is new: it is
recorded alone and said to be new. A round with a new genre in it also
records every genre both commits have, the same seeds, before and after, so
that it shows the others did not move; --alone leaves them out, and the
README then says that nothing in the round shows it. A genre BEFORE has and
AFTER has not is named in the README.

What it promises:
  - it refuses a checkout with uncommitted changes or untracked files (the
    head you are looking at would not be what is recorded), and a COMMIT
    git does not know;
  - it never writes into or over an existing round, and deletes nothing in
    DIR: every run takes the next number, whatever became of the last;
  - it exits 0, and the folder is called round-N, only when every recording
    asked for was made (of every song its whole band; with --core a
    core and with --stems a stem of one song at least; of each song
    those its bands have), has the length asked for, is not silent (a
    stem or a core may be: what plays there may rest) and has no true
    peak over -1 dBTP. That a song has the core is what a band says: a
    commit that cannot say its band (no --band) has it only in a song
    where its recording of it is not silent, so a core in no band that
    is said and silent in every such recording fails the round, after
    it is recorded. Whatever
    else happens after the round has its number (a recording over the
    ceiling, a build that fails, a server that is not reached, a run that
    is stopped) it exits 1, the folder is round-N.failed and its README.md
    begins with what failed;
  - what a commit must be able to do for what was asked (BEFORE: export a
    span, instrument phrases; either: one track or layer alone, and
    several heard together where a stem or a core takes several --solo)
    is tried on it before any recording is made, and one that cannot is
    refused in words.

Where it runs: the build and the rendering go to the build server through
koh: both commits are copied to a folder there that
only this run has, built in it (a target folder each, begun empty; TMPDIR in
it), and the folder is removed when the run ends, however it ends.
CLIPS_SERVER=local builds and renders on this machine instead, in a folder
of the run's own under CLIPS_WORK, removed the same way. Only a run killed
outright (SIGKILL) cannot remove its folder and leaves round-N.part: the
next run removes the folders here of runs that are no longer alive (each
run holds a lock beside its folder while it lives; runs' folders are in
CLIPS_WORK/gameta-clips-runs, which only this command makes, and only a
name of the form a run's has is ever taken for one); on the server its
folder stays, under the name the run printed, until somebody removes it.
A folder on the server that could not be removed fails the round, which
says so.
The command removes nothing else anywhere, and signals only processes it
started itself. On this machine a
run is kept small: at most 6 --jobs, and without --long at most ten minutes
of audio asked for (an instrument counted as two minutes a side until its
phrases are made), named genres, and ten minutes in all. Anywhere, a build
has 30 minutes and a recording 10; past that it is killed (compilers a
build had started finish the file they are on).

Settings (environment):
  CLIPS_SERVER  koh server name or endpoint id, or `local` (default: `local`)
  CLIPS_NAME    what this run's folder on the server (under
                ~/gameta-clips/) and here begins with (default: this
                checkout's folder name and a hash of its path); the run's
                number, time and a random word follow it
  CLIPS_WORK    where this machine keeps a run's folder while it runs
                (default: ~/.cache/gameta-clips; a relative path is taken
                from the checkout's top)
"""

import argparse
import array
import concurrent.futures
import fcntl
import hashlib
import itertools
import json
import math
import os
import re
import secrets
import shlex
import shutil
import signal
import subprocess
import sys
import threading
import time
import traceback
import wave

DEFAULT_SERVER = "local"
# What the app of a commit from before chairs calls the layers of a song
# (its `--solo` takes one of these words): what --core may name by word,
# and what is tried on such a commit when it is too old to say its band
# (`--band`); one that says it is asked for the words it prints.
WORDS = ["drums", "bass", "guitars", "pad", "lead"]
SIDES = ["after", "before"]
# No recording may have a true peak over this (dBTP).
CEILING = -1.0
# A recording that never rises above this (dBFS) is silent.
FLOOR = -60.0
# The curve between two samples is read from this many samples each side.
HALF = 12
# Seconds a build and a recording (or any one run of the app) may take.
BUILD_LIMIT, APP_LIMIT = 1800, 600
# On this machine (CLIPS_SERVER=local): the most --jobs, and without --long
# the most seconds of audio asked for and the most seconds in all.
LOCAL_JOBS, LOCAL_AUDIO, LOCAL_SECONDS = 6, 600, 600
# Before an instrument's phrases are made nobody knows how long they are:
# asked for on this machine, each counts as this many seconds a side.
PHRASES = 120
# Seconds any rendering has in all, wherever it runs and whoever still
# waits for it (a run whose driver was killed ends by itself).
LONG_SECONDS = 6 * 3600


class Refused(Exception):
    """What was asked for cannot be done: said in words."""


def say(text):
    print(f"clips: {text}", flush=True)


def slug(words):
    return "-".join(p for p in re.sub(r"[^a-z0-9]", "-", words.lower()).split("-") if p)


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def db(value):
    """`value` of full scale (32768) in dB, as exactly as a float has it
    (what is compared with the ceiling is never rounded first); None for
    nothing."""
    return 20 * math.log10(value / 32768) if value > 0 else None


def shown(value):
    """A level as it is written down: two places, or as many as it takes
    to show which side of the ceiling it is on."""
    for places in (2, 3, 4, 6, 9):
        if (round(value, places) > CEILING) == (value > CEILING):
            break
    return f"{value:+.{places}f}"


# ---------------------------------------------------------------- measuring


def weights(q):
    """The 2*HALF weights that give the curve through a row of samples q/4
    of the way from one to the next: sinc under a Hann window, summing to 1."""
    at = [k - (HALF - 1) - q / 4 for k in range(2 * HALF)]
    w = [math.sin(math.pi * t) / (math.pi * t) * (0.5 + 0.5 * math.cos(math.pi * t / HALF)) for t in at]
    total = sum(w)
    return [x / total for x in w]


def between(samples):
    """The largest value, either sign, of the curve through one channel's
    `samples` at the three points between each two of them."""
    pad = array.array("h", [0] * HALF)
    row = pad + samples + pad
    top = 0.0
    for q in (1, 2, 3):
        w = weights(q)
        windows = zip(*(itertools.islice(row, k, None) for k in range(2 * HALF)))
        values = [sum(map(float.__mul__, w, window)) for window in windows]
        top = max(top, max(values, default=0.0), -min(values, default=0.0))
    return top


def measured(path):
    """A WAV file's samples: their hash, its loudest sample (dBFS), its
    true peak (dBTP), and its length in seconds."""
    with wave.open(path, "rb") as w:
        if w.getsampwidth() != 2:
            raise Refused(f"{path}: not 16-bit")
        rate, frames, channels = w.getframerate(), w.getnframes(), w.getnchannels()
        data = w.readframes(frames)
    samples = array.array("h")
    samples.frombytes(data)
    if sys.byteorder == "big":
        samples.byteswap()
    peak = max(max(samples, default=0), -min(samples, default=0))
    true = max([float(peak)] + [between(samples[c::channels]) for c in range(channels)])
    return {
        "pcm": hashlib.sha256(data).hexdigest(),
        "peak_db": db(peak),
        "true_db": db(true),
        "seconds": round(frames / rate, 3),
    }


def silent(record):
    return record["peak_db"] is None or record["peak_db"] < FLOOR


# ------------------------------------------------------------------- bands
# (What `layers --band` prints, of either kind, and the stems in it.)


def band_of(out, what):
    """What `layers --band` printed: which kind of band it is ("tracks": a
    number before each line, the track's, which --solo takes, then the
    chair; "layers": no number, each line begins with its layer's word,
    which --solo takes) and its rows, of both kinds alike: where it plays
    (`chair 3`, a layer's word, or `-`), name, instrument, notes, state. A
    row's track number is its place, counted from 1."""
    rows = [line.split("\t") for line in out.splitlines()]
    if rows and all(len(row) == 6 for row in rows):
        numbered = [row[0] for row in rows] == [str(n) for n in range(1, len(rows) + 1)]
        if numbered and all(re.fullmatch(r"chair [1-9]\d*|-", row[1]) for row in rows):
            return "tracks", [row[1:] for row in rows]
    if rows and all(len(row) == 5 for row in rows):
        return "layers", rows
    raise Refused(
        f"{what}: --band printed neither a band of chairs (N, chair K, name, instrument, notes, "
        f"state) nor one of layers (layer, name, instrument, notes, state): {out[:300]!r}"
    )


def stems_of(kind, rows):
    """The stems of a band (see `band_of`), in its order: for each, where
    it plays (`key`), what its file is called (`name`), what it is called
    in words (`what`), what --solo takes to hear it alone (`solos`) and its
    tracks' names. Chairs: a chair each, a --solo for each of its tracks,
    and the tracks beside the chairs together. Layers: each layer that has
    a part (a part of no layer cannot be heard alone there)."""
    by = {}
    for n, row in enumerate(rows, 1):
        by.setdefault(row[0], []).append((str(n), row[1]))
    stems = []
    for key, tracks in by.items():
        names = [name for _, name in tracks]
        more = f"+{len(names) - 1}" if len(names) > 1 else ""
        stem = {"key": key, "tracks": names}
        if kind == "tracks":
            place = "beside the chairs" if key == "-" else key
            stem.update(
                name=slug(f"{place} {names[0]}") + more,
                what=f"{place} ({names[0]}{' ' + more if more else ''})",
                solos=[n for n, _ in tracks],
            )
        elif key != "-":
            stem.update(name=slug(key), what=f"{key} layer", solos=[key])
        if "solos" in stem:
            stems.append(stem)
    return stems


def paired(kinds, after, before):
    """Which stems of AFTER and BEFORE (see `stems_of`) are a pair: a list
    of (AFTER's or None, BEFORE's or None), and why none is where none is.
    Two bands of one kind: the same chair, or the same layer. One of each
    kind: only where both come to as many stems, none beside the chairs,
    of tracks called the same in the same order; then in that order."""
    if kinds["after"] == kinds["before"]:
        old = {stem["key"]: stem for stem in before}
        pairs = [(stem, old.pop(stem["key"], None)) for stem in after]
        return pairs + [(None, stem) for stem in old.values()], ""
    things = {"tracks": "chairs", "layers": "layers"}
    why = ""
    if len(after) != len(before):
        why = (
            f"AFTER's band has {len(after)} {things[kinds['after']]} with tracks and BEFORE's "
            f"{len(before)} {things[kinds['before']]}"
        )
    elif any(stem["key"] == "-" for stem in after + before):
        why = "tracks play beside the chairs"
    elif [stem["tracks"] for stem in after] != [stem["tracks"] for stem in before]:
        why = (
            f"the {things[kinds['after']]} of AFTER's band and the {things[kinds['before']]} of "
            "BEFORE's do not hold tracks of the same names in the same order"
        )
    if why:
        return [(stem, None) for stem in after] + [(None, stem) for stem in before], why
    return list(zip(after, before)), ""


# ---------------------------------------------------------------- rendering
# (Runs where the two commits were copied to: on the server, or here.)


class Render:
    def __init__(self, spec):
        self.spec = spec
        self.out = os.path.abspath(spec["out"])
        self.work = os.path.join(self.out, "work")
        self.result = {
            "files": [],
            "errors": [],
            "new_genres": [],
            "added_genres": [],
            "gone_genres": None,
            "new_instruments": [],
            "genres": [],
            "kinds": {},
            "plans": [],
        }
        self.bins = {}
        # Of each side: whether its app says its band (`--band`), and of
        # which kind it is (see `band_of`); of each song of a side, its
        # band where it was asked for; and the recordings of songs to make.
        self.tells = {}
        self.kinds = self.result["kinds"]
        self.bands = {}
        self.tasks = []
        self.live = set()
        self.lock = threading.Lock()

    def env(self):
        """The app's surroundings: a home of its own, no sound card, its
        temporary files in the run's folder."""
        home = os.path.join(self.work, "home")
        nopw = os.path.join(self.work, "no-pipewire")
        tmp = os.path.join(self.work, "tmp")
        for folder in (home, nopw, tmp):
            os.makedirs(folder, exist_ok=True)
        env = dict(os.environ)
        env.pop("GAMETA_VOICES", None)
        env.update(
            HOME=home,
            XDG_CONFIG_HOME=f"{home}/config",
            XDG_DATA_HOME=f"{home}/data",
            XDG_STATE_HOME=f"{home}/state",
            XDG_CACHE_HOME=f"{home}/cache",
            PIPEWIRE_RUNTIME_DIR=nopw,
            PULSE_SERVER="unix:/nonexistent",
            GAMETA_MUTE="1",
            BARE_MUTE="1",
            TMPDIR=tmp,
            TMP=tmp,
            TEMP=tmp,
        )
        return env

    def left(self, limit):
        """`limit` seconds, or what is left of the run's own time if less."""
        left = self.spec["deadline"] - time.time()
        if left <= 0 and self.spec["small"]:
            raise Refused(
                f"the {LOCAL_SECONDS // 60} minutes a run on this machine has are over: "
                "ask for less, or give --long"
            )
        if left <= 0:
            raise Refused(f"the {LONG_SECONDS // 3600} hours any run has are over")
        return min(limit, left)

    def stop(self):
        """Every process this run itself started that still runs, killed:
        those and no other. Each is killed through the handle the run got
        when it started it (which signals nothing once the process has
        been waited for), never by a number looked up, and never a group:
        what a compiler run had started finishes on its own."""
        with self.lock:
            live = list(self.live)
        for p in live:
            p.kill()

    def started(self, cmd, limit, what, **how):
        """`cmd` run to its end, in `limit` seconds or killed (see `stop`):
        (status, stdout, stderr)."""
        limit = self.left(limit)
        p = subprocess.Popen(cmd, text=True, **how)
        with self.lock:
            self.live.add(p)
        try:
            out, err = p.communicate(timeout=limit)
        except subprocess.TimeoutExpired:
            raise Refused(f"{what}: not done in {limit:.0f} s, and stopped") from None
        finally:
            p.kill()
            p.wait()
            with self.lock:
                self.live.discard(p)
        return p.returncode, out, err

    def app(self, side, *args):
        """The app of `side` run with `args`: (status, stdout, stderr)."""
        cmd = ["nice", self.bins[side], *args]
        pipes = {"stdout": subprocess.PIPE, "stderr": subprocess.PIPE, "env": self.env()}
        return self.started(cmd, APP_LIMIT, f"{side}: layers {' '.join(args)}", **pipes)

    def build(self, side):
        tree = os.path.abspath(self.spec["trees"][side])
        target = os.path.abspath(self.spec["targets"][side])
        cargo = shutil.which("cargo") or os.path.expanduser("~/.cargo/bin/cargo")
        jobs = str(self.spec["cargo_jobs"])
        cmd = ["nice", cargo, "build", "--locked", "--release", "-p", "layers", "-j", jobs]
        log = os.path.join(self.out, f"build-{side}.log")
        say(f"building {side} ({self.spec['heads'][side][:9]})")
        with open(log, "w") as f:
            tmp = self.env()["TMPDIR"]
            env = dict(os.environ, CARGO_TARGET_DIR=target, TMPDIR=tmp, TMP=tmp, TEMP=tmp)
            how = {"cwd": tree, "env": env, "stdout": f, "stderr": subprocess.STDOUT}
            status, _, _ = self.started(cmd, BUILD_LIMIT, f"building {side}", **how)
        if status != 0:
            with open(log) as f:
                last = "".join(f.readlines()[-15:])
            raise Refused(f"{side} ({self.spec['heads'][side]}) does not build:\n{last}")
        os.remove(log)
        self.bins[side] = os.path.join(target, "release", "layers")

    def measure(self, wav):
        """A WAV file measured, by a run of this script of its own (the
        measuring of several files at once is then several at once)."""
        me = [sys.executable, "-I", os.path.abspath(__file__), "--measure", wav]
        pipes = {"stdout": subprocess.PIPE, "stderr": subprocess.PIPE}
        status, out, err = self.started(me, APP_LIMIT, f"measuring {os.path.basename(wav)}", **pipes)
        if status != 0:
            raise Refused(f"{os.path.basename(wav)}: not measured: {err.strip()[-300:]}")
        return json.loads(out)

    def keep(self, wav, name, record):
        """A WAV file measured and kept as NAME.flac."""
        record.update(self.measure(wav))
        flac = os.path.join(self.out, f"{name}.flac")
        status, _, err = self.started(
            ["flac", "--silent", "--best", "-o", flac, wav], APP_LIMIT, f"{name}.flac", stderr=subprocess.PIPE
        )
        if status != 0:
            raise Refused(f"{name}.flac: flac failed: {err.strip()}")
        os.remove(wav)
        record["file"] = f"{name}.flac"
        return record

    def song(self, side, genre, seed, kind, solos=(), stem=None):
        """A song of `side` recorded: its whole band, or (a core, a stem)
        what `solos` name alone, a --solo each in the one export."""
        of = f"{kind}-{stem}" if stem else kind
        name = f"{slug(genre)}-{seed:02d}-{of}-{side}"
        wav = os.path.join(self.work, f"{name}.wav")
        args = ["--genre", genre, "--seed", str(seed), "--seconds", self.spec["seconds"]]
        for solo in solos:
            args += ["--solo", solo]
        # (A side that can says what is in the file it writes, in the same run.)
        tells = self.tells.get(side, False)
        status, out, err = self.app(side, *args, *(["--band"] if tells else []), "--export", wav)
        if status != 0:
            raise Refused(f"{name}: the export failed (status {status}): {err.strip()}")
        record = {"side": side, "genre": genre, "seed": seed, "kind": kind}
        if stem:
            record["stem"] = stem
        record = self.keep(wav, name, record)
        if tells:
            record["band"] = band_of(out, name)[1]
        return record

    def band(self, side, genre, seed):
        """The band of a song of `side` in the span asked, as its app says
        it, kept for the plan."""
        args = ["--genre", genre, "--seed", str(seed), "--seconds", self.spec["seconds"], "--band"]
        status, out, err = self.app(side, *args)
        what = f"{side.upper()}'s band of {genre} {seed}"
        if status != 0:
            raise Refused(f"{what}: not said (layers {' '.join(args)}: {err.strip()[-300:]})")
        kind, rows = band_of(out, what)
        if kind != self.kinds[side]:
            raise Refused(f"{what}: a band of {kind}, where its app's first was of {self.kinds[side]}")
        with self.lock:
            self.bands[(side, genre, seed)] = rows
        return None

    def words(self, side, genre, seed):
        name = f"{slug(genre)}-{seed:02d}-{side}.txt"
        status, out, err = self.app(side, "--genre", genre, "--seed", str(seed), "--words")
        if status != 0:
            raise Refused(f"{name}: the song in words failed: {err.strip()}")
        with open(os.path.join(self.out, name), "x") as f:
            f.write(out)
        return None

    def instrument(self, side, name, note):
        """NAME's phrases on `side` (on `note`, where AFTER said one): its
        record, or what says `side` has no such instrument."""
        base = f"instrument-{slug(name)}-{side}"
        folder = os.path.join(self.work, base)
        asked = name if note in (None, "-") else f"{name}@{note}"
        status, out, err = self.app(side, "--phrases", folder, asked)
        if status != 0 and side == "before" and "no instrument called" in err:
            return {"new": name}
        if status != 0:
            raise Refused(f"{base}: the phrases failed: {err.strip()}")
        said = out.strip().split("\t")
        if len(said) != 3:
            raise Refused(f"{base}: --phrases said {out!r}")
        record = {"side": side, "instrument": name, "kind": "instrument", "note": said[1]}
        record = self.keep(os.path.join(folder, said[2]), base, record)
        with open(os.path.join(folder, "phrases.txt")) as f:
            # (What plays when, without the heading: the phrases themselves.)
            record["phrases"] = [line.strip() for line in f if line.startswith("  ")]
        shutil.move(os.path.join(folder, "phrases.txt"), os.path.join(self.out, f"{base}.txt"))
        return record

    def all(self, tasks):
        """Every task run, `jobs` at once: what each gave, failures noted."""
        done = []
        pool = concurrent.futures.ThreadPoolExecutor(self.spec["jobs"])
        futures = [pool.submit(*task) for task in tasks]
        try:
            for k, future in enumerate(concurrent.futures.as_completed(futures), 1):
                try:
                    done.append(future.result())
                except (Refused, subprocess.SubprocessError, OSError, ValueError, wave.Error) as e:
                    self.result["errors"].append(str(e))
                if k % 10 == 0 or k == len(futures):
                    say(f"{k} of {len(futures)} done")
        finally:
            # (Stopped half way: nothing more is begun, what runs is killed.)
            pool.shutdown(wait=False, cancel_futures=True)
            if not all(f.done() for f in futures):
                self.stop()
            pool.shutdown(wait=True)
        return [d for d in done if d]

    def probe(self, side, what, *args):
        """Whether the app of `side` runs with `args`; `what` it is for is
        said when it does not."""
        status, _, err = self.app(side, *args)
        if status != 0:
            other = "Compare against a commit that can" if side == "before" else "Its app must"
            raise Refused(
                f"{side.upper()} ({self.spec['heads'][side]}) cannot {what} "
                f"(layers {' '.join(args)}: {err.strip()[-300:]}). {other}"
            )

    def alone(self, side, genre, seed, solos):
        """The export of the asked span by the app of `side` with a --solo
        for each of `solos`: its measure."""
        wav = os.path.join(self.work, f"probe-{side}-{'-'.join(solos)}.wav")
        asked = [x for solo in solos for x in ("--solo", solo)]
        args = ["--genre", genre, "--seed", str(seed), "--seconds", self.spec["seconds"]]
        self.probe(side, f"record {' + '.join(solos)} alone", *args, *asked, "--export", wav)
        measure = self.measure(wav)
        os.remove(wav)
        return measure

    def hears_several(self, side, songs):
        """Refused unless the export of the app of `side` with several
        --solo is of all of them heard together. Tried, not read off its
        help, and on any two things its --solo takes (two tracks of a
        band of chairs, two layers) that each sound alone in a song,
        asked for or not (a core or a stem is recorded as it is, what
        rests in it with it): the two together must be neither's
        recording (a commit that takes the last --solo alone gives the
        last one's)."""
        head, kind = f"{side.upper()} ({self.spec['heads'][side]})", self.kinds[side]
        things = "tracks" if kind == "tracks" else "layers"
        for genre, seed in songs[:3]:
            # (What may sound: what its band says does, where it said one.)
            rows = self.bands.get((side, genre, seed))
            if kind == "tracks":
                tried = [str(n) for n, row in enumerate(rows or [], 1) if row[4] == "sounds"]
            elif rows is not None:
                tried = list(dict.fromkeys(row[0] for row in rows if row[4] == "sounds" and row[0] != "-"))
            else:
                tried = WORDS
            sounding = []
            for solo in tried:
                measure = self.alone(side, genre, seed, [solo])
                if not silent(measure):
                    sounding.append((solo, measure["pcm"]))
                if len(sounding) == 2:
                    break
            if len(sounding) < 2:
                continue
            (x, x_alone), (y, y_alone) = sounding
            both = self.alone(side, genre, seed, [x, y])["pcm"]
            if both in (x_alone, y_alone):
                raise Refused(
                    f"{head} cannot record several {things} heard together in one export: "
                    f"with --solo {x} --solo {y} it records "
                    f"{x if both == x_alone else y} alone ({genre} {seed}). "
                    "A core of several, or a chair of several tracks, cannot be recorded with it: "
                    "name one in --core and leave --stems out, or compare against a commit that can"
                )
            return
        raise Refused(
            f"{head}: no song tried has two {things} sounding in its first "
            f"{self.spec['seconds']} s, so whether it records several together cannot be told. "
            "Ask for other seeds or more seconds, or name one in --core and leave --stems out"
        )

    def kind(self, side, genre, seed):
        """Which kind of band the app of `side` has, read off what its
        --band prints for a song (see `band_of`); one too old to have
        --band is from before chairs, and has layers."""
        status, out, err = self.app(side, "--genre", genre, "--seed", str(seed), "--seconds", "1", "--band")
        self.tells[side] = status == 0
        if status != 0 and side == "after":
            raise Refused(f"AFTER cannot say its band (layers --band: {err.strip()[-300:]})")
        self.kinds[side] = band_of(out, f"{side.upper()}'s band of {genre} {seed}")[0] if status == 0 else "layers"

    def can(self, pairs):
        """What each commit must do for what was asked, tried on it before
        any recording is made (`pairs`: the genres both commits have)."""
        spec = self.spec
        songs = [(genre, seed) for genre in pairs for seed in spec["seeds"]]
        if self.result["genres"] and spec["seeds"]:
            self.kind("after", self.result["genres"][0], spec["seeds"][0])
        if songs:
            genre, seed = songs[0]
            song = ["--genre", genre, "--seed", str(seed)]
            wav = os.path.join(self.work, "probe.wav")
            self.probe("before", "export a span of a song", *song, "--seconds", "1", "--export", wav)
            os.remove(wav)
            self.kind("before", genre, seed)
        core = spec["core"]
        numbers = bool(core) and core[0].isdigit()
        if core and ("tracks" if numbers else "layers") not in self.kinds.values():
            raise Refused(
                f"--core {','.join(core)}: "
                + (
                    "neither commit's band has chairs to number (its --band prints layers): "
                    "name layers by word"
                    if numbers
                    else "neither commit's band has layers (its --band prints chairs): name chairs by number"
                )
            )
        named = len(set(self.kinds.values())) > 1 or "tracks" in self.kinds.values()
        if "before" in self.kinds and not self.tells["before"] and (spec["stems"] or core and named):
            raise Refused(
                f"BEFORE ({spec['heads']['before']}) cannot say its band (it has no --band), and "
                + ("its stems are read off it" if spec["stems"] else "its layers are paired with chairs by it")
                + ". Compare against a commit that can"
            )
        # One thing alone, as each side's --solo takes it: a layer asked
        # for by word, or a track by its number.
        for side, kind in self.kinds.items():
            genre = (self.result["genres"] if side == "after" else pairs)[0]
            song = ["--genre", genre, "--seed", str(spec["seeds"][0]), "--seconds", "1"]
            wav = os.path.join(self.work, "probe.wav")
            if kind == "tracks":
                tried = ["1"] if core or spec["stems"] else []
            else:
                tried = [] if numbers else list(core)
            for solo in tried:
                self.probe(side, f"record {solo} alone", *song, "--solo", solo, "--export", wav)
                os.remove(wav)
        if spec["instruments"]:
            # (It is asked for an instrument nobody has: a commit with
            # phrases says there is none, one without says something else.)
            nobody = os.path.join(self.work, "probe-phrases")
            status, _, err = self.app("before", "--phrases", nobody, "an instrument nobody has")
            if "no instrument called" not in err:
                raise Refused(
                    f"BEFORE ({spec['heads']['before']}) cannot record an instrument's phrases "
                    f"(layers --phrases: {err.strip()[-300:]}). Compare instruments against a commit that can"
                )

    def genres(self):
        """The genres to record, as AFTER calls them, the new ones noted:
        those asked for, and with a new one among them every genre both
        commits have (but for --alone)."""
        result, spec = self.result, self.spec
        status, out, err = self.app("after", "--genres")
        if status != 0:
            raise Refused(f"AFTER has no --genres: {err.strip()}")
        # (A genre is asked for in any case, and called what AFTER calls it.)
        has = {name.lower(): name for name in out.splitlines()}
        asked = list(has) if spec["genres"] == ["all"] else [g.lower() for g in spec["genres"]]
        for genre in asked:
            if genre not in has or asked.count(genre) > 1:
                raise Refused(f"no genre {genre!r} at AFTER, or named twice (there are: {', '.join(has.values())})")
        # What BEFORE has: its own list, or (a commit from before --genres)
        # each genre tried.
        status, out, _ = self.app("before", "--genres")
        names = out.splitlines() if status == 0 else None
        if names is None:
            # (A commit from before --genres names its genres when asked
            # for one it has not: "no genre ... (there are: A, B)".)
            _, _, err = self.app("before", "--genre", "a genre nobody has", "--seed", "1", "--words")
            there = re.search(r"\(there are: (.+)\)", err)
            names = [name.strip() for name in there[1].split(",")] if there else None
        listed = {name.lower() for name in names} if names is not None else None
        first = str(spec["seeds"][0]) if spec["seeds"] else "1"

        def old(genre):
            if listed is not None:
                return genre in listed
            status, _, err = self.app("before", "--genre", has[genre], "--seed", first, "--words")
            if status != 0 and "no genre" not in err:
                raise Refused(f"BEFORE cannot write {has[genre]} {first} in words: {err.strip()}")
            return status == 0

        new = [genre for genre in asked if not old(genre)]
        if new and asked and not spec["alone"]:
            added = [genre for genre in has if genre not in asked and old(genre)]
            result["added_genres"] = [has[genre] for genre in added]
            asked = [genre for genre in has if genre in asked or genre in added]
        if listed is not None:
            result["gone_genres"] = sorted(name for name in names if name.lower() not in has)
        result["new_genres"] = [has[genre] for genre in new]
        result["genres"] = [has[genre] for genre in asked]

    def core_of(self, side, stems, pairs, rows):
        """What --solo takes on `side` to hear the core asked for in a
        song (`stems`: each side's, `pairs`: see `paired`, `rows`: the
        song's band as this side said it, None where it cannot); None
        where this side has none: chairs, when the song has not every
        chair named, or what the other side's names are here is not
        known (no pair); layers named by their words, when its band has
        none of them (with one of them it is recorded as asked, the
        others resting). A side too old to say its band is recorded as
        asked too, which is no word that the core is in its song: that
        is known only of what it records (`plan`, `core_in`)."""
        core, kind = self.spec["core"], self.kinds[side]
        numbers = core[0].isdigit()
        if kind == "layers" and not numbers:
            return list(core) if rows is None or any(row[0] in core for row in rows) else None
        other = "before" if side == "after" else "after"
        solos = []
        for key in [f"chair {member}" for member in core] if numbers else core:
            if kind == "tracks" and numbers:
                found = [stem for stem in stems[side] if stem["key"] == key]
            else:
                # (Named as the other side names it: this side's of the pair.)
                sided = [dict(zip(SIDES, pair)) for pair in pairs]
                found = [p[side] for p in sided if p[side] and p[other] and p[other]["key"] == key]
            if not found:
                return None
            solos += found[0]["solos"]
        return solos

    def plan(self, olds):
        """The recordings of songs to make (`olds`: the genres both commits
        have): each song's whole band and, as asked, its stems and its
        core, on each side as its own band says them; which are pairs
        (`paired`) goes to the result. A core that no song of the round
        has on either side is refused here, with nothing recorded, and
        so are stems where no song has one: what was asked for would not
        be in the round at all. (That a song has the core is what a band
        says. Of a side that cannot say its band it is not known here:
        its core is recorded, that side named in the plan's `unsaid`,
        and the round is judged by what was recorded, `core_in`.) Where a recording takes several --solo,
        that its side hears them together is tried first."""
        result, spec = self.result, self.spec
        core, stems = spec["core"], spec["stems"]
        sides = lambda genre: [side for side in SIDES if side == "after" or genre in olds]
        songs = [(genre, seed) for genre in result["genres"] for seed in spec["seeds"]]
        if stems or core:
            # (Of every side that says its band. One that cannot is from
            # before chairs and was refused already for anything but a
            # core of layers by their words, against another of its kind.)
            asks = [
                (self.band, side, genre, seed)
                for genre, seed in songs
                for side in sides(genre)
                if self.tells.get(side)
            ]
            say(f"{len(asks)} bands")
            self.all(asks)
            if result["errors"]:
                raise Refused("not every band was said: nothing was recorded")
        for genre, seed in songs:
            has = {side: stems_of(self.kinds[side], self.bands.get((side, genre, seed), [])) for side in sides(genre)}
            if "before" in has:
                pairs, why = paired(self.kinds, has["after"], has["before"])
            else:
                pairs, why = [(stem, None) for stem in has["after"]], ""
            plan = {"genre": genre, "seed": seed, "why": why, "stems": [], "core": {}, "unsaid": []}
            for side in sides(genre):
                self.tasks.append((self.words, side, genre, seed))
                self.tasks.append((self.song, side, genre, seed, "full"))
                rows = self.bands.get((side, genre, seed))
                solos = self.core_of(side, has, pairs, rows) if core else None
                plan["core"][side] = solos is not None
                if solos is not None:
                    self.tasks.append((self.song, side, genre, seed, "core", solos))
                    if rows is None:
                        plan["unsaid"].append(side)
                for stem in has[side] if stems else []:
                    self.tasks.append((self.song, side, genre, seed, "stem", stem["solos"], stem["name"]))
            for after, before in pairs if stems else []:
                names = [stem and stem["what"] for stem in (after, before)]
                what = names[0] or names[1]
                if after and before and names[0] != names[1]:
                    what = f"{names[0]}, BEFORE's {names[1]}"
                plan["stems"].append(
                    {"what": what, "after": after and after["name"], "before": before and before["name"]}
                )
            result["plans"].append(plan)
        plans = result["plans"]
        if core and plans and not any(plan["unsaid"] or any(plan["core"].values()) for plan in plans):
            raise Refused(
                f"--core {','.join(core)}: nothing of it in any song of the round, on either side: no "
                "band has what it names (a band of chairs: every chair numbered; a band of layers: one "
                "of the layers named, at least). `layers --band` prints a song's band. Nothing was recorded"
            )
        if stems and plans and not any(plan["stems"] for plan in plans):
            raise Refused(
                "--stems: no stem of any song of the round, on either side: no band has a chair, or a "
                "layer with a part, to hear alone (`layers --band` prints a song's band). Nothing was recorded"
            )
        for side in SIDES:
            several = [t for t in self.tasks if t[0] == self.song and t[1] == side and len(t[5:6] and t[5]) > 1]
            if several:
                self.hears_several(side, list(dict.fromkeys((t[2], t[3]) for t in several)))

    def run(self):
        result, spec = self.result, self.spec
        if not shutil.which("flac"):
            raise Refused("no `flac` here: the recordings are kept as FLAC")
        for side in SIDES:
            self.build(side)
        self.genres()
        olds = [genre for genre in result["genres"] if genre not in result["new_genres"]]
        self.can(olds)
        self.plan(olds)
        # The instruments first: what AFTER played each on is what BEFORE
        # is asked for, and a BEFORE that plays another note is found here,
        # before any song is recorded.
        phrases = []
        if spec["instruments"]:
            say(f"{len(spec['instruments'])} instruments")
            after = self.all([(self.instrument, "after", n, None) for n in spec["instruments"]])
            self.fits(0, sum(r["seconds"] for r in after) * 2)
            again = [(self.instrument, "before", r["instrument"], r["note"]) for r in after]
            notes = {r["instrument"]: r["note"] for r in after}
            phrases += after
            for record in self.all(again):
                if "new" in record:
                    result["new_instruments"].append(record["new"])
                    continue
                phrases.append(record)
                if record["note"] != notes[record["instrument"]]:
                    raise Refused(
                        f"BEFORE ({spec['heads']['before']}) plays {record['instrument']} on note "
                        f"{record['note']} when asked for note {notes[record['instrument']]}, the one "
                        "AFTER played: the two would not be the same notes. Nothing else was recorded"
                    )
        tasks = self.tasks
        songs = sum(1 for t in tasks if t[0] == self.song)
        self.fits(songs, sum(r["seconds"] for r in phrases))
        say(f"{songs} recordings of songs")
        result["files"] += self.all(tasks) + phrases

    def fits(self, songs, phrases):
        """Refused on this machine, without --long, when `songs` recordings
        of the span asked and `phrases` seconds of instruments alone are
        more audio than a run here may make."""
        audio = songs * float(self.spec["seconds"]) + phrases
        if self.spec["small"] and audio > LOCAL_AUDIO:
            raise Refused(
                f"{audio / 60:.0f} minutes of audio ({songs} recordings of {self.spec['seconds']} s, "
                f"{phrases:.0f} s of instruments alone): more than {LOCAL_AUDIO // 60} on this "
                "machine needs --long (or the build server)"
            )


# Whether a signal to stop still stops what is going on. The first one
# does; after it, and while a round's own files are written, a signal is
# taken and nothing is interrupted: the round ends as a folder that says
# how it went, whatever arrives while it is being finished.
STOPS = {"armed": True}


def stopped(signum, _):
    if STOPS["armed"]:
        STOPS["armed"] = False
        raise KeyboardInterrupt


def stoppable():
    for signum in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, stopped)


def render(spec_path):
    with open(spec_path) as f:
        spec = json.load(f)
    r = Render(spec)
    os.makedirs(r.out)
    stoppable()
    try:
        r.run()
    except Refused as e:
        # (What was asked for cannot be done, or cannot be done here.)
        r.result["errors"].append(str(e))
        r.result["refused"] = True
    except (subprocess.SubprocessError, OSError, ValueError) as e:
        r.result["errors"].append(f"{type(e).__name__}: {e}")
    except KeyboardInterrupt:
        r.result["errors"].append("the rendering was stopped before it was done")
    finally:
        r.stop()
        shutil.rmtree(r.work, ignore_errors=True)
        for record in r.result["files"]:
            record["sha256"] = sha256_of(os.path.join(r.out, record["file"]))
        with open(os.path.join(r.out, "result.json"), "w") as f:
            json.dump(r.result, f, indent=1)
    for error in r.result["errors"]:
        say(f"FAILED: {error}")
    return 1 if r.result["errors"] else 0


# ------------------------------------------------------------------ driving
# (Runs in the checkout.)


def git(root, *args):
    p = subprocess.run(["git", "-C", root, *args], capture_output=True, text=True)
    if p.returncode != 0:
        raise Refused(f"git {' '.join(args)}: {p.stderr.strip()}")
    return p.stdout.strip()


def commit_in(root, commit, folder):
    """What git has of `commit`, written out in the new `folder`: the
    commit and nothing of the checkout's folder."""
    os.makedirs(folder)
    archive = subprocess.Popen(["git", "-C", root, "archive", "--format=tar", commit], stdout=subprocess.PIPE)
    unpacked = subprocess.run(["tar", "-x", "-C", folder], stdin=archive.stdout).returncode
    archive.stdout.close()
    if archive.wait() != 0 or unpacked != 0:
        raise Refused(f"{commit} could not be written out to {folder}")


def seeds_of(text):
    """`1..10` (both ends) or `1,4,9`."""
    m = re.fullmatch(r"(\d+)\.\.(\d+)", text)
    if m and int(m[1]) <= int(m[2]) and int(m[2]) - int(m[1]) < 1000:
        return list(range(int(m[1]), int(m[2]) + 1))
    if re.fullmatch(r"\d+(,\d+)*", text):
        seeds = [int(s) for s in text.split(",")]
        if len(set(seeds)) == len(seeds):
            return seeds
    raise Refused(f"--seeds {text!r}: give a range (1..10) or a list (1,4,9)")


def new_round(out):
    """A folder for this run that no run has had: DIR/round-N.part, N one
    more than any round there, whole, failed or unfinished. The number is
    this run's only if, once the folder is made, nothing else in DIR has
    it (a run that listed DIR before another finished round N would
    otherwise make a second one)."""
    os.makedirs(out, exist_ok=True)
    rounds = lambda: [re.fullmatch(r"round-(\d+)(\..*)?", name) for name in os.listdir(out)]
    while True:
        n = max([int(m[1]) for m in rounds() if m], default=0) + 1
        try:
            os.mkdir(os.path.join(out, f"round-{n}.part"))
        except FileExistsError:
            continue
        if sum(1 for m in rounds() if m and int(m[1]) == n) == 1:
            return n
        os.rmdir(os.path.join(out, f"round-{n}.part"))


class Server:
    """The build server, through koh: a folder there that is this run's
    alone, the two commits copied into it, the rendering a job in it, the
    recordings copied back, the folder removed."""

    def __init__(self, server, run):
        self.server, self.dir, self.job = server, f"gameta-clips/{run}", None

    def koh(self, *args, capture=False):
        """A koh command, made again while the server is busy or not
        reached (nothing ran): its result."""
        for _ in range(40):
            p = subprocess.run(["koh", *args], capture_output=capture, text=True)
            if p.returncode not in (3, 75):
                return p
            say("the server is busy or not reached, trying again in 30 s")
            time.sleep(30)
        return p

    def must(self, what, *args):
        p = self.koh(*args, capture=True)
        if p.returncode != 0:
            raise Refused(f"{what}: koh {args[0]} exit {p.returncode}: {p.stderr.strip()[-400:]}")
        return p.stdout

    def copy(self, what, source, to, there=None):
        """rsync over koh (`SERVER:PATH` is the server's), once the server
        has answered a koh command (made again while it is busy or not
        reached), which makes the folder `there` on it if one is given."""
        self.must(what, "exec", self.server, "--", *(["mkdir", "-p", there] if there else ["true"]))
        p = subprocess.run(["rsync", "-a", "-e", "koh rsh", source, to], capture_output=True, text=True)
        if p.returncode != 0:
            raise Refused(f"{what}: rsync exit {p.returncode}: {p.stderr.strip()[-400:]}")

    def send(self, tree, to):
        self.copy(f"copying {tree}", f"{tree}/", f"{self.server}:{self.dir}/{to}/", f"{self.dir}/{to}")

    def send_file(self, path):
        self.copy(f"copying {path}", path, f"{self.server}:{self.dir}/", self.dir)

    def has_job(self):
        # (A line a job, its name first and a tab after it; records end with
        # a line feed, which alone splits them.)
        p = self.koh("jobs", self.server, capture=True)
        return p.returncode == 0 and any(l.split("\t", 1)[0] == self.job for l in p.stdout.split("\n"))

    def render(self, job, log):
        """The rendering as job `job`, waited for: its status."""
        self.job = job
        line = "exec python3 -I clips.py --render spec.json"
        p = self.koh("run", self.server, "-C", self.dir, "--name", job, "--", "sh", "-c", line, capture=True)
        if p.returncode != 0 and not self.has_job():
            raise Refused(f"the job did not start: koh run exit {p.returncode}: {p.stderr.strip()}")
        began = time.time()
        while True:
            p = self.koh("wait", self.server, job, "--timeout", "590", "--tail", "2", capture=True)
            # (124 is still running; koh
            # failing with a line of its own (3 or 255) is a poll that got
            # no answer, made again while the rendering can still be going;
            # any other status is the job's own, and a job the server does
            # not know is 127.)
            unanswered = (
                p.returncode in (3, 255)
                and re.search(r"^koh: ", p.stderr, re.M)
                and time.time() - began < LONG_SECONDS
            )
            if unanswered:
                say("the server did not answer about the rendering, asking again in 30 s")
                time.sleep(30)
                continue
            if p.returncode != 124:
                break
            for text in p.stdout.strip().splitlines()[-1:]:
                say(f"still rendering: {text.removeprefix('clips: ')}")
        self.job = None
        logs = self.koh("logs", self.server, job, "--all", capture=True)
        with open(log, "w") as f:
            f.write(logs.stdout)
            if logs.returncode != 0:
                lost = f"the log was not read whole: koh logs exit {logs.returncode}: {logs.stderr.strip()[-200:]}"
                say(lost)
                f.write(f"\nclips: {lost}\n")
        return p.returncode

    def fetch(self, out, to):
        self.copy("copying the recordings back", f"{self.server}:{self.dir}/{out}/", f"{to}/")

    def stop(self):
        if self.job:
            say(f"stopping {self.job} on the server")
            subprocess.run(["koh", "kill", self.server, self.job], capture_output=True)
            subprocess.run(["koh", "wait", self.server, self.job, "--timeout", "60"], capture_output=True)

    def remove(self):
        """The run's folder on the server, gone: the copies of both
        commits, what they built, everything."""
        p = self.koh("exec", self.server, "--", "rm", "-rf", self.dir, capture=True)
        if p.returncode != 0:
            return (
                f"NOT REMOVED on the server: ~/{self.dir}, with the copies of both commits and what "
                f"they built (koh exit {p.returncode}: {p.stderr.strip()[-200:]}). The recordings here "
                "are whole; remove that folder by hand"
            )
        return None


def part_line(row):
    """A part of a band, as the table says it: "riff: djent (212 notes)";
    one with no note there by its name and instrument alone."""
    notes = {"0": "", "1": " (1 note)"}.get(row[3], f" ({row[3]} notes)")
    return f"{row[1]}: {row[2]}{notes}"


def band_change(after, before):
    """What differs between two bands as heard (rows of `band_of`: where
    it plays, part, instrument, notes, state), in words; nothing where
    nothing does."""
    old, new = {row[1]: row for row in before}, {row[1]: row for row in after}
    said = []
    for name, row in new.items():
        was = old.get(name)
        if was is None:
            said.append(f"{name} is new ({row[2]}, {row[4]})")
            continue
        bits = []
        if row[2] != was[2]:
            bits.append(f"plays {row[2]} (was {was[2]})")
        if row[4] != was[4]:
            bits.append(f"{row[4]} (was: {was[4]})")
        if row[3] != was[3]:
            bits.append(f"{row[3]} notes (was {was[3]})")
        if bits:
            said.append(f"{name}: {', '.join(bits)}")
    said += [f"{name} is gone (was {was[2]}, {was[4]})" for name, was in old.items() if name not in new]
    return said


def tp(record):
    """A recording's true peak as the README says it."""
    return "silence" if record["true_db"] is None else f"{shown(record['true_db'])} dBTP"


def solos_said(kind, own):
    """How one side heard a stem or a core alone, in words (`own`: it was
    named as this side's band names things)."""
    if kind == "tracks":
        which = "each chair's tracks" if own else "the tracks of the chairs paired with them"
        return f"its band has chairs: a `--solo N` for {which} (N: the track's number in its `--band`)"
    which = "each layer" if own else "the layers paired with them"
    return f"its band has layers: a `--solo LAYER` for {which} (the word its `--band` prints)"


def stems_said(spec, result):
    """The README's lines on stems and the core: what was done on each
    side, and which songs' stems are not paired and why."""
    kinds, plans = result.get("kinds", {}), result.get("plans", [])
    core = spec["core"]
    numbers = bool(core) and core[0].isdigit()
    lines = []
    if spec["stems"]:
        lines.append(
            "- Stems (`stem`): each song also with one chair (a band of chairs) or one layer (a band "
            "of layers) heard and the rest not, each one export of the same mix. "
            + " ".join(f"{side.upper()}: {solos_said(kinds[side], True)}." for side in SIDES if side in kinds)
            + " A chair's stem is named by its number and its first track (`+2`: two more tracks play "
            "there); tracks of no chair are one stem, beside the chairs. No stems were summed."
        )
    if core:
        named = "chairs " + ", ".join(core) if numbers else ", ".join(core)
        own = {side: (kinds[side] == "tracks") == numbers for side in SIDES if side in kinds}
        lines.append(
            f"- `core`: the {named} heard together and the rest not heard, in one export of the same mix. "
            + " ".join(f"{side.upper()}: {solos_said(kinds[side], own[side])}." for side in own)
            + " No stems were summed."
        )
    if (spec["stems"] or core) and len(set(kinds.values())) > 1:
        both = [p for p in plans if len(p["core"]) == 2]
        lines.append(
            f"- AFTER's bands have {'chairs' if kinds['after'] == 'tracks' else 'layers'} and BEFORE's "
            f"{'chairs' if kinds['before'] == 'tracks' else 'layers'}. A chair and a layer are a pair "
            "only in a song where both bands, as each app's `--band` prints them, come to as many "
            "chairs as layers with tracks, none beside the chairs, holding tracks of the same names in "
            f"the same order: then in that order. So paired: {sum(1 for p in both if not p['why'])} "
            f"of {len(both)} songs."
        )
        for p in both:
            if p["why"]:
                lines.append(
                    f"- **{p['genre']} {p['seed']}: stems NOT PAIRED** ({p['why']}). Each side's are "
                    "recorded under its own names; nothing says which of one is which of the other."
                )
    for p in plans:
        if spec["stems"] and not p["stems"]:
            lines.append(
                f"- **{p['genre']} {p['seed']}: no stems**: neither side's band there has a chair, or a "
                "layer with a part, to hear alone."
            )
        for side in [side for side, has in p["core"].items() if core and not has]:
            lines.append(
                f"- {p['genre']} {p['seed']}: no core of {side.upper()} (its band there has not every "
                "chair named, or none of the layers named, or they are the other side's names and "
                "the song's stems are not paired)."
            )
    return lines


def readme(round_dir, spec, result, pairs, words, failures, asked):
    """README.md of a round, as text: the pairs to listen to, and `words`
    (whether each song in words is the same before and after, by genre and
    seed). Every path in it is where the round is when it is finished
    (`round_dir`)."""
    heads, seconds = spec["heads"], spec["seconds"]
    path = lambda name: shlex.quote(os.path.join(round_dir, name))
    same = sum(1 for p in pairs if p["verdict"] == "same")
    differ = sum(1 for p in pairs if p["verdict"] == "DIFFERENT")
    new = sum(1 for p in pairs if p["verdict"] == "new")
    lone = sum(1 for p in pairs if p["verdict"] == "alone")
    none = sum(1 for p in pairs if p["verdict"] == "none")
    files = result["files"]
    o = []
    w = o.append
    w(f"# Recordings: {heads['after'][:9]} (after) against {heads['before'][:9]} (before)\n")
    if failures:
        w("**THIS ROUND FAILED. What is wrong with it:**\n")
        o.extend(f"- {failure}" for failure in failures)
        w("")
    w(f"- AFTER (new): `{heads['after']}`")
    w(
        "- **Stale if the branch has moved**: these are recordings of that commit and of no later "
        "one. `git rev-parse HEAD` in the checkout says where it is now."
    )
    w(f"- BEFORE (old): `{heads['before']}`")
    w(
        f"- {same + differ} pairs: **{same} sample-identical, {differ} different**; {new} new (no before)"
        + (f"; {lone} of one side only (not paired)" if lone else "")
        + (f"; {none} not recorded (no band of the song has it)." if none else ".")
    )
    loud = [f for f in files if f["true_db"] is not None]
    if loud:
        top = max(loud, key=lambda f: f["true_db"])
        over = [f"{f['file']} ({tp(f)})" for f in loud if f["true_db"] > CEILING]
        w(
            f"- Highest true peak of all {len(files)} files: {tp(top)} ({top['file']}). "
            + (f"**Over {CEILING:g} dBTP: {', '.join(over)}.**" if over else f"None is over {CEILING:g} dBTP.")
        )
    w(
        "- True peak: the curve through the samples read four times as finely as the samples "
        f"(dBTP). No recording may be over {CEILING:g}; one that never rises above {FLOOR:g} dBFS is silent."
    )
    w(f"- Each song: its first {seconds} s through the app's export (`layers --export`), one master bus.")
    o.extend(stems_said(spec, result))
    for genre in result["new_genres"]:
        w(f"- **{genre} is new**: BEFORE has no such genre, so it has no before.")
    if result["added_genres"]:
        w(
            f"- With a new genre in the round, the genres both commits have were recorded too, though "
            f"not asked for by name: {', '.join(result['added_genres'])}."
        )
    olds = [genre for genre in result["genres"] if genre not in result["new_genres"]]
    if result["new_genres"] and spec["alone"] and not olds:
        w(
            "- **Asked for with --alone: no genre that both commits have was recorded, so nothing "
            "in this round shows that the others did not move.**"
        )
    elif result["new_genres"] and spec["alone"]:
        w(f"- Asked for with --alone: of the genres both commits have, only {', '.join(olds)} recorded.")
    for genre in result["gone_genres"] or []:
        w(f"- **{genre} is gone**: BEFORE has this genre and AFTER has not. Nothing of it is recorded.")
    if result["gone_genres"] is None and result["genres"]:
        w("- BEFORE does not say which genres it has: a genre only it has would not be noticed here.")
    for name in result["new_instruments"]:
        w(f"- **{name} is new**: BEFORE has no such instrument, so it has no before.")
    w(f"- Made by: `{asked}`")
    w("- Nobody has listened to these: the command measures, it does not hear.\n")
    w("## Listen (the new one plays first)\n")
    w("```")
    for p in pairs:
        names = " ".join(path(f) for f in (p["after"], p["before"]) if f)
        # (Nothing to play where nothing was recorded: the line says so.)
        w(f"mpv {names}   # {p['what']}: {p['said']}" if names else f"# {p['what']}: {p['said']}")
    w("```\n")
    changed = [p for p in pairs if p["verdict"] == "DIFFERENT"]
    if changed:
        w("## What changed in the pairs that differ\n")
        w("The band as each side's own app says it is heard in these seconds (parts, instruments, how many notes).\n")
        o.extend(f"- {p['what']}: {p['change']}" for p in changed)
        w("")
    songs = [f for f in files if f["kind"] == "full" and f["side"] == "after"]
    if songs:
        w(f"## What is in each recording (the first {seconds} s)\n")
        w("Read from the score each AFTER file was made of, after the band was chosen, by the run of the app that wrote the file. `rests`: in the band, with no note in these seconds.\n")
        head = ["Song", "Full band", "Words"] + (["Core"] if spec["core"] else [])
        head += ["Sounds"] + (["In the core"] if spec["core"] else []) + ["Rests", "Left out by the band"]
        w("| " + " | ".join(head) + " |")
        w("|" + "---|" * len(head))
        verdict = {(p["key"]): p["verdict"] for p in pairs}
        cores = {(f["genre"], f["seed"]): f for f in files if f["kind"] == "core" and f["side"] == "after"}
        for f in sorted(songs, key=lambda f: (result["genres"].index(f["genre"]), f["seed"])):
            key = (f["genre"], f["seed"])
            of = lambda state, band: "; ".join(part_line(r) for r in band if r[4] == state) or "none"
            row = [f"{f['genre']} {f['seed']}", verdict.get((*key, "full"), "?"), words.get(key, "?")]
            if spec["core"]:
                row.append(verdict.get((*key, "core"), "?"))
            row.append(of("sounds", f["band"]))
            if spec["core"]:
                core = cores.get(key)
                row.append(of("sounds", core["band"]) if core else "?")
            row += [of("rests", f["band"]), of("left out", f["band"])]
            w("| " + " | ".join(row) + " |")
        w("\n`Words`: whether the song written out in words (`*-after.txt`, `*-before.txt`: its ideas, sections, who plays what) is the same before and after.\n")
    w("## Files\n")
    w(f"`files.tsv`: every recording with the hash of its samples, its true peak, its loudest sample and its length. `SHA256SUMS`: every file here (`cd {path('')} && sha256sum -c SHA256SUMS`). `HEADS.txt`: the two commits and what was asked. `render.log`: the run.")
    return "\n".join(o) + "\n"


def core_in(spec, result, by):
    """What failed where the core asked for is in no song of the round, as
    far as can be known (`by`: the recordings made). A band that has it
    says so; a side that cannot say its band has it in a song only where
    its recording of it is not silent. (Where every side says its band,
    this was refused before anything was recorded: `Render.plan`.)"""
    plans, core = result.get("plans", []), spec["core"]
    unsaid = [(p["genre"], p["seed"], "core", side) for p in plans for side in p.get("unsaid", [])]
    said = any(has and side not in p.get("unsaid", []) for p in plans for side, has in p["core"].items())
    # (A recording that was not made is a failure of its own, and shows
    # nothing either way.)
    if not core or not unsaid or said or not all(key in by and silent(by[key]) for key in unsaid):
        return []
    sides = sorted({key[3] for key in unsaid})
    heads = " and ".join(f"{side.upper()} ({spec['heads'][side][:9]})" for side in sides)
    rest = [side for side in SIDES if side not in sides]
    return [
        f"--core {','.join(core)}: nothing of it in any song of the round, on either side: "
        + "".join(f"no band of {side.upper()} has what it names; " for side in rest)
        + f"{heads} cannot say its band (it has no `--band`), and what it recorded for the core is "
        f"silence (nothing above {FLOOR:g} dBFS) in every song. `layers --band` prints a song's band"
    ]


def judge(spec, result):
    """The pairs, in the order they are listed, and what failed."""
    failures = list(result["errors"])
    if result.get("refused"):
        return [], failures
    seconds = float(spec["seconds"])
    of = lambda f: f["kind"] + (f" {f['stem']}" if "stem" in f else "")
    by = {(f.get("genre") or f["instrument"], f.get("seed"), of(f), f["side"]): f for f in result["files"]}
    plans = {(p["genre"], p["seed"]): p for p in result.get("plans", [])}
    pairs = []

    def pair(subject, seed, kind, what, new, has=(True, True), named=None, unsaid=()):
        """A pair of recordings judged. `has`: whether AFTER and BEFORE
        were to record it at all (a stem or a core only one side has is
        that side's alone, and no failure; a core no band of this song
        has on either side is none, and said so: a round where that is so
        of every song is refused before it records, `Render.plan`, or
        fails by what it recorded, `core_in`); `named`: what each side's
        is called, where not `kind`; `unsaid`: the sides that recorded it
        without a band to say it is there."""
        kinds = named or (kind, kind)
        after = by.get((subject, seed, kinds[0], "after")) if has[0] else None
        before = by.get((subject, seed, kinds[1], "before")) if has[1] else None
        p = {"key": (subject, seed, kind), "what": what, "after": None, "before": None, "change": ""}
        if after:
            p["after"] = after["file"]
        elif has[0]:
            failures.append(f"{what}: no AFTER recording")
        if new and has[0]:
            p["verdict"], p["said"] = "new", "NEW, no before"
        elif not (has[0] and has[1]):
            # (One side's alone, by the plan: nothing to compare it with.)
            if has[1] and not before:
                failures.append(f"{what}: no BEFORE recording")
            p["before"] = before["file"] if before else None
            if has[0] or has[1]:
                p["verdict"], p["said"] = "alone", f"{'AFTER' if has[0] else 'BEFORE'} only, not paired"
            else:
                p["verdict"], p["said"] = "none", "NOT RECORDED: no band of the song has it, on either side"
        elif not before:
            failures.append(f"{what}: no BEFORE recording")
            p["verdict"], p["said"] = "?", "the before is missing"
        elif not after:
            p["before"] = before["file"]
            p["verdict"], p["said"] = "?", "the after is missing"
        else:
            p["before"] = before["file"]
            alike = after["pcm"] == before["pcm"]
            p["verdict"] = "same" if alike else "DIFFERENT"
            p["said"] = "sample-identical" if alike else "DIFFERENT"
            if after.get("note") != before.get("note"):
                failures.append(f"{what}: played on note {after.get('note')} after and {before.get('note')} before")
            if not alike and "band" in after and "band" in before:
                change = band_change(after["band"], before["band"])
                p["change"] = "; ".join(change) or (
                    "the band is the same (the same parts on the same instruments with as many "
                    "notes): the difference is in the notes themselves or in the sound"
                )
            elif not alike and kind == "instrument" and after.get("phrases") != before.get("phrases"):
                p["change"] = (
                    f"the phrases are not the same: {len(after.get('phrases', []))} sounds in turn after, "
                    f"{len(before.get('phrases', []))} before ({after['seconds']:g} s and {before['seconds']:g} s). "
                    "What plays when is in the two `.txt` files beside them"
                )
            elif not alike and kind == "instrument":
                p["change"] = "the same phrases on the same note, at the same times: the difference is in the sound"
            elif not alike:
                p["change"] = (
                    "BEFORE is from before `layers --band` and cannot say its band: compare the two "
                    "songs in words (`*-after.txt`, `*-before.txt`)"
                )
        for side in (after, before):
            if side and side["true_db"] is not None and side["true_db"] > CEILING:
                p["said"] += f", {side['side'].upper()} OVER ({tp(side)})"
        if after and silent(after):
            p["said"] += ", SILENT (nothing of it plays in these seconds)"
        elif before and not after and silent(before) and "before" in unsaid:
            p["said"] += ", SILENT (BEFORE cannot say its band: nothing shows the core is in its song)"
        pairs.append(p)

    for genre in result["genres"]:
        new = genre in result["new_genres"]
        for seed in spec["seeds"]:
            pair(genre, seed, "full", f"{genre} {seed}, full band", new)
        numbers = bool(spec["core"]) and spec["core"][0].isdigit()
        core = " + ".join(f"chair {member}" if numbers else member for member in spec["core"])
        for seed in spec["seeds"] if spec["core"] else []:
            plan = plans.get((genre, seed), {})
            has = plan.get("core", {})
            has = (has.get("after", True), has.get("before", not new))
            pair(genre, seed, "core", f"{genre} {seed}, core ({core})", new, has, unsaid=plan.get("unsaid", ()))
        for seed in spec["seeds"]:
            for stem in plans.get((genre, seed), {}).get("stems", []):
                names = (f"stem {stem['after']}", f"stem {stem['before']}")
                has = (stem["after"] is not None, stem["before"] is not None)
                pair(genre, seed, "stem", f"{genre} {seed}, stem {stem['what']}", new, has, names)
    for name in spec["instruments"]:
        note = by.get((name, None, "instrument", "after"), {}).get("note", "-")
        on = "" if note == "-" else f" on MIDI note {note}"
        pair(name, None, "instrument", f"{name} alone{on}", name in result["new_instruments"])
    for f in result["files"]:
        if f["true_db"] is not None and f["true_db"] > CEILING:
            failures.append(f"{f['file']}: true peak {tp(f)}, over the ceiling of {CEILING:g} dBTP")
        if silent(f) and f["kind"] not in ("core", "stem"):
            failures.append(f"{f['file']}: silence (nothing above {FLOOR:g} dBFS)")
        if f["kind"] != "instrument" and abs(f["seconds"] - seconds) > 0.01:
            failures.append(f"{f['file']}: {f['seconds']} s long, not {seconds:g}")
    failures += core_in(spec, result, by)
    return pairs, failures


def finish(part, final, spec, result, pairs, failures, asked):
    """The round's own files written beside the recordings in `part`,
    which is `final` when it is done."""
    # Each song in words, before and after: the same or not.
    words = {}
    for genre in result["genres"]:
        for seed in spec["seeds"]:
            texts = []
            for side in SIDES:
                try:
                    with open(os.path.join(part, f"{slug(genre)}-{seed:02d}-{side}.txt")) as f:
                        texts.append(f.read())
                except OSError:
                    texts.append(None)
            if genre in result["new_genres"]:
                words[(genre, seed)] = "new"
            elif None in texts:
                words[(genre, seed)] = "?"
            else:
                words[(genre, seed)] = "same" if texts[0] == texts[1] else "DIFFERENT"
    with open(os.path.join(part, "README.md"), "w") as f:
        f.write(readme(final, spec, result, pairs, words, failures, asked))
    with open(os.path.join(part, "HEADS.txt"), "w") as f:
        f.write(f"after  {spec['heads']['after']}\nbefore {spec['heads']['before']}\n")
        f.write(f"asked  {asked}\n")
    with open(os.path.join(part, "files.tsv"), "w") as f:
        f.write("file\tsamples sha256\ttrue peak dBTP\tloudest sample dBFS\tseconds\n")
        for r in sorted(result["files"], key=lambda r: r["file"]):
            true, peak = (("silence" if v is None else shown(v)) for v in (r["true_db"], r["peak_db"]))
            f.write(f"{r['file']}\t{r['pcm']}\t{true}\t{peak}\t{r['seconds']}\n")
    if os.path.exists(os.path.join(part, "result.json")):
        os.remove(os.path.join(part, "result.json"))
    names = sorted(n for n in os.listdir(part) if n != "SHA256SUMS" and os.path.isfile(os.path.join(part, n)))
    with open(os.path.join(part, "SHA256SUMS"), "w") as f:
        for name in names:
            f.write(f"{sha256_of(os.path.join(part, name))}  {name}\n")


def asked_for(args):
    """What was asked, checked: what cannot be recorded is refused here,
    before anything is made."""
    seeds = seeds_of(args.seeds)
    try:
        seconds = float(args.seconds)
    except ValueError:
        seconds = 0.0
    if not 1.0 <= seconds <= 3600.0:
        raise Refused(f"--seconds {args.seconds!r}: from 1 to 3600")
    core = [l for l in args.core.split(",") if l]
    chairs = [member for member in core if re.fullmatch(r"[1-9]\d*", member)]
    for member in core:
        if (member not in WORDS and member not in chairs) or core.count(member) > 1 or 0 < len(chairs) < len(core):
            raise Refused(
                f"--core {args.core!r}: chairs by their numbers (1,2: a commit whose band has chairs), "
                f"or layers by their words ({', '.join(WORDS)}: a commit whose band has layers), each "
                "once, and not both"
            )
    genres = [g.strip() for g in args.genres.split(",") if g.strip()]
    genres = [] if genres == ["none"] else genres
    if len(set(args.instruments)) != len(args.instruments):
        raise Refused("--instruments: an instrument is named twice")
    if not genres and not args.instruments:
        raise Refused("nothing asked for: --genres none and no --instruments")
    local = os.environ.get("CLIPS_SERVER", DEFAULT_SERVER) == "local"
    most = LOCAL_JOBS if local else 32
    if not 1 <= args.jobs <= most:
        here = " on this machine (CLIPS_SERVER=local)" if local else ""
        raise Refused(f"--jobs {args.jobs}: from 1 to {most}{here}")
    if local and not args.long:
        if genres == ["all"]:
            raise Refused(
                "every genre, on this machine (CLIPS_SERVER=local): that is plainly more than "
                f"{LOCAL_SECONDS // 60} minutes. Name the genres, or give --long"
            )
        audio = len(genres) * len(seeds) * (2 if core else 1) * 2 * seconds
        audio += len(args.instruments) * 2 * PHRASES
        if audio > LOCAL_AUDIO:
            raise Refused(
                f"{audio / 60:.0f} minutes of audio asked for on this machine (CLIPS_SERVER=local): "
                f"more than {LOCAL_AUDIO // 60} needs --long (or the build server)"
            )
    return {
        "genres": genres,
        "seeds": seeds if genres else [],
        "seconds": f"{seconds:g}",
        "core": core,
        "stems": args.stems,
        "instruments": args.instruments,
        "alone": args.alone,
        "jobs": args.jobs,
        "cargo_jobs": args.jobs if local else args.jobs * 2,
        "small": local and not args.long,
        "deadline": time.time() + (LOCAL_SECONDS if local and not args.long else LONG_SECONDS),
    }


# What a run's folder is called: NAME-rN-DATE-TIME-WORD (see `drive`). The
# folders of runs live in a folder of their own that only this command
# makes (RUNS, in CLIPS_WORK), and only a name of this form in it is ever
# taken for a run's: nothing else there or anywhere is touched.
RUNS = "gameta-clips-runs"
RUN = re.compile(r"[A-Za-z0-9_][A-Za-z0-9._-]*-r\d+-\d{8}-\d{6}-[0-9a-f]{8}")


def swept(runs, work):
    """This run's hold on its folder `work` (a lock on the file beside it,
    kept while the run lives), and the folders of runs that were killed
    outright removed: those in `runs` (this command's own folder of runs)
    that are named as a run's is, whose hold is over a minute old and
    nobody has any more. Anything else in `runs` is left as it is."""
    held = open(f"{work}.lock", "w")
    fcntl.flock(held, fcntl.LOCK_EX)
    for name in os.listdir(runs):
        other = os.path.join(runs, name)
        if not name.endswith(".lock") or not RUN.fullmatch(name.removesuffix(".lock")):
            continue
        if other == held.name or os.path.islink(other) or not os.path.isfile(other):
            continue
        try:
            # (A run a moment old may not have taken its hold yet.)
            if time.time() - os.path.getmtime(other) < 60:
                continue
            with open(other) as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                folder = other.removesuffix(".lock")
                if os.path.isdir(folder) and not os.path.islink(folder):
                    shutil.rmtree(folder, ignore_errors=True)
                os.remove(other)
        except OSError:
            continue
    return held


def record(root, spec, part, run, work, left):
    """The run itself: both commits written out, built and recorded where
    CLIPS_SERVER says, the recordings brought to `part`. What the
    rendering said of itself (None if it said nothing) and its status.
    Everything it made anywhere but in `part` is removed, however it ends;
    what could not be removed is said in `left`."""
    local = os.environ.get("CLIPS_SERVER", DEFAULT_SERVER) == "local"
    log = os.path.join(part, "render.log")
    remote = None if local else Server(os.environ.get("CLIPS_SERVER", DEFAULT_SERVER), run)
    child = None
    try:
        for side in SIDES:
            commit_in(root, spec["heads"][side], os.path.join(work, side))
        spec_path = os.path.join(work, "spec.json")
        if local:
            spec["out"] = os.path.join(work, "out")
            spec["trees"] = {side: os.path.join(work, side) for side in SIDES}
            spec["targets"] = {side: os.path.join(work, f"{side}.target") for side in SIDES}
        else:
            spec["out"] = "out"
            spec["trees"] = {side: side for side in SIDES}
            spec["targets"] = {side: f"{side}.target" for side in SIDES}
        with open(spec_path, "w") as f:
            json.dump(spec, f)
        if local:
            say("building and rendering here (CLIPS_SERVER=local)")
            with open(log, "w") as f:
                me = [sys.executable, "-I", os.path.abspath(__file__), "--render", spec_path]
                child = subprocess.Popen(me, stdout=f, stderr=subprocess.STDOUT, start_new_session=True)
                status = child.wait()
            if os.path.isdir(spec["out"]):
                for entry in os.listdir(spec["out"]):
                    shutil.move(os.path.join(spec["out"], entry), part)
        else:
            say(f"copying both commits to the server (~/{remote.dir}, removed when this ends)")
            for side in SIDES:
                remote.send(os.path.join(work, side), side)
            remote.send_file(spec_path)
            remote.send_file(os.path.abspath(__file__))
            say("building and rendering on the server: both commits are built from nothing, then minutes for a few songs")
            status = remote.render(f"clips-{run}", log)
            remote.fetch("out", part)
    finally:
        # (From here nothing interrupts: what was made elsewhere is
        # cleared away and the round is told to its end, whatever arrives.)
        STOPS["armed"] = False
        if child and child.poll() is None:
            # (It stops what it started, then itself.)
            child.terminate()
            try:
                child.wait(timeout=30)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
        if remote:
            remote.stop()
            left.extend(filter(None, [remote.remove()]))
        shutil.rmtree(work, ignore_errors=True)
    try:
        with open(os.path.join(part, "result.json")) as f:
            result = json.load(f)
    except (OSError, ValueError):
        return None, status
    for f in result["files"]:
        try:
            came = sha256_of(os.path.join(part, f["file"]))
        except OSError:
            came = None
        if came != f["sha256"]:
            result["errors"].append(f"{f['file']}: not the file that was rendered (lost or changed on the way)")
    if status != 0 and not result["errors"]:
        result["errors"].append(f"the rendering ended with status {status}; see render.log")
    return result, status


def nothing(why):
    """What a run that recorded nothing says of itself: only `why`."""
    return {
        "files": [],
        "errors": [why],
        "refused": True,
        "genres": [],
        "new_genres": [],
        "added_genres": [],
        "gone_genres": [],
        "new_instruments": [],
        "kinds": {},
        "plans": [],
    }


def drive(args, asked):
    root = git(os.path.dirname(os.path.abspath(__file__)), "rev-parse", "--show-toplevel")
    dirty = git(root, "status", "--porcelain", "--untracked-files=all")
    if dirty:
        raise Refused(
            "this checkout has uncommitted changes or untracked files; the head you are looking at "
            f"would not be what is recorded. Commit first:\n{dirty}"
        )
    heads = {"after": git(root, "rev-parse", "HEAD")}
    try:
        heads["before"] = git(root, "rev-parse", "--verify", "--quiet", f"{args.against}^{{commit}}")
    except Refused:
        raise Refused(f"--against {args.against!r}: git knows no such commit here (fetch it first)") from None
    spec = dict(asked_for(args), heads=heads)
    out = os.path.abspath(args.out)
    try:
        (out + asked).encode("utf-8")
    except UnicodeEncodeError:
        raise Refused("--out and what else is asked must be UTF-8: the README names them") from None
    name = os.environ.get("CLIPS_NAME")
    if name is None:
        folder = re.sub(r"[^A-Za-z0-9._-]", "-", os.path.basename(root)).lstrip(".-") or "checkout"
        name = f"{folder}-{hashlib.sha256(os.fsencode(root)).hexdigest()[:8]}"
    if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9._-]*", name):
        raise Refused(f"CLIPS_NAME may hold only A-Z a-z 0-9 . _ - (got {name!r})")
    cache = os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache")
    # (A relative CLIPS_WORK is one place whatever folder this is run from.)
    works = os.path.join(root, os.environ.get("CLIPS_WORK") or os.path.join(cache, "gameta-clips"))
    runs = os.path.join(works, RUNS)

    n = new_round(out)
    part, final = os.path.join(out, f"round-{n}.part"), os.path.join(out, f"round-{n}")
    say(f"round {n} in {out}")
    say(f"AFTER  {heads['after']} (this checkout's head)")
    say(f"BEFORE {heads['before']}")
    stoppable()
    # From here on the round has its number, and whatever happens it ends
    # as round-N or as round-N.failed with a README that says why.
    code, result, held, left = 1, None, None, []
    try:
        run = f"{name}-r{n}-{time.strftime('%Y%m%d-%H%M%S')}-{secrets.token_hex(4)}"
        if not RUN.fullmatch(run):
            raise Refused(f"this run's own name is not a run's: {run!r}")
        work = os.path.join(runs, run)
        os.makedirs(work)
        held = swept(runs, work)
        result, status = record(root, spec, part, run, work, left)
        if result is None:
            result = nothing(f"the rendering was stopped or died before it said what it made (status {status}); see render.log")
    except KeyboardInterrupt:
        code, result = 130, nothing("this run was stopped before it was done")
    except Refused as e:
        result = nothing(str(e))
    except Exception:
        result = nothing(f"the command itself failed:\n\n```\n{traceback.format_exc()}```")
    # (Nothing stops the telling: see STOPS.)
    STOPS["armed"] = False
    if held:
        held.close()
        os.remove(held.name)
        try:
            # (The folder of runs goes when no run is left in it.)
            os.rmdir(runs)
        except OSError:
            pass
    # (What could not be removed on the server is part of how it went.)
    result["errors"] += left
    try:
        pairs, failures = judge(spec, result)
        if failures:
            final += ".failed"
        finish(part, final, spec, result, pairs, failures, asked)
    except Exception:
        # (Whatever went wrong in the telling, the folder still says it failed.)
        pairs, failures = [], [f"the command itself failed:\n\n```\n{traceback.format_exc()}```"]
        final = os.path.join(out, f"round-{n}.failed")
        with open(os.path.join(part, "README.md"), "w") as f:
            f.write("**THIS ROUND FAILED. What is wrong with it:**\n\n" + "\n".join(f"- {x}" for x in failures) + "\n")
    os.rename(part, final)
    for failure in failures:
        say(f"FAILED: {failure}")
    with open(os.path.join(final, "README.md")) as f:
        for line in f.read().splitlines():
            if line.startswith("- ") and ("pairs:" in line or "true peak of all" in line):
                say(line[2:].replace("**", ""))
    say(f"AFTER was {heads['after']}: stale if the branch has moved since")
    say(f"wrote {final}")
    say(f"read {os.path.join(final, 'README.md')}")
    return code if failures else 0


def main():
    if sys.argv[1:2] == ["--render"] and len(sys.argv) == 3:
        return render(sys.argv[2])
    if sys.argv[1:2] == ["--measure"] and len(sys.argv) == 3:
        print(json.dumps(measured(sys.argv[2])))
        return 0
    usage = __doc__.split("\n\n")
    p = argparse.ArgumentParser(
        prog="scripts/clips.py",
        description=usage[0],
        epilog="\n\n".join(usage[2:]),
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    p.add_argument("--out", required=True, metavar="DIR", help="where the rounds are kept; this run writes DIR/round-N")
    p.add_argument("--against", required=True, metavar="COMMIT", help="the BEFORE: a commit, a branch, origin/main")
    p.add_argument("--genres", default="all", help="all (default), none, or names with commas between")
    p.add_argument("--alone", action="store_true", help="with a new genre asked for, do not also record the genres both commits have")
    p.add_argument("--seeds", default="1..3", help="which songs of each genre: 1..3 (default) or 1,4,9")
    p.add_argument("--seconds", default="60", help="how much of each song, from its start (default 60)")
    p.add_argument("--stems", action="store_true", help="also each song's chairs (or, of a commit from before chairs, its layers) each alone")
    p.add_argument("--core", default="", metavar="WHICH", help=f"also each song with only these heard together: chairs by number (1,2), or of commits from before chairs layers by word ({','.join(WORDS)})")
    p.add_argument("--instruments", nargs="+", default=[], metavar="NAME", help="instruments to record alone")
    p.add_argument("--jobs", type=int, default=4, help="recordings made at once (default 4; at most 6 with CLIPS_SERVER=local)")
    p.add_argument("--long", action="store_true", help="with CLIPS_SERVER=local: this run may take more than ten minutes")
    args = p.parse_args()
    asked = "cd " + shlex.quote(os.getcwd()) + " && " + " ".join(shlex.quote(a) for a in [sys.argv[0], *sys.argv[1:]])
    try:
        return drive(args, asked)
    except Refused as e:
        print(f"clips: {e}", file=sys.stderr)
        return 2
    except UnicodeError:
        # (Before a round has its number: after it, everything ends as a round.)
        print("clips: a path here (the checkout's, or one asked for) is not UTF-8: the README names them", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
