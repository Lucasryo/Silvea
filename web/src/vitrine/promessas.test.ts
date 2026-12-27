import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CENAS, COMPARA, PEDIDOS, PROFISSOES, SEM_NO_PLANO } from '../../ferramentas/site-conteudo.mjs';
import { entende as leTexto } from '../atendimento/evolucao';
import * as quem from '../faz/contextos';
import { alcanca, entende, type Contexto } from '../faz/entende';
import { entende as pergunta } from '../pergunta/entende';

/** Quem atende por sessão e não tem exemplo próprio: fono, terapia ocupacional e podologia usam o mesmo jeito. */
const sessao: Contexto = { ...quem.psicologa, sozinho: false };
const CONTEXTOS: Record<string, Contexto> = { ...quem, sessao, fisio: sessao };
const HOJE = '2026-12-21';

/** O site só mostra pedido que o Assistente entende inteiro, feito por quem pode pedir. */
function confere(frase: string, chave: string): string | null {
  const c = CONTEXTOS[chave];
  if (!c) return `${chave}: ninguém com este nome`;
  const f = frase.replace(/[[\]]/g, '');
  const { passos } = entende(f, c);
  if (!passos.length) return pergunta(f, HOJE) ? null : `${chave}: não entendeu "${f}"`;
  const ruim = passos.find((p) => p.sobrou || p.vira || !alcanca(p, c));
  return ruim ? `${chave}: "${f}" sobrou "${ruim.sobrou ?? ruim.vira ?? 'sem acesso'}"` : null;
}

describe('o que o site promete', () => {
  it('todo pedido de demonstração é entendido por quem o faz', () => {
    const cenas = [...CENAS, ...PROFISSOES.flatMap((p) => p.cenas)];
    expect(cenas.map((x) => confere(x.frase, x.quem)).filter(Boolean)).toEqual([]);
  });
  it('todo pedido da lista também', () => {
    expect(PEDIDOS.flatMap((g) => g.frases.map(([f]) => confere(f, g.chave))).filter(Boolean)).toEqual([]);
  });
  it('dois pedidos numa frase viram dois cartões', () => {
    for (const x of [...CENAS, ...PROFISSOES.flatMap((p) => p.cenas)]) {
      const { passos } = entende(x.frase.replace(/[[\]]/g, ''), CONTEXTOS[x.quem]!);
      if (passos.length) expect(x.resp.length, x.frase).toBe(passos.length);
    }
  });
  it('o texto da consulta de cada profissão liga nas partes que o site sublinha, e em mais nada', () => {
    for (const p of PROFISSOES) {
      const t = p.casa.texto.replace(/[[\]]/g, '');
      const riscado = [...p.casa.texto.matchAll(/\[([^\]]+)\]/g)].map((m) => m[1]!);
      const achou = leTexto(t);
      expect(achou.length, p.id).toBe(riscado.length);
      achou.forEach((a, i) => expect(riscado[i]!.toLowerCase(), p.id).toContain(t.slice(a.de, a.ate).toLowerCase()));
    }
  });
  it('todo recurso da tabela de planos existe e já funciona', () => {
    const fonte = readFileSync(new URL('../../../servidor/crates/nucleo/src/modulos.rs', import.meta.url), 'utf8');
    const estado = new Map([...fonte.matchAll(/^\s+m\("\w+", "(\w+)", "[^"]*", "[^"]*", (\w+)/gm)].map((m) => [m[1]!, m[2]!]));
    const ruins = COMPARA.flatMap(([, l]) => l).filter(([, m]) => m && ['EmBreve', undefined].includes(estado.get(m)));
    expect(ruins).toEqual([]);
  });
  it('plano maior nunca leva menos', () => {
    const [a, b, c] = SEM_NO_PLANO.map((x) => new Set(x));
    expect([...b!].every((x) => a!.has(x)) && c!.size === 0).toBe(true);
  });
});
