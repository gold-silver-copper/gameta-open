# The songs asked: two of each genre, then more until each group of instruments has four.
import re, sys
G = {'bowed': r'\((?:[\w-]+ )?(cello|viola|violin|fiddle|strings|double-bass|bowed-low)\b', 'piano': r'\b(grand|piano|upright-piano|clean-keys|felt)\b', 'organ': r'\b(pipes|pipe-pad|tonewheels|organ|church-organ)\b', '808': r'808', 'guitar': r'\b(thall|djent|scooped|guitars?|riff|clean|bassgtr|black-guitar|chug)\b'}
W = dict(l.rstrip('\n').split('\t') for l in open(sys.argv[1]) if '\t' in l)
other = dict(l.rstrip('\n').split('\t') for l in open(sys.argv[2]) if '\t' in l)
has = {s: [g for g, r in G.items() if re.search(r, t)] for s, t in W.items() if s in other}
genres = {}
for s in has: genres.setdefault(s.split(':')[0], []).append(s)
take = [s for l in genres.values() for s in l[:2]]
for g in G:
    for s in sorted(has, key=lambda s: int(s.split(':')[1])):
        if sum(g in has[t] for t in take) >= 4: break
        if g in has[s] and s not in take: take.append(s)
for s in take: print(s, ','.join(has[s]) or '-')
print('players that differ between the two:', sum(W[s] != other[s] for s in has), 'of', len(has), file=sys.stderr)
