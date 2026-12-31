"""A foto de cada profissão, no site e na abertura: quem vê reconhece o trabalho. Grava em `web/src/vitrine/oficios`.

Uso: python -I ferramentas/vitrine_oficios.py PASTA [area...]. Na pasta ficam os originais do Pexels, um `<número>.jpg` por foto.
A origem e a licença de cada um estão em `web/src/vitrine/oficios/ORIGEM.md`. Precisa de numpy e pillow, este com AVIF.
"""
import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageEnhance

# área: (foto, centro, alto, largura do corte de 0 a 1, luz, cor)
FOTOS = {
    'medica': (5215012, 0.46, 0.0, 0.533, 1.03, 1.0),
    'odonto': (7298650, 0.55, 0.0, 0.45, 1.03, 0.94),
    'veterinaria': (12354149, 0.54, 0.09, 0.96, 1.04, 0.92),
    'nutricao': (40728713, 0.5, 0.05, 1.0, 1.03, 0.95),
    'psicologia': (29438576, 0.5, 0.17, 0.86, 1.06, 0.92),
    'fisioterapia': (4506107, 0.5, 0.12, 0.98, 1.03, 1.02),
    'fono': (734169, 0.45, 0.12, 0.86, 1.02, 0.95),
    'terapia_ocupacional': (8504533, 0.46, 0.0, 0.574, 1.03, 1.0),
    'estetica': (3865570, 0.55, 0.1, 0.94, 1.03, 1.0),
    'podologia': (2998999, 0.5, 0.14, 1.0, 1.05, 0.9),
}
# Em pé, quatro por cinco: a pequena serve os cartões e a grande enche meia tela.
TAMANHOS = {640: 800, 1280: 1600}
# A pequena, quadrada, para os cartões da abertura e o menu do site, que têm de 52 a 170 px. A largura fica inteira e a altura é cortada
# no foco de `foco.json`: com o mesmo foco no CSS, o cartão deitado mostra a mesma parte que mostraria da foto em pé.
CARTOES = (160, 240, 352, 480)


def ceu_azul(im: Image.Image) -> Image.Image:
    """O céu lilás da foto da fono volta ao azul: a Silvea não tem roxo."""
    h, s, v = (np.asarray(c).astype(float) for c in im.convert('HSV').split())
    roxo = np.clip((h - 145) / 12, 0, 1) * np.clip((205 - h) / 12, 0, 1)
    h = h - roxo * np.clip(h - 146, 0, None) * 0.92
    s = s * (1 - roxo * 0.12)
    return Image.merge('HSV', [Image.fromarray(c.clip(0, 255).astype(np.uint8)) for c in (h, s, v)]).convert('RGB')


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = pathlib.Path(__file__).resolve().parent.parent / 'web/src/vitrine/oficios'
    foco = json.loads((saida / 'foco.json').read_text())
    so = sys.argv[2:]
    for area, (numero, centro, alto, largura, luz, cor) in FOTOS.items():
        if so and area not in so:
            continue
        im = Image.open(pasta / f'{numero}.jpg').convert('RGB')
        w, h = im.size
        lw = w * largura
        lh = lw * 1.25
        x = min(max(0.0, centro * w - lw / 2), w - lw)
        y = min(max(0.0, alto * h), max(0.0, h - lh))
        im = im.crop((round(x), round(y), round(x + lw), round(min(h, y + lh))))
        if area == 'fono':
            im = ceu_azul(im)
        im = ImageEnhance.Color(ImageEnhance.Brightness(im).enhance(luz)).enhance(cor)
        for larg, alt in TAMANHOS.items():
            im.resize((larg, alt), Image.LANCZOS).save(saida / f'{area}-{larg}.avif', quality=50 if larg < 1000 else 44, speed=4)
        topo = round((im.height - im.width) * foco[area] / 100)
        cartao = im.crop((0, topo, im.width, topo + im.width))
        for larg in CARTOES:
            cartao.resize((larg, larg), Image.LANCZOS).save(saida / f'{area}-cartao-{larg}.avif', quality=50 if larg < 300 else 44, speed=4)
        print(area, [(saida / f'{area}-{x}.avif').stat().st_size // 1024 for x in [*TAMANHOS, *(f'cartao-{y}' for y in CARTOES)]])


if __name__ == '__main__':
    main()
