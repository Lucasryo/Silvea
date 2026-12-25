import { describe, expect, it } from 'vitest';
import { juntos, quais, separa, trocaDias, vagas } from './frase';

const util = [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 }));
const sabado = { dia: 6, de_min: 480, ate_min: 720 };

describe('os horários numa frase', () => {
  it('junta os dias iguais e volta igual', () => {
    const g = juntos([sabado, ...util]);
    expect(g.map((j) => j.dias)).toEqual([[1, 2, 3, 4, 5], [6]]);
    expect(separa(g)).toEqual([...util, sabado]);
    expect(juntos([])).toEqual([]);
  });
  it('fala os dias', () => {
    expect([[1, 2, 3, 4, 5], [6], [2], [1, 3], [6, 0], [1, 2, 3, 4, 5, 6, 0]].map(quais)).toEqual(['de segunda a sexta', 'no sábado', 'na terça', 'na segunda e quarta', 'no sábado e domingo', 'todos os dias']);
  });
  it('o dia muda de pedaço, e o pedaço vazio some', () => {
    const g = juntos([...util, sabado]);
    expect(trocaDias(g, 0, [1, 2, 6]).map((j) => j.dias)).toEqual([[1, 2, 6]]);
    expect(trocaDias(g, 1, [5, 6]).map((j) => j.dias)).toEqual([[1, 2, 3, 4], [5, 6]]);
  });
  it('conta as vagas em volta da pausa', () => {
    expect(vagas({ de_min: 480, ate_min: 720 }, null, 60)).toEqual([480, 540, 600, 660]);
    expect(vagas({ de_min: 480, ate_min: 1080 }, { de_min: 720, ate_min: 780 }, 60)).toHaveLength(9);
    expect(vagas({ de_min: 480, ate_min: 720 }, { de_min: 720, ate_min: 780 }, 60)).toHaveLength(4);
    expect(vagas({ de_min: 480, ate_min: 500 }, null, 30)).toEqual([]);
  });
});
