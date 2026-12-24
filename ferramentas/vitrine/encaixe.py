"""Acha como os ossos cabem dentro do pé e guarda em encaixe.txt. Só refaz se trocar um dos dois modelos."""
from estudio import *; from mathutils.bvhtree import BVHTree; import random
limpa(100,1); o=traz('509d9d'); b=traz('e80b6e')
lim=lambda q:[[round(f(v.co[i] for v in q.data.vertices),3) for i in range(3)] for f in(min,max)]
print('pele',lim(o),'osso',lim(b))
T=BVHTree.FromObject(o,bpy.context.evaluated_depsgraph_get()); random.seed(1); V=[v.co.copy() for v in random.sample(list(b.data.vertices),700)]; topo=max(v.co.z for v in o.data.vertices)
def M(p): return Matrix.Translation(p[:3])@Euler(p[3:6]).to_matrix().to_4x4()@Matrix.Diagonal((p[6],p[7],p[8],1))
def custo(p):
    m=M(p); c=0
    for v in V:
        w=m@v
        if w.z>topo-.03: w.z=topo-.03
        q,n,i,d=T.find_nearest(w)
        s=d if (w-q).dot(n)>0 else -d
        c+=max(0,s+.028)**2*60
    return c/len(V)-.035*(p[6]+p[7]+p[8])+.05*(abs(p[6]-p[7])+abs(p[7]-p[8]))
melhor=None
for rz in range(0,360,45):
  for esp in(1,):
    p=[0,0,0,0,0,math.radians(rz),.8,.8,.8]; c=custo(p); st=.15
    for it in range(420):
        q=[x+random.gauss(0,st*(1 if j<3 else 1.2 if j<6 else .5)) for j,x in enumerate(p)]
        if not all(.6<x<1.25 for x in q[6:]): continue
        d=custo(q)
        if d<c: p,c=q,d
        st=max(.006,st*.988)
    print(rz,round(c,4),[round(x,3) for x in p],flush=True)
    if melhor is None or c<melhor[0]: melhor=(c,p)
c,p=melhor;st=.02
for it in range(900):
    q=[x+random.gauss(0,st) for x in p]
    if not all(.6<x<1.25 for x in q[6:]): continue
    d=custo(q)
    if d<c:p,c=q,d
    st=max(.002,st*.996)
print('FIM',c,p); open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'encaixe.txt'),'w').write(str(p))
