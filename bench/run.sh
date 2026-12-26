#!/bin/bash
# run.sh ROUND...: each NAME=PAGE, one after the other, in a fresh Firefox
set -e; here=$PWD; mkdir -p out
for p in site/*/vau; do cp bench/m.js $p/; sed -i '0,/<script type="module">/s//<script type="module" src=".\/m.js"><\/script>\n<script type="module">/' $p/index.html; grep -c 'm.js' $p/index.html; done
export DISPLAY=:7 XDG_RUNTIME_DIR=$here/rt; mkdir -p -m 700 $XDG_RUNTIME_DIR
Xvfb :7 -screen 0 1280x800x24 +extension GLX > out/xvfb.log 2>&1 &
pulseaudio --daemonize=yes --exit-idle-time=-1 -n -L "module-null-sink sink_name=nobody" -L module-native-protocol-unix; pactl info | grep Default
(cd site && exec python3 ../bench/serve.py $here/out/out.jsonl) &
# Every core busy, as on a machine with other work.
echo 'while :; do :; done' > spin.sh; for k in $(seq $(nproc)); do sh spin.sh & done
sleep 1; nproc; firefox --version
for r in "$@"; do name=${r%%=*}; page=${r#*=}; P=$(mktemp -d)
  printf '%s\n' 'user_pref("media.autoplay.default", 0);' 'user_pref("media.autoplay.blocking_policy", 0);' 'user_pref("webgl.force-enabled", true);' 'user_pref("browser.shell.checkDefaultBrowser", false);' 'user_pref("browser.aboutwelcome.enabled", false);' 'user_pref("datareporting.policy.dataSubmissionEnabled", false);' > $P/user.js
  date +%H:%M:%S; firefox --no-remote --profile $P --width 1280 --height 800 "http://localhost:8099/$page/vau/#run=$name-stub-auto-quick" > out/firefox-$name.log 2>&1 & F=$!
  sleep 25; import -window root out/$name.png || true; uptime
  for k in $(seq 100); do grep -q "\"name\":\"$name-stub-auto-quick\",\"all\":true" out/out.jsonl 2>/dev/null && break; sleep 5; done
  uptime; kill $F; wait $F || true; sleep 3
done
python3 bench/sum.py out/out.jsonl
