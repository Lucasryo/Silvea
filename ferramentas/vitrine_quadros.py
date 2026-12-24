#!/usr/bin/env python3
"""Junta os quadros filmados de cada peça do site em um arquivo por clínica.

    python3 ferramentas/vitrine_quadros.py PASTA_DOS_PNG [clinica...]

PASTA tem `medica-00.png` a `medica-35.png` (fundo preto) e `medica-solta.png` (fundo transparente).
Saem em `web/src/vitrine/quadros`: `medica-g.bin` (telas largas), `medica-p.bin` (celular) e `medica.webp` (parada).
Como as peças foram filmadas, com modelos e licenças: `ferramentas/vitrine/` e `ferramentas/modelo/ORIGEM.md`. Precisa de Pillow.
"""
import io
import struct
import sys
from pathlib import Path

from PIL import Image, ImageChops

TOTAL, SALTO = 36, 7
CLINICAS = 'medica odontologia veterinaria nutricao psicologia fisioterapia fonoaudiologia terapia-ocupacional estetica podologia'.split()
SAIDA = Path(__file__).resolve().parent.parent / 'web/src/vitrine/quadros'


def ordem():
    """Primeiro os espaçados, que já contam a cena inteira. A mesma conta de `quadros.ts`."""
    return [i for i in range(TOTAL) if i % SALTO == 0] + [i for i in range(TOTAL) if i % SALTO]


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
        return claridade(Image.open(pasta / 'podologia-18.png').convert('RGB').resize((760, 760), Image.LANCZOS), 4)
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
            queda = liso((.16 - abs(u)) / .08) * liso((.36 - v) / .08) * liso((15 - i) / 3)
            p[x, y] = round(255 * max(roda, queda))
    return ImageChops.multiply(im, Image.merge('RGB', [m.resize(im.size, Image.BICUBIC)] * 3))


def pacote(quadros, lado, qualidade):
    dados = [(i, webp(quadros[i].resize((lado, lado), Image.LANCZOS) if quadros[i].width != lado else quadros[i], qualidade)) for i in ordem()]
    return b'SQ01' + struct.pack('<I', TOTAL) + b''.join(struct.pack('<II', i, len(d)) for i, d in dados) + b''.join(d for _, d in dados)


def main():
    pasta = Path(sys.argv[1])
    SAIDA.mkdir(exist_ok=True)
    for c in sys.argv[2:] or CLINICAS:
        (SAIDA / f'{c}.webp').write_bytes(webp(macia(parada(pasta, c)), 86))
        quadros = [Image.open(pasta / f'{c}-{i:02d}.png').convert('RGB') for i in range(TOTAL)]
        if c == 'fonoaudiologia':
            quadros = [poca(q, i) for i, q in enumerate(quadros)]
        # A corda tem fibra demais: um pouco menos de qualidade corta o arquivo quase pela metade, igual aos olhos.
        g, p = (72, 62) if c == 'psicologia' else (86, 82)
        for nome, lado, q in (('g', 1080, g), ('p', 800, p)):
            b = pacote(quadros, lado, q)
            (SAIDA / f'{c}-{nome}.bin').write_bytes(b)
            print(f'{c}-{nome}: {len(b) / 1e6:.2f} MB')


if __name__ == '__main__':
    main()
