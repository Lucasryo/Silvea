import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { leRemedios } from '../atendimento/le';
import { buscaDe, noCatalogo } from '../faz/remedio';
import { semAcento } from '../nucleo/texto';
import type { ItemReceita, Medicamento } from '../nucleo/tipos';
import { FRASES } from './frases.exemplos';
import { faltaDe, itemDe, leInstrucao } from './leitura';
import { prontos } from './separa';
import { unidadeDita } from './unidade';

beforeAll(() => prontos());
/** O catálogo de verdade, procurado como o servidor procura. */
const catalogo = readFileSync(new URL('../../../banco/catalogo/medicamentos.tsv', import.meta.url), 'utf8').trim().split('\n').map((l, i) => {
  const [nome, unidade, tipo] = l.split('\t');
  return { m: { id: `m${i}`, nome, unidade, tipo } as unknown as Medicamento, p: semAcento(nome!).split(/[^a-z0-9]+/) };
});
const busca = (q: string): Medicamento[] => {
  const p = semAcento(q).split(/[^a-z0-9]+/).filter(Boolean);
  return p.length ? catalogo.filter((r) => p.every((w) => r.p.some((x) => x.startsWith(w)))).slice(0, 20).map((r) => r.m) : [];
};
const item = (x: { nome: string; como: string }): ItemReceita => {
  const v = noCatalogo(x.nome, x.como, busca(buscaDe(x.nome)));
  return itemDe(v.length === 1 ? v[0]! : { id: null, nome: x.nome, unidade: unidadeDita(x.como, x.nome) }, x.como);
};

/** O que a tela mostraria de errado, sem avisar. */
function calado(frase: string, certo: (typeof FRASES)[number][1]): string[] {
  const l = leRemedios(frase), itens = l.itens.map(item), usados = new Set<number>(), r: string[] = [];
  const visto = semAcento([...l.duvida, ...l.naoLi.map((x) => x.trecho)].join(' | '));
  for (const q of certo) {
    const k = itens.findIndex((i, j) => !usados.has(j) && semAcento(`${l.itens[j]!.nome} ${i.nome}`).includes(semAcento(q.n)));
    if (k < 0) {
      if (!visto.includes(semAcento(q.n))) r.push(`${q.n} sumiu`);
      continue;
    }
    usados.add(k);
    const i = itens[k]!, li = leInstrucao(i.instrucao);
    const campo = (nome: string, tem: unknown, quer: unknown): void => { if (tem && tem !== quer) r.push(`${nome} ${String(tem)}, e a frase diz ${String(quer ?? 'nada')}`); };
    // Dose que muda no caminho aparece como "muda, como na frase": quem fala é o texto.
    if (!li.incerta && new Set(li.doses).size < 2) campo('dose', i.dose, q.d);
    if (!li.esquema) { campo('vezes', i.vezes, q.v); campo('dias', i.dias, q.k); }
    campo('contínuo', i.continuo, q.c && true);
    campo('se precisar', i.se_precisar, q.s && true);
    campo('total', i.quantidade, q.q);
    if (q.u) campo('unidade', i.unidade, q.u);
    if (q.tem && !semAcento(`${i.nome} ${i.instrucao} ${visto}`).includes(semAcento(q.tem))) r.push(`perdeu "${q.tem}"`);
  }
  itens.forEach((i, j) => { if (!usados.has(j)) r.push(`a mais: ${i.nome}`); });
  return r;
}

describe('oitenta frases do consultório', () => {
  it.each(FRASES)('%s', (frase, certo) => expect(calado(frase, certo)).toEqual([]));
  it('a maioria fica pronta sem perguntar', () => {
    const inteiras = FRASES.filter(([t, g]) => { const l = leRemedios(t); return l.itens.length === g.length && !l.itens.some((x) => faltaDe(item(x)).startsWith('conferir')); });
    expect(inteiras.length).toBeGreaterThanOrEqual(66);
  });
});
