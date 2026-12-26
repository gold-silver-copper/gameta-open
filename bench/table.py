import collections, re, sys
def short(k):
    k = re.sub(r'(?:\w+::)+', '', k); return k
for v in ('A', 'B'):
    song = None; S = {}
    for l in open('where-%s.tsv' % v):
        f = l.rstrip('\n').split('\t'); d = S.setdefault(f[1], dict(parts={}, buses={}, nodes=[]))
        if f[0] == 'SONG': d['head'] = (int(f[2]), float(f[3]), float(f[4]), int(f[5]))
        elif f[0] == 'PART': d['parts'][int(f[2])] = f[3]
        elif f[0] == 'BUS': d['buses'][int(f[2])] = f[3]
        else: d['nodes'].append((int(f[2]), f[4], float(f[5]), float(f[6]), int(f[7])))
    base = dict(l.split() for l in open('scopes-%s.txt' % v)); base = sorted(((int(n), k) for k, n in base.items()), reverse=True)
    for s, d in S.items():
        secs, mean, worst, at = d['head']; T = collections.Counter(); Wo = collections.Counter(); N = collections.Counter()
        for sc, kind, a, w, runs in d['nodes']:
            where, i = next(((k, sc - n) for n, k in base if sc >= n), ('?', sc))
            who = {'PARTS': d['parts'].get(i, i), 'KITS': d['parts'].get(i, i), 'BUSES': 'bus %s' % d['buses'].get(i, i), 'DESK': 'desk'}.get(where, where)
            T[(who, short(kind))] += a; Wo[(who, short(kind))] += w; N[(who, short(kind))] += 1
        print('\n== %s %s: %d s, %.0f ms a second on average, worst %.0f ms (second %d)' % ('main' if v == 'A' else 'orchestra', s, secs, mean, worst, at))
        for (k, a) in T.most_common(16): print('  %5.1f %%  %6.1f ms  worst second %6.1f ms  %-14s %s%s' % (100 * a / mean, a, Wo[k], k[0], k[1][:70], ' x%d' % N[k] if N[k] > 1 else ''))
        print('  %5.1f %%  %6.1f ms  worst second %6.1f ms  the engine itself, clocks included' % (100 * (mean - sum(T.values())) / mean, mean - sum(T.values()), worst - sum(Wo.values())))
        by = collections.Counter(); kinds = collections.Counter()
        for (w, k), a in T.items(): by[w] += a; kinds[k] += a
        print('  by player:', ', '.join('%s %.0f %%' % (w, 100 * a / mean) for w, a in by.most_common(10)))
        print('  by kind:  ', ', '.join('%s %.0f %%' % (k[:40], 100 * a / mean) for k, a in kinds.most_common(10)))
