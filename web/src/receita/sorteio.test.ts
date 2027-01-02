import { beforeAll, describe, expect, it } from 'vitest';
import { leRemedios, prontos } from '../atendimento/le';
import { sobrou } from './cobre';
import { palavras } from './corta';
import { monta, type Montado } from './sorteio';

const MIL = Number(process.env.SORTEIOS ?? 20_000);
const so = (t: string): string[] => palavras(t).map((x) => x.t);
/** O que está errado neste texto. Vazio: cada pedaço foi para o lugar dele, ou virou pergunta. */
function julga(m: Montado): { erros: string[]; perguntou: boolean } {
  const l = leRemedios(m.texto), erros: string[] = [], visto = l.naoLi.map((x) => so(x.trecho)), fora = l.fora.map((x) => so(x.trecho));
  for (const c of m.itens) {
    const nome = so(c.nome)[0]!, preso = m.presos.includes(c.nome.split(' ')[0]!), x = l.itens.find((y) => so(y.nome).includes(nome)), certo = so(`${c.nome} ${c.como}`);
    if (x && preso) { erros.push(`não perguntou ${nome}`); continue; }
    if (!x) { if (!visto.some((v) => v.includes(nome))) erros.push(`sumiu ${c.nome}`); continue; }
    const papel = so(`${x.nome} ${x.como}`), conta = (v: string[], w: string): number => v.filter((y) => y === w).length;
    const falta = certo.filter((w) => conta(papel, w) < conta(certo, w)), sobra = papel.filter((w) => !certo.includes(w) && !/^(?:e|mais|ou)$/.test(w));
    if (falta.length || sobra.length) erros.push(`${c.nome}: falta "${falta.join(' ')}", sobra "${sobra.join(' ')}"`);
  }
  for (const f of m.fora) {
    if (l.itens.some((y) => so(y.nome).includes(f.toLowerCase()))) erros.push(`entrou ${f}`);
    else if (![...visto, ...fora].some((v) => v.includes(f.toLowerCase()))) erros.push(`calou ${f}`);
  }
  for (const n of m.vistos) if (![...visto, ...fora].some((v) => v.includes(n))) erros.push(`calou ${n}`);
  const resto = sobrou(m.texto, { itens: l.itens, vistos: [...l.fora, ...l.naoLi].map((x) => x.trecho) });
  if (resto.length) erros.push(`sobrou ${resto.map((x) => x.trecho).join(' | ')}`);
  return { erros, perguntou: l.naoLi.length > 0 };
}
describe('textos por sorteio', () => {
  beforeAll(() => prontos());
  it(`${MIL} textos: nada errado, nada calado, e pouca pergunta`, () => {
    const ruins: string[] = [];
    let perguntas = 0, comuns = 0, mal = 0;
    for (let k = 0; k < MIL; k++) {
      const m = monta(k), j = julga(m);
      if (j.erros.length && ++mal && ruins.length < 12) ruins.push(`${k}: ${JSON.stringify(m.texto)}\n   ${j.erros.join('\n   ')}`);
      if (!m.duas && !m.presos.length) { comuns++; if (j.perguntou) perguntas++; }
    }
    if (process.env.VE) console.error(`mal ${mal} de ${MIL}; pergunta ${perguntas} de ${comuns}`);
    expect(ruins.join('\n')).toBe('');
    expect(perguntas / comuns).toBeLessThan(0.1);
  }, 120_000);
});
