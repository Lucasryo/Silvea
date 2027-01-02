<script lang="ts">
  import { hora } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { leHora } from './grade';

  /** Uma hora do dia: escreve-se do jeito que se fala ("9", "930", "14h30") ou se anda de quinze em quinze. */
  interface Props { nome: string; min: number; onmuda: (m: number) => void; /** A primeira e a última hora que servem. */ de?: number; ate?: number; /** Verdadeiro enquanto o que está escrito não é uma hora. */ onruim?: (ruim: boolean) => void }
  const { nome, min, onmuda, de = 0, ate = 1439, onruim }: Props = $props();
  const id = $props.id();
  let ruim = $state('');
  function poe(m: number | null, no?: HTMLInputElement): void {
    const serve = m !== null && m >= de && m <= ate;
    ruim = serve ? '' : m === null ? 'Escreva a hora assim: 14:30.' : m < de ? `A partir das ${hora(de)}.` : `Até as ${hora(ate)}.`;
    onruim?.(!serve);
    if (!serve) return;
    if (no) no.value = hora(m);
    onmuda(m);
  }
  const anda = (n: number): void => poe(Math.max(de, Math.min(ate, n > 0 ? Math.floor(min / 15) * 15 + 15 : Math.ceil(min / 15) * 15 - 15)));
</script>

<div class="campo">
  <label for={id}>{nome}</label>
  <div class={['hora', { ruim }]}>
    <!-- As setas, dentro do campo, fazem o mesmo: os dois botões são do mouse e do dedo. -->
    <button type="button" tabindex="-1" aria-label="{nome}: 15 minutos antes" disabled={min <= de} onclick={() => anda(-1)}><Icone nome="menos" /></button>
    <input
      {id} type="text" inputmode="numeric" autocomplete="off" maxlength="6" value={hora(min)} aria-invalid={ruim ? 'true' : undefined} aria-describedby={ruim ? `${id}e` : undefined}
      onfocus={(e) => e.currentTarget.select()}
      onchange={(e) => poe(leHora(e.currentTarget.value), e.currentTarget)}
      onkeydown={(e) => {
        if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); anda(e.key === 'ArrowUp' ? 1 : -1); }
        // O Enter aceita a hora escrita. Marcar é o toque seguinte, com a hora nova já no botão.
        else if (e.key === 'Enter' && e.currentTarget.value !== hora(min)) { e.preventDefault(); poe(leHora(e.currentTarget.value), e.currentTarget); }
      }}
    />
    <button type="button" tabindex="-1" aria-label="{nome}: 15 minutos depois" disabled={min >= ate} onclick={() => anda(1)}><Icone nome="mais" /></button>
  </div>
  {#if ruim}<small id="{id}e" class="erro" role="alert">{ruim}</small>{/if}
</div>

<style>
  .hora {
    display: flex;
    align-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .hora:has(input:focus-visible) {
    border-color: var(--tinta);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .hora.ruim {
    border-color: var(--critico);
  }
  button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    flex: none;
  }
  button:disabled {
    color: var(--linha-forte);
  }
  input {
    flex: 1;
    min-width: 0;
    width: 100%;
    height: var(--alvo);
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-align: center;
    outline: none;
  }
  /* Menor que isto, o iPhone aproxima a tela sozinho. */
  @media (pointer: coarse) {
    input {
      font-size: 16px;
    }
  }
</style>
