"""Filma as peças do site, quadro a quadro, com luz calculada (Blender Cycles como pacote: `pip install bpy`).

    MODELOS=pasta_dos_glb python filma.py medica saida            os 36 quadros, 1080 x 1080, fundo preto
    MODELOS=pasta_dos_glb python filma.py medica saida 0,12,24    só estes
    MODELOS=pasta_dos_glb python filma.py medica saida solta      a imagem parada, recortada

Quadro que já existe é pulado: pode parar e continuar. Leva uns 20 segundos por quadro em quatro núcleos.
Depois, `ferramentas/vitrine_quadros.py saida` junta tudo para a página.
"""
import os
import sys

import cenas
import cenas2
from estudio import camera, limpa, tira

TOTAL = 36
# As mesmas paradas de `PARADA`, em web/src/vitrine/roteiro.ts.
PARADA = {'medica': .72, 'odontologia': 1, 'veterinaria': .5, 'nutricao': .6, 'psicologia': .3, 'fisioterapia': .72, 'fonoaudiologia': .6, 'terapia-ocupacional': 1, 'estetica': .86, 'podologia': .62}

clinica, pasta, quais = sys.argv[1], sys.argv[2], (sys.argv[3] if len(sys.argv) > 3 else '')
os.makedirs(pasta, exist_ok=True)
solta = quais == 'solta'
cena = limpa(760 if solta else 1080, 24 if solta else 14)
if solta:
    cena.render.film_transparent = True
    cena.render.image_settings.color_mode = 'RGBA'
faz = {**cenas.CENAS, **cenas2.CENAS}['terapia' if clinica == 'terapia-ocupacional' else clinica](camera())
if solta:
    faz(PARADA[clinica])
    tira(f'{pasta}/{clinica}-solta.png')
else:
    for i in [int(x) for x in quais.split(',')] if quais else range(TOTAL):
        arquivo = f'{pasta}/{clinica}-{i:02d}.png'
        if not os.path.exists(arquivo):
            faz(i / (TOTAL - 1))
            tira(arquivo)
