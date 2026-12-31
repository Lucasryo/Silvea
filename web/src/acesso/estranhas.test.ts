import { expect, it } from 'vitest';
import type { SessaoAberta } from '../gestao/tipos';
import { juntaEstranhas, sinaisDe } from './estranhas';

const s = (id: string, quem: string, h: number, onde = 'Chrome no Linux', sinal: 'hora' | 'aparelho_novo' = 'hora'): SessaoAberta => ({ id, pessoa: { id: quem, nome: quem, cargo: 'Profissional' }, aparelho: { tipo: 'pc', nome: onde }, desde: `2026-01-05T${h}:00:00Z`, visto_em: `2026-01-05T${h}:10:00Z`, minha: false, sinais: [{ id: sinal, texto: sinal === 'hora' ? `Entrou fora de hora, às ${h} horas.` : 'Primeira vez neste aparelho.' }] });

it('a mesma pessoa no mesmo aparelho vira uma pergunta, com a mais nova na frente', () => {
  const g = juntaEstranhas([s('a', 'ana', 21), s('b', 'ana', 23), s('c', 'rui', 22), s('d', 'ana', 22)]);
  expect(g.map((x) => x.map((y) => y.id))).toEqual([['b', 'd', 'a'], ['c']]);
  expect(sinaisDe(g[0]!)).toBe('Entrou fora de hora, às 23 horas. Entrou fora de hora, às 22 horas. Entrou fora de hora, às 21 horas');
});
it('outro aparelho ou outro motivo continua separado, para ninguém confirmar sem ver', () => {
  expect(juntaEstranhas([s('a', 'ana', 21), s('b', 'ana', 22, 'Safari no iPhone'), s('c', 'ana', 23, 'Chrome no Linux', 'aparelho_novo')])).toHaveLength(3);
});
