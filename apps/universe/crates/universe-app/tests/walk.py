"""Runs a walkthrough script through the app, as `app --script WxH [--scale K] < script` does,
with one command more: `aim NAME` puts the pointer on the middle of the place to press named
NAME (as the status's hover= names it: open:first-order, quantity:Q11466) where the app shows it
now, so a script presses a row or a letter by what it is, never by where it was when written.

Usage: python3 walk.py APP --script WxH [--scale K] < SCRIPT
"""

import os
import subprocess
import sys


def main():
    args = sys.argv[1:]
    if len(args) < 3 or args[1] != "--script":
        sys.exit(__doc__)
    scale = float(args[args.index("--scale") + 1]) if "--scale" in args else 1.0
    env = dict(os.environ, UNIVERSE_HITS="1")
    # The places come on stderr, the answers on stdout: one pipe keeps them in the order made.
    app = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, env=env, text=True, bufsize=1)
    places, coming, failed = {}, None, []

    def answer():
        nonlocal places, coming
        for out in app.stdout:
            words = out.split()
            if words[:1] == ["hits"]:
                coming = {}
                places = coming
            elif words[:1] == ["hit"] and len(words) == 6 and coming is not None:
                # The last drawn is on top, as the app's own press finds it.
                coming[words[1]] = (float(words[2]), float(words[3]))
            else:
                print(out, end="", flush=True)
                if words[:1] and words[0] in ("ok", "err", "exit"):
                    return words[0]
        return "exit"

    for line in sys.stdin:
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] == "aim" and len(words) == 2:
            at = places.get(words[1])
            if at is None:
                msg = f"err aim {words[1]}: not a place to press now: {' '.join(sorted(places))}"
                print(msg, flush=True)
                failed.append(msg)
                continue
            line = f"cursor {at[0] * scale:.0f} {at[1] * scale:.0f}\n"
        app.stdin.write(line if line.endswith("\n") else line + "\n")
        app.stdin.flush()
        if answer() == "exit":
            break
    app.stdin.close()
    for out in app.stdout:
        if out.split()[:1] not in (["hits"], ["hit"]):
            print(out, end="", flush=True)
    code = app.wait()
    if failed:
        print(f'Error: "{len(failed)} aims missed, the first: {failed[0]}"', file=sys.stderr)
        sys.exit(1)
    sys.exit(code)


main()
