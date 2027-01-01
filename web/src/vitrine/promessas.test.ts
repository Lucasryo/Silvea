import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { PLANOS } from '../../ferramentas/site-agora.mjs';
import { CENAS, PEDIDOS, PROFISSOES } from '../../ferramentas/site-conteudo.mjs';
import { AINDA_NAO, COMPARA, MOLDES } from '../../ferramentas/site-planos.mjs';
import { ARTIGOS } from '../../ferramentas/site-artigos.mjs';
import { EXERCICIO, SISTEMAS } from '../../ferramentas/site-sistemas.mjs';
import { dizDias, dizVezes, leItem } from '../areas/casa/regra';
import { entende as leTexto } from '../atendimento/le';
import * as quem from '../faz/contextos';
import { alcanca, entende, type Contexto } from '../faz/entende';
import { NO_AR } from '../modulos/regra';
import { entende as pergunta } from '../pergunta/entende';

/** A médica que atende sem recepção: o sistema dela é o de uma pessoa só. */
const sozinha: Contexto = { ...quem.dona, sozinho: true };
/** Quem atende por sessão e não tem exemplo próprio: fono, terapia ocupacional e podologia usam o mesmo jeito. */
const sessao: Contexto = { ...quem.psicologa, sozinho: false };
const CONTEXTOS: Record<string, Contexto> = { ...quem, sozinha, sessao, fisio: sessao };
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
    const cenas = [...CENAS, ...PROFISSOES.flatMap((p) => p.cenas), ...SISTEMAS.flatMap((s) => s.cenas)];
    expect(cenas.map((x) => confere(x.frase, x.quem)).filter(Boolean)).toEqual([]);
  });
  it('todo pedido da lista também', () => {
    expect(PEDIDOS.flatMap((g) => g.frases.map(([f]) => confere(f, g.chave))).filter(Boolean)).toEqual([]);
  });
  it('todo pedido que um artigo mostra entre aspas também', () => {
    const donos: Record<string, string> = { '': 'dona', odonto: 'dentista', psicologia: 'psicologa', fisioterapia: 'fisio' };
    const falas = ARTIGOS.flatMap((a) => [...a.aqui.matchAll(/“([^”]+)”/g)].map((m) => confere(m[1]!, donos[a.area ?? ''] ?? 'medica')));
    expect(falas.length).toBeGreaterThan(0);
    expect(falas.filter(Boolean)).toEqual([]);
  });
  it('dois pedidos numa frase viram dois cartões', () => {
    for (const x of [...CENAS, ...PROFISSOES.flatMap((p) => p.cenas), ...SISTEMAS.flatMap((s) => s.cenas)]) {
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
  it('o exercício escrito numa linha vira o que a página do fisioterapeuta diz', () => {
    const i = leItem(EXERCICIO.linha);
    expect({ nome: i.nome, quantas: i.quantas, vezes: dizVezes(i.vezes_por_dia), dias: dizDias(i.dias) }).toEqual(EXERCICIO.vira);
    expect(i.pergunta).toBe('dor');
  });
  it('todo recurso da tabela de planos existe e já funciona', () => {
    const fonte = readFileSync(new URL('../../../servidor/crates/nucleo/src/modulos.rs', import.meta.url), 'utf8');
    const estado = new Map([...fonte.matchAll(/^\s+m\("\w+", "(\w+)", "[^"]*", "[^"]*", (\w+)/gm)].map((m) => [m[1]!, m[2]!]));
    const ruins = COMPARA.flatMap(([, l]) => l).filter(([, m]) => m && m !== '#pessoas' && ['EmBreve', undefined].includes(estado.get(m)));
    expect(ruins).toEqual([]);
    // O cartão só fala do que está na tabela, e a tabela mostra todo recurso que muda de um plano para o outro.
    const naTabela = new Set(COMPARA.flatMap(([, l]) => l.map(([, m]) => m)));
    const { base, mais } = MOLDES['destaques'] as Record<'base' | 'mais', [string, string[]][]>;
    expect([...base, ...mais].flatMap(([, ms]) => ms).filter((m) => !naTabela.has(m))).toEqual([]);
    expect(PLANOS.flatMap((p) => p.fora).filter((m) => !naTabela.has(m) && !AINDA_NAO.includes(m))).toEqual([]);
  });
  it('o que muda de um plano para o outro trava de verdade', () => {
    // Recurso que ninguém confere no servidor iria em todos os planos, dissesse o site o que dissesse.
    // Só o código: a pasta de compilação, ao lado, muda enquanto o teste lê.
    const casa = fileURLToPath(new URL('../../../servidor/', import.meta.url));
    const pastas = [...readdirSync(`${casa}crates`).map((c) => `crates/${c}/src/`), 'silvea/src/'].filter((d) => existsSync(casa + d));
    const fontes = pastas.flatMap((d) => readdirSync(casa + d, { recursive: true, encoding: 'utf8' }).map((f) => d + f)).filter((f) => f.endsWith('.rs') && f !== 'crates/nucleo/src/modulos.rs').map((f) => readFileSync(casa + f, 'utf8')).join('\n');
    const ruins = PLANOS[0]!.fora.filter((m) => !NO_AR.has(m) || !fontes.includes(`"${m}"`));
    expect(ruins).toEqual([]);
  });
  it('plano maior nunca leva menos', () => {
    const [a, b, c] = PLANOS.map((p) => new Set(p.fora));
    expect([...b!].every((x) => a!.has(x)) && c!.size === 0).toBe(true);
  });
});
