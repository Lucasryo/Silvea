import { expect, it } from 'vitest';
import { abasFora, deFora, dizAbas, dizAlergia, naFicha, SE_JUNTAM, vira, dizFora, dizParaConferir, dizParte, eOutra, mesmas, partes, respondeu, quantos, troca, type Importacao } from './regra';

it('um campo tem um dono só', () => {
  expect(troca(['nome', 'cpf', null], 2, 'cpf')).toEqual(['nome', null, 'cpf']);
  expect(troca(['nome', 'cpf', null], 1, null)).toEqual(['nome', null, null]);
});
it('duas colunas de alergia se juntam, e nenhuma apaga a outra', () => {
  expect(troca(['nome', 'alergias', null], 2, 'alergias', SE_JUNTAM)).toEqual(['nome', 'alergias', 'alergias']);
  expect(troca(['nome', 'cpf', null], 2, 'cpf', SE_JUNTAM)).toEqual(['nome', null, 'cpf']);
});
it('coluna sem campo vai para a ficha, e só fica de fora a que a pessoa disse', () => {
  const colunas = [{ nome: 'Nome', campo: 'nome', exemplos: ['Ana'] }, { nome: 'Não pode tomar', campo: null, exemplos: ['AAS'], cuidado: 'alergia' as const }, { nome: 'Time', campo: 'fora', exemplos: ['Azul'] }];
  const campos = [{ id: 'nome', nome: 'Nome', obrigatorio: true }];
  expect(deFora({ colunas })).toEqual(['Time']);
  expect(naFicha({ colunas, tipo: 'pacientes' })).toEqual(['Não pode tomar']);
  expect(colunas.map((c) => vira(c.campo, campos, 'pacientes'))).toEqual(['Nome', 'Vai para a ficha como está', 'Não vai entrar']);
  // Na agenda e nos serviços não há ficha para guardar.
  expect([naFicha({ colunas, tipo: 'agenda' }), vira(null, campos, 'agenda')]).toEqual([[], 'Não vai entrar']);
});
it('diz as abas que leu e a que ficou, com o motivo', () => {
  const abas = [{ nome: 'Ativos', linhas: 120, fora: null }, { nome: 'Antigos', linhas: 1, fora: null }, { nome: 'Preços', linhas: 0, fora: 'Parece uma lista de serviços.' }];
  expect(dizAbas({ abas })).toBe('Li 2 abas: Ativos (120 linhas) e Antigos (1 linha).');
  expect(abasFora({ abas }).map((a) => a.nome)).toEqual(['Preços']);
  expect([dizAbas({}), dizAbas({ abas: [abas[0]!] })]).toEqual(['', '']);
});
it('a alergia da planilha pede para conferir, antes e depois de entrar', () => {
  for (const entrou of [false, true]) expect(dizAlergia(3, entrou)).toMatch(/^3 pessoas .*conferir/);
});
it('a barra só mostra o que existe, na ordem de olhar', () => {
  expect(partes({ contas: { erro: 2, nova: 10, com_aviso: 3 } } as Importacao)).toEqual([{ v: 'nova', n: 10 }, { v: 'erro', n: 2 }]);
  expect([quantos(1, 'agenda'), quantos(2, 'pacientes')]).toEqual(['1 horário', '2 pacientes']);
});
it('uma linha só fala no singular', () => {
  expect([dizParte('repete', 1), dizParte('repete', 2), dizParte('nova', 1), dizParte('voltou', 1)]).toEqual(['1 já estava aqui', '2 já estavam aqui', '1 vai entrar', '1 saiu']);
  expect(dizParaConferir(1)).toMatch(/^1 linha tem/);
  expect(dizParaConferir(3)).toMatch(/^3 linhas têm/);
});

it('no fim, diz quantas ficaram de fora e por quê', () => {
  const i = (contas: Importacao['contas']): Importacao => ({ contas }) as Importacao;
  expect(dizFora(i({ entrou: 9 }))).toBe('');
  expect(dizFora(i({ erro: 1 }))).toBe('Ficou de fora 1 linha: 1 com problema.');
  expect(dizFora(i({ erro: 2, repete: 1 }))).toBe('Ficaram de fora 3 linhas: 2 com problema e 1 que já estava aqui.');
});
it('mesmo nome: a resposta de uma linha vale mais que a geral, e sem todas as respostas não segue', () => {
  expect(respondeu({ todas: null, uma: { 2: true } }, 2)).toBe(false);
  expect(respondeu({ todas: null, uma: { 2: true, 5: false } }, 2)).toBe(true);
  expect(respondeu({ todas: false, uma: {} }, 300)).toBe(true);
  expect([eOutra({ todas: false, uma: { 2: true } }, 2), eOutra({ todas: false, uma: {} }, 5), eOutra({ todas: null, uma: {} }, 5)]).toEqual([true, false, null]);
});
it('quem é a mesma pessoa sai da conta do que vai entrar', () => {
  expect(mesmas({ todas: null, uma: {} }, 2)).toBe(0);
  expect(mesmas({ todas: null, uma: { 2: false, 5: true } }, 2)).toBe(1);
  expect(mesmas({ todas: false, uma: { 2: true } }, 300)).toBe(299);
  expect(mesmas({ todas: true, uma: { 2: false } }, 300)).toBe(1);
});
