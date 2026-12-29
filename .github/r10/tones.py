"""tones.py R9_DIR R10_DIR: every demo's soundtrack in figures, release 9 beside release 10."""
import json, os, re, subprocess, sys

def measure(path):
    log = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", path, "-af", "ebur128=peak=true,silencedetect=n=-55dB:d=0.5", "-f", "null", "-"], capture_output=True, text=True).stderr
    end = log[log.rindex("Summary:"):]
    num = lambda k: float(re.search(k + r":\s+(-?[\d.]+|-inf)", end)[1])
    short = [float(x) for x in re.findall(r"S:\s*(-?[\d.]+)", log[:log.rindex("Summary:")])][30:]
    quiet = [(round(float(a), 1), round(float(d), 1)) for a, d in zip(re.findall(r"silence_start: (-?[\d.]+)", log), re.findall(r"silence_duration: ([\d.]+)", log))]
    secs = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path], capture_output=True, text=True).stdout)
    return {"secs": round(secs, 1), "lufs": num("I"), "lra": num("LRA"), "peak": num("Peak"), "short": short, "quiet": quiet}

a, b = sys.argv[1:3]
names = sorted({f[:-4] for d in (a, b) for f in os.listdir(d) if f.endswith(".wav")})
out = {}
print(f"{'demo':14} secs LUFS LRA peak | r9 -> r10 | loudest moment apart (3 s windows) | silences of r10 not in r9")
for n in names:
    try:
        x, y = measure(f"{a}/{n}.wav"), measure(f"{b}/{n}.wav")
    except Exception as e:
        print(f"{n:14} FAILED {e!r}"); continue
    apart = max(((q - p, i / 10) for i, (p, q) in enumerate(zip(x["short"], y["short"])) if max(p, q) > -45), key=lambda t: abs(t[0]), default=(0, 0))
    new = [s for s in y["quiet"] if all(abs(s[0] - t[0]) > 1 or s[1] > t[1] + 0.5 for t in x["quiet"])]
    print(f"{n:14} {x['secs']}/{y['secs']} {x['lufs']}->{y['lufs']} ({y['lufs'] - x['lufs']:+.1f}) {x['lra']}->{y['lra']} {x['peak']}->{y['peak']} | {apart[0]:+.1f} at {apart[1]:.0f} s | {new}", flush=True)
    out[n] = [x, y]
json.dump(out, open("out/tones.json", "w"))
