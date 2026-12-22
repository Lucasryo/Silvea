"""As peças do filme em 3D, modeladas aqui por conta: nada vem de fora. Usa o Blender como módulo (pip install bpy)."""
import math
from pathlib import Path

import bpy  # antes de tudo: é ele que traz bmesh e mathutils
import bmesh
from mathutils import Matrix, Vector

RAIZ = Path(__file__).resolve().parents[2]
AMBAR, TINTA = (0.94, 0.46, 0.022), (0.009, 0.008, 0.007)
D = bpy.data
_m = {}


def limpa():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _m.clear()
    c = bpy.context.scene
    c.render.engine = "CYCLES"
    c.cycles.device = "CPU"
    c.cycles.use_denoising = True
    c.cycles.denoiser = "OPENIMAGEDENOISE"
    # Sem placa de vídeo: o que mais pesa aqui é a árvore de luzes e a limpeza do ruído.
    c.cycles.use_light_tree = False
    c.cycles.denoising_quality = c.cycles.denoising_prefilter = "FAST"
    c.cycles.adaptive_threshold, c.cycles.adaptive_min_samples = 0.06, 8
    c.cycles.max_bounces, c.cycles.transmission_bounces, c.cycles.glossy_bounces = 10, 10, 4
    c.cycles.diffuse_bounces = 2
    c.cycles.caustics_reflective = c.cycles.caustics_refractive = False
    c.cycles.sample_clamp_indirect = 4
    # O tom que não desbota o âmbar quando a luz é forte.
    c.view_settings.view_transform = "Khronos PBR Neutral"
    w = D.worlds.new("m")
    c.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
    c.render.use_persistent_data = True
    return c


# ---------- Materiais ----------
def mat(nome, cor=(0.8, 0.8, 0.8), metal=0.0, asp=0.4, **mais):
    if nome in _m:
        return _m[nome]
    m = D.materials.new(nome)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*cor, 1)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = asp
    for k, v in mais.items():
        b.inputs[k.replace("_", " ")].default_value = v
    _m[nome] = m
    return m


def relevo(m, tipo, escala, forca, **mais):
    """Grão miúdo na superfície, para a luz ter onde pegar."""
    n, l = m.node_tree.nodes, m.node_tree.links
    co = n.new("ShaderNodeTexCoord")
    t = n.new(tipo)
    t.inputs["Scale"].default_value = escala
    for k, v in mais.items():
        t.inputs[k].default_value = v
    b = n.new("ShaderNodeBump")
    b.inputs["Strength"].default_value = forca
    b.inputs["Distance"].default_value = 0.02
    l.new(co.outputs["Object"], t.inputs["Vector"])
    l.new(t.outputs[0], b.inputs["Height"])
    l.new(b.outputs[0], n["Principled BSDF"].inputs["Normal"])
    return m


def cromo(): return mat("cromo", (0.86, 0.87, 0.88), 1, 0.07)
def aco(): return mat("aco", (0.62, 0.63, 0.65), 1, 0.24)
def latao(): return mat("latao", (0.86, 0.56, 0.19), 1, 0.2)
def ouro(): return mat("ouro", (0.95, 0.6, 0.2), 1, 0.17)
def louca(): return mat("louca", (0.86, 0.85, 0.83), 0, 0.16, Coat_Weight=0.6, Coat_Roughness=0.04)
def papel(): return mat("papel", (0.86, 0.85, 0.82), 0, 0.75)
def preto(): return mat("preto", (0.016, 0.016, 0.017), 0, 0.3, Coat_Weight=0.5, Coat_Roughness=0.08)
def fosco(): return mat("fosco", (0.018, 0.018, 0.019), 0, 0.62)
def laca(): return mat("laca", AMBAR, 0, 0.26, Coat_Weight=1.0, Coat_Roughness=0.04)
def vidro(): return mat("vidro", (1, 1, 1), 0, 0.02, Transmission_Weight=1.0, IOR=1.45)
def cafe(): return mat("cafe", (0.035, 0.013, 0.005), 0, 0.06, Coat_Weight=1.0)


def borracha():
    return relevo(mat("borracha", (0.022, 0.022, 0.024), 0, 0.55), "ShaderNodeTexNoise", 60, 0.12) if "borracha" not in _m else _m["borracha"]


def madeira():
    if "madeira" in _m:
        return _m["madeira"]
    m = mat("madeira", (0.3, 0.13, 0.05), 0, 0.34, Coat_Weight=0.5, Coat_Roughness=0.12)
    n, l = m.node_tree.nodes, m.node_tree.links
    co, mp = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (5, 5, 0.55)
    r = n.new("ShaderNodeTexNoise")
    r.inputs["Scale"].default_value, r.inputs["Detail"].default_value, r.inputs["Distortion"].default_value = 2.2, 9, 1.3
    c = n.new("ShaderNodeValToRGB")
    c.color_ramp.elements[0].position, c.color_ramp.elements[0].color = 0.33, (0.13, 0.045, 0.014, 1)
    c.color_ramp.elements[1].position, c.color_ramp.elements[1].color = 0.68, (0.5, 0.235, 0.085, 1)
    l.new(co.outputs["Object"], mp.inputs[0]); l.new(mp.outputs[0], r.inputs["Vector"]); l.new(r.outputs[0], c.inputs[0])
    l.new(c.outputs[0], n["Principled BSDF"].inputs["Base Color"])
    return m


def ambar():
    """Âmbar líquido: vidro com a cor da marca, claro na borda fina e fundo onde é grosso."""
    if "ambar" in _m:
        return _m["ambar"]
    m = mat("ambar", (1, 0.62, 0.1), 0, 0.03, Transmission_Weight=1.0, IOR=1.36)
    n, l = m.node_tree.nodes, m.node_tree.links
    v = n.new("ShaderNodeVolumeAbsorption")
    v.inputs["Color"].default_value, v.inputs["Density"].default_value = (1, 0.52, 0.03, 1), 0.7
    l.new(v.outputs[0], n["Material Output"].inputs["Volume"])
    return m


def brilho(nome, cor, forca):
    if nome in _m:
        return _m[nome]
    return mat(nome, (0, 0, 0), 0, 1, Emission_Color=(*cor, 1), Emission_Strength=forca)


def foto(caminho, forca=1.0, asp=0.12):
    """Imagem que tem luz própria, como tela acesa, com um verniz de vidro por cima."""
    nome = f"foto:{caminho}:{forca}"
    if nome in _m:
        return _m[nome]
    m = mat(nome, (0.0, 0.0, 0.0), 0, asp)
    n, l = m.node_tree.nodes, m.node_tree.links
    t = n.new("ShaderNodeTexImage")
    t.image = D.images.load(str(caminho), check_existing=True)
    t.extension = "CLIP"
    b = n["Principled BSDF"]
    l.new(t.outputs[0], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = forca
    return m


# ---------- Formas ----------
def _obj(nome, me, m, lisa=True, quina=32):
    o = D.objects.new(nome, me)
    bpy.context.collection.objects.link(o)
    if m:
        me.materials.append(m)
    if lisa and hasattr(me, "polygons"):
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.set_sharp_from_angle(angle=math.radians(quina))
    return o


def chanfro(o, w=0.015, s=3):
    b = o.modifiers.new("b", "BEVEL")
    b.width, b.segments, b.limit_method, b.angle_limit = w, s, "ANGLE", math.radians(30)
    b.harden_normals = True
    return o


def torno(perfil, m, seg=96, nome="torno", quina=32):
    """Gira um perfil de (raio, altura) em volta do eixo z."""
    bm = bmesh.new()
    aneis = []
    for r, z in perfil:
        if r < 1e-5:
            aneis.append([bm.verts.new((0, 0, z))])
        else:
            aneis.append([bm.verts.new((r * math.cos(a), r * math.sin(a), z)) for a in (2 * math.pi * i / seg for i in range(seg))])
    for a, b in zip(aneis, aneis[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            if len(a) == 1 and len(b) == 1:
                continue
            if len(a) == 1:
                bm.faces.new((a[0], b[j], b[i]))
            elif len(b) == 1:
                bm.faces.new((a[i], a[j], b[0]))
            else:
                bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = D.meshes.new(nome)
    bm.to_mesh(me)
    bm.free()
    return _obj(nome, me, m, quina=quina)


def bloco(x, y, z, m, w=0.02, s=4, nome="bloco"):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1, matrix=Matrix.Diagonal((x, y, z, 1)))
    me = D.meshes.new(nome)
    bm.to_mesh(me)
    bm.free()
    return chanfro(_obj(nome, me, m), w, s)


def disco(r, h, m, w=0.02, seg=96):
    w = min(w, h * 0.45, r * 0.45)
    c = [(w * (1 - math.cos(a)), w * (1 - math.sin(a))) for a in (math.pi / 2 * i / 5 for i in range(6))]
    p = [(0, h / 2)] + [(r - w + w * math.sin(math.pi / 2 * i / 5), h / 2 - w + w * math.cos(math.pi / 2 * i / 5)) for i in range(6)]
    p += [(a, -b) for a, b in reversed(p)]
    return torno(p, m, seg)


def placa(x, y, h, r, m, nome="placa", w=0.008):
    """Retângulo de canto redondo, com a frente para +z e a foto certinha em cima."""
    bm = bmesh.new()
    pts = []
    for cx, cy, a0 in ((x / 2 - r, y / 2 - r, 0), (-x / 2 + r, y / 2 - r, 90), (-x / 2 + r, -y / 2 + r, 180), (x / 2 - r, -y / 2 + r, 270)):
        pts += [(cx + r * math.cos(math.radians(a0 + k * 9)), cy + r * math.sin(math.radians(a0 + k * 9))) for k in range(11)]
    f = bm.faces.new([bm.verts.new((*p, h / 2)) for p in pts])
    v = bmesh.ops.extrude_face_region(bm, geom=[f])["geom"]
    bmesh.ops.translate(bm, vec=(0, 0, -h), verts=[g for g in v if isinstance(g, bmesh.types.BMVert)])
    uv = bm.loops.layers.uv.new("uv")
    for q in bm.faces:
        for lo in q.loops:
            lo[uv].uv = (lo.vert.co.x / x + 0.5, lo.vert.co.y / y + 0.5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = D.meshes.new(nome)
    bm.to_mesh(me)
    bm.free()
    return chanfro(_obj(nome, me, m), w, 2)


def fio(pontos, r, m, fecha=False, nome="fio", res=12):
    c = D.curves.new(nome, "CURVE")
    c.dimensions, c.bevel_depth, c.bevel_resolution, c.resolution_u, c.use_fill_caps = "3D", r, 6, res, True
    s = c.splines.new("BEZIER")
    s.bezier_points.add(len(pontos) - 1)
    for b, p in zip(s.bezier_points, pontos):
        b.co = p
        b.handle_left_type = b.handle_right_type = "AUTO"
    s.use_cyclic_u = fecha
    o = D.objects.new(nome, c)
    bpy.context.collection.objects.link(o)
    c.materials.append(m)
    return o


def escrito(t, tam, m, sai=0.004, fonte=None):
    c = D.curves.new(t, "FONT")
    c.body, c.size, c.extrude, c.align_x, c.align_y = t, tam, sai, "CENTER", "CENTER"
    c.bevel_depth = min(0.002, sai / 3)
    f = fonte or Path(__file__).with_name("inter-forte.ttf")
    if Path(f).exists():
        c.font = D.fonts.load(str(f), check_existing=True)
    o = D.objects.new(t, c)
    bpy.context.collection.objects.link(o)
    c.materials.append(m)
    return o


def junta(nome, *pecas):
    e = D.objects.new(nome, None)
    bpy.context.collection.objects.link(e)
    for p in pecas:
        p.parent = e
    return e


def em(o, x=0, y=0, z=0, rx=0, ry=0, rz=0, k=None):
    o.location = (x, y, z)
    o.rotation_euler = tuple(math.radians(a) for a in (rx, ry, rz))
    if k:
        o.scale = (k, k, k)
    return o


def corta(o, faca, modo="DIFFERENCE"):
    b = o.modifiers.new("c", "BOOLEAN")
    b.object, b.operation, b.solver = faca, modo, "EXACT"
    faca.hide_render = True
    faca.hide_viewport = True
    return o


# ---------- As peças, em pé, com z para cima e perto de 2 de altura ----------
def carimbo():
    cabo = [(0, 1.0)] + [(0.31 * math.sin(a), 0.7 + 0.3 * math.cos(a)) for a in (math.pi * k / 24 for k in range(1, 19))]
    x, z = cabo[-1]
    cabo += [(x - 0.05, z - 0.06), (0.135, z - 0.2), (0.125, z - 0.34), (0.15, z - 0.52), (0.25, z - 0.72), (0.36, z - 0.82), (0.4, z - 0.88), (0.4, z - 0.95), (0, z - 0.95)]
    base = z - 0.95
    fino = _suave(cabo, 5)
    return junta("carimbo", torno(fino, madeira(), quina=50), em(disco(0.415, 0.09, latao(), 0.02), z=base - 0.02),
                 em(disco(0.4, 0.13, madeira(), 0.02), z=base - 0.12), em(disco(0.375, 0.07, borracha(), 0.01), z=base - 0.215),
                 *[em(escrito(t, s, laca(), 0.012), 0, y, base - 0.258, 180) for t, s, y in (("2ª VIA", 0.21, 0.0),)],
                 em(torno([(0.33, 0.012), (0.345, 0.012), (0.345, -0.012), (0.33, -0.012), (0.33, 0.012)], laca()), z=base - 0.258))


def _suave(p, n):
    """Passa uma curva pelos pontos, para o torno não ter dente."""
    r = []
    for i in range(len(p) - 1):
        a, b, c, d = p[max(i - 1, 0)], p[i], p[i + 1], p[min(i + 2, len(p) - 1)]
        for k in range(n):
            t = k / n
            r.append(tuple(0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t**3) for j in (0, 1)))
    return [(max(x, 0), y) for x, y in r] + [p[-1]]


def disco_do_telefone(r=0.44):
    """O disco furado, com os números embaixo."""
    fundo = em(disco(r * 1.1, 0.05, louca(), 0.015), z=0)
    roda = disco(r, 0.045, cromo(), 0.015)
    furos = bmesh.new()
    pe = []
    for k in range(10):
        a = math.radians(62 + k * 29)
        x, y = r * 0.72 * math.cos(a), r * 0.72 * math.sin(a)
        bmesh.ops.create_cone(furos, cap_ends=True, segments=48, radius1=r * 0.142, radius2=r * 0.142, depth=0.3, matrix=Matrix.Translation((x, y, 0)))
        pe.append(em(escrito(str((k + 1) % 10), r * 0.17, preto(), 0.002), x, y, 0.028))
    me = D.meshes.new("furos")
    furos.to_mesh(me)
    furos.free()
    faca = _obj("furos", me, None, False)
    corta(roda, faca)
    chanfro(roda, 0.006, 2)
    em(roda, z=0.07)
    faca.parent = roda
    centro = em(disco(r * 0.42, 0.03, papel(), 0.01), z=0.1)
    trava = em(bloco(r * 0.09, r * 0.34, 0.02, cromo(), 0.008), r * 0.93 * math.cos(math.radians(-22)), r * 0.93 * math.sin(math.radians(-22)), 0.1, rz=60)
    return junta("disco", fundo, roda, centro, trava, *pe)


def telefone():
    m = laca()
    bm = bmesh.new()
    v = []
    # Seção de lado, de trás para a frente: base larga, frente inclinada e o berço em cima.
    lado = [(-0.62, -0.62), (0.66, -0.62), (0.7, -0.5), (0.3, 0.2), (0.12, 0.3), (-0.4, 0.3), (-0.56, 0.16), (-0.66, -0.5)]
    for x, k in ((-0.72, 1), (0.72, 1)):
        v.append([bm.verts.new((x * (1 if z < 0 else 0.72), -y, z)) for y, z in lado])
    bm.faces.new(v[0]); bm.faces.new(v[1][::-1])
    n = len(lado)
    for i in range(n):
        bm.faces.new((v[0][i], v[1][i], v[1][(i + 1) % n], v[0][(i + 1) % n]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = D.meshes.new("corpo"); bm.to_mesh(me); bm.free()
    corpo = chanfro(_obj("corpo", me, m), 0.09, 6)
    d = em(disco_do_telefone(0.38), 0, -0.525, -0.13, 60.3)
    fone = junta("fone", fio([(-0.62, 0, 0.03), (-0.5, 0, 0.13), (0, 0, 0.19), (0.5, 0, 0.13), (0.62, 0, 0.03)], 0.1, m),
                 *[em(torno(_suave([(0, 0.13), (0.12, 0.12), (0.17, 0.02), (0.24, -0.09), (0.245, -0.16), (0.2, -0.19), (0, -0.19)], 6), m), x, 0, -0.02) for x in (-0.68, 0.68)])
    em(fone, 0, 0.14, 0.52)
    garras = [em(bloco(0.1, 0.3, 0.2, m, 0.03), x, 0.14, 0.36) for x in (-0.36, 0.36)]
    pes = [em(disco(0.08, 0.06, borracha()), x, y, -0.65) for x in (-0.55, 0.55) for y in (-0.5, 0.45)]
    return junta("telefone", corpo, d, fone, *garras, *pes)


def moeda():
    r = 0.95
    borda = torno(_suave([(0.0, 0.055), (0.78, 0.055)], 2) + [(0.8, 0.055), (0.82, 0.095), (0.92, 0.095), (r, 0.075), (r, -0.075), (0.92, -0.095), (0.82, -0.095), (0.8, -0.055), (0, -0.055)], ouro(), 160)
    serra = [em(bloco(0.012, 0.014, 0.13, ouro(), 0.003, 1), r * math.cos(a), r * math.sin(a), 0, rz=math.degrees(a)) for a in (2 * math.pi * k / 90 for k in range(90))]
    f = [em(escrito("1", 0.95, ouro(), 0.03), -0.02, 0, 0.07), em(escrito("1", 0.95, ouro(), 0.03), 0.02, 0, -0.07, 180, 0, 180)]
    pontos = [em(disco(0.022, 0.03, ouro(), 0.008, 16), 0.7 * math.cos(a), 0.7 * math.sin(a), s * 0.06) for a in (2 * math.pi * k / 48 for k in range(48)) for s in (1, -1)]
    return junta("moeda", em(junta("m", borda, *serra, *f, *pontos), rx=90))


def relogio(h=10, m_=8):
    aro = torno([(0.86, 0.02), (0.88, 0.11), (0.92, 0.14), (0.97, 0.12), (1.0, 0.05), (1.0, -0.1), (0.95, -0.14), (0, -0.14), (0, -0.1), (0.86, -0.1), (0.86, 0.02)], preto(), 128)
    face = em(disco(0.87, 0.03, papel(), 0.004), z=0.0)
    p = []
    for k in range(60):
        a, g = math.radians(k * 6), k % 5 == 0
        p.append(em(bloco(0.03 if g else 0.01, 0.12 if g else 0.05, 0.006, preto(), 0.002, 1), 0.77 * math.sin(a), 0.77 * math.cos(a), 0.018, rz=-k * 6))
    hora = em(junta("h", em(bloco(0.05, 0.5, 0.012, preto(), 0.005), 0, 0.19, 0)), z=0.035, rz=-(h * 30 + m_ / 2))
    minuto = em(junta("mi", em(bloco(0.034, 0.74, 0.012, preto(), 0.005), 0, 0.28, 0)), z=0.052, rz=-m_ * 6)
    seg = em(junta("s", em(bloco(0.013, 0.86, 0.01, laca(), 0.003), 0, 0.27, 0), disco(0.05, 0.03, laca())), z=0.07)
    e = junta("relogio", em(junta("r", aro, face, *p, hora, minuto, seg), rx=90))
    e["segundo"], e["minuto"] = seg.name, minuto.name
    return e


def xicara():
    fora = [(0, -0.42), (0.26, -0.42), (0.28, -0.38), (0.3, -0.34), (0.46, -0.1), (0.57, 0.16), (0.6, 0.38), (0.6, 0.41), (0.575, 0.41), (0.56, 0.38), (0.53, 0.16), (0.42, -0.08), (0.25, -0.3), (0, -0.32)]
    x = torno(_suave(fora, 5), louca(), 128, quina=60)
    c = em(torno([(0, 0.24), (0.52, 0.24), (0.54, 0.247), (0.545, 0.235), (0, 0.2)], cafe(), 96), z=0)
    alca = fio([(0.55, 0, 0.27), (0.78, 0, 0.27), (0.86, 0, 0.08), (0.74, 0, -0.1), (0.46, 0, -0.14)], 0.05, louca())
    pires = torno(_suave([(0, -0.46), (0.3, -0.46), (0.34, -0.45), (0.7, -0.4), (0.96, -0.31), (0.985, -0.32), (0.95, -0.37), (0.6, -0.48), (0.4, -0.52), (0, -0.52)], 5), louca(), 128, quina=60)
    return junta("xicara", x, c, alca, pires)


def sineta():
    cupula = torno(_suave([(0, 0.32), (0.2, 0.3), (0.45, 0.2), (0.64, 0.02), (0.74, -0.2), (0.78, -0.27), (0.78, -0.3), (0.74, -0.3), (0.7, -0.22), (0.6, 0.0), (0.42, 0.16), (0, 0.27)], 7), cromo(), 128, quina=70)
    base = torno(_suave([(0, -0.36), (0.7, -0.36), (0.8, -0.38), (0.88, -0.44), (0.9, -0.5), (0.86, -0.52), (0, -0.52)], 5), preto(), 128, quina=60)
    bot = em(torno(_suave([(0, 0.2), (0.05, 0.195), (0.09, 0.16), (0.09, 0.12), (0.035, 0.08), (0.03, 0), (0, 0)], 5), latao(), 48, quina=60), z=0.3)
    e = junta("sineta", cupula, base, bot)
    e["botao"] = bot.name
    return e


def estetoscopio():
    campanula = junta("camp", torno(_suave([(0, 0.05), (0.3, 0.05), (0.33, 0.045)], 3) + [(0.34, 0.06), (0.37, 0.06), (0.38, 0.03), (0.36, -0.04), (0.2, -0.1), (0.11, -0.16), (0.12, -0.26), (0.2, -0.32), (0.21, -0.36), (0, -0.36)], cromo(), 96, quina=40),
                      em(disco(0.31, 0.02, louca(), 0.005), z=0.05))
    em(campanula, 0, -0.03, -0.72, 90)
    tubo = [(0, 0.12, -0.52), (0, 0.12, -0.2), (-0.02, 0.1, 0.05), (0, 0.08, 0.22)]
    p = [fio(tubo, 0.045, preto()), em(torno([(0.05, 0.2), (0.06, 0.0), (0.05, -0.2)], cromo(), 32), 0, 0.12, -0.45)]
    for s in (-1, 1):
        p.append(fio([(0, 0.08, 0.2), (s * 0.16, 0.06, 0.36), (s * 0.34, 0.03, 0.56)], 0.04, preto()))
        p.append(fio([(s * 0.33, 0.03, 0.54), (s * 0.4, 0, 0.76), (s * 0.3, -0.05, 0.98), (s * 0.2, -0.1, 1.06)], 0.022, cromo()))
        p.append(em(torno(_suave([(0, 0.06), (0.04, 0.05), (0.055, 0), (0.04, -0.05), (0, -0.06)], 5), borracha(), 32), s * 0.17, -0.12, 1.08, 0, 60 * s))
    return junta("estetoscopio", campanula, *p)


def folhinha():
    """Folhinha de parede, com o dia da história."""
    pilha = [em(bloco(1.3, 0.012, 1.5, papel(), 0.003, 1), (i % 3 - 1) * 0.006, 0.02 * i, -0.14, rz=(i % 3 - 1) * 0.35) for i in range(7)]
    topo = em(bloco(1.36, 0.19, 0.36, laca(), 0.03), 0, 0.055, 0.72)
    aros = [em(torno([(0.07, 0.015), (0.085, 0), (0.07, -0.015), (0.055, 0), (0.07, 0.015)], cromo(), 32), x, 0.05, 0.92, 0, 90) for x in (-0.38, 0.38)]
    n = [em(escrito("22", 0.86, preto(), 0.003), 0, -0.012, -0.12, 90), em(escrito("terça", 0.17, preto(), 0.002), 0, -0.012, -0.62, 90), em(escrito("DEZEMBRO", 0.15, preto(), 0.004), 0, -0.044, 0.71, 90)]
    return junta("folhinha", *pilha, topo, *aros, *n)


def prancheta():
    tab = em(bloco(1.36, 0.05, 1.85, madeira(), 0.03), 0, 0.03, -0.08)
    fl = [em(bloco(1.18, 0.008, 1.6, papel(), 0.002, 1), 0.01 * i, -0.004 - 0.009 * i, -0.13, ry=0.6 * i) for i in range(3)]
    li = [em(bloco((0.9, 0.96, 0.7, 0.92, 0.5, 0.88, 0.6)[i], 0.002, 0.026, mat("cinza", (0.25, 0.25, 0.26)), 0.001, 1), -(1.0 - (0.9, 0.96, 0.7, 0.92, 0.5, 0.88, 0.6)[i]) / 2, -0.029, 0.32 - 0.16 * i) for i in range(7)]
    pr = [em(bloco(0.62, 0.05, 0.16, cromo(), 0.02), 0, -0.04, 0.78), em(fio([(-0.25, 0, 0), (-0.2, 0, 0.13), (0, 0, 0.19), (0.2, 0, 0.13), (0.25, 0, 0)], 0.022, cromo()), 0, -0.05, 0.84), em(torno([(0.045, 0.27), (0.045, -0.27)], cromo(), 32), 0, -0.06, 0.8, 0, 90)]
    return junta("prancheta", tab, *fl, *li, *pr)


def caneta():
    c = [torno([(0, -1.02), (0.012, -1.0), (0.03, -0.9), (0.075, -0.68), (0.08, -0.66)], cromo(), 48), torno([(0.082, -0.66), (0.09, -0.6), (0.095, 0.1), (0.094, 0.12)], laca(), 48),
         torno([(0.1, 0.12), (0.1, 0.17)], cromo(), 48), torno([(0.095, 0.17), (0.09, 0.8), (0.08, 0.86), (0, 0.86)], laca(), 48), em(disco(0.045, 0.16, cromo()), z=0.92), em(bloco(0.045, 0.022, 0.6, cromo(), 0.01), 0, -0.125, 0.52), em(bloco(0.045, 0.06, 0.05, cromo(), 0.01), 0, -0.1, 0.8)]
    return junta("caneta", em(junta("c", *c), ry=24))


def capsula():
    n = 14
    a = [(0.3 * math.sin(math.pi / 2 * k / n), 0.42 + 0.3 * math.cos(math.pi / 2 * k / n)) for k in range(n + 1)]
    c1 = torno(a + [(0.3, -0.06), (0.29, -0.065), (0, -0.065)], laca(), 96, quina=50)
    c2 = torno([(0, 0), (0.285, 0)] + [(x * 0.95, -z) for x, z in reversed(a)], louca(), 96, quina=50)
    return junta("capsula", em(junta("cc", c1, c2), ry=38))


def bobina():
    """Rolo de papel de recibo, com a ponta solta."""
    r = torno([(0.2, 0.35), (0.6, 0.35), (0.61, 0.34), (0.61, -0.34), (0.6, -0.35), (0.2, -0.35), (0.2, 0.35)], papel(), 96)
    miolo = torno([(0.2, 0.355), (0.17, 0.355), (0.17, -0.355), (0.2, -0.355)], mat("kraft", (0.36, 0.22, 0.12), 0, 0.7), 64)
    voltas = [torno([(0.2 + 0.05 * k, 0.3505), (0.204 + 0.05 * k, 0.3505)], mat("cinza", (0.25, 0.25, 0.26)), 96) for k in range(1, 8)]
    bm = bmesh.new()
    pts = [(-0.615, 0.0), (-0.62, -0.25), (-0.6, -0.55), (-0.5, -0.8), (-0.34, -0.97), (-0.2, -1.0)]
    pts = [(-x, z) for x, z in _suave([(-x, z) for x, z in pts], 6)]
    ant = None
    for x, z in pts:
        par = (bm.verts.new((x, -0.34, z)), bm.verts.new((x, 0.34, z)))
        if ant:
            bm.faces.new((*ant, par[1], par[0]))
        ant = par
    me = D.meshes.new("ponta"); bm.to_mesh(me); bm.free()
    pt = _obj("ponta", me, papel(), quina=80)
    s = pt.modifiers.new("s", "SOLIDIFY"); s.thickness = 0.008
    li = [em(bloco(0.004, w, 0.02, mat("cinza", (0.25, 0.25, 0.26)), 0.001, 1), -0.632, 0, z) for w, z in ((0.5, -0.14), (0.42, -0.22), (0.5, -0.3))]
    return em(junta("bobina", em(junta("b", r, miolo, *voltas), rx=90), pt, *li), z=0.2)


PECAS = {f.__name__: f for f in (carimbo, telefone, moeda, relogio, xicara, sineta, estetoscopio, folhinha, prancheta, caneta, capsula, bobina)}


def _arco(cx, cy, r, a0, a1, n):
    return [(cx + r * math.cos(a0 + (a1 - a0) * k / n), cy + r * math.sin(a0 + (a1 - a0) * k / n)) for k in range(n + 1)]


def _bez(p0, p1, p2, p3, n):
    return [tuple((1 - t) ** 3 * p0[j] + 3 * (1 - t) ** 2 * t * p1[j] + 3 * (1 - t) * t * t * p2[j] + t**3 * p3[j] for j in (0, 1)) for t in (k / n for k in range(n + 1))]


def gota(material=None, funda=0.72):
    """A gota da marca em volume, com o canal que a corta em duas. Mesmos números de web/public/gota.svg.
    Fica de frente para -y, já inclinada como na marca. Devolve o conjunto e as duas metades."""
    k = 1 / 17
    p = [((x - 24) * k, -(y - 26) * k) for x, y in _bez((24, 2), (24, 2), (41, 17.5), (41, 29.5), 28)][:-1] + [((x - 24) * k, -(y - 26) * k) for x, y in _arco(24, 29.5, 17, 0, math.pi / 2, 24)]
    p[0], p[-1] = (0, p[0][1]), (0, p[-1][1])
    m = material or ambar()
    s = [(24, -3), *_bez((24, 0), (24, 11), (14.5, 14), (16, 22.5), 16), *_bez((16, 22.5), (17.5, 31), (31, 29), (31.5, 37), 16)[1:], *_bez((31.5, 37), (31.8, 41.5), (28, 45), (25, 48), 12)[1:], (22, 51)]
    s = [((x - 24) * k, -(y - 26) * k) for x, y in s]
    larg = 2.0 * k
    lados = [[], []]
    for i, (x, z) in enumerate(s):
        a, b = s[max(i - 1, 0)], s[min(i + 1, len(s) - 1)]
        dx, dz = b[0] - a[0], b[1] - a[1]
        q = math.hypot(dx, dz)
        lados[0].append((x + dz / q * larg, z - dx / q * larg)); lados[1].append((x - dz / q * larg, z + dx / q * larg))
    metades = []
    for i, fora in ((0, -6), (1, 6)):
        corpo = torno(p, m, 128, f"gota{i}", quina=60)
        corpo.scale.y = funda
        bm = bmesh.new()
        cont = lados[i] + [(-3 if i == 0 else 3, -3), (-3 if i == 0 else 3, 3)]
        f = bm.faces.new([bm.verts.new((x, -2, z)) for x, z in cont])
        v = bmesh.ops.extrude_face_region(bm, geom=[f])["geom"]
        bmesh.ops.translate(bm, vec=(0, 4, 0), verts=[g for g in v if isinstance(g, bmesh.types.BMVert)])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        me = D.meshes.new("faca"); bm.to_mesh(me); bm.free()
        faca = _obj("faca", me, None, False)
        corta(corpo, faca, "INTERSECT")
        # A conta fica pronta na malha: a faca não precisa andar junto.
        bpy.context.view_layer.update()
        dg = bpy.context.evaluated_depsgraph_get()
        nova = D.meshes.new_from_object(corpo.evaluated_get(dg))
        nova.transform(Matrix.Diagonal((1, funda, 1, 1)))
        D.objects.remove(corpo); D.objects.remove(faca)
        o = _obj(f"metade{i}", nova, None, quina=40)
        if not nova.materials:
            nova.materials.append(m)
        metades.append(chanfro(o, 0.03, 4))
    e = junta("gota", *metades)
    e.rotation_euler.y = math.radians(42)
    return e, metades


# ---------- Luz e câmera ----------
def luz(x, y, z, larg, alt, forca, para=(0, 0, 0), cor=(1, 1, 1), some=True):
    a = D.lights.new("luz", "AREA")
    a.shape, a.size, a.size_y, a.energy, a.color = "RECTANGLE", larg, alt, forca, cor
    o = D.objects.new("luz", a)
    bpy.context.collection.objects.link(o)
    o.location = (x, y, z)
    o.rotation_euler = (Vector(para) - o.location).to_track_quat("-Z", "Y").to_euler()
    o.visible_camera = not some
    return o


def fundo_da_gota(forca=1.0):
    """O que se vê através da gota: um clarão atrás dela, que só o vidro enxerga. As luzes de estúdio ficam só no reflexo."""
    for o in D.objects:
        if o.type == "LIGHT":
            o.visible_transmission = False
    m = D.materials.new("clarao")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    n.remove(n["Principled BSDF"])
    co, gr, ra, e = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeTexGradient"), n.new("ShaderNodeValToRGB"), n.new("ShaderNodeEmission")
    gr.gradient_type = "SPHERICAL"
    ra.color_ramp.elements[0].color, ra.color_ramp.elements[1].color = (0.05, 0.03, 0.015, 1), (1, 0.93, 0.8, 1)
    ra.color_ramp.elements[1].position = 0.75
    e.inputs["Strength"].default_value = forca
    l.new(co.outputs["Object"], gr.inputs[0]); l.new(gr.outputs[0], ra.inputs[0]); l.new(ra.outputs[0], e.inputs[0]); l.new(e.outputs[0], n["Material Output"].inputs["Surface"])
    o = em(placa(2, 2, 0.001, 0.01, m, w=0.0001), 0.3, 4.5, 0.5, 90, k=4.2)
    o.visible_camera = o.visible_glossy = o.visible_diffuse = o.visible_shadow = False
    return o


def camera(x, y, z, para=(0, 0, 0), mm=85, foco=None, f=2.8):
    c = D.cameras.new("cam")
    c.lens = mm
    o = D.objects.new("cam", c)
    bpy.context.collection.objects.link(o)
    mira(o, (x, y, z), para)
    if foco is not None:
        c.dof.use_dof, c.dof.aperture_fstop, c.dof.focus_distance = True, f, foco
    bpy.context.scene.camera = o
    return o


def mira(o, de, para):
    o.location = de
    o.rotation_euler = (Vector(para) - Vector(de)).to_track_quat("-Z", "Y").to_euler()


def estudio(k=1.0):
    """Luz de produto: caixa grande em cima, dois recortes atrás, um sopro na frente."""
    return [luz(-1.5, -2.2, 4.6, 3.6, 2.4, 230 * k), luz(-4.4, 1.4, 0.8, 0.8, 4.2, 190 * k), luz(4.4, 1.0, 0.6, 0.7, 4.2, 240 * k), luz(2.6, -5.5, 0.4, 2.2, 3.2, 60 * k)]


def tira(arq, larg, alt, amostras, alfa=False, pct=100):
    c = bpy.context.scene
    c.render.resolution_x, c.render.resolution_y, c.render.resolution_percentage = larg, alt, pct
    c.cycles.samples = amostras
    c.render.film_transparent = alfa
    c.render.image_settings.file_format = "PNG"
    c.render.image_settings.color_mode = "RGBA" if alfa else "RGB"
    c.render.filepath = str(arq)
    bpy.ops.render.render(write_still=True)
