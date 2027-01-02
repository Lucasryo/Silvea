import { expect, it } from 'vitest';
import type { PessoaDaEquipe } from '../gestao/tipos';
import type { Compromisso } from '../nucleo/tipos';
import type { Coisa, Tipo } from '../salas/catalogo';
import { pal } from '../areas/palavras.svelte';
import { diz, etapas, FEITO, feitas, proxima, VAZIA, type Atende, type Casa } from './passos';

const atende = (ativo = true): Atende => ({ id: 'a', nome: 'Dra. Marina Falcão', curto: 'Dra. Marina', conselho: null, sala_id: null, ativo, versao: 1, horarios_futuros: 0, usuario: null, tipos: [], expediente: [] });
const pessoa = (id = 'd', ativo = true): PessoaDaEquipe => ({ id, nome: 'Marina Falcão', cargo: 'Gerencia', ativo }) as PessoaDaEquipe;
const tipo = (preco: number | null = 40000, ativo = true): Tipo => ({ id: 'p', nome: 'Consulta', ordem: 1, duracao_min: 45, cor: null, preparo: null, preco, retorno_dias: null, online: false, por_video: false, profissionais: [], ativo, versao: 1 });
const sala = (versao = 1): Coisa => ({ id: 's', nome: 'Consultório 1', ordem: 1, ativo: true, versao });
const horarios = { dias: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })), feriados: [] };
const com = (m: Partial<Casa>): Casa => ({ ...VAZIA, ...m });

it('clínica nova tem tudo por fazer, a começar pelo horário, e o papel fica para o fim', () => {
  expect(feitas(VAZIA)).toEqual([]);
  expect(proxima(VAZIA)).toBe('salas');
  expect(etapas(VAZIA).map((e) => e.v)).toEqual(['salas', 'precos', 'equipe', 'marcar', 'dados']);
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
  // O preço vem antes da equipe: ter preço não responde quem mais trabalha aqui.
  expect(feitas({ ...so, tipos: [tipo()] })).toEqual(['precos']);
  expect(feitas({ ...so, pacientes: 1 })).toEqual(['equipe']);
  expect(diz('equipe', { ...so, pacientes: 1 })).toBe('Só você, por enquanto');
  const duas = { ...so, equipe: [pessoa(), pessoa('r')] };
  expect(feitas(duas)).toEqual(['equipe']);
  expect(diz('equipe', duas)).toBe('1 pessoa atende, 2 têm acesso');
});
it('a sala que nasce com a clínica só conta depois de conferida', () => {
  expect(feitas(com({ horarios, salas: [sala()] }))).toEqual([]);
  expect(feitas(com({ horarios, salas: [sala(2)] }))).toEqual(['salas']);
  expect(feitas(com({ horarios, salas: [sala(), sala()] }))).toEqual(['salas']);
  expect(diz('salas', com({ horarios, salas: [sala(), sala()] }))).toBe('2 salas, segunda a sexta');
});
it('segue para a frente e depois volta ao que ficou para trás', () => {
  const c = com({ atendem: [atende()], pacientes: 3 });
  expect(proxima(c, 'precos')).toBe('marcar');
  expect(proxima(c, 'marcar')).toBe('dados');
  expect(proxima(c, 'dados')).toBe('salas');
});
it('o último passo que falta continua sendo ele, e acabou é nulo', () => {
  const tudo = com({ dados: { versao: 2, faltam: { documento: [] } }, atendem: [atende()], horarios, salas: [sala(2)], tipos: [tipo()], pacientes: 1 });
  expect(proxima(tudo, 'marcar')).toBe('marcar');
  expect(proxima({ ...tudo, marcado: { paciente: { id: 'x', nome: 'Nair Coelho' } } as Compromisso }, 'marcar')).toBe(null);
});
it('quem já marcou ou atendeu não volta ao primeiro dia, mesmo sem horário por perto', () => {
  const tudo = com({ dados: { versao: 2, faltam: { documento: [] } }, atendem: [{ ...atende(), usuario: { id: 'd', nome: 'Marina' } }], equipe: [pessoa()], horarios, salas: [sala(2)], tipos: [tipo()], comecou: true });
  expect(FEITO.marcar(tudo)).toBe(true);
  expect(proxima(tudo)).toBe(null);
  expect(diz('marcar', tudo)).toBe('A agenda já anda');
});
it('telefone vazio não prende o passo do papel, e a linha diz', () => {
  const c = com({ dados: { versao: 2, faltam: { documento: ['telefone'] } }, atendem: [atende()], horarios, salas: [sala(2)], tipos: [tipo()], pacientes: 1, marcado: { paciente: { id: 'x', nome: 'Nair Coelho' } } as Compromisso });
  expect(FEITO.dados(c)).toBe(true);
  expect(proxima(c, 'dados')).toBe(null);
  expect(diz('dados', c)).toMatch(/telefone/);
  expect(proxima({ ...c, dados: { versao: 2, faltam: { documento: ['endereco'] } } }, 'dados')).toBe('dados');
});
it('a linha do passo diz o que há ou o que falta', () => {
  expect(diz('dados', com({ dados: { versao: 1, faltam: { documento: ['cnpj', 'endereco'] } } }))).toBe('Falta CNPJ ou CPF e endereço');
  expect(diz('dados', com({ dados: { versao: 1, faltam: { documento: [] } } })), 'com o CPF de quem recebe, o servidor não diz que falta').toBe('Todo papel já sai completo');
  expect(diz('precos', com({ tipos: [tipo()] })).replace(/\s/g, ' ')).toBe('Consulta por R$ 400');
  expect(diz('marcar', com({ pacientes: 50, mais: true }))).toBe('Mais de 50 pacientes na clínica, falta marcar');
});
it('quem atende sozinha tem quatro passos, sem sala nem equipe', () => {
  const eu = com({ atendem: [atende()] }), nomes = (c: Casa): string[] => etapas(c).map((e) => e.t);
  expect(nomes(eu)).toContain('Salas e horário');
  pal.sozinho = true;
  expect(nomes(eu)).toEqual(['O seu horário', 'Quanto custa cada atendimento', 'O primeiro paciente', 'O que sai no papel']);
  expect(diz('salas', com({ horarios, salas: [sala(2)] }))).toBe('Segunda a sexta');
  // Sem agenda própria não há onde marcar: aí o passo aparece, e some quando ela existe.
  expect(nomes(VAZIA)).toContain('O seu registro');
  expect(diz('equipe', com({ atendem: [{ ...atende(), conselho: 'CRN 12345 SP' }] }))).toBe('CRN 12345 SP');
  pal.sozinho = false;
});
it('o papel só fica pronto com o registro de quem assina', () => {
  const dados = { versao: 2, faltam: { documento: [] as string[] } };
  expect(feitas(com({ dados }))).toEqual(['dados']);
  expect(feitas(com({ dados, semRegistro: true }))).toEqual([]);
  expect(diz('dados', com({ dados, semRegistro: true }))).toBe('Falta o seu registro');
});
const disse = (recebe: 'particular' | 'convenio' | 'os_dois', vem: 'agora' | 'sistema' = 'agora'): Partial<Casa> => ({ respostas: { com: 'secretaria', recebe, vem } });
it('os passos nascem das respostas: convênio e outro sistema só para quem disse', () => {
  const quais = (m: Partial<Casa>): string[] => etapas(com(m)).map((e) => e.v);
  expect(quais(disse('particular'))).toEqual(['salas', 'precos', 'equipe', 'marcar', 'dados']);
  expect(quais(disse('os_dois'))).toEqual(['salas', 'precos', 'convenio', 'equipe', 'marcar', 'dados']);
  expect(quais(disse('convenio', 'sistema'))).toEqual(['trazer', 'salas', 'precos', 'convenio', 'equipe', 'marcar', 'dados']);
  expect(proxima(com(disse('particular', 'sistema')))).toBe('trazer');
});
it('o convênio se marca sozinho, e paciente trazido não faz a equipe parecer pronta', () => {
  expect(feitas(com({ ...disse('convenio'), convenio: true }))).toEqual(['convenio']);
  const so = com({ ...disse('particular', 'sistema'), equipe: [pessoa()], atendem: [{ ...atende(), usuario: { id: 'd', nome: 'Marina Falcão' } }], pacientes: 40 });
  expect(feitas(so)).toEqual(['trazer']);
});
