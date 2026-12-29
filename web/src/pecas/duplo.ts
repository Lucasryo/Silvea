/**
 * Quem dá clique duplo por costume abre a janela no primeiro e acerta o que nasceu embaixo do mouse no segundo: o fundo,
 * que fecha tudo, ou um botão que a pessoa nem leu, como o de confirmar a falta. Aqui o segundo toque só vale se cair na
 * mesma coisa que o primeiro. Um ouvinte para todas as janelas: nenhuma precisa se lembrar disto.
 */
export interface Toque { em: number; x: number; y: number; alvo: unknown }
const RAPIDO = 450, PERTO = 12;
/** O segundo de um clique duplo, em cima de outra coisa. */
export const escorregou = (antes: Toque | null, t: Toque): boolean =>
  Boolean(antes && t.em - antes.em < RAPIDO && Math.hypot(t.x - antes.x, t.y - antes.y) <= PERTO && t.alvo !== antes.alvo);

let ligado = false;
export function semDuplo(): void {
  if (ligado || typeof document === 'undefined') return;
  ligado = true;
  let antes: Toque | null = null, engole = false;
  document.addEventListener('pointerdown', (e) => {
    const x = e.target as Element;
    const t = { em: e.timeStamp, x: e.clientX, y: e.clientY, alvo: x.closest('button, a, input, textarea, select, label, summary, [role="button"]') ?? x };
    // Fora de janela nada abriu por cima: a página segue como sempre.
    engole = escorregou(antes, t) && Boolean(x.closest('dialog'));
    if (engole) e.stopPropagation();
    // O terceiro toque se compara com o primeiro: quem insiste com raiva também não confirma sem ler.
    else antes = t;
  }, true);
  document.addEventListener('click', (e) => {
    // Enter e barra de espaço chegam como clique sem dedo: esses valem sempre.
    if (!engole || !e.detail) return;
    engole = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);
}
