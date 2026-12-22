"""Refaz ferramentas/modelo/corpo.bin a partir do BodyParts3D.

Uso: python ferramentas/modelo3d.py PASTA
PASTA tem obj/ e partof_element_parts.txt, isa_element_parts.txt (ver ferramentas/modelo/ORIGEM.md).
Precisa de: numpy scipy trimesh embreex fast_simplification scikit-image
O modelo resultante e obra derivada, licenca CC BY-SA 2.1 JP.
"""
import sys, json, zlib, struct, collections
from pathlib import Path
import numpy as np, trimesh, scipy.sparse as sp, scipy.sparse.linalg as sl, fast_simplification as fs
from scipy.spatial import cKDTree
from scipy.ndimage import gaussian_filter, binary_dilation, binary_erosion, binary_closing
from skimage.measure import marching_cubes

PASTA = Path(sys.argv[1]); SAIDA = Path(__file__).parent / 'modelo' / 'corpo.bin'
E = 1.80 / 1719.4
rng = np.random.default_rng(7)
NOMES = collections.defaultdict(set)
for f in ('partof_element_parts.txt', 'isa_element_parts.txt'):
    for l in (PASTA / f).read_text(encoding='utf-8').splitlines()[1:]:
        _, n, e = l.split('\t'); NOMES[n.lower()].add(e)

def le(ids):
    """junta pecas; troca eixos para x esquerda, y cima, z frente, em metros"""
    v, f, n = [], [], 0
    for i in sorted(ids):
        p = PASTA / 'obj' / f'{i}.obj'
        if not p.exists(): continue
        m = trimesh.load(p, process=False, force='mesh'); v.append(m.vertices); f.append(m.faces + n); n += len(m.vertices)
    v, f = np.vstack(v), np.vstack(f)
    return trimesh.Trimesh(np.c_[v[:, 0], v[:, 2] + 78.18, -v[:, 1] - 92] * E, f, process=True)

def conceito(*n): return set().union(*[NOMES[k] for k in n])
def vizinhos(n, F):
    e = np.vstack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]); a = sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr(); a = ((a + a.T) > 0).astype(float)
    return sp.diags(1 / np.maximum(1, np.asarray(a.sum(1)).ravel())) @ a
def alisa(m, it, lam=.55, volta=-.58):
    P = vizinhos(len(m.vertices), m.faces); v = m.vertices.copy()
    for _ in range(it): v += lam * (P @ v - v); v += volta * (P @ v - v)
    return trimesh.Trimesh(v, m.faces, process=False)
def esfera(n):
    i = np.arange(n) + .5; y = 1 - 2 * i / n; r = np.sqrt(1 - y * y); a = i * np.pi * (3 - 5 ** .5); return np.c_[np.cos(a) * r, y, np.sin(a) * r]
def tampas(F):
    e = np.vstack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]); d = set(map(tuple, e)); pr = {b: a for a, b in d if (b, a) not in d}; vis = set(); L = []
    for s in list(pr):
        l, q = [], s
        while q not in vis and q in pr: vis.add(q); l.append(q); q = pr[q]
        if len(l) > 2: L.append(l)
    return L

def campo(m, h, banda=4):
    """campo de distancia com sinal numa grade regular"""
    lo = m.bounds[0] - h * 5; n = np.ceil((m.bounds[1] + h * 5 - lo) / h).astype(int)
    g = np.stack(np.meshgrid(*[lo[i] + np.arange(n[i]) * h for i in (0, 1)], indexing='ij'), -1).reshape(-1, 2) + 1.3e-5
    loc, ri, _ = m.ray.intersects_location(np.c_[g, np.full(len(g), lo[2] - .01)], np.tile([0, 0, 1.], (len(g), 1)))
    od = np.lexsort((loc[:, 2], ri)); ri = ri[od]; zz = loc[od, 2]; zs = lo[2] + np.arange(n[2]) * h; den = np.zeros((n[0] * n[1], n[2]), bool)
    ini = np.flatnonzero(np.r_[True, ri[1:] != ri[:-1]])
    for a, b in zip(ini, np.r_[ini[1:], len(ri)]):
        c = zz[a:b]; c = c[np.r_[True, np.diff(c) > 1e-6]]
        for i in range(0, len(c) // 2 * 2, 2): den[ri[a], (zs > c[i]) & (zs < c[i + 1])] = True
    den = den.reshape(n); b = binary_dilation(den, iterations=banda) & ~binary_erosion(den, iterations=banda)
    pts, fi = trimesh.sample.sample_surface(m, 2000000, seed=1); q = np.argwhere(b) * h + lo; d, k = cKDTree(pts).query(q, workers=-1)
    pl = np.abs(((q - pts[k]) * m.face_normals[fi[k]]).sum(1)); d = np.where(d < h * 1.2, pl, d); f = np.where(den, -1., 1.) * banda * h; f[b] = np.where(den[b], -d, d)
    return f, lo, n
def superficie(f, lo, h):
    v, t, _, _ = marching_cubes(f, 0); m = trimesh.Trimesh(v * h + lo, t); m = max(m.split(only_watertight=False), key=lambda a: len(a.faces))
    if m.volume < 0: m.invert()
    return m

def pele():
    """casca externa, olhos fechados, bacia neutra: serve para qualquer paciente"""
    # a pele vem em duas cascas coladas na boca e nos olhos: as normais do arquivo mantem as duas separadas
    m = trimesh.load(PASTA / 'obj' / 'FJ2810.obj', process=True, force='mesh'); m = max(m.split(only_watertight=False), key=lambda a: len(a.faces)); v = m.vertices
    m = trimesh.Trimesh(np.c_[v[:, 0], v[:, 2] + 78.18, -v[:, 1] - 92] * E, m.faces, process=False); m.merge_vertices(merge_norm=True); V, F = m.vertices.copy(), np.asarray(m.faces); novas = [F]
    for l in tampas(F):
        c = len(V); V = np.vstack([V, V[l].mean(0)]); novas.append(np.array([[c, l[i], l[(i + 1) % len(l)]] for i in range(len(l))]))
    F = np.vstack(novas); x, y, z = V.T; livre = ((x / .075) ** 2 + ((y - .855) / .095) ** 2 < 1) & (z > -.01)
    n = len(V); L = sp.identity(n) - vizinhos(n, F); Q = (L.T @ L).tocsr(); i, j = np.flatnonzero(livre), np.flatnonzero(~livre); V[i] = sl.spsolve(Q[i][:, i].tocsc(), -Q[i][:, j] @ V[j])
    h = .0028; f, lo, n = campo(trimesh.Trimesh(V, F, process=False), h); g = gaussian_filter(f, 4.8)
    X, Y, Z = [lo[i] + np.arange(n[i]) * h for i in range(3)]; q = (X[:, None, None] / .085) ** 2 + ((Y[None, :, None] - .875) / .075) ** 2
    w = np.clip(2 * (1 - q), 0, 1) * np.clip((Z[None, None, :] + .01) / .04, 0, 1); w = w * w * (3 - 2 * w)
    return alisa(superficie(f * (1 - w) + g * w, lo, h), 5)

def pulmoes():
    """o BodyParts3D so traz bronquios e vasos: a superficie e o envelope suavizado deles, um por lado"""
    r = []
    for lado in ('left lung', 'right lung'):
        m = le(conceito(lado)); p, _ = trimesh.sample.sample_surface(m, 400000, seed=2); s = 1 if lado[0] == 'l' else -1; p = p[p[:, 0] * s > .012]
        h = .0035; lo = p.min(0) - .05; n = np.ceil((p.max(0) + .05 - lo) / h).astype(int); g = np.zeros(n); np.add.at(g, tuple(((p - lo) / h).astype(int).T), 1.)
        b = binary_closing(binary_dilation(g > 0, iterations=2), iterations=9); m = superficie(.5 - gaussian_filter(b.astype(float), 2.2), lo, h); r.append(alisa(m, 10))
    return trimesh.util.concatenate(r)

def forma(f, a, b, h=.0016):
    n = np.ceil((np.array(b) - a) / h).astype(int); g = np.meshgrid(*[a[i] + np.arange(n[i]) * h for i in range(3)], indexing='ij'); return superficie(f(*g), np.array(a), h)
def elip(x, y, z, c, r):
    a = np.sqrt(((x - c[0]) / r[0]) ** 2 + ((y - c[1]) / r[1]) ** 2 + ((z - c[2]) / r[2]) ** 2); return (a - 1) * min(r)
def une(a, b, k): h = np.maximum(k - np.abs(a - b), 0) / k; return np.minimum(a, b) - h * h * k / 4

def expostas(m, n=96):
    """tira o que nunca se ve por fora (nucleos, paredes internas)"""
    c = m.triangles_center; N = m.face_normals; ok = np.zeros(len(c), bool)
    for d in esfera(n):
        s = np.sign(N @ d); s[s == 0] = 1; i = np.flatnonzero((~ok) & (s > 0))
        if len(i): ok[i[~m.ray.intersects_any(c[i] + N[i] * 2e-5, np.tile(d, (len(i), 1)))]] = True
    m = trimesh.Trimesh(m.vertices, m.faces[ok], process=False); m.remove_unreferenced_vertices(); return m
def reduz(m, alvo):
    if len(m.faces) < alvo * .7 and m.is_watertight: m = m.subdivide_loop(1)
    if len(m.faces) <= alvo: return m
    v, f = fs.simplify(np.asarray(m.vertices * 1000, 'float32'), np.asarray(m.faces), target_count=alvo); m = trimesh.Trimesh(v / 1000., f, process=True); m.update_faces(m.nondegenerate_faces()); m.remove_unreferenced_vertices(); return m
def oclusao(m, alcance, extra=None, n=72):
    """luz que chega em cada vertice"""
    N = m.vertex_normals; o = m.vertices + N * 4e-4; r = np.zeros(len(o)); t = np.zeros(len(o)); cena = m if extra is None else trimesh.util.concatenate([m, extra])
    for d in esfera(n):
        c = N @ d; i = np.flatnonzero(c > .05); loc, ri, _ = cena.ray.intersects_location(o[i], np.tile(d, (len(i), 1)), multiple_hits=False); luz = np.ones(len(i)); luz[ri] = np.clip(np.linalg.norm(loc - o[i][ri], axis=1) / alcance, 0, 1) ** .7; r[i] += c[i] * luz; t[i] += c[i]
    return r / np.maximum(t, 1e-6)

def ordena(F, nv):
    """segue triangulos vizinhos e numera vertices por ordem de uso: comprime muito melhor"""
    dono = collections.defaultdict(list)
    for i, t in enumerate(F.tolist()):
        for k in range(3): a, b = t[k], t[(k + 1) % 3]; dono[(min(a, b), max(a, b))].append(i)
    vis = np.zeros(len(F), bool); saida = []; G = F.tolist()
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
def guarda(nome, m, ao, cab, corpo):
    F, ant = ordena(np.asarray(m.faces), len(m.vertices)); v = m.vertices[ant]; ao = ao[ant]; lo, hi = m.bounds; q = np.round((v - lo) / (hi - lo).max() * 16383).astype(int)
    topo = np.maximum.accumulate(np.r_[-1, F.ravel()])[:-1] + 1; idx = topo - F.ravel()
    corpo.append(b''.join(planos(zig(np.diff(q[:, i], prepend=0)), 2) for i in range(3)) + np.diff(np.round(ao * 63).astype(int), prepend=0).astype(np.int8).tobytes() + planos(idx, 3))
    cab.append([nome, len(v), len(F), [round(float(x), 5) for x in lo], round(float((hi - lo).max()), 5)]); print(f'{nome:12} {len(v):6} v {len(F):6} f  luz {ao.min():.2f} a {ao.max():.2f}  caixa {m.bounds.round(3).tolist()}', flush=True)

def tudo():
    """nome: (como fazer, triangulos, alcance da sombra). Baco e tireoide nao existem no BodyParts3D: formas nossas, no lugar anatomico"""
    arte = conceito('systemic artery', 'systemic arterial system', 'aorta'); veia = conceito('systemic vein', 'superior vena cava', 'inferior vena cava', 'vein') - arte
    dentro = conceito('heart', 'liver', 'left lung', 'right lung', 'brain', 'pulmonary vascular system'); arte -= dentro - conceito('aorta'); veia -= dentro - conceito('superior vena cava', 'inferior vena cava')
    org = lambda *i: lambda: expostas(le(i))
    def baco(): return forma(lambda x, y, z: np.maximum(elip(x, y, z, (.098, 1.200, -.052), (.022, .050, .034)), -elip(x, y, z, (.070, 1.200, -.030), (.022, .034, .030))), (.06, 1.13, -.10), (.13, 1.27, 0))
    def tireoide():
        t = le(['FJ2541']).vertices; t = t[(t[:, 1] > 1.455) & (t[:, 1] < 1.50)]; cx, cz = np.median(t[:, 0]), t[:, 2].max()
        return forma(lambda x, y, z: une(np.minimum(elip(x, y, z, (cx - .016, 1.484, cz - .007), (.009, .022, .010)), elip(x, y, z, (cx + .016, 1.484, cz - .007), (.009, .022, .010))), elip(x, y, z, (cx, 1.474, cz + .002), (.017, .007, .005)), .008), (cx - .04, 1.44, cz - .04), (cx + .04, 1.53, cz + .03))
    return {'pele': (pele, 46000, .30), 'ossos': (lambda: le(conceito('bone organ', 'cartilage organ')), 76000, .05), 'arterias': (lambda: le(arte), 34000, .03), 'veias': (lambda: le(veia), 20000, .03),
        'cerebro': (org(*conceito('brain')), 15000, .02), 'coracao': (org(*conceito('heart')), 12000, .03), 'pulmao': (pulmoes, 6000, .05), 'figado': (org(*conceito('liver')), 5000, .05), 'vesicula': (org('FJ2817'), 700, .03),
        'estomago': (lambda: le(['FJ2564']), 3500, .04), 'pancreas': (org('FJ1895', 'FJ2629'), 2500, .03), 'rins': (org('FJ3145', 'FJ3147', 'FJ3144', 'FJ3146'), 6000, .03), 'grosso': (org(*conceito('large intestine')), 9000, .03),
        'fino': (org(*conceito('small intestine')), 14000, .02), 'bexiga': (lambda: le(['FJ3149']), 1000, .04), 'baco': (baco, 1200, .03), 'tireoide': (tireoide, 1200, .03)}
def camada(k):
    faz, alvo, alc = tudo()[k]; m = reduz(faz(), alvo); return k, m, oclusao(m, alc)

if __name__ == '__main__':
    from multiprocessing import Pool
    with Pool(3) as p: P = {k: (m, a) for k, m, a in p.imap_unordered(camada, list(tudo()), chunksize=1)}
    cab, corpo = [], []
    for k in tudo():
        m, a = P[k]; guarda(k, m, a, cab, corpo)
        if len(sys.argv) > 2: m.export(Path(sys.argv[2]) / f'{k}.ply')
    c = json.dumps(cab, separators=(',', ':')).encode(); bruto = struct.pack('<I', len(c)) + c + b''.join(corpo); z = zlib.compressobj(9, zlib.DEFLATED, -15); d = z.compress(bruto) + z.flush()
    SAIDA.parent.mkdir(exist_ok=True); SAIDA.write_bytes(d); print(sum(x[2] for x in cab), 'triangulos,', len(bruto), 'bytes, comprimido', len(d))
