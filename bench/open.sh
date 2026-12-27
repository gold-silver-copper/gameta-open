#!/bin/bash
here=$PWD; mkdir -p out; touch out/r.jsonl
for d in site/lanes site/main; do cp web/programs.json $d/; for p in $d/*/index.html; do cp bench/open.js $(dirname $p)/; sed -i '0,/<script type="module">/s//<script src=".\/open.js"><\/script>\n<script type="module">/' $p; done; done
export DISPLAY=:7 XDG_RUNTIME_DIR=$here/rt; mkdir -p -m 700 $XDG_RUNTIME_DIR
Xvfb :7 -screen 0 1280x800x24 +extension GLX > /dev/null 2>&1 &
pulseaudio --daemonize=yes --exit-idle-time=-1 -n -L "module-null-sink sink_name=nobody" -L module-native-protocol-unix
(cd site && exec python3 ../bench/serve.py $here/out/r.jsonl) & sleep 2
curl -sfL https://archive.mozilla.org/pub/firefox/releases/88.0.1/linux-x86_64/en-US/firefox-88.0.1.tar.bz2 | tar -xj && mv firefox ff88; mkdir -p ff88/distribution; echo '{"policies":{"DisableAppUpdate":true,"DontCheckDefaultBrowser":true,"OverrideFirstRunPage":"","OverridePostUpdatePage":"","DisableTelemetry":true}}' > ff88/distribution/policies.json; ./ff88/firefox --version; firefox --version; google-chrome --version
one() { b=$1; arm=$2; pkg=$3; q=$4; k=$5; tag=$b.$arm.$pkg.$k; P=$(mktemp -d); url="http://localhost:8099/$arm/$pkg/${q:+?$q}#$tag"
  case $b in
    chrome) setsid google-chrome --user-data-dir=$P --no-first-run --no-default-browser-check --autoplay-policy=no-user-gesture-required --enable-unsafe-webgpu --enable-features=Vulkan --use-webgpu-adapter=swiftshader --use-angle=swiftshader --enable-unsafe-swiftshader --ignore-gpu-blocklist --window-size=1280,800 --window-position=0,0 "$url" > /dev/null 2>&1 < /dev/null & ;;
    *) printf '%s\n' 'user_pref("media.autoplay.default", 0);' 'user_pref("webgl.force-enabled", true);' 'user_pref("browser.shell.checkDefaultBrowser", false);' 'user_pref("browser.aboutwelcome.enabled", false);' 'user_pref("app.update.enabled", false);' 'user_pref("datareporting.policy.dataSubmissionEnabled", false);' > $P/user.js
      f=firefox; [ $b = old ] && f=$here/ff88/firefox; setsid $f --no-remote --profile $P --width 1280 --height 800 "$url" > /dev/null 2>&1 < /dev/null & ;;
  esac; F=$!
  for s in $(seq 85); do grep -q "\"tag\":\"$tag\"" out/r.jsonl && break; sleep 1; done
  import -window root -resize 640x out/$tag.png || true; kill -- -$F 2>/dev/null; sleep 1; kill -9 -- -$F 2>/dev/null; rm -rf $P
  grep "\"tag\":\"$tag\"" out/r.jsonl | tail -1 | jq -c "del(.img)" || echo "$tag NOTHING"; }
jq -r 'to_entries[]|[.key,.value.package,((.value.args//[])|join("&"))]|@tsv' web/programs.json > list.tsv; wc -l < list.tsv
for a in lanes main; do one old $a vau "" 0; done; ./ff88/firefox --version
for a in lanes main; do while IFS=$'\t' read -r k p q <&3; do case $k in 0|4|5|6|7|8|9|10|13|14|24|25|45) one chrome $a "$p" "$q" $k;; esac; done 3< list.tsv; done
echo "== summary"; jq -r '[(.tag|split(".")|.[0]+" "+.[1]), (if .game=="playing" then "plays" else "NOT "+.game+" "+.what end)]|join(": ")' out/r.jsonl | sort | uniq -c
