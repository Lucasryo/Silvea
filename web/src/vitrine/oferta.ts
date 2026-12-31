/**
 * O preço e a promoção do site. Tudo vem do painel, em centavos, e nada disso está no repositório. O servidor escreve os
 * preços na página e deixa a oferta junto. Só quando ele não conseguiu, ela se pede por `GET /api/v1/oferta` e o preço entra
 * por `pede.ts`, sempre como texto. Se não chegar, a página fica com a frase que já estava no HTML.
 */
export interface Cupom { codigo: string; por_cento: number | null; valor: number | null; meses: number | null; precos: Record<string, number> }
export interface Aviso { titulo: string; texto: string | null; botao: string; ate: string | null; cupom: Cupom | null }
/** `preco` zero é plano ainda sem preço: o cartão fica com a frase. */
export interface Plano { id: string; nome: string; ate: number | null; preco: number }
export interface Oferta { planos: Plano[]; aberta: boolean; faixa: Aviso | null; entrada: Aviso | null }

/** `19900` vira `R$ 199`, e `15920` vira `R$ 159,20`. */
export const reais = (c: number): string => (c / 100).toLocaleString('pt-BR', { style: 'currency', currency: 'BRL', minimumFractionDigits: c % 100 ? 2 : 0 });
/** O desconto que vale na página inteira: o da faixa, e na falta dela o da janela. */
export const cupomDe = (o: Oferta): Cupom | null => o.faixa?.cupom ?? o.entrada?.cupom ?? null;
/** Quanto sai hoje e, com desconto, quanto era. */
export function quanto(p: Plano, c: Cupom | null): { hoje: number; cheio: number | null } | null {
  if (!p.preco) return null;
  const com = c?.precos[p.id];
  return com !== undefined && com < p.preco ? { hoje: com, cheio: p.preco } : { hoje: p.preco, cheio: null };
}
/** Por quanto tempo o desconto vale e o que vem depois: quem compra sabe disso antes. */
export const depois = (meses: number | null, cheio: number): string => (meses ? `${meses === 1 ? 'no primeiro mês' : `por ${meses} meses`}, depois ${reais(cheio)}` : '');
export const ateQuando = (dia: string): string => `até ${new Date(`${dia}T12:00:00`).toLocaleDateString('pt-BR', { day: 'numeric', month: 'long' })}`;
/** Fechou uma promoção, ela não volta. A próxima, sim. */
export const marcaDe = (a: Aviso): string => [a.titulo, a.cupom?.codigo, a.ate].join('|');
export function jaViu(onde: 'faixa' | 'entrada', a: Aviso): boolean {
  try { return localStorage.getItem(`silvea.site.${onde}`) === marcaDe(a); } catch { return false; }
}
export function lembra(onde: 'faixa' | 'entrada', a: Aviso): void {
  try { localStorage.setItem(`silvea.site.${onde}`, marcaDe(a)); } catch { /* Aparelho que não guarda: aparece de novo, e só. */ }
}

/** Uma peça da página, com o que vem de fora sempre como texto. */
export function no<K extends keyof HTMLElementTagNameMap>(tag: K, classe = '', ...dentro: (Node | string | null)[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  if (classe) el.className = classe;
  el.append(...dentro.filter((x) => x !== null));
  return el;
}
export const serve = (o: Oferta | null): Oferta | null => (Array.isArray(o?.planos) ? o : null);
/** A que veio dentro da página. */
export function daPagina(): Oferta | null {
  try { return serve(JSON.parse(document.querySelector('#oferta')?.textContent ?? 'null') as Oferta | null); } catch { return null; }
}
