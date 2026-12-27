#!/bin/bash
# run.sh ROUND...: each NAME=PAGE, one after the other, in a fresh Firefox
set -e; here=$PWD; mkdir -p out
for p in site/*/vau; do cp bench/m.js $p/; sed -i '0,/<script type="module">/s//<script type="module" src=".\/m.js"><\/script>\n<script type="module">/' $p/index.html; grep -c 'm.js' $p/index.html; done
export DISPLAY=:7 XDG_RUNTIME_DIR=$here/rt; mkdir -p -m 700 $XDG_RUNTIME_DIR
Xvfb :7 -screen 0 1280x800x24 +extension GLX > out/xvfb.log 2>&1 &
pulseaudio --daemonize=yes --exit-idle-time=-1 -n -L "module-null-sink sink_name=nobody" -L module-native-protocol-unix; pactl info | grep Default
(cd site && exec python3 ../bench/serve.py $here/out/out.jsonl) &
sleep 1; nproc; firefox --version
prefs() { printf '%s\n' 'user_pref("media.autoplay.default", 0);' 'user_pref("media.autoplay.blocking_policy", 0);' 'user_pref("webgl.force-enabled", true);' 'user_pref("browser.shell.checkDefaultBrowser", false);' 'user_pref("browser.aboutwelcome.enabled", false);' 'user_pref("datareporting.policy.dataSubmissionEnabled", false);'; }
end=$((SECONDS + 3300))
while read -r song; do g=${song%%:*}; n=${song#*:}
  s=$(python3 -c "import json,sys;print(min(170,next(len(json.loads(l)['ms']) for l in open('cost-B.jsonl') if json.loads(l)['song']==sys.argv[1])))" "$song")
  for v in M Mlanes G Glanes Glanes G Mlanes M; do [ $SECONDS -lt $end ] || { echo "no time left for $song $v"; continue; }
    P=$(mktemp -d); prefs > $P/user.js; tag=$g-$n-$v; [ ! -s out/$tag.png ] || tag=$tag-again
    firefox --no-remote --profile $P --width 1280 --height 800 "http://localhost:8099/$v/vau/?--genre&$g&--seed&$n#listen=$tag,$s" > out/firefox.log 2>&1 < /dev/null & F=$!
    sleep 30; import -window root out/$tag.png || true
    for k in $(seq $((s + 60))); do grep -q "\"listen\":\"$tag\"" out/out.jsonl 2>/dev/null && break; sleep 1; done
    kill $F; wait $F || true; sleep 2
  done
done < browser.txt
python3 - <<'E2'
import json, statistics as S
for l in open('out/out.jsonl'):
    r = json.loads(l)
    if 'listen' not in r: continue
    H = r['holes']; b = [v for k, v in sorted((int(k), v) for k, v in r['making'].items()) if 0 <= k < r['secs']] or [0]
    print('%-24s %3d s | holes %3d, %.2f %%, longest %d ms, at s %s | making the sound: median %d, worst %d ms a second | picture stopped %d %%' % (r['listen'], r['secs'], len(H), sum(h[1] for h in H) / r['secs'] / 10, max([h[1] for h in H] or [0]), sorted({h[0] // 1000 for h in H})[:12], S.median(b), max(b), r['froze'] / r['secs'] / 10))
E2
