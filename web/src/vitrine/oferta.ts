/**
 * O preço e a promoção do site. Tudo vem do painel por `GET /api/v1/oferta`, em centavos, e nada disso está no repositório.
 * O que chega entra sempre como texto. Se não chegar, a página fica com a frase que já estava no HTML.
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
const lido = (t: string): HTMLElement => no('span', 'so-leitor', t);
const riscado = (c: number | null): HTMLElement | null => (c ? no('s', '', lido('De '), reais(c)) : null);

export function poePrecos(o: Oferta): void {
  const cupom = cupomDe(o);
  const contas = o.planos.flatMap((p) => { const q = quanto(p, cupom); return q ? [{ id: p.id, ...q }] : []; });
  const menor = contas.reduce<(typeof contas)[number] | null>((a, b) => (a && a.hoje <= b.hoje ? a : b), null);
  for (const lugar of document.querySelectorAll<HTMLElement>('[data-preco]')) {
    const q = contas.find((x) => x.id === lugar.dataset['preco']);
    if (!q) continue;
    lugar.replaceChildren(no('p', 'valor', riscado(q.cheio), q.cheio ? lido(' por ') : null, no('b', '', reais(q.hoje)), ' por mês'), no('p', 'quando', (q.cheio && depois(cupom!.meses, q.cheio)) || 'Sem fidelidade'));
    lugar.classList.add('veio');
  }
  if (!menor) return;
  for (const lugar of document.querySelectorAll<HTMLElement>('[data-partir]')) {
    const fim = menor.cheio ? depois(cupom!.meses, menor.cheio) : '';
    lugar.replaceChildren('A partir de ', no('b', '', reais(menor.hoje)), ' por mês', ...(fim ? [no('small', '', fim)] : []));
    lugar.classList.add('veio');
  }
}

export async function pedeOferta(): Promise<Oferta | null> {
  try {
    const r = await fetch('/api/v1/oferta', { headers: { accept: 'application/json' } });
    if (!r.ok) return null;
    const o = (await r.json()) as Oferta;
    return Array.isArray(o.planos) ? o : null;
  } catch { return null; }
}
