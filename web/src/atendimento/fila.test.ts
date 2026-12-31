import { expect, it } from 'vitest';
import type { Compromisso } from '../nucleo/tipos';
import { proximoDe } from './fila';

const c = (id: string, situacao: string, h: string, mais: object = {}): Compromisso => ({ id, situacao, profissional_id: 'x', inicio: `2026-01-05T${h}:00Z`, fim: `2026-01-05T${h.slice(0, 3)}50:00Z`, chegou_em: null, ...mais }) as unknown as Compromisso;
const AGORA = '2026-01-05T13:00:00Z';

it('quem chegou primeiro passa na frente de quem ainda vem', () => {
  const v = [c('a', 'marcado', '13:00'), c('b', 'chegou', '15:00', { chegou_em: '2026-01-05T12:50:00Z' }), c('d', 'chegou', '14:00', { chegou_em: '2026-01-05T12:55:00Z' })];
  expect(proximoDe(v, 'x', AGORA, null)?.id).toBe('b');
});
it('sem recepção, ninguém marca chegada: vale o próximo horário que não passou', () => {
  const v = [c('foi', 'marcado', '11:00'), c('fim', 'finalizado', '12:00'), c('tarde', 'marcado', '16:00'), c('vez', 'confirmado', '14:00'), c('outra', 'marcado', '13:00', { profissional_id: 'y' })];
  expect(proximoDe(v, 'x', AGORA, null)?.id).toBe('vez');
  expect(proximoDe(v.slice(0, 2), 'x', AGORA, null)).toBeUndefined();
});
it('atrasada uma hora, a seguinte ainda é a do horário que vem depois desta', () => {
  const v = [c('faltou', 'marcado', '09:00'), c('esta', 'finalizado', '10:00'), c('vez', 'confirmado', '11:00'), c('tarde', 'marcado', '16:00')];
  expect(proximoDe(v, 'x', AGORA, 'esta')?.id).toBe('vez');
});
