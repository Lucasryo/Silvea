"""O caminho exato de cada ponto entre um quadro e o seguinte, tirado da própria cena, para peças que se movem sem se deformar.

    python anda.py nutricao pasta_dos_png saida.npz

Na fresta de um corte a imagem não basta para `vitrine_movimento.py`: a casca é toda igual e o fundo é preto. Aqui cada ponto
do quadro é ligado ao pedaço da peça que está nele, e o pedaço diz onde vai estar no quadro seguinte. Roda no Blender como pacote.
"""
import re
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

import cenas
import cenas2
from estudio import camera, limpa

PONTOS, MALHA = 140, 270
clinica, png, saida = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
cena = limpa(64, 1)
faz = {**cenas.CENAS, **cenas2.CENAS}[clinica](camera())
cam = cena.camera


def vista():
    """Leva um ponto do mundo à imagem: x e y de 0 a 1, com o y para baixo."""
    m = cam.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=1080, y=1080) @ cam.matrix_world.inverted()
    return np.array(m)


def ve(i):
    """O que está em cada ponto do quadro: qual peça e onde nela. E o lugar de cada peça e da câmera."""
    faz(i / PONTOS)
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    m = vista()
    volta = np.linalg.inv(m)
    u = (np.arange(MALHA) + .5) / MALHA
    x, y = np.meshgrid(u * 2 - 1, 1 - u * 2)
    longe = np.stack([x, y, np.full_like(x, .9), np.ones_like(x)], -1) @ volta.T
    longe = longe[..., :3] / longe[..., 3:]
    olho = np.array(cam.matrix_world.translation)
    rumo = longe - olho
    peca, onde, nomes = np.full(x.shape, -1, np.int32), np.zeros((*x.shape, 3)), {}
    for a in range(MALHA):
        for b in range(MALHA):
            ok, p, _, _, o, w = cena.ray_cast(dg, Vector(olho), Vector(rumo[a, b]))
            if ok:
                peca[a, b] = nomes.setdefault(o.name, len(nomes))
                onde[a, b] = w.inverted() @ p
    return peca, onde, list(nomes), {o.name: np.array(o.matrix_world) for o in bpy.data.objects if o.type == 'MESH'}, m


def leva(de, para):
    """Quanto cada ponto de `de` anda até `para`, em fração do quadro. Fora da peça, `nan`."""
    peca, onde, nomes, _, _ = de
    lugar, m = para[3], para[4]
    u = (np.arange(MALHA) + .5) / MALHA
    f = np.full((MALHA, MALHA, 2), np.nan)
    for k, n in enumerate(nomes):
        s = peca == k
        p = np.c_[onde[s], np.ones(s.sum())] @ (m @ lugar[n]).T
        p = p[:, :2] / p[:, 3:]
        y, x = np.nonzero(s)
        f[s] = np.c_[(p[:, 0] + 1) / 2 - u[x], (1 - p[:, 1]) / 2 - u[y]]
    return f.astype(np.float32)


pontos = sorted(float(re.fullmatch(clinica + r'-([\d.]+)\.png', p.name)[1]) for p in png.glob(f'{clinica}-[0-9]*.png'))
ida, volta, antes = [], [], ve(pontos[0])
for i in pontos[1:]:
    agora = ve(i)
    ida.append(leva(antes, agora))
    volta.append(leva(agora, antes))
    antes = agora
    print(i, flush=True)
np.savez_compressed(saida, pontos=pontos, ida=np.array(ida), volta=np.array(volta))
