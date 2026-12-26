<script lang="ts">
  import { BLOCOS } from './campos';
  import Cidade from './Cidade.svelte';
  import { leEndereco } from './endereco';

  /** O endereço numa linha só, escrito ou colado. As partes aparecem embaixo para conferir, e cada uma se corrige no lugar. */
  const { v, foco = false }: { v: Record<string, string>; foco?: boolean } = $props();
  const PARTES = BLOCOS.endereco.campos.filter((c) => !['uf', 'ibge', 'cidade'].includes(c.id));
  let linha = $state('');
  let veio = $state<string[]>([]);
  const aberto = $derived(BLOCOS.endereco.campos.some((c) => v[c.id]));
  function espalha(): void {
    const e = leEndereco(linha);
    veio = [];
    for (const c of BLOCOS.endereco.campos) {
      const x = e[c.id as keyof typeof e];
      // Parte que sumiu da linha some daqui também, menos a cidade já escolhida na lista.
      if (x === undefined) { if (c.id !== 'ibge' && !(v.ibge && (c.id === 'cidade' || c.id === 'uf'))) v[c.id] = ''; continue; }
      v[c.id] = c.arruma ? c.arruma(x) : x;
      veio.push(c.id);
    }
  }
  const id = $props.id();
</script>

<label class="campo"><span>Endereço</span><input class="entrada" autocomplete="off" placeholder="Rua, número, bairro, cidade e estado" data-foco={foco || undefined} bind:value={linha} oninput={espalha} /></label>
{#if aberto}
  <div class="partes sobe" role="group" aria-label="Confira cada parte do endereço">
    {#each PARTES as c (c.id)}<div class={['campo', { larga: c.largo, veio: veio.includes(c.id) }]}><label for="{id}{c.id}">{c.nome}</label><input id="{id}{c.id}" class="entrada" type={c.tipo ?? 'text'} maxlength={c.maximo} autocomplete="off" bind:value={v[c.id]} oninput={() => c.arruma && (v[c.id] = c.arruma(v[c.id]!))} /></div>{/each}
    <Cidade {v} />
  </div>
{/if}

<style>
  .partes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .larga {
    grid-column: 1 / -1;
  }
  .veio .entrada {
    animation: chegou 900ms var(--curva);
  }
  @keyframes chegou {
    from {
      background: var(--suave);
      border-color: var(--cor);
    }
  }
</style>
