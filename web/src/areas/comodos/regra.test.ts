import { describe, expect, it } from 'vitest';
import type { Achado } from '../mapas/regra';
import { aparece, COMODOS, emTexto, estadoDos, MOVEIS, noChao, ondeCaiu, PAREDES, projeta, type Olho } from './regra';

const olho: Olho = { giro: 0.6, alto: 0.62, escala: 60, cx: 4, cy: 3.8, mx: 300, my: 220 };
const a = (x: Partial<Achado>): Achado => ({ id: 'x', paciente_id: 'p', atendimento_id: null, mapa: 'casa', lugar: 'sala', tipo: 'tapete', grau: null, nota: null, combinado: null, situacao: 'aberto', quando: '2026-12-21T13:00:00Z', resolvido_em: null, por: null, pode_mudar: true, versao: 1, ...x });

describe('a casa por cômodos', () => {
  it('tocar no chão de um cômodo cai nele, em qualquer giro', () => {
    for (const giro of [0, 0.6, 2.1, 3.9, 5.5]) for (const c of COMODOS) {
      const o = { ...olho, giro }, p = projeta(o, c.chao[0] + c.chao[2] / 2, c.chao[1] + c.chao[3] / 2, 0);
      expect(ondeCaiu(noChao(o, p.x, p.y))).toBe(c.v);
    }
    expect(ondeCaiu({ x: -1, y: -1 })).toBeNull();
  });
  it('nenhum cômodo pisa no outro', () => {
    for (const p of COMODOS) for (const q of COMODOS) if (p !== q) {
      const [x, y, l, f] = p.chao, [u, v, m, g] = q.chao;
      expect(x + l > u + 1e-9 && u + m > x + 1e-9 && y + f > v + 1e-9 && v + g > y + 1e-9, `${p.v} e ${q.v}`).toBe(false);
    }
  });
  it('todo móvel com risco fala de um risco que o cômodo tem', () => {
    for (const b of [...MOVEIS, ...PAREDES]) if (b.tipo) expect(COMODOS.find((c) => c.v === b.c)!.riscos.map((r) => r.v), `${b.c} ${b.tipo}`).toContain(b.tipo);
  });
  it('resolvido tira o tapete e põe a barra', () => {
    const tapete = MOVEIS.find((b) => b.c === 'sala' && b.tipo === 'tapete')!, barra = MOVEIS.find((b) => b.c === 'banheiro' && b.so)!;
    expect([aparece(tapete, new Map()), aparece(barra, new Map())]).toEqual([true, false]);
    const e = estadoDos([a({ situacao: 'resolvido' }), a({ lugar: 'banheiro', tipo: 'sem_apoio', situacao: 'resolvido' })]);
    expect([aparece(tapete, e), aparece(barra, e)]).toEqual([false, true]);
    expect(aparece(tapete, estadoDos([a({ situacao: 'resolvido' }), a({})]))).toBe(true);
  });
  it('o texto diz o risco e o combinado', () => {
    expect(emTexto([a({ grau: 3, combinado: 'Tirar o tapete.' }), a({ lugar: 'banheiro', tipo: 'assento' }), a({ tipo: 'fio', situacao: 'resolvido' })])).toBe('Sala: tapete solto (forte), combinado: tirar o tapete.\nBanheiro: vaso baixo.');
  });
});
