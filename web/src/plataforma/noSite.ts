import type { Plano } from '../gestao/tipos';
import { lista } from '../nucleo/texto';
import type { PlanoNoSite } from '../../ferramentas/site-planos.mjs';

/** O que o site mostra é o que está aqui no painel: nada se compara com arquivo nenhum. */
type Um = Pick<Plano, 'id' | 'nome' | 'preco' | 'usuarios_ate' | 'pessoa_a_mais' | 'fora' | 'para' | 'resolve' | 'destaque' | 'no_site' | 'ordem'>;
/** Os que aparecem, na ordem em que aparecem. */
export const doSite = <T extends Pick<Plano, 'no_site' | 'ordem'>>(planos: T[]): T[] => planos.filter((p) => p.no_site).sort((a, b) => a.ordem - b.ordem);
/** Como o cartão do site lê um plano. */
export const cartaoDe = (p: Um): PlanoNoSite => ({ id: p.id, nome: p.nome, ate: p.usuarios_ate, preco: p.preco, pessoa: p.usuarios_ate === null ? null : p.pessoa_a_mais, fora: p.fora, para: p.para, resolve: p.resolve, destaque: p.destaque });
/** Quantos cartões cabem lado a lado. O servidor confere o mesmo número. */
export const CABEM = 4;

/** `5511987654321` vira `(11) 98765-4321`. */
export const telefone = (n: string): string => n.replace(/^55(\d\d)(\d{4,5})(\d{4})$/, '($1) $2-$3');

/** O que atrapalha quem compra, dito antes que alguém reclame. `h` leva aonde se acerta. */
export interface Aviso { t: string; h?: string }
export function avisosDoSite(planos: Um[], parados: { id: string; nome: string }[], nome: (id: string) => string): Aviso[] {
  const l = doSite(planos);
  const muitos = (ids: string[]): string => lista(ids.length > 4 ? [...ids.slice(0, 3).map(nome), `mais ${ids.length - 3}`] : ids.map(nome));
  const sem = l.filter((p) => p.preco <= 0).map((p) => p.nome);
  const v: Aviso[] = [];
  if (sem.length) v.push({ t: `${sem.length > 1 ? 'Os planos' : 'O plano'} ${lista(sem)} ${sem.length > 1 ? 'estão' : 'está'} no site sem preço, e ninguém consegue assinar.`, h: 'planos' });
  l.forEach((p, i) => {
    const antes = l[i - 1];
    if (!antes) return;
    const menos = p.fora.filter((m) => !antes.fora.includes(m));
    if (menos.length) v.push({ t: `O ${p.nome} não leva ${muitos(menos)}, e o ${antes.nome}, que vem antes, leva.` });
    if (p.usuarios_ate !== null && (antes.usuarios_ate === null || p.usuarios_ate < antes.usuarios_ate)) v.push({ t: `No ${p.nome} cabe menos gente do que no ${antes.nome}, que vem antes.` });
  });
  const anunciados = parados.filter((r) => l.some((p) => !p.fora.includes(r.id)));
  if (anunciados.length) v.push({ t: `${lista(anunciados.map((r) => r.nome))} ${anunciados.length > 1 ? 'estão parados' : 'está parado'} em todas as clínicas, e o site diz que vem no plano.`, h: 'recursos' });
  return v;
}
