import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ARTIGOS } from '../../ferramentas/site-artigos.mjs';
import { paginas } from '../../ferramentas/site.mjs';

const limpo = (t: string): string => t.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
const palavras = (t: string): string[] => limpo(t).toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const inteiro = (a: (typeof ARTIGOS)[number]): string => [a.curta, ...a.partes.flat(), a.aqui].join(' ');
/** Cada frase, parágrafo ou célula que um leitor leria inteira. */
const frases = (h: string): string[] => h.replace(/<\/(p|li|td|th|h[1-3]|blockquote)>/g, '. ').replace(/<[^>]+>/g, ' ').split(/(?<=[.?!:])\s+/)
  .map((x) => palavras(x).join(' ')).filter((x) => x.split(' ').length > 5);

describe('os artigos do site', () => {
  it('cada um tem o tamanho e a forma de quem responde', () => {
    const ruins = ARTIGOS.flatMap((a) => {
      const n = palavras(inteiro(a)).length;
      const c = a.curta.split(/\s+/).length;
      return [
        !a.titulo.endsWith('?') && 'título sem pergunta', (c < 40 || c > 65) && `resposta com ${c} palavras`, a.partes.length < 3 && 'menos de três partes', n < 380 && `só ${n} palavras`,
        a.busca.length > 62 && `título de busca com ${a.busca.length}`, (a.descricao.length < 110 || a.descricao.length > 165) && `descrição com ${a.descricao.length}`,
      ].filter(Boolean).map((x) => `${a.caminho}: ${x}`);
    });
    expect(ruins).toEqual([]);
  });

  it('nenhuma frase se repete em outra página', () => {
    const dona = new Map<string, string>();
    const ruins: string[] = [];
    const guias = paginas().filter(([c]) => !ARTIGOS.some((a) => c === `guias/${a.caminho}`)).map(([c, h]) => [c, /<main[\s\S]*<\/main>/.exec(h)![0]] as const);
    for (const [c, h] of guias) for (const f of frases(h)) dona.set(f, c);
    for (const a of ARTIGOS) {
      for (const f of new Set(frases([a.curta, ...a.partes.flat(), a.aqui].join('</p>')))) {
        if (dona.has(f)) ruins.push(`${a.caminho} e ${dona.get(f)}: ${f}`);
        dona.set(f, a.caminho);
      }
    }
    expect(ruins).toEqual([]);
  });

  it('dois artigos não são o mesmo com a palavra trocada', () => {
    const trios = ARTIGOS.map((a) => {
      const l = palavras(inteiro(a));
      return new Set(l.slice(2).map((x, i) => `${l[i]} ${l[i + 1]} ${x}`));
    });
    // Quem usa cada trio: só se contam os pares que têm algo em comum, e a conta aguenta mais artigos.
    const quem = new Map<string, number[]>();
    trios.forEach((s, i) => s.forEach((t) => { const l = quem.get(t); if (l) l.push(i); else quem.set(t, [i]); }));
    const comuns = trios.map(() => new Uint32Array(trios.length));
    for (const l of quem.values()) for (let i = 1; i < l.length; i += 1) for (let j = 0; j < i; j += 1) comuns[l[i]!]![l[j]!]! += 1;
    const ruins: string[] = [];
    for (let i = 0; i < trios.length; i += 1) for (let j = 0; j < i; j += 1) {
      const comum = comuns[i]![j]! / Math.min(trios[i]!.size, trios[j]!.size);
      if (comum > 0.12) ruins.push(`${ARTIGOS[i]!.caminho} e ${ARTIGOS[j]!.caminho}: ${Math.round(comum * 100)}%`);
    }
    expect(ruins).toEqual([]);
  });

  it('cada um tem a paisagem dele, com a origem anotada', () => {
    const pasta = new URL('./artigos/', import.meta.url);
    const origem = readFileSync(new URL('ORIGEM.md', pasta), 'utf8');
    expect(ARTIGOS.filter((a) => !existsSync(new URL(`${a.caminho}.avif`, pasta)) || !origem.includes(`\`${a.caminho}\``)).map((a) => a.caminho)).toEqual([]);
  });

  it('norma citada tem a fonte ao lado, e toda fonte é endereço seguro', () => {
    const norma = /\b(Lei n?º? ?\d|Leis? \d|Resoluç(ão|ões)|RDC|Portaria|Decreto|Código de Ética|Instrução Normativa|LGPD|ANPD|Anvisa)\b/u;
    expect(ARTIGOS.filter((a) => norma.test(limpo(inteiro(a))) && !a.fontes?.length && !/guias\//.test(inteiro(a))).map((a) => a.caminho)).toEqual([]);
    expect(ARTIGOS.flatMap((a) => a.fontes ?? []).filter(([n, u]) => !n || !/^https:\/\/[^ ]+$/.test(u))).toEqual([]);
  });

  it('sem preço, sem travessão e sem palavra de enfeite', () => {
    const feio = /R\$|[–—]|\p{Extended_Pictographic}|\b(crucial|fundamental|essencial|otimiz\w+|potencializ\w+|jornada|robust[oa]|holístic\w+|em resumo|em suma|vale ressaltar|é importante|vale lembrar|no mundo|nos dias de hoje|descubra|eleve)\b/iu;
    expect(ARTIGOS.flatMap((a) => { const m = feio.exec(limpo(inteiro(a) + a.titulo + a.descricao)); return m ? [`${a.caminho}: ${m[0]}`] : []; })).toEqual([]);
  });
});
