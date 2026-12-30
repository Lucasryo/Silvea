<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { dizSenha, type SenhaDividida } from './senhas';

  /** Sinal para uma conversa, nunca prova: nada é bloqueado, e a tela não sabe de quem é o acesso. */
  const f = new Fonte<{ itens: SenhaDividida[] }>(() => '/plataforma/senhas-divididas');
  onMount(() => void f.olha());
</script>

<section>
  <h2>Senha dividida</h2>
  <Espera {f} n={2} />
  {#if f.v?.itens.length}
    <p class="apoio">É sinal, não prova. Pode ser gente dividindo a senha, ou alguém que deixou a tela aberta numa sala e foi para outra. Vale uma conversa.</p>
    <ul>{#each f.v.itens as s (s.id)}<li><a href="#clinicas/{s.id}"><b>{s.nome}</b><span>{dizSenha(s)}</span></a></li>{/each}</ul>
  {:else if f.v}<p class="apoio">Nada apareceu nos últimos 30 dias. Aqui entra a clínica em que o mesmo acesso ficou em dois computadores ao mesmo tempo, em pelo menos três dias.</p>{/if}
</section>

<style>
  h2 {
    font-size: 17px;
    letter-spacing: -0.015em;
  }
  .apoio {
    max-width: 76ch;
    margin-top: 4px;
  }
  ul {
    margin-top: 10px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  a {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 14px;
    min-height: 44px;
    padding: 9px 14px;
    color: inherit;
  }
  a:hover {
    background: var(--nevoa);
  }
  a:focus-visible {
    outline-offset: -2px;
  }
  span {
    color: var(--tinta-2);
  }
</style>
