import json, sys
rounds = {}
for l in open(sys.argv[1]):
    try: r = json.loads(l)
    except ValueError: continue
    if 'took' in r or ('i' in r and 'holes' in r): rounds.setdefault(r['name'].split(' ')[0], []).append(r)
for name, R in rounds.items():
    T = sum(r['over'] for r in R) or 1; H = [h[1] for r in R for h in r['holes'] if h[1] > 0]
    print('\n==', name, 'presses', len(R), 'first ms', [r['first'] for r in R])
    print('   listened %.0f s, holes %.1f s = %.1f %%, longest %d ms; picture stops over 50 ms: %.1f s, longest %d ms' % (T / 1000, sum(H) / 1000, 100 * sum(H) / T, max(H or [0]), sum(x[1] for r in R for x in r['froze']) / 1000, max([x[1] for r in R for x in r['froze']] or [0])))
    S = {}
    for r in R:
        for k, s in r['spent'].items():
            a = S.setdefault(k, dict(n=0, ms=0, low=0, lowms=0, worst=0))
            for f in ('n', 'ms', 'low', 'lowms'): a[f] += s[f]
            a['worst'] = max(a['worst'], s['worst'])
    for k, a in sorted(S.items(), key=lambda x: -x[1]['ms'])[:6]:
        print('   loop %-6s %6d turns, %4.1f %% of the time, longest %4d ms; begun with under 250 ms of sound: %d turns, %.1f s' % (k, a['n'], 100 * a['ms'] / T, a['worst'], a['low'], a['lowms'] / 1000))
    near = sum(1 for r in R for h in r['holes'] if h[1] > 0 and any(h[0] - 400 <= l[0] <= h[0] for l in r['low'])); n = len(H)
    print('   holes %d, of them %d with a writer turn begun under 250 ms in the 400 ms before' % (n, near))
