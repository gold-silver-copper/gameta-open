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
N=30; J=out/out.jsonl; touch $J
n() { grep -c "\"name\":\"$1\",\"$2\":true" $J || true; }
for r in "$@"; do name=${r%%=*}; page=${r#*=}; other=0; end=$((SECONDS + 1500))
  while [ $(( $(n $name start) + $(n $name hung) + other )) -lt $N ] && [ $SECONDS -lt $end ]; do P=$(mktemp -d)
    printf '%s\n' 'user_pref("media.autoplay.default", 0);' 'user_pref("media.autoplay.blocking_policy", 0);' 'user_pref("webgl.force-enabled", true);' 'user_pref("browser.shell.checkDefaultBrowser", false);' 'user_pref("browser.aboutwelcome.enabled", false);' 'user_pref("datareporting.policy.dataSubmissionEnabled", false);' > $P/user.js
    firefox --no-remote --profile $P --width 1280 --height 800 "http://localhost:8099/$page/vau/#starts=$name" > out/firefox-$name.log 2>&1 & F=$!
    h=$(n $name hung); c=$(wc -l < $J); quiet=0
    while [ $(( $(n $name start) + $(n $name hung) + other )) -lt $N ] && [ $SECONDS -lt $end ]; do sleep 1
      [ "$(n $name hung)" != $h ] && { echo "$name: stuck on the question"; break; }
      k=$(wc -l < $J); if [ $k != $c ]; then c=$k; quiet=0; else quiet=$((quiet + 1)); fi
      [ $quiet -gt 90 ] && { echo "$name: silent for another reason"; import -window root out/$name-silent-$other.png || true; other=$((other + 1)); break; }
    done
    import -window root out/$name.png || true; kill $F; wait $F || true; sleep 2
  done
  echo "== $name: started $(n $name start), stuck on the question $(n $name hung), silent otherwise $other"; uptime
done
python3 - <<'E2'
import json, statistics as s
D = {}
for l in open('out/out.jsonl'):
    r = json.loads(l)
    if r.get('start'): D.setdefault(r['name'], []).append(r)
for k, R in D.items():
    q = lambda f: (min(r[f] for r in R), s.median(r[f] for r in R), max(r[f] for r in R))
    print('==', k, len(R), 'first sound ms', q('first'), 'asks', q('asks'), 'longest answer ms', q('worst'), 'outputLatency s', q('said'), 'baseLatency s', q('base'), 'sound clock at end', q('at'))
E2
