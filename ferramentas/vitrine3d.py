"""Recorta e afina as pecas que o site usa: python -I ferramentas/vitrine3d.py [peca ...]
Le os modelos ja feitos em web/src e grava um arquivo por capitulo em web/src/vitrine/pecas, no formato de web/src/corpo/malha.ts.
Cada arquivo sai centrado e na mesma escala: a tela nao sabe de onde veio, e o modelo inteiro do sistema nao vai para o site.
Coracao, arterias, dentes, ossos, mao, busto e pe derivam do BodyParts3D (CC BY-SA 2.1 JP): ver ferramentas/modelo/ORIGEM.md."""
import collections, json, struct, sys
from pathlib import Path
import fast_simplification as fs
import numpy as np
import trimesh

RAIZ = Path(__file__).resolve().parent.parent / 'web/src'
SAIDA = RAIZ / 'vitrine/pecas'


def le(arq):
    b = np.frombuffer((RAIZ / arq).read_bytes(), np.uint8); n = struct.unpack('<I', b[:4].tobytes())[0]; r = {}; j = 4 + n
    for c in json.loads(b[4:4 + n].tobytes()):
        nome, nv, nf, lo, lado = c[:5]; v = np.empty((nv, 3))
        for k in range(3):
            p = j + k * nv * 2; z = b[p:p + nv].astype(np.int64) | (b[p + nv:p + 2 * nv].astype(np.int64) << 8); v[:, k] = lo[k] + np.cumsum((z >> 1) ^ -(z & 1)) / 16383 * lado
        ao = np.cumsum(b[j + nv * 6:j + nv * 7].astype(np.int8).astype(int)) / 63; p, m = j + nv * 7, nf * 3
        d = b[p:p + m].astype(np.int64) | (b[p + m:p + 2 * m].astype(np.int64) << 8) | (b[p + 2 * m:p + 3 * m].astype(np.int64) << 16)
        I = np.empty(m, np.int64); topo = -1
        for i, x in enumerate(d.tolist()):
            t = topo + 1 - x; I[i] = t
            if t > topo: topo = t
        r[nome] = (v, I.reshape(-1, 3), ao); j += nv * 7 + nf * 9
    return r


def corta(p, serve):
    v, F, ao = p; return limpa(v, F[serve(v[F].mean(1))], ao)
def limpa(v, F, ao):
    u, i = np.unique(F, return_inverse=True); return v[u], i.reshape(-1, 3), ao[u]
def junta(*ps):
    V, F, A, n = [], [], [], 0
    for v, f, a in ps: V.append(v); F.append(f + n); A.append(a); n += len(v)
    return np.concatenate(V), np.concatenate(F), np.concatenate(A)
def espelho(p):
    v, F, ao = p; w = v * [-1, 1, 1]; return junta(p, (w, F[:, ::-1], ao))
def reduz(p, alvo):
    v, F, ao = p
    if len(F) <= alvo: return p
    # A sombra guardada segue junto pelo ponto mais perto do original.
    from scipy.spatial import cKDTree
    a, f = fs.simplify((v * 1000).astype('float32'), F.astype('int32'), target_count=alvo); m = trimesh.Trimesh(a / 1000., f, process=True); m.update_faces(m.nondegenerate_faces()); m.remove_unreferenced_vertices()
    return np.asarray(m.vertices), np.asarray(m.faces), ao[cKDTree(v).query(m.vertices)[1]]
def pedacos(p):
    v, F, ao = p; c = trimesh.graph.connected_component_labels(np.r_[F[:, :2], F[:, 1:]], node_count=len(v)); return [limpa(v, F[c[F[:, 0]] == k], ao) for k in np.unique(c[F[:, 0]])]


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
def grava(arq, pecas, meio, tam, fino=4095):
    """fino: quantos passos na maior medida. Menos passos, menos peso no ar."""
    cab, corpo = [], []
    for nome, (v, F, ao) in pecas:
        F, ant = ordena(F, len(v)); v = (v[ant] - meio) / tam; ao = ao[ant]; lo = v.min(0); lado = (v.max(0) - lo).max() * 16383 / fino; q = np.round((v - lo) / lado * 16383).astype(int)
        topo = np.maximum.accumulate(np.r_[-1, F.ravel()])[:-1] + 1
        corpo.append(b''.join(planos(zig(np.diff(q[:, i], prepend=0)), 2) for i in range(3)) + np.diff(np.round(np.clip(ao, 0, 1) * 63).astype(int), prepend=0).astype(np.int8).tobytes() + planos(topo - F.ravel(), 3))
        cab.append([nome, len(v), len(F), [round(float(x), 5) for x in lo], round(float(lado), 6)]); print(f'  {nome:8} {len(v):6} pontos {len(F):6} faces  {np.round(v.min(0), 2)} {np.round(v.max(0), 2)}', flush=True)
    c = json.dumps(cab, separators=(',', ':')).encode(); b = struct.pack('<I', len(c)) + c + b''.join(corpo); SAIDA.mkdir(exist_ok=True); (SAIDA / arq).write_bytes(b); print(f'{arq}: {len(b) // 1024} KB', flush=True)
def caixa(p): return (p[0].min(0) + p[0].max(0)) / 2, (p[0].max(0) - p[0].min(0)).max() / 2


def coracao():
    c = le('corpo/modelo/orgaos.bin')['coracao']; a = le('corpo/modelo/vasos.bin')['arterias']; m, t = caixa(c); v = le('corpo/modelo/vasos.bin')['veias']; grava('coracao.bin', [('coracao', c), ('arterias', reduz(a, 20000)), ('veias', reduz(v, 14000))], m, t, 8191)
def boca():
    d = le('arcada/modelo/dentes.bin'); n = [k for k in d if k.isdigit() and k not in ('18', '48')]; todos = junta(*[espelho(d[k]) for k in n]); m, t = caixa(todos); grava('boca.bin', [(k, d[k] if k == '46' else reduz(d[k], 1500)) for k in n], m, t, 8191)
def cao():
    p = le('areas/animal/corpo/modelo/cao-pele.bin'); o = le('areas/animal/corpo/modelo/cao-ossos.bin')['ossos']; c = le('areas/animal/corpo/modelo/cao-orgaos.bin')['coracao']
    m, t = caixa(espelho(p['pele'])); grava('cao.bin', [('pele', reduz(p['pele'], 16000)), ('nariz', p['nariz']), ('olhos', reduz(p['olhos'], 500)), ('ossos', reduz(o, 15000)), ('coracao', reduz(c, 1500))], m, t)
def perna():
    o = [p for p in pedacos(corta(le('corpo/modelo/ossos.bin')['ossos'], lambda c: (c[:, 0] > .012) & (c[:, 0] < .21) & (c[:, 1] < .97))) if len(p[1]) > 20 and p[0][:, 1].max() < .96]; g = collections.defaultdict(list)
    for p in o:
        lo, hi = p[0].min(0), p[0].max(0); y = (lo[1] + hi[1]) / 2
        if hi[1] - lo[1] > .3 and y > .5: g['femur'].append(p)
        elif lo[1] > .4 and hi[1] < .56 and hi[1] - lo[1] < .07: g['patela' if lo[2] > .005 else 'baixo'].append(p)
        elif hi[1] < .56: g['baixo'].append(p)
    for k in g: print('  ', k, len(g[k]))
    f, r, b = (junta(*g[k]) for k in ('femur', 'patela', 'baixo')); m, t = caixa(junta(f, b)); grava('perna.bin', [('femur', reduz(f, 7000)), ('patela', r), ('baixo', reduz(b, 15000))], m, t)
def mao():
    s = lambda c: (c[:, 0] > .2) & (c[:, 1] < 1.12) & (c[:, 1] > .6); p = corta(le('corpo/modelo/pele.bin')['pele'], s); o = corta(le('corpo/modelo/ossos.bin')['ossos'], s); m, t = caixa(p); grava('mao.bin', [('pele', p), ('ossos', reduz(o, 9000))], m, t)
def busto():
    p = corta(le('corpo/modelo/pele.bin')['pele'], lambda c: (c[:, 1] > 1.33) & (abs(c[:, 0]) < .26)); m, t = caixa(p); grava('busto.bin', [('pele', p)], m, t)
def pe():
    s = lambda c: (c[:, 0] > 0) & (c[:, 1] < .24); p = corta(le('corpo/modelo/pele.bin')['pele'], s); o = corta(le('corpo/modelo/ossos.bin')['ossos'], s); m, t = caixa(p); grava('pe.bin', [('pele', p), ('ossos', reduz(o, 12000))], m, t)


if __name__ == '__main__':
    for k in sys.argv[1:] or ['coracao', 'boca', 'cao', 'perna', 'mao', 'busto', 'pe']: globals()[k]()
