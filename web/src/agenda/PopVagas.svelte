<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, duracao, horaDe, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';
  import VagaAberta from './VagaAberta.svelte';
  import { vagas, type Aberta } from './vagas.svelte';

  /** As vagas que ninguém preencheu ainda. Ficam aqui até alguém entrar no lugar, alguém fechar ou a hora passar. */
  interface Props { id: Id | null; de: Origem | undefined; onfecha: () => void }
  const { id, de, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let tocada = $state<Id | '' | null>(id);
  const aberta = $derived(tocada === '' ? '' : (vagas.uma(tocada)?.id ?? vagas.itens[0]?.id ?? ''));
  const minha = (v: Aberta): boolean => v.dono?.id === sessao.eu?.usuario.id;
  function estado(v: Aberta): string {
    const vivo = v.chamados.filter((c) => !c.resposta);
    const quem = v.dono ? (minha(v) ? 'Com você' : `Com ${primeiro(v.dono.nome)}`) : 'Ninguém cuidando ainda';
    const c = vivo.find((x) => Date.parse(x.responder_ate) > sessao.agora);
    return `${quem}${c ? `. ${primeiro(c.paciente.nome)} responde até ${horaDe(c.responder_ate, sessao.fuso)}` : vivo.length ? '. O prazo da resposta passou' : v.chamados.length ? `. ${plural(v.chamados.length, 'pessoa recusou', 'pessoas recusaram')}` : ''}`;
  }
</script>

<Pop capa="agenda" titulo={vagas.itens.length === 1 ? 'Uma vaga aberta' : vagas.itens.length ? `${vagas.itens.length} vagas abertas` : 'Nenhuma vaga aberta'} sub={vagas.itens.length ? 'Toda a equipe vê a mesma lista.' : 'Quando alguém desmarcar, o horário espera aqui até ser preenchido.'} {de} tipo="centro" largura={580} {onfecha}>
  {#snippet children(fecha)}
    <ul>
      {#each vagas.itens as v, i (v.id)}
        <li class="sobe" style:--i={i}>
          <button class="topo" aria-expanded={aberta === v.id} onclick={() => (tocada = aberta === v.id ? '' : v.id)}>
            <strong>{horaDe(v.inicio, sessao.fuso)}</strong>
            <span class="cresce"><b>{alta(diaFalado(partes(v.inicio, sessao.fuso).dia, sessao.hoje))}, {agenda.prof(v.profissional_id)?.curto ?? ''}, {duracao(Math.round((Date.parse(v.fim) - Date.parse(v.inicio)) / 60_000))}</b><small>{estado(v)}</small></span>
            <Icone nome={aberta === v.id ? 'cima' : 'baixo'} />
          </button>
          {#if aberta === v.id}<VagaAberta {v} minha={minha(v)} onpronto={() => vagas.itens.length < 2 && fecha()} onsai={fecha} />{/if}
        </li>
      {/each}
    </ul>
  {/snippet}
</Pop>

<style>
  li + li {
    border-top: 1px solid var(--linha);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 60px;
    padding: 8px 4px;
    border-radius: var(--r);
  }
  .topo:hover {
    background: var(--nevoa);
  }
  strong {
    font-size: 17px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
