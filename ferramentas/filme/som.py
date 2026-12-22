"""O som do filme, feito por conta: nenhuma gravação de terceiros. python som.py escreve som.wav (precisa de numpy).
100 batidas por minuto: um compasso dura 2,4 s, e todo corte do filme cai num compasso."""
import wave
from pathlib import Path

import numpy as np

TAXA, DURA, BATE = 44100, 66.0, 0.6
N = int(TAXA * DURA)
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


# O dia que nasce: uma nota por horário, e o telefone por cima.
for k, m in enumerate((60, 64, 67, 71, 74, 76, 79, 83)):
    tecla(0.2 + k * 0.2, m, 0.15, (k - 3.5) / 7)
cama(0.2, 2.2, [48, 55, 64], 0.2)
telefone(2.4, 0.45)
telefone(3.0, 0.42)
sopro(3.35, 1.1, 0.13)
pingo(3.75, 0.35)
for k in range(8):
    chia(4.2 + k * 0.075, 0.05 + k * 0.01)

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


# Do dia inteiro na linha até a pergunta. A consulta respira, com menos ritmo.
for k in range(16):
    em = 4.8 + k * 2.4
    compasso(em, k, 1 if k < 9 or k > 13 else 0.8, [0.45, 0.8, 1, 1, 1, 1, 1, 1, 1, 0, 0.45, 0.6, 0.6, 0.8, 1, 1][k])
MELODIA = [(9.6, 79), (10.5, 76), (11.4, 74), (14.4, 83), (15.3, 79), (16.2, 81), (17.4, 84), (19.2, 79), (20.4, 84), (22.8, 83), (24.0, 79), (25.0, 86), (34.4, 79), (35.4, 83), (36.0, 86), (38.4, 84), (39.6, 81), (40.8, 88)]
for em, m in MELODIA:
    tecla(em, m, 0.15, 0.15)

# O que as mãos fazem.
for em in (11.1, 12.3, 15.0, 16.2, 17.4, 22.8, 23.6, 24.2, 25.0, 32.7, 33.9):
    toque(em)
for k in range(9):
    chia(28.95 + k * 0.22, 0.05, 160)
sopro(12.75, 0.7, 0.1, False)
pingo(12.95, 0.32, 0.8)
pingo(17.6, 0.32, 1.2)
toque(20.4)
for k in range(5):
    pingo(20.5 + k * 0.11, 0.16 + 0.03 * k, 0.7 + k * 0.14, (k - 2) * 0.25)
for k, m in enumerate((79, 84, 88)):
    tecla(25.05 + k * 0.08, m, 0.1, 0.3)
pingo(31.3, 0.25, 1.1)
for k in range(4):
    sopro(38.4 + k * 0.2, 0.4, 0.13, False)
for em in (9.35, 14.1, 18.9, 26.1, 38.1):
    sopro(em, 0.6, 0.07)

# "Errou?" cala tudo: fica um pulso só.
ANTES = seco.copy()
i, j = int(43.2 * TAXA), int(43.5 * TAXA)
seco[i:j] *= np.linspace(1, 0, j - i)[:, None] ** 2
seco[j:] = 0
for k in range(4):
    bumbo(43.8 + k * 1.2, 0.3)
    bumbo(44.0 + k * 1.2, 0.18)
cama(43.8, 4.2, [45, 52], 0.16, 1.5)
for em in (45.0, 46.0, *(47.1 + k * 0.15 for k in range(4))):
    toque(em, 0.14)
toque(48.0, 0.3)

# "Desfaz.": o próprio filme, tocado ao contrário, freando até parar.
trilha = ANTES[int(33.6 * TAXA) : int(43.2 * TAXA)][::-1]
p = np.arange(int(2.35 * TAXA)) / (2.35 * TAXA)
onde = (1 - (1 - p) ** 2.4) * (len(trilha) - 1)
fita = trilha[onde.astype(int)] * (np.clip(p / 0.08, 0, 1) * np.clip((1 - p) / 0.12, 0, 1))[:, None]
j = int(50.15 * TAXA)
seco[j : j + len(fita)] += fita * 0.85
bumbo(48.6, 0.5)
baixo(48.6, 33, 0.3, 1.8)
cama(48.6, 1.4, [45, 57, 64], 0.2, 0.15)
pingo(48.85, 0.2, 0.9)
pingo(48.98, 0.2, 1.1)
sopro(50.2, 2.2, 0.12)
pingo(51.26, 0.25, 0.8)
pingo(52, 0.25, 0.65)

# Volta tudo, em paz, e o dia fecha.
compasso(52.8, 0, 1, 0.6)
pingo(53.3, 0.35)
compasso(55.2, 2, 1, 1)
compasso(57.6, 3, 1, 0.8)
sopro(55.1, 1.0, 0.1)
toque(56.8)
toque(58.2, 0.26)
for k, m in enumerate((72, 76, 79, 84, 88, 91)):
    tecla(58.45 + k * 0.075, m, 0.17, (-1) ** k * 0.4)
sopro(60.5, 1.0, 0.13)
pingo(61.85, 0.45)
cama(61.8, 4.4, [36, 48, 55, 64, 67, 71, 74], 0.5, 0.2)
baixo(61.8, 36, 0.35, 2.5)
for k, m in enumerate((72, 79, 83, 86, 91)):
    tecla(62.4 + k * 0.15, m, 0.16, (-1) ** k * 0.4)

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
x[-int(1.4 * TAXA) :] *= np.linspace(1, 0, int(1.4 * TAXA))[:, None]
x = np.tanh(x / np.percentile(np.abs(x), 99.9) * 1.05) * 0.62


def grava(nome: str, som: np.ndarray) -> None:
    with wave.open(str(Path(__file__).with_name(nome)), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(TAXA)
        w.writeframes((som * 32767).astype("<i2").tobytes())


grava("som.wav", x)

# O corte em pé usa a mesma trilha, emendada em começo de compasso: (de, até) no filme deitado.
VIRA = int(0.03 * TAXA)
sobe = np.linspace(0, 1, VIRA)[:, None]
junto = np.zeros((0, 2))
for de, ate in ((2.4, 4.8), (12.0, 19.2), (43.2, 55.2), (60.6, 66.0)):
    n = round((ate - de) * TAXA) + VIRA
    pedaco = x[round(de * TAXA) :][:n].copy()
    pedaco = np.pad(pedaco, ((0, n - len(pedaco)), (0, 0)))
    if len(junto):
        junto[-VIRA:] = junto[-VIRA:] * (1 - sobe) + pedaco[:VIRA] * sobe
        pedaco = pedaco[VIRA:]
    junto = np.concatenate((junto, pedaco))
junto[:VIRA] *= sobe
grava("som-em-pe.wav", junto[: int(27 * TAXA)])
