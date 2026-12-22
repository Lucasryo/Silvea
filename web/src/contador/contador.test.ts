import { describe, expect, it } from 'vitest';
import { acertos, emUmaLinha, maiores, quantas, type Pasta } from './regra';

const pasta = (mais: Partial<Pasta> = {}): Pasta => ({ mes: '2026-11', corre: false, entrou: 50000, saiu: 19000, taxas: 600, sobra: 30400, a_entrar: 7000, a_sair: 900, formas: [], categorias: [], arquivos: [], falta: [], ...mais });
const limpo = (t: string): string => t.replace(/\u00a0/g, ' ');

describe('pasta do contador', () => {
  it('cada pendência leva a uma tela que existe, no mês certo', () => {
    expect(acertos(pasta({ falta: [{ id: 'repasse_aberto', quantos: 2, valor: 7000 }] }), true)).toEqual([]);
    const v = acertos(pasta({ falta: ['sem_confirmar_entrada', 'sem_confirmar_saida', 'nota_recusada', 'nota_na_fila', 'nota_sem_xml', 'repasse_aberto', 'sem_papel', 'coisa_nova'].map((id, i) => ({ id, quantos: i + 1, valor: id === 'nota_sem_xml' ? null : 7000 })) }));
    expect(v).toHaveLength(7);
    expect(new Set(v.map((x) => x.href))).toEqual(new Set(['/caixa?mes=2026-11', '/notas', '/repasses?mes=2026-11']));
    expect(v[0]!.t).toBe('1 pagamento venceu sem confirmação');
    expect(v[1]!.t).toBe('2 contas venceram sem confirmação');
    expect(JSON.stringify(v)).not.toMatch(/null|undefined|NaN|[\u2013\u2014]/);
  });
  it('diz o mês em uma linha, também quando faltou e quando não houve nada', () => {
    expect(limpo(emUmaLinha(pasta(), '2026-12-21'))).toBe('Entrou R$ 500, saiu R$ 190 e sobrou R$ 304, já sem as taxas');
    expect(limpo(emUmaLinha(pasta({ sobra: -100 }), '2026-12-21'))).toContain('faltou R$ 1,');
    expect(emUmaLinha(pasta({ entrou: 0, saiu: 0 }), '2026-12-21')).toBe('Nenhum dinheiro confirmado em novembro');
  });
  it('junta as menores sem perder um centavo', () => {
    const v = [5, 1, 9, 3, 2, 0].map((n, i) => ({ nome: `F${i}`, quantos: 1, entrou: n, saiu: 0 }));
    const m = maiores(v, 'entrou');
    expect(m.map((f) => f.valor)).toEqual([9, 5, 3, 3]);
    expect(m.at(-1)!.nome).toBe('Outras');
    expect(maiores(v, 'saiu')).toEqual([]);
  });
  it('conta cada folha na palavra dela', () => {
    expect([quantas('recibos', 1), quantas('caixa', 2), quantas('notas', 3)]).toEqual(['1 recibo', '2 linhas', '3 notas']);
  });
});
