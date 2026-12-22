<script lang="ts">
  import { recado } from '../nucleo/api';

  /** Tirar com motivo, sem apagar. O motivo quase sempre é um destes três, e um toque basta. */
  const { ideias, acao, onfaz, onvolta }: { ideias: string[]; acao: string; onfaz: (motivo: string) => Promise<void>; onvolta: () => void } = $props();
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      await onfaz(motivo.trim());
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha surge" onsubmit={manda}>
  <p>Sai daqui e fica em Retirados, com o motivo e o seu nome. Dá para trazer de volta.</p>
  <!-- svelte-ignore a11y_autofocus -->
  <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="200" autofocus bind:value={motivo} /></label>
  <div class="linha quebra">{#each ideias as t (t)}<button type="button" class="pilula" aria-pressed={motivo === t} onclick={() => (motivo = t)}>{t}</button>{/each}</div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt critico todo" disabled={indo || motivo.trim().length < 5}>{acao}</button>
  <button type="button" class="bt solto todo" onclick={onvolta}>Deixar como está</button>
</form>
