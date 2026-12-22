<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, duracao, horaDe, idade } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Atendimento, Compromisso } from '../nucleo/tipos';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** Para quem atende, o dia é uma pessoa por vez. Um botão grande leva a ela, e ao lado fica quem vem depois. */
  const { meu, onabre }: { meu: string; onabre: (c: Compromisso, de: Origem) => void } = $props();
  const hoje = $derived(agenda.doDia(sessao.hoje).filter((c) => c.profissional_id === meu));
  const chegou = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const fila = $derived([
    ...hoje.filter((c) => c.situacao === 'atendimento'),
    ...hoje.filter((c) => c.situacao === 'chegou').sort((a, b) => (chegou(a) < chegou(b) ? -1 : 1)),
    ...hoje.filter((c) => c.situacao === 'confirmado' || c.situacao === 'marcado'),
  ]);
  const c = $derived(fila[0]);
  const f = $derived(c && fichas.de(c.paciente.id));
  $effect(() => {
    if (c) fichas.busca(c.paciente.id);
  });
  let indo = $state(false);
  const minutos = (q: string): number => Math.max(0, Math.round((sessao.agora - Date.parse(q)) / 60_000));
  const estado = (x: Compromisso): string =>
    x.situacao === 'atendimento' ? (x.comecou_em && minutos(x.comecou_em) ? `com você há ${duracao(minutos(x.comecou_em))}` : 'com você agora')
    : x.situacao === 'chegou' ? (minutos(chegou(x)) ? `na recepção há ${duracao(minutos(chegou(x)))}` : 'acabou de chegar')
    : `às ${horaDe(x.inicio, sessao.fuso)}, ${x.atraso_min ? `avisou que atrasa ${x.atraso_min} min` : x.situacao === 'confirmado' ? 'confirmou' : 'ainda não confirmou'}`;
  async function atende(x: Compromisso): Promise<void> {
    indo = true;
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), compromisso_id: x.id }, { repete: true });
      rota.vai(`/atendimento/${a.id}`);
    } catch (e) {
      avisos.ruim(recado(e));
      indo = false;
    }
  }
</script>

{#if c}
  <section class="cartao sobe" aria-label="Sua próxima pessoa">
    <div class="ela">
      <Rosto nome={c.paciente.nome} t={72} vivo={c.situacao !== 'marcado' && c.situacao !== 'confirmado'} />
      <div class="cresce">
        <p class="apoio">{c.situacao === 'atendimento' ? 'Em atendimento' : c.situacao === 'chegou' ? 'Pode chamar' : 'A seguir'}</p>
        <h2><Pessoa id={c.paciente.id} nome={c.paciente.nome} /></h2>
        <p>{[f && anos(idade(f.nascimento, sessao.hoje)), agenda.nomeTipo(c.tipo_id).toLowerCase(), estado(c)].filter(Boolean).join(', ')}</p>
        {#if c.nota}<p class="nota"><Icone nome="nota" t={18} />{c.nota}</p>{/if}
      </div>
      <div class="acoes">
        {#if sessao.pode('EditarProntuario')}<button class="bt tinta" disabled={indo} onclick={() => atende(c)}>{c.situacao === 'atendimento' ? 'Voltar ao atendimento' : `Atender ${primeiro(c.paciente.nome)}`}</button>{/if}
        <button class="bt solto" onclick={(e) => onabre(c, origemDe(e))}>O horário</button>
      </div>
    </div>
    {#if fila.length > 1}
      <ul>{#each fila.slice(1, 4) as x, i (x.id)}<li class="sobe" style:--i={i + 1}><button onclick={(e) => onabre(x, origemDe(e))}><Rosto nome={x.paciente.nome} t={34} /><span><b class="corta">{x.paciente.nome}</b><small>{estado(x)}</small></span></button></li>{/each}</ul>
    {/if}
  </section>
{:else if agenda.pronta}
  <section class="cartao sobe livre"><h2>{hoje.length ? 'Você atendeu todo mundo de hoje' : 'Ninguém marcado com você hoje'}</h2><p class="apoio">{hoje.length ? 'Se alguém encaixar, aparece aqui na hora.' : 'Quando a recepção marcar, a primeira pessoa aparece aqui.'}</p></section>
{/if}

<style>
  section {
    overflow: hidden;
    position: relative;
  }
  /* O fio de âmbar é sempre o agora. */
  section:not(.livre)::before {
    content: '';
    position: absolute;
    left: 0;
    top: 20px;
    height: 72px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
  }
  .livre {
    padding: 22px 24px;
    box-shadow: none;
    border-color: var(--linha);
  }
  .ela {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 22px 24px;
  }
  h2 {
    font-size: 20px;
    letter-spacing: -0.03em;
  }
  .nota {
    display: flex;
    gap: 8px;
    margin-top: 8px;
    color: var(--tinta-2);
  }
  .acoes {
    display: grid;
    gap: 4px;
  }
  .acoes .tinta {
    min-height: 44px;
    padding: 0 26px;
    font-size: 14px;
  }
  ul {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    border-top: 1px solid var(--linha);
    background: var(--nevoa);
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 50px;
    padding: 8px 18px;
    text-align: left;
  }
  li button:hover {
    background: var(--linha);
  }
  li span:last-child {
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .ela {
      flex-wrap: wrap;
      gap: 14px;
      padding: 18px;
    }
    .ela .cresce {
      flex-basis: 60%;
    }
    .acoes {
      width: 100%;
    }
    ul {
      grid-template-columns: 1fr;
    }
  }
</style>
