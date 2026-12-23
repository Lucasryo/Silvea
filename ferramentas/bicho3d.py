"""Esculpe o cao e o gato em 3D: pele, ossos e orgaos. Tudo aqui e forma nossa, sem malha de ninguem.

Uso: python ferramentas/bicho3d.py [cao|gato] [--rascunho PASTA]
Precisa de: numpy scipy scikit-image numba trimesh embreex fast_simplification
As medidas do cao saem da prancha do esqueleto de Ellenberger e Baum, em dominio publico (ver modelo/ORIGEM.md).
A folha de desenho e a da prancha: para a direita e a cauda, para baixo e o chao, 1000 pontos por unidade da cena.
A malha guarda so a metade esquerda (x positivo) do que e igual dos dois lados; a tela faz o espelho.
"""
import sys, json, struct, collections
from pathlib import Path
import numpy as np, trimesh, scipy.sparse as sp, fast_simplification as fs
from numba import njit
from scipy.interpolate import PchipInterpolator
from skimage.measure import marching_cubes

AQUI = Path(__file__).parent
CHAO, MEIO = 970., 640.

# ---------------------------------------------------------------- massinha
@njit(fastmath=True, cache=True)
def _varre(D, lo, h, A, B, RA, RB, X, folga):
    """tubo de corte oval por uma lista de trechos; R = lado, para N, contra N. Cada trecho so olha a propria caixa"""
    nx, ny, nz = D.shape; D[:] = 1e3
    for s in range(len(A)):
        T = B[s] - A[s]; L = np.sqrt((T ** 2).sum())
        if L < 1e-6: continue
        T = T / L; x = X - T * (X @ T); x = x / np.sqrt((x ** 2).sum()); n = np.cross(T, x)
        r = max(RA[s].max(), RB[s].max()) + folga; q0 = np.empty(3, np.int64); q1 = np.empty(3, np.int64)
        for c in range(3): q0[c] = max(0, int(np.floor((min(A[s, c], B[s, c]) - r - lo[c]) / h))); q1[c] = min(D.shape[c], int(np.ceil((max(A[s, c], B[s, c]) + r - lo[c]) / h)) + 1)
        for i in range(q0[0], q1[0]):
            ax = lo[0] + i * h - A[s, 0]
            for j in range(q0[1], q1[1]):
                ay = lo[1] + j * h - A[s, 1]
                for k in range(q0[2], q1[2]):
                    az = lo[2] + k * h - A[s, 2]
                    u = ax * T[0] + ay * T[1] + az * T[2]; v = min(max(u, 0.), L); f = v / L; e = u - v
                    a = ax * x[0] + ay * x[1] + az * x[2]; b = ax * n[0] + ay * n[1] + az * n[2]
                    rx = RA[s, 0] * (1 - f) + RB[s, 0] * f; r1 = RA[s, 1] * (1 - f) + RB[s, 1] * f; r2 = RA[s, 2] * (1 - f) + RB[s, 2] * f; rn = r1 if b > 0 else r2; re = min(rx, r1, r2)
                    p, q, w = a / rx, b / rn, e / re; k0 = np.sqrt(p * p + q * q + w * w); p /= rx; q /= rn; w /= re; k1 = np.sqrt(p * p + q * q + w * w)
                    g = k0 * (k0 - 1) / k1 if k1 > 1e-9 else -re
                    if g < D[i, j, k]: D[i, j, k] = g

class Massa:
    """um campo de distancia numa caixa, em pontos da folha: x do meio para a esquerda do bicho, y para baixo, z para a cauda"""
    def __init__(s, x, y, z, h, inteiro=False):
        s.h = h; s.lo = np.array([x[0] if inteiro else 0., y[0], z[0]], float); s.n = [int(np.ceil((b - a) / h)) + 1 for a, b in ((s.lo[0], x[1]), y, z)]
        s.f = np.full(s.n, 1e3, 'f4')
    def caixa(s, lo, hi):
        a = np.maximum(0, np.floor((lo - s.lo) / s.h).astype(int)); b = np.minimum(s.n, np.ceil((hi - s.lo) / s.h).astype(int) + 1); return tuple(slice(p, max(p, q)) for p, q in zip(a, b))
    def eixos(s, c=None):
        c = c or tuple(slice(0, n) for n in s.n); return np.meshgrid(*[s.lo[i] + np.arange(c[i].start, c[i].stop) * s.h for i in range(3)], indexing='ij', sparse=True)
    def poe(s, p, k=0., tira=False, passos=10, lado=(1., 0., 0.), reto=False):
        """p: linhas (z, y, x, lado, cima[, baixo]) pela folha. k e quanto derrete na massa que ja esta la"""
        p = np.array([list(l) + [l[4]] * (6 - len(l)) for l in p], float); p = np.c_[p[:, 2], p[:, 1], p[:, 0], p[:, 3:]]
        if len(p) == 1: p = np.vstack([p, p + np.array([0, 0, .02, 0, 0, 0])])
        elif len(p) > 2 and not reto:
            t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[:, :3], axis=0), axis=1))]; p = PchipInterpolator(t, p)(np.unique(np.r_[t, np.linspace(0, t[-1], (len(p) - 1) * passos + 1)]))
        r = p[:, 3:].max(); c = s.caixa(p[:, :3].min(0) - r - k - 3 * s.h, p[:, :3].max(0) + r + k + 3 * s.h)
        if any(q.stop <= q.start for q in c): return s
        D = np.empty([q.stop - q.start for q in c], 'f4'); lo = s.lo + np.array([q.start for q in c]) * s.h
        _varre(D, lo, s.h, p[:-1, :3].copy(), p[1:, :3].copy(), p[:-1, 3:].copy(), p[1:, 3:].copy(), np.array(lado, float), k + 3 * s.h); s.junta(D, c, k, tira); return s
    def bola(s, c, r, olha, k=0., tira=False, gira=0.):
        """elipsoide virado para um lado. c: (z, y, x); r: (largura, altura, fundo); olha: para onde aponta o fundo, (x, y, z)"""
        c = np.array([c[2], c[1], c[0]], float); w = np.array(olha, float); w /= np.linalg.norm(w); a = np.cross([0., 1., 0.], w); a /= np.linalg.norm(a); b = np.cross(w, a); g = np.radians(gira); a, b = a * np.cos(g) + b * np.sin(g), b * np.cos(g) - a * np.sin(g)
        R = max(r) + k + 3 * s.h; q = s.caixa(c - R, c + R)
        if any(i.stop <= i.start for i in q): return s
        X = [e - c[i] for i, e in enumerate(s.eixos(q))]; u, v, z = [X[0] * e[0] + X[1] * e[1] + X[2] * e[2] for e in (a, b, w)]
        k0 = np.sqrt((u / r[0]) ** 2 + (v / r[1]) ** 2 + (z / r[2]) ** 2); k1 = np.sqrt((u / r[0] ** 2) ** 2 + (v / r[1] ** 2) ** 2 + (z / r[2] ** 2) ** 2); s.junta(k0 * (k0 - 1) / np.maximum(k1, 1e-6), q, k, tira); return s
    def junta(s, D, c, k, tira=False):
        a = s.f[c]
        if tira: q = np.maximum(k - np.abs(a + D), 0) / k if k else 0; s.f[c] = np.maximum(a, -D) + (q * q * k / 4 if k else 0)
        else: q = np.maximum(k - np.abs(a - D), 0) / k if k else 0; s.f[c] = np.minimum(a, D) - (q * q * k / 4 if k else 0)
    def malha(s, nivel=0.):
        v, f, _, _ = marching_cubes(s.f, nivel, spacing=(s.h,) * 3); m = trimesh.Trimesh(v + s.lo, f, process=False); return m

# ---------------------------------------------------------------- medidas
def nota(s, a1, a3, a5, a7, a9): return float(np.interp(s, [1, 3, 5, 7, 9], [a1, a3, a5, a7, a9]))
# Linha de um tubo: (z, y, x, lado, r1, r2). Desenhado da cabeca para a cauda, r1 e para baixo e r2 para cima.
# Desenhado de cima para baixo, r1 e para a frente e r2 para tras.

def tronco(M, P, s, k=0):
    """P: z, alto, baixo, meia largura; por nota: quanto o baixo desce e quanto a largura cresce"""
    l = []
    for z, a, b, w, db, dw, da in P:
        a = a - np.interp(s, [1, 3, 5, 7, 9], da); b = b + np.interp(s, [1, 3, 5, 7, 9], db); w = w + np.interp(s, [1, 3, 5, 7, 9], dw)
        c = a + (b - a) * .46; l.append((z, c, 0, w, b - c, c - a))
    return M.poe(l, k, passos=8)

def pata(M, z, y, x, e, k, tras=False, gato=False):
    """quatro dedos, a almofada e o calcanhar da mao. (z, y) e a junta dos dedos"""
    c = CHAO
    for i, (dx, dz, r) in enumerate(((-.52, 0, 1.), (.52, 0, 1.), (-1.42, 17, .9), (1.42, 17, .9))):
        q = 11.5 * e * r; X = x + dx * 12.5 * e; Z = z + dz * e
        M.poe([(Z - 2 * e, y - 8 * e, X * .7 + x * .3, q * .95, q * .95), (Z - 19 * e, y + 6 * e, X, q * 1.0, q * 1.02), (Z - 32 * e, c - 15 * e, X, q * 1.06, q * 1.12), (Z - 43 * e, c - 9.5 * e, X, q * .86, q * .80)], k)
    M.poe([(z - 14 * e, c - 11 * e, x, 17 * e, 10 * e), (z + 6 * e, c - 11 * e, x, 15 * e, 10 * e)], k * 1.4)

def pele_cao(h, s=5., caixa=((0, 190), (55, 985), (15, 1290))):
    M = Massa(*caixa, h)
    f = lambda *a: nota(s, *a)
    ma = f(-7, -3, 0, 1, 2); go = f(-2, -1, 0, 5, 13)    # musculo que se perde, gordura que se ganha
    tronco(M, [
        (326, 412, 506, 44, (-3, -1, 0, 4, 10), (-5, -2, 0, 5, 12), (-2, -1, 0, 1, 3)),
        (368, 345, 562, 74, (-3, -1, 0, 4, 12), (-9, -4, 0, 6, 16), (-6, -2, 0, 2, 8)),
        (430, 303, 598, 95, (-8, -4, 0, 6, 16), (-22, -12, 0, 8, 22), (-10, -4, 0, 3, 10)),
        (520, 309, 610, 108, (-14, -7, 0, 9, 24), (-23, -13, 0, 10, 30), (-13, -6, 0, 4, 12)),
        (610, 314, 603, 111, (-19, -10, 0, 16, 38), (-23, -13, 0, 12, 38), (-14, -7, 0, 5, 13)),
        (700, 313, 577, 104, (-32, -17, 0, 28, 62), (-22, -12, 0, 16, 48), (-16, -8, 0, 5, 14)),
        (780, 308, 541, 87, (-44, -20, 0, 42, 92), (-27, -13, 0, 26, 63), (-16, -8, 0, 6, 15)),
        (850, 304, 511, 77, (-50, -22, 0, 46, 98), (-29, -12, 0, 29, 65), (-16, -8, 0, 6, 15)),
        (920, 306, 496, 77, (-32, -15, 0, 28, 64), (-22, -10, 0, 14, 38), (-13, -6, 0, 5, 14)),
        (985, 326, 466, 67, (-10, -5, 0, 10, 24), (-10, -5, 0, 7, 20), (-3, -1, 0, 4, 13)),
        (1022, 352, 432, 40, (0, 0, 0, 2, 6), (-6, -3, 0, 4, 12), (-1, 0, 0, 3, 10))], s)
    # pescoco e peito
    M.poe([(246, 206, 0, 48 + ma + go * .7, 60 + go * .6, 50 + ma * .5), (282, 262, 0, 57 + ma + go, 80 + go, 66 + ma), (330, 334, 0, 66 + ma + go, 90 + go, 76 + ma), (405, 402, 0, 78 + ma + go, 116 + go * .5, 94 + ma)], 46)
    M.poe([(328, 455, 0, 46 + ma, 46, 46), (376, 520, 0, 52 + ma, 50, 56)], 48)
    # espadua, braco, triceps
    M.poe([(428, 326, 44, 20 + ma * .6 + go * .6, 44, 36), (400, 402, 66, 28 + ma * .8 + go * .5, 54 + ma, 50 + ma), (376, 470, 76, 30 + ma * .7 + go * .3, 42 + ma, 50 + ma)], 32)
    M.poe([(374, 470, 77, 27 + ma * .7, 34 + ma, 44), (398, 550, 78, 27 + ma * .6 + go * .3, 37 + ma * .7, 38), (424, 630, 75, 23 + ma * .3 + go * .25, 27, 27)], 30)
    M.poe([(448, 408, 74, 26 + ma * .8 + go * .4, 42, 46 + ma), (454, 505, 80, 25 + ma * .8 + go * .3, 42, 42 + ma), (450, 595, 77, 18 + ma * .3 + go * .2, 32, 26), (450, 630, 75, 12, 18, 14)], 26)
    # antebraco, carpo, mao
    M.poe([(424, 632, 74, 25.5 + go * .3 + ma * .3, 30, 30), (420, 694, 72, 22.5 + go * .35 + ma * .4, 27, 28 + ma * .4), (418, 774, 70, 18 + go * .2 + ma * .2, 21, 20), (420, 842, 69, 18.5, 21, 18), (412, 888, 69, 18, 18.5, 17), (404, 920, 69, 19, 18, 18)], 18)
    M.poe([(438, 848, 69, 8, 8, 9)], 14)
    pata(M, 400, 924, 70, 1.14, 7)
    # coxa: massa de dentro da garupa ate o joelho, com o posterior atras
    M.poe([(918, 372, 50, 36 + ma * .9 + go * .6, 58 + ma, 62 + ma), (910, 455, 66, 43 + ma + go * .5, 64 + ma + go * .2, 68 + ma), (896, 545, 79, 36 + ma * .7 + go * .4, 50 + ma * .7 + go * .2, 54 + ma), (902, 606, 82, 28 + ma * .3 + go * .2, 38, 40)], 32)
    M.poe([(1000, 392, 46, 30 + ma * .8 + go * .5, 40, 36 + ma * .4), (986, 480, 60, 34 + ma + go * .4, 46, 42 + ma * .7), (962, 572, 71, 28 + ma * .6 + go * .3, 38, 36 + ma * .3), (950, 646, 74, 20, 26, 25)], 30)
    # perna, tendao, jarrete, metatarso
    M.poe([(904, 604, 81, 27 + ma * .3 + go * .15, 33, 40), (934, 676, 76, 23 + ma * .4 + go * .2, 29, 36 + ma * .4), (978, 750, 71, 17.5 + ma * .1, 22, 22), (1012, 806, 69, 16, 19, 18)], 24)
    M.poe([(966, 664, 74, 13, 14, 14 + ma * .3), (1008, 730, 70, 9, 10, 9), (1035, 782, 68, 11, 12, 11)], 18)
    M.poe([(1034, 784, 68, 12, 13, 11), (1024, 830, 68, 15.5, 18, 15), (1014, 886, 68, 16, 17, 15), (1002, 922, 68, 18, 17, 17)], 16)
    pata(M, 998, 925, 69, 1.08, 7)
    # prega do flanco, da barriga para o joelho
    M.poe([(838, 486 + f(-34, -14, 0, 16, 40), 46, 12, 18, 18), (872, 550 + f(-6, -2, 0, 4, 10), 68, 10, 20, 18)], 46)
    # cauda, com o fim virando de leve para cima
    c = 1 + go * .012 + ma * .012
    M.poe([(996, 344, 0, 27 * c, 28 * c, 25 * c), (1046, 372, 0, 21 * c, 22 * c, 20 * c), (1102, 430, 0, 18, 20, 18.5), (1150, 506, 0, 15.5, 19, 16), (1194, 572, 0, 12, 16, 12), (1236, 608, 0, 8, 11, 8), (1264, 616, 0, 4, 5.5, 4)], 32, passos=10)
    if s > 6: M.poe([(985, 332, 0, 44, 20, 20 + go)], 40)
    cabeca_cao(M, ma, go); a_vista(M, 'cao', s)
    return M

def cabeca_cao(M, ma, go):
    # cranio, testa, focinho reto, mandibula, bochecha
    M.poe([(266, 186, 0, 50, 56, 46), (228, 160, 0, 60, 56, 44), (192, 160, 0, 57, 50, 38), (164, 174, 0, 46, 40, 30)], 40)
    M.poe([(180, 190, 0, 48, 38, 25), (144, 200, 0, 38, 36, 24), (106, 206, 0, 34.5, 34, 23), (76, 210, 0, 32, 30, 22), (62, 212, 0, 28, 25, 19)], 20)
    M.poe([(234, 216, 26, 30 + go * .5, 36, 36), (204, 216, 34, 25 + go * .4, 30, 28)], 28)
    M.poe([(228, 240, 0, 44, 22, 28), (172, 248, 0, 35, 16, 22), (124, 250, 0, 28, 14, 18), (88, 246, 0, 22, 13, 14)], 14)
    # beicos: caem de leve e deixam a boca marcada
    M.poe([(78, 224, 17, 15, 18, 13), (118, 233, 23, 14, 19, 15), (160, 236, 30, 14, 17, 17)], 14)
    M.poe([(56, 228, 8, 17, 12, 10), (74, 234, 13, 17, 12, 12)], 10)
    M.poe([(60, 243, 14, 3, 2, 2), (82, 248, 33, 3.6, 2.3, 2.3), (126, 256, 41, 3.8, 2.4, 2.4), (166, 252, 48, 5, 2.6, 2.6), (188, 240, 53, 3.4, 2, 2)], 7, tira=True)
    M.poe([(43, 226, 0, 2.2, 5, 3), (49, 238, 0, 2, 4, 3)], 5, tira=True)
    # sobrancelha, orbita e palpebras
    M.poe([(196, 154, 36, 15, 11, 9), (170, 158, 30, 10, 8, 8)], 18)
    M.bola((158, 186, 50), (22, 15, 13), (.62, 0, -.78), 15, True)
    M.bola((164, 182, 38), (15, 15, 15), (.62, 0, -.78), 5)
    M.bola((153, 183, 47), (12.5, 8.6, 12), (.62, .1, -.78), 2.5, True, gira=6)
    # orelha caida: uma raiz deitada no alto do lado e a aba, que desce rente ao rosto
    M.poe([(240, 140, 34, 13, 22, 24), (238, 142, 58, 10, 28, 28)], 14, lado=(0., 1., 0.))
    M.poe([(238, 144, 64, 9, 24, 24), (233, 172, 74, 7.5, 35, 33), (224, 210, 77, 6.5, 34, 31), (214, 240, 74, 5.5, 22, 22), (209, 256, 72, 4.5, 11, 12)], 9)

def nariz_cao(h):
    M = Massa((0, 40), (180, 245), (20, 95), h)
    M.poe([(46, 205, 0, 19, 17, 13), (62, 202, 0, 21, 14, 13)], 0); M.poe([(50, 207, 12, 12, 13, 11)], 6)
    M.poe([(30, 210, 10, 5, 3.4, 3.4), (37, 209, 11, 3, 2.4, 2.4)], 3, tira=True); M.poe([(40, 213, 23, 5, 1.6, 1.6), (32, 211, 15, 3, 1.6, 1.6)], 2, tira=True); M.poe([(28, 212, 0, 1.2, 8, 3), (31, 226, 0, 1.2, 5, 5)], 3, tira=True)
    return M
def olhos_cao(): return [(164, 182, 38, 14.6)]

def pele_gato(h, s=5., caixa=((0, 200), (240, 985), (110, 1390))):
    M = Massa(*caixa, h)
    f = lambda *a: nota(s, *a)
    ma = f(-8, -3, 0, 1, 2); go = f(-2, -1, 0, 6, 15)
    tronco(M, [
        (336, 560, 668, 42, (-3, -1, 0, 5, 12), (-5, -2, 0, 5, 14), (-2, -1, 0, 2, 5)),
        (380, 512, 700, 66, (-4, -1, 0, 5, 14), (-9, -4, 0, 7, 20), (-6, -2, 0, 3, 9)),
        (440, 484, 712, 80, (-9, -5, 0, 7, 20), (-19, -11, 0, 10, 28), (-9, -4, 0, 4, 11)),
        (530, 484, 716, 88, (-13, -7, 0, 13, 32), (-20, -11, 0, 13, 38), (-13, -6, 0, 5, 14)),
        (620, 484, 714, 90, (-20, -10, 0, 20, 50), (-19, -11, 0, 17, 50), (-14, -7, 0, 5, 15)),
        (710, 478, 706, 87, (-38, -16, 0, 30, 76), (-22, -12, 0, 24, 66), (-16, -8, 0, 6, 16)),
        (790, 471, 696, 80, (-60, -26, 0, 36, 90), (-28, -13, 0, 28, 72), (-16, -8, 0, 6, 17)),
        (860, 468, 686, 78, (-58, -26, 0, 30, 74), (-32, -13, 0, 22, 56), (-15, -7, 0, 6, 16)),
        (925, 480, 650, 70, (-20, -10, 0, 12, 34), (-14, -6, 0, 10, 28), (-7, -2, 0, 5, 14)),
        (972, 508, 606, 44, (-2, -1, 0, 4, 10), (-8, -3, 0, 5, 16), (-2, 0, 0, 3, 11))], s)
    # pescoco curto e peito
    M.poe([(278, 448, 0, 60 + ma * .6 + go * .6, 58 + go * .7, 48 + ma * .4), (326, 504, 0, 60 + ma + go, 72 + go, 58 + ma), (380, 560, 0, 66 + ma + go, 92 + go * .6, 68 + ma), (450, 590, 0, 76 + ma, 100, 92 + ma)], 50)
    M.poe([(344, 618, 0, 44 + ma, 42, 42), (392, 660, 0, 48 + ma, 42, 48)], 46)
    # espadua, braco, triceps
    M.poe([(438, 496, 42, 20 + ma * .6 + go * .6, 36, 32), (412, 560, 62, 27 + ma * .8 + go * .5, 48 + ma, 46 + ma), (380, 622, 66, 27 + ma * .7 + go * .3, 38 + ma, 46 + ma)], 32)
    M.poe([(380, 622, 66, 26 + ma * .7, 34 + ma, 42), (408, 684, 66, 26 + ma * .6 + go * .3, 36 + ma * .6, 38), (440, 744, 63, 24 + ma * .3 + go * .25, 28, 28)], 30)
    M.poe([(456, 568, 64, 24 + ma * .8 + go * .4, 38, 40 + ma), (464, 652, 68, 24 + ma * .8 + go * .3, 38, 38 + ma), (464, 724, 65, 18 + ma * .3 + go * .2, 30, 24), (464, 752, 63, 12, 18, 13)], 26)
    # antebraco, carpo, mao: grossos e macios
    M.poe([(440, 746, 62, 27 + go * .35 + ma * .4, 32, 31), (432, 806, 60, 25 + go * .35 + ma * .4, 29, 28 + ma * .3), (424, 868, 58, 22 + go * .2 + ma * .1, 24, 22), (418, 906, 57, 21, 22, 20), (406, 934, 57, 22, 20, 20)], 20)
    pata(M, 404, 936, 57, 1.28, 9)
    # coxa redonda, posterior
    M.poe([(880, 538, 46, 34 + ma * .9 + go * .6, 58 + ma, 58 + ma), (866, 612, 62, 41 + ma + go * .5, 62 + ma + go * .2, 66 + ma), (848, 690, 72, 36 + ma * .7 + go * .4, 50 + ma * .7 + go * .2, 56 + ma), (846, 736, 74, 29 + ma * .3 + go * .2, 38, 44)], 34)
    M.poe([(946, 552, 42, 28 + ma * .8 + go * .5, 40, 32 + ma * .4), (934, 634, 54, 32 + ma + go * .4, 46, 40 + ma * .7), (908, 710, 64, 27 + ma * .6 + go * .3, 40, 36 + ma * .3), (892, 762, 66, 21, 28, 27)], 30)
    # perna, tendao, jarrete, metatarso
    M.poe([(848, 734, 73, 28 + ma * .3 + go * .2, 33, 40), (884, 786, 68, 24 + ma * .4 + go * .2, 29, 34 + ma * .4), (930, 836, 62, 19 + ma * .1, 22, 23), (962, 862, 59, 18, 20, 20)], 24)
    M.poe([(912, 776, 66, 13, 15, 14 + ma * .3), (956, 814, 61, 11, 12, 11), (988, 842, 58, 13, 13, 12)], 20)
    M.poe([(986, 844, 58, 14, 14, 13), (968, 878, 58, 19, 21, 17), (950, 914, 58, 20, 20, 17), (936, 936, 58, 21, 18, 18)], 18)
    pata(M, 932, 938, 58, 1.22, 9)
    # bolsa da barriga e prega do flanco
    M.poe([(770, 670 + f(-50, -22, 0, 38, 92), 0, 34 + go, 26 + go, 30), (830, 672 + f(-46, -20, 0, 34, 80), 0, 32 + go, 24 + go, 30)], 46)
    M.poe([(806, 650 + f(-40, -18, 0, 20, 50), 44, 14, 22, 20), (830, 700 + f(-8, -3, 0, 6, 14), 60, 12, 24, 20)], 48)
    # cauda comprida em S
    c = 1 + go * .012 + ma * .012
    M.poe([(948, 506, 0, 25 * c, 27 * c, 23 * c), (996, 520, 0, 21 * c, 22 * c, 20 * c), (1052, 566, 0, 19.5, 20, 20), (1098, 640, 0, 19, 20, 19), (1140, 722, 0, 18.5, 20, 18.5), (1196, 784, 0, 18, 20, 18), (1262, 796, 0, 17.5, 19, 17.5), (1318, 760, 0, 16.5, 17, 17), (1350, 706, 0, 14, 14, 14), (1360, 676, 0, 9, 9, 9)], 30, passos=10)
    if s > 6: M.poe([(940, 500, 0, 40, 20, 20 + go)], 40)
    cabeca_gato(M, ma, go); a_vista(M, 'gato', s)
    return M

def cabeca_gato(M, ma, go):
    # cranio redondo, testa baixa, focinho curto, bochecha larga
    M.poe([(288, 420, 0, 62, 58, 50), (252, 406, 0, 73, 62, 54), (216, 410, 0, 66, 56, 43)], 40)
    M.poe([(214, 414, 0, 42, 40, 28), (184, 430, 0, 25, 28, 17), (162, 441, 0, 17, 18, 11)], 20)
    M.poe([(250, 444, 38, 34 + go * .6, 36, 34), (216, 448, 42, 25 + go * .5, 26, 26)], 26)
    # almofadas do bigode, queixo e mandibula
    M.poe([(166, 457, 14, 17.5, 15, 14), (186, 459, 25, 17, 16, 17)], 10)
    M.poe([(172, 476, 0, 17, 10, 11), (208, 478, 0, 35, 14, 22), (246, 476, 0, 46, 20, 26)], 15)
    M.poe([(147, 456, 0, 1.6, 6, 5), (152, 466, 0, 1.6, 4, 4)], 4, tira=True)
    M.poe([(152, 465, 4, 2.6, 2, 2), (163, 472, 18, 3.2, 2, 2), (184, 473, 34, 3.4, 2, 2)], 5, tira=True)
    # olho grande, de frente
    M.bola((178, 420, 38), (24, 18, 12), (.5, .05, -.87), 14, True)
    M.bola((194, 419, 32), (20, 20, 20), (.5, 0, -.87), 6)
    M.bola((175, 419, 42), (18.5, 12.5, 14), (.5, .05, -.87), 2.5, True, gira=-9)
    # orelha em pe: concha virada para a frente e um pouco para fora
    M.poe([(262, 390, 40, 32, 13, 16), (264, 360, 48, 28, 8, 9.5), (267, 332, 55, 20, 5.5, 6.5), (270, 306, 60, 10, 4, 4.5), (271, 294, 62, 4.5, 3, 3)], 12, lado=(.88, 0., .47))
    M.poe([(250, 384, 46, 19, 9, 9), (255, 360, 52, 22, 9.5, 9), (260, 334, 58.5, 14.5, 7.5, 7), (266, 311, 62.5, 6, 4, 4)], 4, tira=True, lado=(.88, 0., .47))

def nariz_gato(h):
    M = Massa((0, 24), (424, 462), (134, 172), h)
    M.poe([(151, 437, 0, 10.5, 8, 6.5), (160, 434, 0, 10, 8, 6)], 0); M.poe([(150, 446, 0, 4.5, 5, 5)], 7)
    M.poe([(143, 441, 6.5, 3, 1.6, 1.6)], 2, tira=True)
    return M
def olhos_gato(): return [(194, 419, 32, 19.6)]

# ---------------------------------------------------------------- ossos
JUNTAS = {
    'cao': dict(esc=(430, 320, 32), omb=(364, 464, 64), cot=(428, 630, 62), car=(420, 846, 68), mao=(402, 922, 69), qua=(938, 398, 44), joe=(904, 592, 72), jar=(1016, 800, 66), cal=(1035, 780, 66), pe=(1000, 922, 68), g=1., dedo=1.14,
        coluna=[(286, 200), (320, 264), (354, 326), (386, 366), (440, 362), (540, 348), (640, 340), (750, 334), (850, 333), (900, 338), (950, 350), (992, 352)], marco=(3, 6, 8), alto=(322, 322),
        gaiola=[(384, 370, 520, 38), (430, 364, 568, 62), (520, 354, 590, 82), (610, 346, 582, 88), (700, 342, 550, 82), (780, 340, 500, 66)],
        cauda=[(992, 352, 17), (1046, 374, 13), (1102, 430, 11), (1150, 506, 9.5), (1194, 572, 7.5), (1236, 608, 5), (1258, 615, 3)], asa=(866, 330, 46), isq=(1016, 408, 36)),
    'gato': dict(esc=(440, 496, 32), omb=(378, 616, 55), cot=(440, 742, 54), car=(420, 906, 56), mao=(404, 936, 57), qua=(912, 556, 38), joe=(850, 716, 64), jar=(968, 860, 57), cal=(988, 842, 57), pe=(934, 936, 58), g=.92, dedo=1.28,
        coluna=[(296, 456), (326, 492), (362, 526), (406, 542), (450, 538), (540, 528), (640, 520), (750, 510), (856, 502), (892, 504), (924, 510), (950, 514)], marco=(3, 6, 8), alto=(498, 488),
        gaiola=[(404, 544, 650, 32), (446, 538, 688, 53), (530, 528, 698, 70), (620, 520, 694, 73), (700, 514, 672, 68), (770, 510, 628, 54)],
        cauda=[(950, 514, 14), (996, 522, 12), (1052, 566, 10), (1098, 640, 9.5), (1140, 722, 9), (1196, 784, 8.5), (1262, 796, 7.5), (1318, 760, 6), (1350, 706, 4.5), (1358, 684, 3)], asa=(872, 502, 40), isq=(966, 566, 32)),
}
def P(q, *r): return (*q, *r)
def entre(a, b, f, dz=0, dy=0, dx=0): return tuple(p + (q - p) * f + d for p, q, d in zip(a, b, (dz, dy, dx)))

def esqueleto(esp):
    """cada osso: lista de (forma, argumentos, extras). Esquematico: proporcao e lugar certos, detalhe simplificado"""
    J = JUNTAS[esp]; g = J['g']; O = collections.OrderedDict(); T = lambda p, **k: ('poe', p, k); B = lambda c, r, o=(1, 0, 0), **k: ('bola', (c, r, o), k)
    # coluna
    col = np.array(J['coluna'], float); t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(col, axis=0), axis=1))]; cz, cy = PchipInterpolator(t, col[:, 0]), PchipInterpolator(t, col[:, 1])
    a, b, c = (t[i] for i in J['marco']); regioes = [('C', 0, a, 7), ('T', a, b, 13), ('L', b, c, 7), ('S', c, t[-1], 3)]; torax = []
    for nome, u, v, n in regioes:
        for i in range(n):
            q = u + (v - u) * (i + .5) / n; m = (v - u) / n * .40; w = {'C': 12, 'T': 9.5, 'L': 11.5, 'S': 11}[nome] * g
            z, y, z0, y0, z1, y1 = (float(e) for e in (cz(q), cy(q), cz(q - m), cy(q - m), cz(q + m), cy(q + m))); d = np.array([z1 - z0, y1 - y0]); d /= np.linalg.norm(d); cima = np.array([d[1], -d[0]]); cima = -cima if cima[1] > 0 else cima
            l = [T([(z0, y0, 0, w, w, w), (z, y, 0, w * .78, w * .8, w * .9), (z1, y1, 0, w, w, w)])]
            topo = np.interp(z, [col[3, 0], 900], J['alto']); alt = {'C': 21 * g, 'T': max(10, y - topo), 'L': max(10, y - topo), 'S': 14 * g}[nome]; ap = {'C': 0, 'T': 14 if i < 10 else -2, 'L': -7, 'S': 3}[nome] * g
            if nome == 'C' and i == 1: alt *= 1.35
            if not (nome == 'C' and i == 0):
                e = np.array([z, y]) + cima * alt * .4 + d * ap * .4; h = np.array([z, y]) + cima * (alt - 3) + d * ap; r = {'C': 6, 'T': 4.6, 'L': 9.5, 'S': 7}[nome] * g
                l.append(T([(z, y, 0, 6 * g, r, r), (*e, 0, 3.6 * g, r, r), (*h, 0, 3.2 * g, r * .85, r * .85)], k=4))
            if nome == 'C' and i == 0: l.append(T([(z, y, 8 * g, 8 * g, 9 * g, 9 * g), (z + 4, y + 2, 30 * g, 3.5 * g, 13 * g, 12 * g)], k=5, lado=(0, 1, 0)))
            if nome == 'C' and i: l.append(T([(z, y + 3, 8 * g, 5 * g, 6 * g, 6 * g), (z + 5 * g, y + 9 * g, 23 * g, 3.4 * g, 7 * g, 6 * g)], k=5, lado=(0, 1, 0)))
            if nome == 'L': l.append(T([(z - 2, y + 2, 9 * g, 3.4 * g, 6 * g, 6 * g), (z - 12 * g, y + 9 * g, (26 + 3 * min(i, 6 - i)) * g, 2.8 * g, 5 * g, 5 * g)], k=5, lado=(0, 1, 0)))
            if nome == 'S': l.append(T([(z, y, 8 * g, 8 * g, 9 * g, 9 * g), (z - 4, y - 2, 28 * g, 6 * g, 9 * g, 9 * g)], k=6, lado=(0, 1, 0)))
            if nome == 'T': torax.append((z, y))
            O[f'{nome}{i + 1}'] = l
    ca = np.array(J['cauda'], float); tc = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ca[:, :2], axis=0), axis=1))]; f = PchipInterpolator(tc, ca); n = 15; l = []
    for i in range(n):
        q0, q1 = tc[-1] * (i + .12) / n, tc[-1] * (i + .9) / n; p0, p1, pm = f(q0), f(q1), f((q0 + q1) / 2); l.append(T([(p0[0], p0[1], 0, p0[2] * .62, p0[2] * .62, p0[2] * .62), (pm[0], pm[1], 0, pm[2] * .40, pm[2] * .40, pm[2] * .40), (p1[0], p1[1], 0, p1[2] * .58, p1[2] * .58, p1[2] * .58)], passos=3))
    O['cauda'] = l
    # costelas pela gaiola: descem para tras e a cartilagem volta para o esterno
    ga = np.array(J['gaiola'], float); G = PchipInterpolator(ga[:, 0], ga[:, 1:]); est = []
    for i, (z, y) in enumerate(torax):
        fim = 172 - 2 * max(0, i - 7) * 4 if i < 9 else [150, 138, 122, 104][i - 9]; A = np.radians(np.linspace(8, fim, 13)); l = []; vai = (26 + 6.2 * i if i < 10 else 78 - 6 * (i - 10)) * g
        for k, an in enumerate(A):
            q = k / 12; zz = z + vai * np.sin(min(1, q / .78) * np.pi / 2) - (22 + i * 3.4) * g * max(0, (q - .74) / .26) ** 1.3 * (i > 1) * (i < 10); to, ba, w = G(np.clip(zz, ga[0, 0], ga[-1, 0])); cc = to + (ba - to) * .5
            r = (4.9 if q < .74 else 4.2) * g; l.append((zz, cc - (ba - to) / 2 * np.cos(an), max(1.5, w * np.sin(an) ** .82), 3.5 * g, r * 1.12, r * 1.12))
        # a costela solta termina em ponta
        O[f'costela{i + 1}'] = [T(l, passos=3)]
        if i < 9: est.append((l[-1][0], l[-1][1]))
    p0, p1 = est[0], est[7]; l = [T([(p0[0] - 26 * g, p0[1] - 14 * g, 0, 6 * g, 6 * g, 6 * g), (p0[0], p0[1] + 2, 0, 7 * g, 8 * g, 7 * g)])]
    for i in range(7): a, b = est[i], est[i + 1]; l.append(T([(a[0] + (b[0] - a[0]) * .14, a[1] + (b[1] - a[1]) * .14 + 1, 0, 8 * g, 7 * g, 6 * g), ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 1, 0, 6 * g, 6 * g, 5 * g), (a[0] + (b[0] - a[0]) * .86, a[1] + (b[1] - a[1]) * .86 + 1, 0, 8 * g, 7 * g, 6 * g)], passos=2))
    l.append(T([(p1[0] + 4, p1[1], 0, 6 * g, 4 * g, 4 * g), (p1[0] + 40 * g, p1[1] - 6 * g, 0, 5 * g, 3 * g, 3 * g)])); O['esterno'] = l
    # membro da frente
    e, o, c, k, m = (J[x] for x in ('esc', 'omb', 'cot', 'car', 'mao'))
    O['escapula'] = [T([P(e, 3.4 * g, 33 * g, 36 * g), P(entre(e, o, .45, dx=4), 3.6 * g, 31 * g, 24 * g), P(entre(e, o, .8), 6 * g, 15 * g, 13 * g), P(entre(e, o, .92), 11 * g, 14 * g, 13 * g)]), T([P(entre(e, o, .10, dx=6 * g), 3 * g, 4 * g, 4 * g), P(entre(e, o, .5, dx=11 * g), 6 * g, 3.4 * g, 3.4 * g), P(entre(e, o, .84, dx=13 * g), 5 * g, 4 * g, 4 * g)], k=5)]
    O['umero'] = [T([P(entre(o, c, .02, dz=4), 17 * g, 18 * g, 18 * g), P(entre(o, c, .22, dz=2), 10 * g, 12 * g, 14 * g), P(entre(o, c, .55), 8.5 * g, 9 * g, 9.5 * g), P(entre(o, c, .86), 11 * g, 9 * g, 9 * g), P(entre(o, c, .97), 17 * g, 11 * g, 11 * g)]), T([P(entre(o, c, -.04, dz=-10 * g, dx=3), 8 * g, 8 * g, 8 * g), P(entre(o, c, .16, dz=-7 * g, dx=4), 5 * g, 5 * g, 5 * g)], k=6)]
    O['radio'] = [T([P(entre(c, k, .05, dz=-6 * g), 12 * g, 8 * g, 8 * g), P(entre(c, k, .16, dz=-6 * g), 8 * g, 7 * g, 7 * g), P(entre(c, k, .55, dz=-7 * g), 8.5 * g, 7.5 * g, 7 * g), P(entre(c, k, .88, dz=-3 * g), 10 * g, 8.5 * g, 8 * g), P(entre(c, k, .965), 13 * g, 9.5 * g, 9.5 * g)])]
    O['ulna'] = [T([P(entre(c, k, -.10, dz=20 * g), 7 * g, 8 * g, 9 * g), P(entre(c, k, .02, dz=14 * g), 7 * g, 9 * g, 7 * g), P(entre(c, k, .2, dz=9 * g, dx=3), 5.5 * g, 6.5 * g, 6 * g), P(entre(c, k, .6, dz=9 * g, dx=6 * g), 4 * g, 4.4 * g, 4.4 * g), P(entre(c, k, .97, dz=9 * g, dx=9 * g), 5 * g, 5 * g, 5 * g)]), B(entre(c, k, 0, dz=0), (20 * g, 9 * g, 9 * g), tira=True, k=2)]
    def autopodio(k, m, tras):
        d = J['dedo'] * (1. if not tras else .95); l = []; yk = k[1] + 6 * g
        for x in (-8, 0, 8) if tras else (-9, 0, 9): l.append(B((k[0] - 1, yk + 5 * g, k[2] + x * g), (5.4 * g, 7 * g, 8 * g)))
        for x in (-9, -3, 3.5, 9.5): l.append(B((k[0] - 3 * g, yk + 17 * g, k[2] + x * g), (4 * g, 5.4 * g, 7 * g)))
        for dx, dz in ((-1.42, 17), (-.52, 0), (.52, 0), (1.42, 17)):
            X = m[2] + dx * 12.5 * d; Z = m[0] + dz * d * .6; q = 4.6 * d; y0 = yk + 25 * g; y1 = m[1] - 8 * d; f = lambda u: (k[0] - 3 * g + (Z - k[0] + 3 * g) * u, y0 + (y1 - y0) * u, k[2] + dx * 7 * g + (X - k[2] - dx * 7 * g) * u)
            l.append(T([(*f(0.), q * .95, q, q), (*f(.45), q * .72, q * .74, q * .74), (*f(.97), q * 1.1, q * 1.1, q * 1.1)], passos=4))
            Zd = m[0] + dz * d; pts = [(Zd - 4 * d, m[1] - 2 * d, X), (Zd - 19 * d, m[1] + 9 * d, X), (Zd - 32 * d, CHAO - 15 * d, X), (Zd - 43 * d, CHAO - 9 * d, X)]
            for h in range(3): l.append(T([(*entre(pts[h], pts[h + 1], .1), q * .85, q * .9, q * .9), (*entre(pts[h], pts[h + 1], .5), q * .62, q * .65, q * .65), (*entre(pts[h], pts[h + 1], .88), q * (.8 if h < 2 else .3), q * (.8 if h < 2 else .3), q * (.8 if h < 2 else .3))], passos=3))
        return l
    O['mao'] = autopodio(k, m, False) + [T([(k[0] + 8 * g, k[1] + 8 * g, k[2] + 2, 5 * g, 5 * g, 5 * g), (k[0] + 22 * g, k[1] + 5 * g, k[2] + 2, 6 * g, 6 * g, 6 * g)])]
    # bacia e membro de tras
    q, j, h, cc, pe, a, i = (J[x] for x in ('qua', 'joe', 'jar', 'cal', 'pe', 'asa', 'isq'))
    O['bacia'] = [T([P(a, 5 * g, 20 * g, 20 * g), P(entre(a, q, .35, dx=-3), 5 * g, 17 * g, 16 * g), P(entre(a, q, .7), 7 * g, 11 * g, 11 * g), P(entre(a, q, .98), 14 * g, 15 * g, 15 * g), P(entre(q, i, .5, dy=-2, dx=-4), 7 * g, 9 * g, 8 * g), P(i, 8 * g, 14 * g, 9 * g)]), T([P(entre(q, i, .1, dx=-10 * g, dy=8 * g), 7 * g, 7 * g, 7 * g), (q[0] + 10 * g, q[1] + 32 * g, 4 * g, 6 * g, 7 * g, 7 * g), (q[0] + 44 * g, q[1] + 34 * g, 5 * g, 6 * g, 7 * g, 7 * g), P(entre(q, i, .92, dy=10 * g, dx=-6 * g), 6 * g, 7 * g, 7 * g)], k=5), B((q[0], q[1], q[2] + 12 * g), (13 * g, 13 * g, 11 * g), tira=True, k=2)]
    troc = (q[0] + 10 * g, q[1] - 2 * g, q[2] + 21 * g)
    O['femur'] = [B((q[0], q[1], q[2] + 4 * g), (11.5 * g, 11.5 * g, 11.5 * g)), T([(q[0], q[1], q[2] + 6 * g, 7 * g, 7 * g, 7 * g), (q[0] + 6 * g, q[1] + 6 * g, q[2] + 17 * g, 8 * g, 8 * g, 8 * g)], k=5, lado=(0, 1, 0)), T([P(troc, 9 * g, 10 * g, 10 * g), P(entre(troc, j, .22, dz=3 * g), 9 * g, 10 * g, 10 * g), P(entre(troc, j, .55, dz=-3 * g), 8 * g, 9 * g, 9 * g), P(entre(troc, j, .84), 11 * g, 11 * g, 12 * g), P(entre(troc, j, .97), 17 * g, 13 * g, 15 * g)], k=5), T([P(entre(troc, j, .88, dz=-14 * g), 7 * g, 7 * g, 8 * g), P(entre(troc, j, 1.02, dz=-6 * g), 9 * g, 8 * g, 8 * g)], k=6)]
    O['patela'] = [B((j[0] - 23 * g, j[1] - 12 * g, j[2]), (7.5 * g, 11 * g, 6 * g), (0, .3, -1))]
    O['tibia'] = [T([P(entre(j, h, .06), 18 * g, 15 * g, 15 * g), P(entre(j, h, .2, dz=-2 * g), 11 * g, 15 * g, 11 * g), P(entre(j, h, .5, dz=1), 8 * g, 9 * g, 8.5 * g), P(entre(j, h, .85), 9 * g, 8.5 * g, 8.5 * g), P(entre(j, h, .96), 12 * g, 10 * g, 10 * g)]), T([P(entre(j, h, .10, dx=14 * g, dz=9 * g), 5 * g, 5.5 * g, 5.5 * g), P(entre(j, h, .5, dx=11 * g, dz=9 * g), 3 * g, 3.4 * g, 3.4 * g), P(entre(j, h, .98, dx=11 * g, dz=4 * g), 5 * g, 5.5 * g, 5.5 * g)])]
    O['calcaneo'] = [T([P(cc, 7 * g, 8 * g, 8 * g), P(entre(cc, h, .5, dy=14 * g, dz=4 * g), 7 * g, 8 * g, 8 * g), (h[0] + 4 * g, h[1] + 26 * g, h[2] + 4 * g, 8 * g, 9 * g, 8 * g)]), B((h[0] - 1, h[1] + 9 * g, h[2]), (11 * g, 9 * g, 11 * g))]
    O['pe'] = autopodio((h[0] + 2 * g, h[1] + 12 * g, h[2]), pe, True)
    O['cranio'] = {'cao': cranio_cao, 'gato': cranio_gato}[esp](T, B)
    return O

def cranio_cao(T, B):
    l = [T([(270, 182, 0, 38, 36, 28), (232, 168, 0, 45, 48, 32), (198, 174, 0, 34, 44, 28)]), T([(196, 180, 0, 34, 28, 22), (160, 192, 0, 30, 24, 19), (118, 208, 0, 23, 18, 15), (74, 218, 0, 18, 13, 13)], k=12),
         B((214, 186, 52), (30, 26, 18), (1, 0, 0), tira=True, k=8), B((166, 184, 42), (19, 18, 19), (.62, 0, -.78), tira=True, k=4),
         T([(150, 210, 26, 7, 9, 8), (164, 210, 36, 5, 9, 7), (188, 212, 48, 4, 7.5, 7), (218, 206, 53, 4, 7, 7), (244, 198, 48, 6, 7, 7), (260, 190, 38, 8, 8, 8)], k=6), B((246, 212, 24), (13, 14, 16), (0, 0, 1), k=8), T([(206, 146, 0, 3, 6, 5), (246, 140, 0, 3, 7, 6), (286, 156, 0, 3, 8, 7)], k=6), B((66, 208, 0), (8, 8, 18), (0, .2, -1), tira=True, k=2),
         T([(84, 240, 10, 7, 7, 7), (128, 250, 20, 6.5, 9, 8), (188, 250, 34, 6.5, 12, 10), (222, 238, 42, 6, 12, 13), (242, 222, 44, 8, 7, 8)]), T([(214, 240, 41, 4.5, 11, 13), (204, 196, 42, 3.4, 9, 11), (208, 184, 42, 3, 6, 7)], k=5, lado=(1, 0, 0))]
    l += [T([(80, 226, 14, 5, 5, 5), (82, 247, 16, 1.8, 1.8, 1.8)], k=1), T([(72, 240, 12, 4.4, 4.4, 4.4), (70, 220, 13, 1.6, 1.6, 1.6)], k=1), T([(64, 226, 5, 3, 2.4, 2.4), (64, 236, 5, 2, 1.4, 1.4)])]
    for i, z in enumerate(range(100, 186, 14)): x = 18 + i * 3.1; q = 5 + (i > 3) * 2; l += [T([(z, 224, x, 4, q, q), (z, 236 + (i > 3), x, 1.8, 2, 2)], k=1), T([(z + 7, 246, x - 1, 3.8, q, q), (z + 7, 234 - (i > 3), x - 1, 1.6, 2, 2)], k=1)]
    return l
def cranio_gato(T, B):
    l = [T([(290, 422, 0, 42, 40, 34), (252, 408, 0, 53, 44, 42), (216, 412, 0, 44, 38, 34)]), T([(212, 422, 0, 36, 30, 28), (186, 434, 0, 25, 22, 17), (164, 446, 0, 19, 14, 12)], k=14),
         B((240, 424, 62), (26, 24, 16), (1, 0, 0), tira=True, k=8), B((184, 419, 42), (22, 21, 24), (.5, 0, -.87), tira=True, k=4),
         T([(176, 446, 24, 7, 8, 8), (188, 446, 36, 5, 8, 7), (206, 448, 50, 4.4, 8, 7), (236, 446, 60, 4.4, 7, 7), (264, 438, 48, 6, 7, 7)], k=5), T([(206, 402, 46, 4, 5, 5), (204, 424, 55, 3, 4, 4)], k=5), B((158, 440, 0), (8, 9, 12), (0, .2, -1), tira=True, k=2),
         T([(168, 472, 9, 7, 7, 7), (196, 476, 24, 6, 8, 8), (232, 472, 40, 6, 9, 10), (256, 456, 46, 8, 7, 8)]), T([(232, 468, 40, 4, 9, 11), (224, 434, 43, 3, 7, 9), (228, 424, 43, 3, 5, 6)], k=5)]
    l += [T([(170, 454, 13, 4.6, 4.6, 4.6), (171, 473, 14, 1.4, 1.4, 1.4)], k=1), T([(163, 470, 11, 4, 4, 4), (161, 455, 12, 1.3, 1.3, 1.3)], k=1)]
    for i, z in enumerate((186, 198, 212)): x = 23 + i * 5; l += [T([(z, 452, x, 3.6, 5, 5), (z, 463 + i, x, 1.4, 2, 2)], k=1), T([(z + 5, 472, x - 1, 3.4, 5, 5), (z + 5, 461, x - 1, 1.3, 2, 2)], k=1)]
    return l

# ---------------------------------------------------------------- orgaos: desenhados no cao e levados para o gato pela gaiola e pela barriga dele
FORRO = {'cao': [(380, 372, 515, 40), (430, 366, 575, 66), (520, 358, 588, 86), (610, 350, 584, 90), (700, 346, 558, 88), (780, 342, 524, 76), (850, 341, 496, 68), (920, 346, 480, 64), (1000, 358, 452, 46)],
         'gato': [(402, 548, 645, 34), (446, 541, 688, 56), (530, 532, 700, 74), (620, 524, 699, 77), (700, 519, 690, 75), (780, 514, 680, 68), (850, 508, 668, 64), (905, 510, 640, 56), (955, 524, 600, 40)]}
def leva(v, esp):
    if esp == 'cao': return v
    a, b = (np.array(FORRO[e], float) for e in ('cao', esp)); de, para = PchipInterpolator(a[:, 0], a[:, 1:]), PchipInterpolator(a[:, 0], b); z = np.clip(v[:, 2], a[0, 0], a[-1, 0]); d, q = de(z), para(z)
    return np.c_[v[:, 0] * q[:, 3] / d[:, 2], q[:, 1] + (v[:, 1] - d[:, 0]) / (d[:, 1] - d[:, 0]) * (q[:, 2] - q[:, 1]), q[:, 0] + v[:, 2] - z]
def orgaos(h):
    N = lambda z, y, x, n=0: Massa((-x, x), y, z, h, True); O = collections.OrderedDict()
    forro = lambda M, folga: M.poe([(z, a + (b - a) * .46, 0, w - folga, (b - a) * .54 - folga, (b - a) * .46 - folga) for z, a, b, w in FORRO['cao'][:7]])
    cora = lambda M, m=0, k=0, tira=False: M.poe([(470, 446, -4, 24 + m, 26 + m, 22 + m), (492, 476, 0, 39 + m, 40 + m, 36 + m), (520, 520, 8, 35 + m, 36 + m, 34 + m), (546, 556, 15, 19 + m, 19 + m, 19 + m)], k, tira)
    def abre(M, r):
        """tira a ponta fina e a casca: so fica onde cabe uma bola de raio r"""
        from scipy.ndimage import distance_transform_edt as edt, gaussian_filter
        d = edt(M.f > -r) * M.h - r; e = edt(d <= 0) * M.h; M.f = gaussian_filter(np.where(d > 0, d, -e), 1.1).astype('f4')
    # coracao com os grandes vasos
    M = N((410, 600), (380, 600), 60); cora(M); M.poe([(500, 446, 20, 12, 15, 13), (476, 462, 26, 11, 14, 12)], 8); M.poe([(498, 452, -24, 13, 17, 15), (474, 456, -22, 11, 14, 12)], 8)
    M.poe([(488, 462, 2, 10, 10, 10), (478, 430, 2, 9.5, 10, 10), (496, 402, 6, 9, 9, 9), (530, 390, 8, 8, 8, 8), (584, 384, 6, 7, 7, 7)], 5); M.poe([(476, 470, 14, 10, 10, 10), (484, 438, 16, 9, 9, 9), (510, 430, 18, 7, 7, 7)], 4); M.poe([(490, 440, -16, 9, 9, 9), (446, 424, -10, 7.5, 7.5, 7.5), (420, 414, -8, 7, 7, 7)], 4)
    M.poe([(478, 490, 36, 2, 2, 2), (508, 520, 41, 2, 2, 2), (536, 556, 34, 2, 2, 2)], 5, tira=True); O['coracao'] = M
    # pulmoes: o que sobra da gaiola, tirando o coracao e a cupula do diafragma
    M = N((262, 790), (270, 610), 100); forro(M, 7); cora(M, 6, 4, True); M.bola((782, 512, 0), (120, 158, 176), (0, 0, 1), 5, True); x, y, z = M.eixos(); meio = 9 - np.abs(x + np.where(y > 470, -2, 0)); M.f = np.maximum(M.f, meio.astype('f4')); M.f = np.maximum(M.f, (y - (574 - np.maximum(0, z - 560) * .5)).astype('f4'))
    abre(M, 9)
    for l in (1, -1):
        M.poe([(520, 372, 96 * l, 30, 3.2, 3.2), (548, 460, 100 * l, 30, 3.2, 3.2), (560, 590, 96 * l, 40, 3.2, 3.2)], 3, tira=True, lado=(1, 0, 0))
        M.poe([(436, 560, 86 * l, 26, 3, 3), (476, 480, 98 * l, 24, 3, 3), (545, 452, 98 * l, 24, 3, 3)], 3, tira=True, lado=(1, 0, 0))
    M.poe([(276, 292, 0, 7, 8, 8), (306, 346, 0, 7, 8, 8), (346, 400, 0, 7, 8, 8), (400, 424, 0, 7, 8, 8), (470, 426, 0, 7, 7, 7)], 3); O['pulmao'] = M
    # figado: por tras do diafragma, maior do lado direito
    M = N((590, 760), (380, 590), 90); M.bola((640, 498, -40), (46, 70, 44), (0, 0, 1)); M.bola((636, 510, 34), (42, 60, 32), (0, 0, 1), 14); M.bola((622, 526, 0), (50, 52, 28), (0, 0, 1), 16); M.bola((694, 436, -44), (26, 36, 42), (0, .3, 1), 18); M.bola((666, 556, 6), (52, 22, 34), (0, 0, 1), 16)
    F = N((590, 760), (380, 590), 90); F.bola((778, 510, 0), (112, 152, 168), (0, 0, 1)); G = N((590, 760), (380, 590), 90); forro(G, 6); M.f = np.maximum(np.maximum(M.f, F.f), G.f); M.bola((738, 505, 20), (70, 66, 60), (0, 0, 1), 10, True); abre(M, 6)
    for a, b in (((-14, 470), (-20, 600)), ((22, 460), (30, 600)), ((-62, 470), (-52, 600))): M.poe([(620, a[1], a[0], 2.6, 60, 60), (640, b[1], b[0], 2.6, 60, 60)], 4, tira=True)
    O['figado'] = M
    M = N((640, 780), (385, 600), 90); M.poe([(664, 418, 8, 9, 9, 9), (674, 432, 16, 13, 14, 14), (694, 446, 38, 33, 33, 34), (714, 490, 42, 31, 32, 32), (720, 530, 22, 27, 27, 27), (708, 548, -8, 22, 22, 22), (694, 536, -34, 14, 14, 14), (694, 512, -46, 10, 10, 10), (712, 482, -50, 9, 9, 9)], passos=8); O['estomago'] = M
    M = N((690, 830), (385, 600), 100); M.poe([(716, 412, 64, 7, 15, 15), (738, 452, 78, 8.5, 21, 20), (756, 498, 78, 8.5, 23, 21), (772, 536, 62, 8, 20, 18), (782, 556, 44, 6, 13, 12)], lado=(.9, .25, 0)); O['baco'] = M
    M = N((700, 860), (360, 440), 70)
    for z, l in ((746, -1), (800, 1)): M.poe([(z - 18, 392 - (l < 0) * 3, 36 * l, 16, 20, 20), (z, 393 - (l < 0) * 3, 37 * l, 17, 22, 21), (z + 18, 395 - (l < 0) * 3, 36 * l, 16, 20, 20)]); M.bola((z, 396, 16 * l), (13, 9, 9), (0, 0, 1), 6, True)
    for z, l in ((746, -1), (800, 1)): M.poe([(z, 397, 24 * l, 3.4, 3.4, 3.4), (z + 34, 402, 15 * l, 3, 3, 3), (858, 408, 11 * l, 2.8, 2.8, 2.8)], 2)
    O['rins'] = M
    # intestino: alcas em volta da barriga e o grosso por cima, do lado esquerdo ate o fim
    M = N((700, 1030), (370, 545), 74); u = np.linspace(0, 1, 230); p = []
    for q in u:
        c = q * 9 * 2 * np.pi; a = 1 - .22 * q; p.append((776 + 108 * q + 15 * np.sin(c * 2.3 + 1), 470 - 14 * q + 25 * a * np.sin(c * 1.62 + .6), 43 * a * np.cos(c) * (1 + .1 * np.sin(c * .61)), 12, 12, 12))
    M.poe(p, reto=True); D = N((700, 1030), (370, 545), 74); D.poe([(846, 444, -46, 12, 12, 12), (800, 428, -48, 14, 14, 14), (762, 424, -40, 14, 14, 14), (742, 424, -6, 14, 14, 14), (752, 424, 34, 14, 14, 14), (790, 430, 50, 14, 14, 14), (850, 418, 40, 13.5, 13.5, 13.5), (910, 402, 18, 13, 13, 13), (960, 392, 2, 13, 13, 13), (1020, 392, 0, 10, 10, 10)], passos=6)
    M.junta(D.f, tuple(slice(0, n) for n in M.n), 1.5); O['intestino'] = M
    M = N((880, 1010), (395, 510), 40); M.poe([(908, 456, 0, 23, 21, 22), (926, 454, 0, 25, 23, 24), (948, 446, 0, 16, 15, 15), (972, 432, 0, 6, 6, 6), (1000, 424, 0, 4.5, 4.5, 4.5)]); O['bexiga'] = M
    return O

def faz_osso(l, h, inchado=0.):
    """um osso so, numa caixa do tamanho dele"""
    p = np.array([(q[2], q[1], q[0], max(q[3:])) for f, a, k in l if f == 'poe' for q in a] + [(a[0][2], a[0][1], a[0][0], max(a[1])) for f, a, k in l if f == 'bola' and not k.get('tira')]); lo = (p[:, :3] - p[:, 3:]).min(0) - 4 * h; hi = (p[:, :3] + p[:, 3:]).max(0) + 4 * h
    M = Massa((0, hi[0]), (lo[1], hi[1]), (lo[2], hi[2]), h); molda(M, l); return M
def molda(M, l, mais=0., k=None):
    for f, a, x in l:
        x = dict(x)
        if mais and x.get('tira'): continue
        if k is not None: x['k'] = k
        if f == 'poe': M.poe([(*q[:3], *(r + mais for r in q[3:])) for q in a], **x)
        else: M.bola(a[0], tuple(r + mais for r in a[1]), a[2], **x)
def a_vista(M, esp, s):
    """magro, o couro assenta no osso de verdade: costela, espinha, escapula e bacia aparecem onde elas estao"""
    if s >= 4.5: return
    O = esqueleto(esp); mais = 5.5 if s < 2 else 4.5 if s < 3 else 3.2
    for n, l in O.items():
        if n[:7] == 'costela' and int(n[7:]) > 8: l = [('poe', l[0][1][:9 if int(n[7:]) < 11 else 8], l[0][2])]
        if n[:7] == 'costela' or n[0] in 'TL' and n[1:].isdigit() or n in ('S1', 'S2'): molda(M, l[:2] if n[0] in 'TLS' else l, mais - {'costela11': .8, 'costela12': 2., 'costela13': 3.5}.get(n, 0), 11.)
        elif n in ('escapula', 'bacia'): molda(M, l[:2], mais - 1.5, 14.)

# ---------------------------------------------------------------- foto de conferencia
def cena(v): return np.c_[v[:, 0], CHAO - v[:, 1], MEIO - v[:, 2]] / 1000
def foto(partes, arq, vistas=((90, 4), (35, 8), (0, 4), (90, 88)), tam=(760, 560), larg=1.36, alvo=(0, .43, 0)):
    """raio a raio, sem placa de video: serve para olhar a forma enquanto se esculpe"""
    from PIL import Image
    cor = np.concatenate([np.tile(np.array(c, float), (len(m.faces), 1)) for m, c in partes]); m = trimesh.util.concatenate([a for a, _ in partes]); N = m.vertex_normals; L = []
    for g, i in vistas:
        g, i = np.radians(g), np.radians(i); d = -np.array([np.sin(g) * np.cos(i), np.sin(i), np.cos(g) * np.cos(i)]); r = np.cross(d, [0, 1, 0]); r /= np.linalg.norm(r); u = np.cross(r, d)
        w, h = tam; X, Y = np.meshgrid((np.arange(w) + .5) / w - .5, .5 - (np.arange(h) + .5) / h); o = np.array(alvo) + X.reshape(-1, 1) * larg * r + Y.reshape(-1, 1) * larg * h / w * u - d * 3
        loc, ri, ti = m.ray.intersects_location(o, np.tile(d, (len(o), 1)), multiple_hits=False); b = trimesh.triangles.points_to_barycentric(m.triangles[ti], loc); n = (N[m.faces[ti]] * b[:, :, None]).sum(1); n /= np.linalg.norm(n, axis=1)[:, None]
        l = -d * .55 + r * -.35 + u * .75; l /= np.linalg.norm(l); luz = np.clip(n @ l * .5 + .5, 0, 1) ** 1.6 * .8 + .2; s = np.zeros(len(loc)); 
        k = m.ray.intersects_any(loc + n * 1.5e-3, np.tile(l, (len(loc), 1))); luz = np.where(k, luz * .72, luz); im = np.full((w * h, 3), 1.); im[ri] = cor[ti] * luz[:, None]; L.append((im.reshape(h, w, 3) * 255).astype('u1'))
    a = [np.hstack(L[i:i + 2]) for i in range(0, len(L), 2)]; Image.fromarray(np.vstack(a)).save(arq)
def espelho(m):
    v = m.vertices * [-1, 1, 1]; return trimesh.util.concatenate([m, trimesh.Trimesh(v, m.faces[:, ::-1], process=False)])
def nacena(m): return trimesh.Trimesh(cena(m.vertices), m.faces, process=False)

# ---------------------------------------------------------------- malha: alisa, reduz, sombra, arquivo
def vizinhos(n, F):
    e = np.vstack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]); a = sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr(); a = ((a + a.T) > 0).astype(float); return sp.diags(1 / np.maximum(1, np.asarray(a.sum(1)).ravel())) @ a
def alisa(m, it, corte=True):
    P = vizinhos(len(m.vertices), m.faces); v = m.vertices.copy(); b = v[:, 0] < 1e-6
    for _ in range(it):
        for l in (.5, -.53): v = v + l * (P @ v - v); v[b & corte, 0] = 0
    return trimesh.Trimesh(v, m.faces, process=False)
def reduz(m, alvo, corte=True):
    if len(m.faces) <= alvo: return m
    v, f = np.asarray(m.vertices, 'f4'), np.asarray(m.faces)
    for a in (5, 7, 8, 9):
        if len(f) > alvo * 1.04: v, f = fs.simplify(v, f, target_count=int(alvo), agg=a)
    m = trimesh.Trimesh(v, f, process=False); m.merge_vertices(); m.update_faces(m.nondegenerate_faces()); m.remove_unreferenced_vertices(); v = m.vertices.copy()
    # a borda do meio volta para o plano do espelho
    if corte: e = m.edges_sorted[trimesh.grouping.group_rows(m.edges_sorted, require_count=1)].ravel(); e = e[v[e, 0] < 3]; v[e, 0] = 0; m = trimesh.Trimesh(v, m.faces, process=False)
    return m
def esfera(n): i = np.arange(n) + .5; y = 1 - 2 * i / n; r = np.sqrt(1 - y * y); a = i * np.pi * (3 - 5 ** .5); return np.c_[np.cos(a) * r, y, np.sin(a) * r]
def luz(m, alcance, resto=None, n=56):
    """quanta luz chega em cada ponto, com o resto do corpo em volta"""
    N = m.vertex_normals.copy(); b = m.vertices[:, 0] == 0
    N[b & (np.abs(m.vertices[:, 0]) < 1e-9), 0] = 0; N /= np.maximum(1e-9, np.linalg.norm(N, axis=1))[:, None]; c = m if resto is None else resto; o = m.vertices + N * .6; r = np.zeros(len(o)); t = np.zeros(len(o))
    for d in esfera(n):
        k = N @ d; i = np.flatnonzero(k > .05); loc, ri, _ = c.ray.intersects_location(o[i], np.tile(d, (len(i), 1)), multiple_hits=False); l = np.ones(len(i)); l[ri] = np.clip(np.linalg.norm(loc - o[i][ri], axis=1) / alcance, 0, 1) ** .7; r[i] += k[i] * l; t[i] += k[i]
    return r / np.maximum(t, 1e-6)
def ordena(F, nv):
    """segue triangulos vizinhos e numera os pontos por ordem de uso: comprime muito melhor"""
    dono = collections.defaultdict(list); G = F.tolist()
    for i, t in enumerate(G):
        for k in range(3): a, b = t[k], t[(k + 1) % 3]; dono[(min(a, b), max(a, b))].append(i)
    vis = np.zeros(len(F), bool); saida = []
    for s in range(len(F)):
        if vis[s]: continue
        fila = collections.deque([s]); vis[s] = True
        while fila:
            i = fila.popleft(); t = G[i]; saida.append(i)
            for k in range(3):
                a, b = t[k], t[(k + 1) % 3]
                for j in dono[(min(a, b), max(a, b))]:
                    if not vis[j]: vis[j] = True; fila.append(j)
    F = F[saida]; novo = -np.ones(nv, int); c = 0; ant = []; R = np.empty_like(F)
    for i, t in enumerate(F.tolist()):
        for k in range(3):
            if novo[t[k]] < 0: novo[t[k]] = c; ant.append(t[k]); c += 1
            R[i, k] = novo[t[k]]
    return R, np.array(ant)
def zig(a): a = a.astype(np.int64); return ((a << 1) ^ (a >> 63)).astype(np.uint64)
def planos(a, k): a = a.astype(np.uint32); return b''.join(((a >> (8 * i)) & 255).astype(np.uint8).tobytes() for i in range(k))
def dif(q): return planos(zig(np.diff(q, prepend=0)), 2)
class Arquivo:
    """o mesmo formato do corpo humano (web/src/corpo/malha.ts), com as notas do escore no fim"""
    def __init__(s): s.cab, s.corpo, s.fim = [], [], []
    def guarda(s, nome, m, ao, passo=.32, extra=None, notas=None):
        F, ant = ordena(np.asarray(m.faces), len(m.vertices)); v = cena(m.vertices[ant]); ao = ao[ant]; lo = v.min(0); q = np.round((v - lo) / (passo / 1000)).astype(int); topo = np.maximum.accumulate(np.r_[-1, F.ravel()])[:-1] + 1
        s.corpo.append(b''.join(dif(q[:, i]) for i in range(3)) + np.diff(np.round(np.clip(ao, 0, 1) * 63).astype(int), prepend=0).astype(np.int8).tobytes() + planos(topo - F.ravel(), 3))
        s.cab.append([nome, len(v), len(F), [round(float(x), 5) for x in lo], round(16383 * passo / 1000, 6)] + ([extra] if extra is not None else []))
        for w in notas or []: d = np.round((cena(w[ant]) - v) / .0005).astype(int); s.fim.append(b''.join(dif(d[:, i]) for i in range(3)))
        print(f'  {nome:10} {len(v):6} pontos {len(F):6} faces', flush=True)
    def grava(s, arq):
        import subprocess
        c = json.dumps(s.cab, separators=(',', ':')).encode(); b = struct.pack('<I', len(c)) + c + b''.join(s.corpo) + b''.join(s.fim); Path(arq).write_bytes(b); z = subprocess.run(['node', '-e', "const z=require('zlib');process.stdout.write(String(z.brotliCompressSync(require('fs').readFileSync(process.argv[1])).length))", str(arq)], capture_output=True, text=True).stdout; print(f'  {Path(arq).name}: {len(b)} bytes, {z} no ar', flush=True); return int(z or 0)

NOTAS = (1, 3, 5, 7, 9)
def amostra(f, p):
    """valor e inclinacao do campo num ponto; do outro lado do meio e o mesmo campo no espelho"""
    q = (p - f['lo']) / f['h']; from scipy.ndimage import map_coordinates as mc; q[:, 0] = np.abs(q[:, 0]); g = [mc(f['f'], q.T, order=1, mode='nearest')]
    for i in range(3): d = np.zeros(3); d[i] = .8; a = q + d; b = q - d; b[:, 0] = np.abs(b[:, 0]); g.append((mc(f['f'], a.T, order=1, mode='nearest') - mc(f['f'], b.T, order=1, mode='nearest')) / (1.6 * f['h']))
    return g[0], np.stack(g[1:], 1)
def segue(v, F, A, B, n=10):
    """leva cada ponto da pele de uma nota para a outra, sem trocar a malha: o corpo engorda, nao e outro corpo"""
    P = vizinhos(len(v), F); b = v[:, 0] < 1e-6; v0 = v
    for i in range(1, n + 3):
        u = min(1., i / n); C = dict(A, f=A['f'] * (1 - u) + B['f'] * u); w = v
        for _ in range(3): d, g = amostra(C, w); w = w - np.clip(d / np.maximum(.25, (g ** 2).sum(1)), -6, 6)[:, None] * g; w[b, 0] = 0; w[:, 0] = np.maximum(w[:, 0], 0)
        # onde o corpo mudou muito, os pontos se espalham de novo pela superficie
        d, g = amostra(C, w); g /= np.maximum(1e-6, np.linalg.norm(g, axis=1))[:, None]; e = P @ w - w; e -= (e * g).sum(1)[:, None] * g; m = np.clip((np.linalg.norm(w - v0, axis=1) - 4) / 12, 0, 1) * .35; v = w + e * m[:, None]; v[b, 0] = 0
    return v

def tudo(esp, h=2.5, faces=(26000, 21000, 25000), saida=None):
    from scipy.ndimage import gaussian_filter
    saida = Path(saida or AQUI.parent / 'web/src/areas/animal/corpo/modelo'); saida.mkdir(parents=True, exist_ok=True); pele = {'cao': pele_cao, 'gato': pele_gato}[esp]; print(esp, flush=True)
    C = {}
    for s in NOTAS:
        M = pele(h, s); f = np.concatenate([M.f[1:5][::-1], M.f]); C[s] = dict(f=np.clip(gaussian_filter(f, .7)[4:], -60, 60), lo=M.lo, h=h); print('  nota', s, flush=True)
    M.f = C[1]['f']; m = max(M.malha().split(only_watertight=False), key=lambda a: len(a.faces)); m = reduz(m, faces[0]); F = np.asarray(m.faces); V = {1: m.vertices.copy()}
    for a, b in zip(NOTAS, NOTAS[1:]): V[b] = segue(V[a], F, C[a], C[b])
    m = trimesh.Trimesh(V[5], F, process=False); A = Arquivo(); inteiro = espelho(m); A.guarda('pele', m, luz(m, 130, inteiro), .3, notas=[V[s] for s in (1, 3, 7, 9)])
    n = {'cao': nariz_cao, 'gato': nariz_gato}[esp](1.); n = reduz(n.malha(), 500); A.guarda('nariz', n, np.ones(len(n.vertices)))
    for z, y, x, r in {'cao': olhos_cao, 'gato': olhos_gato}[esp](): e = trimesh.creation.icosphere(3, r); e.apply_translation([x, y, z]); A.guarda('olhos', trimesh.Trimesh(e.vertices, e.faces, process=False), np.ones(len(e.vertices)))
    peso = A.grava(saida / f'{esp}-pele.bin')
    # orgaos: inteiros, porque um lado nao e igual ao outro
    A = Arquivo(); O = {k: alisa(M.malha(), 6, False) for k, M in orgaos(2.2 if h < 3 else 4).items()}; O = {k: trimesh.Trimesh(leva(m.vertices, esp), m.faces, process=False) for k, m in O.items()}; q = {'coracao': 1.3, 'pulmao': 2.2, 'figado': 1.3, 'estomago': .7, 'baco': .4, 'rins': .8, 'intestino': 3, 'bexiga': .3}; tot = sum(q.values())
    for k, m in O.items(): m = max(m.split(only_watertight=False), key=lambda a: len(a.faces)) if k not in ('pulmao', 'rins') else m; m = reduz(m, faces[1] * q[k] / tot, False); A.guarda(k, m, luz(m, 45), .4)
    peso += A.grava(saida / f'{esp}-orgaos.bin')
    # ossos: a metade esquerda, cada um com a parte de faces que a area dele pede
    L = []
    for k, l in esqueleto(esp).items():
        fino = 1.3 if k in ('mao', 'pe', 'cranio', 'cauda') or k[:7] == 'costela' else 1.8; m = alisa(faz_osso(l, fino if h < 3 else 3).malha(), 3); L.append(m)
    ar = np.array([m.area for m in L]); w = ar ** .62; w = w / w.sum(); L = [reduz(m, faces[2] * q) for m, q in zip(L, w)]; m = trimesh.util.concatenate(L); m = trimesh.Trimesh(m.vertices, m.faces, process=False); A = Arquivo(); A.guarda('ossos', m, luz(m, 60, espelho(m)), .3); peso += A.grava(saida / f'{esp}-ossos.bin'); print(f'  {esp}: {peso / 1024:.0f} KB no ar', flush=True); return {**{f'p{s}': trimesh.Trimesh(V[s], F, process=False) for s in NOTAS}, 'nariz': n, 'olhos': e, 'ossos': m, **O}

if __name__ == '__main__':
    quais = [a for a in sys.argv[1:] if a in ('cao', 'gato')] or ['cao', 'gato']; r = '--rascunho' in sys.argv
    for e in quais: tudo(e, 4. if r else 2.5, saida=sys.argv[sys.argv.index('--rascunho') + 1] if r else None)
