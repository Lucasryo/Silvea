import { describe, expect, it } from 'vitest';
import { aplica, deInicio, dizAlertas, relogio, semTitulos } from './rascunho';
import type { Item, Rascunho } from './tipos';

const item = (parte: Item['parte'], texto: string, fontes: number[], alertas: Item['alertas'] = []): Item => ({ parte, texto, fontes, alertas });
const r = (itens: Item[], ...frases: string[]): Rascunho => ({ itens, frases: frases.map((texto) => ({ texto, de: null })), sem_resposta: [], lembretes: [], do_profissional: [] });
const tudo = (x: Rascunho): string[] => x.itens.map((i) => i.texto);

describe('rascunho', () => {
  it('manda o texto sem os títulos', () => {
    expect(semTitulos('Queixa\nDor.\n\nExame\nPA 12x8')).toBe('Dor.\n\n\nPA 12x8');
    expect(semTitulos('Queixa\n\n\nExame\n\n\nConduta\n')).toBe('');
  });
  it('a frase usada muda de lugar e a que sobrou fica', () => {
    const t = 'Queixa\nDor no joelho. PA 12x8. Gosta de café.\n\nExame\n\n\nConduta\n\n\nOrientações\n';
    const x = r([item('queixa', 'Dor no joelho.', [0]), item('exame', 'PA 12x8.', [1])], 'Dor no joelho.', 'PA 12x8.', 'Gosta de café.');
    expect(aplica(t, x, [true, true], tudo(x))).toBe('Queixa\nGosta de café.\nDor no joelho.\n\nExame\nPA 12x8.\n\nConduta\n\n\nOrientações\n');
  });
  it('texto livre fica livre, um parágrafo por assunto', () => {
    const x = r([item('conduta', 'Repouso.', [2]), item('queixa', 'Dor no joelho.', [0]), item('exame', 'PA 12x8.', [1])], 'Dor no joelho.', 'PA 12x8.', 'repouso');
    expect(aplica('Dor no joelho. PA 12x8. repouso', x, [true, true, true], tudo(x))).toBe('Dor no joelho.\n\nPA 12x8.\n\nRepouso.');
  });
  it('linha recusada não leva a frase embora', () => {
    const x = r([item('queixa', 'Dor.', [0]), item('conduta', 'Repouso.', [0])], 'Dor, vai repousar.');
    expect(aplica('Queixa\nDor, vai repousar.', x, [true, false], tudo(x))).toBe('Queixa\nDor, vai repousar.\nDor.');
  });
  it('frase repetida sai uma vez só, e a linha vazia some', () => {
    const x = r([item('conduta', 'Repouso.', [0])], 'Repouso', 'Repouso');
    expect(aplica('- Repouso\nRepouso', x, [true], tudo(x))).toBe('Repouso\n\nRepouso.');
  });
  it('o que foi ouvido só acrescenta, e vale o texto ajustado', () => {
    const x: Rascunho = { ...r([item('queixa', 'Dor.', [0])]), frases: [{ texto: 'Dói.', de: 1000 }] };
    expect(aplica('Queixa\nDói.', x, [true], ['Dor forte.'])).toBe('Queixa\nDói.\nDor forte.');
  });
  it('junta os alertas do mesmo tipo', () => {
    expect(dizAlertas([{ tipo: 'numero', o_que: '1000' }, { tipo: 'palavra', o_que: 'febre' }, { tipo: 'palavra', o_que: 'pus' }])).toEqual(['Ninguém disse o número 1000', 'Ninguém disse “febre” e “pus”']);
    expect(dizAlertas([])).toEqual([]);
  });
  it('o que tem alerta começa fora', () => {
    expect(deInicio(r([item('queixa', 'a', [0]), item('queixa', 'b', [], [{ tipo: 'sem_fonte' }])]))).toEqual([true, false]);
    expect(relogio(125_900)).toBe('2:05');
  });
});
