import { describe, expect, it } from 'vitest';
import type { Lancamento } from '../dinheiro/tipos';
import { mesFalado, somaMes, ultimoDia } from '../dinheiro/mes';
import { curva, datas, esperando, fatias, formaDe, nomeCategoria, rio } from './rio';

let n = 0;
const l = (m: Partial<Lancamento>): Lancamento => ({
  id: String(++n), tipo: 'entrada', situacao: 'confirmado', descricao: 'x', categoria: 'atendimentos', valor: 1000, taxa: 0, forma: 'pix', vence_em: '2026-12-10', dia: '2026-12-10',
  atrasado: false, confirmado_em: null, paciente: null, convenio: null, orcamento_id: null, parcela: 1, parcelas: 1, cancelado_motivo: null, versao: 1, ...m,
});
const HOJE = '2026-12-21';

describe('rio do caixa', () => {
  const itens = [
    l({ valor: 5000, taxa: 150 }), l({ tipo: 'saida', valor: 2000, dia: '2026-12-15', categoria: 'equipe' }), l({ situacao: 'cancelado', valor: 9999 }),
    l({ situacao: 'previsto', valor: 700, dia: '2026-12-18', forma: null }), l({ situacao: 'previsto', valor: 3000, dia: '2026-12-31', forma: null }), l({ tipo: 'saida', situacao: 'previsto', valor: 500, dia: '2026-12-31', categoria: 'aluguel' }),
  ];
  const r = rio(itens, '2026-12', HOJE);
  const dia = (d: string): (typeof r)[number] => r.find((x) => x.dia === d)!;
  it('soma até hoje só o que aconteceu, já sem a taxa', () => {
    expect(r).toHaveLength(31);
    expect(dia('2026-12-09').acumulado).toBe(0);
    expect(dia('2026-12-10')).toMatchObject({ entrou: 5000, acumulado: 4850, previsto: false });
    expect(dia(HOJE).acumulado).toBe(2850);
  });
  it('atrasado conta de amanhã em diante, e o fim do mês soma tudo', () => {
    expect(dia('2026-12-18').a_entrar).toBe(700);
    expect(dia('2026-12-22')).toMatchObject({ previsto: true, acumulado: 3550 });
    expect(dia('2026-12-31').acumulado).toBe(6050);
  });
  it('mês que acabou não promete o que não entrou', () => {
    expect(rio(itens, '2026-12', '2027-01-04').at(-1)!.acumulado).toBe(2850);
  });
  it('de onde veio: por forma no que entrou, por categoria no resto, e fecha com o total', () => {
    expect(fatias([...itens, l({ forma: 'credito', valor: 8000 })], 'entrou').map((f) => [f.nome, f.valor])).toEqual([['Crédito', 8000], ['Pix', 5000]]);
    expect(fatias(itens, 'a_sair').map((f) => [f.nome, f.valor])).toEqual([['Aluguel e contas', 500]]);
  });
  it('o mais atrasado vem primeiro', () => {
    expect(esperando(itens).map((x) => x.dia)).toEqual(['2026-12-18', '2026-12-31', '2026-12-31']);
    expect(esperando(itens)[1]!.valor).toBe(3000);
  });
  it('parcelas caem no mesmo dia, ou no último quando o mês é curto', () => {
    expect(datas('2026-12-31', 4)).toEqual(['2026-12-31', '2027-01-31', '2027-02-28', '2027-03-31']);
  });
  it('a curva passa pelos pontos e não explode sem nenhum', () => {
    expect(curva([])).toBe('');
    expect(curva([{ x: 0, y: 1 }, { x: 10, y: 5 }])).toBe('M0 1C5 1 5 5 10 5');
  });
  it('nomes que a tela não conhece ainda se leem', () => {
    expect(nomeCategoria('taxa_de_uso')).toBe('Taxa de uso');
    expect(formaDe(null)).toBe('Sem forma');
  });
});
describe('meses', () => {
  it('andam pela virada do ano', () => {
    expect(somaMes('2026-12', 1)).toBe('2027-01');
    expect(somaMes('2026-01', -1)).toBe('2025-12');
    expect(ultimoDia('2028-02')).toBe('2028-02-29');
    expect(mesFalado('2026-11', HOJE)).toBe('novembro');
    expect(mesFalado('2025-11', HOJE)).toBe('novembro de 2025');
  });
});
