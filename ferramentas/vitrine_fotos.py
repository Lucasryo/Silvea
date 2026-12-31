"""As paisagens do site e da abertura: uma por profissão, e o fim do dia. Grava em `web/src/vitrine/fotos`.

Uso: python -I ferramentas/vitrine_fotos.py PASTA [nome...]. Na pasta ficam os panoramas do Poly Haven em JPG (CC0).
A origem de cada um está em `web/src/vitrine/fotos/ORIGEM.md`. Precisa de numpy e pillow, este com AVIF.
"""
import importlib.util
import pathlib
import sys

import numpy as np
from PIL import Image

aqui = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('capas', aqui / 'capas.py')
capas = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capas)

# nome: (panorama, rumo, altura do olhar, abertura da lente, luz, cor)
FOTOS = {
    'inicio': ('hilly_terrain_01', 34, 15, 80, 1.1, 0.96),
    'medica': ('hilly_terrain_01', 40, 1, 78, 1.05, 0.98),
    'odonto': ('lakeside', 62, 2, 76, 1.03, 0.95),
    'veterinaria': ('lilienstein', 104, 0, 76, 1.1, 0.95),
    'nutricao': ('meadow_2', 4, 2, 76, 1.08, 0.98),
    'psicologia': ('kiara_1_dawn', 48, 0, 74, 1.05, 0.9),
    'fisioterapia': ('alps_field', -8, 5, 76, 1.08, 1.0),
    'fono': ('umhlanga_sunrise', 62, 3, 74, 1.06, 0.95),
    'terapia_ocupacional': ('meadow', -108, 3, 74, 1.06, 0.92),
    'estetica': ('lakeside_sunrise', 20, 2, 70, 1.04, 0.95),
    'podologia': ('rainforest_trail', -96, -10, 76, 1.04, 0.92),
    'tarde': ('immenstadter_horn', -40, 4, 76, 1.08, 1.0),
    'clinicas': ('spaichingen_hill', 140, 6, 76, 1.05, 0.95),
    'consultorios': ('secluded_beach', 14, 3, 76, 1.06, 0.9),
    'fisioterapeuta': ('lauter_waterfall', 62, 2, 78, 1.08, 0.94),
    'noite': ('qwantani_dusk_2', 42, 7, 70, 1.0, 1.0),
}
# largura: proporção. A grande enche a tela e a média serve o celular. A foto em pé de cada profissão vem de `vitrine_oficios.py`.
TAMANHOS = {2000: 0.6, 1000: 0.6}
# Folhagem pesa: estas têm também um tamanho do meio, que é o que o celular baixa. `site.mjs` usa o que encontrar na pasta.
COM_MEIO = ('podologia', 'fisioterapia', 'terapia_ocupacional', 'tarde', 'nutricao', 'fisioterapeuta', 'veterinaria')


def sem_torre(im: Image.Image) -> Image.Image:
    """A paisagem do início tem uma antena, uma chaminé e dois postes no horizonte: o céu do lado cobre."""
    w, h = im.size
    for x0, x1, y0, y1, lado in ((0.317, 0.336, 0.63, 0.727, 1), (0.255, 0.2605, 0.70, 0.7415, 1), (0.8935, 0.9015, 0.72, 0.7625, -1), (0.927, 0.9355, 0.70, 0.7545, -1)):
        a, b, c, d = int(w * x0), int(w * x1), int(h * y0), int(h * y1)
        de = a + (b - a) * lado
        im.paste(im.crop((de, c, de + b - a, d)), (a, c))
    return im


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = aqui.parent / 'web/src/vitrine/fotos'
    so = sys.argv[2:]
    for nome, (pano, rumo, olhar, lente, claro, cor) in FOTOS.items():
        if so and nome not in so:
            continue
        foto = np.asarray(Image.open(pasta / f'{pano}.jpg').convert('RGB'))
        tamanhos = TAMANHOS | ({1600: 0.6} if nome in COM_MEIO else {})
        for largura, prop in tamanhos.items():
            alto = round(largura * prop)
            im = Image.fromarray(np.clip(capas.recorta(foto, rumo, olhar, lente, largura * 2, alto * 2), 0, 255).astype(np.uint8))
            im = capas.amansa(im.resize((largura, alto), Image.LANCZOS), claro, cor)
            if nome == 'inicio':
                im = sem_torre(im)
            # Folhagem pesa: a foto grande de mata sai um pouco mais apertada.
            q = 40 if largura == 2000 and nome in ('podologia', 'terapia_ocupacional', 'nutricao', 'clinicas', 'fisioterapeuta') else 50
            q = 42 if largura == 1600 else q
            im.save(saida / f'{nome}-{largura}.avif', quality=q, speed=4)
        print(nome, [(saida / f'{nome}-{w}.avif').stat().st_size // 1024 for w in tamanhos])


if __name__ == '__main__':
    main()
