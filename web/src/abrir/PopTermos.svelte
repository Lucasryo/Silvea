<script lang="ts">
  import { le, recado } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Termos } from './dados';

  const { de, onleu, onaceita, onfecha }: { de: Origem; onleu: (versao: string) => void; onaceita: () => void; onfecha: () => void } = $props();
  let t = $state.raw<Termos | null>(null);
  let erro = $state('');
  le<Termos>('/abertura/termos', { publica: true }).then((r) => { t = r; onleu(r.versao); }, (e) => (erro = recado(e)));
  const quando = (v: string): string => v.split('-').reverse().join('/');
</script>

{#snippet pe(fecha: () => void)}<span class="cresce miudo">{t ? `Versão de ${quando(t.versao)}` : ''}</span><button class="bt tinta" disabled={!t} onclick={() => { onaceita(); fecha(); }}>Li e aceito</button>{/snippet}
<Pop capa="papel" titulo="Termos de uso" tipo="centro" largura={560} {de} {onfecha} {pe}>
  {#if t}
    <div class="pilha">{#each t.partes as p, i (p.titulo)}<section class="sobe" style:--i={i}><h3>{p.titulo}</h3><p>{p.texto}</p></section>{/each}</div>
  {:else if erro}<p class="erro" role="alert">{erro}</p>
  {:else}<p class="apoio" role="status">Buscando os termos</p>{/if}
</Pop>

<style>
  p {
    margin-top: 3px;
    color: var(--tinta-2);
    line-height: 1.55;
  }
</style>
