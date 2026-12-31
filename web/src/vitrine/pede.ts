import { cupomDe, depois, no, quanto, reais, serve, type Oferta } from './oferta';

/** O caminho de quem recebeu a página sem o preço: pede a oferta e põe no lugar. Só se baixa nessa hora. */
export async function pedeOferta(): Promise<Oferta | null> {
  try {
    const r = await fetch('/api/v1/oferta', { headers: { accept: 'application/json' } });
    if (!r.ok) return null;
    return serve((await r.json()) as Oferta);
  } catch { return null; }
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
