import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { paginas } from '../../ferramentas/site.mjs';

const TODAS = paginas();
const le = <T>(nome: string): T => JSON.parse(readFileSync(new URL(`./${nome}.json`, import.meta.url), 'utf8')) as T;
interface Papel { versao: string; partes: [string, string][] }

describe('o que se promete a quem compra', () => {
  it('nenhuma página fala em teste grátis, e o preço de plano não está escrito em lugar nenhum', () => {
    const texto = TODAS.map(([c, h]) => [c, h.replace(/<script[\s\S]*?<\/script>/g, '').replace(/<[^>]+>/g, ' ')] as const);
    expect(texto.filter(([, t]) => /14 dias|dias de teste|teste gr[áa]tis|[Tt]estar? (por )?\d+ dias/.test(t)).map(([c]) => c)).toEqual([]);
    // Só a conta do horário vazio, que é da consulta de quem lê, tem valor em reais ao lado do que se assina.
    const planos = TODAS.find(([c]) => c === 'planos')![1];
    expect(planos).not.toMatch(/R\$/);
    for (const id of ['essencial', 'clinica', 'rede']) expect(planos).toContain(`data-preco="${id}"`);
  });

  it('a garantia do site é a dos termos, e as duas páginas estão no pé de todas', () => {
    const { partes } = le<Papel>('termos');
    expect(partes.find(([t]) => t === 'Garantia de 7 dias')?.[1]).toContain('devolvemos tudo o que você pagou');
    for (const [c, h] of TODAS) expect(h.includes('href="/termos/"') && h.includes('href="/privacidade/"'), c).toBe(true);
    for (const c of ['', 'planos']) expect(TODAS.find(([x]) => x === c)![1]).toContain('/termos/#garantia-de-7-dias');
  });

  it('termos e privacidade têm a forma que o servidor lê', () => {
    for (const nome of ['termos', 'privacidade']) {
      const { versao, partes } = le<Papel>(nome);
      expect(versao).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      expect(partes.length).toBeGreaterThan(10);
      for (const p of partes) { expect(p).toHaveLength(2); expect(p.join('')).not.toMatch(/[<>–—]|\p{Extended_Pictographic}/u); }
      expect(new Set(partes.map(([t]) => t)).size).toBe(partes.length);
    }
  });

  it('dado da empresa que falta não vira linha vazia', () => {
    const empresa = le<Record<string, string | null>>('empresa');
    for (const c of ['termos', 'privacidade']) {
      const h = TODAS.find(([x]) => x === c)![1];
      expect(h).not.toMatch(/null|undefined|CNPJ\s*[.,<]/);
      for (const v of Object.values(empresa)) if (v) expect(h).toContain(v);
    }
  });
});
