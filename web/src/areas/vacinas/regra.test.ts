import { expect, it } from 'vitest';
import type { Dose } from '../tipos';
import { porVacina, proximaDose } from './regra';
const d = (vacina: string, aplicada_em: string, proxima_em: string | null): Dose => ({ id: aplicada_em + vacina, vacina, dose: null, aplicada_em, lote: null, fabricante: null, validade: null, local: null, por: null, fora: false, proxima_em, versao: 1 });
it('a dose nova atende a data que a antiga pedia', () => {
  const l = [d('Antirrábica', '2025-12-01', '2026-12-01'), d('antirrabica', '2026-11-30', '2027-11-30'), d('V10', '2026-12-01', '2026-12-22')];
  expect(porVacina(l).map((v) => [v.nome, v.doses.length, v.proxima])).toEqual([['V10', 1, '2026-12-22'], ['antirrabica', 2, '2027-11-30']]);
  expect(proximaDose(l)?.nome).toBe('V10');
  expect(proximaDose([d('V10', '2026-12-01', null)])).toBe(undefined);
});
