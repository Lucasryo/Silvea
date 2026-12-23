import { expect, it } from 'vitest';
import { entre, par, recorte, sugestoes } from './regra';

it('começa pela primeira contra a mais nova', () => {
  const f = { anexo_id: 'a', feito_em: '2026-01-01', titulo: '', atendimento_id: null };
  expect(par({ serie: 'x', fotos: [f, f, f] })).toEqual({ antes: 0, depois: 2 });
  expect(par(undefined)).toEqual({ antes: 0, depois: 0 });
});
it('diz o tempo entre as duas', () => {
  expect([entre('2026-01-01', '2026-01-01'), entre('2026-01-01', '2026-01-02'), entre('2026-01-01', '2026-01-29'), entre('2026-01-01', '2026-07-01'), entre('2023-12-21', '2026-12-21')]).toEqual(['no mesmo dia', '1 dia entre as duas', '4 semanas entre as duas', '6 meses entre as duas', '3 anos entre as duas']);
});
it('recorta o meio na proporção da anterior', () => {
  expect(recorte(1920, 1080, 3 / 4)).toEqual({ x: 555, y: 0, w: 810, h: 1080 });
  expect(recorte(1080, 1920, 3 / 4)).toEqual({ x: 0, y: 240, w: 1080, h: 1440 });
});
it('não sugere a série que já existe', () => {
  expect(sugestoes(['podologia'], [{ serie: 'planta do pe direito', fotos: [] }])).toEqual(['Planta do pé esquerdo', 'Unhas do pé direito', 'Unhas do pé esquerdo']);
});
