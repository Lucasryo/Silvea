import { expect, it } from 'vitest';
import type { Compromisso, Procedimento } from '../nucleo/tipos';
import { diz, feitas, proxima, VAZIA, type Atende, type Casa } from './passos';

const atende = (ativo = true): Atende => ({ id: 'a', nome: 'Dra. Marina Falcão', curto: 'Dra. Marina', conselho: null, sala_id: null, ativo, versao: 1, horarios_futuros: 0, usuario: null, tipos: [], expediente: [] });
const preco = (ativo = true): Procedimento => ({ id: 'p', nome: 'Consulta', preco: 40000, ativo, versao: 1 });
const com = (m: Partial<Casa>): Casa => ({ ...VAZIA, ...m });

it('clínica nova tem tudo por fazer, a começar pelos dados', () => {
  expect(feitas(VAZIA)).toEqual([]);
  expect(proxima(VAZIA)).toBe('dados');
});
it('só conta o que existe de verdade: desligado e preço tirado não valem', () => {
  expect(feitas(com({ atendem: [atende(false)] }))).toEqual([]);
  expect(feitas(com({ atendem: [atende()] }))).toEqual(['equipe']);
  const dias = { dias: [{ dia: 1, de_min: 480, ate_min: 1080 }], feriados: [] };
  expect(feitas(com({ horarios: dias, precos: [preco(false)] }))).toEqual([]);
  expect(feitas(com({ horarios: dias, precos: [preco()] }))).toEqual(['horarios']);
});
it('segue para a frente e depois volta ao que ficou para trás', () => {
  const c = com({ atendem: [atende()], pacientes: 3 });
  expect(proxima(c, 'dados')).toBe('horarios');
  expect(proxima(c, 'horarios')).toBe('marcar');
  expect(proxima(c, 'marcar')).toBe('dados');
});
it('o último passo que falta continua sendo ele, e acabou é nulo', () => {
  const tudo = com({ dados: { versao: 2, faltam: { documento: [] } }, atendem: [atende()], horarios: { dias: [{ dia: 1, de_min: 480, ate_min: 1080 }], feriados: [] }, precos: [preco()], pacientes: 1 });
  expect(proxima(tudo, 'marcar')).toBe('marcar');
  expect(proxima({ ...tudo, marcado: { paciente: { id: 'x', nome: 'Nair Coelho' } } as Compromisso }, 'marcar')).toBe(null);
});
it('a linha do passo diz o que há ou o que falta', () => {
  expect(diz('dados', com({ dados: { versao: 1, faltam: { documento: ['cnpj', 'endereco'] } } }))).toBe('Falta CNPJ e endereço');
  expect(diz('horarios', com({ precos: [preco()] })).replace(/\s/g, ' ')).toBe('Consulta por R$ 400');
  expect(diz('pacientes', com({ pacientes: 50, mais: true }))).toBe('Mais de 50 pacientes na clínica');
});
