<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Lista, Paciente } from '../nucleo/tipos';
  import { CHAVE, clinicaNova } from '../primeiro/nova';
  import type { Casa } from '../primeiro/passos';

  /** Enquanto a clínica não marca o primeiro horário, a tela Hoje mostra o que ela vai ser e chama para os primeiros passos. Na primeira vez, leva direto. */
  let casa = $state.raw<Casa | null>(null);
  let p = $state.raw<typeof import('../primeiro/passos') | null>(null);
  onMount(async () => {
    if (!(await clinicaNova())) return;
    try {
      const vista = `${CHAVE}.${sessao.clinica!.id}`;
      if (!noAparelho.le(vista) && !(await le<Lista<Paciente>>('/pacientes')).itens.length) {
        noAparelho.poe(vista, '1');
        return rota.vai('/comecar', true);
      }
      [casa, p] = await Promise.all([import('../primeiro/busca').then((m) => m.buscaCasa()), import('../primeiro/passos')]);
    } catch {
      /* sem resposta a prévia não aparece: nada depende dela */
    }
  });
  const proxima = $derived(casa && p ? p.proxima(casa) : null);
  const n = $derived(casa && p ? p.feitas(casa).length : 0);
</script>

{#if p && casa && proxima}
  {const passo = $derived(p.etapas(casa).find((e) => e.v === proxima)!)}
  {#await import('../pecas/Previa.svelte') then { default: Previa }}
    <Previa ver="hoje" titulo="O seu dia abre aqui" texto="Quem vem, quem já chegou e o que espera por você. Começa no primeiro horário marcado." botao="Continuar: {passo.t.toLowerCase()}" onfaz={() => rota.vai('/comecar')}>
      <div class="passos"><span class="barra" aria-hidden="true">{#each p.etapas(casa) as e, i (e.v)}<i class={{ sim: i < n }}></i>{/each}</span><small>Primeiro dia, {n} de {p.etapas(casa).length} prontos</small></div>
    </Previa>
  {/await}
{/if}

<style>
  .passos {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    margin-top: 4px;
  }
  .barra {
    display: flex;
    gap: 4px;
  }
  .barra i {
    width: 26px;
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
  }
  .barra .sim {
    background: var(--cor);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
