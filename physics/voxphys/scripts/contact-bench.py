#!/usr/bin/env python3
"""The contact bench's runner: every band of the contact experiment's
pre-registered bands (bands 1-5) measured for one tree of gameta, one JSON
line a measurement; and two such files compared.

  contact-bench.py run LABEL SOURCE [--out FILE] [--skip-desk] [--skip-box2]
  contact-bench.py compare BASELINE.jsonl CANDIDATE.jsonl

SOURCE is a commit of this repository or a directory (a worktree, its
changes uncommitted or not). Its tree is copied (`git archive`, or the
directory without `target/` and `.git`) and this tree's
`voxphys/examples/contact_bench.rs` put into it, so the same bench runs
against any commit that has the public API it uses.

On box2 (a build machine; its timings are noise, so none are taken there):
`contact_bench 1 2 3 4` (bands 1 to 4: band 2's heavy body every start of
it), and band 2 from the suites' own tests, run whether or not they are
ignored: `physics`'s `a_heavy_body_crushing_its_foot_rests_on_the_ground`
(passes or not: it stops at its first failing start) and `crash`'s
`a_fallen_tower_s_rubble_comes_to_rest` (its last count of pieces with their
middles in the earth: any fails; its own sleep assertion is not band 2).
(Those two are the tree's own tests: a test renamed or gone fails its row.)
On desk, holding DESK_LOCK on this machine for the whole job and starting
only once desk's load is at most 0.5 (its load before and after is a
`5-info` row), the binaries built on box2, after one run of the heap
discarded to warm up: band 5's 200-block
heap (`contact_bench 5`) and the slow suite (`scripts/slow-tests.sh`'s
binaries and skips, the tree's own), each 3 times: the median of each
binary's wall time and their sum, with each one's spread ((max - min) /
median) as a `5-info` row.

Each run starts from empty output folders, and every output carries the
revision of the tree it came from: rows are stamped with it, and a folder
holding another revision's output stops the run. A run of the bench or
the heap, or of a slow-suite binary, that exits non-zero is a failing `run`
row (its statuses kept beside the row, out of its key), and a slow-suite
binary that failed fails its own timing row.

`compare` judges the rows judged against a baseline (band 3's distances
and bounces within 10 %, band 5's times at most 15 % over) and prints
each band's verdict for the candidate. Every measurement of the baseline
must be in the candidate: one missing fails its band. Remote work goes through koh to the
endpoint ids below (`koh help-agents`); BOX2 and DESK override them.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

BOX2 = os.environ.get("BOX2", "")
DESK = os.environ.get("DESK", "")
HERE = Path(__file__).resolve().parent
BENCH = HERE.parent / "voxphys" / "examples" / "contact_bench.rs"
WORK = Path(os.environ.get("CONTACT_BENCH_WORK", Path.home() / ".cache/gameta/contact-bench"))
# The lock every desk job on this machine holds while it runs (DESK_LOCK
# shares it with others' jobs).
DESK_LOCK = Path(os.environ.get("DESK_LOCK", WORK / "desk.lock"))
SLOW = ["air", "fire", "heat", "load", "liquid", "matter", "crash"]
HEAVY = "a_heavy_body_crushing_its_foot_rests_on_the_ground"
RUBBLE = "a_fallen_tower_s_rubble_comes_to_rest"
REV = ".contact-bench-rev"
REPS = 3


def sh(*args, check=True, **kw):
    print("+", " ".join(str(a) for a in args), file=sys.stderr)
    return subprocess.run([str(a) for a in args], check=check, **kw)


def koh(*args, retries=20):
    """A koh command, retried while the server is busy (75)."""
    for _ in range(retries):
        r = sh("koh", *args, check=False)
        if r.returncode != 75:
            return r.returncode
        subprocess.run(["sleep", "45"], check=True)
    return 75


def copy(what, source, to, *opts):
    """rsync over koh (`SERVER:PATH` is that server's), after a koh command (retried while the
    server is busy) that makes the folder it goes to, on a server; exits with `what` failed."""
    remote = to if ":" in to else source
    server, _, there = remote.partition(":")
    first = ["mkdir", "-p", there] if remote == to else ["true"]
    if (r := koh("exec", server, "--", *first)) != 0:
        sys.exit(f"{what} failed: koh exit {r}")
    if (r := sh("rsync", "-a", "-e", "koh rsh", *opts, source, to, check=False).returncode) != 0:
        sys.exit(f"{what} failed: rsync exit {r}")


def koh_job(server, name, cwd, script):
    """A shell script run as a koh job in `cwd` there, waited for."""
    if koh("run", server, "--name", name, "-C", cwd, "--", "sh", "-c", script) != 0:
        sys.exit(f"koh run {name} failed")
    while True:
        r = koh("wait", server, name, "--timeout", "600", "--tail", "20")
        if r != 124:
            return r


def stage(label, source):
    """The tree to measure, with this bench in it: its path and revision."""
    root = Path(sh("git", "-C", HERE, "rev-parse", "--show-toplevel",
                   capture_output=True, text=True).stdout.strip())
    out = WORK / label / "tree"
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    src = Path(source)
    if src.is_dir():
        sh("rsync", "-a", "--exclude", "target", "--exclude", ".git", f"{src}/", f"{out}/")
        rev = sh("git", "-C", src, "rev-parse", "HEAD", capture_output=True, text=True).stdout.strip()
        dirty = sh("git", "-C", src, "status", "--porcelain", capture_output=True, text=True).stdout
        rev += "-dirty" if dirty.strip() else ""
    else:
        rev = sh("git", "-C", root, "rev-parse", source, capture_output=True, text=True).stdout.strip()
        with tempfile.TemporaryFile(dir=WORK) as f:
            sh("git", "-C", root, "archive", rev, stdout=f)
            f.seek(0)
            with tarfile.open(fileobj=f) as t:
                t.extractall(out, filter="data")
    shutil.copy(BENCH, out / "physics/voxphys/voxphys/examples/contact_bench.rs")
    # Every output made from this tree carries its revision back with it.
    (out / REV).write_text(rev)
    return out, rev


def skips(tree):
    """The slow suite's skipped (open) tests, as the tree's own script lists them."""
    text = (tree / "physics/voxphys/scripts/slow-tests.sh").read_text()
    return re.findall(r"--skip\s+(\w+)", text)


def box2(label, tree):
    """Builds there, runs bands 1-4, collects desk's binaries; brings back the outputs."""
    remote = f"gameta-bench/contact-bench/{label}"
    copy("the copy to box2", f"{tree}/", f"{BOX2}:{remote}/tree/", "--delete", "--exclude", "target")
    slow = " ".join(f"--test {t}" for t in SLOW)
    # The crates whose tests those are: the systems' moved to their own crate
    # (a tree from before that has voxphys alone).
    split = (tree / "physics/voxphys/systems").is_dir()
    crates = "-p voxphys -p voxphys-systems" if split else "-p voxphys"
    script = f"""
set -u
cd tree
export CARGO_TARGET_DIR=$HOME/{remote}/target TMPDIR=$HOME/{remote}/tmp CARGO_BUILD_JOBS=8 RAYON_NUM_THREADS=4
rm -rf ../out ../bin
mkdir -p "$TMPDIR" ../out ../bin
cp {REV} ../out/rev; cp {REV} ../bin/rev
cargo=$HOME/.cargo/bin/cargo
$cargo build -q -p voxphys --example contact_bench || exit 1
$cargo test -q {crates} --no-run --test physics {slow} --message-format=json > ../out/tests.json || exit 1
cp "$CARGO_TARGET_DIR/debug/examples/contact_bench" ../bin/
python3 -I -c '
import json, shutil, sys
for l in open("../out/tests.json"):
    m = json.loads(l)
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["kind"] == ["test"]:
        shutil.copy(m["executable"], "../bin/" + m["target"]["name"])
'
../bin/contact_bench 1 2 3 4 > ../out/rows.jsonl; echo $? > ../out/rows.status
../bin/physics --include-ignored --exact {HEAVY} --nocapture > ../out/heavy.txt 2>&1; echo $? > ../out/heavy.status
../bin/crash --include-ignored --exact {RUBBLE} --nocapture > ../out/rubble.txt 2>&1; echo $? > ../out/rubble.status
"""
    koh_job(BOX2, f"contact-bench-{label}-{os.getpid()}", remote, script)
    copy("the copy from box2", f"{BOX2}:{remote}/out/", f"{WORK / label / 'box2'}/")
    return remote


def desk(label, tree, remote_box2):
    """Band 5 on desk: the binaries from box2, run one at a time."""
    remote = f"ex/gameta-bench/contact-bench/{label}"
    local_bin = WORK / label / "bin"
    copy("the copy of the binaries from box2", f"{BOX2}:{remote_box2}/bin/", f"{local_bin}/")
    copy("the copy to desk", f"{local_bin}/", f"{DESK}:{remote}/bin/", "--delete")
    skip = " ".join(f"--skip {s}" for s in skips(tree))
    suite = "\n".join(
        f't0=$(date +%s.%N); bin/{t} --ignored {skip} --test-threads 3 > out/slow-{t}-$r.txt 2>&1; '
        f'echo "{t} $r $? $t0 $(date +%s.%N)" >> out/slow.txt' for t in SLOW)
    script = f"""
set -u
rm -rf out; mkdir -p out
cp bin/rev out/rev
chmod +x bin/*
# Quiet first: wait (up to 30 min) for the 1-minute load to fall to 0.5.
for i in $(seq 60); do
    awk '{{exit !($1 <= 0.5)}}' /proc/loadavg && break
    sleep 30
done
uptime > out/uptime.txt
export RAYON_NUM_THREADS=3
bin/contact_bench 5 > /dev/null
for r in $(seq {REPS}); do bin/contact_bench 5 >> out/rubble.jsonl; echo $? >> out/rubble.status; done
for r in $(seq {REPS}); do
{suite}
done
uptime >> out/uptime.txt
"""
    with open(DESK_LOCK, "w") as f:
        # One job on desk at a time: every desk job on this machine holds the lock.
        sh("flock", "-x", str(f.fileno()), pass_fds=(f.fileno(),))
        koh_job(DESK, f"contact-bench-{label}-{os.getpid()}", remote, script)
    copy("the copy from desk", f"{DESK}:{remote}/out/", f"{WORK / label / 'desk'}/")


def row(band, scenario, value, unit, limit, passed, voxel=None, orientation="-", **more):
    return {"band": band, "scenario": scenario, "voxel_m": voxel, "orientation": orientation,
            "value": value, "unit": unit, "limit": limit, "pass": passed, **more}


def status_row(scenario, statuses):
    """A run's exit statuses (kept out of the row's key): all nought passes."""
    bad = [s for s in statuses if s != "0"]
    return row("run", scenario, len(bad), "non-zero exits", "== 0", not bad and bool(statuses),
               status=" ".join(statuses) or "none")


def spread(vals):
    return (max(vals) - min(vals)) / statistics.median(vals) if statistics.median(vals) else None


def from_box2(b):
    rows = [json.loads(l) for l in (b / "rows.jsonl").read_text().splitlines() if l.startswith("{")]
    rows.append(status_row("contact_bench-1-to-4", [(b / "rows.status").read_text().strip()]))
    heavy = (b / "heavy.txt").read_text()
    ran = re.search(r"test result: \w+\. (\d+) passed; (\d+) failed", heavy)
    passed = ran is not None and ran.group(1) == "1" and ran.group(2) == "0"
    corners = re.findall(r"lowest corner (-?[\d.]+) m", heavy)
    found = ran is not None and int(ran.group(1)) + int(ran.group(2)) == 1
    rows.append(row("2", "rests_on_the_ground-test", -min(map(float, corners)) if corners else None,
                    "m", "the test runs and passes",
                    passed and (b / "heavy.status").read_text().strip() == "0", 0.5,
                    note="ran" if found else "not found"))
    counts = re.findall(r"middles in the earth (\d+)", (b / "rubble.txt").read_text())
    last = int(counts[-1]) if counts else None
    rows.append(row("2", "crash-rubble-middles-in-earth", last, "pieces", "== 0",
                    last == 0, 0.5, "end-10s"))
    return rows


def from_desk(d):
    rows = []
    reps = [json.loads(l) for l in (d / "rubble.jsonl").read_text().splitlines() if l.startswith("{")]
    rows.append(status_row("contact_bench-5", (d / "rubble.status").read_text().split()))
    for scenario in sorted({r["scenario"] for r in reps if r["band"] == "5"}):
        vals = [r["value"] for r in reps if r["scenario"] == scenario]
        rows.append(row("5", scenario, statistics.median(vals), "ms/step",
                        "<= +15% of baseline", None, 0.25, "median"))
        rows.append(row("5-info", f"{scenario}-spread", spread(vals), "(max-min)/median", "info",
                        None, 0.25, f"of-{len(vals)}"))
    rows += [r for r in reps if r["band"] == "5-info"][:1]
    runs, exits = {}, {}
    for line in (d / "slow.txt").read_text().splitlines():
        t, _, status, t0, t1 = line.split()
        runs.setdefault(t, []).append(float(t1) - float(t0))
        exits.setdefault(t, []).append(status)
    total = 0.0
    for t in SLOW:
        vals = runs.get(t)
        if not vals:
            continue
        total += statistics.median(vals)
        # A binary that failed is no timing of the suite: its row fails.
        failed = any(e != "0" for e in exits[t])
        rows.append(row("5", f"slow-suite-{t}", statistics.median(vals), "s",
                        "<= +15% of baseline, every run exits 0", False if failed else None,
                        orientation="median", status=" ".join(exits[t])))
        rows.append(row("5-info", f"slow-suite-{t}-spread", spread(vals), "(max-min)/median",
                        "info", None, orientation=f"of-{len(vals)}"))
    rows.append(row("5", "slow-suite-total", total, "s", "<= +15% of baseline", None,
                    orientation="median-sum"))
    rows.append(status_row("slow-suite", [e for t in SLOW for e in exits.get(t, [])]))
    rows.append(row("5-info", "desk-uptime", None, "-",
                    (d / "uptime.txt").read_text().strip().replace("\n", " | "), None))
    return rows


def collect(label, rev):
    """The rows of what came back, each stamped with the revision it came from."""
    rows = []
    for where, read in [("box2", from_box2), ("desk", from_desk)]:
        d = WORK / label / where
        if not d.exists():
            continue
        made_from = (d / "rev").read_text().strip()
        if made_from != rev:
            sys.exit(f"{d} holds {made_from}'s output, not {rev}'s")
        for r in read(d):
            r["commit"] = made_from
            r["label"] = label
            rows.append(r)
    return rows


def run(args):
    label, source = args[0], args[1]
    out = None
    if "--out" in args:
        out = Path(args[args.index("--out") + 1])
    WORK.mkdir(parents=True, exist_ok=True)
    for old in ["box2", "desk", "bin"]:
        shutil.rmtree(WORK / label / old, ignore_errors=True)
    tree, rev = stage(label, source)
    if "--skip-box2" not in args:
        remote = box2(label, tree)
        if "--skip-desk" not in args:
            desk(label, tree, remote)
    rows = collect(label, rev)
    text = "".join(json.dumps(r) + "\n" for r in rows)
    out = out or WORK / label / f"{rev}.jsonl"
    out.write_text(text)
    sys.stdout.write(text)
    print(f"wrote {out}", file=sys.stderr)


def key(r):
    return (r["band"], r["scenario"], r["voxel_m"], r["orientation"])


def judge(r, b):
    """A candidate row's pass, and a note: its own, or by the baseline's row `b`."""
    if r["pass"] is not None:
        return r["pass"], ""
    if b is None or r["value"] is None or not b["value"]:
        return None, "no baseline value"
    ratio = r["value"] / b["value"]
    ok = abs(ratio - 1.0) <= 0.10 if r["band"] == "3" else ratio <= 1.15
    return ok, f"{ratio:.3f}x baseline {b['value']:.4g}"


def compare(base_path, cand_path):
    """Judges the candidate against the baseline; prints a verdict a band."""
    judged = lambda path: [r for r in map(json.loads, Path(path).read_text().splitlines())
                           if not r["band"].endswith("-info")]
    base = {key(r): r for r in judged(base_path)}
    cand = judged(cand_path)
    verdict = {}
    lines = [(r, *judge(r, base.get(key(r)))) for r in cand]
    seen = {key(r) for r in cand}
    lines += [(r | {"value": None}, False, "MISSING from the candidate")
              for k, r in base.items() if k not in seen]
    for r, p, note in lines:
        verdict.setdefault(r["band"], []).append(p)
        value = "-" if r["value"] is None else round(r["value"], 4)
        print(f"{r['band']:>3} {'PASS' if p else 'FAIL' if p is False else '----'} "
              f"{r['scenario']:<34} {str(r['voxel_m']):<7} {r['orientation']:<18} "
              f"{value!s:<10} {r['unit']:<8} {r['limit']} {note}")
    for band, ps in sorted(verdict.items()):
        failed = sum(p is False for p in ps)
        unjudged = sum(p is None for p in ps)
        print(f"band {band}: {'FAIL' if failed else 'PASS' if not unjudged else 'INCOMPLETE'} "
              f"({len(ps)} rows, {failed} failed, {unjudged} unjudged)")


def main():
    a = sys.argv[1:]
    if len(a) >= 3 and a[0] == "run":
        run(a[1:])
    elif len(a) == 3 and a[0] == "compare":
        compare(a[1], a[2])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
