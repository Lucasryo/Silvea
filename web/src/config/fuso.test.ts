import { expect, it } from 'vitest';
import { efeito, type Fuso } from './fuso';

const f: Fuso = { fuso: 'America/Sao_Paulo', escolhas: [], marcados: 2, primeiro: '2026-12-22T12:00:00Z' };
const agora = Date.parse('2026-12-21T13:20:00Z');

it('diz o relógio de antes e o de depois, e que o combinado não anda', () => {
  const l = efeito(f, 'America/Manaus', agora);
  expect(l[0]).toBe('O relógio da clínica passa de 10:20 para 09:20.');
  expect(l[1]).toContain('2 horários marcados continuam na mesma hora do relógio: o próximo, das 09:00, segue às 09:00.');
  expect(l[2]).toBe('O que já passou não muda.');
});
it('sem nada marcado, diz isso', () => {
  expect(efeito({ ...f, marcados: 0, primeiro: null }, 'America/Noronha', agora)).toEqual(['O relógio da clínica passa de 10:20 para 11:20.', 'Não há nada marcado para frente.', 'O que já passou não muda.']);
});
