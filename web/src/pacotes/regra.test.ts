import { describe, expect, it } from 'vitest';
import { dasParcelas, deFora, fita, nomeDoPacote, resumo, situacao, viraPacote, type Pacote } from './regra';

const p = (x: Partial<Pacote>): Pacote => ({ id: '1', versao: 1, paciente_id: 'p', paciente: 'Rui', nome: 'Dez sessões', tipo_id: null, tipo: null, total: 10, preco: 100_000, validade: null, vendido_em: '2026-12-01', antes: 0, feitas: 0, pago: 0, a_receber: 0, atrasado: 0, ultima: null, proxima: null, parado_em: null, parado_motivo: null, devolvido: null, a_devolver: 0, venceu: false, feito: 0, a_atender: 0, passou: 0, ...x });
const conta = (v: string[]): Record<string, number> => v.reduce<Record<string, number>>((t, c) => ({ ...t, [c]: (t[c] ?? 0) + 1 }), {});

describe('pacotes', () => {
  it('o nome não repete a palavra sessão', () => {
    expect(nomeDoPacote(10, 'Sessão de fisioterapia')).toBe('10 sessões de fisioterapia');
    expect(nomeDoPacote(1, 'Acupuntura')).toBe('1 sessão de acupuntura');
    expect(nomeDoPacote(5, 'RPG')).toBe('5 sessões de RPG');
    expect(nomeDoPacote(8)).toBe('Pacote de 8 sessões');
  });
  it('orçamento fechado de um serviço repetido vira pacote', () => {
    const i = { ordem: 1, procedimento_id: null, descricao: 'Fisioterapia', detalhe: null, preco: 10_000, quantidade: 10 } as Parameters<typeof viraPacote>[0]['itens'][number];
    const o = { itens: [i], situacao: 'fechado', pacote_id: null } as const;
    expect(viraPacote({ ...o, itens: [i] })).toEqual({ total: 10, nome: 'Fisioterapia' });
    expect([{ ...o, itens: [i], pacote_id: 'p' }, { ...o, itens: [i, i] }, { ...o, itens: [{ ...i, quantidade: 1 }] }, { ...o, itens: [i], situacao: 'enviado' as const }].map(viraPacote)).toEqual([null, null, null, null]);
  });
  it('a fita mostra o que cada lado deve', () => {
    expect(conta(fita(p({ feitas: 3, pago: 50_000 })))).toEqual({ feita: 3, paga: 2, livre: 5 });
    expect(conta(fita(p({ feitas: 6, pago: 40_000 })))).toEqual({ feita: 4, deve: 2, livre: 4 });
    // Sessão paga pela metade ainda não é paga; pacote pago inteiro cobre todas, mesmo com centavo que não divide.
    expect(conta(fita(p({ total: 3, preco: 100_000, pago: 66_666 })))).toEqual({ paga: 1, livre: 2 });
    expect(conta(fita(p({ total: 3, preco: 100_000, pago: 100_000 })))).toEqual({ paga: 3 });
  });
  it('uma frase por pacote, a que mais importa', () => {
    expect(situacao(p({ venceu: true, validade: '2026-12-10', atrasado: 5 }))).toEqual({ t: 'Venceu em 10/12 com 10 sessões', pesa: true });
    expect(situacao(p({ proxima: '2026-12-28' }))).toEqual({ t: 'Próxima em 28/12', pesa: false });
    expect(situacao(p({ feitas: 10, passou: 20_000 })).t).toMatch(/Terminou, falta pagar R\$\s200/);
    expect(situacao(p({ parado_em: '2026-12-20', devolvido: 0, a_receber: 3_334 }))).toMatchObject({ t: expect.stringMatching(/falta pagar R\$\s33,34/), pesa: true });
    expect(dasParcelas({ a_receber: 50_000, passou: 16_667 }, 0)).toMatch(/166,67 continuam a receber\. O resto/);
    expect(dasParcelas({ a_receber: 50_000, passou: 16_667 }, 5_000)).toBe('As parcelas abertas saem do caixa.');
    expect(dasParcelas({ a_receber: 0, passou: 5 }, 0)).toBe('');
    expect(situacao(p({ parado_em: '2026-12-20', devolvido: 0 })).t).toBe('Parou em 20/12');
    expect(situacao(p({ parado_em: '2026-12-20', devolvido: 5_000, a_devolver: 5_000 })).t).toMatch(/50 a devolver/);
    expect(situacao(p({ parado_em: '2026-12-20', devolvido: 5_000 })).t).toMatch(/50 de volta à pessoa/);
    expect([resumo(p({ feitas: 9 })), resumo(p({ feitas: 10 }))]).toEqual(['9 de 10 feitas, falta 1', '10 de 10 feitas']);
  });
});
it('diz quantos ficaram fora da lista, e só fala do total para quem o vê', () => {
  const soma = { a_atender: 0, passou: 0, sessoes: 0, a_receber: 0 };
  expect([0, 1, 12].map((mais) => deFora({ mais, soma }))).toEqual(['', 'Mais 1 pacote não aparece aqui. O total conta todos.', 'Mais 12 pacotes não aparecem aqui. O total conta todos.']);
  expect(deFora({ mais: 2, soma: null })).toBe('Mais 2 pacotes não aparecem aqui.');
});
