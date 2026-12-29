#!/bin/sh
# Cuts the typefaces in $1 (the upstream files, named as below) down to the
# characters in src/, the ASCII ones and pinyin's. Run it after giving the
# game a new character; a test names any that is missing. Their names are cut
# too (some are reserved for the uncut fonts): the game has its own for them.
set -eu
from=$(realpath "$1")
cd "$(dirname "$0")"
tool="uvx --from fonttools==4.61.0"
chars=$(mktemp)
{
    cat $(find ../src -name '*.rs')
    printf ' ·—…“”‘’«»āáǎàēéěèīíǐìōóǒòūúǔùǖǘǚǜü'
} >"$chars"
cut() { # name, file, weight of a variable font
    in="$from/$2"
    if [ -n "${3:-}" ]; then
        $tool fonttools varLib.instancer "$in" "wght=$3" -o "$from/$1.cut.ttf" -q
        in="$from/$1.cut.ttf"
    fi
    $tool pyftsubset "$in" --text-file="$chars" --unicodes=U+20-7E --output-file="$1.ttf" \
        --layout-features='kern,mark,mkmk,ccmp' --no-hinting --desubroutinize --name-IDs='0,13,14'
}
cut serif notoserif.ttf 600
cut black notoserif.ttf 900
cut sans notosans.ttf 500
cut heavy notosans.ttf 900
cut kai wenkai.ttf
cut brush mashan.ttf
cut carved xiaowei.ttf
cut poster huangyou.ttf
cut pixel fusion/fusion-pixel-12px-monospaced-zh_hans.ttf
