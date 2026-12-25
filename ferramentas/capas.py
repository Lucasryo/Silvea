"""As fotos da capa dos pop-outs: recorta o panorama como uma câmera de lente longa e grava em `web/src/pecas/capas`.
Faz também os fundos do Assistente, em `web/src/assistente/fundos`.

Uso: python -I ferramentas/capas.py PASTA. Na pasta ficam os panoramas do Poly Haven, em JPG (https://polyhaven.com, CC0).
A origem de cada um está em `web/src/pecas/capas/ORIGEM.md`. Precisa de numpy e pillow, este com AVIF.
"""
import pathlib
import sys

import numpy as np
from PIL import Image, ImageFilter

Image.MAX_IMAGE_PIXELS = None
# nome: (panorama, rumo, altura do olhar, abertura da lente, todos em graus, luz, cor)
CAPAS = {
    'mar': ('umhlanga_sunrise', 58, 7, 50, 1.0, 0.92),
    'lago': ('lakeside_sunrise', -40, -3, 40, 1.04, 1.05),
    'luz': ('simons_town_rocks', 40, -5, 40, 0.97, 1.1),
    'praia': ('fish_hoek_beach', -14, -7, 44, 1.22, 1.3),
    'serra': ('qwantani_dusk_2', 42, 6, 46, 0.97, 1.05),
    'nuvem': ('minedump_flats', -20, 21, 50, 1.14, 1.3),
}
L, A = 1040, 520
# O fundo do Assistente: os mesmos lugares, com a câmera mais aberta e a tela inteira.
FUNDOS = {'mar': (58, 9, 74), 'lago': (-40, 2, 66), 'luz': (40, 0, 64), 'praia': (-14, -1, 68), 'serra': (42, 11, 74), 'nuvem': (-20, 22, 74)}
FL, FA = 1920, 1200


def recorta(pano: np.ndarray, rumo: float, olhar: float, lente: float, L: int = L, A: int = A) -> np.ndarray:
    alto, largo = pano.shape[:2]
    f = (L / 2) / np.tan(np.radians(lente / 2))
    x, y = np.meshgrid(np.arange(L) - L / 2 + 0.5, -(np.arange(A) - A / 2 + 0.5))
    p = np.radians(olhar)
    cima, frente = y * np.cos(p) + f * np.sin(p), f * np.cos(p) - y * np.sin(p)
    lon = np.arctan2(x, frente) + np.radians(rumo)
    lat = np.arctan2(cima, np.hypot(x, frente))
    u = ((lon / (2 * np.pi) + 0.5) % 1) * largo - 0.5
    v = np.clip((0.5 - lat / np.pi) * alto - 0.5, 0, alto - 1.001)
    u0, v0 = np.floor(u).astype(int), np.floor(v).astype(int)
    fu, fv = (u - u0)[..., None], (v - v0)[..., None]

    def le(i: np.ndarray, j: np.ndarray) -> np.ndarray:
        return pano[i, j % largo].astype(np.float32)

    return (le(v0, u0) * (1 - fu) + le(v0, u0 + 1) * fu) * (1 - fv) + (le(v0 + 1, u0) * (1 - fu) + le(v0 + 1, u0 + 1) * fu) * fv


def amansa(im: Image.Image, claro: float, cor: float) -> Image.Image:
    """Acerta luz e cor. O sol estourado, que sai amarelo puro no panorama, volta a ser luz quente."""
    a = np.asarray(im).astype(np.float32) / 255
    sol = np.clip((a.min(-1, keepdims=True) * -1 + a.max(-1, keepdims=True) - 0.55) / 0.35, 0, 1) * (a[..., :1] > 0.9)
    a = a * (1 - sol * 0.62) + np.array([1.0, 0.86, 0.66], np.float32) * sol * 0.62
    cinza = a.mean(-1, keepdims=True)
    a = cinza + (a - cinza) * cor
    return Image.fromarray((np.clip(1 - (1 - np.clip(a, 0, 1)) ** claro, 0, 1) * 255).astype(np.uint8))


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = pathlib.Path(__file__).resolve().parent.parent / 'web/src/pecas/capas'
    saida.mkdir(parents=True, exist_ok=True)
    for nome, (pano, rumo, olhar, lente, claro, cor) in CAPAS.items():
        foto = np.asarray(Image.open(pasta / f'{pano}.jpg').convert('RGB'))
        im = Image.fromarray(np.clip(recorta(foto, rumo, olhar, lente), 0, 255).astype(np.uint8))
        im = amansa(im, claro, cor)
        # Fundo macio, como foto de lente aberta: o assunto é o que está escrito em cima.
        im = im.filter(ImageFilter.GaussianBlur(1.6))
        im.save(saida / f'{nome}.avif', quality=52, speed=4)
        print(nome, (saida / f'{nome}.avif').stat().st_size)
        fundo = saida.parent.parent / 'assistente/fundos'
        fundo.mkdir(exist_ok=True)
        im = Image.fromarray(np.clip(recorta(foto, *FUNDOS[nome], FL, FA), 0, 255).astype(np.uint8))
        amansa(im, claro, cor).filter(ImageFilter.GaussianBlur(1.1)).save(fundo / f'{nome}.avif', quality=48, speed=4)
        print('fundo', nome, (fundo / f'{nome}.avif').stat().st_size)


if __name__ == '__main__':
    main()
