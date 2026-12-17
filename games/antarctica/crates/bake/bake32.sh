#!/usr/bin/env bash
# Bakes REMA v2.0's 32 m tiles into OUT/32m, the full set the game reads from
# ANTARCTICA_DATA_FULL: every tile with land under it (the 500 m data says
# which: about 1,500), or, given a MANIFEST, exactly the tiles it lists.
# One tile at a time per job: download its archive (about 100 MB), extract
# the DEM, bake, delete both, then the next, so the sources never pile up.
#
# Resumable: a tile recorded in OUT/.bake32/done is skipped; one REMA does
# not have goes in .../none; a failure in .../failed is tried again on the
# next run. Each download's URL, size and sha256 are recorded (.../src)
# before it is deleted. Last, the tiles' shared edges are stitched and
# OUT/manifest.txt is written: per tile its REMA id, URL, download size and
# sha256, and the baked tile's sha256.
#
# With a MANIFEST (games/antarctica/data/full32.manifest), a redo fetches
# exactly the same downloads, refuses any whose size or sha256 differ, and
# at the end checks every baked tile against the manifest's sha256.
#
# Usage: bake32.sh BAKE SOURCES DATA OUT [JOBS] [MANIFEST]
#   BAKE      the antarctica-bake program
#   SOURCES   a folder for the downloads, holding geoid/us_nga_egm96_15.tif
#   DATA      the committed data (games/antarctica/data: 500 m tiles, rock outlines)
#   OUT       where the 32 m tiles go
#   JOBS      tiles at once (default 4), each on 2 threads, niced
#   MANIFEST  the tiles to bake and the checksums they must have
set -uo pipefail
bake=${1:?usage: bake32.sh BAKE SOURCES DATA OUT [JOBS] [MANIFEST]}
src=${2:?} data=${3:?} out=${4:?} jobs=${5:-4} manifest=${6:-}
rema=https://data.pgc.umn.edu/elev/dem/setsm/REMA/mosaic/v2.0/32m
log=$out/.bake32
mkdir -p "$out/32m" "$src/rema/32m" "$log"/{done,none,failed,out,src}
if [[ -n $manifest ]]; then
    grep -v '^#' "$manifest" | awk 'NF {print $1}' > "$log/list" || exit 1
else
    "$bake" --out "$data" --only land32 > "$log/list" || exit 1
fi

# The game's 32 m tile file for REMA tile row_column (REMA row r, column c
# is the game's Fine tile c + 1, r + 1).
tile_of() {
    local r=$((10#${1%_*})) c=$((10#${1#*_}))
    printf '32m/%02d_%02d.tile' $((c + 1)) $((r + 1))
}

one() {
    local t=$1 url tgz dem tile code size sum want
    [[ -e $log/none/$t || (-e $log/done/$t && -e $log/src/$t) ]] && return 0
    url="$rema/$t/${t}_32m_v2.0.tar.gz"
    tgz="$src/rema/32m/${t}_32m_v2.0.tar.gz"
    dem="$src/rema/32m/${t}_32m_v2.0_dem.tif"
    tile="$out/$(tile_of "$t")"
    start=$(date +%s)
    code=$(curl -s -o /dev/null -w '%{http_code}' -I "$url")
    if [[ $code == 404 ]]; then
        echo "REMA has no 32 m tile $t" > "$log/none/$t"
        return 0
    fi
    rm -f "$log/failed/$t"
    fail() {
        echo "tile $t: $1 (http $code); see out/$t" > "$log/failed/$t"
        rm -f "$tgz" "$tgz.part" "$dem"
    }
    if ! curl -sfL --retry 5 -C - -o "$tgz.part" "$url" || ! mv "$tgz.part" "$tgz"; then
        fail "download"
        return 0
    fi
    size=$(stat -c %s "$tgz") sum=$(sha256sum "$tgz" | cut -d' ' -f1)
    if [[ -n $manifest ]]; then
        want=$(awk -v t="$t" '$1 == t {print $3, $4}' "$manifest")
        if [[ $want != "$size $sum" ]]; then
            fail "download is $size bytes, sha256 $sum; the manifest says $want"
            return 0
        fi
    fi
    echo "$t $url $size $sum" > "$log/src/$t"
    # Baked before the downloads were recorded: recorded now, not baked again.
    if [[ -e $log/done/$t ]]; then
        rm -f "$tgz"
        return 0
    fi
    if ! tar -xzf "$tgz" -C "$src/rema/32m" "$(basename "$dem")" \
        || ! nice -n 10 "$bake" --sources "$src" --out "$out" --data "$data" --threads 2 \
            --only 32m --tile "$t" > "$log/out/$t" 2>&1 \
        || [[ ! -s $tile ]]; then
        fail "bake"
        return 0
    fi
    rm -f "$tgz" "$dem"
    echo "$t $(stat -c %s "$tile") $(($(date +%s) - start))s" > "$log/done/$t"
}
export -f one tile_of
export bake src data out rema log manifest
xargs -a "$log/list" -P "$jobs" -I{} bash -c 'one {}'
"$bake" --out "$out" --only stitch

# The manifest: every tile baked, its download and its sha256 once stitched.
{
    echo "# REMA v2.0 32 m tiles baked by crates/bake/bake32.sh: rema_id url download_bytes download_sha256 tile tile_sha256"
    for f in "$log"/src/*; do
        read -r t url size sum < "$f"
        [[ -e $log/done/$t ]] || continue
        tile=$(tile_of "$t")
        echo "$t $url $size $sum $tile $(sha256sum "$out/$tile" | cut -d' ' -f1)"
    done
    for f in "$log"/none/*; do [[ -e $f ]] && echo "# none $(basename "$f")"; done
} > "$out/manifest.txt"

done=$(ls "$log/done" | wc -l) none=$(ls "$log/none" | wc -l) failed=$(ls "$log/failed" | wc -l)
echo "bake32: $done baked, $none not in REMA, $failed failed, of $(wc -l < "$log/list"); $(du -sh "$out/32m" | cut -f1)"
if [[ -n $manifest ]]; then
    bad=$(grep -v '^#' "$manifest" | awk 'NF {print $5, $6}' | while read -r tile want; do
        [[ $(sha256sum "$out/$tile" 2>/dev/null | cut -d' ' -f1) == "$want" ]] || echo "$tile"
    done | wc -l)
    echo "bake32: $bad tiles differ from the manifest"
    [[ $bad == 0 && $failed == 0 ]] || exit 1
fi
