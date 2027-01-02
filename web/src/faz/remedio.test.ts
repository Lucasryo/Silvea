import { describe, expect, it } from 'vitest';
import type { Medicamento } from '../nucleo/tipos';
import { buscaDe, noCatalogo } from './remedio';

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
  it('dois juntos num comprimido só casam com a mesma dupla, nunca com um deles', () => {
    for (const n of ['amoxicilina + clavulanato 500/125 mg', 'Amoxicilina 500 mg + clavulanato 125 mg', 'amoxicilina e clavulanato de potássio 500 mg', 'amoxicilina associada a clavulanato 500 + 125 mg']) expect(acha(n), n).toEqual(['Amoxicilina com clavulanato 500 mg + 125 mg']);
    expect(acha('amoxicilina com clavulanato 875/125 mg')).toEqual([]);
    expect(acha('losartana 50 mg + hidroclorotiazida 12,5 mg')).toEqual([]);
    expect(['losartana 50 mg + hidroclorotiazida 12,5 mg', 'Vitamina D 7000 ui', 'losartana+hidroclorotiazida 50/12,5 mg'].map(buscaDe)).toEqual(['losartana', 'Vitamina D', 'losartana']);
  });
  it('apresentação que a pessoa não escreveu não entra: o papel leva o nome como está', () => {
    const E = [m('Benzilpenicilina benzatina 1.200.000 UI, injetável', 'ampola'), m('Bupropiona 150 mg, liberação prolongada', 'comprimido'), m('Ondansetrona 4 mg, dissolve na boca', 'comprimido'), m('Cetoprofeno 100 mg', 'comprimido'), m('Cetoprofeno 100 mg, injetável', 'ampola'), m('Glicerina 2 g, supositório', 'supositório'), m('Ceftriaxona 1.000 mg, injetável', 'ampola')];
    const e = (n: string, c = ''): string[] => noCatalogo(n, c, E).map((x) => x.nome);
    for (const n of ['Bupropiona 150 mg', 'Ondansetrona 4 mg', 'Glicerina 2 g', 'Ceftriaxona 1 g']) expect(e(n, 'de 12 em 12 horas'), n).toEqual([]);
    expect(e('Bupropiona XR 150 mg', '1 cp pela manhã').length + e('Bupropiona 150 mg', 'liberação prolongada, 1 cp pela manhã').length).toBeGreaterThan(0);
    expect(e('Ceftriaxona 1 g', 'IM por 3 dias')).toEqual(['Ceftriaxona 1.000 mg, injetável']);
    expect(e('Cetoprofeno 100 mg', '1 ampola IM se dor')).toEqual(['Cetoprofeno 100 mg, injetável']);
    expect(e('Cetoprofeno 100 mg', 'VO de 12 em 12 horas')).toEqual(['Cetoprofeno 100 mg']);
  });
  it('via escrita que não combina nunca casa', () => {
    expect(acha('Dipirona 500 mg', 'IM agora')).toEqual([]);
    expect(noCatalogo('Ceftriaxona 1 g', 'VO 12/12h', [m('Ceftriaxona 1.000 mg, injetável', 'ampola')])).toEqual([]);
    const XR = [m('Dapagliflozina com metformina 10 mg + 1.000 mg, liberação prolongada', 'comprimido')];
    expect(noCatalogo('Dapagliflozina com metformina 10 mg + 1.000 mg', '1 cp no jantar', XR)).toEqual([]);
    expect(noCatalogo('Dapagliflozina com metformina 10 mg + 1.000 mg', 'XR, 1 cp no jantar', XR)).toHaveLength(1);
  });
  it('nome parecido não entra', () => expect(acha('Amoxi 500 mg')).toEqual([]));
});
