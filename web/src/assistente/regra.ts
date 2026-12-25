import type { Campo } from '../faz/caso.svelte';
import type { Faz } from '../faz/entende';

/** O que a conversa pode fazer sem mais um toque: tudo aqui se desfaz com um. Papel assinado, dinheiro, estoque e mensagem ficam de fora. */
const NA_HORA = new Set<Faz>(['marcar', 'remarcar', 'tarefa']);
const DISSE = 'você disse agora';
/** Veio da boca de quem pediu, e não de um palpite do sistema. */
const dito = (c: Campo | undefined): boolean => Boolean(c && c.v !== null && !c.confere && (c.trecho || c.de === DISSE));
/**
 * Na hora só sem nenhuma dúvida: a pessoa, o dia e a hora têm que ter sido ditos, e nada pode estar pedindo para conferir.
 * "Da última visita" é palpite sobre quem atende: aí a pessoa confirma.
 */
export function sozinho(c: { faz: Faz; pronto: boolean; campos: Campo[]; p?: { sobrou?: string } }): boolean {
  // Sobrou palavra que ninguém usou: pode ser justo o que importava.
  if (!NA_HORA.has(c.faz) || !c.pronto || c.p?.sobrou || c.campos.some((x) => x.confere)) return false;
  if (c.faz === 'tarefa') return true;
  const acha = (k: string): Campo | undefined => c.campos.find((x) => x.k === k);
  return dito(acha('quem')) && dito(acha('quando')) && acha('prof')?.de !== 'da última visita';
}

/** O nome da conversa na lista: o primeiro pedido, curto. */
export const tituloDe = (frase: string): string => {
  const t = frase.replace(/\s+/g, ' ').trim();
  return t.length <= 60 ? t : `${t.slice(0, 57).replace(/\s\S*$/, '')}...`;
};
/** Quem prefere conferir tudo antes. Fica neste aparelho. */
const chave = (eu: string): string => `silvea:assistente:antes:${eu}`;
export function confereAntes(eu: string): boolean {
  try {
    return localStorage.getItem(chave(eu)) === 'sim';
  } catch {
    return false;
  }
}
export function guardaAntes(eu: string, v: boolean): void {
  try {
    if (v) localStorage.setItem(chave(eu), 'sim');
    else localStorage.removeItem(chave(eu));
  } catch {
    /* navegador que não guarda: vale até fechar */
  }
}
