"""Moves of prism ends, against closed-form volumes. usage: probe.py CLI OUT.json [nrandom] [workers] [seed]"""
import json,math,random,subprocess,sys,tempfile,os
from concurrent.futures import ThreadPoolExecutor
CLI,OUT=sys.argv[1:3]; NR=int(sys.argv[3]) if len(sys.argv)>3 else 0; W=int(sys.argv[4]) if len(sys.argv)>4 else 3
SEED=int(sys.argv[5]) if len(sys.argv)>5 else 1
C=lambda c,**p:{"command":c,"params":p}
def circ(a,m,b):
    ax,ay=a;bx,by=m;cx,cy=b
    d=2*(ax*(by-cy)+bx*(cy-ay)+cx*(ay-by))
    ux=((ax*ax+ay*ay)*(by-cy)+(bx*bx+by*by)*(cy-ay)+(cx*cx+cy*cy)*(ay-by))/d
    uy=((ax*ax+ay*ay)*(cx-bx)+(bx*bx+by*by)*(ax-cx)+(cx*cx+cy*cy)*(bx-ax))/d
    return ux,uy,math.hypot(ax-ux,ay-uy)
# a segment: ('l',a,b) or ('a',a,through,b)
def area(loop):
    A=0
    for s in loop:
        a,b=s[1],s[-1]; A+=(a[0]*b[1]-a[1]*b[0])/2
        if s[0]=='a':
            x,y,r=circ(*s[1:]); t0=math.atan2(a[1]-y,a[0]-x); tm=math.atan2(s[2][1]-y,s[2][0]-x); t1=math.atan2(b[1]-y,b[0]-x)
            ccw=(tm-t0)%(2*math.pi)<(t1-t0)%(2*math.pi); t=(t1-t0)%(2*math.pi) if ccw else (t0-t1)%(2*math.pi)
            A+=(1 if ccw else -1)*r*r*(t-math.sin(t))/2
    return A
def turned(loop,deg,o=(0,0),sh=(0,0)):
    c,s=math.cos(math.radians(deg)),math.sin(math.radians(deg))
    R=lambda p:(p[0]*c-p[1]*s+sh[0],p[0]*s+p[1]*c+sh[1])
    return [(q[0],)+tuple(R(p) for p in q[1:]) for q in loop]
def draw(loop):
    out=[]
    for s in loop:
        if s[0]=='l': out.append(C('sketch.line',points=[list(s[1]),list(s[2])]))
        else: out.append(C('sketch.arc.three_point',start=list(s[1]),through=list(s[2]),end=list(s[3])))
    return out
def part(outer,holes,h,plane='XY',style='cut'):
    plane=TILT if plane=='TILT' else plane
    """holes: ('c',(x,y),r) or a loop. Returns commands and area."""
    A=abs(area(outer)); cmds=[C('sketch.create',plane=plane)]+draw(outer)
    def hole(q):
        return [C('sketch.circle.center',center=list(q[1]),radius=q[2])] if q[0]=='c' else draw(q)
    for q in holes: A-=math.pi*q[2]**2 if q[0]=='c' else abs(area(q))
    if style=='same':
        for q in holes: cmds+=hole(q)
        cmds+=[C('solid.extrude',distance=h)]
    else:
        cmds+=[C('solid.extrude',distance=h)]
        for q in holes:
            cmds+=[C('sketch.create',plane=plane)]+hole(q)+[C('solid.extrude',distance=h,operation='cut')]
    return cmds,A
def run(cmds):
    f=tempfile.NamedTemporaryFile('w',suffix='.json',delete=False); json.dump({'commands':cmds},f); f.close()
    try: r=subprocess.run([CLI,'run',f.name,'--results','--param-check','strict'],capture_output=True,text=True,encoding='utf8',errors='replace',timeout=300)
    except subprocess.TimeoutExpired: return 'TIMEOUT',None
    finally: os.unlink(f.name)
    if r.returncode:
        return 'ERR '+' '.join(r.stderr.split())[-420:],None
    return 'ok',json.loads(r.stdout)
def res(j,i): 
    r=j['results'][i] if isinstance(j,dict) else j[i]
    return r.get('result',r) if isinstance(r,dict) else r
TILT={'origin':[3,-2,1],'x_dir':[2/3,2/3,1/3],'y_dir':[-2/3,1/3,2/3]}
def world(plane,p,z):
    if plane=='TILT':
        n=(1/3,-2/3,2/3); return [o+p[0]*x+p[1]*y+z*m for o,x,y,m in zip(TILT['origin'],TILT['x_dir'],TILT['y_dir'],n)]
    return {'XY':[p[0],p[1],z],'XZ':[p[0],z,-p[1]],'YZ':[z,p[0],p[1]]}[plane]
def case(name,outer,holes,h,at,d,end,plane='XY',style='cut',sig=None):
    cmds,A=part(outer,holes,h,plane,style)
    zs={'top':[h],'bottom':[0],'both':[0,h]}[end]
    H=h+d*len(zs)
    cmds+=[C('model.faces',body='Body1'),C('solid.offset_face',faces=[world(plane,at,z) for z in zs],distance=d),C('inspect.measure'),C('model.faces',body='Body1')]
    return dict(name=name,cmds=cmds,want=A*H,area=A,h=h,d=d,end=end,nh=len(holes))
OUT37=[('a',(8.598,2.66),(1.936,8.515),(-6.602,6.116)),('a',(-6.602,6.116),(-8.342,-2.58),(-1.996,-8.776)),('a',(-1.996,-8.776),(6.406,-5.934),(8.598,2.66))]
cases=[]
for hole in (False,True):
  for rot in (0,10,37,90,180):
    for h in (5,10,12,20):
      for d in (1,-1,.1,-.1,5):
        c=case(f"known hole={hole} rot={rot} h={h} d={d}",turned(OUT37,rot),[],h,(4,0) if hole else (0,0),d,'top')
        if hole:
            i=next(i for i,x in enumerate(c['cmds']) if x['command']=='model.faces')
            c['cmds'].insert(i,C('solid.cylinder',base=[0,0,-1],axis=[0,0,1],radius=2,height=h+2,operation='cut')); c['want']-=4*math.pi*(h+d); c['nh']=1
        c['set']='known1' if hole else 'known0'; cases.append(c)
# ---- random
def outline(R,rnd):
    n=rnd.randint(3,8); kink=math.radians(rnd.uniform(.3,12)); kind=rnd.choice(['arcs','arcs','lines','hollow'])
    th=[]; t=rnd.uniform(0,360)
    w=[rnd.uniform(.7,1.3) for _ in range(n)]; s=sum(w)
    for x in w: th.append(math.radians(t)); t+=360*x/s
    P=[(R*math.cos(a),R*math.sin(a)) for a in th]; loop=[]; straight=rnd.randrange(n) if kind=='lines' else -1
    for i in range(n):
        a,b=P[i],P[(i+1)%n]; full=((th[(i+1)%n]-th[i])%(2*math.pi))
        # an arc through both corners turning by `turn`: the circle's own turn less the kink
        turn=full-kink if kind!='hollow' else full+kink   # hollow: the arcs bulge past the circle, so the corner is re-entrant
        if i==straight: loop.append(('l',a,b)); continue
        c=math.dist(a,b); sag=c/2*math.tan(turn/4); mx,my=(a[0]+b[0])/2,(a[1]+b[1])/2
        nx,ny=(b[1]-a[1])/c,-(b[0]-a[0])/c
        loop.append(('a',a,(mx+nx*sag,my+ny*sag),b))
    return loop,kind,math.degrees(kink)
def clear(loop):
    """the points of a loop, sampled"""
    pts=[]
    for s in loop:
        if s[0]=='l': pts+=[(s[1][0]+(s[2][0]-s[1][0])*i/40,s[1][1]+(s[2][1]-s[1][1])*i/40) for i in range(40)]
        else:
            x,y,r=circ(*s[1:]); t0=math.atan2(s[1][1]-y,s[1][0]-x); t1=math.atan2(s[3][1]-y,s[3][0]-x); tm=math.atan2(s[2][1]-y,s[2][0]-x)
            ccw=(tm-t0)%(2*math.pi)<(t1-t0)%(2*math.pi); t=(t1-t0)%(2*math.pi) if ccw else -((t0-t1)%(2*math.pi))
            pts+=[(x+r*math.cos(t0+t*i/40),y+r*math.sin(t0+t*i/40)) for i in range(40)]
    return pts
def inside(pts,p):
    o=False
    for (x1,y1),(x2,y2) in zip(pts,pts[1:]+pts[:1]):
        if (y1>p[1])!=(y2>p[1]) and p[0]<(x2-x1)*(p[1]-y1)/(y2-y1)+x1: o=not o
    return o
def holeshape(kind,r,deg,c):
    if kind=='round': return ('c',c,r)
    if kind=='poly':
        n=3+int(deg)%4; P=[(r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n)) for i in range(n)]
        L=[('l',P[i],P[(i+1)%n]) for i in range(n)]
    elif kind=='slot':
        a,b=r*.6,r*.4; L=[('l',(-a,-b),(a,-b)),('a',(a,-b),(a+b,0),(a,b)),('l',(a,b),(-a,b)),('a',(-a,b),(-a-b,0),(-a,-b))]
    elif kind=='dee': L=[('l',(0,-r),(0,r)),('a',(0,r),(-r*.8,0),(0,-r))]
    else: # three arcs meeting bluntly, small
        L=[('a',*[(p[0]*r/9.4,p[1]*r/9.4) for p in s[1:]]) for s in OUT37]
    return turned(L,deg,sh=c)
rnd=random.Random(SEED)
for k in range(NR):
    R=rnd.choice([5,9,9,20]); loop,kind,kink=outline(R,rnd); pts=clear(loop); holes=[];hp=[];kinds=[]
    nh=rnd.randint(1,3); tries=0
    while len(holes)<nh and tries<400:
        tries+=1; hk=rnd.choice(['round','round','poly','slot','dee','blunt']); r=R*rnd.uniform(.08,.3); a=rnd.uniform(0,2*math.pi)
        where=rnd.choice(['mid','edge']); rho=R*rnd.uniform(0,.35) if where=='mid' else R-r-R*rnd.uniform(.01,.15)
        c=(rho*math.cos(a),rho*math.sin(a)); q=holeshape(hk,r,rnd.uniform(0,360),c)
        ring=[(c[0]+r*math.cos(t/8),c[1]+r*math.sin(t/8)) for t in range(51)] if hk=='round' else clear(q)
        if not all(inside(pts,p) for p in ring): continue
        if min(math.dist(p,s) for p in ring for s in pts)<.004*R: continue
        if any(math.dist(c,c2)<r+r2+.01*R for c2,r2 in hp): continue
        holes.append(q);hp.append((c,r));kinds.append(hk+'/'+where)
    # a point on the cap's material
    while True:
        a=rnd.uniform(0,2*math.pi);rho=R*rnd.uniform(0,.95);at=(rho*math.cos(a),rho*math.sin(a))
        if inside(pts,at) and min(math.dist(at,s) for s in pts)>.02*R and all(math.dist(at,c)>r+.02*R for c,r in hp): break
    h=round(rnd.uniform(.5,5)*R,3); d=rnd.choice([1,-1,.1,-.1,round(rnd.uniform(-.4,2)*h,3) or 1])
    end=rnd.choice(['top','bottom','both'])
    if h+2*d<=.2: d=abs(d)
    c=case(f"rand{k} {kind} kink={kink:.2f} n={len(loop)} R={R} h={h} d={d} {end} holes={kinds}",loop,holes,h,at,d,end,rnd.choice(['XY','XZ','YZ','TILT']),rnd.choice(['cut','same']))
    c['set']='rand-'+kind+('-round' if all(x.startswith('round') for x in kinds) else '-other'); c['segs']=sum(1 if q[0]=='c' else len(q) for q in holes)+len(loop); cases.append(c)
def do(c):
    st,j=run(c['cmds']); r=dict(name=c['name'],set=c['set'],want=c['want'],status=st)
    if j:
        n=len(c['cmds']); m=res(j,n-2); b=m['bodies']; r['bodies']=len(b); r['volume']=sum(x['volume_mm3'] for x in b); r['faces']=b[0]['faces']
        r['warn']=[w for i in range(n) for w in ([res(j,i).get('warning')] if isinstance(res(j,i),dict) and res(j,i).get('warning') else [])]
        r['before']=res(j,n-4); r['after']=res(j,n-1); r['measure']=m
        r['right']=abs(r['volume']-c['want'])<1e-6*c['want'] and len(b)==1
    return r
if os.environ.get('SKIP_KNOWN'): cases=[c for c in cases if c['set'].startswith('rand')]
with ThreadPoolExecutor(W) as ex: R=list(ex.map(do,cases))
json.dump(R,open(OUT,'w'))
json.dump({c['name']:c['cmds'] for c in cases},open(OUT+'.cmds','w'))
T={}
for r in R:
    t=T.setdefault(r['set'],[0,0,0,0]); t[0]+=1
    if r['status']!='ok': t[2]+=1
    elif r['right']: t[1]+=1
    else: t[3]+=1
print('set: cases, right, refused, WRONG'); [print(' ',k,v) for k,v in sorted(T.items())]
E={}
for r in R:
    if r['status']!='ok': E.setdefault(r['status'][-160:],[]).append(r['name'])
for e,n in sorted(E.items(),key=lambda x:-len(x[1]))[:12]: print(len(n),e,'|',n[0])
for r in [r for r in R if r['status']=='ok' and not r['right']][:10]: print('WRONG',r['name'],r['volume'],r['want'],r['bodies'])
