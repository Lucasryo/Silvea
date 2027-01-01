import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { cobra, EXEMPLO, leu, paradas } from './ensaio';

it('cada um ensaia o que é dele', () => {
  expect(paradas(true, true)).toEqual(['chegar', 'escrever', 'papel', 'receber']);
  expect(paradas(false, true)).toEqual(['chegar', 'receber']);
  expect(paradas(true, false)).toEqual(['chegar', 'escrever', 'papel']);
});
it('a frase vira a ação na margem, e convênio só aparece para quem atende', () => {
  expect(leu(EXEMPLO)).toBe('Marcar o retorno para daqui a seis meses');
  expect(leu('Está bem.')).toBe('');
  expect([cobra('particular', null), cobra('convenio', null), cobra('os_dois', null), cobra('os_dois', 'convenio'), cobra(null, null)]).toEqual(['particular', 'convenio', 'pergunta', 'convenio', 'particular']);
});
/** A promessa do selo: a tela do ensaio não sabe gravar. */
it('o ensaio não fala com o servidor', () => {
  for (const f of ['src/telas/Ensaio.svelte', 'src/primeiro/ensaio.ts']) expect(readFileSync(f, 'utf8'), f).not.toMatch(/nucleo\/api|fetch\(|\bpede\(|localStorage/);
});
