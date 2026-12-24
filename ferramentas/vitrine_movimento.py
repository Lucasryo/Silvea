#!/usr/bin/env python3
"""Mede quanto cada ponto da peça anda de um quadro ao seguinte. É o que deixa a rolagem lenta contínua.

    python3 ferramentas/vitrine_movimento.py PASTA_DOS_PNG SAIDA [clinica...]

Sai `medica.npz`, com a ida e a volta de cada par em fração do quadro, para `vitrine_quadros.py` guardar no pacote. Precisa
de OpenCV e numpy. Quando a pasta de saída já tem `nutricao-cena.npz`, feito por `vitrine/anda.py`, o caminho vem da própria cena:
na laranja, a casca toda igual e a fresta preta enganavam a leitura das imagens, e o corte se rasgava.
"""
import json
import sys
from pathlib import Path

import cv2
import numpy as np

CLINICAS = 'medica odontologia veterinaria nutricao psicologia fisioterapia fonoaudiologia terapia-ocupacional estetica podologia'.split()
LADO, MALHA = 720, 72
# A gotinha da água é pequena e rápida demais para ser lida na imagem: o lugar dela em cada ponto vem da própria cena.
SOLTA = {'fonoaudiologia': json.loads((Path(__file__).resolve().parent / 'vitrine/gotinha.json').read_text())}


def cinza(a):
    """Clareia o escuro e puxa o contraste: a textura da peça guia a leitura."""
    return cv2.createCLAHE(3, (8, 8)).apply((np.power(a.max(2) / 255., .6) * 255).astype(np.uint8))


def leitura(a, b):
    d = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    d.setFinestScale(1)
    d.setGradientDescentIterations(40)
    d.setVariationalRefinementIterations(8)
    d.setPatchSize(12)
    d.setPatchStride(4)
    return d.calc(a, b, None)


def estende(f, m):
    """Fora da peça o fundo é preto: ele acompanha a borda mais próxima, para o contorno não rasgar."""
    if not m.any():
        return f * 0
    _, qual = cv2.distanceTransformWithLabels((~m).astype(np.uint8), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
    tab = np.zeros((qual.max() + 1, 2), np.float32)
    tab[qual[m]] = f[m]
    g = tab[qual]
    g[m] = f[m]
    b = cv2.GaussianBlur(g, (0, 0), 6)
    g[~m] = b[~m]
    return g


def anda(a, b):
    """O deslocamento de `a` para `b`, em pontos."""
    f = leitura(cinza(a), cinza(b))
    return estende(np.dstack([cv2.medianBlur(f[..., k].copy(), 5) for k in (0, 1)]), a.max(2) > 8)


def leva(f, de, para):
    """Tudo por onde a coisa solta passa, neste par, anda junto com ela, com folga para o escuro em volta não guardar uma cópia."""
    n = f.shape[0]
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n
    dx, dy = para[0] - de[0], para[1] - de[1]
    k = np.clip(((x - de[0]) * dx + (y - de[1]) * dy) / max(dx * dx + dy * dy, 1e-9), *((-1.6, 1.6) if dy > 0 else (-.6, 2.6)))
    longe = np.hypot(x - de[0] - k * dx, y - de[1] - k * dy) / max(de[2:] + para[2:])
    m = np.clip((1.45 - longe) / .3, 0, 1)[..., None]
    return (f * (1 - m) + np.float32([dx, dy]) * n * m).astype(np.float32)


def da_cena(arquivo, saida):
    d = np.load(arquivo)
    def malha(f):
        ha = ~np.isnan(f[..., 0])
        f = np.nan_to_num(f)
        _, qual = cv2.distanceTransformWithLabels((~ha).astype(np.uint8), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
        tab = np.zeros((qual.max() + 1, 2), np.float32)
        tab[qual[ha]] = f[ha]
        return cv2.resize(tab[qual], (90, 90), interpolation=cv2.INTER_AREA)
    ida, volta = (np.array([malha(f) for f in d[k]], np.float32) for k in ('ida', 'volta'))
    np.savez_compressed(saida, pontos=d['pontos'], ida=ida, volta=volta)
    return len(d['pontos'])


def nome(c, i):
    """`podologia-059.png` e, no meio do caminho, `podologia-059.5.png`."""
    return f"{c}-{int(i):03d}{f'{i % 1:g}'[1:]}.png"


def par(a, b, de=None, para=None):
    n = a.shape[0]
    ida, volta = anda(a, b), anda(b, a)
    if de and para and max(de[1], para[1]) < .37:  # mais embaixo ela cruza os anéis, e ali há quadros de sobra
        ida, volta = leva(ida, de, para), leva(volta, para, de)
    return [cv2.resize(f, (MALHA, MALHA), interpolation=cv2.INTER_AREA) / n for f in (ida, volta)]


def abre(p):
    return cv2.resize(cv2.imread(str(p))[:, :, :3], (LADO, LADO), interpolation=cv2.INTER_AREA)


def main():
    png, saida = map(Path, sys.argv[1:3])
    saida.mkdir(exist_ok=True)
    cv2.setNumThreads(1)
    for c in sys.argv[3:] or CLINICAS:
        if (saida / f'{c}-cena.npz').exists():
            print(c, da_cena(saida / f'{c}-cena.npz', saida / f'{c}.npz'), 'quadros, pela cena', flush=True)
            continue
        # O número do arquivo é o ponto da cena, de 0 a 140: onde a peça muda muito, eles são mais juntos.
        pontos = sorted(float(p.name[len(c) + 1:-4]) for p in png.glob(f'{c}-[0-9]*.png'))
        ida, volta, solta = [], [], SOLTA.get(c, {})
        a = abre(png / nome(c, pontos[0]))
        for antes, i in zip(pontos, pontos[1:]):
            b = abre(png / nome(c, i))
            f, g = par(a, b, solta.get(f'{antes:g}'), solta.get(f'{i:g}'))
            ida.append(f)
            volta.append(g)
            a = b
        np.savez_compressed(saida / f'{c}.npz', pontos=pontos, ida=np.array(ida, np.float32), volta=np.array(volta, np.float32))
        print(c, len(pontos), 'quadros', flush=True)


if __name__ == '__main__':
    main()
