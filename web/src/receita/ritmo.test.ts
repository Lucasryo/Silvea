import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { diaDela, itemDe } from './leitura';
import { temDiasCertos } from './ritmo';

/** As mesmas frases do servidor: a tela e o papel não podem discordar. */
const frases = JSON.parse(readFileSync(new URL('../../../servidor/crates/clinico/tests/ritmo.json', import.meta.url), 'utf8')) as { certos_dias: string[]; todo_dia: string[] };
const dela = (f: string): ReturnType<typeof diaDela> => diaDela([itemDe({ id: null, nome: 'Dipirona 500 mg', unidade: 'comprimido', tipo: 'simples' }, f)], '2026-12-21');

describe('dias certos de tomar', () => {
  it.each(frases.certos_dias)('%s não é todo dia', (f) => {
    expect(temDiasCertos(f)).toBe(true);
    const d = dela(f);
    // A folha repete a frase de quem receitou: não resume nem escolhe por ela.
    expect(d.notas[0]?.texto).toContain(`como está na receita: ${f}.`);
    expect(JSON.stringify(d)).not.toContain('todos os dias');
    for (const h of d.horas) expect(h.toma).toEqual(['1 comprimido de Dipirona 500 mg, nos dias da receita']);
  });
  it.each(frases.todo_dia)('"%s" segue como estava', (f) => {
    expect(temDiasCertos(f)).toBe(false);
    expect(JSON.stringify(dela(f))).not.toContain('da receita');
  });
  it('todo dia continua dizendo todos os dias', () => {
    expect(dela('1 comprimido uma vez por dia, uso contínuo')).toEqual({ horas: [{ h: 8, toma: ['1 comprimido de Dipirona 500 mg'] }], notas: [{ nome: 'Dipirona 500 mg', texto: 'todos os dias.' }] });
  });
  it('com prazo, diz também o último dia', () => {
    expect(dela('1 comprimido à noite, 1 dia sim, 1 dia não, por 30 dias').notas[0]?.texto).toBe('como está na receita: 1 comprimido à noite, 1 dia sim, 1 dia não, por 30 dias. Até terça, 19/01.');
  });
  it('se precisar, em dias certos, fica fora do relógio e com a frase inteira', () => {
    const f = '1 comprimido se tiver dor, dia sim, dia não, por 10 dias';
    expect(dela(f)).toMatchObject({ horas: [], notas: [{ texto: `como está na receita: ${f}. Até quarta, 30/12.` }] });
  });
});
