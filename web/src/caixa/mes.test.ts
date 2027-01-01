import { expect, it } from 'vitest';
import { dizAcerto, quemFechou } from './mes';

it('diz quem fechou e quando, no relógio da clínica', () => {
  expect(quemFechou({ em: '2026-12-02T02:30:00Z', por: 'Nico Tavares' }, 'America/Sao_Paulo')).toBe('Fechado em 01/12 às 23:30 por Nico Tavares');
  expect(quemFechou({ em: '2026-12-02T12:00:00Z', por: null }, 'America/Sao_Paulo')).toBe('Fechado em 02/12 às 09:00');
});
it('cancelar o que é de mês fechado diz onde o dinheiro saiu', () => {
  expect(dizAcerto('Consulta', '2026-12-02', 'R$ 400,00')).toBe('Consulta: o mês deste pagamento já fechou. Saíram R$ 400,00 em 02/12, e aquele mês ficou igual');
});
