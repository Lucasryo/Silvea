import { expect, it } from 'vitest';
import { faltaOuFaz, idadeCurta, nascimentoDe } from './tempo';
const H = '2026-12-21';
it('diz o tempo sem conta', () => {
  expect(['2026-12-21', '2026-12-22', '2026-12-20', '2027-01-10', '2026-11-23', '2026-06-21', '2023-12-01'].map((d) => faltaOuFaz(d, H))).toEqual(['hoje', 'amanhã', 'ontem', 'em 20 dias', 'há 28 dias', 'há 6 meses', 'há 3 anos']);
});
it('idade de filhote em semanas, de adulto em anos', () => {
  expect(['2026-12-15', '2026-11-20', '2026-06-20', '2025-03-01', '2019-05-01'].map((d) => idadeCurta(d, H))).toEqual(['6 dias', '4 semanas', '6 meses', '21 meses', '7 anos']);
  expect(idadeCurta(null, H)).toBe('');
  expect(['2025-12-22', '2024-12-21', '2024-12-22', '2026-10-22', '2026-10-21'].map((d) => idadeCurta(d, H))).toEqual(['11 meses', '2 anos', '23 meses', '8 semanas', '2 meses']);
});
it('de "3 anos" sai um dia que volta a ser 3 anos', () => {
  expect(idadeCurta(nascimentoDe(3, 'anos', H), H)).toBe('3 anos');
  expect(idadeCurta(nascimentoDe(5, 'meses', H), H)).toBe('5 meses');
  for (let i = 2; i < 40; i++) for (const d of ['2026-12-27', '2028-02-29', '2027-03-31']) {
    expect(idadeCurta(nascimentoDe(i, 'anos', d), d)).toBe(`${i} anos`);
    if (i < 24) expect(idadeCurta(nascimentoDe(i, 'meses', d), d)).toBe(`${i} meses`);
  }
});
