import { describe, expect, it } from 'vitest';
import { comoFica, quemFica, type FichaCurta, type Previa } from './repetidos';

const f = (id: string, horarios: number, criada_em: string): FichaCurta => ({ id, nome: 'Nair', nascimento: null, telefone: null, com_cpf: false, criada_em, versao: 1, horarios });
describe('juntar fichas', () => {
  it('fica a mais usada, e no empate a mais antiga', () => {
    expect(quemFica(f('a', 0, '2024'), f('b', 9, '2026'))).toEqual({ sai: 'a', fica: 'b' });
    expect(quemFica(f('a', 2, '2026'), f('b', 2, '2024'))).toEqual({ sai: 'a', fica: 'b' });
  });
  it('o que falta na que fica vem da outra, e o que as duas têm vale o da que fica', () => {
    const lado = { id: '', nome: 'Nair', nascimento: null, telefone: null, email: null, convenio: null, com_cpf: false, criada_em: '', versao: 1 };
    const p: Previa = { sai: { ...lado, telefone: '11', email: 'a@b' }, fica: { ...lado, telefone: '22' }, vai_junto: [], avisos: [], impede: null };
    const c = Object.fromEntries(comoFica(p).map((x) => [x.k, x]));
    expect(c.email).toMatchObject({ vem: true, diferente: false });
    expect(c.telefone).toMatchObject({ vem: false, diferente: true });
    expect(c.com_cpf).toMatchObject({ sai: null, fica: null });
  });
});
