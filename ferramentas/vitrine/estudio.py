"""O estúdio do site: luz, câmera, materiais e saída. As cenas estão em cenas.py e cenas2.py; quem filma é filma.py."""
import bpy, math, sys, time, os
from mathutils import Vector, Matrix, Euler
# Onde estão os modelos baixados (ver ferramentas/modelo/ORIGEM.md): seis primeiras letras do endereço + .glb. Eles não entram no repositório.
G=os.path.join(os.environ.get('MODELOS','modelos'),'')
def limpa(res=1200,spp=48):
    bpy.ops.wm.read_factory_settings(use_empty=True); s=bpy.context.scene
    s.render.engine='CYCLES'; c=s.cycles; c.samples=spp; c.use_adaptive_sampling=True; c.adaptive_threshold=.03; c.use_denoising=True; c.denoiser='OPENIMAGEDENOISE'
    c.max_bounces=6; c.diffuse_bounces=2; c.glossy_bounces=3; c.transmission_bounces=6; c.caustics_reflective=c.caustics_refractive=False; c.sample_clamp_indirect=4
    s.render.resolution_x=s.render.resolution_y=res; s.render.use_persistent_data=True; s.render.threads_mode='AUTO'
    s.view_settings.view_transform='AgX'; s.view_settings.look='AgX - Medium High Contrast'
    w=bpy.data.worlds.new('w'); s.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(0,0,0,1)
    return s
def luz(nome,pos,alvo,energia,tam,cor=(1,1,1),tam2=None):
    l=bpy.data.lights.new(nome,'AREA'); l.energy=energia; l.color=cor; l.size=tam
    if tam2: l.shape='RECTANGLE'; l.size_y=tam2
    o=bpy.data.objects.new(nome,l); bpy.context.collection.objects.link(o); mira(o,pos,alvo); o.visible_camera=False; return o
def mira(o,pos,alvo=(0,0,0)):
    o.location=pos; o.rotation_euler=(Vector(alvo)-Vector(pos)).to_track_quat('-Z','Y').to_euler()
def camera(mm=85):
    c=bpy.data.cameras.new('cam'); c.lens=mm; c.sensor_width=36; c.clip_start=.01; o=bpy.data.objects.new('cam',c); bpy.context.collection.objects.link(o); bpy.context.scene.camera=o; return o
def traz(k,raio=1,junta=True):
    """Carrega, junta a uma malha so, centra e poe no tamanho."""
    antes=set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=G+k+'.glb'); novos=[o for o in bpy.data.objects if o not in antes]; me=[o for o in novos if o.type=='MESH']
    bpy.context.view_layer.update()
    for o in me: M=o.matrix_world.copy(); o.parent=None; o.data.transform(M); o.matrix_world=Matrix()
    for o in novos:
        if o.type!='MESH': bpy.data.objects.remove(o)
    P=[v for o in me for v in (Vector(c) for c in o.bound_box)]
    bpy.context.view_layer.update(); P=[Vector(c) for o in me for c in o.bound_box]
    lo=Vector([min(p[i] for p in P) for i in range(3)]); hi=Vector([max(p[i] for p in P) for i in range(3)]); c=(lo+hi)/2; e=raio/((hi-lo).length/2)
    for o in me:
        o.data.transform(Matrix.Scale(e,4)@Matrix.Translation(-c))
        for p in o.data.polygons: p.use_smooth=True
    if junta and len(me)>1:
        bpy.context.view_layer.objects.active=me[0]
        for o in me: o.select_set(True)
        bpy.ops.object.join(); return bpy.context.view_layer.objects.active
    return me[0] if junta else me
def bsdf(m): return next(n for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED')
def poe(m,**k):
    b=bsdf(m)
    for a,v in k.items():
        i=b.inputs[a.replace('_',' ')]
        for l in list(i.links): m.node_tree.links.remove(l)
        i.default_value=v
def rele(m,escala,forca,dist=.004,detalhe=6,tipo='NOISE',coord='Object'):
    """Soma um relevo fino ao que a malha ja tem: poro, fibra, casca."""
    t=m.node_tree; N=t.nodes; b=bsdf(m); tc=N.new('ShaderNodeTexCoord')
    x=N.new('ShaderNodeTexNoise' if tipo=='NOISE' else 'ShaderNodeTexVoronoi'); x.inputs['Scale'].default_value=escala
    if tipo=='NOISE': x.inputs['Detail'].default_value=detalhe
    bp=N.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=forca; bp.inputs['Distance'].default_value=dist
    t.links.new(tc.outputs[coord],x.inputs['Vector']); t.links.new(x.outputs[0],bp.inputs['Height'])
    i=b.inputs['Normal']
    if i.links: t.links.new(i.links[0].from_socket,bp.inputs['Normal'])
    t.links.new(bp.outputs[0],i); return x
def cor(m,sat=1,val=1,hue=.5,gama=1):
    t=m.node_tree; b=bsdf(m); i=b.inputs['Base Color']
    if not i.links: return
    h=t.nodes.new('ShaderNodeHueSaturation'); h.inputs['Saturation'].default_value=sat; h.inputs['Value'].default_value=val; h.inputs['Hue'].default_value=hue
    g=t.nodes.new('ShaderNodeGamma'); g.inputs[1].default_value=gama
    t.links.new(i.links[0].from_socket,g.inputs[0]); t.links.new(g.outputs[0],h.inputs['Color']); t.links.new(h.outputs[0],i)
def tira(saida):
    s=bpy.context.scene; s.render.filepath=saida; s.render.image_settings.file_format='PNG'; t=time.time(); bpy.ops.render.render(write_still=True); print(os.path.basename(saida),round(time.time()-t,1),'s',flush=True)
