import json, statistics as S
D = {}
for v in 'ABC':
    for l in open('cost-%s.jsonl' % v):
        r = json.loads(l); D.setdefault(r['song'], {}).setdefault(v, []).append(r)
for s, d in D.items():
    m = {v: [min(x) for x in zip(*[r['ms'] for r in d[v]])] for v in d}
    print('SONG %-14s orchestra median %.0f worst %.0f | lighter %.0f %.0f | fast %.0f %.0f ms | same samples as lighter-guitars: %s' % (s, S.median(m['A']), max(m['A']), S.median(m['B']), max(m['B']), S.median(m['C']), max(m['C']), len({r['mark'] for v in 'BC' for r in d[v]}) == 1))
