<script lang="ts">
  import funnel from '../fontes/funnel.woff2?url';
  import { cartao, type PlanoNoSite } from '../../ferramentas/site-planos.mjs';
  import estilo from '../vitrine/vitrine.css?inline';

  /** Os cartões de plano como saem no site: o mesmo desenho, o mesmo estilo e as mesmas contas, dentro de uma casca que não deixa o estilo do site mexer no painel. `so` mostra um só, já comparado com o vizinho. */
  const { planos, so }: { planos: PlanoNoSite[]; so?: string } = $props();
  const html = $derived(planos.map((p, i) => (so === undefined || so === p.id ? cartao(p, planos[i - 1], null) : '')).join(''));
  const folha = new CSSStyleSheet();
  // As letras se pedem por fora: dentro da casca o navegador não as busca.
  folha.replaceSync(`${estilo.replace(/@font-face\s*\{[^}]*\}/g, '').replaceAll(':root', ':host')}
    :host { display: block; color: var(--texto); font: 400 17px/1.6 Inter, system-ui, sans-serif; -webkit-font-smoothing: antialiased; }
    .planos { zoom: 0.78; grid-auto-flow: row; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); }
    .planos > li:only-child { max-width: none; }
    .planos > li > p:nth-of-type(2), .preco { min-height: 0; }
    .preco { margin-top: 14px; }
    .planos > li { background: #fff; overflow-wrap: anywhere; }
    .preco .sem { animation: none; }`);
  $effect(() => {
    if (!document.fonts.check('20px Funnel') || ![...document.fonts].some((f) => f.family === 'Funnel')) void new FontFace('Funnel', `url(${funnel})`, { weight: '300 800' }).load().then((f) => document.fonts.add(f), () => undefined);
  });
</script>

<!-- É figura, e não caminho: nada aqui se toca nem se lê em voz alta. Os mesmos dados estão na lista ao lado. -->
<div class="tela" inert aria-hidden="true" {@attach (n) => {
  const s = n.shadowRoot ?? n.attachShadow({ mode: 'open' });
  s.adoptedStyleSheets = [folha];
  // O molde cuida dos sinais do que a pessoa escreve, e o que se lê assim nunca roda.
  $effect(() => s.replaceChildren(...new DOMParser().parseFromString(`<ul class="planos">${html}</ul>`, 'text/html').body.childNodes));
}}></div>

<style>
  /* O site é claro sempre, e a figura dele também. */
  .tela {
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
  }
</style>
