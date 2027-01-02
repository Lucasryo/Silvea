import { semAcento } from '../nucleo/texto';
import { feminina, unidades } from './palavras';

/** O aviso fala da posição na lista que subiu, não na de agora: aqui ele ganha a chave do item. O `geral` é da pessoa, sem item, e a chave fica vazia. */
export const ligaAvisos = <A extends { item: number; geral?: boolean }>(l: A[], chaves: string[]): (A & { chave: string })[] =>
  l.flatMap((a) => (a.geral ? [{ ...a, chave: '' }] : chaves[a.item] ? [{ ...a, chave: chaves[a.item]! }] : []));
/** Saiu o item, sai o aviso dele. O que é da pessoa fica até o servidor dizer outra coisa. */
export const aindaValem = <A extends { chave: string; geral?: boolean }>(l: A[], chaves: string[]): A[] => l.filter((a) => a.geral || chaves.includes(a.chave));

/** O nome do aviso, pelo que ele é. Serve à linha do remédio e à janela de assinar. */
export function tituloDe(a: { id: string; tipo?: string; geral?: boolean | undefined; trava?: boolean }, nome = ''): string {
  const q = a.id.split(':')[0];
  if (q === 'nao_conheco') return 'Não conheço esta alergia: confira você';
  if (q === 'nao_comparo') return 'Não conheço este remédio: confira você';
  if (q === 'dose') return a.trava ? 'Este ritmo não parece possível' : 'É isso mesmo?';
  if (q === 'nao_bate') return 'A observação diz uma coisa, e a frase diz outra';
  if (q === 'semanal') return 'Este remédio não é de todo dia';
  if (q === 'total') return 'A conta não fecha';
  if (q === 'forca') return 'Confira a força';
  if (q === 'potassio') return 'Potássio rápido demais';
  if (q === 'maximo') return a.id.endsWith(':sem_limite') ? 'Sem limite conferido' : a.id.endsWith(':ampolas') ? 'Quanto vem na ampola?' : 'Dose acima da bula';
  if (q === 'dois_no_nome') return 'São dois remédios?';
  if (q === 'nome') return 'Confira o nome';
  if (q === 'dentro') return 'Tem outro remédio no texto?';
  if (q === 'citado') return 'Está no texto e não na receita';
  if (a.geral) return 'Falta registrar uma alergia';
  return nome || ({ alergia: 'Alergia registrada', especie: 'Cuidado com a espécie', repetido: 'Já em uso' }[a.tipo ?? ''] ?? 'Confira');
}
/** Por que manter o remédio, em palavras: a mesma letra repetida não é motivo. O que falta, ou vazio quando serve. */
export function faltaNoMotivo(t = ''): string {
  const l = semAcento(t).match(/[\p{L}\p{N}]/gu) ?? [];
  if (l.length < 10) return 'Escreva ao menos 10 letras. Fica registrado na folha.';
  return new Set(l).size < 4 || /([\p{L}\p{N}])\1{3}/u.test(semAcento(t)) ? 'Escreva o motivo com palavras. Fica registrado na folha.' : '';
}
interface Contas { dose: number | null; vezes: number | null; quantidade: number | null; unidade: string }
/**
 * Dose ou ritmo improvável não passa num toque: a pessoa digita de novo o número que está na receita. Sem número para
 * perguntar, volta vazio, e fica a ciência de sempre.
 */
export function digita(a: { id: string; texto: string; trava: boolean }, i: Contas | undefined): { pergunta: string; certo: number }[] {
  if (a.trava || !i || !a.id.startsWith('dose:')) return [];
  const un = unidades(i.unidade || 'unidade', 2), quantos = `Quant${feminina(un) ? 'as' : 'os'} ${un}`;
  const l = [/ por vez\b/.test(a.texto) && { pergunta: `${quantos} por vez?`, certo: i.dose }, / vezes por dia\b/.test(a.texto) && { pergunta: 'Quantas vezes por dia?', certo: i.vezes }, / para \d+ dias\b/.test(a.texto) && { pergunta: `${quantos} no total?`, certo: i.quantidade }];
  const achou = l.filter((x) => x !== false), serve = achou.length ? achou : [i.vezes ? { pergunta: 'Quantas vezes por dia?', certo: i.vezes } : { pergunta: `${quantos} por vez?`, certo: i.dose }];
  return serve.flatMap((x) => (x.certo ? [{ pergunta: x.pergunta, certo: x.certo }] : []));
}
/** O que o servidor leu como dois remédios num nome só, para separar num toque. */
export function doisDitos(texto: string): { um: string; outro: string } | null {
  const m = /há dois remédios no nome, (.+?) e (.+?)\. (?:Ponha|Se não é)/.exec(texto);
  return m ? { um: m[1]!, outro: m[2]! } : null;
}
/** Aviso que trava e não é de alergia fala do que se escreveu: a saída é reescrever, não trocar o remédio. */
export const seReescreve = (a: { id: string; trava: boolean }): boolean => a.trava && /^(?:dose|semanal|potassio|maximo):/.test(a.id);
/** O que a pessoa diz ao marcar que viu. */
export const cienciaDe = (a: { id: string; geral?: boolean | undefined }): string => (a.id.startsWith('dentro:') ? 'Conferi: fica no texto' : a.id.startsWith('citado:') ? 'Conferi: fica fora da receita' : a.id.startsWith('dois_no_nome:') ? 'É um produto só' : /^(?:nao_bate|total|forca):/.test(a.id) ? 'Conferi: sai como está' : /^(?:nao_|nome:)/.test(a.id) ? 'Já conferi' : a.id.startsWith('dose:') ? 'É isso mesmo' : a.geral ? 'Vi e quero assinar assim' : 'Vi e quero manter');
