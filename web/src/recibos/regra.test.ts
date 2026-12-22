import { expect, it } from 'vitest';
import { anoDaDeclaracao, cpfCerto, mesmaPessoa, nomeDo, pagos, semSaida } from './regra';
import type { DoAno } from './tipos';

const linha = { lancamento_id: 'a', dia: '2026-03-02', descricao: 'Consulta', profissional: null, recibo: null, valor: 100 };
const d: DoAno = { ano: 2026, pagadores: [{ nome: 'Nair Coelho', cpf: '52998224725', total: 100 }, { nome: 'Raul', cpf: null, total: 200 }], itens: [{ ...linha, pagador: 'Nair C.', cpf: '52998224725' }, { ...linha, pagador: 'Raul', cpf: null }] };

it('até maio a declaração é do ano que passou', () => {
  expect(anoDaDeclaracao('2027-05-31')).toBe(2026);
  expect(anoDaDeclaracao('2026-12-21')).toBe(2026);
});
it('confere o CPF pela conta dele', () => {
  expect(cpfCerto('529.982.247-25')).toBe(true);
  expect(cpfCerto('529.982.247-26')).toBe(false);
  expect(cpfCerto('111.111.111-11')).toBe(false);
});
it('a mesma pessoa é o mesmo CPF, e cada uma leva só o que pagou', () => {
  expect(mesmaPessoa({ nome: 'A', cpf: '1' }, { nome: 'B', cpf: '1' })).toBe(true);
  expect(pagos(d, d.pagadores[0]!)).toHaveLength(1);
  expect(pagos(d, d.pagadores[1]!)[0]!.pagador).toBe('Raul');
});
it('com duas pessoas, quem está sem CPF não tem papel', () => {
  expect(semSaida(d, d.pagadores[1]!)).toBe(true);
  expect(semSaida({ ...d, pagadores: [d.pagadores[1]!] }, d.pagadores[1]!)).toBe(false);
});
it('devolução não se chama recibo', () => expect(nomeDo({ tipo: 'estorno', numero: '2026/00003' })).toBe('Comprovante de devolução 2026/00003'));
