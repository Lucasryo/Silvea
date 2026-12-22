import { describe, expect, it } from 'vitest';
import { altura, brasileiro, dizFaixa, doNome, leLaudo, leLinha, naFita, numero, type Medida, type Ponto } from './exames';

const m = (valor: number | null, faixa_min: number | null = null, faixa_max: number | null = null): Medida => ({ valor, texto: null, faixa_min, faixa_max, faixa_texto: null, fora: null });
const curto = (l: string): (string | undefined)[] => {
  const x = leLinha(l);
  return x ? [x.nome, x.valor || x.texto, x.unidade, x.min, x.max] : [];
};
describe('lê o laudo por regras', () => {
  it('separa nome, valor, unidade e faixa', () => {
    expect(curto('Glicose 98 mg/dL (70 a 99)')).toEqual(['Glicose', '98', 'mg/dL', '70', '99']);
    expect(curto('Hemoglobina: 13,2 g/dL 12,0 - 16,0')).toEqual(['Hemoglobina', '13.2', 'g/dL', '12.0', '16.0']);
    expect(curto('TSH ........ 2,15 µUI/mL (0,40 – 4,50)')).toEqual(['TSH', '2.15', 'µUI/mL', '0.40', '4.50']);
    expect(curto('Colesterol total 210 mg/dL até 190')).toEqual(['Colesterol total', '210', 'mg/dL', '', '190']);
    expect(curto('HDL 38 mg/dL (> 40)')).toEqual(['HDL', '38', 'mg/dL', '40', '']);
    expect(curto('Vitamina B12 310 pg/mL 200 a 900')).toEqual(['Vitamina B12', '310', 'pg/mL', '200', '900']);
    expect(curto('Hemoglobina glicada 5,9 % inferior a 5,7')).toEqual(['Hemoglobina glicada', '5.9', '%', '', '5.7']);
    expect(curto('T4 livre 1,1 ng/dL')).toEqual(['T4 livre', '1.1', 'ng/dL', '', '']);
    expect(curto('Leucócitos 7.200 /mm³ 4.000 a 11.000')).toEqual(['Leucócitos', '7200', '/mm³', '4000', '11000']);
    expect(curto('Plaquetas 250.000 /mm3 (150.000 a 450.000)')).toEqual(['Plaquetas', '250000', '/mm3', '150000', '450000']);
    expect(curto('INR 1,0 de 0,9 a 1,2')).toEqual(['INR', '1.0', '', '0.9', '1.2']);
    expect(curto('Troponina < 0,01 ng/mL')).toEqual(['Troponina', 'menor que 0,01', 'ng/mL', '', '']);
  });
  it('resultado em palavra não vira número', () => {
    expect(curto('HIV 1 e 2: não reagente')).toEqual(['HIV 1 e 2', 'não reagente', '', '', '']);
    expect(curto('Urocultura negativo')).toEqual(['Urocultura', 'negativo', '', '', '']);
    expect(curto('Coletado em jejum')).toEqual([]);
    expect(curto('Jejum de 12 horas')).toEqual([]);
  });
  it('avisa quando o ponto pode ser vírgula', () => {
    expect(leLinha('Creatinina 1.200 mg/dL')!.duvida).toContain('1.200');
    expect(numero('250.000')).toEqual({ v: '250000', duvida: false });
    expect(leLinha('Glicose 98')!.duvida).toBe('');
  });
  it('a primeira linha dá o nome, e o que sobra aparece', () => {
    const l = leLaudo('Hemograma:\nHemoglobina 13,2 g/dL\n\nAmostra colhida em jejum\nLeucócitos 7.200 /mm³');
    expect([l.nome, l.itens.length, l.sobra]).toEqual(['Hemograma', 2, ['Amostra colhida em jejum']]);
  });
});
describe('a fita', () => {
  it('a faixa do laudo é sempre a mesma altura', () => {
    expect([naFita(m(70, 70, 99)), naFita(m(99, 70, 99)), naFita(m(190, null, 190)), naFita(m(40, 40)), naFita(m(5))]).toEqual([0, 1, 1, 0, null]);
    const p = (v: number, a: number | null, b: number | null): Ponto => ({ ...m(v, a, b), exame_id: 'x', feito_em: '2026-01-01' });
    expect(altura({ nome: '', unidade: null, pontos: [p(70, 70, 99), p(99, 70, 99), p(900, 70, 99)] })).toEqual([30, 70, 94]);
    expect(altura({ nome: '', unidade: null, pontos: [p(5, null, null), p(7, null, null)] })).toEqual([30, 70]);
  });
  it('fala em português', () => {
    expect([brasileiro('13.2'), brasileiro(250000), dizFaixa(m(1, null, 190)), dizFaixa(m(1, 0.4, 4.5))]).toEqual(['13,2', '250.000', 'até 190', '0,4 a 4,5']);
  });
});
it('entende o nome do arquivo', () => {
  expect(doNome('hemograma_2026-12-03.pdf', false, '2026-12-21')).toEqual({ titulo: 'Hemograma', tipo: 'exame', feito_em: '2026-12-03' });
  expect(doNome('Laudo ultrassom 05-11-2026.pdf', false, '2026-12-21')).toEqual({ titulo: 'Laudo ultrassom', tipo: 'laudo', feito_em: '2026-11-05' });
  expect(doNome('IMG_20261203_101010.jpg', true, '2026-12-21')).toEqual({ titulo: '', tipo: 'foto', feito_em: '' });
  expect(doNome('RG frente.png', true, '2026-12-21').tipo).toBe('documento');
});
