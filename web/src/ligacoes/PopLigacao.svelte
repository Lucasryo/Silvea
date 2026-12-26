<script lang="ts">
  import { liga } from '../nucleo/rota.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Avisos from './Avisos.svelte';
  import Botao from './Botao.svelte';
  import Calendarios from './Calendarios.svelte';
  import Chaves from './Chaves.svelte';
  import Formulario from './Formulario.svelte';
  import Ia from './Ia.svelte';
  import Leva from './Leva.svelte';
  import type { Ligacao } from './tipos';

  /** Uma ligação aberta na gaveta: o que leva, o que nunca leva, e o que se faz com ela. */
  const { l, de, onmudou, onfecha }: { l: Ligacao; de: Origem | undefined; onmudou: () => void; onfecha: () => void } = $props();
  /** Receitas prontas: o que a pessoa quer, e as duas peças que ela liga. */
  const RECEITAS = [
    { t: 'Cada recebimento numa linha da planilha', faz: 'O aviso de pagamento recebido chega na ferramenta, e ela escreve a linha.', usa: ['avisos'] },
    { t: 'Contato do anúncio direto na lista de interessados', faz: 'O formulário do anúncio manda o nome e o telefone, e a pessoa aparece em Contatos.', usa: ['chaves'] },
    { t: 'Horário marcado vira evento na agenda da equipe', faz: 'O aviso de horário marcado leva o número, e a ferramenta busca o resto com a chave.', usa: ['avisos', 'chaves'] },
  ];
</script>

<Pop titulo={l.nome} sub={l.texto} tipo="gaveta" largura={l.id === 'ia' ? 860 : 600} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if l.parada}<p class="parada"><b>A Silvea parou esta ligação em todas as clínicas.</b> {l.parada} O que estava na fila espera, e nada se perde.</p>{/if}
      {#if l.id === 'chaves'}<Chaves {onmudou} />
      {:else if l.id === 'ia'}<Ia {onmudou} />
      {:else if l.id === 'avisos'}<Avisos {onmudou} />
      {:else if l.id === 'calendario'}<Calendarios {onmudou} />
      {:else if l.id === 'botao_no_site'}<Botao {l} />
      {:else if l.id === 'banco'}{#await import('../pix/Banco.svelte') then { default: Banco }}<Banco {onmudou} />{/await}
      {:else if l.id === 'automacao'}
        <p>Serve para n8n, Make, Zapier e qualquer ferramenta que ligue um sistema no outro. Ela ouve um aviso, ou pede com uma chave. As duas você já tem aqui.</p>
        <ul class="receitas">{#each RECEITAS as r (r.t)}<li><b>{r.t}</b><p>{r.faz}</p><span class="linha quebra">{#if r.usa.includes('avisos')}<a class="bt" href="/ligacoes/avisos" {@attach liga}>Criar o aviso</a>{/if}{#if r.usa.includes('chaves')}<a class="bt" href="/ligacoes/chaves" {@attach liga}>Criar a chave</a>{/if}</span></li>{/each}</ul>
      {:else}<Formulario {l} {onmudou} {fecha} />{/if}
      <Leva id={l.id} />
      {#if l.estado !== 'desligada' && l.id !== 'banco'}<a class="bt solto passou" href="/ligacoes/registro?de={l.id}" {@attach liga}>Ver o que passou por aqui</a>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .pilha {
    gap: 18px;
  }
  .parada {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .parada b {
    display: block;
    color: var(--atencao);
  }
  .receitas li {
    padding: 14px 0;
    border-top: 1px solid var(--linha);
  }
  .receitas b {
    font-weight: 600;
  }
  .receitas p {
    margin: 3px 0 10px;
    color: var(--tinta-2);
  }
  .passou {
    justify-self: start;
    margin-left: -10px;
  }
</style>
