<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { SISTEMAS } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { video } from './equipe.svelte';
  import { mostrar } from './mostrar.svelte';

  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  const nome = $derived(primeiro(video.de?.nome ?? ''));
  const pecas = mostrar.pecas();
  let arquivos = $state.raw<Awaited<ReturnType<typeof mostrar.arquivos>>>([]);
  let entrada = $state<HTMLInputElement>();
  /** Apontar no corpo é de quem trabalha com ele: a psicologia, por exemplo, não pergunta onde dói. */
  const corpo = $derived(SISTEMAS[video.de?.area as AreaId]?.corpo);
  onMount(() => {
    if (video.de) mostrar.arquivos(video.de.paciente).then((l) => (arquivos = l.slice(0, 6)), () => {});
  });
</script>

<Pop capa="celular" titulo="Mostrar para {nome}" sub="Só aparece lá o que você escolher aqui." {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <div class="lista">
      {#each pecas as p, i (p.nome + i)}<button class="item sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => { fecha(); void mostrar.peca(p); }}><b>{p.nome}</b><small>A peça que está na sua tela, ao vivo, com o seu dedo em cima</small></button>{/each}
      {#each arquivos as a, i (a.id)}<button class="item sobe" style:--i={pecas.length + i} onclick={() => { fecha(); void mostrar.daFicha(a); }}><b class="corta">{a.titulo}</b><small>Da ficha</small></button>{/each}
      <button class="item sobe" style:--i={pecas.length + arquivos.length} onclick={() => entrada?.click()}><b>Uma imagem deste aparelho</b><small>Não fica guardada</small></button>
      {#if mostrar.temTela}<button class="item sobe" style:--i={pecas.length + arquivos.length + 1} onclick={() => { fecha(); void mostrar.tela(); }}><b>A minha tela</b><small>Escolha só uma janela. Cuidado com nomes de outras pessoas</small></button>{/if}
    </div>
    <input bind:this={entrada} type="file" accept="image/*" hidden onchange={(e) => { const f = e.currentTarget.files?.[0]; if (f) { fecha(); void mostrar.imagem(f, 'Uma imagem'); } }} />
    <h3>Pedir para {nome}</h3>
    <div class="lista">
      {#if corpo}<button class="item sobe" onclick={() => { video.aponta(true); fecha(); }}><b>Apontar onde dói</b><small>O corpo abre no celular, e o ponto aparece na sua {pal.ato}</small></button>{/if}
      {#if video.de?.area !== 'psicologia'}<button class="item sobe" disabled={Boolean(video.foto)} onclick={() => { video.pedeFoto(); fecha(); }}><b>Uma foto nítida</b><small>{nome} tira, confere e autoriza. Só então entra na ficha</small></button>{/if}
      <button class="item sobe" onclick={() => { video.lig?.diz({ t: 'outra_camera' }); fecha(); }}><b>Virar a câmera</b><small>Aparece um botão lá para usar a câmera de trás</small></button>
    </div>
  {/snippet}
</Pop>

<style>
  h3 {
    margin: 18px 0 4px;
  }
  .item {
    display: block;
    width: 100%;
    min-height: 52px;
    padding: 8px 10px;
    border-radius: var(--r);
  }
  .item:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .item:disabled {
    color: var(--tinta-3);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
