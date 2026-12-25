import { describe, expect, it } from 'vitest';
import type { Medicamento } from '../nucleo/tipos';
import { noCatalogo } from './remedio';

const m = (nome: string, unidade: string): Medicamento => ({ id: nome, nome, unidade, tipo: 'simples' });
const L = [m('Amoxicilina 100 mg/ml, suspensão', 'ml'), m('Amoxicilina 50 mg/ml, suspensão', 'ml'), m('Amoxicilina 500 mg', 'cápsula'), m('Amoxicilina 875 mg', 'comprimido'), m('Amoxicilina com clavulanato 500 mg + 125 mg', 'comprimido'),
  m('Dipirona 1.000 mg', 'comprimido'), m('Dipirona 1.000 mg, efervescente', 'comprimido'), m('Dipirona 500 mg', 'comprimido'), m('Dipirona 500 mg/ml, gotas', 'gota'), m('Vitamina D 7.000 UI', 'cápsula'), m('Losartana potássica 50 mg', 'comprimido')];
const acha = (n: string, c = ''): string[] => noCatalogo(n, c, L).map((x) => x.nome);
describe('o remédio dito no catálogo', () => {
  it('casa pelo tamanho, em mg, em g e em ml', () => {
    expect(acha('Amoxicilina 500')).toEqual(['Amoxicilina 500 mg']);
    expect(acha('amoxicilina 250 mg/5 ml')).toEqual(['Amoxicilina 50 mg/ml, suspensão']);
    expect(acha('Dipirona 1 g')).toEqual(['Dipirona 1.000 mg']);
    expect(acha('Dipirona 1000 mg')).toEqual(['Dipirona 1.000 mg']);
    expect(acha('Vitamina D 7000 ui')).toEqual(['Vitamina D 7.000 UI']);
    expect(acha('losartana 50')).toEqual(['Losartana potássica 50 mg']);
  });
  it('sem tamanho, devolve todos para a pessoa escolher', () => {
    expect(acha('Amoxicilina')).toHaveLength(4);
    expect(acha('Amoxicilina', '1 cápsula de 8 em 8 horas')).toEqual(['Amoxicilina 500 mg']);
    expect(acha('Dipirona', '30 gotas se dor')).toEqual(['Dipirona 500 mg/ml, gotas']);
  });
  it('tamanho que não existe não vira outro', () => {
    expect(acha('Amoxicilina 250 mg')).toEqual([]);
    expect(acha('Amoxicilina com clavulanato 500 mg')).toEqual(['Amoxicilina com clavulanato 500 mg + 125 mg']);
  });
  it('nome parecido não entra', () => expect(acha('Amoxi 500 mg')).toEqual([]));
});
