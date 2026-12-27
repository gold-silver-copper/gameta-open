import sys,re,collections
who=sys.argv[1]; n=0; c=collections.Counter(); leaf=collections.Counter(); under=collections.Counter()
LOOK=('Names>::get','Names>::under_it','Names>::under_and_shown','Names>::operator','Eval>::lookup','prims::named','table::Table>::get')
WRITE=('Names>::put','Names>::set','table::Table>::insert')
def one(s):
    global n
    if not s: return
    n+=1; j=[x for x in s]
    ev=any('eval::Eval>::' in x for x in j)
    i=next((i for i,x in enumerate(j) if any(l in x for l in LOOK)),None); w=next((i for i,x in enumerate(j) if any(l in x for l in WRITE)),None)
    e=next((i for i,x in enumerate(j) if 'eval::Eval>::' in x or 'prims::' in x),10**9)
    c['evaluating, all']+=ev
    if ev and i is not None and i<=e: c['names looked up']+=1; under[' < '.join(re.sub('.*vau::','',x)[:60] for x in j[max(0,i-1):i+1])]+=1
    elif ev and w is not None and w<=e: c['names written']+=1
    elif ev:
        k=next((x for x in j if 'compose' in x or 'vau' in x),'?'); leaf[k[:110]]+=1
s=[]
for l in sys.stdin:
    l=l.strip()
    if not l: one(s); s=[]; continue
    s.append(l.split(' ',1)[1] if ' ' in l else '?')
one(s)
E=c['evaluating, all'] or 1
print(f'NAMES|{who}|samples {n}|evaluating {100*E/n:.1f} % of all|of evaluating: looked up {100*c["names looked up"]/E:.1f} %, written {100*c["names written"]/E:.1f} %')
for k,v in under.most_common(12): print(f'NAMES|{who}|look|{100*v/E:.1f}|{k}')
for k,v in leaf.most_common(28): print(f'NAMES|{who}|other|{100*v/E:.1f}|{k}')
