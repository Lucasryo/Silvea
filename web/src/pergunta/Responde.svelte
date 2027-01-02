<script lang="ts">
  import { recado } from '../nucleo/api';
  import Osso from '../pecas/novas/Osso.svelte';
  import { exemplos, responde, type Resposta } from './responde';

  /** Sem texto, mostra o que dá para perguntar. Com texto, a resposta. */
  const { texto, onpronta, onexemplo, vai }: { texto: string; onpronta: (r: Resposta | null) => void; onexemplo: (t: string) => void; vai: (faz: () => void) => void } = $props();
  let r = $state.raw<Resposta | null>(null);
  let estado = $state<'busca' | 'pronta' | 'nao_sei' | 'sem_acesso' | 'erro'>('busca');
  let erro = $state('');
  let inteira = $state(false);
  $effect(() => {
    const t = texto.trim();
    let vale = true;
    onpronta(null);
    if (!t) return;
    estado = 'busca';
    // Espera a pessoa terminar a frase: cada letra a mais pode mudar o dia.
    const id = setTimeout(async () => {
      try {
        const x = await responde(t);
        if (!vale) return;
        if (x === null) estado = 'nao_sei';
        else if (x === 'sem_acesso') estado = 'sem_acesso';
        else {
          r = x;
          inteira = false;
          estado = 'pronta';
          onpronta(x);
        }
      } catch (e) {
        if (!vale) return;
        erro = recado(e);
        estado = 'erro';
      }
    }, 320);
    return () => {
      vale = false;
      clearTimeout(id);
    };
  });
</script>

{#if !texto.trim()}
  <div class="exemplos" role="group" aria-label="Pergunte">
    {#each exemplos() as x, i (x)}<button class="sobe" style:--i={i} onclick={() => onexemplo(x)}>{x}</button>{/each}
  </div>
{:else}
  <div class="resposta" aria-live="polite">
    {#if estado === 'busca'}<p class="so-leitor">Vendo</p><Osso n={3} alto={42} />
    {:else if estado === 'pronta' && r}
      {#key r}
        <p class="frase sobe">{r.frase}</p>
        {#if r.sub}<p class="apoio sobe" style:--i={1}>{r.sub}</p>{/if}
        {#if r.sugere?.length}<p class="apoio">O que eu sei dizer é:</p><div class="exemplos">{#each r.sugere as x (x)}<button onclick={() => onexemplo(x)}>{x}</button>{/each}</div>{/if}
        {#if r.linhas.length}
          <ul>
            {#each inteira ? [...r.linhas, ...(r.resto ?? [])] : r.linhas as l, i (l.id)}
              <li class="sobe" style:--i={Math.min(i, 9) + 2}>
                <svelte:element this={l.vai ? 'button' : 'div'} class="linha-r" role={l.vai ? undefined : 'presentation'} onclick={l.vai ? () => vai(l.vai!) : undefined}>
                  <b class="corta">{l.nome}</b><span class="miudo cresce corta">{l.sub}</span>{#if l.valor}<span class="valor-r">{l.valor}</span>{/if}{#if l.vai}{/if}
                </svelte:element>
              </li>
            {/each}
          </ul>
        {/if}
        {#if r.resto && !inteira}<button class="bt solto" onclick={() => (inteira = true)}>Ver mais {r.mais}</button>{/if}
        {#if r.abre}{const abre = $derived(r.abre)}<button class="bt solto" onclick={() => vai(abre)}>{r.mais && !r.resto ? `Ver mais ${r.mais} em ${r.fonte}` : `Abrir ${r.fonte}`}</button>{/if}
      {/key}
    {:else if estado === 'sem_acesso'}<p class="frase">Seu acesso não inclui essa parte.</p><p class="apoio">A gerência pode mudar em Quem pode o quê.</p>
    {:else if estado === 'erro'}<p class="erro" role="alert">{erro}</p>
    {:else}<p class="frase">Essa eu ainda não sei responder.</p><p class="apoio">Dá para perguntar assim:</p><div class="exemplos">{#each exemplos() as x (x)}<button onclick={() => onexemplo(x)}>{x}</button>{/each}</div>{/if}
  </div>
{/if}

<style>
  .exemplos {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 14px 0 2px;
  }
  .exemplos button {
    min-height: 34px;
    padding: 0 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13px;
    transition: border-color 160ms, background 160ms, color 160ms;
  }
  .exemplos button:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
    color: var(--tinta);
  }
  .resposta {
    min-height: min(380px, 46dvh);
    padding: 18px 0 12px;
  }
  .frase {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.01em;
    line-height: 1.3;
    text-wrap: balance;
  }
  .frase + .apoio {
    margin-top: 4px;
  }
  ul {
    margin: 14px -8px 8px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .linha-r {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 44px;
    padding: 6px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  button.linha-r:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  .linha-r .corta {
    white-space: nowrap;
  }
  .valor-r {
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    white-space: nowrap;
  }
  .resposta > :global(.solto) {
    margin-left: -8px;
  }
  @media (pointer: coarse) {
    .exemplos button {
      min-height: 44px;
    }
  }
</style>
