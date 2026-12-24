"""Cada funcao monta a cena uma vez e devolve quadro(u), com u de 0 a 1."""
from estudio import *
import random, bmesh
def sv(x,a=0,b=1):
    t=min(1,max(0,(x-a)/((b-a) or 1))); return t*t*(3-2*t)
vai=lambda a,b,t:a+(b-a)*t
def orbita(cam,ang,dist,alto,alvo): a=math.radians(ang); mira(cam,(alvo[0]+dist*math.cos(a),alvo[1]+dist*math.sin(a),alvo[2]+alto),alvo)
def estudio(k=1,contra=1,cheia=1):
    return dict(chave=luz('chave',(-2.6,-3,2.6),(0,0,0),240*k,1.8),contra=luz('contra',(3,2.2,1.2),(0,0,0),380*k*contra,.8,(.84,.91,1),3),cheia=luz('cheia',(2.6,-3.4,-.6),(0,0,0),34*k*cheia,3),topo=luz('topo',(0,1.2,3.6),(0,0,0),130*k,1.2))
def prende(luzes,cam):
    """As luzes acompanham a camera: a peca gira, o estudio fica."""
    for l in luzes.values(): M=l.matrix_world.copy(); l.parent=cam
def solto(nome,verts,faces=(),edges=()):
    m=bpy.data.meshes.new(nome); m.from_pydata(verts,edges,faces); o=bpy.data.objects.new(nome,m); bpy.context.collection.objects.link(o); return o
def mat(nome,**k):
    m=bpy.data.materials.new(nome); m.use_nodes=True; poe(m,**k); return m
def partes(o):
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active=o
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=1e-5); bpy.ops.mesh.separate(type='LOOSE'); bpy.ops.object.mode_set(mode='OBJECT'); return list(bpy.context.selected_objects)
def meio(o): P=[Vector(c) for c in o.bound_box]; return sum(P,Vector())/8
class Est:  # o estudio gira com a camera
    def __init__(s,**k):
        s.p=bpy.data.objects.new('estudio',None); bpy.context.collection.objects.link(s.p); s.l=estudio(**k)
        for o in s.l.values(): o.parent=s.p
    def gira(s,ang): s.p.rotation_euler=(0,0,math.radians(ang+90))

def tinge(m,c,f):
    t=m.node_tree; b=bsdf(m); i=b.inputs['Base Color']
    if i.links: x=t.nodes.new('ShaderNodeMixRGB'); x.inputs[0].default_value=f; x.inputs[2].default_value=c; t.links.new(i.links[0].from_socket,x.inputs[1]); t.links.new(x.outputs[0],i)
def medica(cam):
    o=traz('3928ac'); e=Est(k=.9,contra=1.1)
    for m in o.data.materials: poe(m,Subsurface_Weight=.12,Subsurface_Scale=.04,Roughness=.33,Coat_Weight=.45,Coat_Roughness=.16); rele(m,42,.4,.006); cor(m,1.12,1.2,.495); tinge(m,(.36,.030,.026,1),.34)
    def q(u):
        k=sv(u,.05,.75); a=vai(-62,18,u)-40; orbita(cam,a,vai(2.0,3.75,k),vai(.5,.25,k),(vai(.05,0,k),0,vai(-.12,-.02,k))); e.gira(a)
    return q

def odontologia(cam):
    ps=traz('3a0fb3',junta=False); e=Est(k=.62,contra=.9)
    for m in {m for o in ps for m in o.data.materials}:
        if 'Teeth' in m.name: poe(m,Subsurface_Weight=.25,Subsurface_Scale=.02,Roughness=.16,Coat_Weight=.5,Coat_Roughness=.05); cor(m,.8,1.05)
        else: poe(m,Subsurface_Weight=.2,Subsurface_Scale=.03,Roughness=.38,Coat_Weight=.25,Coat_Roughness=.2); rele(m,70,.18,.004); cor(m,1.05,.8)
    todos=[]
    for o in ps: todos+=partes(o) if 'Teeth' in o.data.materials[0].name else [o]
    print([(o.data.materials[0].name,[round(x,2) for x in meio(o)],len(o.data.polygons)) for o in todos])
    baixo=[o for o in todos if meio(o).z<-.02]; cima=[o for o in todos if o not in baixo]
    M={o:meio(o) for o in todos}; frente=min(p.y for p in M.values()); pivo=Vector((0,.75,.05))
    def q(u):
        abre=sv(u,.12,.42); fora=sv(u,.40,.66)*(1-sv(u,.80,1)); a=vai(-96,-48,u); k=sv(u,.0,.45)
        orbita(cam,a,vai(2.2,4.1,k),vai(.1,.8,k),(0,vai(-.35,0,k),vai(.1,0,k))); e.gira(a)
        fecha=math.radians(-11.5)*(1-abre)
        for o in todos:
            d=Vector((0,0,0))
            if 'Teeth' in o.data.materials[0].name: c=M[o]; d=Vector((c.x,min(0,c.y-.25),0)); d=d.normalized()*.26*fora if d.length else d; d.z=(.05 if o in cima else -.02)*fora
            R=Matrix.Translation(pivo)@Matrix.Rotation(fecha if o in baixo else 0,4,'X')@Matrix.Translation(-pivo); o.matrix_world=R@Matrix.Translation(d)
    return q

def pelo(o):
    vg=o.vertex_groups.new(name='pelo'); im=None
    # pelo curto pelo corpo; nada no focinho, nos olhos e nas unhas (onde a cor e escura)
    m=o.data.materials[0]; img=next(n.image for n in m.node_tree.nodes if n.type=='TEX_IMAGE' and n.outputs[0].links and any('Base' in l.to_socket.name or 'Color' in l.to_socket.name for l in n.outputs[0].links)); W,H=img.size; px=list(img.pixels); uv=o.data.uv_layers.active.data; lum={}
    for l in o.data.loops:
        u,v=uv[l.index].uv; i=(int(v%1*(H-1))*W+int(u%1*(W-1)))*4; lum.setdefault(l.vertex_index,[]).append(px[i]*.4+px[i+1]*.4+px[i+2]*.2)
    for v,c in lum.items(): co=o.data.vertices[v].co; vg.add([v],sv(sum(c)/len(c),.16,.34)*vai(.30,1,sv(co.x,-.86,-.52)),'REPLACE')
    md=o.modifiers.new('pelo','PARTICLE_SYSTEM'); ps=o.particle_systems[0]; p=ps.settings; p.type='HAIR'; p.count=42000; p.hair_length=.0125; p.hair_step=3; p.use_advanced_hair=True
    p.normal_factor=.010; p.tangent_factor=0; p.object_align_factor=(.013,0,-.008); p.brownian_factor=.002; p.child_type='INTERPOLATED'; p.child_percent=8; p.rendered_child_count=8; p.child_length=1; p.clump_factor=.25; p.roughness_2=.006; p.root_radius=.10; p.tip_radius=.02; p.radius_scale=.012; p.render_step=3; p.display_step=2; ps.vertex_group_density='pelo'; ps.vertex_group_length='pelo'
def veterinaria(cam):
    o=traz('a89b49'); e=Est(k=1.35,contra=1.0,cheia=4)
    for m in o.data.materials: poe(m,Roughness=.7); cor(m,1.0,1.2)
    pelo(o)
    def q(u):
        k=sv(u,.08,.8); a=vai(186,128,sv(u,.1,1))+18
        orbita(cam,a,vai(1.25,3.75,k),vai(.10,.40,k),(vai(-.70,-.02,k),vai(-.02,0,k),vai(.40,-.02,k))); e.gira(a)
    return q

def nutricao(cam):
    e=Est(k=.8,contra=1.0,cheia=3); fundo=luz('fundo',(0,3.2,.4),(0,0,0),300,2.4,(1,.93,.82)); fundo.parent=e.p
    # polpa: gomos com vesiculas, atravessados pela luz
    casca=mat('casca',Roughness=.36,Subsurface_Weight=.25,Subsurface_Scale=.03,Coat_Weight=.35,Coat_Roughness=.25); casca.node_tree.nodes
    poe(casca,Base_Color=(.90,.235,.012,1),Roughness=.42); rele(casca,75,.35,.006,tipo='VORONOI'); rele(casca,34,.30,.012); rele(casca,7,.25,.03)
    branco=mat('albedo',Base_Color=(.98,.80,.50,1),Roughness=.7,Subsurface_Weight=.3,Subsurface_Scale=.03,Emission_Color=(1,.72,.36,1),Emission_Strength=.10); rele(branco,40,.5,.01)
    polpa=mat('polpa',Base_Color=(.98,.36,.03,1),Roughness=.24,Subsurface_Weight=.35,Subsurface_Scale=.16,Subsurface_Radius=(1,.45,.08),Coat_Weight=.12,Coat_Roughness=.1,Specular_IOR_Level=.3)
    t=polpa.node_tree; N=t.nodes; b=bsdf(polpa); at=N.new('ShaderNodeAttribute'); at.attribute_name='gomo'; vo=N.new('ShaderNodeTexVoronoi'); vo.inputs['Scale'].default_value=1; vo.inputs['Randomness'].default_value=.95
    bp=N.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=.55; bp.inputs['Distance'].default_value=.02; bp.invert=True
    t.links.new(at.outputs['Vector'],vo.inputs['Vector']); t.links.new(vo.outputs['Distance'],bp.inputs['Height']); t.links.new(bp.outputs[0],b.inputs['Normal'])
    rp=N.new('ShaderNodeValToRGB'); rp.color_ramp.elements[0].color=(1,.42,.04,1); rp.color_ramp.elements[1].color=(.90,.22,.01,1); rp.color_ramp.elements[1].position=.7; t.links.new(vo.outputs['Distance'],rp.inputs[0]); t.links.new(rp.outputs[0],b.inputs['Base Color']); t.links.new(rp.outputs[0],b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value=.42
    n=7; R=.80; G=11; objs=[]; random.seed(4)
    esp=[random.uniform(.88,1.12) for _ in range(G)]; s=sum(esp); lim=[0]
    for v in esp: lim.append(lim[-1]+v/s*2*math.pi)
    for i in range(n):
        x0,x1=-1+2*i/n-(.0008 if i==0 else 0),-1+2*(i+1)/n+(.0008 if i==n-1 else 0); pai=bpy.data.objects.new(f'r{i}',None); bpy.context.collection.objects.link(pai); objs.append(pai); g=.0008
        xs=[vai(x0+g,x1-g,j/10) for j in range(11)]; raio=lambda x:R*math.sqrt(max(0,1-(x)**2))*(1-.03*x*x)
        W=128; vs=[];fs=[]
        for x_ in xs:
            r=raio(x_)
            for w in range(W): a=2*math.pi*w/W; vs.append((x_*R,r*math.cos(a),r*math.sin(a)))
        for j in range(10):
            for w in range(W): fs.append((j*W+w,j*W+(w+1)%W,(j+1)*W+(w+1)%W,(j+1)*W+w))
        c=solto(f'c{i}',vs,fs); c.data.materials.append(casca); c.parent=pai
        for lado,xx in ((-1,x0+g),(1,x1-g)):
            r=raio(xx)
            if r<.12: continue
            xx*=R; vs=[(xx,0,0)]+[(xx,r*math.cos(2*math.pi*w/W),r*math.sin(2*math.pi*w/W)) for w in range(W)]; f=[(0,1+w,1+(w+1)%W) for w in range(W)]
            d=solto('d',vs,f); d.data.materials.append(branco); d.parent=pai
            for h in range(G):
                a0,a1=lim[h]+.028/max(r,.3),lim[h+1]-.028/max(r,.3); A,B=26,20; V=[];F=[];C=[]
                for p in range(B+1):
                    rr=vai(.075,r-.085,p/B)
                    for w in range(A+1):
                        z=w/A; borda=min(1,min(z,1-z)*A/3.0)*min(1,min(p,B-p)/3.0); canto=(1-min(1,min(p,B-p)/4))*.10
                        aa=vai(a0,a1,vai(canto,1-canto,z)); V.append((xx+lado*(.020*sv(borda)-.004),rr*math.cos(aa),rr*math.sin(aa))); C.append((rr*7+h*31,(aa-(a0+a1)/2)*rr*26,xx*9+h))
                for p in range(B):
                    for w in range(A): k=p*(A+1)+w; F.append((k,k+1,k+A+2,k+A+1))
                go=solto('g',V,F); at_=go.data.attributes.new('gomo','FLOAT_VECTOR','POINT'); at_.data.foreach_set('vector',[y for c_ in C for y in c_]); go.data.materials.append(polpa); go.parent=pai
    for o in bpy.data.objects:
        if o.type=='MESH':
            for p in o.data.polygons: p.use_smooth=True
    def q(u):
        abre=sv(u,.20,.60)*(1-sv(u,.90,1)); a=vai(-125,-90,sv(u,.0,.55)); k=sv(u,.0,.4)
        orbita(cam,a,vai(2.2,6.1,max(k*.45,abre)),vai(.4,.9,k),(0,0,0)); e.gira(a)
        c=1/7*R
        for i,p in enumerate(objs):
            # tres corpos: a metade de la, a rodela do meio e a metade de ca, cada um virando a partir do proprio corte
            corte,alvo,yaw=((-c,(-.60,.50,.26),-50),(0,(0,-.62,-.24),-78),(c,(.62,.46,.18),50))[0 if i<3 else 1 if i==3 else 2]
            y=math.radians(yaw*abre); g=u*1.5+(.5*abre if i==3 else 0); f=(i-1.99 if i<3 else i-4.01 if i>3 else 0)*.0
            k0=1-abre; d=Vector((corte*k0+alvo[0]*abre,alvo[1]*abre,alvo[2]*abre+math.sin(u*5+corte*9)*.02*abre))
            p.rotation_mode='XYZ'; M=Matrix.Rotation(y,4,'Z')@Matrix.Rotation(g,4,'X'); p.matrix_world=Matrix.Translation(d-(Matrix.Rotation(y,3,'Z')@Vector((corte,0,0))))@M
    return q
CENAS={k:v for k,v in globals().items() if k in('medica','odontologia','veterinaria','nutricao','psicologia','fisioterapia','fonoaudiologia','terapia','estetica','podologia')}
