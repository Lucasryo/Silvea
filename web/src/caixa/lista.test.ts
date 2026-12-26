import { describe, expect, it } from 'vitest';
import type { Lancamento } from '../dinheiro/tipos';
import { aplica, filtra, oque, somas, type Filtro } from './lista';

const l = (x: Partial<Lancamento>): Lancamento => ({
  id: 'a', tipo: 'entrada', situacao: 'previsto', descricao: 'Fisioterapia, 10 sessões', categoria: 'orcamentos', valor: 40000, taxa: 0, forma: null, vence_em: '2026-12-27', dia: '2026-12-27',
  atrasado: false, confirmado_em: null, paciente: { id: 'p', nome: 'Pedro Vidal' }, convenio: null, orcamento_id: null, parcela: 1, parcelas: 3, cancelado_motivo: null, versao: 1, ...x,
});
const f = (x: Partial<Filtro> = {}): Filtro => ({ estado: 'tudo', sentido: 'tudo', dia: null, busca: '', ordem: { por: 'dia', desce: false }, ...x });
const itens = [l({}), l({ id: 'b', situacao: 'confirmado', dia: '2026-12-10', valor: 9900, paciente: null, parcelas: 1, descricao: 'Aluguel', categoria: 'aluguel', tipo: 'saida', forma: 'pix' }), l({ id: 'c', situacao: 'cancelado', dia: '2026-12-01' })];

describe('lista do caixa', () => {
  it('filtra por estado, sentido e dia', () => {
    expect(filtra(itens, f({ estado: 'espera' })).map((x) => x.id)).toEqual(['a']);
    expect(filtra(itens, f({ sentido: 'saida' })).map((x) => x.id)).toEqual(['b']);
    expect(filtra(itens, f({ dia: '2026-12-01' })).map((x) => x.id)).toEqual(['c']);
  });
  it('acha por pedaço do nome, sem acento, pela forma e pelo valor', () => {
    expect(filtra(itens, f({ busca: 'pedro sessoes' }))).toHaveLength(2);
    expect(filtra(itens, f({ busca: 'pix' })).map((x) => x.id)).toEqual(['b']);
    expect(filtra(itens, f({ busca: '99' })).map((x) => x.id)).toEqual(['b']);
    expect(filtra(itens, f({ busca: 'aluguel R$ 99,00' })).map((x) => x.id)).toEqual(['b']);
  });
  it('ordena por dia e por valor', () => {
    expect(filtra(itens, f()).map((x) => x.id)).toEqual(['c', 'b', 'a']);
    expect(filtra(itens, f({ ordem: { por: 'valor', desce: true } })).at(-1)!.id).toBe('b');
  });
  it('não repete o nome quando a descrição já é o nome', () => {
    expect(oque(itens[1]!)).toBe('');
    expect(oque(itens[0]!)).toBe('Fisioterapia, 10 sessões, 1 de 3');
  });
  it('mostra o lote como vai ficar, na lista e nas somas', () => {
    const v = [{ l: itens[0]!, faz: 'confirmar' as const, forma: 'credito' as const, taxa: 1200 }];
    const [a] = aplica(itens, v, '2026-12-22', '2026-12');
    expect(a).toMatchObject({ situacao: 'confirmado', dia: '2026-12-22', taxa: 1200 });
    const s = { entrou: 0, saiu: 9900, a_entrar: 40000, a_sair: 0, taxas: 0 };
    expect(somas(s, v, '2026-12-22', '2026-12')).toEqual({ entrou: 40000, saiu: 9900, a_entrar: 0, a_sair: 0, taxas: 1200 });
    // Confirmado hoje conta hoje: sai do mês que está na tela.
    expect(aplica(itens, v, '2027-01-04', '2026-12').map((x) => x.id)).toEqual(['b', 'c']);
    expect(somas(s, v, '2027-01-04', '2026-12').entrou).toBe(0);
  });
  it('quem mudou no servidor não é tocado pelo lote', () => {
    expect(aplica([l({ versao: 2, situacao: 'cancelado' })], [{ l: l({}), faz: 'cancelar', motivo: 'x' }], '2026-12-22', '2026-12')[0]!.cancelado_motivo).toBeNull();
  });
});
