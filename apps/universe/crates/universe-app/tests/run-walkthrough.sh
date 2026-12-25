#!/bin/sh
# Usage: sh run-walkthrough.sh /path/to/universe-app SHOT_DIR pointer|keys|first-keys|first-pointer|pointer-2x|film|movie|home-a|home-b|home-c|first-run|all
set -eu
if [ "$#" -ne 3 ]; then
    echo 'Usage: sh run-walkthrough.sh /path/to/universe-app SHOT_DIR pointer|keys|first-keys|first-pointer|pointer-2x|film|movie|home-a|home-b|home-c|first-run|all' >&2
    exit 2
fi
scripts=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
case $1 in
    /*) app=$1 ;;
    *) app=$PWD/$1 ;;
esac
mkdir -p -- "$2"
cd -- "$2"
# Only first-run keeps a save. Explorer scripts start on the way in; movie uses the default.
# A pointer script runs through walk.py, which turns `aim NAME` into where NAME is shown now.
drive() { python3 "$scripts/walk.py" "$app" "$@" --mode way; }
twice() {
    # A script at 1280 by 800, then at 2560 by 1600 at scale 2 (2x- shots).
    drive --script 1280x800 < "$1"
    awk '$1 == "cursor" { $2 *= 2; $3 *= 2 } $1 == "shot" { $2 = "2x-" $2 } { print }' "$1" |
        drive --script 2560x1600 --scale 2
}
case $3 in
    pointer) drive --script 1280x800 < "$scripts/walkthrough.script" ;;
    keys) "$app" --script 1280x800 --mode way < "$scripts/walkthrough-keys.script" ;;
    first-keys) "$app" --script 1280x800 --mode way < "$scripts/walkthrough-first-keys.script" ;;
    first-pointer) drive --script 1280x800 < "$scripts/walkthrough-first-pointer.script" ;;
    film) "$app" --script 1280x800 --reel full < "$scripts/walkthrough-film.script" ;;
    movie) "$app" --script 1280x800 < "$scripts/walkthrough-movie.script" ;;
    # The way in by name, law, code and section; the order; the doors and the way back.
    home-a|home-b|home-c) twice "$scripts/walkthrough-$3.script" ;;
    first-run)
        # Nothing kept: the way in, the search focused; the second time, the lens as it was left.
        rm -rf first-run-save
        UNIVERSE_SAVE=$PWD/first-run-save/assembled.txt "$app" --script 1280x800 --mode explore < "$scripts/walkthrough-first-run.script"
        UNIVERSE_SAVE=$PWD/first-run-save/assembled.txt "$app" --script 1280x800 --mode explore < "$scripts/walkthrough-second-run.script" ;;
    pointer-2x)
        awk '$1 == "cursor" { $2 *= 2; $3 *= 2 } { print }' "$scripts/walkthrough.script" |
            drive --script 2560x1600 --scale 2 ;;
    all)
        # Every lens found by its key on the way in and opened, shot after two seconds; every
        # lens made of others zoomed into once (its first part, where the zoom leads there) and
        # shot again; one made of a form unfolded into its formulas first, and shot.
        "$app" --lenses | awk '
            NR == 1 { next }
            {
                if (NR > 2) print "type O"
                print "wait screen=way"
                print "type " $1
                print "wait sel=" $1
                print "key tap Enter"
                print "wait lens=" $1
                print "frames 120"
                print "shot L" sprintf("%03d", NR - 2) "-" $1 ".png"
                # Formed: "formed STEPS INTO", INTO a part ("part") or the lens of the grown
                # card operation, which the zoom past its derivation would open instead.
                into = "part"
                if ($(NF - 2) == "formed") {
                    into = $NF
                    # Made of a form: the zoom unfolds it into its formulas first, then takes
                    # the grown card'"'"'s derivation apart, step by step, to its parts.
                    print "key tap KeyZ"
                    print "wait unfolded=1"
                    print "frames 30"
                    print "shot L" sprintf("%03d", NR - 2) "-" $1 "-formulas.png"
                    for (k = 0; k < $(NF - 1); k++) {
                        print "key tap KeyZ"
                        print "wait derive=" (k + 1) "/" $(NF - 1)
                        print "wait settled=1"
                    }
                    if ($(NF - 1) > 0) print "shot L" sprintf("%03d", NR - 2) "-" $1 "-parts.png"
                }
                if ($2 > 0 && into == "part") {
                    print "key tap KeyZ"
                    print "wait depth=1"
                    print "wait settled=1"
                    print "frames 60"
                    print "shot L" sprintf("%03d", NR - 2) "-" $1 "-in.png"
                }
            }' | "$app" --script 1280x800 --mode way ;;
    *) echo "Unknown walkthrough: $3" >&2; exit 2 ;;
esac
