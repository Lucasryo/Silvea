<script lang="ts">
  import type { Apoio } from './tipos';
  /** A quem ligar agora. Fica em toda tela da conversa, sem alarme: quem precisa acha, quem não precisa segue. */
  const { a, curto = false }: { a: Apoio; curto?: boolean } = $props();
</script>

<aside class={{ curto }} aria-label="A quem ligar agora">
  <p class="apoio">{curto ? 'Precisa conversar agora?' : a.texto}</p>
  <ul>{#each a.telefones as t (t.numero)}<li><a href="tel:{t.numero}" aria-label="Ligar para {t.nome}, {t.numero}"><span class="cresce"><b>{t.nome}</b>{#if !curto}<small>{t.texto}</small>{/if}</span><strong>{t.numero}</strong></a></li>{/each}</ul>
</aside>

<style>
  aside {
    padding: 14px 18px 4px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  /* Na água cheia, o cartão continua branco: a letra volta a ser tinta. */
  aside p.apoio {
    color: var(--tinta-2);
  }
  ul {
    margin-top: 6px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  a {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    padding: 8px 0;
    color: var(--tinta);
    text-align: left;
  }
  b,
  strong {
    font-weight: 600;
  }
  strong {
    font-size: 1.25em;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 0.86em;
    line-height: 1.35;
  }
  .curto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0 14px;
    padding: 8px 16px 4px;
  }
  .curto ul {
    display: flex;
    gap: 18px;
    margin: 0;
  }
  .curto li {
    border: 0;
  }
  .curto a {
    gap: 6px;
    min-height: 44px;
    padding: 0;
  }
  .curto strong {
    font-size: 1em;
  }
</style>
