"""
Exames de imagem de mentira, para provar o caminho do aparelho até o visor. Nada aqui é de gente: é tudo conta.

    python3 ferramentas/dicom_exemplo.py <pasta> [--acesso N --estudo UID --codigo C]

Sai na pasta: o ultrassom de hoje (filme de 48 quadros, com o rim que respira), o de meio ano antes, dois raios-x de 16
bits (um com RLE e em negativo), um filme colorido em JPEG e um exame sem número nenhum. Com --acesso, o ultrassom de hoje
sai com o número do pedido, como sairia de um aparelho que leu a lista de trabalho. A escrita do DICOM é daqui mesmo, sem
biblioteca: serve também para conferir o leitor do servidor com algo que não foi feito por ele.
"""

import argparse
import io
import struct
import sys
from pathlib import Path

import numpy as np

EXPLICITA = "1.2.840.10008.1.2.1"
RLE = "1.2.840.10008.1.2.5"
JPEG = "1.2.840.10008.1.2.4.50"
RAIZ = "2.25.90090090090"  # raiz de exemplo, fora de qualquer faixa de fabricante
CLASSE = {"US": "1.2.840.10008.5.1.4.1.1.3.1", "DX": "1.2.840.10008.5.1.4.1.1.1.1"}
LONGOS = {"OB", "OW", "SQ", "UN", "UT"}


def campo(g, e, vr, v):
    if isinstance(v, str):
        v = v.encode("latin-1")
        if len(v) % 2:
            v += b"\0" if vr == "UI" else b" "
    elif vr == "US":
        v = struct.pack(f"<{len(v)}H", *v) if isinstance(v, (list, tuple)) else struct.pack("<H", v)
    elif vr == "UL":
        v = struct.pack("<I", v)
    elif vr == "FD":
        v = struct.pack("<d", v)
    elif vr == "SL":
        v = struct.pack("<i", v)
    alto = struct.pack("<HH", g, e) + vr.encode()
    return alto + (struct.pack("<HI", 0, len(v)) if vr in LONGOS else struct.pack("<H", len(v))) + v


def sequencia(g, e, itens):
    corpo = b"".join(struct.pack("<HHI", 0xFFFE, 0xE000, len(i)) + i for i in itens)
    return campo(g, e, "SQ", corpo)


def rle(quadro):
    """Um quadro em RLE do DICOM: um trecho por byte, do pesado para o leve, linha por linha."""
    bytes_ = quadro.dtype.itemsize
    planos = [(quadro >> (8 * (bytes_ - 1 - k))).astype(np.uint8) for k in range(bytes_)]
    trechos = []
    for p in planos:
        s = bytearray()
        for linha in p:
            i, n, l = 0, len(linha), linha.tolist()
            while i < n:
                j = i
                while j + 1 < n and l[j + 1] == l[i] and j - i < 127:
                    j += 1
                if j > i + 1:
                    s += bytes([(257 - (j - i + 1)) & 255, l[i]])
                    i = j + 1
                    continue
                j = i
                while j < n and j - i < 128 and not (j + 2 < n and l[j] == l[j + 1] == l[j + 2]):
                    j += 1
                s += bytes([j - i - 1]) + bytes(l[i:j])
                i = j
        if len(s) % 2:
            s += b"\x80"
        trechos.append(bytes(s))
    alto, onde = [len(trechos)], 64
    for t in trechos:
        alto.append(onde)
        onde += len(t)
    return struct.pack("<16I", *(alto + [0] * (16 - len(alto)))) + b"".join(trechos)


def arquivo(caminho, d, quadros, sintaxe=EXPLICITA, pronto=None):
    """`quadros` é (n, linhas, colunas) em cinza. `pronto` traz os pedaços já apertados, um por quadro."""
    n, linhas, colunas = quadros.shape[:3]
    cor = quadros.ndim == 4
    bits = quadros.dtype.itemsize * 8
    c = {}

    def poe(g, e, vr, v):
        c[(g, e)] = campo(g, e, vr, v)

    poe(8, 0x05, "CS", "ISO_IR 100")
    poe(8, 0x16, "UI", CLASSE[d["modalidade"]])
    poe(8, 0x18, "UI", d["uid"])
    poe(8, 0x20, "DA", d["dia"])
    poe(8, 0x30, "TM", d["hora"])
    poe(8, 0x50, "SH", d.get("acesso", ""))
    poe(8, 0x60, "CS", d["modalidade"])
    poe(8, 0x70, "LO", "Fantoma Silvea")
    poe(8, 0x1030, "LO", d["descricao"])
    poe(8, 0x103E, "LO", d.get("serie_nome", d["descricao"]))
    poe(0x10, 0x10, "PN", d["nome"])
    poe(0x10, 0x20, "LO", d.get("codigo", ""))
    poe(0x10, 0x30, "DA", d.get("nascimento", ""))
    poe(0x10, 0x40, "CS", d.get("sexo", ""))
    if n > 1:
        poe(0x18, 0x1063, "DS", str(d["ms"]))
        poe(0x28, 0x08, "IS", str(n))
        poe(0x28, 0x09, "AT", struct.pack("<HH", 0x18, 0x1063))
    if "regioes" in d:
        c[(0x18, 0x6011)] = sequencia(
            0x18,
            0x6011,
            [
                campo(0x18, 0x6012, "US", 1) + campo(0x18, 0x6014, "US", 1)
                + campo(0x18, 0x6018, "UL", x0) + campo(0x18, 0x601A, "UL", y0)
                + campo(0x18, 0x601C, "UL", x1) + campo(0x18, 0x601E, "UL", y1)
                + campo(0x18, 0x6024, "US", 3) + campo(0x18, 0x6026, "US", 3)
                + campo(0x18, 0x602C, "FD", cm) + campo(0x18, 0x602E, "FD", cm)
                for x0, y0, x1, y1, cm in d["regioes"]
            ],
        )
    if "espaco" in d:
        poe(0x18, 0x1164, "DS", f"{d['espaco']}\\{d['espaco']}")
    if "lado" in d:
        poe(0x20, 0x62, "CS", d["lado"])
    poe(0x20, 0x0D, "UI", d["estudo"])
    poe(0x20, 0x0E, "UI", d["estudo"] + ".1")
    poe(0x20, 0x11, "IS", "1")
    poe(0x20, 0x13, "IS", str(d.get("numero", 1)))
    poe(0x28, 0x02, "US", 3 if cor else 1)
    poe(0x28, 0x04, "CS", d.get("foto", "MONOCHROME2"))
    if cor:
        poe(0x28, 0x06, "US", 0)
    poe(0x28, 0x10, "US", linhas)
    poe(0x28, 0x11, "US", colunas)
    poe(0x28, 0x100, "US", bits)
    poe(0x28, 0x101, "US", d.get("guardados", bits))
    poe(0x28, 0x102, "US", d.get("guardados", bits) - 1)
    poe(0x28, 0x103, "US", 0)
    if "janela" in d:
        poe(0x28, 0x1050, "DS", str(d["janela"][0]))
        poe(0x28, 0x1051, "DS", str(d["janela"][1]))
    if pronto is None:
        c[(0x7FE0, 0x10)] = campo(0x7FE0, 0x10, "OW", quadros.tobytes())
    else:
        # Apertado: a tabela com o começo de cada quadro, um pedaço por quadro e a marca do fim.
        onde, tabela, pedacos = 0, [], b""
        for q in pronto:
            q = q + b"\0" * (len(q) % 2)
            tabela.append(onde)
            pedacos += struct.pack("<HHI", 0xFFFE, 0xE000, len(q)) + q
            onde += len(q) + 8
        t = struct.pack(f"<{n}I", *tabela)
        c[(0x7FE0, 0x10)] = (
            struct.pack("<HH2sHI", 0x7FE0, 0x10, b"OB", 0, 0xFFFFFFFF)
            + struct.pack("<HHI", 0xFFFE, 0xE000, len(t)) + t + pedacos
            + struct.pack("<HHI", 0xFFFE, 0xE0DD, 0)
        )
    meta = (
        campo(2, 0x01, "OB", b"\0\1") + campo(2, 0x02, "UI", CLASSE[d["modalidade"]])
        + campo(2, 0x03, "UI", d["uid"]) + campo(2, 0x10, "UI", sintaxe) + campo(2, 0x12, "UI", RAIZ + ".1")
    )
    corpo = b"\0" * 128 + b"DICM" + campo(2, 0, "UL", len(meta)) + meta + b"".join(c[k] for k in sorted(c))
    Path(caminho).write_bytes(corpo)
    print(f"{Path(caminho).name}: {len(corpo) / 1e6:.1f} MB, {n} {'quadros' if n > 1 else 'quadro'}")


def liso(a, vezes=1):
    for _ in range(vezes):
        a = (a + np.roll(a, 1, -1) + np.roll(a, -1, -1) + np.roll(a, 1, -2) + np.roll(a, -1, -2)) / 5
    return a


CM = 0.03  # centímetros por ponto do ultrassom de mentira


def ultrassom(rim_cm, n=48, semente=9, colunas=640, linhas=480):
    """O leque de um transdutor curvo, com chuvisco, parede, um rim que desce e sobe com a respiração e a sombra dele."""
    sorte = np.random.default_rng(semente)
    y, x = np.mgrid[0:linhas, 0:colunas].astype(np.float32)
    cx, cy = colunas / 2, -150.0
    raio, ang = np.hypot(x - cx, y - cy), np.arctan2(x - cx, y - cy)
    leque = (raio > 168) & (raio < 600) & (np.abs(ang) < 0.62)
    # O chuvisco nasce no arco, não na tela: é o que dá cara de ultrassom.
    grao = liso(sorte.rayleigh(1.0, (700, 900)).astype(np.float32), 2)
    gi = np.clip((ang + 0.7) * 640, 0, 899).astype(int)
    quadros = np.zeros((n, linhas, colunas), np.uint8)
    a, b = rim_cm / 2 / CM, 2.6 / CM
    for q in range(n):
        desce = 9 * np.sin(2 * np.pi * q / n)
        g = grao[np.clip(raio + desce * 0.4, 0, 699).astype(int), gi]
        g = g * (0.9 + 0.1 * np.roll(grao, q, 1)[np.clip(raio, 0, 699).astype(int), gi])
        eco = 74 * np.exp(-((raio - 168) / 640)) + 16
        for r, f, forca in [(196, 5, 70), (228, 3, 46), (262, 4, 58)]:
            eco += forca * np.exp(-(((raio - r - 5 * np.sin(ang * 5)) / f) ** 2))
        ex, ey = x - cx - 14, y - 276 - desce
        t = 0.10
        u, v = (ex * np.cos(t) + ey * np.sin(t)) / a, (ey * np.cos(t) - ex * np.sin(t)) / b
        fora = np.hypot(u, v)
        dentro = np.clip((1.0 - fora) * 14, 0, 1)
        eco = eco * (1 - dentro) + dentro * 27
        eco += 95 * np.exp(-(((fora - 1.0) / 0.035) ** 2))
        seio = np.hypot(u / 0.62, v / 0.36)
        eco += 84 * np.clip((1 - seio) * 3, 0, 1) * (0.7 + 0.3 * np.sin(u * 19) * np.sin(v * 9))
        for px in (-0.55, 0.0, 0.52):
            eco -= 14 * np.clip(1 - np.hypot((u - px) / 0.15, (np.abs(v) - 0.56) / 0.2), 0, 1)
        eco += 34 * np.clip((fora < 1.25) & (v > 0.9), 0, 1)
        quadros[q] = np.where(leque, np.clip(eco * g / 1.25, 0, 255), 0).astype(np.uint8)
    # A régua de profundidade, como todo aparelho desenha: um risco por centímetro.
    for k in range(0, 15):
        yy = int(18 + k / CM)
        if yy < linhas:
            quadros[:, yy, colunas - (16 if k % 5 == 0 else 10) : colunas - 4] = 210
    return quadros


def raio_x(linhas=1720, colunas=1420, semente=3):
    """Um tórax de conta: pulmões escuros, coluna, costelas em arco, coração e diafragma, em 12 bits."""
    sorte = np.random.default_rng(semente)
    y, x = np.mgrid[0:linhas, 0:colunas].astype(np.float32)
    x, y = (x / colunas - 0.5) * 2, (y / linhas - 0.5) * 2
    corpo = 1 / (1 + np.exp((np.abs(x) - 0.86 + 0.18 * np.clip(-y - 0.45, 0, 1)) * 34))
    osso = 1500 * corpo + 420 * corpo * np.clip(1 - np.abs(x), 0, 1)
    for lado in (-1, 1):
        u, v = (x - lado * 0.40) / 0.33, (y + 0.10) / 0.66
        pulmao = 1 / (1 + np.exp(np.minimum((u**2 + np.abs(v) ** 2.5 - 1) * 9, 60)))
        osso -= 1180 * pulmao
        vasos = sum(np.exp(-(((v - lado * 0.0 - 0.28 * np.sin(f + u * 2.2)) / 0.035) ** 2)) for f in (0.0, 1.3, 2.4, 3.7))
        osso += 90 * pulmao * vasos
        for k in range(9):
            arco = y + 0.72 - k * 0.165 - 0.24 * np.clip(np.abs(x) - 0.12, 0, None) ** 1.3
            osso += 250 * np.exp(-((arco / 0.024) ** 2)) * corpo * (np.abs(x) > 0.1) * (np.sign(x) == lado)
        osso += 420 * np.exp(-(((y + 0.80 + 0.26 * np.abs(x)) / 0.028) ** 2)) * (np.sign(x) == lado) * (np.abs(x) < 0.74)
    coracao = 1 / (1 + np.exp(np.minimum((((x - 0.10) / 0.31) ** 2 + ((y - 0.28) / 0.36) ** 2 - 1) * 11, 60)))
    osso += 820 * coracao
    osso += 640 * np.exp(-((x / 0.075) ** 4)) * (1 + 0.16 * np.sign(np.sin(y * 34)))
    osso += 900 / (1 + np.exp(-(y - 0.55 - 0.13 * np.cos(x * 7)) * 30)) * corpo
    osso += sorte.normal(0, 16, osso.shape)
    return np.clip(osso + 180, 0, 4095).astype(np.uint16)[None]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("pasta", type=Path)
    p.add_argument("--acesso", default="")
    p.add_argument("--estudo", default=RAIZ + ".10")
    p.add_argument("--codigo", default="")
    p.add_argument("--dia", default="20261221", help="o dia do exame de hoje")
    p.add_argument("--hora", default="102600")
    p.add_argument("--nascimento", default="19680314")
    a = p.parse_args()
    a.pasta.mkdir(parents=True, exist_ok=True)
    gente = {"nome": "COELHO^NAIR", "nascimento": a.nascimento, "sexo": "F"}
    us = {**gente, "modalidade": "US", "descricao": "Rins e vias urinárias", "ms": 40, "regioes": [(20, 10, 619, 469, CM)]}

    hoje = {**us, "acesso": a.acesso, "codigo": a.codigo, "estudo": a.estudo, "dia": a.dia, "hora": a.hora}
    arquivo(a.pasta / "us-hoje.dcm", {**hoje, "uid": a.estudo + ".1.1"}, ultrassom(10.6))
    parado = ultrassom(10.6, n=1, semente=12)
    arquivo(a.pasta / "us-hoje-foto.dcm", {**hoje, "uid": a.estudo + ".1.2", "numero": 2}, parado)
    antes = RAIZ + ".20"
    arquivo(a.pasta / "us-antes.dcm", {**us, "estudo": antes, "uid": antes + ".1.1", "dia": "20260609", "hora": "091500"}, ultrassom(9.7, semente=4))

    torax = raio_x()
    rx = {**gente, "modalidade": "DX", "descricao": "Tórax PA", "guardados": 12, "espaco": 0.25, "lado": "L"}
    um = RAIZ + ".30"
    arquivo(a.pasta / "rx-torax.dcm", {**rx, "estudo": um, "uid": um + ".1.1", "dia": "20261102", "hora": "154000", "janela": (2050, 3700)}, torax)
    dois = RAIZ + ".40"
    negativo = (4095 - torax[:, ::2, ::2]).astype(np.uint16)
    arquivo(a.pasta / "rx-rle.dcm", {**rx, "estudo": dois, "uid": dois + ".1.1", "dia": "20250818", "hora": "110500", "espaco": 0.5, "foto": "MONOCHROME1"}, negativo, RLE, [rle(negativo[0])])

    solto = RAIZ + ".50"
    arquivo(a.pasta / "sem-numero.dcm", {**us, "nome": "NAIR COELHO", "nascimento": "", "estudo": solto, "uid": solto + ".1.1", "dia": a.dia, "hora": a.hora, "descricao": "Abdome"}, ultrassom(8.1, n=8, semente=21))
    try:
        from PIL import Image
    except ImportError:
        print("sem Pillow: o filme colorido em JPEG ficou de fora")
        return 0
    cinza = ultrassom(9.0, n=12, semente=30)
    cor = np.repeat(cinza[..., None], 3, 3)
    y, x = np.mgrid[0:480, 0:640]
    for q in range(12):
        # O Doppler: um vaso que pulsa, vermelho para cá e azul para lá.
        for cy, c in ((250, 0), (300, 2)):
            m = np.hypot((x - 330) / (60 + 14 * np.sin(q / 12 * 6.28)), (y - cy) / 12) < 1
            cor[q][m] = [40, 30, 40]
            cor[q][m, c] = 225
    pecas = []
    for q in cor:
        s = io.BytesIO()
        Image.fromarray(q).save(s, "JPEG", quality=88)
        pecas.append(s.getvalue())
    tres = RAIZ + ".60"
    arquivo(a.pasta / "us-cor.dcm", {**us, "descricao": "Doppler renal", "ms": 80, "foto": "YBR_FULL_422", "estudo": tres, "uid": tres + ".1.1", "dia": "20260609", "hora": "092800"}, cor, JPEG, pecas)
    return 0


if __name__ == "__main__":
    sys.exit(main())
