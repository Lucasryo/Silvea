"""As paisagens do site: recorta os panoramas como uma câmera e grava em `web/src/vitrine/fotos`.

Uso: python -I ferramentas/vitrine_fotos.py PASTA. Na pasta ficam os panoramas do Poly Haven em JPG (CC0).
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

# nome: (panorama, rumo, altura do olhar, abertura da lente, luz, cor, larguras, proporção)
FOTOS = {
    'campo': ('hilly_terrain_01', 40, 1, 78, 1.05, 0.98, (2000, 1000), 0.5),
    'lago': ('lakeside_sunrise', 20, 2, 70, 1.04, 0.95, (1600, 800), 0.6),
    'mar': ('umhlanga_sunrise', 62, 4, 72, 1.06, 0.95, (1600, 800), 0.6),
}


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = aqui.parent / 'web/src/vitrine/fotos'
    for nome, (pano, rumo, olhar, lente, claro, cor, larguras, prop) in FOTOS.items():
        foto = np.asarray(Image.open(pasta / f'{pano}.jpg').convert('RGB'))
        L = larguras[0]
        im = Image.fromarray(np.clip(capas.recorta(foto, rumo, olhar, lente, L, round(L * prop)), 0, 255).astype(np.uint8))
        im = capas.amansa(im, claro, cor)
        for largura in larguras:
            arquivo = saida / f'{nome}-{largura}.avif'
            im.resize((largura, round(largura * prop)), Image.LANCZOS).save(arquivo, quality=50, speed=4)
            print(arquivo.name, arquivo.stat().st_size)
    # A imagem que aparece quando o endereço é compartilhado: os aplicativos de conversa pedem JPG.
    im = Image.open(saida / 'campo-2000.avif').convert('RGB')
    im.resize((1260, 630), Image.LANCZOS).save(saida / 'compartilhar.jpg', quality=80)


if __name__ == '__main__':
    main()
