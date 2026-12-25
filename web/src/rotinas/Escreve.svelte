<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { pede } from '../nucleo/api';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { pedacos, type Lido } from './regra';

  /** A pessoa escreve do jeito dela, e a frase acende no que a Silvea entendeu. Por regras, sem modelo de fora. */
  const { onleu }: { onleu: (texto: string, r: Lido, de: Origem) => void } = $props();
  let texto = $state('');
  let r = $state.raw<{ texto: string; r: Lido } | null>(null);
  let indo = $state(false);
  let vez = 0;
  const EXEMPLOS = $derived([`avise quem não confirmou até as 16h do dia anterior`, `chame de volta quem faltou, no dia seguinte às 10h`, pal.sozinho ? 'avise quando o orçamento ficar 5 dias sem resposta' : 'ofereça o horário que abriu para a lista de espera']);
  async function entende(t: string): Promise<Lido | null> {
    const meu = ++vez;
    try {
      const x = await pede<Lido>('POST', '/regras/entender', { texto: t });
      if (meu === vez) r = { texto: t, r: x };
      return x;
    } catch {
      return null;
    }
  }
  $effect(() => {
    const t = texto.trim();
    if (t.length < 6) return void (r = null);
    const id = setTimeout(() => void entende(t), 380);
    return () => clearTimeout(id);
  });
  const vale = $derived(r && r.texto === texto.trim() ? r : null);
  async function vai(e: Event): Promise<void> {
    e.preventDefault();
    const de = origemDe((e as SubmitEvent).submitter ?? (e.currentTarget as Element));
    const t = texto.trim();
    if (t.length < 3) return;
    indo = true;
    const x = vale?.r ?? (await entende(t));
    indo = false;
    if (x?.entendi) {
      onleu(t, x, de);
      texto = '';
    }
  }
</script>

<form class="escreve" onsubmit={vai}>
  <label for="frase-rotina">Escreva o que a Silvea deve fazer</label>
  <div class="linha">
    <input id="frase-rotina" class="entrada cresce" type="text" maxlength="400" autocomplete="off" placeholder="avise quem não confirmou até as 16h do dia anterior" bind:value={texto} />
    <button class="bt tinta" disabled={indo || texto.trim().length < 3 || vale?.r.entendi === false}>Desenhar</button>
  </div>
  <div class="leu" aria-live="polite">
    {#if vale}
      <p class="surge">{#each pedacos(vale.texto, vale.r.trechos) as x, i (i)}{#if x.o_que}<mark>{x.t}</mark>{:else}{x.t}{/if}{/each}</p>
      {#if vale.r.frase}<small>{vale.r.frase}</small>{/if}
      {#each vale.r.faltou as t (t)}<small class="falta">{t}</small>{/each}
      {#each vale.r.avisos as t (t)}<small>{t}</small>{/each}
      {#if vale.r.sobrou.length}<small>Não entendi: {vale.r.sobrou.join(', ')}.</small>{/if}
    {:else if !texto}
      <div class="linha quebra">{#each EXEMPLOS as x (x)}<button type="button" class="exemplo" onclick={() => (texto = x)}>{x}</button>{/each}</div>
    {/if}
  </div>
</form>

<style>
  .escreve {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  label {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .entrada {
    min-width: 0;
    min-height: 48px;
    padding: 10px 14px;
    font-size: 16px;
  }
  .bt {
    min-height: 48px;
    padding-inline: 18px;
  }
  .leu {
    display: grid;
    gap: 4px;
  }
  .leu p {
    font-size: 15px;
    line-height: 1.6;
  }
  mark {
    background: linear-gradient(var(--cor), var(--cor)) 0 100% / 100% 2px no-repeat;
    color: inherit;
    font-weight: 600;
    animation: acende 280ms var(--curva);
  }
  @keyframes acende {
    from {
      background-size: 0 2px;
    }
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .falta {
    color: var(--atencao);
  }
  .exemplo {
    min-height: var(--alvo);
    padding: 6px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .exemplo:hover {
    background: var(--bandeja);
    color: var(--tinta);
  }
  @media (max-width: 560px) {
    .escreve > .linha {
      flex-wrap: wrap;
    }
    .escreve > .linha .bt {
      flex: 1 1 100%;
    }
  }
</style>
