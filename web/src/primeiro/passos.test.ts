import { expect, it } from 'vitest';
import type { PessoaDaEquipe } from '../gestao/tipos';
import type { Compromisso } from '../nucleo/tipos';
import type { Coisa, Tipo } from '../salas/catalogo';
import { pal } from '../areas/palavras.svelte';
import { diz, ETAPAS, feitas, proxima, VAZIA, type Atende, type Casa } from './passos';

const atende = (ativo = true): Atende => ({ id: 'a', nome: 'Dra. Marina Falcão', curto: 'Dra. Marina', conselho: null, sala_id: null, ativo, versao: 1, horarios_futuros: 0, usuario: null, tipos: [], expediente: [] });
const pessoa = (id = 'd', ativo = true): PessoaDaEquipe => ({ id, nome: 'Marina Falcão', cargo: 'Gerencia', ativo }) as PessoaDaEquipe;
const tipo = (preco: number | null = 40000, ativo = true): Tipo => ({ id: 'p', nome: 'Consulta', ordem: 1, duracao_min: 45, cor: null, preparo: null, preco, retorno_dias: null, online: false, por_video: false, profissionais: [], ativo, versao: 1 });
const sala = (versao = 1): Coisa => ({ id: 's', nome: 'Consultório 1', ordem: 1, ativo: true, versao });
const horarios = { dias: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })), feriados: [] };
const com = (m: Partial<Casa>): Casa => ({ ...VAZIA, ...m });

it('clínica nova tem tudo por fazer, a começar pelos dados', () => {
  expect(feitas(VAZIA)).toEqual([]);
  expect(proxima(VAZIA)).toBe('dados');
});
it('só conta o que existe de verdade: desligado e preço tirado não valem', () => {
  expect(feitas(com({ atendem: [atende(false)] }))).toEqual([]);
  expect(feitas(com({ equipe: [pessoa()], atendem: [atende()] }))).toEqual(['equipe']);
  expect(feitas(com({ tipos: [tipo(null), tipo(100, false)] }))).toEqual([]);
  expect(feitas(com({ tipos: [tipo(0)] }))).toEqual(['precos']);
});
it('só a dona não é a equipe, e quem segue sozinha não volta para este passo', () => {
  const eu = { ...atende(), usuario: { id: 'd', nome: 'Marina Falcão' } };
  const so = com({ equipe: [pessoa(), pessoa('x', false)], atendem: [eu] });
  expect(feitas(so)).toEqual([]);
  expect(diz('equipe', so)).toBe('Quem mais entra no sistema');
  expect(feitas({ ...so, tipos: [tipo()] })).toEqual(['equipe', 'precos']);
  expect(diz('equipe', { ...so, pacientes: 1 })).toBe('Só você, por enquanto');
  const duas = { ...so, equipe: [pessoa(), pessoa('r')] };
  expect(feitas(duas)).toEqual(['equipe']);
  expect(diz('equipe', duas)).toBe('1 pessoa atende, 2 têm acesso');
  pal.sozinho = true;
  expect(feitas(so)).toEqual(['equipe']);
  pal.sozinho = false;
});
it('a sala que nasce com a clínica só conta depois de conferida', () => {
  expect(feitas(com({ horarios, salas: [sala()] }))).toEqual([]);
  expect(feitas(com({ horarios, salas: [sala(2)] }))).toEqual(['salas']);
  expect(feitas(com({ horarios, salas: [sala(), sala()] }))).toEqual(['salas']);
  expect(diz('salas', com({ horarios, salas: [sala(), sala()] }))).toBe('2 salas, segunda a sexta');
});
it('segue para a frente e depois volta ao que ficou para trás', () => {
  const c = com({ atendem: [atende()], pacientes: 3 });
  expect(proxima(c, 'dados')).toBe('salas');
  expect(proxima(c, 'precos')).toBe('marcar');
  expect(proxima(c, 'marcar')).toBe('dados');
});
it('o último passo que falta continua sendo ele, e acabou é nulo', () => {
  const tudo = com({ dados: { versao: 2, faltam: { documento: [] } }, atendem: [atende()], horarios, salas: [sala(2)], tipos: [tipo()], pacientes: 1 });
  expect(proxima(tudo, 'marcar')).toBe('marcar');
  expect(proxima({ ...tudo, marcado: { paciente: { id: 'x', nome: 'Nair Coelho' } } as Compromisso }, 'marcar')).toBe(null);
});
it('a linha do passo diz o que há ou o que falta', () => {
  expect(diz('dados', com({ dados: { versao: 1, faltam: { documento: ['cnpj', 'endereco'] } } }))).toBe('Falta CNPJ e endereço');
  expect(diz('precos', com({ tipos: [tipo()] })).replace(/\s/g, ' ')).toBe('Consulta por R$ 400');
  expect(diz('pacientes', com({ pacientes: 50, mais: true }))).toBe('Mais de 50 pacientes na clínica');
});
it('quem atende sozinha lê o próprio registro e o próprio horário, sem sala nem equipe', () => {
  const nomes = () => ETAPAS.map((e) => e.t);
  expect(nomes()).toContain('Salas e horário');
  pal.sozinho = true;
  expect(nomes()).toEqual(['Dados da clínica', 'O seu horário', 'O seu registro', 'Quanto custa cada atendimento', 'Os seus pacientes', 'O primeiro horário']);
  expect(diz('salas', com({ horarios, salas: [sala(2)] }))).toBe('Segunda a sexta');
  expect(diz('equipe', com({ atendem: [{ ...atende(), conselho: 'CRN 12345 SP' }] }))).toBe('CRN 12345 SP');
  pal.sozinho = false;
});
