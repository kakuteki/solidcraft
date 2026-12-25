"""Cases both CLIs build must be the same, digit for digit; names kept. usage: compare.py BASE.json NEW.json"""
import json,sys
A,B=[{r['name']:r for r in json.load(open(f))} for f in sys.argv[1:3]]
assert A.keys()==B.keys()
both=same=fixed=lost=still=wrong=names=0; diff=[]; S={}
def key(f): return json.dumps(f,sort_keys=True)
for n,a in A.items():
    b=B[n]; oka,okb=a['status']=='ok',b['status']=='ok'
    if okb and not b['right']: wrong+=1; print('WRONG',n,b['volume'],b['want'])
    if okb:
        u,v=[sorted(x['name'] for x in b[k]['faces']) for k in('before','after')]
        if u!=v: names+=1; print('NAMES',n,set(u)^set(v))
    if oka and okb:
        both+=1; s=key([a['measure'],a['after'],a['warn']])==key([b['measure'],b['after'],b['warn']]); same+=s
        if not s: diff.append(n)
    elif okb: fixed+=1; S.setdefault(a['status'][-60:],[]).append(n)
    elif oka: lost+=1; print('LOST',n,b['status'][-200:])
    else: still+=1
print(f'cases {len(A)}: built by both {both}, identical {same}; newly built {fixed}; still refused {still}; lost {lost}; wrong volume {wrong}; names changed {names}')
for e,n in S.items(): print('  newly built, was:',len(n),e)
for d in diff[:5]: print('DIFFERS',d)
T={}
for n,b in B.items():
    if b['status']!='ok': T.setdefault(b['status'].split('(solid.offset_face)')[-1][:230],[]).append(n)
for e,n in sorted(T.items(),key=lambda x:-len(x[1]))[:25]: print('STILL',len(n),e,'|',n[0])
