import { describe, expect, it } from 'vitest';
import { centesimos, classeDe, cnpjCerto, desdeQuando, documentoCerto, estadoDe, nomeDa, porcento, porPessoa, trava } from './regra';
import type { Falta, PorFazer } from './tipos';

const f = (o_que: Falta['o_que']): Falta => ({ o_que, texto: '', acao: '' });
const p = (id: string, paciente_id: string | null, mais: Partial<PorFazer> = {}): PorFazer => ({ id, dia: '2026-12-21', descricao: 'Consulta', valor: 100, paciente_id, paciente: 'Nair', pagador: 'Nair', falta_cpf: false, ...mais });

describe('notas', () => {
  it('sem o envio ligado, só o cadastro impede', () => {
    expect(trava([f('certificado'), f('emissor')])).toEqual([]);
    expect(trava([f('certificado')])).toHaveLength(1);
    expect(trava([f('respostas'), f('emissor')])[0]!.o_que).toBe('respostas');
  });
  it('faz uma nota por pessoa e por ano, e separa quem está sem CPF', () => {
    const r = porPessoa([p('a', 'x'), p('b', 'y'), p('c', 'x', { valor: 50 }), p('d', 'x', { dia: '2025-12-30' }), p('e', 'z', { falta_cpf: true }), p('g', null)]);
    expect(r.notas.map((n) => [n.ids, n.valor])).toEqual([[['a', 'c'], 150], [['b'], 100], [['d'], 100]]);
    expect(r.semCpf.map((x) => x.id)).toEqual(['e', 'g']);
    expect(porPessoa(Array.from({ length: 120 }, (_, i) => p(String(i), 'x'))).notas.map((n) => n.ids.length)).toEqual([50, 50, 20]);
  });
  it('confere CPF e CNPJ, também o que leva letra', () => {
    expect(documentoCerto('111.444.777-35')).toBe(true);
    expect(cnpjCerto('11.222.333/0001-81')).toBe(true);
    expect(cnpjCerto('12.ABC.345/01DE-35')).toBe(true);
    expect(cnpjCerto('11.222.333/0001-82')).toBe(false);
    expect(documentoCerto('11222333000')).toBe(false);
  });
  it('lê a porcentagem como a pessoa escreve', () => {
    expect([centesimos('6'), centesimos('6,5'), centesimos('2.01 %'), centesimos(''), centesimos('seis'), centesimos('100')]).toEqual([600, 650, 201, 0, null, null]);
    expect([porcento(650), porcento(0), porcento(null)]).toEqual(['6,5', '', '']);
  });
  it('chama de descartada a que nunca saiu', () => {
    expect(estadoDe({ situacao: 'cancelada', numero_nfse: null }).t).toBe('Descartada');
    expect(estadoDe({ situacao: 'cancelada', numero_nfse: '9' }).t).toBe('Cancelada');
    expect(nomeDa({ situacao: 'na_fila', numero_nfse: null, numero: 3, serie: 1 })).toBe('Nota 3, série 1');
  });
  it('sabe de que dia em diante a nota leva IBS e CBS', () => {
    const d = { regular: '2026-10-01', simples: '2027-03-01' };
    expect(desdeQuando({ simples: 'nao', ibscbs_regular: false }, d)).toBe('2026-10-01');
    expect(desdeQuando({ simples: 'me_epp', ibscbs_regular: true }, d)).toBe('2026-10-01');
    expect(desdeQuando({ simples: 'me_epp', ibscbs_regular: false }, d)).toBe('2027-03-01');
    expect(desdeQuando({ simples: 'mei', ibscbs_regular: false }, d)).toBe('2027-03-01');
  });
  it('só reconhece a classificação que é daquele serviço', () => {
    const c = { nbs: '123012200', classe: '200029', nome: 'Consulta', efeito: '', porque: '' };
    const r = { servicos: [{ codigo: '040101', nome: 'Medicina', classes: [c], onde: [] }] };
    expect(classeDe(r, '040101', c.nbs, c.classe)).toBe(c);
    expect(classeDe(r, '050101', c.nbs, c.classe)).toBeUndefined();
    expect(classeDe(null, '040101', c.nbs, c.classe)).toBeUndefined();
  });
});
