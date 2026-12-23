"""Refaz web/src/areas/nutricao/corpo/medido.bin, o corpo que muda de forma com as medidas, a partir do MakeHuman (CC0).

Uso: python -I ferramentas/corpo_medido.py PASTA_DO_MAKEHUMAN [ONDE_GRAVAR]
A pasta e o repositorio makehumancommunity/makehuman (ver ferramentas/modelo/ORIGEM.md). Precisa de numpy, scipy e trimesh com embreex.

Sai um manequim: rosto liso, sem detalhe intimo nenhum, ja vestido. So metade do corpo vai no arquivo; a tela espelha.
Formato: 4 bytes com o tamanho do cabecalho; o cabecalho em JSON; por forma, 3 planos (x, y, z)
de 16 bits, em diferenca com zigue-zague, primeiro os bytes baixos e depois os altos (magro, gordo, forte, velho e grande sao a diferenca para o jovem do mesmo sexo);
por mascara, 1 plano de 8 bits; 1 bit por ponto que esta no meio do corpo; e os indices em 16 bits.
"""
import sys, json, zlib, heapq
from pathlib import Path
import numpy as np, trimesh, scipy.sparse as sp, scipy.sparse.linalg as sl

ALVO = 2500  # pontos em meio corpo
RACAS = ('african', 'asian', 'caucasian')  # a media das tres: nenhuma aparencia em particular

JUNTAS = ('shoulder', 'elbow', 'hand', 'knee', 'ankle')
def base(R):
    V, F, g, J = [], [], None, {}
    for l in open(R / '3dobjs' / 'base.obj', encoding='utf-8'):
        p = l.split()
        if not p: continue
        if p[0] == 'v': V.append([float(x) for x in p[1:4]])
        elif p[0] == 'g': g = p[1]
        elif p[0] == 'f' and g[:8] == 'joint-l-' and g[8:] in JUNTAS: J.setdefault(g[8:], set()).update(int(x.split('/')[0]) - 1 for x in p[1:])
        elif p[0] == 'f' and g == 'body': F.append([int(x.split('/')[0]) - 1 for x in p[1:]])
    return np.array(V), np.array(F), [sorted(J[k]) for k in JUNTAS]
def alvo(R, n, k):
    D = np.zeros((k, 3))
    for l in open(R / 'targets' / 'macrodetails' / f'{n}.target', encoding='utf-8'):
        if l[0] == '#' or not l.strip(): continue
        i, *d = l.split()
        if int(i) < k: D[int(i)] = [float(x) for x in d]
    return D
def formas(R, V, n):
    """por sexo: jovem, magro, gordo, forte e velho. Tudo em metros, com o pe no chao"""
    k = len(V); r = {}
    for s in ('female', 'male'):
        j = sum(alvo(R, f'{e}-{s}-young', k) for e in RACAS) / 3; o = sum(alvo(R, f'{e}-{s}-old', k) for e in RACAS) / 3; u = f'universal-{s}-young-'
        for nome, D in (('jovem', j), ('magro', j + alvo(R, u + 'minmuscle-minweight', k)), ('gordo', j + alvo(R, u + 'minmuscle-maxweight', k)), ('forte', j + alvo(R, u + 'maxmuscle-averageweight', k)), ('velho', o)):
            P = (V + D) * .1; r[s[0], nome] = P - [0, P[:n, 1].min(), 0]
    return r

def lapla(n, F):
    e = np.vstack([F[:, [i, (i + 1) % F.shape[1]]] for i in range(F.shape[1])]); a = sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr(); a = ((a + a.T) > 0).astype(float)
    return sp.identity(n) - sp.diags(1 / np.maximum(1, np.asarray(a.sum(1)).ravel())) @ a
def degrau(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def limpa(P0, Q):
    """tira o que fica dentro da cabeca (boca, orbitas) e fecha os buracos com um leque"""
    T = np.vstack([Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]]); m = trimesh.Trimesh(P0, T, process=False); cab = P0[:, 1] > np.ptp(P0[:, 1]) * .86
    i = np.arange(400) + .5; y = 1 - 2 * i / 400; r = np.sqrt(1 - y * y); a = i * np.pi * (3 - 5 ** .5); d = np.c_[np.cos(a) * r, y, np.sin(a) * r]
    q = np.flatnonzero(cab); N = m.vertex_normals[q]; abre = np.zeros(len(q))
    for v in d: abre += ~m.ray.intersects_any(P0[q] + N * 2e-4, np.tile(v, (len(q), 1))) & (N @ v > 0)
    dentro = np.zeros(len(P0), bool); dentro[q[abre / 200 < .16]] = True
    Q = Q[~dentro[Q].any(1)]
    # a maior peca e o corpo
    e = np.vstack([Q[:, [i, (i + 1) % 4]] for i in range(4)]); _, c = sp.csgraph.connected_components(sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (len(P0),) * 2)); g = np.bincount(c[Q[:, 0]]).argmax(); Q = Q[c[Q[:, 0]] == g]
    e = np.vstack([Q[:, [i, (i + 1) % 4]] for i in range(4)]); s = set(map(tuple, e)); vai = {}
    for a, b in s:
        if (b, a) not in s: vai.setdefault(b, []).append(a)
    lacos = []
    while vai:
        a = next(iter(vai)); l = [a]
        while True:
            n = vai[l[-1]].pop()
            if not vai[l[-1]]: del vai[l[-1]]
            if n == a: break
            l.append(n)
        lacos.append(l)
    return Q, lacos

def monta(R):
    V, Q, J = base(R); n = Q.max() + 1; r = formas(R, V, n); juntas = {k: [P[j].mean(0) for j in J] for k, P in r.items()}; r = {k: P[:n] for k, P in r.items()}; meio = (r['f', 'jovem'] + r['m', 'jovem']) / 2; Q, lacos = limpa(meio, Q); T = [Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]]; print('buracos fechados', [len(l) for l in lacos])
    novos = []
    for l in lacos: T.append(np.array([[n + len(novos), l[i], l[(i + 1) % len(l)]] for i in range(len(l))])); novos.append(l)
    X = {k: np.vstack([P] + [P[l].mean(0)[None] for l in novos]) for k, P in r.items()}; T = np.vstack(T)
    usa = np.unique(T); de = np.full(n + len(novos), -1); de[usa] = np.arange(len(usa)); T = de[T]; X = {k: P[usa] for k, P in X.items()}; return X, T, juntas

def cotan(P, T):
    """laplaciano que respeita o tamanho de cada triangulo, com a area de cada ponto"""
    n = len(P); r = []
    for i in range(3):
        a, b, c = T[:, i], T[:, (i + 1) % 3], T[:, (i + 2) % 3]; u, v = P[a] - P[c], P[b] - P[c]; k = np.clip((u * v).sum(1) / np.maximum(1e-12, np.linalg.norm(np.cross(u, v), axis=1)), .02, 8) / 2; r.append((a, b, k))
    a, b, k = (np.concatenate(q) for q in zip(*r)); W = sp.coo_matrix((k, (a, b)), (n, n)).tocsr(); W = W + W.T
    ar = np.linalg.norm(np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]), axis=1) / 6; M = np.zeros(n)
    for i in range(3): np.add.at(M, T[:, i], ar)
    return sp.diags(np.asarray(W.sum(1)).ravel()) - W, np.maximum(M, 1e-8)
def alisa(X, T):
    """manequim: rosto e orelhas viram superficie lisa, e a roupa passa reta por cima do que e intimo.
    A mesma conta vale para todas as formas, entao a mistura delas continua lisa. `raio` e o tamanho do que some, em metros."""
    P = (X['f', 'jovem'] + X['m', 'jovem']) / 2; x, y, z = P.T; n = len(P); ax = abs(x); raio = np.full(n, .0015)
    def solta(m, v): raio[:] = np.exp(np.log(raio) * (1 - m) + np.log(v) * m)
    solta(degrau(.95, 1.05, y) * (1 - degrau(1.30, 1.36, y)) * (1 - degrau(.17, .19, ax)), .014)  # tronco: um tecido por cima
    solta(degrau(1.425, 1.45, y) * (1 - degrau(1.585, 1.62, y)) * degrau(-.005, .04, z), .021)  # rosto: fica so a ideia de testa, nariz e queixo
    solta(1. * ((ax > .0665) & (y > 1.45) & (y < 1.60) & (z > -.05)), .3)  # orelhas
    peito = degrau(1.09, 1.13, y) * (1 - degrau(1.27, 1.32, y)) * degrau(.03, .06, z) * (1 - degrau(.15, .17, ax)); solta(peito, .019)
    solta(1 - degrau(.045, .075, y), .012)  # pes: sem os dedos
    solta(np.exp(-((x / .03) ** 2 + ((y - 1.0) / .035) ** 2) ** 2) * (z > 0), .04)  # umbigo
    solta(degrau(.70, .74, y) * (1 - degrau(.80, .86, y)) * (1 - degrau(.05, .085, ax)) * (z > -.03), .035)
    solta(degrau(.72, .76, y) * (1 - degrau(.93, .98, y)) * (1 - degrau(.035, .075, ax)) * (z < 0), .035)
    dom = P
    L = lapla(n, T); dom = sl.spsolve((sp.diags(np.where(raio > .2, 0, 1.) + 1e-9) + (L.T @ L)).tocsc(), np.where(raio > .2, 0, 1.)[:, None] * P)
    for _ in range(3):
        C, M = cotan(dom, T); W = M * np.where(raio > .2, 1e-3, raio ** -4.); f = sl.splu((sp.diags(W) + C @ sp.diags(1 / M) @ C).tocsc()); Y = np.where((raio > .2)[:, None], dom, P); dom = f.solve(W[:, None] * Y)
    def passa(Q, r=None):
        w = W if r is None else M * np.where(raio > .2, 1e-3, r ** -4.); g = f if r is None else sl.splu((sp.diags(w) + C @ sp.diags(1 / M) @ C).tocsc()); topo = np.argmax(y)
        R = g.solve(w[:, None] * np.where((raio > .2)[:, None], dom + Q[topo] - P[topo], Q)); R[ax < 1e-6, 0] = 0; return R
    S = {k: passa(Q, np.maximum(raio, .034 * peito) if k[1] == 'gordo' else None) for k, Q in X.items()}
    # daqui para cima o corpo cresce por igual, sem repetir as dobras
    largo = np.maximum(raio, .062 - .044 * np.maximum(degrau(.17, .21, ax) * (y > .9), 1 - degrau(.50, .62, y)))
    for s in 'fm': S[s, 'grande'] = S[s, 'jovem'] + passa(X[s, 'gordo'], largo) - passa(X[s, 'jovem'], largo)
    return S

def reduz(X, T, ms, alvo_n):
    """junta arestas pelo erro somado de todas as formas ao mesmo tempo (quadricas em varias dimensoes, Garland e Heckbert, 1998)"""
    ks = list(X); P = np.hstack([X[k] * (1 if k[1] == 'jovem' else .6) for k in ks]); n, d = P.shape; B = X['f', 'jovem'] + X['m', 'jovem']; meio = np.abs(B[:, 0]) < 1e-7
    A, b, c = np.zeros((n, d, d)), np.zeros((n, d)), np.zeros(n)
    def soma(vs, p, eixos, w):
        Ai = np.eye(d) - sum(np.outer(e, e) for e in eixos); bi = sum((p @ e) * e for e in eixos) - p; ci = p @ p - sum((p @ e) ** 2 for e in eixos)
        for v in vs: A[v] += w * Ai; b[v] += w * bi; c[v] += w * ci
    for t in T:
        p, q, r = P[t]; e1 = q - p; ar = np.linalg.norm(np.cross(B[t[1]] - B[t[0]], B[t[2]] - B[t[0]])) / 8; e1 = e1 / np.linalg.norm(e1); e2 = r - p; e2 = e2 - (e2 @ e1) * e1; e2 /= max(1e-12, np.linalg.norm(e2)); soma(t, p, (e1, e2), ar + 1e-9)
    e = np.vstack([T[:, [i, (i + 1) % 3]] for i in range(3)]); s = set(map(tuple, e))
    for u, v in s:
        if (v, u) not in s: l = np.linalg.norm(P[v] - P[u]); soma((u, v), P[u], ((P[v] - P[u]) / l,), l * l * .5)
    faces = {i: tuple(t) for i, t in enumerate(T)}; de = [set() for _ in range(n)]
    for i, t in faces.items():
        for v in t: de[v].add(i)
    viz = lambda v: {x for i in de[v] for x in faces[i]} - {v}
    P = P.copy(); B = B.copy(); vez = np.zeros(n, int); monte = []
    def erro(u, v):
        if meio[u] and meio[v] and (len(de[u] & de[v]) != 1): return None
        M, bb, cc = A[u] + A[v], b[u] + b[v], c[u] + c[v]; op = [0., 1., .5] if meio[u] == meio[v] else [0.] if meio[u] else [1.]
        r = []
        for t in op: x = P[u] * (1 - t) + P[v] * t; r.append((x @ M @ x + 2 * bb @ x + cc, t))
        q, t = min(r); L = np.linalg.norm(B[u] - B[v]) / 2; return max(q, 0) + 2e-3 * L ** 4 + 1e-14, t
    def poe(u, v):
        r = erro(u, v)
        if r: heapq.heappush(monte, (r[0], u, v, vez[u], vez[v], r[1]))
    for u, v in {(min(a), max(a)) for a in e.tolist()}: poe(u, v)
    vivos = n
    while vivos > alvo_n and monte:
        _, u, v, a, z, t = heapq.heappop(monte)
        if vez[u] != a or vez[v] != z or not de[u] or not de[v]: continue
        com = de[u] & de[v]; vu, vv = viz(u), viz(v)
        if len(vu & vv) != len(com) or len(vu | vv) > 12: continue
        nb = B[u] * (1 - t) + B[v] * t; ruim = False
        for i in (de[u] | de[v]) - com:
            f = faces[i]; q = [B[x] for x in f]; w = [nb if x in (u, v) else B[x] for x in f]; n0, n1 = np.cross(q[1] - q[0], q[2] - q[0]), np.cross(w[1] - w[0], w[2] - w[0])
            if n0 @ n1 < .35 * np.linalg.norm(n0) * np.linalg.norm(n1) or np.linalg.norm(n1) < .06 * max(np.linalg.norm(w[(j + 1) % 3] - w[j]) for j in range(3)) ** 2: ruim = True; break
        if ruim: continue
        P[u] = P[u] * (1 - t) + P[v] * t; B[u] = nb; ms[u] = ms[u] * (1 - t) + ms[v] * t; A[u] += A[v]; b[u] += b[v]; c[u] += c[v]; meio[u] |= meio[v]
        for i in com:
            for x in faces.pop(i): de[x].discard(i)
        for i in list(de[v]): faces[i] = tuple(u if x == v else x for x in faces[i]); de[u].add(i)
        de[v] = set(); vez[u] += 1; vez[v] += 1; vivos -= 1
        for x in viz(u): poe(min(u, x), max(u, x))
    usa = np.array([i for i in range(n) if de[i]]); novo = np.full(n, -1); novo[usa] = np.arange(len(usa)); T = novo[np.array(list(faces.values()))]; P = P[usa]
    return {k: P[:, i * 3:i * 3 + 3] / (1 if k[1] == 'jovem' else .6) for i, k in enumerate(ks)}, T, ms[usa], meio[usa]

def mascaras(X, T, J):
    """o que cada ponto e: braco que gira, onde cada medida manda e onde ha roupa"""
    P = (X['f', 'jovem'] + X['m', 'jovem']) / 2; H = np.ptp(P[:, 1]); x, y, z = P.T; x = np.abs(x); O, C, M, K, Z = (np.array(J['f', 'jovem']) + np.array(J['m', 'jovem'])) / 2
    L = lapla(len(P), T); tronco = x < .3
    # a axila: o ponto mais alto do vao entre braco e tronco
    bx = np.linspace(.10, .24, 57); m = trimesh.Trimesh(P, T, process=False); alt = []
    for a in bx:
        l, _, _ = m.ray.intersects_location([[a, .8, O[2]]], [[0, 1, 0]]); h = np.sort(l[:, 1]); h = h[h > .95]; alt.append(h[0] if len(h) else 0)
    i = int(np.argmax(alt)); ax = np.array([bx[i], alt[i]]); d = (C - O)[:2]; d /= np.linalg.norm(d); bis = d + [0, -1]; bis /= np.linalg.norm(bis); fora = (x - ax[0]) * -bis[1] + (y - ax[1]) * bis[0]
    u = (x - O[0]) * d[0] + (y - O[1]) * d[1]; acima = y > ax[1]; lado = np.where(acima, 1., fora > 0)
    braco = degrau(-.075, .055, u) * lado
    for _ in range(6): braco = braco - .5 * (L @ braco)
    braco[u > .09] = np.where(lado[u > .09] > 0, 1, braco[u > .09]); braco[(y < ax[1] - .10) & (fora < 0)] = 0
    ehb = (u > -.05) & (lado > 0)
    yc, yq = .625 * H, .495 * H; perna = (y < .47 * H)
    def sino(v, a, b, c, e): return np.where(v < b, degrau(a, b, v), 1 - degrau(c, e, v))
    cint = sino(y, yq, yc - .012, yc + .012, yc + .25) * (1 - np.clip(braco * 2, 0, 1)); quad = sino(y, .30 * H, yq - .012, yq + .012, yc) * (x < .27)
    a3 = C - O; f = np.clip(((np.c_[x, y, z] - O) @ a3) / (a3 @ a3), -2, 3); brc = sino(f, -.22, .42, .58, 1.30) * lado * degrau(-.03, .03, u + .06)
    # a fita da panturrilha vai na parte mais grossa
    def grosso(a): c = [l for l in m.section([0, 1, 0], [0, a, 0]).discrete if l[:, 0].mean() > .02]; return np.linalg.norm(np.diff(c[0], axis=0), axis=1).sum()
    yp = max(np.arange(.16, .25, .005) * H, key=grosso); print('panturrilha em', round(yp / H, 3), 'da altura'); pan = sino(y, Z[1] + .01, yp - .01, yp + .01, K[1] + .05) * (y < .5 * H)
    for m_ in (cint, quad, brc): m_[:] = m_ - .4 * (L @ m_)
    # roupa: distancia ate a barra, em metros, positiva por dentro
    cos_ = .575 * H; short = np.minimum(y - .385 * H, cos_ - y); short = np.where(x > .30, -.05, short)
    gola = np.hypot(x / .080, (y - 1.415) / np.where(z > O[2], .125, .060)) - 1; cava = np.minimum((x - .148) + (O[1] - y) * -.12, np.where(acima, .1, fora + .004))
    regata = np.minimum(np.minimum(y - cos_, gola * .08), -cava); regata = np.minimum(regata, 1.40 - y)
    # sombra de contato: quanto do ceu cada ponto ve
    i = np.arange(220) + .5; h = 1 - 2 * i / 220; r = np.sqrt(1 - h * h); t = i * np.pi * (3 - 5 ** .5); luz, soma = np.zeros(len(P)), np.zeros(len(P)); N = m.vertex_normals
    for v in np.c_[np.cos(t) * r, h, np.sin(t) * r]:
        c = np.clip(N @ v, 0, 1); q = np.flatnonzero(c > .02); livre = np.ones(len(P), bool); livre[q] = ~m.ray.intersects_any(P[q] + N[q] * 1e-3, np.tile(v, (len(q), 1))); luz += c * livre; soma += c
    luz = np.where(soma > 1e-6, luz / np.maximum(soma, 1e-6), 1)
    for _ in range(3): luz = luz - .5 * (L @ luz)
    return np.c_[luz, braco, cint, quad, brc, pan, np.clip(regata / .06, -1, 1) * .5 + .5, np.clip(short / .06, -1, 1) * .5 + .5], dict(h=H, cintura=yc, quadril=yq, panturrilha=yp)

def zig(a):
    d = np.diff(a, prepend=0, axis=0).astype(np.int64); return ((d << 1) ^ (d >> 63)).astype(np.uint32)
def fila(T, n):
    """ordem em que vizinho fica perto de vizinho: diferenca pequena, arquivo pequeno"""
    a = sp.coo_matrix((np.ones(len(T) * 3), (T.ravel(), np.roll(T, 1, 1).ravel())), (n, n)).tocsr(); return sp.csgraph.reverse_cuthill_mckee((a + a.T).tocsr(), symmetric_mode=True)
def grava(X, T, ms, meio, J, r, onde):
    n = len(ms); o = fila(T, n); de = np.empty(n, int); de[o] = np.arange(n); T = de[T]; T = np.array([np.roll(t, -int(np.argmin(t))) for t in T]); T = T[np.lexsort((T[:, 2], T[:, 1], T[:, 0]))]
    X = {k: v[o] for k, v in X.items()}; ms, meio = ms[o], meio[o]; q = 1e-4; planos, cab = [], []; ant = {}
    for k, v in X.items():
        v = v.copy(); v[meio, 0] = 0; i = np.round(v / q).astype(np.int64); ref = ant.get(k[0]); d = i - ref if ref is not None else i
        if ref is None: ant[k[0]] = i
        z = np.vstack([zig(d[:, j]) for j in range(3)]).astype(np.uint16); planos += [(z & 255).astype(np.uint8).tobytes(), (z >> 8).astype(np.uint8).tobytes()]; cab.append([*k, [[round(float(c), 4) for c in p] for p in J.get(k, J[k[0], 'gordo'])]])
    mb = np.round(ms.clip(0, 1) * 255).astype(np.int64); planos.append((np.diff(mb, prepend=0, axis=0) & 255).astype(np.uint8).T.tobytes()); planos.append(np.packbits(meio, bitorder='little').tobytes())
    t = np.stack([zig(T[:, 0]), ((T[:, 1] - T[:, 0]) << 1).astype(np.uint32), ((T[:, 2] - T[:, 0]) << 1).astype(np.uint32)]).astype(np.uint16); planos += [(t & 255).astype(np.uint8).tobytes(), (t >> 8).astype(np.uint8).tobytes()]
    c = json.dumps(dict(n=n, t=len(T), q=q, formas=cab, mascaras=['luz', 'gira', 'cintura', 'quadril', 'braco', 'panturrilha', 'regata', 'short'], **{k: round(float(v), 4) for k, v in r.items()}), separators=(',', ':')).encode()
    b = len(c).to_bytes(4, 'little') + c + b''.join(planos); onde.write_bytes(b); print(f'{n} pontos em meio corpo, {len(T)} triangulos, {len(b)} bytes, {len(zlib.compress(b, 9))} comprimidos')

if __name__ == '__main__':
    X, T, J = monta(Path(sys.argv[1]) / 'makehuman' / 'data'); X = alisa(X, T); ms, r = mascaras(X, T, J)
    B = X['f', 'jovem'] + X['m', 'jovem']; T = T[(B[T][:, :, 0] > -1e-7).all(1)]; usa = np.unique(T); de = np.full(len(B), -1); de[usa] = np.arange(len(usa)); X, T, ms = {k: v[usa] for k, v in X.items()}, de[T], ms[usa]
    X, T, ms, meio = reduz(X, T, ms, ALVO)
    grava(X, T, ms, meio, J, r, Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).parent.parent / 'web/src/areas/nutricao/corpo/medido.bin')
