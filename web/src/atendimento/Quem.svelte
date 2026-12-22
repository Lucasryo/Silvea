<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, duracao, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Atendimento, Compromisso, PacienteCurto } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Chamar from '../sala/Chamar.svelte';
  import PopUltima from './PopUltima.svelte';
  import { linhaDe } from './linha';
  import type { PassoDaLinha } from '../nucleo/tipos';

  /** Quem está esperando, em ordem de chegada. A primeira pessoa é o cartão vivo. */
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const atende = $derived(Boolean(meu) && sessao.pode('EditarProntuario'));
  const hoje = $derived(agenda.doDia(sessao.hoje).filter((c) => !meu || c.profissional_id === meu));
  const chegou = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const agora = $derived(hoje.filter((c) => c.situacao === 'atendimento'));
  const espera = $derived(hoje.filter((c) => c.situacao === 'chegou').sort((a, b) => (chegou(a) < chegou(b) ? -1 : 1)));
  const depois = $derived(hoje.filter((c) => c.situacao === 'marcado' || c.situacao === 'confirmado'));
  const feitos = $derived(hoje.filter((c) => c.situacao === 'finalizado'));
  const viva = $derived(agora[0] ?? espera[0]);
  let indo = $state('');
  let busca = $state<Origem | null>(null);
  let antes = $state<{ passos: PassoDaLinha[]; de: Origem } | null>(null);
  const minutos = (q: string): number => Math.max(0, Math.floor((sessao.agora - Date.parse(q)) / 60_000));

  async function abre(corpo: { compromisso_id: string } | { paciente_id: string }, chave: string): Promise<void> {
    if (indo) return;
    indo = chave;
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), ...corpo }, { repete: true });
      rota.vai(`/atendimento/${a.id}`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = '';
  }
  async function historico(paciente: string, de: Origem): Promise<void> {
    try {
      const passos = (await linhaDe(paciente)).filter((x) => x.tipo === 'atendimento');
      if (passos.length) antes = { passos, de };
      else avisos.mostra('Nenhuma consulta anterior');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#snippet fila(titulo: string, v: Compromisso[])}
  {#if v.length}
    <section>
      <h2>{titulo}<span>{v.length}</span></h2>
      <ul>
        {#each v as c, i (c.id)}
          <li class="linha sobe" style:--i={i}>
            <time>{horaDe(c.inicio, sessao.fuso)}</time><Rosto nome={c.paciente.nome} t={32} />
            <span class="cresce"><b><Pessoa id={c.paciente.id} nome={c.paciente.nome} /></b><small>{agenda.nomeTipo(c.tipo_id)}{c.situacao === 'chegou' ? `. Espera há ${duracao(minutos(chegou(c)))}` : c.situacao === 'confirmado' ? '. Confirmou' : ''}</small></span>
            <button class="bt solto" onclick={(e) => historico(c.paciente.id, origemDe(e))}>Antes</button>
            {#if atende && c.situacao !== 'finalizado'}<button class="bt" disabled={indo === c.id} onclick={() => abre({ compromisso_id: c.id }, c.id)}>{c.situacao === 'atendimento' ? 'Continuar' : 'Atender'}</button>{/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

<div class="pagina">
  <header class="linha larga quebra">
    <div><h1>{agora.length ? 'Em atendimento' : espera.length ? `${plural(espera.length, 'pessoa espera', 'pessoas esperam')}${meu ? ' por você' : ''}` : 'Ninguém esperando'}</h1><p class="apoio">{alta(diaLongo(sessao.hoje))}</p></div>
    <button class="bt" onclick={(e) => (busca = origemDe(e))}><Icone nome="busca" t={18} />Outra pessoa</button>
  </header>
  {#if viva}
    <button class="viva sobe" disabled={!atende || indo === viva.id} onclick={() => abre({ compromisso_id: viva.id }, viva.id)}>
      <Rosto nome={viva.paciente.nome} t={48} vivo />
      <span class="cresce"><b>{viva.paciente.nome}</b><small>{agenda.nomeTipo(viva.tipo_id)} das {horaDe(viva.inicio, sessao.fuso)}{viva.situacao === 'atendimento' ? `, há ${duracao(minutos(viva.comecou_em ?? viva.inicio))} com você` : `. Chegou às ${horaDe(chegou(viva), sessao.fuso)}`}</small></span>
      {#if atende}<span class="bt tinta">{viva.situacao === 'atendimento' ? 'Continuar' : 'Atender'}</span>{/if}
    </button>
    {#if viva.situacao === 'chegou'}<div class="chama"><Chamar c={viva} /></div>{/if}
  {/if}
  {@render fila('Também em atendimento', agora.slice(1))}
  {@render fila('Na recepção', espera.filter((c) => c !== viva))}
  {@render fila('Ainda hoje', depois)}
  {@render fila('Já atendidos', feitos)}
  {#if agenda.pronta && !hoje.length}<Vazio titulo="Nada marcado para hoje" texto="Procure a pessoa para abrir um atendimento." />{/if}
</div>

{#if busca}
  <Pop titulo="Quem você vai atender?" de={busca} largura={420} onfecha={() => (busca = null)}>
    {#snippet children(fecha)}
      <AchaPaciente rotulo="Nome ou telefone" escolhido={null} foco onescolhe={(x: PacienteCurto | null) => { if (!x) return; const de = busca!; fecha(); setTimeout(() => void (atende ? abre({ paciente_id: x.id }, x.id) : historico(x.id, de)), 150); }} />
    {/snippet}
  </Pop>
{/if}
{#if antes}<PopUltima passos={antes.passos} de={antes.de} leitura onfecha={() => (antes = null)} onpuxa={() => {}} onmarcas={() => {}} />{/if}

<style>
  .chama {
    margin-top: -8px;
  }
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    max-width: 960px;
  }
  .viva {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 84px;
    padding: 14px 20px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
    text-align: left;
    transition: border-color 160ms, box-shadow 160ms;
  }
  .viva::before {
    content: '';
    position: absolute;
    left: -1px;
    top: 16px;
    bottom: 16px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
  }
  .viva:hover:not(:disabled) {
    border-color: var(--linha-forte);
    box-shadow: var(--sombra);
  }
  .viva b {
    display: block;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  section {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  h2 {
    display: flex;
    gap: 8px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--linha);
    border-radius: var(--r-g) var(--r-g) 0 0;
    background: var(--nevoa);
    font-size: 13px;
  }
  h2 span {
    color: var(--tinta-3);
    font-weight: 500;
  }
  li {
    min-height: 52px;
    padding: 7px 12px 7px 16px;
    gap: 12px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li b {
    font-weight: 600;
  }
  time {
    width: 46px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 560px) {
    .viva {
      flex-wrap: wrap;
    }
    .viva .bt {
      width: 100%;
    }
    li .solto {
      display: none;
    }
  }
</style>
