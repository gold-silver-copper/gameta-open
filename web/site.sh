#!/usr/bin/env bash
# Finishes the built pages (web/build.sh) into a site: the list of programs
# whose pages are there, and their pictures. web/site.sh DIST
set -euo pipefail
cd "$(dirname "$0")/.."
dist=$1
mkdir -p "$dist/pictures"
jq -r '.[].thumb // empty' web/programs.json | while read -r picture; do cp "$picture" "$dist/pictures/"; done
built=$(cd "$dist" && ls -d */ | tr -d / | jq -R . | jq -s .)
jq --argjson built "$built" \
  'map(select(.package as $p | $built | index($p)) | if .thumb then .thumb |= "pictures/" + (split("/") | last) else . end)' \
  web/programs.json > "$dist/programs.json"
cp web/index.html "$dist/index.html"
