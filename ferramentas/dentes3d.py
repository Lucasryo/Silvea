"""Refaz ferramentas/modelo/dentes.bin a partir do BodyParts3D.

Uso: python -I ferramentas/dentes3d.py PASTA   (PASTA tem os FJ*.obj dos dentes, ver ferramentas/modelo/ORIGEM.md)
Precisa de: numpy scipy shapely trimesh embreex fast_simplification scikit-image
Guarda so o lado direito do paciente (11 a 18 e 41 a 48): o acervo e simetrico e a tela espelha.
Dentes 11 a 17 e 41 a 47 sao do acervo. Sisos, gengiva e canais sao formas nossas, feitas a partir deles.
O modelo resultante e obra derivada, licenca CC BY-SA 2.1 JP.
"""
import sys, json, zlib, struct, collections
from pathlib import Path
import numpy as np, trimesh, fast_simplification as fs
from scipy.spatial import cKDTree
from scipy.ndimage import gaussian_filter, label
from skimage.measure import marching_cubes, find_contours, approximate_polygon

PASTA = Path(sys.argv[1]); SAIDA = Path(__file__).parent / 'modelo' / 'dentes.bin'
E = 1 / 40; CENTRO = np.array([-.65, -155., 1457.5])   # milimetro para a unidade da tela, e o ponto (0,0,0)
FJ = {11: 1279, 12: 1280, 13: 1281, 14: 1277, 15: 1278, 16: 1276, 17: 1275, 41: 1272, 42: 1273, 43: 1274, 44: 1269, 45: 1271, 46: 1268, 47: 1270}
# altura da coroa e do dente inteiro, em mm, de tabela de anatomia: diz onde a raiz comeca
COROA = {11: 10.5 / 23.5, 12: 9 / 22, 13: 10 / 27, 14: 8.5 / 22.5, 15: 8.5 / 22.5, 16: 7.5 / 19.5, 17: 7.2 / 18.5, 18: 6.8 / 17.5, 41: 9 / 21.5, 42: 9.5 / 23.5, 43: 11 / 27, 44: 8.5 / 22.5, 45: 8 / 22.5, 46: 7.8 / 21.5, 47: 7.4 / 20, 48: 7.2 / 18}

def le(n):
    m = trimesh.load(PASTA / f'FJ{FJ[n]}.obj', process=True, force='mesh'); m = max(m.split(only_watertight=False), key=lambda a: len(a.faces)); m.fill_holes(); m.fix_normals()
    v = m.vertices - CENTRO; m = trimesh.Trimesh(np.c_[v[:, 0], v[:, 2], -v[:, 1]], m.faces, process=True)
    return m.subdivide_loop(1)
def siso(n, D):
    """terceiro molar: segundo molar menor, um passo atras na arcada e um pouco inclinado"""
    a, b = D[n - 2], D[n - 1]; ca, cb = a.bounds.mean(0), b.bounds.mean(0); s = 1 if n < 40 else -1
    m = b.copy(); m.apply_translation(-cb); m.apply_scale([.90, .86, .90]); m.apply_transform(trimesh.transformations.rotation_matrix(np.radians(-7 * s), [1, 0, 0])); m.apply_transform(trimesh.transformations.rotation_matrix(np.radians(5), [0, 1, 0]))
    p = cb - ca; p /= np.linalg.norm(p); m.apply_translation(cb + p * (9.6 if n < 40 else 11.6)); m.apply_translation([0, .9 if n < 40 else 1.0, 0]); return m

def eixos(n, D):
    """quadro do dente: h desce da ponta da coroa a raiz, u aponta para o meio da boca, v para fora"""
    m = D[n]; v = m.vertices; cima = n < 40; y = v[:, 1]; t = (y - y.min()) / np.ptp(y); t = t if cima else 1 - t
    a = v[t < .28].mean(0); b = v[(t > .55)].mean(0); h = (b - a) / np.linalg.norm(b - a)
    viz = [k for k in (n - 1, n + 1) if k in D]; c = lambda k: D[k].bounds.mean(0)
    tan = c(viz[0]) - c(viz[-1]) if len(viz) > 1 else (c(n - 1) - c(n) if n - 1 in D else None)
    if n % 10 == 1: tan = np.array([1., 0, .12])
    tan = tan * [1, 0, 1]; u = tan - h * (tan @ h); u /= np.linalg.norm(u); w = np.cross(u, h); w *= np.sign(w @ (a * [1, 0, 1] - [0, 0, -14]) or 1)
    H = v @ h; h0, L = H.min(), np.ptp(H); ch = L * COROA[n]; cor = v[H < h0 + ch * .92]; U, W = cor @ u, cor @ w; cu, cw = (U.max() + U.min()) / 2, (W.max() + W.min()) / 2
    return {'u': u, 'v': w, 'h': h, 'o': u * cu + w * cw + h * h0, 'mu': np.ptp(U) / 2, 'mv': np.ptp(W) / 2, 'c': ch, 'l': L}
def canais(n, m, q):
    """fatias da raiz: cada ilha e um canal. Devolve o caminho de cada um, da camara a ponta"""
    c, L = q['c'], q['l']; base = q['o']; pts = []
    for h in np.linspace(c * .98, L - 1.6, 9):
        s = m.section(plane_origin=base + q['h'] * h, plane_normal=q['h'])
        ilhas = []
        if s is not None:
            for e in s.discrete:
                r = np.linalg.norm(e - e.mean(0), axis=1).mean()
                if len(e) > 5 and r > .45: ilhas.append((e.mean(0), r))
        pts.append(ilhas)
    fios = [[p] for p in (pts[-2] or pts[-3])]
    if len(pts[-1]) : 
        for p in pts[-1]:
            k = min(range(len(fios)), key=lambda i: np.linalg.norm(fios[i][0][0] - p[0]))
            if len(fios[k]) == 1: fios[k].append(p)
    for i in range(5, -1, -1):
        for f in fios:
            if pts[i]: f.insert(0, min(pts[i], key=lambda p: np.linalg.norm(p[0] - f[0][0])))
    # onde as raizes ainda estao juntas, o canal caminha do meio para a sua raiz
    r = []
    for f in fios:
        P = np.array([p[0] for p in f]); R = np.array([p[1] for p in f]); P[1:-1] = (P[:-2] + 2 * P[1:-1] + P[2:]) / 4; P[1:-1] = (P[:-2] + 2 * P[1:-1] + P[2:]) / 4
        P = np.vstack([base + q['h'] * c * .62 + (P[0] - base - q['h'] * c * .98) * .45, P]); r.append(np.c_[P, np.r_[R[0] * .26, np.minimum(R * .26, .75)]][:: 1])
    return r

def gengiva(D, Q, cima):
    """corpo em volta das raizes com a borda em arco no colo de cada dente"""
    h = .42; ns = [n for n in D if (n < 40) == cima]; P, N, dono = [], [], []
    for n in ns:
        for s in (1, -1):
            v = D[n].vertices * [s, 1, 1]; P.append(v); N.append(D[n].vertex_normals * [s, 1, 1]); dono += [(n, s)] * len(v)
    lo = np.min([p.min(0) for p in P], 0) - 6; hi = np.max([p.max(0) for p in P], 0) + 6; hi[0] = 2.1; n3 = np.ceil((hi - lo) / h).astype(int)
    X = np.stack(np.meshgrid(*[lo[i] + np.arange(n3[i]) * h for i in range(3)], indexing='ij'), -1).reshape(-1, 3); f = np.full(len(X), 9.)
    k = 1.7
    for (n, s), p, nn in zip([(n, s) for n in ns for s in (1, -1)], P, N):
        if s < 0 and n % 10 > 2: continue
        q = Q[n]; perto = np.all((X > p.min(0) - 7) & (X < p.max(0) + 7), 1); x = X[perto]; d, i = cKDTree(p).query(x, workers=-1); den = np.flatnonzero(((x - p[i]) * nn[i]).sum(1) < 0); den = den[D[n].contains(x[den] * [s, 1, 1])]; d[den] *= -1
        r = x * [s, 1, 1] - q['o']; u, v, H = r @ q['u'] / q['mu'], r @ q['v'] / q['mv'], r @ q['h']
        a = np.clip(np.abs(u) / np.maximum(np.hypot(u, v), 1e-6), 0, 1) ** 2; anter = n % 10 < 4
        margem = q['c'] * (.94 if anter else .86) - a * (3.0 if anter else 1.7); fundo = H - margem
        t = np.where(fundo < 0, -.35 + fundo * 5, -.35 + 2.7 * (1 - np.exp(-fundo / 2.6)) + np.clip(fundo - 4, 0, 9) * .10)
        t = np.where((d < 0) & (fundo > .4), np.maximum(t, 1), t); g = d - t; g = np.maximum(g, -4)
        e = np.maximum(k - np.abs(f[perto] - g), 0) / k; f[perto] = np.minimum(f[perto], g) - e * e * k / 4
    y = X[:, 1]; ponta = max(p[:, 1].max() for p in P) if cima else min(p[:, 1].min() for p in P)
    corte = (y - (ponta + .2)) if cima else ((ponta - .2) - y); e = np.maximum(3 - np.abs(f - corte), 0) / 3; f = np.maximum(f, corte) + e * e * 3 / 4
    # fim da arcada: arredonda atras do siso
    F = gaussian_filter(np.clip(f, -4, 4).reshape(n3), 1.0, mode='nearest'); v, t, _, _ = marching_cubes(F, 0); m = trimesh.Trimesh(v * h + lo, t); m = max(m.split(only_watertight=False), key=lambda a: len(a.faces))
    if m.volume < 0: m.invert()
    # so a metade direita, fechada no meio pela costura x = 0
    m = reduz(m, 22000); m = trimesh.intersections.slice_mesh_plane(m, [-1, 0, 0], [0, 0, 0]); m.merge_vertices(); return m

def esfera(n):
    i = np.arange(n) + .5; y = 1 - 2 * i / n; r = np.sqrt(1 - y * y); a = i * np.pi * (3 - 5 ** .5); return np.c_[np.cos(a) * r, y, np.sin(a) * r]
def oclusao(m, alcance, cena, n=96):
    N = m.vertex_normals; o = m.vertices + N * .02; r = np.zeros(len(o)); t = np.zeros(len(o))
    for d in esfera(n):
        c = N @ d; i = np.flatnonzero(c > .05); loc, ri, _ = cena.ray.intersects_location(o[i], np.tile(d, (len(i), 1)), multiple_hits=False); luz = np.ones(len(i)); luz[ri] = np.clip(np.linalg.norm(loc - o[i][ri], axis=1) / alcance, 0, 1) ** .7; r[i] += c[i] * luz; t[i] += c[i]
    return np.where(t > .5, r / np.maximum(t, 1e-6), 1)
def reduz(m, alvo):
    if len(m.faces) <= alvo: return m
    v, f = fs.simplify(np.asarray(m.vertices, 'float32'), np.asarray(m.faces), target_count=alvo); m = trimesh.Trimesh(v, f, process=True); m.update_faces(m.nondegenerate_faces()); m.remove_unreferenced_vertices(); return m
def silhueta(m, q):
    """contorno de frente, em decimos de mm: coroa embaixo nos de cima, em cima nos de baixo"""
    g = .15; r = m.sample(90000) - q['o']; x, y = -(r @ q['u']), r @ q['h']; w = int(16 / g); G = np.zeros((int(40 / g), w)); np.add.at(G, (((y + 2) / g).astype(int), ((x + 8) / g).astype(int)), 1); G = gaussian_filter((G > 0).astype(float), 1.6)
    c = max(find_contours(G, .42), key=len); c = approximate_polygon(c, 1.0)[:-1]; return [[round((b * g - 8) * 10), round((a * g - 2) * 10)] for a, b in c]

def ordena(F, nv):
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
def guarda(nome, m, ao, cab, corpo, extra=None):
    """mesmo formato do corpo.bin: a tela le os dois com o mesmo codigo"""
    F, ant = ordena(np.asarray(m.faces), len(m.vertices)); v = m.vertices[ant] * E; ao = ao[ant]; lo, hi = v.min(0), v.max(0); q = np.round((v - lo) / (hi - lo).max() * 16383).astype(int)
    topo = np.maximum.accumulate(np.r_[-1, F.ravel()])[:-1] + 1; idx = topo - F.ravel()
    corpo.append(b''.join(planos(zig(np.diff(q[:, i], prepend=0)), 2) for i in range(3)) + np.diff(np.round(ao * 63).astype(int), prepend=0).astype(np.int8).tobytes() + planos(idx, 3))
    cab.append([nome, len(v), len(F), [round(float(x), 5) for x in lo], round(float((hi - lo).max()), 5)] + ([extra] if extra else [])); print(f'{nome:8} {len(v):6} v {len(F):6} f  luz {ao.min():.2f} a {ao.max():.2f}  {(v.min(0)/E).round(1)} {(v.max(0)/E).round(1)}', flush=True)

if __name__ == '__main__':
    D = {n: le(n) for n in FJ}
    for n in (18, 48): D[n] = siso(n, {**D})
    D = dict(sorted(D.items())); Q = {n: eixos(n, D) for n in D}; f3 = lambda a, e=1: [round(float(x) * e, 4) for x in a]
    cab, corpo = [], []; G = {k: gengiva(D, Q, k == 'cima') for k in ('cima', 'baixo')}
    for n, m in D.items():
        q = Q[n]; m = reduz(m, 4600 if n % 10 > 5 else 3000); C = canais(n, m, q)
        guarda(str(n), m, oclusao(m, 2.4, m), cab, corpo, {'u': f3(q['u']), 'v': f3(q['v']), 'h': f3(q['h']), 'o': f3(q['o'], E), 'm': f3([q['mu'], q['mv'], q['c'], q['l']], E), 'r': [[f3(p, E) for p in c] for c in C], 's': silhueta(m, q)})
    for k, g in G.items():
        todos = trimesh.util.concatenate([g] + [trimesh.Trimesh(m.vertices * [s, 1, 1], m.faces if s > 0 else m.faces[:, ::-1], process=False) for n, m in D.items() if (n < 40) == (k == 'cima') for s in (1, -1)]); guarda(k, g, oclusao(g, 3.5, todos), cab, corpo)
        if len(sys.argv) > 2: g.export(Path(sys.argv[2]) / f'{k}.ply')
    if len(sys.argv) > 2:
        for n, m in D.items(): m.export(Path(sys.argv[2]) / f'{n}.ply')
    c = json.dumps(cab, separators=(',', ':')).encode(); bruto = struct.pack('<I', len(c)) + c + b''.join(corpo); z = zlib.compressobj(9, zlib.DEFLATED, -15); d = z.compress(bruto) + z.flush()
    SAIDA.write_bytes(d); print(sum(x[2] for x in cab), 'triangulos, comprimido', len(d), 'canais', {n: len(canais(n, D[n], Q[n])) for n in D})
