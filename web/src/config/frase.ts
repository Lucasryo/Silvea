import { naFala, pal } from '../areas/palavras.svelte';
import type { PecaQuando, Regras } from '../gestao/tipos';
import { hora } from '../nucleo/tempo';

const tempo = (m: number): string => {
  const h = Math.floor(m / 60), r = m % 60;
  return [h && `${h} ${h === 1 ? 'hora' : 'horas'}`, r && `${r} minutos`].filter(Boolean).join(' e ');
};
/** O número do gatilho escrito como a frase do servidor escreve. */
export function dizLimite(id: string, n: number): string {
  if (id === 'falta') return `${n} vezes`;
  if (id === 'desc') return `${n}%`;
  if (id === 'noite') return hora(n);
  if (id === 'sresp') return `${n} horas`;
  return tempo(n);
}
/** O texto do gatilho com o número escolhido no lugar do inicial. */
export const comLimite = (q: PecaQuando, n: number | null): string => (q.faixa && n !== null ? q.texto.replace(dizLimite(q.id, q.faixa.inicial), dizLimite(q.id, n)) : q.texto);
export const AREAS: { v: string; t: string }[] = [{ v: 'agenda', t: 'Agenda' }, { v: 'atend', t: 'Atendimento' }, { v: 'receita', t: 'Receita' }, { v: 'fin', t: 'Dinheiro' }, { v: 'com', t: 'Mensagens' }, { v: 'acesso', t: 'Acesso' }];
/** As regras com as palavras da profissão. Quem não receita remédio não escolhe regra de receita, mas vê a que já existe. */
export function faladas(v: Regras): Regras {
  const usa = new Set(v.itens.map((r) => r.quando));
  return {
    ...v,
    itens: v.itens.map((r) => ({ ...r, frase: naFala(r.frase) })),
    fixas: v.fixas.map((f) => ({ ...f, frase: naFala(f.frase), porque: naFala(f.porque, 'dono') })),
    pecas: {
      quando: v.pecas.quando.filter((x) => pal.receita || x.area !== 'receita' || usa.has(x.id)).map((x) => ({ ...x, texto: naFala(x.texto) })),
      acoes: v.pecas.acoes.map((x) => ({ ...x, texto: naFala(x.texto), fez: naFala(x.fez) })),
      exceto: v.pecas.exceto.map((x) => ({ ...x, texto: naFala(x.texto), sim: naFala(x.sim) })),
    },
  };
}
