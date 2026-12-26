# From costs: prints the table, writes the songs for the browser.
import json, sys, statistics as S
groups = dict(l.split() for l in open('songs.txt')); D = {}
for v in 'AB':
    for l in open('cost-%s.jsonl' % v):
        r = json.loads(l); D.setdefault(r['song'], {}).setdefault(v, []).append(r)
rows = []
for s, d in D.items():
    if set(d) != {'A', 'B'}: continue
    m = {v: [min(x) for x in zip(*[r['ms'] for r in d[v]])] for v in d}
    q = {v: (S.median(m[v]), max(m[v]), m[v].index(max(m[v])), len(m[v])) for v in m}
    noise = max(S.median(r['ms']) for v in d for r in d[v]) and max(abs(S.median(d[v][0]['ms']) / S.median(d[v][-1]['ms']) - 1) for v in d)
    rows.append((s, groups[s], q, noise))
rows.sort(key=lambda r: -r[2]['B'][1])
print('%-18s %-28s | main: median worst(at) | orchestra: median worst(at) | median x, worst x | repeat differs' % ('song', 'has'))
for s, g, q, n in rows:
    a, b = q['A'], q['B']
    print('%-18s %-28s | %6.1f %6.1f (%3d of %3d s) | %6.1f %6.1f (%3d of %3d s) | x%.2f x%.2f | %.0f %%' % (s, g, a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], b[0] / a[0], b[1] / a[1], 100 * n))
print('all songs: median of medians %.1f -> %.1f ms a second; worst second of all %.1f -> %.1f' % (S.median(r[2]['A'][0] for r in rows), S.median(r[2]['B'][0] for r in rows), max(r[2]['A'][1] for r in rows), max(r[2]['B'][1] for r in rows)))
W = [dict(l.rstrip('\n').split('\t') for l in open('who-%s.txt' % v) if '\t' in l) for v in 'AB']
other = [r[0] for r in rows if W[0].get(r[0]) != W[1].get(r[0])]
print('other players in the orchestra (cost not comparable song by song):', other)
for said, most, grows, least in (("lead's marks", 500, 4 / 3, 0), ("own marks", 250, 4 / 3, 100)):
    high = [(s, g, round(q['A'][1]), round(q['B'][1])) for s, g, q, n in rows if q['B'][1] > most]
    grown = [(s, g, round(q['A'][1]), round(q['B'][1])) for s, g, q, n in rows if q['B'][1] > least and q['B'][1] > grows * q['A'][1]]
    print('MARKS %s: worst second over %d ms: %s; grown by over a third (from %d ms on): %s' % (said, most, high or 'none', least, grown or 'none'))
print('MARKS repeats that differ by over 10 %:', [r[0] for r in rows if r[3] > 0.1] or 'none')
take = [r[0] for r in rows[:2]]
for g in ('bowed', 'piano', 'organ', '808', 'guitar'):
    if not any(g in groups[s] for s in take):
        take += [r[0] for r in rows if g in groups[r[0]]][:1]
grown = max(rows, key=lambda r: r[2]['B'][1] - r[2]['A'][1])[0]
if grown not in take: take.append(grown)
open('browser.txt', 'w').write('\n'.join(take) + '\n'); print('in the browser:', take)
