import type { Campo, Hora } from '../faz/caso.svelte';
import type { Faz, Passo } from '../faz/entende';

/** O que a conversa pode fazer sem mais um toque: tudo aqui se desfaz com um. Papel assinado, dinheiro, estoque e mensagem ficam de fora. */
const NA_HORA = new Set<Faz>(['marcar', 'remarcar', 'tarefa']);
const DISSE = 'você disse agora';
/** Veio da boca de quem pediu, e não de um palpite do sistema. */
const dito = (c: Campo | undefined): boolean => Boolean(c && c.v !== null && !c.confere && (c.trecho || c.de === DISSE));
/**
 * Na hora só sem nenhuma dúvida: a pessoa, o dia e a hora têm que ter sido ditos, e nada pode estar pedindo para conferir.
 * "Da última visita" é palpite sobre quem atende: aí a pessoa confirma.
 */
export function sozinho(c: { faz: Faz; pronto: boolean; campos: Campo[]; p?: Partial<Passo> }): boolean {
  // Sobrou palavra que ninguém usou: pode ser justo o que importava.
  if (!NA_HORA.has(c.faz) || !c.pronto || c.p?.sobrou || c.campos.some((x) => x.confere)) return false;
  // Sem o dia e a hora lidos por inteiro, o lembrete espera: lembrar na hora errada é pior que um toque.
  if (c.faz === 'tarefa') return !c.campos.some((x) => x.k === 'prazo' && x.v === null);
  const acha = (k: string): Campo | undefined => c.campos.find((x) => x.k === k);
  // O dia e a hora são de quem pede: falta um, ou o que vai para a agenda não é o dito, e quem decide é a pessoa.
  const q = acha('quando'), h = q?.v as Hora | null | undefined;
  if (c.p && q?.de !== DISSE && (c.p.perto || c.p.ate || h?.dia !== c.p.dia?.v || h?.min !== c.p.hora?.v || !h)) return false;
  return dito(acha('quem')) && dito(q) && acha('prof')?.de !== 'da última visita';
}

/** O nome da conversa na lista: o primeiro pedido, curto. */
export const tituloDe = (frase: string): string => {
  const t = frase.replace(/\s+/g, ' ').trim();
  return t.length <= 60 ? t : `${t.slice(0, 57).replace(/\s\S*$/, '')}...`;
};
