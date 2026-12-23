import { describe, expect, it } from 'vitest';
import { contaDe, dizPrazo, emOrdem, falta, gente, junta, limpas, mudou, noTempo, porItem, proximo, sobrou, type Escrito } from './regra';
import type { Empresa, Pendencia, Resposta, Roteiro, Vale } from './tipos';

const r = (item_id: string, vale: Vale, x: Partial<Resposta> = {}): Resposta => ({ item_id, vale, nota: null, quem: null, ate: null, ...x });
const roteiro = { id: 'servico_de_alimentacao', nome: '', vale: null, tipos: [], norma: {} as Roteiro['norma'], grupos: [{ id: 'g1', nome: 'Um', itens: ['a', 'b', 'c'].map((id) => ({ id, texto: id, onde: null })) }, { id: 'g2', nome: 'Dois', itens: [{ id: 'd', texto: 'd', onde: null }] }] } satisfies Roteiro;
const e = (respostas: Resposta[], texto = '', dia = '2026-12-21'): Escrito => ({ dia, respostas: porItem(respostas), texto });

describe('a conta da visita', () => {
  it('o que não se aplica e o que não foi visto ficam de fora', () => {
    const c = contaDe(roteiro, porItem([r('a', 'sim'), r('b', 'nao'), r('c', 'nao_se_aplica')]));
    expect(c).toMatchObject({ conforme_pct: 50, sim: 1, nao: 1, nao_se_aplica: 1, sem_resposta: 1 });
    expect(c.por_grupo[1]).toMatchObject({ id: 'g2', conforme_pct: null, sem_resposta: 1 });
  });
  it('a porcentagem arredonda para baixo, como no papel', () => {
    expect(contaDe(roteiro, porItem([r('a', 'sim'), r('b', 'sim'), r('c', 'nao')])).conforme_pct).toBe(66);
  });
  it('manda como o servidor guarda', () => {
    expect(limpas(porItem([r('a', 'sim', { nota: ' ', quem: 'Cida', ate: '2026-12-28' }), r('b', 'nao', { quem: ' Cida ' })]))).toEqual([r('a', 'sim'), r('b', 'nao', { quem: 'Cida' })]);
  });
  it('sabe o que falta para fechar', () => {
    expect(falta(r('a', 'sim'))).toBe('');
    expect(falta(r('a', 'nao'))).toBe('Falta quem e até quando');
    expect(falta(r('a', 'nao', { quem: 'Cida' }))).toBe('Falta até quando');
    expect(falta(r('a', 'nao', { quem: ' ', ate: '2026-12-28' }))).toBe('Falta quem');
    expect(falta(r('a', 'nao', { quem: 'Cida', ate: '2026-12-28' }))).toBe('');
  });
  it('segue para o próximo sem resposta e volta ao que ficou para trás', () => {
    const ids = ['a', 'b', 'c', 'd'];
    expect(proximo(ids, porItem([r('a', 'sim'), r('b', 'sim')]), 'a')).toBe('c');
    expect(proximo(ids, porItem([r('b', 'sim'), r('c', 'sim'), r('d', 'sim')]), 'd')).toBe('a');
    expect(proximo(ids, porItem(ids.map((i) => r(i, 'sim'))), 'd')).toBeNull();
  });
  it('compara com a visita de antes', () => {
    const antes = porItem([r('a', 'nao'), r('b', 'sim')]), agora = porItem([r('a', 'sim'), r('b', 'nao'), r('c', 'sim')]);
    expect(['a', 'b', 'c'].map((i) => mudou(antes, agora, i))).toEqual(['melhorou', 'piorou', null]);
  });
});
describe('dois aparelhos na mesma visita', () => {
  const base = e([r('a', 'sim')], 'Oi');
  it('o que só um mexeu entra sozinho', () => {
    const j = junta(base, e([r('a', 'sim'), r('b', 'nao')], 'Oi'), e([r('a', 'sim'), r('c', 'sim')], 'Oi, tudo'));
    expect(Object.keys(j.fica.respostas).sort()).toEqual(['a', 'b', 'c']);
    expect(j.fica.texto).toBe('Oi, tudo');
    expect(j.choques).toEqual([]);
  });
  it('o que os dois mudaram fica com o daqui e aparece', () => {
    const j = junta(base, e([r('a', 'nao', { nota: 'daqui' })], 'meu'), e([r('a', 'nao_se_aplica')], 'dele'));
    expect(j.fica.respostas['a']!.nota).toBe('daqui');
    expect(j.choques).toHaveLength(1);
    expect(j.choques[0]!.dele!.vale).toBe('nao_se_aplica');
    expect(j.fica.texto).toBe('dele\n\nmeu');
  });
  it('resposta tirada aqui não volta', () => {
    expect(junta(base, e([], 'Oi'), base).fica.respostas).toEqual({});
  });
  it('o dia mudado de um lado só vale', () => {
    expect(junta(base, base, e([r('a', 'sim')], 'Oi', '2026-12-20')).fica.dia).toBe('2026-12-20');
  });
  it('fechou lá: diz o que não entrou', () => {
    expect(sobrou(e([r('a', 'sim'), r('b', 'nao')]), base).map((x) => x.item)).toEqual(['b']);
  });
});
describe('prazos', () => {
  const pend = (id: string, ate: string): Pendencia => ({ id, empresa: { id: 'e', nome: 'E' }, visita_id: null, item_id: null, onde: null, texto: id, quem: 'Cida', ate, situacao: 'aberta', vencida: false, resolvida_em: null, versao: 1 });
  it('hoje entra mesmo vazio, no lugar dele', () => {
    const l = noTempo([pend('x', '2027-01-20'), pend('y', '2026-12-09'), pend('z', '2026-12-09')], '2026-12-21');
    expect(l.map((n) => [n.dia, n.tom, n.itens.length])).toEqual([['2026-12-09', 'passou', 2], ['2026-12-21', 'hoje', 0], ['2027-01-20', 'vem', 1]]);
    expect(l[1]!.vao).toBeGreaterThan(l[0]!.vao);
  });
  it('fala o prazo como a pessoa fala', () => {
    expect(['2026-12-09', '2026-12-20', '2026-12-21', '2026-12-22', '2026-12-28'].map((d) => dizPrazo(d, '2026-12-21'))).toEqual(['venceu há 12 dias', 'venceu ontem', 'vence hoje', 'vence amanhã', 'em 7 dias']);
  });
  it('a empresa com vencido vem primeiro e a encerrada no fim', () => {
    const emp = (nome: string, x: Partial<Empresa>): Empresa => ({ id: nome, nome, cnpj: null, tipo: 'restaurante', endereco: null, contato: null, telefone: null, email: null, horas_mes: null, responsavel_tecnica: false, situacao: 'ativa', versao: 1, ultima_visita: null, abertas: 0, vencidas: 0, ...x });
    const v = (dia: string, situacao: 'rascunho' | 'fechada' = 'fechada'): Empresa['ultima_visita'] => ({ id: 'v', dia, situacao, conforme_pct: 80, sem_resposta: 0 });
    expect(emOrdem([emp('fim', { situacao: 'encerrada', vencidas: 9 }), emp('nova', { ultima_visita: v('2026-12-20') }), emp('meio', { ultima_visita: v('2026-12-21', 'rascunho') }), emp('velha', { ultima_visita: v('2026-10-01') }), emp('pior', { vencidas: 2 })]).map((x) => x.nome)).toEqual(['pior', 'meio', 'velha', 'nova', 'fim']);
  });
  it('oferece os nomes já usados, sem repetir', () => {
    expect(gente(porItem([r('a', 'nao', { quem: 'Cida' }), r('b', 'nao', { quem: 'cida ' }), r('c', 'nao', { quem: 'Jonas' })]), [], ['Jonas', 'Rui', null])).toEqual(['Cida', 'Jonas', 'Rui']);
  });
});
