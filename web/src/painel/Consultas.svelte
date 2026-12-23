<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** O dia em um número, a barra de como ele anda e a próxima pessoa com a ação ao lado. */
  const { so, onabre }: { so: string | null; onabre: (c: Compromisso, de: Origem) => void } = $props();
  const dia = $derived(agenda.doDia(sessao.hoje).filter((c) => !so || c.profissional_id === so));
  const n = (...s: string[]): number => dia.filter((c) => s.includes(c.situacao)).length;
  const partes = $derived([
    { t: n('finalizado') === 1 ? 'feita' : 'feitas', n: n('finalizado'), c: 'var(--tinta)' },
    { t: `em ${pal.ato}`, n: n('atendimento'), c: '#a4a5a9' },
    { t: pal.espera, n: n('chegou'), c: 'var(--ambar)' },
    { t: 'pela frente', n: n('confirmado', 'marcado'), c: 'var(--linha-forte)' },
    { t: n('faltou') === 1 ? 'faltou' : 'faltaram', n: n('faltou'), c: 'var(--critico)' },
  ].filter((p) => p.n));
  const prox = $derived(dia.find((c) => c.situacao === 'chegou') ?? dia.find((c) => (c.situacao === 'confirmado' || c.situacao === 'marcado') && Date.parse(c.fim) > sessao.agora));
  const espera = $derived(prox?.chegou_em ? Math.max(0, Math.round((sessao.agora - Date.parse(prox.chegou_em)) / 60_000)) : 0);
</script>

<section class="bandeja" aria-labelledby="t-con">
  <header><h2 id="t-con" class="cresce">{pal.ato === 'sessão' ? (so ? 'Suas sessões de hoje' : 'Sessões de hoje') : so ? 'Suas consultas de hoje' : 'Consultas de hoje'}</h2><a class="dedo" href="/agenda" {@attach liga}>Abrir a agenda</a></header>
  <div class="miolo">
    <div class="alto"><strong class="valor">{dia.length}</strong>
      <ul>{#each partes as p (p.t)}<li><i style:background={p.c}></i><b>{p.n}</b> {p.t}</li>{/each}</ul>
    </div>
    <div class="barra" aria-hidden="true">{#each partes as p (p.t)}<i style:flex={p.n} style:background={p.c}></i>{/each}</div>
    {#if prox}
      <div class="prox">
        <span class={['etiqueta', prox.situacao === 'chegou' ? 'agora' : '']}>{prox.situacao === 'chegou' ? `Espera há ${duracao(espera)}` : `Próxima, ${horaDe(prox.inicio, sessao.fuso)}`}</span>
        <button class="cresce corta" onclick={(e) => onabre(prox, origemDe(e))}><b>{prox.paciente.nome}</b> <span>{agenda.nomeTipo(prox.tipo_id)} com {agenda.prof(prox.profissional_id)?.curto ?? ''}</span></button>
        {#if prox.situacao === 'chegou' && sessao.pode('MovimentarFila')}<button class="bt tinta" onclick={() => void agenda.passa(prox.id, 'atendimento')}>Chamar</button>
        {:else if sessao.pode('MovimentarFila')}<button class="bt" onclick={() => void agenda.passa(prox.id, 'chegou')}>Chegou</button>{/if}
      </div>
    {:else}<p class="prox apoio">{dia.length ? 'Ninguém mais marcado para hoje.' : 'Ninguém marcado para hoje.'}</p>{/if}
  </div>
</section>

<style>
  h2 {
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0;
  }
  header a {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  header a:hover {
    color: var(--tinta);
  }
  .miolo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: space-between;
    gap: 12px;
  }
  .alto {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 2px 14px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  li i {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 6px;
    border-radius: 2px;
    vertical-align: 1px;
  }
  b {
    font-weight: 600;
    color: var(--tinta);
  }
  .barra {
    display: flex;
    gap: 2px;
    height: 9px;
  }
  .barra i {
    border-radius: 2px;
    transition: flex 500ms var(--curva);
  }
  .barra i:first-child {
    border-radius: 5px 2px 2px 5px;
  }
  .barra i:last-child {
    border-radius: 2px 5px 5px 2px;
  }
  .prox {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    margin-bottom: -4px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .agora {
    background: var(--ambar-suave);
    color: var(--atencao);
  }
  .prox button.corta {
    min-height: var(--alvo);
    text-align: left;
  }
  .prox span {
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .alto {
      display: grid;
      gap: 6px;
    }
    ul {
      justify-content: flex-start;
    }
    .prox {
      flex-wrap: wrap;
    }
    /* O nome não se corta: quem chama precisa ler inteiro. */
    .prox button.corta {
      flex: 1 0 100%;
      min-height: var(--alvo);
      white-space: normal;
    }
    .prox .bt {
      flex: 1 0 100%;
    }
  }
  .prox .agora {
    color: var(--atencao);
  }
</style>
