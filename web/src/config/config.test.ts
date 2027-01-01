import { afterEach, expect, test } from 'vitest';
import { pal } from '../areas/palavras.svelte';
import type { PecaQuando, Regras } from '../gestao/tipos';
import { dias, feriados, fraseDaSemana, sugere } from './abre';
import { comLimite, dizLimite, faladas } from './frase';

const ab = (dia: number, de: number, ate: number): { dia: number; de_min: number; ate_min: number } => ({ dia, de_min: de * 60, ate_min: ate * 60 });
test('a semana vira frase', () => {
  expect(dias([1, 2, 3, 4, 5])).toBe('segunda a sexta');
  expect(dias([5, 1, 3])).toBe('segunda, quarta e sexta');
  expect(dias([6, 0, 5])).toBe('sexta a domingo');
  expect(fraseDaSemana([...[1, 2, 3, 4, 5].map((d) => ab(d, 8, 18)), ab(6, 8, 12)])).toBe('Abre de segunda a sexta das 08:00 às 18:00 e no sábado das 08:00 às 12:00.');
  expect(fraseDaSemana([ab(1, 8, 12)])).toBe('Abre na segunda das 08:00 às 12:00.');
  expect(fraseDaSemana([])).toBe('A clínica ainda não tem horário.');
});
test('feriados que mudam de dia', () => {
  const d = Object.fromEntries(feriados(2027).map((f) => [f.nome, f.dia]));
  expect([d['Carnaval'], d['Sexta-feira Santa'], d['Corpus Christi']]).toEqual(['2027-02-09', '2027-03-26', '2027-05-27']);
  expect(feriados(2027).filter((f) => f.facultativo).map((f) => f.nome)).toEqual(['Carnaval', 'Corpus Christi']);
  expect(sugere('2026-12-21', ['2026-12-25', '2027-01-01']).map((f) => f.nome).slice(0, 2)).toEqual(['Carnaval', 'Sexta-feira Santa']);
});
test('o número entra na frase da regra', () => {
  const q = (id: string, inicial: number, texto: string): PecaQuando => ({ id, area: 'agenda', texto, cumpre: true, faixa: { inicial, passo: 1, min: 0, max: 9999, nome: '' } });
  expect(comLimite(q('conf', 60, 'o paciente não confirma até 1 hora antes'), 90)).toBe('o paciente não confirma até 1 hora e 30 minutos antes');
  expect(comLimite(q('noite', 1080, 'a mensagem sairia depois das 18:00'), 1140)).toBe('a mensagem sairia depois das 19:00');
  expect(comLimite({ ...q('cart', 0, 'a carteirinha está vencida'), faixa: null }, null)).toBe('a carteirinha está vencida');
  expect(dizLimite('desc', 15)).toBe('15%');
});
const receitava = pal.receita;
afterEach(() => {
  pal.bicho = false;
  pal.ato = 'consulta';
  pal.receita = receitava;
});
test('a regra fala a língua da profissão, e só oferece receita a quem receita', () => {
  const q = (id: string, area: string, texto: string): PecaQuando => ({ id, area, texto, cumpre: true, faixa: null });
  const v: Regras = {
    itens: [],
    fixas: [{ id: 'leitura', frase: 'Quando o paciente entra.', porque: 'O paciente tem direito de saber quem leu o que é dele.' }],
    pecas: { quando: [q('passa', 'atend', 'a consulta passa do horário'), q('semass', 'receita', 'a receita fica sem assinar')], acoes: [], exceto: [] },
  };
  pal.receita = true;
  pal.bicho = true;
  expect([faladas(v).fixas[0]!.frase, faladas(v).fixas[0]!.porque]).toEqual(['Quando o animal entra.', 'O tutor tem direito de saber quem leu o que é dele.']);
  expect(faladas(v).pecas.quando).toHaveLength(2);
  pal.bicho = false;
  pal.receita = false;
  pal.ato = 'sessão';
  expect(faladas(v).pecas.quando.map((x) => x.texto)).toEqual(['a sessão passa do horário']);
});
