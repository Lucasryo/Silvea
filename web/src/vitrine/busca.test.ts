import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { GUIAS, RECEITA_SEM_NUMERO } from '../../ferramentas/site-guias.mjs';
import { ARTIGOS } from '../../ferramentas/site-artigos.mjs';
import { DESVIOS } from '../../ferramentas/site-desvios.mjs';
import { PROFISSOES } from '../../ferramentas/site-conteudo.mjs';
import { SISTEMAS } from '../../ferramentas/site-sistemas.mjs';
import { paginas, paraRobos } from '../../ferramentas/site.mjs';

const TODAS = paginas();
const PUBLICAS = TODAS.filter(([c]) => c !== 'nao-achei');
const acha = (html: string, r: RegExp): string[] => [...html.matchAll(r)].map((m) => m[1]!);
const limpo = (t: string): string => t.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
const repetido = (l: string[]): string[] => l.filter((x, i) => l.indexOf(x) !== i);

describe('o que a busca e a IA leem no site', () => {
  it('cada página tem um título, uma descrição e uma manchete, e nenhuma repete a outra', () => {
    const cabeca = PUBLICAS.map(([c, h]) => ({ c, t: acha(h, /<title>(.*?)<\/title>/g), d: acha(h, /name="description" content="(.*?)"/g), h1: acha(h, /<h1[^>]*>([\s\S]*?)<\/h1>/g) }));
    expect(cabeca.filter((x) => x.t.length !== 1 || x.d.length !== 1 || x.h1.length !== 1)).toEqual([]);
    // Passou disto, a busca corta no meio.
    expect(cabeca.filter((x) => x.t[0]!.length > 62 || x.d[0]!.length > 165 || x.d[0]!.length < 110).map((x) => x.c)).toEqual([]);
    for (const k of ['t', 'd', 'h1'] as const) expect(repetido(cabeca.map((x) => limpo(x[k][0]!)))).toEqual([]);
  });

  it('guia que mudou sozinho diz o dia novo na página, no dado da busca e no mapa', () => {
    const revistos = [...GUIAS, ...ARTIGOS].filter((g) => g.revisto);
    expect(revistos.length).toBeGreaterThan(0);
    const mapa = paraRobos()['sitemap.xml']!;
    for (const g of revistos) {
      const html = TODAS.find(([c]) => c === `guias/${g.caminho}`)![1];
      expect(mapa).toContain(`/guias/${g.caminho}/</loc><lastmod>${g.revisto}</lastmod>`);
      expect(html).toContain(`<time datetime="${g.revisto}">`);
      expect(acha(html, /"dateModified":"(.*?)"/g).filter((d) => d !== g.revisto)).toEqual([]);
    }
  });

  it('todo endereço de dentro existe, e nenhum fala da pasta em que a página é escrita', () => {
    const existe = new Set(['/', '/abrir/', '/abrir/?achar', '#', ...PUBLICAS.map(([c]) => (c ? `/${c}/` : '/'))]);
    const partes = new Map(PUBLICAS.map(([c, h]) => [c ? `/${c}/` : '/', new Set(acha(h, /\sid="([^"]+)"/g))]));
    const ruins = TODAS.flatMap(([c, h]) => {
      const ids = new Set(acha(h, /\sid="([^"]+)"/g));
      return acha(h, /<a [^>]*href="([^"]+)"/g).filter((a) => {
        if (a.startsWith('https://')) return false;
        const [onde, parte] = a.split('#');
        return a.startsWith('#') ? parte && !ids.has(parte) : !existe.has(onde!) || (parte && !(partes.get(onde!) ?? new Set()).has(parte));
      }).map((a) => `${c}: ${a}`);
    });
    expect(ruins).toEqual([]);
  });

  it('o endereço antigo de cada profissão leva a uma página que existe', () => {
    const fonte = readFileSync(new URL('../../../servidor/silvea/src/site.rs', import.meta.url), 'utf8');
    const pares = [.../PROFISSOES_DE_ANTES[^;]*;[^;]*;/.exec(fonte)![0].matchAll(/\("([\w-]+)", "([\w-]+)"\)/g)].map((m) => [m[1]!, m[2]!] as const);
    expect(pares.map(([, novo]) => novo).sort()).toEqual(PROFISSOES.map((p) => p.caminho).sort());
    expect(pares.filter(([velho]) => PUBLICAS.some(([c]) => c === velho))).toEqual([]);
  });

  it('a pergunta repetida leva, de uma vez, a uma página que existe', () => {
    const tem = new Set(PUBLICAS.map(([c]) => c));
    expect(DESVIOS.filter(([de, para]) => tem.has(`guias/${de}`) || !tem.has(`guias/${para}`))).toEqual([]);
    expect(repetido(DESVIOS.map(([de]) => de))).toEqual([]);
    expect(paraRobos()['desvios.txt']!.trim().split('\n')).toHaveLength(DESVIOS.length);
  });

  it('o endereço oficial é o da própria página, e o mapa tem todas e só elas', () => {
    for (const [c, h] of PUBLICAS) expect(acha(h, /rel="canonical" href="(.*?)"/g)).toEqual([`https://silvea.invalid/${c && `${c}/`}`]);
    const mapa = acha(paraRobos()['sitemap.xml']!, /<loc>(.*?)<\/loc>/g);
    expect(mapa).toEqual(PUBLICAS.map(([c]) => `https://silvea.invalid/${c && `${c}/`}`));
    const [, nada] = TODAS.find(([c]) => c === 'nao-achei')!;
    expect(nada).toContain('content="noindex"');
    expect(nada).not.toContain('canonical');
  });

  it('os dados da busca se leem, e o que eles dizem está escrito na página', () => {
    for (const [c, h] of PUBLICAS) {
      const [bruto] = acha(h, /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g);
      const grafo = (JSON.parse(bruto!) as { '@graph': Record<string, unknown>[] })['@graph'];
      const ids = new Set(grafo.map((g) => g['@id']));
      expect(repetido(grafo.map((g) => String(g['@type']))), c).toEqual([]);
      const pagina = grafo.find((g) => g['@type'] === 'WebPage')!;
      if (pagina['breadcrumb']) expect(ids.has((pagina['breadcrumb'] as { '@id': string })['@id'])).toBe(true);
      const texto = limpo(h.replace(/<script[\s\S]*?<\/script>/g, '')).replace(/&quot;/g, '"').replace(/&amp;/g, '&');
      const faq = grafo.find((g) => g['@type'] === 'FAQPage') as { mainEntity: { name: string; acceptedAnswer: { text: string } }[] } | undefined;
      for (const q of faq?.mainEntity ?? []) expect(texto.includes(q.name) && texto.includes(q.acceptedAnswer.text), `${c}: ${q.name}`).toBe(true);
    }
  });

  it('o link mandado numa conversa mostra um cartão que existe, no tamanho que ele diz e leve para o celular', () => {
    const cartoes = new Map(PUBLICAS.map(([c, h]) => [c, acha(h, /og:image" content="https:\/\/silvea\.invalid(.*?)"/g)]));
    for (const [c, l] of cartoes) expect(l, c).toHaveLength(1);
    expect(PROFISSOES.map((p) => cartoes.get(p.caminho)![0])).toEqual(PROFISSOES.map((p) => `/compartilhar/${p.id}.jpg`));
    for (const f of new Set([...cartoes.values()].flat())) {
      const b = readFileSync(new URL(`../../public${f}`, import.meta.url));
      const i = b.findIndex((x, k) => x === 0xff && [0xc0, 0xc2].includes(b[k + 1]!));
      expect([b.readUInt16BE(i + 7), b.readUInt16BE(i + 5), b.length < 100 * 1024], f).toEqual([1200, 630, true]);
    }
  });

  it('a mesma pergunta não é marcada em duas páginas', () => {
    const marcadas = PUBLICAS.flatMap(([, h]) => acha(h, /"@type":"Question","name":"(.*?)"/g));
    // As duas profissões que rastreiam material fazem a mesma pergunta, com respostas diferentes.
    expect(repetido(marcadas).filter((q) => !/esterilizado/.test(q))).toEqual([]);
  });

  // O aviso do Pix na demonstração e a garantia ao lado do botão são os mesmos de propósito.
  it('as páginas de sistema não repetem frase entre si nem com as de profissão', () => {
    const corpo = (h: string): string[] => limpo(/<main[\s\S]*?<\/main>/.exec(h)![0].replace(/<section class="(fim|guias|quem outras)"[\s\S]*?<\/section>/g, '').replace(/<(\/)?(p|h1|h2|h3|li|td|th)\b[^>]*>/g, ' | '))
      .split('|').map((x) => x.trim()).filter((x) => x.split(' ').length > 7 && !x.startsWith('Do plano Clínica para cima, com o banco ligado') && !x.endsWith('dias para pedir tudo de volta.'));
    const ditas = new Map<string, string>();
    for (const [c, h] of PUBLICAS.filter(([c]) => SISTEMAS.some((s) => s.caminho === c))) {
      for (const f of new Set(corpo(h))) {
        expect(ditas.get(f), `${c}: ${f}`).toBeUndefined();
        ditas.set(f, c);
      }
    }
    const outras = PUBLICAS.filter(([c]) => PROFISSOES.some((p) => p.caminho === c) || c === '').flatMap(([, h]) => corpo(h));
    expect(outras.filter((f) => ditas.has(f))).toEqual([]);
  });

  it('o guia responde na primeira frase, do tamanho que se lê em voz alta', () => {
    for (const g of GUIAS) {
      const n = g.curta.split(/\s+/).length;
      expect(n >= 40 && n <= 65, `${g.caminho}: ${n} palavras`).toBe(true);
      expect(g.titulo.endsWith('?'), g.caminho).toBe(true);
      expect(g.partes.length, g.caminho).toBeGreaterThan(2);
    }
  });

  it('cada guia tem a foto do assunto dele, que não se repete', () => {
    const pasta = new URL('./guias/', import.meta.url);
    const origem = readFileSync(new URL('ORIGEM.md', pasta), 'utf8');
    const fotos = GUIAS.map((g) => {
      expect(g.retrato, g.caminho).toBeTruthy();
      expect(origem, g.caminho).toContain(`\`${g.caminho}\``);
      for (const corte of ['capa-900', 'capa-1600']) readFileSync(new URL(`${g.caminho}-${corte}.avif`, pasta));
      return readFileSync(new URL(`${g.caminho}-cartao-900.avif`, pasta)).toString('base64');
    });
    expect(new Set(fotos).size).toBe(GUIAS.length);
  });

  it('prazo citado no guia é o mesmo que o sistema usa', () => {
    const fonte = readFileSync(new URL('../../../servidor/crates/nucleo/src/prazos.rs', import.meta.url), 'utf8');
    const [, a, m, d] = /RECEITA_SEM_NUMERO: Date = date!\((\d+) - (\d+) - (\d+)\)/.exec(fonte)!;
    expect(`${a}-${m}-${d}`).toBe(RECEITA_SEM_NUMERO);
    const texto = JSON.stringify(GUIAS.find((g) => g.caminho === 'receita-digital'));
    expect(texto).toContain('3 de março de 2027');
  });

  it('fonte é endereço seguro, e texto não tem travessão', () => {
    expect(GUIAS.flatMap((g) => g.fontes).filter(([, u]) => !u.startsWith('https://'))).toEqual([]);
    expect(TODAS.filter(([, h]) => /[–—]/.test(h)).map(([c]) => c)).toEqual([]);
  });
});
