<script lang="ts">
  import { onMount } from 'svelte';
  import { zap } from '../comercial/regra';
  import { le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Id } from '../nucleo/tipos';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';
  import { convite, quemCabe, type Cabe, type Vaga } from './vaga';

  /** Alguém saiu da agenda e o horário ficou vazio. Só aparece se houver quem chamar, e some sozinho. */
  const { v }: { v: Vaga } = $props();
  let lista = $state.raw<Cabe[]>([]);
  let de = $state.raw<Origem | null>(null);
  let chamados = $state<Id[]>([]);
  let indo = $state('');
  let t: ReturnType<typeof setTimeout>;
  const quando = $derived(`${diaFalado(partes(v.inicio, sessao.fuso).dia, sessao.hoje)} às ${horaDe(v.inicio, sessao.fuso)}`);
  const curto = $derived(agenda.prof(v.profissional_id)?.curto ?? '');
  const some = (): void => void (agenda.vaga === v && (agenda.vaga = null));
  const conta = (): void => void (t = setTimeout(() => de || some(), 14_000));

  onMount(() => {
    const dia = partes(v.inicio, sessao.fuso).dia;
    le<AgendaResposta>(`/agenda?de=${dia}&ate=${somaDias(dia, 35)}`).then((r) => {
      lista = quemCabe(v, agenda.espera, r.compromissos, agenda.prof(v.profissional_id), sessao.hoje, sessao.fuso);
      if (!lista.length) some();
      else conta();
    }, some);
    return () => clearTimeout(t);
  });
  // Outra pessoa já ocupou, ou o cancelamento foi desfeito: a vaga não existe mais.
  $effect(() => {
    if ([...agenda.comps.values()].some((c) => c.profissional_id === v.profissional_id && c.situacao !== 'cancelado' && c.situacao !== 'faltou' && c.inicio < v.fim && c.fim > v.inicio)) some();
  });
  $effect(() => {
    if (de) for (const x of lista.slice(0, 6)) fichas.busca(x.paciente.id);
  });

  async function fica(x: Cabe, fecha: () => void): Promise<void> {
    indo = x.id;
    if (x.vem) {
      agenda.aplica(x.vem);
      if (await agenda.move(x.vem.id, { inicio: v.inicio, profissional_id: v.profissional_id, sala_id: v.sala_id })) {
        if (x.vem.situacao === 'marcado') void agenda.passa(x.vem.id, 'confirmado');
        fecha();
      }
    } else {
      const erro = await agenda.marca({ paciente: x.paciente, profissional_id: v.profissional_id, sala_id: v.sala_id, tipo_id: x.tipo_id, inicio: v.inicio, duracao_min: x.minutos, encaixe: false, nota: null, espera_id: x.espera?.id ?? null, confirmado: true });
      if (erro) avisos.ruim(erro.message);
      else fecha();
    }
    indo = '';
  }
</script>

{#if de}
  <Pop titulo="Vaga {quando}" sub="Com {curto}. Chame, espere o sim e toque em Aceitou." {de} tipo="centro" largura={520} onfecha={some}>
    {#snippet children(fecha)}
      <ul>
        {#each lista.slice(0, 6) as x, i (x.id)}
          {const fone = $derived(fichas.de(x.paciente.id)?.telefone)}
          <li class="sobe" style:--i={i}>
            <div class="cresce">
              <h3><Pessoa id={x.paciente.id} nome={x.paciente.nome} /></h3>
              <p class="miudo">{x.porque}. {agenda.nomeTipo(x.tipo_id)}.</p>
              {#if x.pede}<p class="pede">Pediu: {x.pede[0]!.toLowerCase()}{x.pede.slice(1)}</p>{/if}
              {#if fone}<a class="fone" href="tel:{fone.replace(/\D/g, '')}">{fone}</a>{/if}
            </div>
            {#if fone}<a class="bt" href={zap(fone.replace(/\D/g, ''), convite(x.paciente.nome, v, curto, sessao.clinica?.nome ?? '', sessao.hoje, sessao.fuso))} target="_blank" rel="noopener noreferrer" onclick={() => (chamados = [...chamados, x.id])}><Icone nome={chamados.includes(x.id) ? 'certo' : 'mandar'} t={16} />{chamados.includes(x.id) ? 'Chamada' : 'Chamar'}</a>{/if}
            <button class={['bt', { tinta: chamados.includes(x.id) }]} disabled={indo !== ''} onclick={() => fica(x, fecha)}>Aceitou</button>
          </li>
        {/each}
      </ul>
      {#if lista.length > 6}<p class="miudo">E mais {plural(lista.length - 6, 'pessoa', 'pessoas')} que também cabem.</p>{/if}
    {/snippet}
  </Pop>
{:else if lista.length}
  <aside class="vaga sem-papel" role="status" onpointerenter={() => clearTimeout(t)} onpointerleave={conta}>
    <span class="gota" aria-hidden="true"></span>
    <div class="cresce"><b>Abriu uma vaga {quando}</b><small>{plural(lista.length, 'pessoa cabe', 'pessoas cabem')} nela com {curto}</small></div>
    <button class="bt" onclick={(e) => { clearTimeout(t); de = origemDe(e); }}>Ver quem</button>
    <button class="bt solto so" aria-label="Deixar vaga" onclick={some}><Icone nome="x" t={16} /></button>
  </aside>
{/if}

<style>
  .vaga {
    position: fixed;
    right: 20px;
    bottom: 84px;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 12px;
    width: min(420px, calc(100vw - 24px));
    padding: 12px 10px 12px 16px;
    border: 1px solid var(--linha);
    border-radius: 14px;
    background: var(--fundo, #fff);
    box-shadow: var(--sombra-alta, 0 14px 40px rgb(16 24 20 / 16%));
    animation: vem 480ms var(--curva);
  }
  @keyframes vem {
    from {
      opacity: 0;
      transform: translateY(24px) scale(0.94);
    }
  }
  .gota {
    flex: none;
    width: 14px;
    height: 14px;
    rotate: 45deg;
    border-radius: 50% 0 50% 50%;
    background: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border: 0;
  }
  .pede {
    font-size: 13px;
  }
  .fone {
    display: inline-block;
    padding: 3px 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--link);
  }
  @media (max-width: 760px) {
    .vaga {
      right: 12px;
      bottom: calc(136px + env(safe-area-inset-bottom));
    }
    li {
      flex-wrap: wrap;
    }
    li > .cresce {
      flex-basis: 100%;
    }
  }
</style>
