<script lang="ts">
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import type { Compromisso, Id, PacienteCurto } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { fichas } from '../pecas/fichas.svelte';
  import type { Origem } from '../pecas/lugar';
  import { telefone } from '../pacientes/diz';
  import NovoPaciente from '../pecas/NovoPaciente.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';

  /** Alguém ligou: acha a pessoa pelo nome ou telefone e resolve ali. */
  interface Props { de: Origem; onfecha: () => void; onmarca: (p: { id: Id; nome: string }) => void; onmuda: (id: Id) => void }
  const { de, onfecha, onmarca, onmuda }: Props = $props();
  let p = $state<PacienteCurto | null>(null);
  let nova = $state<string | null>(null);
  const f = $derived(p ? fichas.de(p.id) : undefined);
  const nome = $derived(p ? (p.nome_social ?? p.nome) : '');
  const depois = (fecha: () => void, faz: () => void): void => {
    fecha();
    setTimeout(faz, 150);
  };
  /** O próximo horário pode ser de uma semana que a agenda ainda não abriu: lê antes de mexer nele. */
  let indo = $state(false);
  async function nele(id: Id, fecha: () => void, faz: () => void): Promise<void> {
    indo = true;
    try {
      if (!agenda.comps.has(id)) agenda.aplica(await le<Compromisso>(`/agenda/compromissos/${id}`));
      depois(fecha, faz);
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
</script>

<Pop titulo="Quem está na linha?" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if nova !== null}<NovoPaciente nome={nova} onpronto={(x) => { p = x; fichas.busca(x.id); nova = null; }} />
      {:else}
        <AchaPaciente vivo rotulo="Nome ou telefone" escolhido={p && { id: p.id, nome }} foco onescolhe={(x) => { p = x; if (x) fichas.busca(x.id); }} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />
      {/if}
      {#if p}
        <div class="ficha sobe">
          <h3>{nome}</h3>
          <p class="apoio">{[idadeDe(p, sessao.hoje), p.convenio ?? 'particular', p.telefone && telefone(p.telefone)].filter(Boolean).join(', ')}</p>
          {#if f?.proximo}
            {const c = $derived(agenda.comps.get(f.proximo.id) ?? f.proximo)}
            <p class="prox"><b>{alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje))}, {horaDe(c.inicio, sessao.fuso)}</b>{agenda.nomeTipo(c.tipo_id)} com {agenda.prof(c.profissional_id)?.curto ?? ''}</p>
            {#if c.situacao === 'marcado'}<button class="bt todo" disabled={indo} onclick={() => nele(c.id, fecha, () => void agenda.passa(c.id, 'confirmado'))}>Confirmar presença</button>{/if}
            {#if ['marcado', 'confirmado'].includes(c.situacao)}<button class="bt todo" disabled={indo} onclick={() => nele(c.id, fecha, () => onmuda(c.id))}>Remarcar</button>{/if}
          {:else if f}<p class="apoio">Nada marcado daqui para a frente.</p>{/if}
          <button class="bt tinta todo" onclick={() => depois(fecha, () => onmarca({ id: p!.id, nome }))}>Marcar um horário</button>
        </div>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .ficha {
    display: grid;
    gap: 10px;
    padding: 16px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .prox {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--papel);
    font-size: 13px;
    color: var(--tinta-2);
  }
  .prox b {
    display: block;
    color: var(--tinta);
  }
</style>
