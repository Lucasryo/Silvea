<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { busca as q, le, recado } from '../nucleo/api';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { conta, mil, nomeDoArquivo, parece, type Conta, type Mudanca, type Parte } from './mudanca';
  import PopCampo from './PopCampo.svelte';
  import { FORA, troca, type Linha } from './regra';

  /** Uma lista por dentro: o que ela é, o que entendi de cada coluna e o que cada linha vai virar. */
  interface Props { m: Mudanca; p: Parte; de: Origem; onfecha: () => void; onmuda: (corpo: { tipo?: string; colunas?: (string | null)[] }) => Promise<void> }
  const { m, p, de, onfecha, onmuda }: Props = $props();
  let tipo = $state(untrack(() => p.tipo));
  let mapa = $state.raw(untrack(() => p.colunas.map((c) => c.campo)));
  let campo = $state.raw<{ i: number; de: Origem } | null>(null);
  let so = $state<Conta | ''>(untrack(() => (['erro', 'nova', 'completa', 'entrou', 'ficou', 'repete'] as const).find((s) => p.contas?.[s]) ?? ''));
  let linhas = $state.raw<Linha[]>([]);
  let mais = $state<number | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const muda = $derived(m.situacao === 'conferida' && p.tipo !== 'arquivos' && p.folha !== 'agenda');
  const campos = $derived(m.tipos.find((t) => t.id === tipo)?.campos ?? []);
  const mudou = $derived(tipo !== p.tipo || mapa.some((c, i) => c !== p.colunas[i]!.campo));
  const DIZ: Partial<Record<Conta, string>> = { nova: 'vão entrar', completa: 'completam fichas daqui', entrou: 'entraram', completou: 'completaram fichas', repete: 'já estão aqui', erro: 'com problema', ficou: 'ficaram, já em uso', voltou: 'saíram' };
  const quais = $derived((Object.keys(DIZ) as Conta[]).filter((c) => p.contas?.[c]));
  async function busca(cursor: number | null): Promise<void> {
    if (!so) return;
    const qual = so;
    const r = await le<{ itens: Linha[]; cursor: number | null }>(`/importacoes/${p.id}/linhas${q({ situacao: qual, cursor })}`).catch((e: unknown) => void (erro = recado(e)));
    if (!r || qual !== so) return;
    linhas = cursor ? [...linhas, ...r.itens] : r.itens;
    mais = r.cursor;
  }
  $effect(() => {
    void so;
    untrack(() => void busca(null));
  });
  async function guarda(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      // Trocou a lista sem mexer nas colunas: a Silvea lê as colunas de novo, com os nomes da lista certa.
      const mexeu = mapa.some((c, i) => c !== p.colunas[i]!.campo);
      await onmuda({ ...(tipo !== p.tipo && { tipo }), ...(mexeu && { colunas: mapa }) });
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={p.folha === 'agenda' ? 'Quem só estava na agenda' : nomeDoArquivo(p.arquivo) + (p.folha ? `, ${p.folha}` : '')} sub="{mil(p.total)} {p.total === 1 ? 'linha' : 'linhas'}. {parece(p)}." {de} tipo="gaveta" largura={620} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if muda}
        <label class="campo"><span>Esta lista é de</span><select class="entrada" bind:value={tipo} onchange={() => (mapa = p.colunas.map((c) => (tipo === p.tipo ? c.campo : null)))}>{#each m.tipos as t (t.id)}<option value={t.id}>{t.id === 'fora' ? 'Nada disto, não trazer' : t.nome}</option>{/each}</select></label>
        {#if tipo !== 'fora' && tipo === p.tipo}
          <section aria-label="O que entendi de cada coluna"><h3>O que entendi de cada coluna</h3>
            <ul class="colunas">{#each p.colunas as c, i (i)}{const f = $derived(campos.find((x) => x.id === mapa[i]))}
              <li class="sobe" style:--i={Math.min(i, 8)}><button onclick={(e) => (campo = { i, de: origemDe(e) })} aria-label="{c.nome}: {f?.nome ?? (mapa[i] === FORA ? 'não vai entrar' : 'vai para a ficha como está')}. Trocar"><span class="dela"><b class="corta">{c.nome}</b><small class="corta">{c.exemplos.filter(Boolean).slice(0, 2).join(', ') || (p.escondida ? 'Texto de saúde' : 'Vazia')}</small></span><span class={['vira', { fora: !f }]}>{f?.nome ?? (mapa[i] === FORA ? 'Não vai entrar' : 'Como está')}</span></button></li>{/each}</ul>
            <p class="apoio">O que não tem campo aqui vai inteiro para a ficha do {pal.um}, em Trouxe do outro sistema. Nada se perde.</p>
          </section>
        {:else if tipo !== p.tipo && tipo !== 'fora'}<p class="aviso surge">Leio as colunas de novo com os nomes desta lista e confiro cada linha.</p>{/if}
      {/if}
      {#if quais.length && !mudou}
        <section aria-label="O que cada linha vira"><h3>{m.situacao === 'conferida' ? `De ${mil(p.total)}, ${mil(conta(p, 'nova'))} vão entrar${conta(p, 'completa') ? ` e ${mil(conta(p, 'completa'))} completam o que já está aqui` : ''}` : 'O que aconteceu com cada linha'}</h3>
          <div class="linha quebra">{#each quais as c (c)}<button class="pilula" aria-pressed={so === c} onclick={() => (so = c)}>{mil(conta(p, c))} {DIZ[c]}</button>{/each}</div>
          <ol>{#each linhas as l (l.linha)}<li><span class="n">{l.linha}</span><b class="corta">{l.nome ?? 'Sem nome'}</b>{#if l.porque}<span class={['porque', { ruim: l.situacao === 'erro' }]}>{l.porque}</span>{/if}</li>{/each}</ol>
          {#if mais}<button class="bt solto" onclick={() => busca(mais)}>Ver mais linhas</button>{/if}
        </section>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
  {#snippet pe(fecha)}{#if muda && mudou}<span class="miudo cresce">Nada entrou ainda.</span><button class="bt tinta" disabled={indo} onclick={() => guarda(fecha)}>{indo ? 'Guardando' : 'É isto, conferir de novo'}</button>{:else}<button class="bt" onclick={fecha}>Fechar</button>{/if}{/snippet}
</Pop>
{#if campo}{const i = $derived(campo.i)}<PopCampo coluna={p.colunas[i]!} atual={mapa[i] ?? null} usados={mapa} {campos} de={campo.de} nada="Ir para a ficha como está" fora={FORA} onfecha={() => (campo = null)} onescolhe={(c) => (mapa = troca(mapa, i, c))} />{/if}

<style>
  h3 {
    margin-bottom: 10px;
  }
  .colunas button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 200px);
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 48px;
    padding: 6px 4px;
    border-top: 1px solid var(--linha);
    transition: background-color 140ms;
  }
  .colunas button:hover {
    background: var(--nevoa);
  }
  .dela b,
  .dela small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vira {
    padding: 5px 10px;
    border-radius: var(--r-p);
    background: var(--suave);
    font-size: 13px;
    font-weight: 600;
  }
  .vira.fora {
    background: var(--nevoa);
    color: var(--tinta-2);
    font-weight: 400;
  }
  .colunas + .apoio {
    margin-top: 10px;
  }
  .aviso {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  ol {
    margin-top: 10px;
  }
  ol li {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr);
    gap: 2px 10px;
    padding: 9px 4px;
    border-top: 1px solid var(--linha);
  }
  .n {
    color: var(--tinta-3);
    font-size: 13px;
  }
  .porque {
    grid-column: 2;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ruim {
    color: var(--critico);
  }
</style>
