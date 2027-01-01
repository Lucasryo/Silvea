import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

const css = ['vitrine', 'palco'].map((f) => readFileSync(new URL(`./${f}.css`, import.meta.url), 'utf8')).join('').replace(/\/\*[\s\S]*?\*\//g, '');
/** O que vale para um seletor, com todas as regras dele juntas. */
const regras = (seletor: string): string => [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, s]) => s!.split(',').some((x) => x.trim() === seletor)).map(([, , r]) => r).join(' ');

it('enquanto o Assistente lê, o quadro não muda de altura: a página não pula para quem está embaixo', () => {
  expect(regras("[data-passo='pensa'] .pensa")).toMatch(/height: 0;/);
  // A resposta escondida continua guardando o lugar dela.
  for (const s of ["[data-passo='pensa'] .resp", "[data-passo='pensa'] .cena[data-ligada] .resp"]) expect(regras(s)).not.toMatch(/position: absolute|display: none/);
  const [, cima] = /margin: (\d+)px/.exec(regras('.pensa'))!;
  expect(regras("[data-passo='pensa'] .pensa")).toContain(`margin-bottom: -${cima}px`);
});
