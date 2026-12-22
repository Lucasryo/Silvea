"""O som do filme, feito por conta: nenhuma gravação de terceiros. python som.py escreve som.wav (precisa de numpy).
100 batidas por minuto: um compasso dura 2,4 s, e todo corte do filme cai num compasso."""
import json
import subprocess
import wave
from pathlib import Path

import numpy as np

TAXA, DURA, BATE = 44100, 50.4, 0.6
N = int(TAXA * DURA)
VOZ = Path(__file__).with_name("voz")
rng = np.random.default_rng(7)
seco = np.zeros((N + TAXA * 5, 2))


def nota(meio: float) -> float:
    return 440 * 2 ** ((meio - 69) / 12)


def poe(em: float, som: np.ndarray, forca: float, lado: float = 0) -> None:
    i = int(em * TAXA)
    f = min(len(som), len(seco) - i)
    seco[i : i + f, 0] += som[:f] * forca * (1 - lado) ** 0.5
    seco[i : i + f, 1] += som[:f] * forca * (1 + lado) ** 0.5


def tempo(dura: float) -> np.ndarray:
    return np.arange(int(dura * TAXA)) / TAXA


def cama(em: float, dura: float, notas: list[int], forca: float, sobe: float = 0.5) -> None:
    t = tempo(dura + 1.4)
    vai = np.clip(t / sobe, 0, 1) ** 2 * np.clip((dura + 1.4 - t) / 1.5, 0, 1) ** 2
    for k, m in enumerate(notas):
        f = nota(m)
        s = sum(np.sin(2 * np.pi * f * d * t + k) / 3 for d in (0.9982, 1, 1.0019))
        s += 0.2 * np.sin(4 * np.pi * f * t) + 0.06 * np.sin(6 * np.pi * f * t)
        poe(em, s * vai, forca / len(notas), (k % 3 - 1) * 0.5)


def tecla(em: float, m: float, forca: float, lado: float = 0) -> None:
    """Piano de feltro: ataque macio, corpo que some, um sopro do martelo."""
    t = tempo(2.2)
    f = nota(m)
    s = np.sin(2 * np.pi * f * t) * np.exp(-2.6 * t) + 0.4 * np.sin(2 * np.pi * f * 2.003 * t) * np.exp(-4.5 * t) + 0.12 * np.sin(2 * np.pi * f * 3.01 * t) * np.exp(-8 * t)
    s += 0.05 * rng.standard_normal(len(t)) * np.exp(-90 * t)
    poe(em, s * np.clip(t / 0.006, 0, 1), forca, lado)


def baixo(em: float, m: float, forca: float, dura: float = 0.5) -> None:
    t = tempo(dura)
    f = nota(m)
    s = np.sin(2 * np.pi * f * t) + 0.3 * np.sin(4 * np.pi * f * t) + 0.1 * np.sin(6 * np.pi * f * t)
    poe(em, s * np.clip(t / 0.008, 0, 1) * np.clip((dura - t) / 0.12, 0, 1) * np.exp(-1.6 * t), forca)


def bumbo(em: float, forca: float) -> None:
    t = tempo(0.32)
    poe(em, np.sin(2 * np.pi * (46 * t + 5.5 * (1 - np.exp(-26 * t)))) * np.exp(-11 * t), forca)


def chia(em: float, forca: float, cai: float = 70, lado: float = 0.2) -> None:
    t = tempo(0.12)
    r = np.diff(rng.standard_normal(len(t) + 1))
    poe(em, r * np.exp(-cai * t), forca, lado)


def pingo(em: float, forca: float, tom: float = 1, lado: float = 0) -> None:
    t = tempo(0.5)
    f = tom * (420 + 900 * np.exp(-(((t - 0.05) / 0.05) ** 2)) * (t < 0.05) + 900 * (t >= 0.05) * np.exp(-(t - 0.05) * 9))
    poe(em, np.sin(2 * np.pi * np.cumsum(f) / TAXA) * np.exp(-11 * t) * np.clip(t / 0.003, 0, 1), forca, lado)


def toque(em: float, forca: float = 0.2) -> None:
    t = tempo(0.06)
    poe(em, (np.sin(2 * np.pi * 1350 * t) + 0.35 * rng.standard_normal(len(t))) * np.exp(-100 * t), forca)


def sopro(em: float, dura: float, forca: float, sobe: bool = True) -> None:
    """Vento curto para o que corre na tela: ruído que abre e fecha."""
    t = tempo(dura)
    r = np.cumsum(rng.standard_normal(len(t)))
    r -= np.convolve(r, np.ones(70) / 70, "same")
    r /= np.max(np.abs(r))
    p = t / dura
    poe(em, r * (p**2 * (1 - p) if sobe else p * (1 - p) ** 2) * 6.75, forca)


def telefone(em: float, dura: float) -> None:
    t = tempo(dura)
    s = (np.sin(2 * np.pi * 1046 * t) + 0.7 * np.sin(2 * np.pi * 1318 * t)) * (0.5 + 0.5 * np.sign(np.sin(2 * np.pi * 21 * t)))
    s = np.convolve(s, np.ones(12) / 12, "same")
    poe(em, s * np.clip(t / 0.01, 0, 1) * np.clip((dura - t) / 0.05, 0, 1), 0.2)


def sino(em: float, f: float, forca: float, cai: float = 3.0, lado: float = 0, partes=((1, 1), (2.76, 0.6), (5.4, 0.35), (8.93, 0.18))) -> None:
    """Metal: parciais fora da série, cada um some mais depressa que o de baixo."""
    t = tempo(2.6)
    s = sum(a * np.sin(2 * np.pi * f * k * t) * np.exp(-cai * k**0.6 * t) for k, a in partes)
    poe(em, s * np.clip(t / 0.0015, 0, 1), forca, lado)


def tique(em: float, forca: float, alto: bool) -> None:
    t = tempo(0.09)
    f = 2900 if alto else 2250
    s = np.sin(2 * np.pi * f * t) * np.exp(-190 * t) + 0.5 * np.sin(2 * np.pi * f * 0.37 * t) * np.exp(-120 * t) + 0.3 * rng.standard_normal(len(t)) * np.exp(-500 * t)
    poe(em, s, forca, 0.2 if alto else -0.2)


def baque(em: float, forca: float) -> None:
    """O carimbo: madeira na mesa e o papel cedendo."""
    t = tempo(0.4)
    s = np.sin(2 * np.pi * (88 * t + 3.2 * (1 - np.exp(-40 * t)))) * np.exp(-17 * t) + 0.5 * np.convolve(rng.standard_normal(len(t)), np.ones(14) / 5, "same") * np.exp(-60 * t)
    poe(em, s, forca)


def papel(em: float, dura: float, forca: float) -> None:
    """A bobina: o serrilhado do papel correndo."""
    t = tempo(dura)
    r = np.diff(rng.standard_normal(len(t) + 1)) * (0.35 + 0.65 * (np.sin(2 * np.pi * 46 * t) > 0.2))
    poe(em, r * np.clip(t / 0.02, 0, 1) * np.clip((dura - t) / 0.05, 0, 1), forca)


def coracao(em: float, forca: float) -> None:
    for d, k in ((0, 1), (0.17, 0.65)):
        bumbo(em + d, forca * k)


def suga(em: float, dura: float, forca: float) -> None:
    """Tudo puxado para um ponto: tom e vento sobem juntos e cortam."""
    t = tempo(dura)
    p = t / dura
    f = 60 * 2 ** (3.6 * p**2.2)
    s = np.sin(2 * np.pi * np.cumsum(f) / TAXA) * 0.5 + 0.3 * np.sin(2 * np.pi * np.cumsum(f * 1.5) / TAXA)
    poe(em, s * p**2.4, forca)
    sopro(em, dura, forca * 0.8)


# 1. Cada coisa da clínica tem o seu som. Só o relógio e um chão baixo por baixo.
cama(0, 7.0, [36, 48], 0.15, 2.5)
for k in range(24):
    tique(k * 0.3, 0.5 if k < 8 else 0.12, k % 2 == 0)
telefone(2.4, 0.42)
telefone(2.94, 0.42)
coracao(3.6, 0.8)
coracao(4.2, 0.8)
sino(4.8, 1568, 0.3, 2.6)
baque(5.4, 1.1)
sopro(5.2, 0.22, 0.1)
papel(6.0, 0.5, 0.14)
for em, f, a in ((6.6, 3950, 0.16), (6.69, 4180, 0.12), (6.8, 3950, 0.07)):
    sino(em, f, a, 5, 0.3, ((1, 1), (1.47, 0.6), (2.09, 0.35)))
for em in (2.4, 3.6, 4.8, 5.4, 6.0, 6.6):
    bumbo(em, 0.38)
    baixo(em, 24, 0.3, 0.5)
# O café frio: cala tudo, a xícara encosta no pires, e uma nota sozinha.
for em, a in ((7.2, 0.14), (7.27, 0.05)):
    sino(em, 2480, a, 9, -0.2, ((1, 1), (1.72, 0.5), (2.61, 0.3)))
tecla(7.5, 57, 0.2, -0.2)
tecla(7.95, 52, 0.15, 0.2)

# 2. Tudo é puxado para a gota.
cama(8.4, 3.0, [45, 52, 60, 64], 0.2, 1.2)
for k in range(6):
    tecla(8.4 + k * 0.3, (57, 60, 64, 69, 72, 76)[k], 0.1 + 0.012 * k, (k - 2.5) / 5)
suga(9.0, 1.75, 0.42)
pingo(10.8, 0.55, 0.7)
bumbo(10.8, 0.5)
cama(10.8, 0.9, [41, 57, 60, 65], 0.3, 0.15)
sopro(11.3, 0.72, 0.2)

ACORDES = [([36, 43], [60, 64, 67, 71]), ([33, 40], [60, 64, 69, 71]), ([29, 36], [60, 65, 69, 72]), ([31, 38], [59, 62, 67, 72])]
FIGURA = [0, 2, 1, 3, 2, 1, 3, 2]


def compasso(em: float, k: int, forca: float, ritmo: float) -> None:
    grave, cima = ACORDES[k % 4]
    cama(em, 2.4, [grave[1] + 12, *cima[:3]], 0.26 * forca)
    for i, j in enumerate(FIGURA):
        tecla(em + i * BATE / 2, cima[j] + 12, (0.12 if i % 4 else 0.17) * forca, [-0.5, 0.3, -0.2, 0.5][i % 4])
    if ritmo:
        for b in (0, 1.5, 2, 3.5):
            baixo(em + b * BATE, grave[0] + (12 if b == 3.5 else 0), 0.3 * ritmo)
        for b in range(4):
            bumbo(em + b * BATE, 0.42 * ritmo)
            chia(em + (b + 0.5) * BATE, 0.1 * ritmo)
        for b in (1, 3):
            chia(em + b * BATE, 0.16 * ritmo, 32, -0.2)


# 3. O produto: a música abre com a tela. Na fala ela dá espaço; do corpo em diante, tudo.
for k, (forca, ritmo) in enumerate(((1, 0.7), (1, 0.8), (0.5, 0.2), (0.45, 0), (0.75, 0.5), (0.95, 0.6), (0.9, 0.5), (1, 0.9), (1, 1), (1, 1), (1, 1.1))):
    compasso(12 + k * 2.4, k, forca, ritmo)
bumbo(12, 0.6)
sino(12, 1046, 0.08, 1.6)
for em, m in ((12.6, 79), (13.5, 76), (14.4, 74), (15.0, 83), (26.40, 88), (28.20, 84), (28.80, 83), (31.20, 79), (31.80, 84), (32.40, 88), (33.60, 81), (34.65, 86), (36.00, 79), (36.60, 83), (37.20, 86), (37.80, 91)):
    tecla(em, m, 0.15, 0.15)
toque(16.2, 0.3)
pingo(16.25, 0.4, 0.9)
# As palavras caem na caixa: a primeira frase com a voz, o resto correndo. Mesma conta de filme.js.
for k in range(35):
    toque(17.95 + (0.32, 0.48, 0.8, 1.36, 1.52, 1.84, 2.6, 2.7, 3.2, 3.32, 3.75)[k] if k < 11 else 22.3 + (k - 11) * 0.054, (0.03 if k < 11 else 0.07) + 0.02 * float(rng.random()))
sopro(23.80, 0.6, 0.1)
pingo(24.00, 0.3, 1.1)
pingo(24.15, 0.25, 1.4)
toque(25.80, 0.3)
suga(25.85, 0.55, 0.2)
bumbo(26.40, 0.7)
baixo(26.40, 24, 0.35, 1.6)
for em in (28.20, 28.80, 29.40, 30.00):
    coracao(em, 0.5)
for k in range(9):
    tique(31.40 + k * 0.15, 0.09, k % 2 == 0)
sopro(33.40, 0.5, 0.12)
papel(33.75, 0.22, 0.08)
sino(34.70, 1318, 0.1, 5)
sino(34.82, 1760, 0.1, 5)
for k in range(4):
    sopro(35.90 + k * BATE, 0.4, 0.16, False)
    bumbo(36.00 + k * BATE, 0.3)

# 4. "Errou?" cala tudo: o vidro tomba, as cápsulas correm, e fica o silêncio.
ANTES = seco.copy()
i, j = int(38.40 * TAXA), int(38.52 * TAXA)
seco[i:j] *= np.linspace(1, 0, j - i)[:, None] ** 2
seco[j:] = 0
sino(39.02, 1180, 0.16, 8, 0, ((1, 1), (2.31, 0.5), (4.2, 0.3)))
baque(39.02, 0.5)
for k in range(46):
    em = 38.95 + 1.35 * float(rng.random()) ** 1.5
    sino(em, 2100 + 1500 * float(rng.random()), 0.045 * (1 - (em - 38.90) / 1.9), 34, float(rng.random()) - 0.4, ((1, 1), (1.6, 0.5)))
cama(39.60, 1.2, [33, 45], 0.12, 0.8)

# "Desfaz.": o tombo e a própria música, tocados ao contrário, freando até parar.
fonte = (seco + 0.55 * np.roll(ANTES, int(3.6 * TAXA), axis=0))[int(38.70 * TAXA) : int(42.00 * TAXA)][::-1]
p = np.arange(int(1.62 * TAXA)) / (1.62 * TAXA)
onde = (1 - (1 - p) ** 1.9) * (len(fonte) - 1)
fita = fonte[onde.astype(int)] * (np.clip(p / 0.06, 0, 1) * np.clip((1 - p) / 0.12, 0, 1))[:, None]
toque(41.08, 0.35)
j = int(41.10 * TAXA)
seco[j : j + len(fita)] += fita * 0.75
bumbo(41.10, 0.5)
sopro(41.20, 1.5, 0.14)
pingo(42.65, 0.35, 0.8)
sino(42.67, 2100, 0.07, 9)

# 5. A gota se junta, o acorde abre, e o filme termina quieto.
sopro(43.20, 0.95, 0.16)
pingo(44.20, 0.6, 0.75)
bumbo(44.20, 0.6)
baixo(44.20, 36, 0.35, 2.6)
cama(44.20, 4.6, [36, 48, 55, 64, 67, 71, 74], 0.5, 0.2)
for k, m in enumerate((72, 79, 83, 86, 91)):
    tecla(44.70 + k * 0.15, m, 0.16, (-1) ** k * 0.4)
tecla(46.80, 84, 0.1, 0.2)
tecla(47.40, 79, 0.08, -0.2)

# Sala: ruído que some, sem grave nem agudo demais.
t = tempo(2.2)
molhado = np.zeros_like(seco)
for c in (0, 1):
    r = rng.standard_normal(len(t)) * np.exp(-3 * t)
    r = np.convolve(r, np.ones(9) / 9, "same")
    r -= np.convolve(r, np.ones(200) / 200, "same")
    n = len(seco) + len(r)
    molhado[:, c] = np.fft.irfft(np.fft.rfft(seco[:, c], n) * np.fft.rfft(r / np.sqrt(np.sum(r**2)), n), n)[: len(seco)]
x = (seco + 0.3 * molhado)[:N]
x[-int(1.8 * TAXA) :] *= np.linspace(1, 0, int(1.8 * TAXA))[:, None]
x = np.tanh(x / np.percentile(np.abs(x), 99.9) * 1.05) * 0.62

# A voz: cada frase sai de voz/ (voz.py) cortada pelas letras e entra na batida; a música se abaixa debaixo dela.
fala = np.zeros(N)


def diz(nome: str, trecho_: str, em: float, forca: float = 1) -> None:
    a = json.loads((VOZ / f"{nome}.json").read_text())
    texto = "".join(a["characters"])
    i = texto.index(trecho_)
    f = i + len(trecho_) - 1
    de, ate = a["character_start_times_seconds"][i], a["character_end_times_seconds"][f]
    # Um respiro de cada lado, sem invadir a palavra vizinha.
    de = max(de - 0.04, a["character_end_times_seconds"][i - 2] if i > 1 else 0)
    ate = min(ate + 0.12, a["character_start_times_seconds"][f + 2] if f + 2 < len(texto) else ate + 0.12)
    cru = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", VOZ / f"{nome}.mp3", "-f", "f32le", "-ac", "1", "-ar", str(TAXA), "-"], capture_output=True, check=True).stdout
    v = np.frombuffer(cru, "<f4")[int(de * TAXA) : int(ate * TAXA)].astype(float)
    b = int(0.012 * TAXA)
    v[:b] *= np.linspace(0, 1, b)
    v[-3 * b :] *= np.linspace(1, 0, 3 * b)
    alto = np.abs(v) > 0.1 * np.max(np.abs(v))
    v *= 0.17 * forca / np.sqrt(np.mean(v[alto] ** 2))
    i = int(em * TAXA)
    fala[i : i + len(v)] += v[: N - i]


if (VOZ / "coisas.json").exists():
    for nome, texto, em in (
        ("coisas", "A clínica é a hora.", 0.15), ("coisas", "O telefone.", 2.32), ("coisas", "A consulta.", 3.52),
        ("pressa", "A campainha.", 4.7), ("pressa", "O carimbo.", 5.33), ("pressa", "O recibo.", 5.94), ("pressa", "O caixa.", 6.56), ("coisas", "O café frio.", 7.42),
        ("gota", "Tudo isso", 8.65), ("gota", "cabe numa gota.", 10.8), ("dia", "Seu dia,", 12.8), ("dia", "pronto.", 13.62),
        ("ela", "Você fala.", 16.95), ("ela", "A Silvea escreve.", 22.2), ("ela", "Ela sugere.", 24.42), ("ela", "Você decide.", 25.24),
        ("corpo", "O corpo mostra", 26.92), ("corpo", "onde dói.", 28.22), ("corpo", "Dente por dente.", 31.4), ("corpo", "Papel pronto.", 33.75), ("corpo", "Paciente avisado.", 34.65),
        ("areas", "A agenda.", 35.98), ("areas", "O caixa.", 36.58), ("areas", "O estoque.", 37.16), ("areas", "A direção.", 37.76),
        ("erro", "Errou?", 39.0), ("desfaz", "Desfaz.", 41.12), ("fim", "Silvea.", 44.7), ("fim", "A clínica inteira, numa gota.", 45.75),
    ):
        diz(nome, texto, em)
    diz("dita", "Dor no ombro direito há três semanas, pior à noite.", 17.95, 0.85)
    # Envelope: desce depressa, volta devagar.
    passo = TAXA // 100
    nivel = np.array([np.max(np.abs(fala[i : i + passo])) for i in range(0, N, passo)])
    abaixa, agora = np.zeros(len(nivel)), 0.0
    for i in range(len(nivel)):
        alvo = min(1.0, np.max(nivel[i : i + 8]) / 0.08)
        agora += (alvo - agora) * (0.3 if alvo > agora else 0.05)
        abaixa[i] = agora
    g = np.interp(np.arange(N), np.arange(len(abaixa)) * passo, 1 - 0.58 * abaixa)
    # Tira o ronco da voz, para ela não brigar com o grave da música.
    e = np.fft.rfft(fala)
    h = np.fft.rfftfreq(N, 1 / TAXA)
    fala = np.fft.irfft(e * np.clip((h - 60) / 40, 0, 1), N)
    x = x * g[:, None] + fala[:, None]
    x = np.tanh(x * 1.35) * 0.9


def grava(nome: str, som: np.ndarray) -> None:
    with wave.open(str(Path(__file__).with_name(nome)), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(TAXA)
        w.writeframes((som * 32767).astype("<i2").tobytes())


grava("som.wav", x)
