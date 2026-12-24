from estudio import *
from cenas import sv,vai,orbita,Est,solto,mat,partes,meio
import random, bmesh, json, os
def bezier(nome,pts,raio,m,fecha=False):
    c=bpy.data.curves.new(nome,'CURVE'); c.dimensions='3D'; s=c.splines.new('NURBS'); s.points.add(len(pts)-1); s.order_u=4; s.use_endpoint_u=True; c.bevel_depth=raio; c.bevel_resolution=3; c.resolution_u=2; c.materials.append(m)
    o=bpy.data.objects.new(nome,c); bpy.context.collection.objects.link(o); return o
def psicologia(cam):
    """Um novelo embaracado que se solta ate virar um fio so."""
    e=Est(k=.75,contra=1.0,cheia=1.5)
    la=mat('la',Base_Color=(.05,.105,.34,1),Roughness=.85,Sheen_Weight=.6,Sheen_Roughness=.4,Subsurface_Weight=.1,Subsurface_Scale=.01); rele(la,220,.5,.004)
    pelo=mat('pelo',Base_Color=(.14,.24,.62,1),Roughness=.8)
    N=3600; T=6; r=.0088; fios=[bezier(f'f{i}',[(0,0,0)]*N,r,la) for i in range(3)]
    random.seed(3); pe=[(random.random()*(N-3),random.random()*6.28,random.uniform(.012,.034),random.uniform(-1,1)) for _ in range(9000)]
    fc=bpy.data.curves.new('pelos','CURVE'); fc.dimensions='3D'; fc.bevel_depth=.0007; fc.bevel_resolution=0; fc.materials.append(pelo)
    for _ in pe: s=fc.splines.new('POLY'); s.points.add(2)
    fo=bpy.data.objects.new('pelos',fc); bpy.context.collection.objects.link(fo)
    f=[(random.uniform(.5,1.4),random.uniform(0,6.28)) for _ in range(12)]
    def centro(t,k):
        # novelo: curva de Lissajous com voltas; no fim, uma onda leve e reta
        a=t*2*math.pi; R=.62+.10*math.sin(37*a)
        th=a*23+.5*math.sin(3*a); ph=a*9.3+1.2*math.sin(2*a)
        x=R*(math.cos(th)*math.cos(ph)-math.sin(th)*math.sin(ph)*math.cos(1.1+.8*math.sin(a*5))); y=R*(math.cos(th)*math.sin(ph)+math.sin(th)*math.cos(ph)*math.cos(1.1+.8*math.sin(a*5))); z=R*math.sin(th)*math.sin(1.1+.8*math.sin(a*5))
        L=(t-.5)*2; q=sv(k*2.05-(1-abs(L))*1.05,0,1)
        sx=L*vai(1.9,3.4,k); sz=.16*math.sin(L*8+k*2)*(1-k)+.05*math.sin(L*7); sy=.10*math.cos(L*6)*(1-k); g=1-.25*k
        return Vector((vai(x*g,sx,q),vai(y*g,sy,q),vai(z*g,sz,q)))
    def q(u):
        k=min(1,max(0,(u-.08)/.86)); P=[centro(i/(N-1),k) for i in range(N)]
        up=Vector((0,0,1)); tg=[(P[min(N-1,i+1)]-P[max(0,i-1)]).normalized() for i in range(N)]; ns=[]; n=tg[0].orthogonal().normalized()
        for t in tg: n=(n-t*n.dot(t)).normalized(); ns.append(n)
        comp=0; ac=[0]
        for i in range(1,N): comp+=(P[i]-P[i-1]).length; ac.append(comp)
        for j,o in enumerate(fios):
            co=[]
            for i in range(N): w=ac[i]*42+j*2.094; b=tg[i].cross(ns[i]); p=P[i]+(ns[i]*math.cos(w)+b*math.sin(w))*r*.95; co+=[p.x,p.y,p.z,1]
            o.data.splines[0].points.foreach_set('co',co); o.data.update_tag()
        for s,(i,w,c,d) in zip(fc.splines,pe):
            i=int(i)+1; b=tg[i].cross(ns[i]); n=ns[i]*math.cos(w)+b*math.sin(w); a=P[i]+n*r*1.4; m=a+n*c*.45+tg[i]*c*.5*d; z=m+n*c*.12+tg[i]*c*.7*d+b*c*.2*d; s.points.foreach_set('co',[*a,1,*m,1,*z,1])
        fc.update_tag(); a=vai(-120,-90,sv(u,0,.9)); orbita(cam,a,vai(2.6,3.6,sv(u,0,.35)),vai(.7,.12,k),(0,0,0)); e.gira(a)
    return q
def osso(m):
    t=m.node_tree; N=t.nodes; b=bsdf(m); poe(m,Roughness=.52,Subsurface_Weight=.18,Subsurface_Scale=.02,Subsurface_Radius=(1,.6,.35),Specular_IOR_Level=.4); rele(m,95,.35,.004); rele(m,24,.5,.012); rele(m,260,.35,.003)
    for l in list(b.inputs['Base Color'].links): t.links.remove(l)
    ge=N.new('ShaderNodeNewGeometry'); r=N.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position=.42; r.color_ramp.elements[0].color=(.34,.20,.095,1); r.color_ramp.elements[1].position=.54; r.color_ramp.elements[1].color=(.80,.68,.50,1)
    no=N.new('ShaderNodeTexNoise'); no.inputs['Scale'].default_value=5; no.inputs['Detail'].default_value=8; mx=N.new('ShaderNodeMixRGB'); mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=.75; tc=N.new('ShaderNodeTexCoord'); t.links.new(tc.outputs['Object'],no.inputs[0])
    t.links.new(ge.outputs['Pointiness'],r.inputs[0]); t.links.new(r.outputs[0],mx.inputs[1]); t.links.new(no.outputs[0],mx.inputs[2]); br=N.new('ShaderNodeBrightContrast'); br.inputs[1].default_value=.16; t.links.new(mx.outputs[0],br.inputs[0]); t.links.new(br.outputs[0],b.inputs['Base Color'])
def fisioterapia(cam):
    o=traz('e0401c',raio=2.6); e=Est(k=.8,contra=1.25)
    m=mat('osso'); osso(m); o.data.materials.clear(); o.data.materials.append(m)
    ps=partes(o); ps.sort(key=lambda p:-len(p.data.polygons))
    zs=[(max((p.matrix_world@v.co).z for v in p.data.vertices),min((p.matrix_world@v.co).z for v in p.data.vertices),p) for p in ps[:60]]
    femur=max(zs,key=lambda t:t[0])[2]; joel=min(v.co.z for v in femur.data.vertices)
    pat=[p for p in ps if p is not femur and abs(meio(p).z-joel)<.35 and max(p.dimensions)<.5 and len(p.data.polygons)>300]
    baixo=[p for p in ps if p is not femur and p not in pat]
    B=[v.co for v in femur.data.vertices if v.co.z<joel+.22]; c=sum(B,Vector())/len(B); piv=Vector((c.x,c.y,joel+.13))
    for p in ps: p.data.transform(Matrix.Translation(-piv))
    eixo='X'
    sinal=1
    def q(u):
        f=vai(1.15,.70,sv(u,.05,.25)) if u<.28 else vai(.70,1.1,sv(u,.28,.46)) if u<.46 else vai(1.1,0,sv(u,.46,.86))
        R=Matrix.Rotation(-sinal*f,4,eixo); H=Matrix.Rotation(sinal*f*.42,4,eixo)
        femur.matrix_world=H
        for p in baixo: p.matrix_world=H@R
        for p in pat: p.matrix_world=H@Matrix.Rotation(-sinal*f*.62,4,eixo)@Matrix.Translation((0,-.10*f,.02*f))
        a=vai(8,58,u); k=sv(u,0,.4); orbita(cam,a,vai(2.7,3.9,k),.3,(0,0,-.05)); e.gira(a)
    return q
def fonoaudiologia(cam):
    """Uma gota cai, e os aneis levam o som para longe."""
    N=360; R=1.75; vs=[];fs=[]
    for i in range(N+1):
        for j in range(N+1): vs.append(((i/N-.5)*2*R,(j/N-.5)*2*R,0))
    for i in range(N):
        for j in range(N): k=i*(N+1)+j; fs.append((k,k+N+1,k+N+2,k+1))
    ag=solto('agua',vs,fs); agua=mat('agua',Base_Color=(.012,.045,.075,1),Roughness=.09,IOR=1.33,Specular_IOR_Level=.9,Coat_Weight=0); ag.data.materials.append(agua)
    for p in ag.data.polygons: p.use_smooth=True
    raio=[math.hypot(v[0],v[1]) for v in vs]
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64,ring_count=40,radius=.105); g=bpy.context.object; g.data.materials.append(agua)
    for p in g.data.polygons: p.use_smooth=True
    macia(luz('f1',(0,4.4,4.6),(0,0,0),230,4.2,(.62,.82,1),.8)); macia(luz('f2',(-3.4,1.6,1.6),(0,0,0),150,1.6,(1,.90,.78),3)); macia(luz('f3',(3.2,1.8,2.6),(0,0,0),90,2.2,(.8,.9,1)))
    apaga_raio(agua,.95,1.55)
    def q(u):
        # Comeca com a gota ja no ar, a um palmo da agua.
        u=vai(.055,1,u); z=[]
        for (x,y,_),r in zip(vs,raio):
            h=0
            for n,(t0,am) in enumerate(((.13,1.0),(.30,.75),(.47,1.1),(.64,.9),(.80,1.1))):
                d=(u-t0)*3.1
                if d>0: s=r-d; h+=am*.055*math.cos(s*24)*math.exp(-(s*4.4)**2)/(1+1.1*d)*min(1,d*9)
            c=max(0,1-abs(u-.24)/.10); h+=c*.40*math.exp(-(r/.075)**2)-c*.05*math.exp(-(r/.22)**2)
            z.append(h*(1-sv(r,1.15,1.70)))
        co=[0]*(3*len(vs))
        for i,(v,h) in enumerate(zip(vs,z)): co[3*i],co[3*i+1],co[3*i+2]=v[0],v[1],h
        ag.data.vertices.foreach_set('co',co); ag.data.update()
        b=max(0,1-abs(u-.27)/.13); g.location=(0,0,vai(1.0,-.12,(u/.13)**1.6)) if u<.13 else (0,0,-.3+b*.92); g.hide_render=u>=.13 and b<=0; s=vai(1,.72,u>=.13); g.scale=(s,s,s*(1.12 if u<.13 else 1))
        orbita(cam,vai(-90,-78,u),vai(3.1,4.1,sv(u,0,.6)),vai(1.0,2.0,sv(u,.1,.9)),(0,0,vai(.18,-.05,u)))
    return q
def pele(m,esc=.03,rug=.44,poro=170,f=.18): poe(m,Subsurface_Weight=.28,Subsurface_Scale=esc,Subsurface_Radius=(1,.35,.2),Roughness=rug); rele(m,poro,f,.0025)
def apaga(m,z0,z1):
    """A peca some no escuro entre duas alturas: nada de corte reto."""
    t=m.node_tree; N=t.nodes; b=bsdf(m); sa=next(n for n in N if n.type=='OUTPUT_MATERIAL'); g=N.new('ShaderNodeNewGeometry'); s=N.new('ShaderNodeSeparateXYZ'); r=N.new('ShaderNodeMapRange'); r.interpolation_type='SMOOTHSTEP'; r.inputs[1].default_value=z0; r.inputs[2].default_value=z1
    h=N.new('ShaderNodeBsdfHoldout') if False else N.new('ShaderNodeBsdfDiffuse'); h.inputs[0].default_value=(0,0,0,1); x=N.new('ShaderNodeMixShader')
    t.links.new(g.outputs['Position'],s.inputs[0]); t.links.new(s.outputs['Z'],r.inputs[0]); t.links.new(r.outputs[0],x.inputs[0]); t.links.new(h.outputs[0],x.inputs[1]); t.links.new(b.outputs[0],x.inputs[2]); t.links.new(x.outputs[0],sa.inputs['Surface'])
def macia(o,meio=0):
    l=o.data; l.use_nodes=True; t=l.node_tree; N=t.nodes; em=next(n for n in N if n.type=='EMISSION'); g=N.new('ShaderNodeNewGeometry'); d=N.new('ShaderNodeVectorMath'); d.operation='DISTANCE'; d.inputs[1].default_value=(.5,.5,0); r=N.new('ShaderNodeMapRange'); r.interpolation_type='SMOOTHERSTEP'; r.inputs[1].default_value=.5; r.inputs[2].default_value=0; r.inputs[4].default_value=2.4
    t.links.new(g.outputs['Parametric'],d.inputs[0]); t.links.new(d.outputs['Value'],r.inputs[0]); t.links.new(r.outputs[0],em.inputs[1]); return o
def apaga_raio(m,r0,r1):
    t=m.node_tree; N=t.nodes; b=bsdf(m); sa=next(n for n in N if n.type=='OUTPUT_MATERIAL'); g=N.new('ShaderNodeNewGeometry'); v=N.new('ShaderNodeVectorMath'); v.operation='MULTIPLY'; v.inputs[1].default_value=(1,1,0); l=N.new('ShaderNodeVectorMath'); l.operation='LENGTH'; r=N.new('ShaderNodeMapRange'); r.interpolation_type='SMOOTHSTEP'; r.inputs[1].default_value=r0; r.inputs[2].default_value=r1; h=N.new('ShaderNodeBsdfDiffuse'); h.inputs[0].default_value=(0,0,0,1); x=N.new('ShaderNodeMixShader')
    t.links.new(g.outputs['Position'],v.inputs[0]); t.links.new(v.outputs[0],l.inputs[0]); t.links.new(l.outputs['Value'],r.inputs[0]); t.links.new(r.outputs[0],x.inputs[0]); t.links.new(b.outputs[0],x.inputs[1]); t.links.new(h.outputs[0],x.inputs[2]); t.links.new(x.outputs[0],sa.inputs['Surface'])
def terapia(cam):
    o=traz('a43c9c'); e=Est(k=.98,contra=1.1,cheia=2)
    for m in o.data.materials: pele(m,.03,.5,150,.12); cor(m,.9,1.0); apaga(m,.62,.12)
    nac=mat('nacar',Base_Color=(.80,.77,.72,1),Roughness=.16,Subsurface_Weight=.35,Subsurface_Scale=.03,Coat_Weight=1,Coat_Roughness=.04,Thin_Film_Thickness=420); 
    perfil=[(0,.030),(.40,.030),(.52,.045),(.60,.085),(.74,.105),(.90,.090),(.985,.045),(1,0),(.985,-.045),(.88,-.075),(0,-.075)]; W=96; vs=[];fs=[]
    for r,z in perfil:
        for w in range(W): a=2*math.pi*w/W; vs.append((r*math.cos(a),r*math.sin(a),z))
    for j in range(len(perfil)-1):
        for w in range(W): fs.append((j*W+w,j*W+(w+1)%W,(j+1)*W+(w+1)%W,(j+1)*W+w))
    b=solto('botao',vs,fs); bm=bmesh.new(); bm.from_mesh(b.data); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-5); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(b.data); bm.free(); b.data.materials.append(nac)
    for sx in(-1,1):
        for sy in(-1,1):
            bpy.ops.mesh.primitive_cylinder_add(vertices=40,radius=.085,depth=.6,location=(sx*.17,sy*.17,0)); c=bpy.context.object; c.hide_render=True; md=b.modifiers.new('f','BOOLEAN'); md.object=c; md.operation='DIFFERENCE'; md.solver='EXACT'
    bpy.context.view_layer.update()
    bv=b.modifiers.new('b','BEVEL'); bv.width=.012; bv.segments=3; bv.limit_method='ANGLE'
    dg=bpy.context.evaluated_depsgraph_get(); nm=bpy.data.meshes.new_from_object(b.evaluated_get(dg)); b.modifiers.clear(); b.data=nm
    for p in b.data.polygons: p.use_smooth=True
    # ponta do polegar e do indicador, medidas na malha
    v=[x.co for x in o.data.vertices]; print('min z',min(v,key=lambda c:c.z),'min x',min(v,key=lambda c:c.x),'max x',max(v,key=lambda c:c.x),'min y',min(v,key=lambda c:c.y))
    def q(u):
        k=sv(u,.05,.70); a=vai(-128,-84,u); orbita(cam,a,vai(3.2,3.9,k),vai(.1,.35,k),(0,0,vai(-.35,-.12,k))); e.gira(a)
        al=Vector(ALVO_BOTAO); d=Vector((-.75,-.55,-.10)); p=al+d*(1-k); b.matrix_world=Matrix.Translation(p)@Euler((math.radians(vai(150,82,k)),0,math.radians(vai(-160,-8,k)))).to_matrix().to_4x4()@Matrix.Scale(.185,4)
        o.rotation_euler=(math.radians(vai(-9,0,k)),0,0)
    return q
ALVO_BOTAO=(.225,-.37,-.56)
def estetica(cam):
    o=traz('e77414')
    for m in o.data.materials:
        if 'Head' in m.name: pele(m,.02,.60,260,.22); poe(m,Specular_IOR_Level=.38); cor(m,1.0,1.0); apaga(m,-.52,-.16)
    c=luz('chave',(0,0,0),(0,0,0),170,2.0); r=luz('contra',(2.6,2.4,1.0),(0,0,.1),260,.7,(.84,.91,1),2.6); ch=luz('cheia',(1.6,-3.6,-.4),(0,0,0),10,3); tp=luz('topo',(0,1.6,3.2),(0,0,0),70,1)
    def q(u):
        # quem se move e a luz: de tras, passa pelo perfil, chega de frente
        w=math.radians(vai(100,-125,sv(u,0,.9))); c.data.energy=vai(260,125,u); mira(c,(3.0*math.cos(w),3.0*math.sin(w),vai(.5,1.7,u)),(0,0,.1))
        a=vai(-52,-84,u); k=sv(u,.1,.9); orbita(cam,a,vai(2.3,3.1,k),vai(.05,.10,k),(0,-.05,vai(.24,.16,k)))
    return q
def podologia(cam):
    o=traz('509d9d'); e=Est(k=.7,contra=1.1); b=traz('e80b6e')
    P=lambda q:[(min(v.co[i] for v in q.data.vertices),max(v.co[i] for v in q.data.vertices)) for i in range(3)]
    print('pe',[[round(x,2) for x in t] for t in P(o)],'ossos',[[round(x,2) for x in t] for t in P(b)])
    b.data.transform(ENCAIXE()); mo=mat('osso'); osso(mo); b.data.materials.clear(); b.data.materials.append(mo)
    zc=[]
    def corta(m,lado):
        t=m.node_tree; N=t.nodes; bs=bsdf(m); sa=next(n for n in N if n.type=='OUTPUT_MATERIAL'); g=N.new('ShaderNodeNewGeometry'); s=N.new('ShaderNodeSeparateXYZ'); d=N.new('ShaderNodeMath'); d.operation='SUBTRACT'; zc.append(d); t.links.new(g.outputs['Position'],s.inputs[0]); t.links.new(s.outputs['Z'],d.inputs[0])
        ma=N.new('ShaderNodeMath'); ma.operation='GREATER_THAN'; ma.inputs[1].default_value=0; t.links.new(d.outputs[0],ma.inputs[0]); x=N.new('ShaderNodeMixShader'); t.links.new(ma.outputs[0],x.inputs[0])
        ab=N.new('ShaderNodeMath'); ab.operation='ABSOLUTE'; t.links.new(d.outputs[0],ab.inputs[0]); mr=N.new('ShaderNodeMapRange'); mr.inputs[1].default_value=.016; mr.inputs[2].default_value=0; mr.inputs[3].default_value=0; mr.inputs[4].default_value=1; t.links.new(ab.outputs[0],mr.inputs[0]); em=N.new('ShaderNodeEmission'); em.inputs[0].default_value=(.75,.88,1,1); pw=N.new('ShaderNodeMath'); pw.operation='MULTIPLY'; pw.inputs[1].default_value=2.2; t.links.new(mr.outputs[0],pw.inputs[0]); t.links.new(pw.outputs[0],em.inputs[1]); ad=N.new('ShaderNodeAddShader')
        if lado>0: # a pele fica acima da linha; embaixo so o contorno de vidro
            lw=N.new('ShaderNodeLayerWeight'); lw.inputs[0].default_value=.22; tr=N.new('ShaderNodeBsdfTransparent'); ev=N.new('ShaderNodeEmission'); ev.inputs[0].default_value=(.55,.75,1,1); ml=N.new('ShaderNodeMath'); ml.operation='MULTIPLY'; ml.inputs[1].default_value=.16; t.links.new(lw.outputs['Facing'],ml.inputs[0]); t.links.new(ml.outputs[0],ev.inputs[1]); v=N.new('ShaderNodeAddShader'); t.links.new(tr.outputs[0],v.inputs[0]); t.links.new(ev.outputs[0],v.inputs[1]); t.links.new(v.outputs[0],x.inputs[1]); t.links.new(bs.outputs[0],ad.inputs[0]); t.links.new(em.outputs[0],ad.inputs[1]); t.links.new(ad.outputs[0],x.inputs[2])
        else: tr=N.new('ShaderNodeBsdfTransparent'); t.links.new(bs.outputs[0],x.inputs[1]); t.links.new(tr.outputs[0],x.inputs[2])
        fz=N.new('ShaderNodeMapRange'); fz.interpolation_type='SMOOTHSTEP'; fz.inputs[1].default_value=.18; fz.inputs[2].default_value=.50; t.links.new(s.outputs['Z'],fz.inputs[0]); pr=N.new('ShaderNodeBsdfDiffuse'); pr.inputs[0].default_value=(0,0,0,1); y=N.new('ShaderNodeMixShader'); t.links.new(fz.outputs[0],y.inputs[0]); t.links.new(x.outputs[0],y.inputs[1]); t.links.new(pr.outputs[0],y.inputs[2]); t.links.new(y.outputs[0],sa.inputs['Surface'])
    for m in o.data.materials: pele(m,.028,.46,170,.2); cor(m,.95,1.08); corta(m,1)
    corta(mo,-1)
    def q(u):
        z=vai(-.85,1.0,sv(u,.30,.80))
        for d in zc: d.inputs[1].default_value=z
        b.hide_render=u<.28; a=vai(-100,-20,u); k=sv(u,.02,.45); orbita(cam,a,vai(2.2,3.7,k),vai(.95,.75,k),(vai(FRENTE[0],0,k),vai(FRENTE[1],0,k),vai(-.36,-.05,k))); e.gira(a)
    return q
FRENTE=(.02,-.50)
def ENCAIXE():
    p=json.load(open(os.path.join(os.path.dirname(__file__),'encaixe.txt'))); return Matrix.Translation(p[:3])@Euler(p[3:6]).to_matrix().to_4x4()@Matrix.Diagonal((p[6],p[7],p[8],1))
CENAS={k:v for k,v in globals().items() if k in('psicologia','fisioterapia','fonoaudiologia','terapia','estetica','podologia')}
