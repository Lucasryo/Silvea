"""A foto de cada guia do site: mostra o assunto do título. Grava em `web/src/vitrine/guias`.

Uso: python -I ferramentas/vitrine_guias.py PASTA [guia...]. Na pasta ficam os originais do Pexels, um `<número>.jpg` por foto, com 2600 de largura.
A origem e a licença de cada uma estão em `web/src/vitrine/guias/ORIGEM.md`. Precisa de pillow com AVIF.
"""
import pathlib
import sys

from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

# guia: (foto, cartão, capa, luz, cor). Cada corte é (esquerda, topo, largura), de 0 a 1 da largura e do alto da foto.
FOTOS = {
    'prontuario-eletronico': (4989167, (0.06, 0.05, 0.94), (0.09, 0.0, 0.89), 1.02, 1.0),
    'guardar-prontuario': (6333743, (0.0, 0.02, 1.0), (0.05, 0.0, 0.89), 1.06, 0.9),
    'receita-digital': (19471015, (0.34, 0.3, 0.66), (0.34, 0.285, 0.66), 1.02, 0.94),
    'receita-saude': (7680736, (0.0, 0.04, 1.0), (0.1, 0.0, 0.89), 1.02, 0.92),
    'atendimento-por-video': (39192375, (0.2, 0.0, 0.8), (0.24, 0.0, 0.75), 1.06, 0.95),
    'ia-na-consulta': (39192362, (0.06, 0.0, 0.86), (0.14, 0.0, 0.75), 1.05, 0.95),
    'faltas': (6812479, (0.02, 0.02, 0.94), (0.05, 0.0, 0.89), 1.06, 1.0),
    'lgpd': (29940222, (0.1, 0.12, 0.57), (0.105, 0.1, 0.57), 1.06, 0.9),
    'escolher-sistema': (6285362, (0.02, 0.0, 0.94), (0.04, 0.0, 0.89), 1.02, 0.96),
    'mensagem-de-confirmacao': (8367778, (0.0, 0.3, 1.0), (0.0, 0.26, 1.0), 1.02, 0.86),
    'atestado-digital': (5998454, (0.0, 0.0, 1.0), (0.11, 0.0, 0.89), 1.04, 0.95),
    'prontuario-psicologico': (5699456, (0.0, 0.0, 1.0), (0.0, 0.0, 0.89), 1.04, 0.95),
    'termo-de-consentimento': (8413176, (0.0, 0.155, 1.0), (0.0, 0.1, 1.0), 1.02, 0.9),
    'ficha-de-anamnese': (7446684, (0.0, 0.03, 1.0), (0.08, 0.0, 0.89), 1.0, 0.95),
}
# nome do corte: (alto dividido pela largura, larguras)
CORTES = {'cartao': (0.625, (900,)), 'capa': (0.75, (900, 1600))}


def sem_placa(im: Image.Image) -> Image.Image:
    """A farmácia tem uma placa vermelha em outro idioma atrás do balcão: a parede do lado cobre."""
    w, h = im.size
    x0, x1, y0, y1 = round(w * 0.27), round(w * 0.482), round(h * 0.24), round(h * 0.47)
    parede = Image.new('RGB', (x1 - x0, y1 - y0), im.crop((round(w * 0.33), round(h * 0.5), round(w * 0.42), round(h * 0.53))).resize((1, 1), Image.BOX).getpixel((0, 0)))
    borda = Image.new('L', parede.size, 0)
    borda.paste(255, (0, 0, parede.width - 12, parede.height - 40))
    im.paste(parede, (x0, y0), borda.filter(ImageFilter.GaussianBlur(9)))
    return im


def sem_leitura(im: Image.Image) -> Image.Image:
    """O termo da foto está em outro idioma: o texto fica desfocado, e a mão, a caneta e a assinatura não."""
    w, h = im.size
    mascara = Image.new('L', im.size, 0)
    de_cima = ((0.113, 0.209), (0.212, 0.189), (0.247, 0.176), (0.389, 0.133), (0.431, 0.185), (0.487, 0.277), (0.470, 0.302), (0.216, 0.368))
    de_baixo = ((0.219, 0.378), (0.350, 0.346), (0.476, 0.313), (0.562, 0.409), (0.591, 0.435), (0.531, 0.448), (0.491, 0.454), (0.485, 0.469), (0.480, 0.480), (0.454, 0.485), (0.451, 0.509), (0.350, 0.533), (0.334, 0.529))
    for folha in (de_cima, de_baixo):
        ImageDraw.Draw(mascara).polygon([(round(w * x), round(h * y)) for x, y in folha], fill=255)
    im.paste(im.filter(ImageFilter.GaussianBlur(w / 170)), (0, 0), mascara.filter(ImageFilter.GaussianBlur(w / 600)))
    return im


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = pathlib.Path(__file__).resolve().parent.parent / 'web/src/vitrine/guias'
    saida.mkdir(exist_ok=True)
    so = sys.argv[2:]
    for guia, (numero, cartao, capa, luz, cor) in FOTOS.items():
        if so and guia not in so:
            continue
        foto = Image.open(pasta / f'{numero}.jpg').convert('RGB')
        if guia == 'receita-digital':
            foto = sem_placa(foto)
        if guia == 'termo-de-consentimento':
            foto = sem_leitura(foto)
        foto = ImageEnhance.Color(ImageEnhance.Brightness(foto).enhance(luz)).enhance(cor)
        w, h = foto.size
        pesos = []
        for corte, (x, y, largura) in (('cartao', cartao), ('capa', capa)):
            prop, larguras = CORTES[corte]
            lw = w * largura
            lh = min(h, lw * prop)
            lw = lh / prop
            x0, y0 = min(w * x, w - lw), min(h * y, h - lh)
            im = foto.crop((round(x0), round(y0), round(x0 + lw), round(y0 + lh)))
            for larg in larguras:
                alvo = saida / f'{guia}-{corte}-{larg}.avif'
                im.resize((larg, round(larg * prop)), Image.LANCZOS).save(alvo, quality=50 if larg < 1000 else 44, speed=4)
                pesos.append(alvo.stat().st_size // 1024)
        print(guia, pesos)


if __name__ == '__main__':
    main()
