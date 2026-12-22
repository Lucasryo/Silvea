"""As cenas do filme em 3D. Cada cena é uma função do tempo, como o resto do filme: dá para refazer um quadro só.
  python cena3d.py CENA PASTA [de] [até] [passo] [altura] [amostras]      tempos em quadros de 1/30 s"""
import json
import math
import random
import sys
import time
from pathlib import Path

import pecas3d as P
from pecas3d import em, junta
import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

AQUI, FPS = Path(__file__).parent, 30
trecho = lambda t, a, b: min(1, max(0, (t - a) / (b - a)))
entre = lambda a, b, p: a + (b - a) * p
macia = lambda x: x * x * (3 - 2 * x)


def curva(x):
    """A curva da casa: sai rápido, assenta devagar."""
    if x <= 0 or x >= 1:
        return min(1, max(0, x))
    f = lambda a, b, t: 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t**3
    a, b = 0, 1
    for _ in range(22):
        m = (a + b) / 2
        a, b = (m, b) if f(0.22, 0.36, m) < x else (a, m)
    return f(1, 1, a)


def ambiente(alto=0.55, meio=0.16, baixo=0.012):
    """O que o metal reflete: um céu de estúdio que a câmera não vê."""
    n = bpy.context.scene.world.node_tree
    N, L = n.nodes, n.links
    bg = N["Background"]
    co, sp, ra, lp, mi = N.new("ShaderNodeTexCoord"), N.new("ShaderNodeSeparateXYZ"), N.new("ShaderNodeValToRGB"), N.new("ShaderNodeLightPath"), N.new("ShaderNodeMix")
    mr = N.new("ShaderNodeMapRange")
    mr.inputs["From Min"].default_value = -1
    e = ra.color_ramp.elements
    e[0].position, e[0].color = 0.0, (baixo,) * 3 + (1,)
    e[1].position, e[1].color = 1.0, (alto * 0.4,) * 3 + (1,)
    for p, v in ((0.46, baixo), (0.52, meio), (0.7, alto * 0.12), (0.84, alto)):
        q = e.new(p)
        q.color = (v, v * 0.985, v * 0.96, 1)
    mi.data_type = "RGBA"
    L.new(co.outputs["Generated"], sp.inputs[0]); L.new(sp.outputs[2], mr.inputs[0]); L.new(mr.outputs[0], ra.inputs[0])
    L.new(lp.outputs["Is Camera Ray"], mi.inputs[0]); L.new(ra.outputs[0], mi.inputs[6]); mi.inputs[7].default_value = (0, 0, 0, 1)
    L.new(mi.outputs[2], bg.inputs[0])


def modelo(arq):
    """Lê o modelo compactado do produto (mesma conta de web/src/corpo/malha.ts), já com z para cima e a frente em -y."""
    b = np.frombuffer(Path(arq).read_bytes(), np.uint8)
    n = int(b[0]) | int(b[1]) << 8 | int(b[2]) << 16
    r, j = {}, 4 + n
    for nome, nv, nf, lo, lado, *x in json.loads(bytes(b[4 : 4 + n])):
        v = np.zeros((nv, 3))
        for k in range(3):
            p = j + k * nv * 2
            z = b[p : p + nv].astype(np.int64) | b[p + nv : p + 2 * nv].astype(np.int64) << 8
            v[:, k] = lo[k] + np.cumsum((z >> 1) ^ -(z & 1)) / 16383 * lado
        p, m = j + nv * 7, nf * 3
        d = b[p : p + m].astype(np.int64) | b[p + m : p + 2 * m].astype(np.int64) << 8 | b[p + 2 * m : p + 3 * m].astype(np.int64) << 16
        i, topo = np.zeros(m, np.int64), -1
        for q, w in enumerate(d.tolist()):
            a = topo + 1 - w
            i[q] = a
            topo = max(topo, a)
        r[nome] = (np.c_[v[:, 0], -v[:, 2], v[:, 1]], i.reshape(-1, 3))
        j += nv * 7 + nf * 9
    return r


def malha(nome, v, f, m, espelha=False):
    if espelha:
        v, f = v * [-1, 1, 1], f[:, ::-1]
    me = bpy.data.meshes.new(nome)
    me.from_pydata(v.tolist(), [], f.tolist())
    me.validate()
    o = P._obj(nome, me, m, quina=70)
    return o


def so(ativo, todos):
    for e in todos:
        for o in [e, *e.children_recursive]:
            if not o.get("faca"):
                o.hide_render = e is not ativo


def marca_facas():
    for o in bpy.data.objects:
        if o.name.startswith(("furos", "faca")):
            o["faca"] = 1
            o.hide_render = True


def assa():
    """Resolve chanfro, corte, letra e fio de uma vez: o que se mexe depois é só lugar."""
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    for o in [o for o in bpy.data.objects if o.type in ("CURVE", "FONT") or (o.type == "MESH" and o.modifiers)]:
        if o.get("faca"):
            continue
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
        if o.type == "MESH":
            o.modifiers.clear()
            o.data = me
        else:
            n = bpy.data.objects.new(o.name + "m", me)
            bpy.context.collection.objects.link(n)
            n.parent, n.matrix_parent_inverse = o.parent, o.matrix_parent_inverse
            n.location, n.rotation_euler, n.scale = o.location, o.rotation_euler, o.scale
            bpy.data.objects.remove(o)
    for o in [o for o in bpy.data.objects if o.get("faca")]:
        bpy.data.objects.remove(o)


# ---------- 1. O mesmo círculo, oito coisas ----------
CORTES = [(0, "relogio"), (2.4, "telefone"), (3.6, "estetoscopio"), (4.8, "sineta"), (5.4, "carimbo"), (6.0, "bobina"), (6.6, "moeda"), (7.2, "xicara")]


def circulo():
    P.estudio(1.0)
    P.luz(0.6, -7, 3.2, 3, 3, 120); P.luz(-0.8, -4, -4.6, 3, 1.4, 90)
    cam = P.camera(0, -8, 0, mm=100)
    peca = {n: P.PECAS[n]() for _, n in CORTES}
    pose = {"relogio": (0.5, 0, (0, 0, 0)), "telefone": (1.18, 29.7, (0, -0.525, -0.13)), "estetoscopio": (1.3, 0, (0, -0.08, -0.72)), "sineta": (0.56, 90, (0, 0, 0)),
            "carimbo": (1.28, -90, (0, 0, 0)), "bobina": (0.82, 0, (0, 0, 0.2)), "moeda": (0.53, 0, (0, 0, 0)), "xicara": (0.52, 90, (0, 0, 0))}
    e = {}
    for n, (k, rx, c) in pose.items():
        o = peca[n]
        fora = junta("q" + n, o)
        # Traz o círculo da peça para o centro, virado para a câmera.
        o.location = Vector(o.location) if n == "bobina" else (0, 0, 0)
        R = Matrix.Rotation(math.radians(rx), 4, "X")
        dentro = junta("d" + n)
        o.parent = dentro
        dentro.parent = fora
        o.matrix_parent_inverse = Matrix()
        dentro.matrix_local = R @ Matrix.Translation(-Vector(c))
        fora.scale = (k,) * 3
        e[n] = fora
    achar = lambda o, ini: next(c for c in o.children_recursive if c.name.startswith(ini))
    marca_facas()
    seg, minu = bpy.data.objects[peca["relogio"]["segundo"]], bpy.data.objects[peca["relogio"]["minuto"]]
    disc = achar(peca["telefone"], "disco")
    roda = max((c for c in disc.children if c.type == "MESH" and c.modifiers), key=lambda c: len(c.modifiers))
    rolo = achar(peca["bobina"], "b")
    bot = bpy.data.objects[peca["sineta"]["botao"]]
    bz = bot.location.z

    def quadro(t):
        i = max(k for k, (em_, _) in enumerate(CORTES) if t >= em_ - 1e-6)
        ini, n = CORTES[i]
        fim = CORTES[i + 1][0] if i + 1 < len(CORTES) else 8.4
        d, p = t - ini, (t - ini) / (fim - ini)
        so(e[n], e.values())
        o = e[n]
        k = pose[n][0] * (1 + 0.1 * (1 - curva(trecho(d, 0, 0.5)))) * (1 + 0.035 * p)
        o.scale = (k,) * 3
        o.rotation_euler = (math.radians(5 * (1 - p)), 0, math.radians((-1) ** i * entre(16, 2, curva(min(1, d / 0.8)))))
        P.mira(cam, (0, -8, 0), (0, 0, 0))
        if n == "relogio":
            passo = int(d / 0.6)
            seg.rotation_euler.z = -math.radians(6 * (passo - 1 + curva(trecho(d - passo * 0.6, 0, 0.16)) * 1.0) + 180)
            minu.rotation_euler.z = -math.radians(48 + 6 * d / 2.4)
        if n == "telefone":
            vai, volta = macia(trecho(d, 0.1, 0.55)), macia(trecho(d, 0.62, 1.2))
            roda.rotation_euler.z = -math.radians(150) * vai * (1 - volta)
        if n == "bobina":
            rolo.rotation_euler.y = d * 2.2
        if n == "moeda":
            o.rotation_euler.z += math.radians(entre(60, 0, curva(trecho(d, 0, 0.55))))
        if n == "sineta":
            bot.location.z = bz - 0.09 * math.sin(math.pi * trecho(d, 0.02, 0.2))
        if n == "xicara":
            o.rotation_euler.y = math.radians(entre(30, 8, curva(trecho(d, 0, 1.2))))

    return quadro


# ---------- 2. Tudo cabe numa gota ----------
def junto():
    P.estudio(1.0)
    P.luz(0, -7, 3, 3, 3, 90)
    P.luz(0.4, 4.2, -0.4, 3.2, 1.6, 170, cor=(1, 0.86, 0.6))
    P.camera(0, -8, 0, mm=70, foco=8, f=0.9)
    lugar = {"telefone": (-1.35, 0.4, 0.47, 0.3), "carimbo": (-0.52, 1.3, 0.72, 0.25), "folhinha": (0.55, 0.2, 0.68, 0.25), "moeda": (1.42, -0.9, 0.62, 0.2), "relogio": (1.5, 0.8, -0.22, 0.3), "prancheta": (0.72, 0.5, -0.68, 0.27),
             "xicara": (-0.25, -0.6, -0.74, 0.24), "bobina": (-1.15, 0.9, -0.66, 0.27), "estetoscopio": (-1.75, -0.4, -0.18, 0.3), "sineta": (0.98, 1.6, 0.16, 0.24), "caneta": (-0.9, -1.8, 0.02, 0.2), "capsula": (0.18, 2.2, 1.0, 0.24)}
    e = {n: P.PECAS[n]() for n in lugar}
    P.fundo_da_gota(1.5)
    ordem = ["capsula", "xicara", "carimbo", "caneta", "folhinha", "sineta", "prancheta", "bobina", "moeda", "telefone", "relogio", "estetoscopio"]
    marca_facas()
    g, _ = P.gota()
    base = g.rotation_euler.y
    rnd = random.Random(4)
    gira = {n: (rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(-0.9, 0.9)) for n in lugar}
    gira["moeda"] = (-0.9, 0.7, 0.3)
    ini = {n: 1.2 + 0.095 * i for i, n in enumerate(ordem)}

    def quadro(t):
        cheia = 0.0
        for n, (x, y, z, k) in lugar.items():
            chega = curva(trecho(t, 0.02 * ordem.index(n), 0.02 * ordem.index(n) + 0.7))
            q = trecho(t, ini[n], ini[n] + 0.72)
            p = q**2.4
            r, a = math.hypot(x, z) * (1 + 0.5 * (1 - chega)), math.atan2(z, x) + 0.07 * t + 2.3 * p
            r *= 1 - p
            o = e[n]
            o.location = (r * math.cos(a), y * (1 - p), r * math.sin(a))
            o.scale = (k * chega * (1 - 0.82 * p),) * 3
            gx, gy, gz = gira[n]
            u = t * 0.5 + 5 * p
            o.rotation_euler = (0.18 * gx + gx * u * 0.7, 0.16 * gy + gy * u * 0.5, 0.45 * gz + gz * u)
            for c in [o, *o.children_recursive]:
                if not c.get("faca"):
                    c.hide_render = q >= 1
            cheia += curva(trecho(t, ini[n] + 0.62, ini[n] + 1.0)) / len(lugar)
        s = 0.42 * cheia ** (1 / 2.2)
        # A cada coisa que entra, a gota treme como água.
        w = sum(math.sin((t - v - 0.66) * 24) * math.exp(-(t - v - 0.66) * 5) for v in ini.values() if t > v + 0.66) * 0.045
        g.scale = (s * (1 + w), s * (1 + w), s * (1 - w))
        g.rotation_euler = (0, base, 0)
        g.rotation_euler.z = math.radians(-26 + 14 * t)
        g.location = (0, 0, 0)
        for c in g.children:
            c.hide_render = s < 0.01

    return quadro


# ---------- 3. O corpo ----------
def corpo():
    casca = bpy.data.materials.new("casca")
    casca.use_nodes = True
    N, L = casca.node_tree.nodes, casca.node_tree.links
    N.remove(N["Principled BSDF"])
    lw, ra, tr, gl, mi = N.new("ShaderNodeLayerWeight"), N.new("ShaderNodeValToRGB"), N.new("ShaderNodeBsdfTransparent"), N.new("ShaderNodeBsdfGlossy"), N.new("ShaderNodeMixShader")
    lw.inputs[0].default_value = 0.32
    ra.color_ramp.elements[0].position, ra.color_ramp.elements[0].color = 0.16, (0.015, 0.015, 0.015, 1)
    ra.color_ramp.elements[1].position, ra.color_ramp.elements[1].color = 0.95, (0.85, 0.85, 0.85, 1)
    gl.inputs["Roughness"].default_value = 0.28
    gl.inputs["Color"].default_value = (0.95, 0.93, 0.9, 1)
    L.new(lw.outputs["Facing"], ra.inputs[0]); L.new(ra.outputs[0], mi.inputs[0]); L.new(tr.outputs[0], mi.inputs[1]); L.new(gl.outputs[0], mi.inputs[2]); L.new(mi.outputs[0], N["Material Output"].inputs["Surface"])
    osso = P.mat("osso", (0.62, 0.56, 0.47), 0, 0.48)
    dir_ = P.RAIZ / "web/src/corpo/modelo"
    v, f = modelo(dir_ / "pele.bin")["pele"]
    malha("pele", v, f, casca)
    v, f = next(iter(modelo(dir_ / "ossos.bin").values()))
    malha("ossos", v, f, osso)
    alt = v[:, 2].max()
    # O ombro direito do paciente, à esquerda de quem olha.
    alvo = Vector((-0.163, -0.055, alt - 0.325))
    b = P.brilho("dor", (1.0, 0.42, 0.02), 1.6)
    dor = em(P.torno(P._suave([(0, 0.02), (0.012, 0.016), (0.02, 0), (0.012, -0.016), (0, -0.02)], 6), b, 32), *alvo)
    pt = bpy.data.objects.new("pt", bpy.data.lights.new("pt", "POINT"))
    pt.data.color, pt.data.shadow_soft_size = (1, 0.46, 0.06), 0.03
    pt.location = alvo + Vector((0, -0.06, 0))
    bpy.context.collection.objects.link(pt)
    aneis = []
    for k in range(3):
        a = P.torno([(0.985, 0), (1, 0.012), (1.015, 0), (1, -0.012), (0.985, 0)], P.brilho("anel", (1, 0.42, 0.02), 1.3), 96)
        a.location = alvo
        aneis.append(a)
    c = Vector((0, 0, alt - 0.36))
    P.luz(-2.2, 1.6, alt + 0.4, 0.5, 2.4, 85, c); P.luz(2.2, 1.4, alt + 0.1, 0.5, 2.4, 95, c); P.luz(0.5, -2.6, alt + 1.2, 1.4, 1.0, 26, c)
    cam = P.camera(0, -4, alt, mm=70)

    def quadro(t):
        p = macia(trecho(t, 0, 4.8))
        a = math.radians(entre(46, -20, p))
        r = entre(3.5, 1.75, macia(trecho(t, 0.5, 4.0)))
        q = macia(trecho(t, 0.9, 3.6))
        m = Vector((0, 0, alt - 0.42)).lerp(alvo + Vector((0.12, 0, 0.0)), q)
        P.mira(cam, (m.x + r * math.sin(a), m.y - r * math.cos(a), m.z + entre(0.1, 0.14, p)), m)
        nasce = curva(trecho(t, 1.8, 2.5))
        bate = 1 + 0.18 * math.exp(-(((t - 1.8) % 1.2) * 4)) if t > 1.8 else 1
        dor.scale = (max(1e-4, nasce * bate),) * 3
        dor.hide_render = nasce < 0.01
        pt.data.energy = 5.2 * nasce * bate
        for k, o in enumerate(aneis):
            u = ((t - 1.8) / 1.2 - k / 3) if t > 1.8 else -1
            f = u % 1 if u > 0 else 0
            o.hide_render = u <= 0
            o.scale = (max(1e-4, 0.03 + 0.085 * curva(f)),) * 3
            o.rotation_euler = cam.rotation_euler
            aneis[k].scale.z = 0.05 * (1 - f)

    return quadro


# ---------- 4. A boca abre como um livro ----------
def boca():
    d = modelo(P.RAIZ / "web/src/arcada/modelo/dentes.bin")
    dente = P.mat("dente", (0.83, 0.78, 0.68), 0, 0.2, Subsurface_Weight=0.12, Coat_Weight=0.6, Coat_Roughness=0.06)
    gen = P.mat("gengiva", (0.46, 0.12, 0.1), 0, 0.3, Subsurface_Weight=0.2, Coat_Weight=0.5, Coat_Roughness=0.12)
    ouro = P.mat("coroa", P.AMBAR, 0, 0.12, Coat_Weight=1.0, Emission_Color=(1, 0.45, 0.03, 1), Emission_Strength=0.0)
    cima, baixo = junta("cima"), junta("baixo")
    lo, hi = np.full(3, 9.0), np.full(3, -9.0)
    for n, (v, f) in d.items():
        num = "".join(c for c in n if c.isdigit())
        eh = len(num) == 2 and n == num
        lo, hi = np.minimum(lo, v.min(0)), np.maximum(hi, v.max(0))
        acima = num[0] == "1" if eh else n == "cima"
        for esp in (False, True):
            m = (ouro if num == "14" and not esp else dente) if eh else gen
            malha(n, v, f, m, esp).parent = cima if acima else baixo
    tam = -lo[0]
    fundo = hi[1]
    for e in (cima, baixo):
        for c in e.children:
            c.location = (0, -fundo, 0)
        e.location = (0, fundo, 0)
    k = 0.44 / tam
    tudo = junta("boca", cima, baixo)
    tudo.scale = (k,) * 3
    P.luz(-1.5, -3, 4, 3, 2, 190); P.luz(-4, 1, 0.6, 0.8, 4, 150); P.luz(4, 1, 0.6, 0.8, 4, 190); P.luz(0.5, -6, -1, 3, 2, 60)
    cam = P.camera(0, -8, 0.3, mm=90)

    def quadro(t):
        ab = curva(trecho(t, 0.25, 1.7))
        cima.rotation_euler.x = math.radians(-entre(1, 74, ab))
        baixo.rotation_euler.x = math.radians(entre(1, 74, ab))
        a = math.radians(entre(-34, 10, macia(trecho(t, 0, 2.4))))
        r = entre(5.6, 8.3, curva(trecho(t, 0.2, 2.0))) - 0.15 * t
        P.mira(cam, (r * math.sin(a), -r * math.cos(a), 0.3 * (1 - ab)), (0, 0, 0.12))
        ouro.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 0.9 * curva(trecho(t, 1.0, 1.6))

    return quadro


# ---------- 5. Papel e celular ----------
def entrega():
    folha = P.placa(1.0, 1.414, 0.006, 0.006, P.foto(AQUI / "telas/papel-receita.png", 0.95, 0.6), w=0.001)
    cel = junta("cel", P.placa(0.52, 1.06, 0.055, 0.085, P.preto(), w=0.014), em(P.placa(0.49, 1.03, 0.006, 0.072, P.foto(AQUI / "telas/cel-paciente.png", 1.0, 0.06), w=0.001), z=0.027),
                em(P.bloco(0.012, 0.12, 0.02, P.aco(), 0.004), 0.262, 0.2, 0))
    f = junta("f", em(folha, rx=90))
    c = junta("c", em(cel, rx=90))
    P.luz(-2.5, -3, 3, 2.4, 1.6, 90); P.luz(-3.4, 1.6, 0.4, 0.5, 3.4, 120); P.luz(3.4, 1.4, 0.4, 0.5, 3.4, 150)
    cam = P.camera(0, -6, 0, mm=80, foco=6, f=1.6)

    def quadro(t):
        a, b = curva(trecho(t, 0, 1.3)), curva(trecho(t, 0.95, 2.2))
        f.location = (entre(0.12, -0.2, macia(trecho(t, 0.9, 2.0))), 0.35, entre(1.9, -0.02, a) + 0.012 * math.sin(t * 2))
        f.rotation_euler = (math.radians(entre(-38, -12, a)), math.radians(entre(12, -5, a)), math.radians(entre(-40, 20, a) + 4 * t))
        c.location = (0.43, -0.45, entre(-1.7, 0.0, b) + 0.014 * math.sin(t * 2 + 1))
        c.rotation_euler = (math.radians(entre(30, 2, b)), math.radians(entre(-14, 3, b)), math.radians(entre(70, -20, b) - 4 * t))
        P.mira(cam, (0.25 * math.sin(t * 0.4), -6 + 0.14 * t, 0.1), (0, 0, 0))

    return quadro


# ---------- 6. Errou? Desfaz. ----------
def derrama():
    c = bpy.context.scene
    n = 34
    pote = P.torno([(0, 0.02), (0.4, 0.02), (0.44, 0.06), (0.44, 1.0), (0.36, 1.12), (0.36, 1.26), (0.395, 1.26), (0.395, 1.13), (0.475, 1.02), (0.475, 0.04), (0.45, 0.0), (0, 0.0)], P.vidro(), 48)
    chao = P.bloco(40, 40, 0.4, P.mat("chao", (0.006, 0.006, 0.006), 0, 0.3), 0.001, 1)
    chao.location.z = -0.2
    pote.visible_shadow = False
    aro = em(P.torno([(0.4, 0.5), (0.478, 0.5), (0.478, 0.1), (0.4, 0.1)][::-1], P.papel(), 96), z=0.2)
    nada = junta("etiqueta", aro)
    nada.parent = pote
    esc = [em(P.escrito("22/12", 0.15, P.preto(), 0.002), 0, -0.482, 0.52, 90)]
    for o in esc:
        o.parent = pote
    caps = []
    m1, m2 = P.laca(), P.louca()
    k = 14
    r, h = 0.075, 0.105
    arco = [(r * math.sin(math.pi / 2 * i / k), h + r * math.cos(math.pi / 2 * i / k)) for i in range(k + 1)]
    ma, mb = P.torno(arco + [(r, -0.012), (0, -0.012)], m1, 40, quina=50), P.torno([(0, 0), (r * 0.95, 0)] + [(x * 0.95, -z) for x, z in reversed(arco)], m2, 40, quina=50)
    bm = bmesh.new(); bm.from_mesh(ma.data)
    mb_, base = mb.data, len(ma.data.polygons)
    bm.from_mesh(mb_)
    me = bpy.data.meshes.new("cap"); bm.to_mesh(me); bm.free()
    me.materials.append(m1); me.materials.append(m2)
    for i, p in enumerate(me.polygons):
        p.material_index = int(i >= base)
        p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(50))
    bpy.data.objects.remove(ma); bpy.data.objects.remove(mb)
    rnd = random.Random(7)
    for i in range(n):
        o = bpy.data.objects.new(f"cap{i}", me)
        c.collection.objects.link(o)
        # Em camadas, já dentro do pote: assim nenhuma começa do lado de fora.
        a = (i % 5) * 1.2566 + (i // 5) * 0.6
        o.location = (0.24 * math.cos(a), 0.24 * math.sin(a), 0.14 + 0.15 * (i // 5))
        o.rotation_euler = (math.radians(90), rnd.uniform(0, 6.28), a)
        caps.append(o)
    guarda = AQUI / "quadros-3d" / "derrama.npy"
    TOMBA, FIM = 200, 200 + 90
    if not guarda.exists():
        c.frame_start, c.frame_end = 1, FIM
        c.render.fps = FPS
        bpy.ops.rigidbody.world_add()
        w = c.rigidbody_world
        w.substeps_per_frame, w.solver_iterations = 20, 30
        w.point_cache.frame_end = FIM
        for o in [pote, chao, *caps]:
            bpy.context.view_layer.objects.active = o
            for q in bpy.context.selected_objects:
                q.select_set(False)
            o.select_set(True)
            bpy.ops.rigidbody.object_add(type="ACTIVE" if o in caps else "PASSIVE")
            b = o.rigid_body
            b.collision_shape = "CAPSULE" if o in caps else ("MESH" if o is pote else "BOX")
            b.friction, b.restitution, b.use_margin, b.collision_margin = 0.35, 0.25, True, 0.004
            if o in caps:
                b.mass, b.linear_damping, b.angular_damping = 0.01, 0.12, 0.25
        pote.rigid_body.kinematic = True
        # O pote cai para a direita, apoiado na quina, e para deitado.
        for f in range(1, FIM + 1):
            q = trecho(f, TOMBA, TOMBA + 15) ** 2
            q += 0.05 * math.sin(math.pi * trecho(f, TOMBA + 15, TOMBA + 23)) * -1
            a = math.radians(90) * q
            piv = Vector((0.475, 0, 0.02))
            M = Matrix.Translation(piv) @ Matrix.Rotation(a, 4, "Y") @ Matrix.Translation(-piv)
            pote.location, pote.rotation_euler = M.to_translation(), M.to_euler()
            pote.keyframe_insert("location", frame=f); pote.keyframe_insert("rotation_euler", frame=f)
        reg = []
        for f in range(1, FIM + 1):
            c.frame_set(f)
            if f >= TOMBA - 6:
                dg = bpy.context.evaluated_depsgraph_get()
                reg.append([np.array(o.evaluated_get(dg).matrix_world) for o in [pote, *caps]])
        guarda.parent.mkdir(exist_ok=True)
        np.save(guarda, np.array(reg))
        bpy.ops.rigidbody.world_remove()
        pote.animation_data_clear()
    reg = np.load(guarda)
    P.luz(-1.5, -1.5, 5, 4, 2.6, 260, (0.8, 0, 0.3)); P.luz(-5, 2.4, 1.6, 0.8, 3.4, 210, (0.6, 0, 0.4)); P.luz(6, 2, 1.6, 0.8, 3.4, 260, (0.8, 0, 0.4)); P.luz(1, 5, 1.4, 5, 0.9, 30, (0.8, 0, 0.4))
    cam = P.camera(0.9, -8, 2.2, (0.9, 0, 0.5), 62, 8.1, 1.4)
    quem = [pote, *caps]

    def quadro(t):
        # 0 a 2,1 s derrama; para; de 2,7 a 4,2 volta tudo, freando; e fica em pé.
        ult = len(reg) - 1
        f = min(t * FPS, 63) if t < 2.7 else entre(63, 0, 1 - (1 - trecho(t, 2.7, 4.25)) ** 1.9)
        f = min(f, ult)
        i, u = int(f), f - int(f)
        for o, a, b in zip(quem, reg[i], reg[min(i + 1, ult)]):
            A, B = Matrix(a.tolist()), Matrix(b.tolist())
            la, qa, sa = A.decompose(); lb, qb, _ = B.decompose()
            o.matrix_world = Matrix.LocRotScale(la.lerp(lb, u), qa.slerp(qb, u), sa)
        p = macia(trecho(t, 0.0, 1.8)) * (1 - macia(trecho(t, 2.8, 4.4)))
        P.mira(cam, (entre(0.0, 1.35, p), -8, entre(1.5, 2.7, p)), (entre(0.0, 1.25, p), 0, entre(0.6, 0.32, p)))

    return quadro


# ---------- 7. A marca ----------
def marca():
    g, (a, b) = P.gota()
    base = g.rotation_euler.y
    P.luz(-2.2, -3, 3.6, 2.6, 1.8, 150); P.luz(-3.8, 1.6, 0.4, 0.7, 3.8, 210); P.luz(3.8, 1.4, 0.2, 0.7, 3.8, 260); P.luz(0.5, 4.2, -0.6, 3.4, 2.0, 230, cor=(1, 0.86, 0.62)); P.luz(2, -5.5, -0.6, 1.0, 2.6, 26)
    P.fundo_da_gota(1.6)
    P.camera(0, -8, 0, mm=70)
    ax = Vector((1, 0, 0))

    def quadro(t):
        j = curva(trecho(t, 0.0, 1.5))
        for o, s in ((a, -1), (b, 1)):
            o.location = ax * s * 2.4 * (1 - j)
            o.rotation_euler = (s * 1.9 * (1 - j), 0, s * 1.2 * (1 - j))
        pulo = 1 + 0.05 * math.sin((t - 1.0) * 15) * math.exp(-(t - 1.0) * 4) if t > 1.0 else 1
        g.scale = (0.62 * pulo, 0.62 * pulo, 0.62 * (2 - pulo))
        g.rotation_euler = (0, base, math.radians(entre(-70, -14, curva(trecho(t, 0, 2.2))) + 12 * macia(trecho(t, 1.6, 7.2))))

    return quadro


CENAS = {f.__name__: f for f in (circulo, junto, corpo, boca, entrega, derrama, marca)}
DURA = {"circulo": 8.4, "junto": 3.6, "corpo": 4.8, "boca": 2.4, "entrega": 2.4, "derrama": 4.8, "marca": 7.2}
FORTE = {"circulo": 20, "junto": 16, "marca": 32, "derrama": 20, "corpo": 18}
# Peça pequena serrilha na borda: a cena sai maior e o navegador reduz.
ALTO = {"junto": 1215}

if __name__ == "__main__":
    nome, pasta = sys.argv[1], Path(sys.argv[2])
    de, ate, passo, alt, am = [int(sys.argv[i]) if len(sys.argv) > i else v for i, v in ((3, 0), (4, 0), (5, 1), (6, 0), (7, 0))]
    c = P.limpa()
    ambiente(**({"meio": 0.02} if nome == "derrama" else {}))
    q = CENAS[nome]()
    marca_facas()
    assa()
    c.render.use_motion_blur, c.render.motion_blur_shutter = nome != "corpo" and "SEMBORRAO" not in __import__("os").environ, 0.5
    c.render.threads_mode, c.render.threads = "FIXED", int(__import__("os").environ.get("FIOS", "4"))
    pasta.mkdir(parents=True, exist_ok=True)
    c.render.fps = FPS
    ate = ate or round(DURA[nome] * FPS)
    alt = alt or ALTO.get(nome, 810)
    for f in range(de, ate, passo):
        arq = pasta / f"{nome}-{f:04d}.png"
        if arq.exists():
            continue
        t0 = time.time()
        # O borrão precisa do lugar de antes e depois: grava a pose em três quadros vizinhos.
        if c.render.use_motion_blur:
            for o in bpy.data.objects:
                if o.animation_data:
                    o.animation_data_clear()
            for k in (-1, 1, 0):
                q(max(0, (f + k) / FPS))
                for o in bpy.data.objects:
                    if o.type in ("MESH", "EMPTY", "CURVE", "FONT", "CAMERA"):
                        for p in ("location", "rotation_euler", "scale"):
                            o.keyframe_insert(p, frame=f + 10 + k)
            c.frame_set(f + 10)
        else:
            q(f / FPS)
        P.tira(arq, round(alt * 16 / 9), alt, am or FORTE.get(nome, 24))
        print(nome, f, round(time.time() - t0, 1), flush=True)
