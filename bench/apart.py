import array, math, sys
a, b = (array.array('f', open(p, 'rb').read()) for p in sys.argv[1:3])
db = lambda x: 20 * math.log10(x) if x > 0 else float('-inf')
n = len(a); ss = sum(x * x for x in a); d = [x - y for x, y in zip(a, b)]; dd = sum(x * x for x in d)
off = sum(x != 0 for x in d); first = next((i for i, x in enumerate(d) if x), None)
print('APART %s: %d of %d samples differ, the first at %.2f s; the difference is %.1f dB under the song (RMS), its largest %.1f dBFS; same length %s' % (sys.argv[3], off, n, (first or 0) / 96000, db(math.sqrt(ss)) - db(math.sqrt(dd)) if dd else float('inf'), db(max(map(abs, d))), n == len(b)))
