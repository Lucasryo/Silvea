"""Filma as peças do site, quadro a quadro, com luz calculada (Blender Cycles como pacote: `pip install bpy`).

    MODELOS=pasta_dos_glb python filma.py medica saida              36 quadros, 1080 x 1080, fundo preto
    MODELOS=pasta_dos_glb python filma.py medica saida 43,45,47     só estes pontos, de 0 a 140 (59.5 também vale)
    MODELOS=pasta_dos_glb python filma.py medica saida solta        a imagem parada, recortada
    python filma.py fonoaudiologia . gotinha                        onde está a gotinha da água em cada ponto (gotinha.json)

O número é o ponto da cena, de 0 a 140. Sem dizer quais, vai de 4 em 4; onde `vitrine_movimento.py` não consegue levar um
quadro ao outro (corte, água, corda, o que passa na frente), filmam-se pontos no meio. Quadro que já existe é pulado: pode
parar e continuar. Leva uns 20 segundos por quadro em quatro núcleos. Depois, `vitrine_movimento.py` mede o caminho entre os
quadros e `vitrine_quadros.py` junta tudo para a página.
"""
import json
import os
import sys

import cenas
import cenas2
from estudio import camera, limpa, tira

PONTOS, PASSO = 140, 4
# O mesmo instante de `PARADA`, em web/src/vitrine/roteiro.ts, que conta em rolagem e não em ponto da cena.
PARADA = {'medica': .72, 'odontologia': 1, 'veterinaria': .5, 'nutricao': .6, 'psicologia': .3, 'fisioterapia': .72, 'fonoaudiologia': .6, 'terapia-ocupacional': 1, 'estetica': .86, 'podologia': .51}

clinica, pasta, quais = sys.argv[1], sys.argv[2], (sys.argv[3] if len(sys.argv) > 3 else '')
os.makedirs(pasta, exist_ok=True)
solta = quais == 'solta'
cena = limpa(760 if solta else 1080, 24 if solta else 14)
if solta:
    cena.render.film_transparent = True
    cena.render.image_settings.color_mode = 'RGBA'
faz = {**cenas.CENAS, **cenas2.CENAS}['terapia' if clinica == 'terapia-ocupacional' else clinica](camera())
if quais == 'gotinha':
    import bpy
    from bpy_extras.object_utils import world_to_camera_view as ve
    gota = min((o for o in bpy.data.objects if o.type == 'MESH'), key=lambda o: len(o.data.vertices))
    onde = {}
    for i in range(PONTOS + 1):
        faz(i / PONTOS)
        bpy.context.view_layer.update()
        if not gota.hide_render:
            p = [ve(cena, cena.camera, gota.matrix_world @ v.co) for v in gota.data.vertices]
            x, y = sorted(q.x for q in p), sorted(1 - q.y for q in p)
            onde[i] = [round(v, 5) for v in ((x[0] + x[-1]) / 2, (y[0] + y[-1]) / 2, (x[-1] - x[0]) / 2, (y[-1] - y[0]) / 2)]
    json.dump(onde, open(f'{pasta}/gotinha.json', 'w'))
elif solta:
    faz(PARADA[clinica])
    tira(f'{pasta}/{clinica}-solta.png')
else:
    for i in [float(x) for x in quais.split(',')] if quais else range(0, PONTOS + 1, PASSO):
        arquivo = f"{pasta}/{clinica}-{int(i):03d}{f'{i % 1:g}'[1:]}.png"
        if not os.path.exists(arquivo):
            faz(i / PONTOS)
            tira(arquivo)
