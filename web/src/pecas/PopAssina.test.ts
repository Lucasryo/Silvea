import { expect, it, vi } from 'vitest';
import { render } from 'svelte/server';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
});
import PopAssina from './PopAssina.svelte';

const nada = (): void => {};
const tela = (p: object): string =>
  render(PopAssina, { props: { titulo: 'Assinar a receita', sub: '', nota: '', ok: 'Nenhum aviso para esta receita', faltas: [], avisos: [], fora: [], vazia: false, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: nada, ontroca: nada, onabre: nada, onassina: async () => {}, onpronto: nada, ...p } }).body;
const solta = { id: 'contada:latex', chave: '', nome: '', texto: 'Contou alergia a Látex, e ela ainda não está na ficha.', trava: false, geral: true };

it('alergia contada sem parentesco pede ciência, leva a registrar e aparece uma vez só', () => {
  const t = tela({ avisos: [solta], contada: 'Látex', oncontada: nada });
  expect(t).toContain('Falta registrar uma alergia');
  expect(t).toContain('Registrar na ficha');
  expect(t).toContain('Vi e quero assinar assim');
  expect(t.split('Contou alergia a').length - 1).toBe(1);
  expect(t).not.toContain('Nenhum aviso');
});
it('a que combina com um remédio continua com o caminho de registrar', () => {
  const t = tela({ avisos: [{ ...solta, id: 'alergia:1:dipirona', chave: 'a', nome: 'Dipirona', texto: 'o paciente informou alergia', geral: false }], contada: 'Dipirona', oncontada: nada });
  expect(t).toContain('Contou alergia a Dipirona');
  expect(t).toContain('Vi e quero manter');
});
it('sem aviso nenhum, diz que está limpa', () => expect(tela({})).toContain('Nenhum aviso para esta receita'));
it('remédio dentro do jeito de tomar de outro: diz quais são, oferece separar e o PIN não abre', () => {
  const t = tela({ misturados: [{ chave: 'a', nome: 'Amoxicilina 500 mg', outro: 'Dipirona' }] });
  expect(t).toContain('Dipirona está no jeito de tomar de Amoxicilina 500 mg');
  expect(t).toContain('Separar em dois itens');
  expect(t).not.toContain('Nenhum aviso');
  expect(t).toMatch(/<input[^>]*\sdisabled/);
});
it('alergia que a Silvea não conhece aparece com a frase, e pede só a conferência', () => {
  const t = tela({ avisos: [{ id: 'nao_conheco:xaropada', chave: '', nome: '', texto: 'Alergia registrada a Xaropada.', trava: false, geral: true }], oncontada: nada });
  expect(t).toContain('Não conheço esta alergia: confira você');
  expect(t).toContain('Já conferi');
  expect(t).not.toContain('Registrar na ficha');
});
it('dose fora do comum pede confirmação, sem dizer outra', () => {
  const t = tela({ avisos: [{ id: 'dose:0', chave: 'a', nome: 'Losartana', texto: 'São 20 comprimidos por vez.', trava: false }] });
  expect(t).toContain('É isso mesmo?');
});
it('sem resposta sobre alergia, não diz que está limpa', () => expect(tela({ semResposta: true })).not.toContain('Nenhum aviso'));
