"""O som do filme, feito por conta: nenhuma gravação de terceiros. python som.py escreve som.wav (precisa de numpy)."""
import wave
from pathlib import Path

import numpy as np

TAXA, DURA = 44100, 51.8
N = int(TAXA * DURA)
rng = np.random.default_rng(7)
seco = np.zeros((N + TAXA * 4, 2))


def nota(meio: float) -> float:
    return 440 * 2 ** ((meio - 69) / 12)


def poe(em: float, som: np.ndarray, forca: float, lado: float = 0) -> None:
    i = int(em * TAXA)
    f = min(len(som), len(seco) - i)
    seco[i : i + f, 0] += som[:f] * forca * (1 - lado) ** 0.5
    seco[i : i + f, 1] += som[:f] * forca * (1 + lado) ** 0.5


def cama(em: float, dura: float, notas: list[int], forca: float) -> None:
    t = np.arange(int((dura + 1.6) * TAXA)) / TAXA
    vai = np.clip(t / 1.4, 0, 1) ** 2 * np.clip((dura + 1.6 - t) / 1.8, 0, 1) ** 2
    for k, m in enumerate(notas):
        f = nota(m)
        s = sum(np.sin(2 * np.pi * f * d * t + k) / 3 for d in (0.9985, 1, 1.0016))
        s += 0.18 * np.sin(4 * np.pi * f * t) + 0.05 * np.sin(6 * np.pi * f * t)
        poe(em, s * vai, forca / len(notas), (k % 3 - 1) * 0.5)


def tecla(em: float, m: float, forca: float, lado: float = 0) -> None:
    t = np.arange(int(1.8 * TAXA)) / TAXA
    f = nota(m)
    s = np.sin(2 * np.pi * f * t) * np.exp(-3.2 * t) + 0.35 * np.sin(2 * np.pi * f * 2.01 * t) * np.exp(-6 * t)
    poe(em, s * np.clip(t / 0.004, 0, 1), forca, lado)


def pingo(em: float, forca: float) -> None:
    t = np.arange(int(0.5 * TAXA)) / TAXA
    f = 420 + 900 * np.exp(-((t - 0.05) / 0.05) ** 2) * (t < 0.05) + 900 * (t >= 0.05) * np.exp(-(t - 0.05) * 9)
    poe(em, np.sin(2 * np.pi * np.cumsum(f) / TAXA) * np.exp(-11 * t) * np.clip(t / 0.003, 0, 1), forca)


def toque(em: float) -> None:
    t = np.arange(int(0.05 * TAXA)) / TAXA
    poe(em, (np.sin(2 * np.pi * 1500 * t) + 0.4 * rng.standard_normal(len(t))) * np.exp(-110 * t), 0.16)


ACORDES = [[45, 57, 64, 67, 72], [41, 53, 60, 64, 69], [48, 55, 60, 64, 71], [43, 55, 59, 62, 69]]
for i in range(9):
    cama(4.0 + i * 3.8, 3.8, ACORDES[i % 4], 0.30)
# Um arpejo leve, que entra depois da agenda.
passo = 3.8 / 8
for i in range(int((39.0 - 7.8) / passo)):
    a = ACORDES[int(1 + i // 8) % 4]
    tecla(7.8 + i * passo, a[1 + (i * 3) % 4] + 12, 0.075 if i % 8 else 0.12, [-0.5, 0.3, -0.2, 0.5][i % 4])
pingo(3.74, 0.5)
for em in (8.15, 9.95):
    toque(em)
tecla(10.1, 84, 0.16)
for i, em in enumerate((14.0, 14.8, 15.6, 16.4)):
    tecla(em, [76, 79, 81, 84][i], 0.07)

# As folhas subindo, e o selo da assinatura.
for k in range(5):
    tecla(31.95 + k * 0.1, [64, 67, 72, 76, 79][k], 0.09, (k - 2) * 0.3)
pingo(34.35, 0.3)

# "Errou?" cala tudo; "Desfaz" toca o filme ao contrário.
i, j = int(37.8 * TAXA), int(39.3 * TAXA)
seco[i:j] *= np.linspace(1, 0, j - i)[:, None] ** 2
seco[j:] = 0
trilha = seco[int(11.6 * TAXA) : int(31.8 * TAXA)][::-1]
p = np.arange(int(3.1 * TAXA)) / (3.1 * TAXA)
onde = (1 - (1 - p) ** 2.6) * (len(trilha) - 1)
fita = trilha[onde.astype(int)] * (np.sin(np.pi * np.clip(p * 1.02, 0, 1)) ** 0.5)[:, None]
seco[j : j + len(fita)] += fita * 0.75
tecla(42.45, 79, 0.2)
tecla(42.55, 84, 0.16)
cama(43.4, 4.0, ACORDES[1], 0.3)
pingo(47.3, 0.4)
cama(47.4, 3.4, [36, 48, 55, 64, 67, 74], 0.42)
for k, m in enumerate((72, 76, 79, 86)):
    tecla(48.3 + k * 0.13, m, 0.13, (-1) ** k * 0.4)

# Sala: ruído que some, sem grave nem agudo demais.
t = np.arange(int(2.4 * TAXA)) / TAXA
molhado = np.zeros_like(seco)
for c in (0, 1):
    r = rng.standard_normal(len(t)) * np.exp(-2.6 * t)
    r = np.convolve(r, np.ones(9) / 9, "same")
    n = len(seco) + len(r)
    molhado[:, c] = np.fft.irfft(np.fft.rfft(seco[:, c], n) * np.fft.rfft(r / np.sqrt(np.sum(r**2)), n), n)[: len(seco)]
x = (seco + 0.32 * molhado)[:N]
x[-TAXA:] *= np.linspace(1, 0, TAXA)[:, None]
x = np.tanh(x / np.max(np.abs(x)) * 1.25) * 0.72
with wave.open(str(Path(__file__).with_name("som.wav")), "wb") as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(TAXA)
    w.writeframes((x * 32767).astype("<i2").tobytes())
