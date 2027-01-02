import { describe, expect, it } from 'vitest';
import type { LinhaRepasse, Regra, Repasse } from '../dinheiro/tipos';
import { acha, dizAjustes, emPalavras, impede, previa, quanto, rio, teto, type Qual } from './conta';

const r = (id: string, m: Partial<Regra>): Regra => ({ id, profissional_id: 'marina', procedimento_id: null, convenio_id: null, particular: false, tipo: 'percentual', valor: 5000, de: '2026-01-01', ate: null, ...m });
const REGRAS = [r('resto', {}), r('acacia', { convenio_id: 'acacia', valor: 4500 }), r('consulta-cedro', { procedimento_id: 'consulta', convenio_id: 'cedro', valor: 4000 }), r('davi', { profissional_id: 'davi', valor: 6000 })];
const caso = { profissional_id: 'marina', procedimento_id: 'consulta', convenio_id: null as string | null, dia: '2026-12-10' };

it('o ajuste que nasceu sozinho não se diz feito à mão', () => {
  const a = (sozinho?: boolean) => ({ id: 'a', valor: -100, motivo: 'Pagamento estornado', por: null, em: '2026-12-21T10:00:00Z', ...(sozinho !== undefined && { sozinho }) });
  expect(dizAjustes([])).toBe('ninguém mexeu');
  expect(dizAjustes([a(false)])).toBe('1 feito à mão, com motivo');
  expect(dizAjustes([a(true)])).toBe('1 veio de mês já fechado');
  expect(dizAjustes([a(true), a(true), a()])).toBe('2 vieram de mês já fechado, 1 à mão');
});

describe('qual regra vale', () => {
  it('a mais específica ganha', () => {
    expect(acha(REGRAS, caso)?.id).toBe('resto');
    expect(acha(REGRAS, { ...caso, convenio_id: 'acacia' })?.id).toBe('acacia');
    expect(acha(REGRAS, { ...caso, convenio_id: 'cedro' })?.id).toBe('consulta-cedro');
    expect(acha([...REGRAS, r('consulta', { procedimento_id: 'consulta' })], { ...caso, convenio_id: 'acacia' })?.id).toBe('consulta');
  });
  it('só vale no dia do atendimento, e particular não pega convênio', () => {
    expect(acha([r('velha', { ate: '2026-12-09' }), r('futura', { de: '2027-01-01' })], caso)).toBeNull();
    const p = [r('particular', { particular: true })];
    expect(acha(p, caso)?.id).toBe('particular');
    expect(acha(p, { ...caso, convenio_id: 'cedro' })).toBeNull();
  });
  it('se lê em palavras', () => {
    expect(emPalavras({ tipo: 'percentual', valor: 4550 })).toBe('45,5%');
    expect(emPalavras({ tipo: 'fixo', valor: 4500 }).replace(/\s/g, ' ')).toBe('R$ 45 por atendimento');
  });
});

const l = (m: Partial<LinhaRepasse>): LinhaRepasse => ({
  id: 'l', dia: '2026-12-10', paciente: { id: 'p', nome: 'Nair Coelho' }, procedimento: { id: 'consulta', nome: 'Consulta' }, convenio: null, valor: 40000, desconto: 0, desconto_nome: null, taxa: 1200,
  situacao: 'recebido', entrou: true, conta_em: null, explicacao: null, base: 38800, regra: null, repasse: 19400, retido: 0, conta: '', versao: 1, ...m,
});
describe('prévia da regra nova', () => {
  const linhas = [l({}), l({ id: 'b', convenio: { id: 'cedro', nome: 'Cedro' }, valor: 16000, taxa: 0, base: 16000, repasse: 6400 }), l({ id: 'c', dia: '2026-12-01' })];
  it('mexe só no que ela alcança, e troca a da mesma família', () => {
    const p = previa(linhas, REGRAS, { profissional_id: 'marina', procedimento_id: null, convenio_id: null, particular: false, tipo: 'percentual', valor: 6000, de: '2026-12-05' });
    expect(p.muda.map((x) => x.id)).toEqual(['l']);
    expect([p.antes, p.depois]).toEqual([19400, 23280]);
  });
  it('valor fixo não olha o preço', () => {
    const p = previa(linhas, REGRAS, { profissional_id: 'marina', procedimento_id: 'consulta', convenio_id: 'cedro', particular: false, tipo: 'fixo', valor: 9000, de: '2026-01-01' });
    expect(p).toMatchObject({ antes: 6400, depois: 9000 });
  });
});

const marina: Repasse = { profissional: { id: 'marina', nome: 'Dra. Marina Falcão', curto: 'Dra. Marina' }, produzido: 268000, nao_entrou: 52000, retido: 21800, descontos: 3600, base: 212400, repasse: 103600, fica: 108800, ajuste: 0, a_receber: 103600, linhas: 10, ajustes: [], sem_regra: [] };
describe('rio da pessoa', () => {
  it('cada linha põe a sua parte em cada número', () => {
    const v = [l({}), l({ entrou: false, base: 0, repasse: 0, retido: 19400 })];
    const s = (q: Qual): number => v.reduce((t, x) => t + quanto(x, q), 0);
    expect([s('produzido'), s('nao_entrou'), s('descontos'), s('base'), s('fica'), s('a_receber')]).toEqual([80000, 40000, 1200, 38800, 19400, 19400]);
    expect(s('produzido') - s('nao_entrou') - s('descontos')).toBe(s('base'));
  });
  it('o maior enche a largura e os outros se comparam com ele', () => {
    expect(teto([marina])).toBe(268000);
    const g = rio(marina, 268000);
    expect(g.claro.startsWith('M0 0H106V60H')).toBe(true);
    expect(g.tampa).not.toBeNull();
    expect(g.ajuste).toBe('');
  });
  it('aguenta zero e valor negativo sem desenhar torto', () => {
    const zero = rio({ ...marina, produzido: 0, nao_entrou: 0, descontos: 0, base: 0, repasse: 0, fica: 0, a_receber: 0 }, 1);
    expect(Object.values(zero).filter(Boolean)).toEqual([]);
    const falta = rio({ ...marina, fica: -5000, ajuste: -200000, a_receber: -96400 }, 268000);
    expect(falta.fica).toBe('');
    expect(JSON.stringify(falta)).not.toMatch(/NaN|H-/);
  });
  it('diz o que segura o fechamento', () => {
    expect(impede('2027-01', '2026-12-21', [marina])).toMatch(/não começou/);
    expect(impede('2026-12', '2026-12-21', [{ ...marina, sem_regra: [{} as never] }])).toMatch(/sem regra/);
    expect(impede('2026-12', '2026-12-21', [marina])).toBe('');
  });
});
