import { describe, expect, it } from 'vitest';
import { SISTEMAS } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import type { ModeloDocumento } from '../nucleo/tipos';
import { areaDaFolha, asMesmas, chave, ehHora, exemplo, fixo, grupos, junta, oUltimo, pedacos, pedeQuanto, situacao, sozinho, sugere, tracos, valores, naHora } from './texto';

const BASE = 'Atesto que [nome do paciente] veio (hoje) em [data], das [hora de chegada] às [hora de saída].\n[exames]';
describe('texto do documento', () => {
  it('separa campo de colchete solto', () => {
    expect(pedacos('a [b] c [d\ne] []')).toEqual([{ t: 'a ' }, { campo: 'b' }, { t: ' c [d\ne] []' }]);
    expect(chave(' Hora de  Saída ')).toBe('hora de saida');
  });
  it('lê o que o servidor preencheu, sem confundir com o que falta', () => {
    const t = 'Atesto que Nair Coelho veio (hoje) em 21/12/2026, das 10:05 às [hora de saída].\nHemograma\nGlicemia';
    expect(valores(BASE, t)).toEqual({ 'nome do paciente': 'Nair Coelho', data: '21/12/2026', 'hora de chegada': '10:05', exames: 'Hemograma\nGlicemia' });
    expect(valores(BASE, 'outro texto')).toEqual({});
  });
  it('miniatura marca o que pergunta', () => {
    const l = tracos(BASE).flat();
    expect(l.filter((x) => x.tom === 'cor')).toHaveLength(4);
    expect(l.filter((x) => x.tom === 'ambar')).toHaveLength(1);
  });
  it('resposta de um toque some depois de usada, e exame soma', () => {
    expect(sugere('Dias de afastamento', '')).toContain('2 dias');
    expect(sugere('dias de afastamento', '5 dias')).toEqual([]);
    expect(sugere('exames', 'Hemograma completo, ferritina')).not.toContain('hemograma completo');
    expect(junta('exames', 'ferritina, ', 'TSH')).toBe('ferritina, TSH');
    expect([junta('validade', '', '30 dias'), sugere('outro', '')]).toEqual(['30 dias', []]);
  });
  it('o exemplo da lacuna é da profissão', () => {
    expect([exemplo('procedimento', 'podologia'), exemplo('especialidade', 'podologia')]).toEqual(['corte das unhas e retirada do calo', 'angiologia']);
    expect([exemplo('procedimento'), exemplo('especialidade'), exemplo('Hora de saída'), exemplo('achados', 'podologia')]).toEqual(['retirada de pontos', 'fisioterapia', '09:00', 'achados']);
    for (const a of Object.keys(SISTEMAS) as AreaId[]) if (a !== 'medica') expect(exemplo('procedimento', a), a).not.toBe('retirada de pontos');
    expect([areaDaFolha({ areas: ['podologia'] }, ['estetica', 'podologia']), areaDaFolha({ areas: [] }, ['estetica']), areaDaFolha(undefined, ['fono'])]).toEqual(['podologia', 'estetica', 'fono']);
  });
  it('a situação tem palavra, não só cor', () => {
    expect(situacao({ situacao: 'aguarda_paciente', visto_em: null, paciente_assinou_em: null }, String).t).toBe('Espera o paciente');
    expect(situacao({ situacao: 'emitido', visto_em: '09:00', paciente_assinou_em: null }, String).t).toBe('Visto às 09:00');
  });
});

const m = (nome: string, areas: AreaId[], x: Partial<ModeloDocumento> = {}): ModeloDocumento => ({ id: nome, nome, areas, tipo: 'outro', texto: '', assina: 'profissional', ativo: true, sozinhos: [], perguntas: [], normas: [], conferir: false, mudado_em: null, mudado_por: null, versao: 0, ...x });
describe('modelos por profissão', () => {
  const L = [m('Atestado', ['medica', 'fisioterapia']), m('Da casa', []), m('Evolução', ['fisioterapia', 'fono']), m('Relatório', ['nutricao'])];
  const nomes = (a: AreaId[], l = L): string[] => grupos(l, a, SISTEMAS).map((g) => `${g.nome}: ${g.itens.map((x) => x.nome).join(', ')}`);
  it('os da profissão vêm antes dos que todos usam', () => {
    expect(nomes(['fisioterapia'], L.slice(0, 3))).toEqual(['Fisioterapia: Da casa, Evolução', 'Outros: Atestado']);
  });
  it('a clínica médica não vê grupo nenhum', () => {
    expect(nomes(['medica'], L.slice(0, 2))).toEqual([': Atestado, Da casa']);
  });
  it('na casa de várias áreas, o grupo diz de quem é', () => {
    expect(nomes(['fisioterapia', 'fono', 'nutricao'])).toEqual(['Fisioterapia: Atestado', 'Fisioterapia e fonoaudiologia: Evolução', 'Nutrição: Relatório', 'De todas as áreas: Da casa']);
  });
  it('diz quando falta alguém ler, e a sugestão é da profissão', () => {
    expect(pedeQuanto(m('x', [], { conferir: true, perguntas: ['a'] }))).toBe('Pergunta 1 coisa. Texto a conferir');
    expect(sugere('especialidade', '', 'psicologia')).toContain('psiquiatria');
    expect(sugere('exames', 'hemograma completo', 'nutricao')).toContain('ferritina');
    expect(sugere('especialidade', '')).toContain('fisioterapia');
    expect([ehHora('Hora de saída'), ehHora('espécie'), sozinho('Espécie'), fixo('nome do tutor')]).toEqual([true, false, true, true]);
  });
});

describe('o que falta na ficha', () => {
  it('CPF e nascimento a pessoa diz na hora; nome e registro, não', () => {
    expect(['CPF', 'CPF do tutor', 'nascimento'].every(naHora)).toBe(true);
    expect(['nome do paciente', 'registro', 'nome do tutor'].some(naHora)).toBe(false);
  });
});

describe('repetir o último papel', () => {
  const x = (id: string, titulo: string, tipo = 'exame', situacao: 'emitido' | 'rascunho' | 'cancelado' = 'emitido') => ({ id, titulo, tipo, situacao });
  it('oferece o mais novo que saiu, do mesmo papel', () => {
    const l = [x('d', 'Pedido de exame', 'exame', 'rascunho'), x('c', 'Pedido de exame', 'exame', 'cancelado'), x('b', 'Pedido de exame'), x('a', 'Pedido de exame')];
    expect(oUltimo(l, x('d', 'Pedido de exame'))?.id).toBe('b');
    expect(oUltimo(l, x('e', 'Encaminhamento', 'encaminhamento'))).toBeUndefined();
  });
  it('atestado e declaração são de hoje, nunca de outro dia', () => {
    for (const tipo of ['atestado', 'declaracao']) expect(oUltimo([x('a', 'Papel', tipo)], x('b', 'Papel', tipo))).toBeUndefined();
  });
  it('só preenche a lacuna em branco, e deixa hora e cadastro para o papel novo', () => {
    expect(asMesmas(['Exames', 'Motivo', 'hora de saída', 'nome do paciente'], { exames: 'TSH, ferritina', motivo: ' ', 'hora de saida': '10:00', 'nome do paciente': 'Nair' })).toEqual([['Exames', 'TSH, ferritina']]);
  });
});
