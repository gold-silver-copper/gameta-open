#!/bin/bash
# run.sh ROUND...: each NAME=PAGE, one after the other, in a fresh Firefox
set -e; here=$PWD; mkdir -p out
for p in site/*/vau; do cp bench/m.js $p/; sed -i '0,/<script type="module">/s//<script type="module" src=".\/m.js"><\/script>\n<script type="module">/' $p/index.html; grep -c 'm.js' $p/index.html; done
export DISPLAY=:7 XDG_RUNTIME_DIR=$here/rt; mkdir -p -m 700 $XDG_RUNTIME_DIR
Xvfb :7 -screen 0 1280x800x24 +extension GLX > out/xvfb.log 2>&1 &
pulseaudio --daemonize=yes --exit-idle-time=-1 -n -L "module-null-sink sink_name=nobody" -L module-native-protocol-unix; pactl info | grep Default
(cd site && exec python3 ../bench/serve.py $here/out/out.jsonl) &
echo 'while :; do :; done' > spin.sh; for k in 1 2; do sh spin.sh & done
sleep 1; nproc; firefox --version
prefs() { printf '%s\n' 'user_pref("media.autoplay.default", 0);' 'user_pref("media.autoplay.blocking_policy", 0);' 'user_pref("webgl.force-enabled", true);' 'user_pref("browser.shell.checkDefaultBrowser", false);' 'user_pref("browser.aboutwelcome.enabled", false);' 'user_pref("datareporting.policy.dataSubmissionEnabled", false);'; }
end=$((SECONDS + 4200))
for pass in 1 2; do for n in 4 2 1; do for v in $([ $pass = 1 ] && echo main early || echo early main); do
  [ $SECONDS -lt $end ] || { echo "no time left for $n $v $pass"; continue; }
  P=$(mktemp -d); prefs > $P/user.js; tag=stub-$n-$v-$pass
  firefox --no-remote --profile $P --width 1280 --height 800 "http://localhost:8099/$v/vau/?--genre&breakcore&--seed&$n#listen=$tag,45" > out/firefox.log 2>&1 < /dev/null & F=$!
  for k in $(seq 260); do grep -q "\"listen\":\"$tag\"" out/out.jsonl 2>/dev/null && break; sleep 1; done
  import -window root out/$tag.png || true; kill $F; wait $F || true; sleep 2
done; done; done
uptime
python3 - <<'E2'
import json
D = {}
for l in open('out/out.jsonl'):
    r = json.loads(l)
    if 'listen' not in r: continue
    _, n, v, p = r['listen'].split('-'); D[(n, p, v)] = r
print('breakcore song, pass | version: first sound s | holes %% of 45 s, longest ms | made the sound %% | writer %% | writer busy until s')
T = {}
for n, p in sorted({k[:2] for k in D}):
    for v in ('main', 'early'):
        r = D.get((n, p, v))
        if not r: print(n, p, v, 'NOTHING'); continue
        if not r['loud']: print(n, p, v, 'no song within 170 s'); continue
        h = [x[1] for x in r['holes'] if x[0] < 45000]; w = {int(k): x for k, x in r['writing'].items() if 0 <= int(k) < 45}; m = sum(x for k, x in r['making'].items() if 0 <= int(k) < 45)
        busy = max([k for k, x in w.items() if x > 5] or [0]); T.setdefault(v, []).append((sum(h) / 450, r['first'] / 1000))
        print('%s %s %-5s %6.1f | %5.1f %4d | %4.1f | %4.1f | %d' % (n, p, v, r['first'] / 1000, sum(h) / 450, max(h or [0]), m / 450, sum(w.values()) / 450, busy))
for v, x in T.items(): print('ALL %-5s %d listened, holes %.1f %%, first sound mean %.1f s, worst %.1f s' % (v, len(x), sum(a for a, _ in x) / len(x), sum(b for _, b in x) / len(x), max(b for _, b in x)))
E2
