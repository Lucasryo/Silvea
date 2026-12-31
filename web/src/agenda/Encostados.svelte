<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import { Perto, quemServe } from './candidatos.svelte';
  import Encostado from './Encostado.svelte';
  import { agenda } from './estado.svelte';
  import PopRemarca from './PopRemarca.svelte';
  import PopVagas from './PopVagas.svelte';
  import { vagas } from './vagas.svelte';

  /** O que a agenda encosta no pé de qualquer tela: a vaga que acabou de abrir e a pessoa que acabou de faltar. */
  const nova = $derived(vagas.uma(vagas.nova));
  const inicio = $derived(nova?.inicio);
  let perto = $state.raw<Perto | null>(null);
  let remarca = $state.raw<{ c: Compromisso; de: Origem } | null>(null);
  $effect(() => {
    perto = null;
    if (!inicio) return;
    const p = (perto = new Perto(inicio));
    return p.liga();
  });
  const cabem = $derived(nova && perto?.leu ? quemServe(nova, perto) : []);
  const quando = $derived(nova ? `${diaFalado(partes(nova.inicio, sessao.fuso).dia, sessao.hoje)} às ${horaDe(nova.inicio, sessao.fuso)}` : '');
  const falta = $derived(remarca ? null : agenda.faltou);
</script>

<!-- No Assistente, o pé da tela é a caixa de escrever: o aviso encosta no alto. -->
<div class={['pe', { alto: rota.pedacos[0] === 'assistente' }]}>
  {#if falta}{#key falta.id}
    <Encostado titulo="{falta.paciente.nome} não veio" sub="Três horários e a mensagem já estão prontos." botao="Oferecer outro" tempo={20_000} dispensa="Agora não" onabre={(de) => { remarca = { c: falta, de }; agenda.faltou = null; }} onsai={() => (agenda.faltou = null)} />
  {/key}{/if}
  {#if nova && !vagas.pop}{#key nova.id}
    <Encostado titulo="Abriu uma vaga {quando}" sub="{cabem.length ? plural(cabem.length, `${pal.pessoa} cabe`, `${pal.pessoas} cabem`) : 'Ninguém da espera cabe'} nela com {agenda.prof(nova.profissional_id)?.curto ?? ''}" botao="Ver quem" tempo={14_000} para="[data-vagas]" dispensa="Guardar em Vagas" onabre={(de) => { vagas.pop = { id: nova.id, de }; vagas.nova = null; }} onsai={() => (vagas.nova = null)} />
  {/key}{/if}
</div>
{#if vagas.pop}{#key vagas.pop}<PopVagas id={vagas.pop.id} de={vagas.pop.de} onfecha={() => (vagas.pop = null)} />{/key}{/if}
{#if remarca}{#key remarca}<PopRemarca c={remarca.c} de={remarca.de} onfecha={() => (remarca = null)} />{/key}{/if}

<style>
  .pe {
    position: fixed;
    right: 20px;
    bottom: 84px;
    z-index: 40;
    display: grid;
    gap: 10px;
    pointer-events: none;
  }
  .pe.alto {
    top: 76px;
    bottom: auto;
  }
  @media (max-width: 760px) {
    .pe:not(.alto) {
      right: 12px;
      bottom: calc(136px + env(safe-area-inset-bottom));
    }
  }
</style>
