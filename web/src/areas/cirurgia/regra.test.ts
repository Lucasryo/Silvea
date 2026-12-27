import { expect, it } from 'vitest';
import { cabe, completo, dizPonto, emOrdem, escala, estranhos, janela, rascunho, relogio, repetir, riscos, semMedida, ultimas, valorDe, type Cirurgia, type Ponto } from './regra';

const FUSO = 'America/Sao_Paulo';
const em = (min: number): string => new Date(Date.parse('2026-12-21T13:00:00Z') + min * 60_000).toISOString();
const p = (min: number, x: Partial<Ponto>): Ponto => ({ id: `${min}`, quando: em(min), tipo: 'medida', ...x });

it('o número entra com poucos toques', () => {
  expect(valorDe('temp', '384')).toBe(38.4);
  expect(valorDe('temp', '38')).toBe(38);
  expect(valorDe('fc', '')).toBe(null);
  // 98 de saturação não cabe mais nada; 10 ainda pode virar 100, e 80 de coração ainda pode virar 800.
  expect([completo('spo2', '98'), completo('spo2', '10'), completo('spo2', '100'), completo('fc', '80'), completo('fc', '120'), completo('temp', '38'), completo('temp', '384')]).toEqual([true, false, true, false, true, false, true]);
  expect([cabe('spo2', '101'), cabe('temp', '999'), cabe('pas', '400')]).toEqual([false, false, true]);
});
it('sabe há quanto tempo ninguém mede', () => {
  expect(semMedida([], null, Date.parse(em(9)))).toBe(null);
  expect(semMedida([], em(0), Date.parse(em(9)))).toBe(9);
  expect(semMedida([p(3, { fc: 120 }), p(8, { tipo: 'evento', nota: 'Corte' })], em(0), Date.parse(em(9)))).toBe(6);
  expect(ultimas([p(3, { fc: 120, spo2: 98 }), p(6, { fc: 110 })])).toEqual({ fc: { v: 110, em: Date.parse(em(6)) }, spo2: { v: 98, em: Date.parse(em(3)) } });
});
it('repete num toque só o que foi dado nesta cirurgia, com a dose', () => {
  const r = (min: number, remedio: string, dose: string | null): Ponto => p(min, { tipo: 'remedio', remedio, dose });
  expect(repetir([r(1, 'Propofol', '2 ml'), r(2, 'Fentanil', null), r(9, 'propofol', '2 ml'), r(12, 'Dipirona', '0,4 ml')])).toEqual([{ remedio: 'Dipirona', dose: '0,4 ml', vezes: 1 }, { remedio: 'Propofol', dose: '2 ml', vezes: 2 }]);
});
it('a janela tem no mínimo meia hora e cresce de quinze em quinze', () => {
  const c = { comecou_em: em(0), terminou_em: null, encerrada: null };
  const dura = (agora: number): number => (({ de, ate }) => (ate - de) / 60_000)(janela(c, [], Date.parse(em(agora))));
  expect([dura(1), dura(28), dura(29), dura(50)]).toEqual([30, 30, 45, 60]);
  // O remédio de antes de começar também aparece.
  expect(janela(c, [p(-10, { tipo: 'remedio', remedio: 'Metadona' })], Date.parse(em(1))).de).toBe(Date.parse(em(-10)));
  expect(riscos(Date.parse(em(2)), Date.parse(em(32)), 600, FUSO).map((x) => x.diz)).toEqual(['10:05', '10:10', '10:15', '10:20', '10:25', '10:30']);
});
it('variação pequena não vira montanha', () => {
  expect(escala([98, 99], 6)).toEqual({ a: 95.5, b: 101.5 });
  expect(escala([60, 180], 20)).toEqual({ a: 60, b: 180 });
});
it('relógio, frases e ordem do dia', () => {
  expect([relogio(0), relogio(62_000), relogio(3_725_000)]).toEqual(['00:00', '01:02', '1:02:05']);
  expect(dizPonto(p(0, { fc: 120, temp: 38.4, spo2: 98 }))).toBe('Coração 120, Saturação 98%, Temperatura 38,4');
  const c = { procedimento: 'Castração', comecou_em: em(0), terminou_em: em(40) } as Cirurgia;
  expect(rascunho(c, [p(1, { tipo: 'remedio', remedio: 'Propofol', dose: '2 ml' }), p(5, { tipo: 'evento', nota: 'Início do corte' })], FUSO)).toBe('Castração. Começou às 10:00 e terminou às 10:40.\nRemédios: Propofol, 2 ml às 10:01.\nDurante: Início do corte (10:05).\nComo foi: ');
  const x = (id: string, situacao: Cirurgia['situacao'], marcada_para: string | null): Cirurgia => ({ id, situacao, marcada_para, comecou_em: null }) as Cirurgia;
  expect(emOrdem([x('a', 'encerrada', em(0)), x('b', 'preparo', em(90)), x('c', 'preparo', em(60)), x('d', 'preparo', null), x('e', 'andando', em(30))]).map((y) => y.id)).toEqual(['e', 'c', 'b', 'd', 'a']);
});
it('o sinal estranho para a espécie pergunta, e o que não existe nem entra', () => {
  const x = { de: 40, ate: 260, max: 400 }, faixas = { peso: x, fc: x, fr: { de: 4, ate: 200, max: 400 }, temp: { de: 32, ate: 42.5, max: 46 } };
  expect(estranhos({ fc: 90, fr: 20, temp: 38.4 }, faixas)).toEqual([]);
  expect(estranhos({ fc: 999, temp: 28.4 }, faixas).map((e) => [e.k, e.existe])).toEqual([['fc', false], ['temp', true]]);
  expect(estranhos({ fc: 0 }, faixas)).toEqual([]);
  expect(estranhos({ fc: 999 }, null)).toEqual([]);
});
