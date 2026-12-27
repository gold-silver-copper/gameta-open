import json, statistics as S
D = {}
for v in 'ABCD':
    for l in open('cost-%s.jsonl' % v):
        r = json.loads(l); D.setdefault(r['song'], {}).setdefault(v, []).append(r)
N = dict(A='main', B='strings', C='resampler', D='with zeros')
for s, d in D.items():
    m = {v: [min(x) for x in zip(*[r['ms'] for r in d[v]])] for v in d}
    k = {v: {r['mark'] for r in d[v]} for v in d}
    print('SONG %-14s ' % s + ' | '.join('%s %.0f %.0f%s' % (N[v], S.median(m[v]), max(m[v]), '' if v == 'A' else ' same' if k[v] == k['A'] else ' OTHER') for v in 'ABCD'))
