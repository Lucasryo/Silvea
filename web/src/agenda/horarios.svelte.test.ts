// @vitest-environment happy-dom
import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import { instante, partes, somaDias } from '../nucleo/tempo';
import type { Clinica, Compromisso, Dia, Id, Situacao } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { visao } from './visao.svelte';

const SP = 'America/Sao_Paulo', SEG = '2026-12-21';
const fuso = (f: string): void => {
  sessao.clinica = { id: 'c', fuso: f } as Clinica;
};
const h = (id: Id, dia: Dia, min: number, v: Partial<Compromisso> = {}): Compromisso => {
  const inicio = instante(dia, min, SP);
  return { id, paciente: { id: `p${id}`, nome: 'Rui Prado' }, profissional_id: 'marina', sala_id: null, tipo_id: 't', inicio, fim: new Date(Date.parse(inicio) + 45 * 60_000).toISOString(), situacao: 'marcado', encaixe: false, nota: null, versao: 1, ...v } as Compromisso;
};
const ids = (dia: Dia): Id[] => agenda.doDia(dia).map((c) => c.id);
/** Como era antes: a memória inteira, lida a cada dia. É a resposta certa. */
const inteira = (dia: Dia): Id[] => [...agenda.comps.values()].filter((c) => partes(c.inicio, sessao.fuso).dia === dia && c.situacao !== 'cancelado').sort((a, b) => a.inicio.localeCompare(b.inicio)).map((c) => c.id);

let solta = (): void => {};
beforeEach(() => {
  fuso(SP);
  agenda.comps.clear();
});
afterEach(() => {
  solta();
  solta = () => {};
  vi.unstubAllGlobals();
});

describe('o dia que se lê da memória', () => {
  it('quem muda de dia sai do antigo, o cancelado some e volta ao mesmo lugar', () => {
    for (const p of ['a', 'b', 'c']) agenda.aplica(h(p, SEG, 540));
    agenda.aplica(h('b', somaDias(SEG, 1), 540, { versao: 2 }));
    expect([ids(SEG), ids(somaDias(SEG, 1))]).toEqual([['a', 'c'], ['b']]);
    agenda.aplica(h('b', SEG, 540, { versao: 3 }));
    expect([ids(SEG), ids(somaDias(SEG, 1))]).toEqual([['a', 'b', 'c'], []]);
    agenda.aplica(h('a', SEG, 540, { versao: 4, situacao: 'cancelado' }));
    expect(ids(SEG)).toEqual(['b', 'c']);
    agenda.aplica(h('a', SEG, 540, { versao: 5 }));
    expect(ids(SEG)).toEqual(['a', 'b', 'c']);
    // O aviso que se atrasou no caminho não leva ninguém de volta.
    agenda.aplica(h('a', somaDias(SEG, 1), 540, { versao: 2 }));
    expect(ids(SEG)).toEqual(['a', 'b', 'c']);
  });
  it('o que começa à noite e acaba no outro dia é do dia em que começa, na hora da clínica', () => {
    agenda.aplica(h('noite', SEG, 1410));
    expect(agenda.comps.get('noite')!.inicio.slice(0, 10)).toBe(somaDias(SEG, 1));
    expect([ids(SEG), ids(somaDias(SEG, 1))]).toEqual([['noite'], []]);
    // A clínica acertou o fuso: o mesmo instante passa a ser de outro dia, sem ninguém buscar nada.
    fuso('Asia/Tokyo');
    expect([ids(SEG), ids(somaDias(SEG, 1))]).toEqual([[], ['noite']]);
    agenda.aplica(h('noite', SEG, 1380, { versao: 2 }));
    fuso(SP);
    expect([ids(SEG), ids(somaDias(SEG, 1))]).toEqual([['noite'], []]);
  });
  it('mil mudanças em qualquer ordem dão o mesmo que ler a memória inteira', () => {
    let x = 7;
    const n = (ate: number): number => (x = (x * 48271) % 2147483647) % ate;
    const dias = Array.from({ length: 12 }, (_, i) => somaDias(SEG, i));
    const vistas: Id[][] = [];
    solta = $effect.root(() => {
      $effect(() => void (vistas[0] = ids(dias[3]!)));
      $effect(() => void (vistas[1] = ids(dias[4]!)));
    });
    for (let i = 1; i <= 1000; i++) {
      const id = `h${n(90)}`;
      const oque = n(20);
      if (oque === 0) agenda.comps.delete(id);
      else if (oque === 1 && i % 5 === 0) fuso(['Asia/Tokyo', 'America/Manaus', SP][n(3)]!);
      else agenda.comps.set(id, h(id, dias[n(12)]!, n(6) * 240 + 15, { profissional_id: `p${n(9)}`, situacao: (['marcado', 'confirmado', 'cancelado', 'faltou'] as Situacao[])[n(4)]! }));
      if (i % 10) continue;
      flushSync();
      expect(vistas).toEqual([inteira(dias[3]!), inteira(dias[4]!)]);
      for (const d of dias) expect(ids(d)).toEqual(inteira(d));
    }
  });
});

describe('o trabalho não cresce com as semanas abertas', () => {
  /** Quantas vezes a hora de algum horário foi lida: é o que crescia a cada semana na memória. */
  let leu = 0;
  const conta = (c: Compromisso): Compromisso => {
    const { inicio } = c;
    return Object.defineProperty({ ...c }, 'inicio', { enumerable: true, get: () => (leu++, inicio) });
  };
  const enche = (semanas: number): void => {
    for (let s = 0; s < semanas; s++) for (let d = 0; d < 6; d++) for (let i = 0; i < 24; i++) agenda.comps.set(`${s}-${d}-${i}`, conta(h(`${s}-${d}-${i}`, somaDias(SEG, d - s * 7), 480 + (i % 8) * 60, { profissional_id: `p${i % 8}` })));
  };
  const PROFS = Array.from({ length: 8 }, (_, i) => ({ id: `p${i}`, nome: `P${i}`, curto: `P${i}`, sala_id: null, tipos: [], expediente: [] })) as unknown as typeof agenda.profissionais;
  /** A grade aberta e um aviso de cada tipo: mudou, mudou de dia e foi cancelado. */
  function avisos(semanas: number, modo: 'dia' | 'semana'): number {
    agenda.comps.clear();
    enche(semanas);
    agenda.profissionais = PROFS;
    Object.assign(visao, { modo, dia: SEG, prof: 'p0' });
    solta = $effect.root(() => { $effect(() => void visao.colunas); });
    flushSync();
    leu = 0;
    [h('0-0-0', SEG, 480, { versao: 2, nota: 'x' }), h('0-0-1', somaDias(SEG, 1), 480, { versao: 2 }), h('0-0-2', SEG, 600, { versao: 2, situacao: 'cancelado' })].forEach((c) => {
      agenda.aplica(conta(c), true);
      flushSync();
    });
    solta();
    return leu;
  }
  it.each(['dia', 'semana'] as const)('um aviso com 45 semanas na memória lê o mesmo que com uma, na visão de %s', (modo) => {
    const uma = avisos(1, modo);
    expect(uma).toBeGreaterThan(0);
    expect(avisos(45, modo)).toBe(uma);
  });
  it('buscar mais uma semana também não', async () => {
    vi.stubGlobal('fetch', async () => new Response(JSON.stringify({ agora: new Date().toISOString(), profissionais: [], salas: [], tipos: [], bloqueios: [], compromissos: [h('novo', '2027-03-01', 600)] })));
    enche(45);
    leu = 0;
    await agenda.traz('2027-03-01');
    expect(ids('2027-03-01')).toEqual(['novo']);
    expect(leu).toBe(0);
  });
  it('quem olha um dia não é chamado quando muda o de outro', () => {
    enche(2);
    let vezes = 0;
    solta = $effect.root(() => { $effect(() => void (agenda.doDia(SEG), vezes++)); });
    flushSync();
    agenda.aplica(h('1-2-3', somaDias(SEG, -4), 600, { versao: 2 }), true);
    flushSync();
    expect(vezes).toBe(1);
    agenda.aplica(h('1-2-3', SEG, 600, { versao: 3 }), true);
    flushSync();
    expect(vezes).toBe(2);
  });
});
