import { describe, expect, it } from 'vitest';
import { fita, resumo, situacao, type Pacote } from './regra';

const p = (x: Partial<Pacote>): Pacote => ({ id: '1', versao: 1, paciente_id: 'p', paciente: 'Rui', nome: 'Dez sessões', tipo_id: null, tipo: null, total: 10, preco: 100_000, validade: null, vendido_em: '2026-12-01', antes: 0, feitas: 0, pago: 0, a_receber: 0, atrasado: 0, ultima: null, proxima: null, parado_em: null, parado_motivo: null, devolvido: null, venceu: false, feito: 0, a_atender: 0, passou: 0, ...x });
const conta = (v: string[]): Record<string, number> => v.reduce<Record<string, number>>((t, c) => ({ ...t, [c]: (t[c] ?? 0) + 1 }), {});

describe('pacotes', () => {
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
    expect(situacao(p({ parado_em: '2026-12-20', devolvido: 0 })).t).toBe('Parou em 20/12');
    expect([resumo(p({ feitas: 9 })), resumo(p({ feitas: 10 }))]).toEqual(['9 de 10 feitas, falta 1', '10 de 10 feitas']);
  });
});
