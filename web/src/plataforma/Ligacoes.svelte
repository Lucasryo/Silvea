<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { ha, milhar } from './console';
  import type { LigacaoNossa } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { posso } from './posso.svelte';

  /** O que as clínicas ligaram a outros sistemas: quem usa, o que falha, e o freio de mão para quando o outro lado cai para todas. */
  const { aba, onclinica }: { aba: 'clinicas' | 'nossas'; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<{ itens: LigacaoNossa[] }>(() => '/plataforma/ligacoes');
  deTempos(() => void (aba === 'clinicas' && f.olha()), 30_000);
  let pop = $state.raw<{ x: LigacaoNossa; de: Origem } | null>(null);
  let motivo = $state('');
  let indo = $state(false);
  let erro = $state('');
  const parou = $derived((f.v?.itens ?? []).filter((x) => x.parada).length);
  const itens = $derived([...(f.v?.itens ?? [])].sort((a, b) => Number(!!b.parada) - Number(!!a.parada) || b.com_problema.length - a.com_problema.length || b.clinicas - a.clinicas));
  const mal = $derived(itens.reduce((t, x) => t + x.com_problema.length, 0));
  async function para(x: LigacaoNossa, fecha?: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/plataforma/ligacoes/${x.id}/parar`, { motivo: motivo.trim() }, { repete: false });
      fecha?.();
      avisos.mostra(`${x.nome}: parada em todas.`, () => void volta(x));
      await f.olha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function volta(x: LigacaoNossa): Promise<void> {
    try {
      await pede('POST', `/plataforma/ligacoes/${x.id}/voltar`, {}, { repete: false });
      avisos.mostra(`${x.nome}: funcionando de novo.`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
    await f.olha();
  }
  const MOTIVOS = ['O outro lado está fora do ar. Voltamos assim que ele voltar.', 'Estamos corrigindo um defeito. Volta em breve.'];
</script>

<Faixa><Abas nome="Ligações" opcoes={[{ v: 'clinicas', t: 'Das clínicas' }, ...(posso('equipe') ? [{ v: 'nossas' as const, t: 'As nossas' }] : [])]} valor={aba} onmuda={(x) => (location.hash = x === 'nossas' ? 'provedores' : 'ligacoes')} naFaixa /></Faixa>
<div class="pagina-p">
  {#if aba === 'nossas'}{#await import('./Provedores.svelte') then { default: Provedores }}<Provedores />{/await}
  {:else}
    <Espera {f} n={6} />
    {#if f.v}
      <p class="frase">{mal ? `${plural(mal, 'clínica está', 'clínicas estão')} com uma ligação caída.` : parou ? `${plural(parou, 'ligação está parada', 'ligações estão paradas')} em todas as clínicas.` : 'Todas as ligações respondendo.'} <span>As contas são das últimas 24 horas.</span></p>
      <ul>{#each itens as x (x.id)}{const total = $derived(x.certas + x.erradas)}<li class={{ parada: x.parada }}>
        <div class="linha quebra"><span class="nome"><b>{x.nome}</b><small>{x.clinicas ? plural(x.clinicas, 'clínica usa', 'clínicas usam') : 'Ninguém usa ainda'}</small></span>
          <span class="cresce conta">{#if x.parada}<b class="mal">Parada em todas</b><small>{x.parada.motivo} Foi {ha(x.parada.desde)}{x.parada.quem ? `, por ${x.parada.quem}` : ''}.</small>{:else if total}<span>{x.certas ? milhar(x.certas) : 'Nenhuma'} {x.certas <= 1 ? 'passou' : 'passaram'}, {x.erradas ? '' : 'nenhuma falhou'}{#if x.erradas}<b class={{ mal: x.erradas / total > 0.05 }}>{milhar(x.erradas)} {x.erradas === 1 ? 'falhou' : 'falharam'}</b>{/if}</span><i aria-hidden="true"><u style:flex-grow={x.certas}></u>{#if x.erradas}<u class="falhou" style:flex-grow={Math.max(x.erradas, total * 0.008)}></u>{/if}</i>{:else}<small>Nada passou nas últimas 24 horas</small>{/if}</span>
          {#if x.id === 'avisos'}<a class="bt solto" href="#entregas">Ver um por um</a>{/if}
          {#if posso('operacao')}{#if x.parada}<button class="bt tinta" onclick={() => volta(x)}>Voltar em todas</button>{:else}<button class="bt" onclick={(e) => { motivo = erro = ''; pop = { x, de: origemDe(e) }; }}>Parar em todas</button>{/if}{/if}</div>
        {#if x.com_problema.length}<ul class="mal-l">{#each x.com_problema as p (p.clinica.id)}<li><button class="trecho" onclick={() => onclinica(p.clinica.id)}>{p.clinica.nome}</button><span>{p.erro ?? 'Só falha'}{p.desde ? `. A última tentativa foi ${ha(p.desde)}` : ''}</span></li>{/each}</ul>{/if}
      </li>{/each}</ul>
      {#if !itens.length}<p class="apoio">Nenhuma ligação cadastrada neste servidor ainda.</p>{/if}
    {/if}
  {/if}
</div>
{#if pop}{const x = $derived(pop!.x)}<Pop titulo="Parar {x.nome} em todas" de={pop.de} largura={400} onfecha={() => (pop = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void para(x, fecha); }}><p>{x.clinicas ? `${plural(x.clinicas, 'clínica deixa', 'clínicas deixam')} de usar agora.` : 'Ninguém usa hoje.'} O que estava para sair espera na fila, e nada se perde.</p><label class="campo"><span>Por que parou. A gerência das clínicas lê isto</span><textarea class="entrada" rows="2" required minlength="3" maxlength="200" data-foco bind:value={motivo}></textarea></label><div class="moldes">{#each MOTIVOS as m (m)}<button type="button" class="pilula" onclick={() => (motivo = m)}>{m}</button>{/each}</div>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt critico todo" disabled={indo || motivo.trim().length < 3}>Parar em todas agora</button></form>{/snippet}</Pop>{/if}

<style>
  .frase {
    margin-bottom: 16px;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  .pagina-p > ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .pagina-p > ul > li {
    padding: 14px 16px;
  }
  .pagina-p > ul > li + li {
    border-top: 1px solid var(--linha);
  }
  .parada {
    background: var(--nevoa);
  }
  .linha {
    gap: 12px 20px;
  }
  .nome {
    width: 240px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .conta {
    min-width: 200px;
  }
  .conta b {
    font-weight: 600;
  }
  .mal {
    color: var(--critico);
  }
  i {
    display: flex;
    gap: 2px;
    height: 6px;
    margin-top: 6px;
  }
  u {
    flex-basis: 0;
    border-radius: 3px;
    background: #c9cacb;
  }
  .falhou {
    background: var(--critico);
  }
  .mal-l {
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px dashed var(--linha-forte);
  }
  .mal-l li {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
  }
  .moldes {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .moldes .pilula {
    height: auto;
    min-height: var(--alvo);
    padding-block: 6px;
    text-align: left;
    white-space: normal;
  }
  @media (pointer: coarse) {
    .mal-l .trecho {
      margin-block: -12px;
      padding-block: 12px;
    }
  }
</style>
