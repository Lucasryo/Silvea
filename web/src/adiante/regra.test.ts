import { describe, expect, it } from 'vitest';
import { apoio, comoFica, falta, linha, manchete, NADA, porDia, saidas, type Frente, type Item } from './regra';
import { somaDias } from '../nucleo/tempo';

const HOJE = '2026-12-21';
const item = (daqui: number, valor: number, nome: string, mais: Partial<Item> = {}): Item => ({ id: nome, versao: 1, dia: somaDias(HOJE, daqui), era: null, valor, nome, categoria: 'outros', fonte: 'caixa', porque: null, ...mais });
const frente = (saldo: number | null, itens: Item[], mais: Partial<Frente> = {}): Frente => ({
  hoje: HOJE, ate: somaDias(HOJE, 90), falta: null, falta_certa: null, itens, costume: null, esquecidas: { quantas: 0, soma: 0 }, cartao_sem_dia: 0,
  saldo: saldo === null ? null : { valor: saldo, base: saldo, dia: HOJE, fonte: 'pessoa', desde: 0, velho: false, contas: [] }, devem: { quantas: 0, soma: 0, quem: [] }, ...mais,
});
const BASE = frente(300_000, [item(5, -20_000, 'Luz'), item(15, -450_000, 'Aluguel', { categoria: 'aluguel' }), item(16, -10_000, 'Equipe', { categoria: 'equipe' }), item(20, 250_000, 'Convênio')]);

describe('caixa para a frente', () => {
  it('soma dia a dia e acha a falta', () => {
    const v = linha(BASE, true);
    expect(v).toHaveLength(91);
    expect([v[0], v[5], v[15], v[90]]).toEqual([300_000, 280_000, -170_000, 70_000]);
    const f = falta(v, HOJE)!;
    expect(f).toEqual({ dia: '2027-01-05', fica: -170_000, fundo_em: '2027-01-06', fundo: -180_000, volta: '2027-01-10' });
    expect(manchete(BASE, f)).toBe('Falta dinheiro em 5 de janeiro');
    expect(apoio(BASE, v, f)).toMatch(/Faltam R\$\s1\.700, e chega a R\$\s1\.800 em 6 de janeiro\. Volta a sobrar em 10 de janeiro\./);
  });
  it('adiar o aluguel resolve, e salário nunca é sugestão', () => {
    const s = saidas(BASE, true);
    expect(s.map((x) => x.nome)).toEqual(['Aluguel']);
    // Dia 10 é domingo: vai para a segunda.
    expect([s[0]!.para, s[0]!.depois, comoFica(s[0]!, HOJE)]).toEqual(['2027-01-11', null, 'Não falta mais']);
    const v = linha(BASE, true, { ...NADA, muda: { 1: s[0]!.para } });
    expect(falta(v, HOJE)).toBeNull();
    expect(v.at(-1)).toBe(linha(BASE, true).at(-1));
  });
  it('voltar a sobrar por uns dias não é resolver, e ideia que só diminui o buraco diz isso', () => {
    const f = frente(100_000, [item(5, -150_000, 'Equipe', { categoria: 'equipe' }), item(9, 80_000, 'Convênio'), item(40, -90_000, 'Equipe', { categoria: 'equipe' })], { devem: { quantas: 1, soma: 20_000, quem: [{ nome: 'Ana', quantas: 1, soma: 20_000, desde: '2026-12-01' }] } });
    const v = linha(f, true);
    const x = falta(v, HOJE);
    expect(apoio(f, v, x)).toMatch(/Volta a sobrar em 30 de dezembro e falta de novo em 30 de janeiro, até R\$\s600\./);
    const s = saidas(f, true);
    expect(comoFica(s[0]!, HOJE, x)).toMatch(/^Ainda faltam R\$\s300$/);
  });
  it('receber de quem deve vem antes de adiar', () => {
    const f = { ...BASE, devem: { quantas: 2, soma: 190_000, quem: [{ nome: 'Ana', quantas: 1, soma: 180_000, desde: '2026-12-01' }, { nome: 'Rui', quantas: 1, soma: 10_000, desde: '2026-12-01' }] } };
    const s = saidas(f, true);
    expect(s[0]).toMatchObject({ tipo: 'recebe', nome: 'Ana', para: '2027-01-04', depois: null });
    expect(s.map((x) => x.nome)).toEqual(['Ana', 'Aluguel']);
    // Muitos devendo pouco: juntos resolvem.
    const muitos = { ...BASE, devem: { quantas: 9, soma: 180_000, quem: Array.from({ length: 9 }, (_, i) => ({ nome: `P${i}`, quantas: 1, soma: 20_000, desde: HOJE })) } };
    expect(saidas(muitos, true)[0]).toMatchObject({ tipo: 'todos', valor: 180_000, depois: null });
  });
  it('sem saldo não há linha nem sugestão', () => {
    const f = frente(null, BASE.itens);
    expect(saidas(f, true)).toEqual([]);
    expect(manchete(f, null)).toBe('Falta saber quanto há nas contas');
  });
  it('o costume liga e desliga', () => {
    const f = frente(100, [], { costume: { semanas: 12, fonte: 'caixa', entra: Array(91).fill(10), sai: Array(91).fill(12) } });
    expect(linha(f, true).at(-1)).toBe(100 - 182);
    expect(linha(f, false).at(-1)).toBe(100);
  });
  it('a lista anda com o ensaio', () => {
    const e = { muda: { 1: '2027-01-11' }, paga: {} };
    const v = linha(BASE, true, e);
    expect(porDia(BASE, v, e).map((d) => [d.dia, d.fica])).toEqual([['2026-12-26', 280_000], ['2027-01-06', 270_000], ['2027-01-10', 520_000], ['2027-01-11', 70_000]]);
  });
});
