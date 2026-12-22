<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import { dia } from './dia.svelte';
  import { AMANHA, PERGUNTAS, responde } from './pergunta';

  /** A busca do sistema respondendo sobre o dia desta página. Mudou a agenda ou o caixa, mudou a resposta. */
  let texto = $state(PERGUNTAS[0]!);
  const r = $derived(responde(texto, { horarios: dia.horarios, minuto: Math.max(720, dia.minuto), pago: dia.pago, confirmados: dia.confirmados }));
  function confirma(id: string): void {
    const antes = dia.confirmados;
    dia.faz(`amanha-${id}`, `${AMANHA.find((x) => x.id === id)!.nome} confirmou amanhã`, () => (dia.confirmados = [...dia.confirmados, id]), () => (dia.confirmados = antes.includes(id) ? antes : dia.confirmados.filter((x) => x !== id)));
  }
</script>

<div class="busca">
  <label><Icone nome="busca" t={19} /><span class="so-leitor">Pergunte sobre o dia</span><input bind:value={texto} maxlength="80" autocomplete="off" enterkeyhint="search" placeholder="Pergunte do seu jeito" />{#if texto}<button type="button" aria-label="Limpar" onclick={() => (texto = '')}><Icone nome="x" t={16} /></button>{/if}</label>
  <div class="exemplos" role="group" aria-label="Pergunte">{#each PERGUNTAS as p (p)}<button aria-pressed={texto === p} onclick={() => (texto = p)}>{p}</button>{/each}</div>
  <div class="resposta" aria-live="polite">
    {#if r}
      {#key r.frase}<p class="frase sobe">{r.frase}</p>{/key}
      {#if r.sub}<p class="apoio">{r.sub}</p>{/if}
      <ul>
        {#each r.linhas as l, i (texto + l.id)}
          <li class="sobe" style:--i={i + 1}><b>{l.nome}</b><span class="miudo cresce">{l.sub}</span>{#if l.valor}<span class={['quanto', { fraco: l.valor === 'Passou vago' }]}>{l.valor}</span>{/if}{#if l.confirma}<button class="bt" onclick={() => confirma(l.confirma!)}>Confirmou</button>{/if}</li>
        {/each}
      </ul>
    {:else if texto.trim()}<p class="frase">Este dia de exemplo não sabe responder isso.</p><p class="apoio">Toque em uma das três acima.</p>{/if}
  </div>
</div>

<style>
  .busca {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra);
    overflow: hidden;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 0 18px;
    border-bottom: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  label:focus-within {
    box-shadow: inset 0 -2px var(--cor);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 58px;
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
    font: inherit;
    font-size: 17px;
  }
  label button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
  }
  .exemplos {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 14px 18px 0;
  }
  .exemplos button {
    min-height: 44px;
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 14px;
    transition: border-color 160ms, background-color 160ms;
  }
  .exemplos button:hover {
    background: var(--nevoa);
  }
  .exemplos [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  .resposta {
    min-height: 316px;
    padding: 22px 18px 16px;
  }
  .frase {
    font-size: 25px;
    font-weight: 600;
    letter-spacing: -0.025em;
    line-height: 1.2;
    text-wrap: balance;
  }
  .frase + .apoio {
    margin-top: 4px;
  }
  ul {
    margin-top: 12px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 52px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  b,
  .quanto {
    font-weight: 600;
    white-space: nowrap;
  }
  .fraco {
    color: var(--tinta-3);
    font-weight: 400;
  }
</style>
