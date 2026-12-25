<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import PopMensagens from '../interno/PopMensagens.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { CasoFeito, Feito, Feitos } from './regra';

  /** O que a Silvea fez, em palavras, com o caso atrás de cada número e o desfazer do que ainda dá. */
  const { de, onfecha, onmudou }: { de: Origem | undefined; onfecha: () => void; onmudou: () => void } = $props();
  let dias = $state<1 | 7 | 30>(7);
  let v = $state.raw<Feitos | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let mandar = $state.raw<Origem | null>(null);
  let aberta = $state('');
  let filtro = $state<'tudo' | 'voltaram' | 'esperam' | 'freio'>('tudo');
  async function busca(): Promise<void> {
    try {
      v = await le<Feitos>(`/regras/feitos?dias=${dias}`);
      erro = '';
      if (!v.itens.some((x) => x.regra_id === aberta)) aberta = v.itens[0]?.regra_id ?? '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  function troca(d: typeof dias): void {
    dias = d;
    void busca();
  }
  const estado = (c: CasoFeito): string => {
    if (c.situacao === 'mostrou') return 'Só mostrou';
    if (c.situacao !== 'fez') return c.porque ?? '';
    if (c.tarefa !== null) return c.tarefa_feita ? 'Tarefa feita' : 'Tarefa na lista';
    return { pronta: 'Espera o seu sim', falhou: 'Não saiu, tente de novo', aprovada: 'Sai na hora certa', enviada: 'Saiu', cancelada: 'Cancelada na fila' }[c.mensagem ?? 'pronta'];
  };
  const vistos = (x: Feito): CasoFeito[] => x.casos.filter((c) => filtro === 'tudo' || (filtro === 'voltaram' ? c.voltou_em : filtro === 'esperam' ? c.situacao === 'fez' && (c.mensagem === 'pronta' || c.mensagem === 'falhou') : ['segurou', 'retirou', 'desfeito'].includes(c.situacao)));
  async function desfaz(ids: Id[]): Promise<void> {
    indo = true;
    try {
      const r = await pede<{ desfeitos: number; ja_tinham_ido: number }>('POST', '/regras/feitos/desfazer', { ids });
      avisos.mostra(`${plural(r.desfeitos, 'coisa desfeita', 'coisas desfeitas')}.${r.ja_tinham_ido ? ` ${plural(r.ja_tinham_ido, 'já tinha ido', 'já tinham ido')}.` : ''}`);
      filtro = 'tudo';
      onmudou();
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
  const quando = (t: string): string => `${alta(diaFalado(partes(t, sessao.fuso).dia, sessao.hoje))}, ${horaDe(t, sessao.fuso)}`;
</script>

<Pop titulo="O que a Silvea fez" sub={v?.frase ?? ''} {de} tipo="gaveta" largura={640} {onfecha}>
  {#snippet children(fecha)}
    <div class="tudo">
      <div class="linha" role="group" aria-label="Período">{#each [[1, 'De ontem para cá'], [7, 'Semana'], [30, 'Mês']] as const as [d, t] (d)}<button class="pilula" aria-pressed={dias === d} onclick={() => troca(d)}>{t}</button>{/each}</div>
      {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
      {:else if !v}<Osso n={5} />
      {:else if !v.itens.length}<p class="apoio">Nenhuma rotina precisou agir neste período.</p>
      {:else}
        {#each v.itens as x, i (x.regra_id)}
          {const casos = $derived(vistos(x))}
          {const voltam = $derived(x.casos.filter((c) => c.da_para_voltar).map((c) => c.id))}
          <section class={['cartao sobe', { aberta: aberta === x.regra_id }]} style:--i={i}>
            <button class="topo" aria-expanded={aberta === x.regra_id} onclick={() => { aberta = aberta === x.regra_id ? '' : x.regra_id; filtro = 'tudo'; }}><b>{x.nome}</b><span>{x.frase}</span></button>
            {#if aberta === x.regra_id}
              <div class="dentro surge">
                <div class="linha quebra">
                  <button class="pilula" aria-pressed={filtro === 'tudo'} onclick={() => (filtro = 'tudo')}>Tudo</button>
                  {#if x.voltaram}<button class="pilula" aria-pressed={filtro === 'voltaram'} onclick={() => (filtro = 'voltaram')}>{x.voltaram} {x.voltou}</button>{/if}
                  {#if x.esperam}<button class="pilula" aria-pressed={filtro === 'esperam'} onclick={() => (filtro = 'esperam')}>{plural(x.esperam, 'espera o sim', 'esperam o sim')}</button>{/if}
                  {#if x.segurou + x.retirou + x.desfeitos}<button class="pilula" aria-pressed={filtro === 'freio'} onclick={() => (filtro = 'freio')}>{plural(x.segurou + x.retirou + x.desfeitos, 'não foi', 'não foram')}</button>{/if}
                </div>
                {#if x.esperam && sessao.pode('GerenciarCampanhas')}<button class="bt tinta" onclick={(e) => (mandar = origemDe(e))}>Ler e mandar</button>{/if}
                <ol>
                  {#each casos as c (c.id)}
                    <li>
                      <div class="cresce">
                        <p class="nome">{#if c.paciente_id}<button class="titulo" onclick={() => { fecha(); rota.vai(`/pacientes/${c.paciente_id}`); }}>{c.nome ?? pal.Um}</button>{:else}<b>{c.tarefa ? 'Equipe' : (c.nome ?? 'Equipe')}</b>{/if}<small>{quando(c.quando)}</small></p>
                        {#if c.texto}<p class="disse">{c.texto}</p>{/if}
                        <p class="estado">{estado(c)}{#if c.voltou_em}<b>{alta((x.voltou ?? 'voltaram').replace(/aram\b/, 'ou'))} {quando(c.voltou_em).toLowerCase()}</b>{/if}</p>
                      </div>
                      {#if c.da_para_voltar}<button class="bt solto" disabled={indo} onclick={() => desfaz([c.id])}>Desfazer</button>{/if}
                    </li>
                  {/each}
                </ol>
                {#if voltam.length > 1}<button class="bt" disabled={indo} onclick={() => desfaz(voltam)}>Desfazer as {voltam.length} que ainda estão aqui</button>{/if}
              </div>
            {/if}
          </section>
        {/each}
        <p class="miudo">Só conta quem fez algo depois de a mensagem sair de verdade. Parte dessas pessoas talvez fizesse sozinha.{v.cortada ? ' A lista mostra os mais recentes; os números contam todos.' : ''}</p>
      {/if}
    </div>
    {#if mandar}<PopMensagens de={mandar} onfecha={() => { mandar = null; onmudou(); void busca(); }} />{/if}
  {/snippet}
</Pop>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .topo {
    display: grid;
    gap: 4px;
    width: 100%;
    padding: 14px 16px;
    border-radius: var(--r-g);
    text-align: left;
  }
  .topo:hover {
    background: var(--nevoa);
  }
  .topo span {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
  }
  b {
    font-weight: 600;
  }
  .dentro {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    padding: 2px 16px 16px;
  }
  li {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 0;
    border-top: 1px solid var(--linha);
  }
  li > .cresce {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .nome {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 10px;
  }
  .titulo {
    position: relative;
    font-weight: 600;
  }
  /* O nome se toca com folga, sem abrir a linha. */
  .titulo::after {
    content: '';
    position: absolute;
    inset: 50% -8px auto;
    height: var(--alvo);
    transform: translateY(-50%);
  }
  .titulo:hover {
    text-decoration: underline;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .disse {
    color: var(--tinta-2);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .estado {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    font-size: 13px;
  }
  .estado b {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
</style>
