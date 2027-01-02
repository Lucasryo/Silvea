import { describe, expect, it } from 'vitest';
import type { FolhaDaReceita } from '../nucleo/tipos';
import { deTalonario, extenso, faltaCaneta, folhas, folhasProntas, juntaEmUso, naFarmacia, paraRepetir } from './folhas';
import { itemDe } from './frase';
import { doseFalada, unidades } from './palavras';

describe('repetir a última', () => {
  const i = (nome: string, medicamento_id: string | null = null): { nome: string; medicamento_id: string | null } => ({ nome, medicamento_id });
  it('traz todos os remédios, e não só os três primeiros', () => {
    const cinco = ['Losartana', 'Metformina', 'Sinvastatina', 'Omeprazol', 'AAS'].map((n) => i(n));
    expect(paraRepetir(cinco, []).map((x) => x.nome)).toEqual(['Losartana', 'Metformina', 'Sinvastatina', 'Omeprazol', 'AAS']);
  });
  it('não repete o que já está na receita', () => {
    expect(paraRepetir([i('Losartana 50 mg', 'a'), i('Chá da casa')], [i('Losartana', 'a')])).toEqual([i('Chá da casa')]);
  });
});
describe('folha', () => {
  const med = (nome: string, tipo: 'simples' | 'antibiotico' | 'controlado') => itemDe({ id: null, nome, unidade: 'comprimido', tipo }, '1 comprimido à noite');
  it('controlado vai sozinho, e vale a folha que o servidor disse', () => {
    expect(folhas([med('A', 'antibiotico'), med('B', 'controlado')]).map((f) => f.itens.map((i) => i.nome))).toEqual([['A'], ['B']]);
    expect(folhas([{ ...med('A', 'simples'), folha: 'controlado' }])).toMatchObject([{ controlada: true }]);
    expect(folhas([])).toHaveLength(1);
  });
  it('escreve por extenso', () => {
    expect([15, 30, 45, 100, 120].map(extenso)).toEqual(['quinze', 'trinta', 'quarenta e cinco', 'cem', 'cento e vinte']);
  });
  it('plural e gênero', () => {
    expect(doseFalada(0.5, 'cápsula')).toBe('meia cápsula');
    expect(doseFalada(2, 'comprimido')).toBe('2 comprimidos');
    expect(unidades('ml', 5)).toBe('ml');
    expect(unidades('aplicação', 2)).toBe('aplicações');
  });
});

describe('papel da receita', () => {
  it('só mostra o que sai em PDF, e numera quando há mais de uma do mesmo tipo', () => {
    const f = (tipo: 'simples' | 'controle_especial' | 'notificacao') => ({ tipo, itens: [0], vias: [], validade: null, papel: null });
    expect(folhasProntas({ id: 'r', folhas: [f('simples'), f('controle_especial'), f('notificacao'), f('controle_especial')] })).toEqual([
      { nome: 'Receita', caminho: '/receitas/r/papel?folha=0' }, { nome: 'Controle especial 1', caminho: '/receitas/r/papel?folha=1' }, { nome: 'Controle especial 2', caminho: '/receitas/r/papel?folha=3' },
    ]);
  });
  it('diz uma vez por tipo o que a farmácia aceita, e o que ainda pede caneta', () => {
    const f = (tipo: FolhaDaReceita['tipo'], eletronica: boolean, digital?: boolean): FolhaDaReceita => ({ tipo, itens: [0], vias: [], validade: null, farmacia: tipo === 'cuidado' ? null : { eletronica, ate: null, texto: '' }, papel: digital === undefined ? null : { id: 'p', digital } });
    expect(naFarmacia([f('simples', true), f('controle_especial', false), f('controle_especial', false), f('cuidado', true)]).map((x) => [x.nome, x.eletronica])).toEqual([['Receita', true], ['Controle especial', false]]);
    expect(faltaCaneta([f('simples', true, true), f('antimicrobiano', false, false), f('controle_especial', false, false), f('controle_especial', false, false), f('notificacao', false)])).toEqual(['antibiótico', 'controle especial']);
    expect(faltaCaneta([f('antimicrobiano', true, false)])).toEqual([]);
  });
  it('pede o talonário só fora de C1 e C5', () => {
    expect([undefined, 'C1', 'B1', 'A3'].map((lista) => deTalonario(lista ? { lista } : {}))).toEqual([false, false, true, true]);
  });
});

describe('avisos de já em uso', () => {
  const a = (id: string, chave: string, texto: string, trava = false): { id: string; chave: string; texto: string; trava: boolean } => ({ id, chave, texto, trava });
  it('viram um só por remédio, e a ciência vale por todos', () => {
    const l = juntaEmUso([a('1', 'x', 'Losartana já está em uso pela receita de 21/12.'), a('2', 'x', 'Losartana já está em uso pela receita de 11/12.'), a('3', 'y', 'Losartana já está em uso pela receita de 11/12.'), a('4', 'x', 'Losartana aparece duas vezes nesta receita.'), a('5', 'x', 'Losartana: alergia registrada.', true)]);
    expect(l.map((x) => x.ids)).toEqual([['1', '2'], ['3'], ['4'], ['5']]);
    expect(l[0]!.texto).toBe('Losartana já está em uso pelas receitas de 21/12 e 11/12.');
  });
});
