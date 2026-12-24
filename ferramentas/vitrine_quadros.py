#!/usr/bin/env python3
"""Junta os quadros filmados de cada peça do site em um arquivo por clínica.

    python3 ferramentas/vitrine_quadros.py PASTA_DOS_PNG PASTA_DO_MOVIMENTO [clinica...]

PASTA_DOS_PNG tem `medica-000.png` a `medica-140.png` (fundo preto; o número é o ponto da cena, de 0 a 140: de 4 em 4,
e mais juntos onde a peça muda muito) e `medica-solta.png` (fundo transparente). PASTA_DO_MOVIMENTO vem de `vitrine_movimento.py`.
Saem em `web/src/vitrine/quadros`: `medica-g.bin` (telas largas), `medica-p.bin` (celular) e `medica.webp` (parada).
Como as peças foram filmadas, com modelos e licenças: `ferramentas/vitrine/` e `ferramentas/modelo/ORIGEM.md`. Precisa de Pillow e numpy.
"""
import io
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops

SALTO, VAI = 7, 1000
CLINICAS = 'medica odontologia veterinaria nutricao psicologia fisioterapia fonoaudiologia terapia-ocupacional estetica podologia'.split()
SAIDA = Path(__file__).resolve().parent.parent / 'web/src/vitrine/quadros'


def ordem(n, comeca=0):
    """Os espaçados, que já contam a cena inteira, e depois um par atrás do outro, com o caminho: três para a frente de onde a pessoa cai, um para trás. A mesma conta de `quadros.ts`."""
    l = [i for i in range(n) if i % SALTO == 0 or i == n - 1]
    frente, tras = list(range(comeca, n - 1)), list(range(comeca - 1, -1, -1))
    while frente or tras:
        for i in frente[:3] + tras[:1]:
            l += [i, i + 1, VAI + i]
        del frente[:3], tras[:1]
    return list(dict.fromkeys(l))


def lugares(pontos, anda, c):
    """Onde cada quadro cai na rolagem, de 0 a 1. Na laranja e no pé o corte é bem mais rápido que o resto: ele ganha mais rolagem, sem mudar a cena,
    e a velocidade muda aos poucos de um par ao outro. Um degrau ali se sente como tranco."""
    p = np.array(pontos, float)
    dp = np.diff(p)
    iguala = {'nutricao': .72, 'podologia': .45}.get(c)
    if iguala:
        v = np.sqrt((anda['ida'].astype(float) ** 2).sum(-1).reshape(len(dp), -1).mean(1)) / dp
        meio = (p[1:] + p[:-1]) / 2
        perto = np.exp(-((meio[:, None] - meio) / 7) ** 2 / 2) * dp
        macia = np.exp((perto * np.log(v + 1e-5)).sum(1) / perto.sum(1))
        dp = dp * np.clip(v, macia * .5, macia * 2) / macia ** (1 - iguala)
    s = np.concatenate([[0], np.cumsum(dp)])
    return [float(x) for x in s / s[-1]]


def caminho(ida, volta):
    """A ida e a volta lado a lado, dentro do vermelho e do verde de uma imagem sem perda, na escala do maior passo do par."""
    junto = np.hstack([ida, volta])
    passo = max(float(np.abs(junto).max()), 1e-5)
    # Menos de meio ponto não se vê: arredondar assim deixa o arquivo menor.
    degrau = max(1, 127 * .5 / (passo * 1080))
    cor = np.zeros((*junto.shape[:2], 3), np.uint8)
    cor[..., :2] = np.clip(np.round(np.round(junto / passo * 127 / degrau) * degrau) + 128, 1, 255)
    b = io.BytesIO()
    Image.fromarray(cor).save(b, 'WEBP', lossless=True, method=6, exact=True)
    return passo, b.getvalue()


def webp(im, qualidade):
    b = io.BytesIO()
    im.save(b, 'WEBP', quality=qualidade, method=6, use_sharp_yuv=True)
    return b.getvalue()


def macia(im):
    """A peça que encosta na borda some antes dela: na roda do fim nenhuma aparece cortada."""
    n = im.width
    faixa = [min(1, min(i, n - 1 - i) / (n * .16)) for i in range(n)]
    faixa = [round(255 * f * f * (3 - 2 * f)) for f in faixa]
    linha = Image.new('L', (n, 1))
    linha.putdata(faixa)
    deitada = linha.resize((n, n))
    a = im.getchannel('A')
    toca = [max(a.crop(c).getextrema()) > 8 for c in ((0, 0, 2, n), (n - 2, 0, n, n), (0, 0, n, 2), (0, n - 2, n, n))]
    if toca[0] or toca[1]:
        a = ImageChops.multiply(a, deitada)
    if toca[2] or toca[3]:
        a = ImageChops.multiply(a, deitada.transpose(Image.ROTATE_90))
    im.putalpha(a)
    return im


def claridade(im, forte):
    """Peça que se apaga no escuro (água, braço, vidro): o que é preto vira transparente, sem mudar a cor do resto."""
    r, g, b = im.convert('RGB').split()
    luz = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: min(255, round(v * forte)))
    cor = im.convert('RGB')
    # Desfaz a mistura com o preto onde a transparência é parcial.
    p = cor.load()
    m = luz.load()
    for y in range(im.height):
        for x in range(im.width):
            if 0 < m[x, y] < 255:
                p[x, y] = tuple(min(255, round(v * 255 / m[x, y])) for v in p[x, y])
    if im.mode == 'RGBA':
        luz = ImageChops.multiply(luz, im.getchannel('A'))
    cor.putalpha(luz)
    return cor


def parada(pasta, c):
    if c == 'podologia':  # a pele de vidro só existe sobre o preto
        return claridade(Image.open(pasta / 'podologia-072.png').convert('RGB').resize((760, 760), Image.LANCZOS), 4)
    im = Image.open(pasta / f'{c}-solta.png').convert('RGBA')
    return claridade(im, 4) if c in ('fonoaudiologia', 'terapia-ocupacional') else im


def poca(im, i):
    """A água some em roda, nunca em quadrado. A gota que cai, lá em cima, fica inteira."""
    w = 270
    m = Image.new('L', (w, w))
    p = m.load()
    liso = lambda t: (lambda k: k * k * (3 - 2 * k))(min(1, max(0, t)))
    for y in range(w):
        for x in range(w):
            u, v = (x + .5) / w - .5, (y + .5) / w
            roda = liso((1 - ((u / .5) ** 2 + ((v - .64) / .40) ** 2) ** .5) / .55)
            queda = liso((.16 - abs(u)) / .08) * liso((.36 - v) / .08) * liso((60 - i) / 12)
            p[x, y] = round(255 * max(roda, queda))
    return ImageChops.multiply(im, Image.merge('RGB', [m.resize(im.size, Image.BICUBIC)] * 3))


def redonda(im, i):
    """De perto a laranja passa dos quatro lados do filme: a luz cai em roda, como na fruta, e não num quadrado."""
    liso = lambda t: (lambda k: k * k * (3 - 2 * k))(np.clip(t, 0, 1))
    y, x = (np.mgrid[0:270, 0:270] + .5) / 270 - .5
    m = liso((.5 + .4 * liso((i - 28) / 14) - np.hypot(x, y)) / .17)
    return ImageChops.multiply(im, Image.merge('RGB', [Image.fromarray(np.uint8(np.round(m * 255))).resize(im.size, Image.BICUBIC)] * 3))


def pacote(lugar, quadros, anda, lado, qualidade):
    n = len(quadros)
    itens = []
    # Quem vem pelo menu cai perto de um quinto da cena.
    for i in ordem(n, next(k for k, x in enumerate(lugar) if x >= .16)):
        if i >= VAI:
            passo, b = caminho(anda['ida'][i - VAI], anda['volta'][i - VAI])
            itens.append((i, passo, b))
        else:
            q = quadros[i]
            itens.append((i, lugar[i], webp(q.resize((lado, lado), Image.LANCZOS) if q.width != lado else q, qualidade)))
    return b'SQ02' + struct.pack('<I', len(itens)) + b''.join(struct.pack('<IIf', i, len(b), m) for i, m, b in itens) + b''.join(b for *_, b in itens)


def main():
    pasta, movimento = Path(sys.argv[1]), Path(sys.argv[2])
    SAIDA.mkdir(exist_ok=True)
    for c in sys.argv[3:] or CLINICAS:
        (SAIDA / f'{c}.webp').write_bytes(webp(macia(parada(pasta, c)), 86))
        anda = np.load(movimento / f'{c}.npz')
        pontos = [float(i) for i in anda['pontos']]
        quadros = [Image.open(pasta / f"{c}-{int(i):03d}{f'{i % 1:g}'[1:]}.png").convert('RGB') for i in pontos]
        if c == 'fonoaudiologia':
            quadros = [poca(q, i) for q, i in zip(quadros, pontos)]
        if c == 'nutricao':
            quadros = [redonda(q, i) for q, i in zip(quadros, pontos)]
        # Corda e gomo de laranja têm fibra demais: um pouco menos de qualidade corta muito o arquivo, igual aos olhos.
        g, p = {
            'psicologia': ((1080, 60), (750, 50)),
            'nutricao': ((1080, 82), (800, 77)),
        }.get(c, ((1080, 86), (800, 82)))
        for nome, (lado, q) in (('g', g), ('p', p)):
            b = pacote(lugares(pontos, anda, c), quadros, anda, lado, q)
            (SAIDA / f'{c}-{nome}.bin').write_bytes(b)
            print(f'{c}-{nome}: {len(quadros)} quadros, {len(b) / 1e6:.2f} MB', flush=True)


if __name__ == '__main__':
    main()
