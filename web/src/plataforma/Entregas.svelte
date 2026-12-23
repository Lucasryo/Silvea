<script lang="ts">
  import { untrack } from 'svelte';
  import { busca, le, recado } from '../nucleo/api';
  import type { Id, Lista } from '../nucleo/tipos';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { filtroDe, quando } from './console';
  import type { Entrega } from './empresa';

  /** Cada aviso que saiu para o sistema de uma clínica. O corpo não aparece aqui: ele é da clínica. */
  const { qual, onclinica }: { qual: string | null; onclinica: (id: Id) => void } = $props();
  type Ver = 'todas' | Entrega['situacao'];
  let ver = $state<Ver>('todas');
  let v = $state.raw<Entrega[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let n = 0;
  async function olha(mais = false): Promise<void> {
    const vez = ++n;
    try {
      const r = await le<Lista<Entrega>>(`/plataforma/dev/entregas${busca({ ...filtroDe(qual), situacao: ver === 'todas' ? '' : ver, cursor: mais ? (cursor ?? '') : '' })}`);
      if (vez !== n) return;
      v = mais ? [...(v ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      if (vez === n) erro = recado(e);
    }
  }
  $effect(() => {
    void [ver, qual];
    untrack(() => void olha());
  });
  deTempos(() => untrack(() => void (v && !cursor && olha())), 20_000);
  const DIZ: Record<Entrega['situacao'], string> = { certa: 'Chegou', errada: 'Não chegou', espera: 'Vai tentar de novo' };
</script>

<div class="pagina-p">
  <div class="alto"><Segmento nome="Situação" opcoes={[{ v: 'todas', t: 'Todos' }, { v: 'errada', t: 'Não chegaram' }, { v: 'espera', t: 'Tentando' }, { v: 'certa', t: 'Chegaram' }]} valor={ver} onmuda={(x) => (ver = x)} />{#if filtroDe(qual).clinica}<a class="bt solto" href="#entregas">Ver de todas as clínicas</a>{/if}</div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => olha()}>Tentar de novo</button></p>{/if}
  {#if !v && !erro}<Osso n={7} />{/if}
  {#if v?.length}<Tabela nome="Avisos que saíram" vez={v}>
    {#snippet alto()}<th>Aviso</th><th>Clínica</th><th>Situação</th><th class="larga num">Demora</th><th class="num">Quando</th>{/snippet}
    {#snippet linhas()}{#each v! as x (x.id)}<tr data-id={x.id}><td class="um"><b>{x.evento}</b>{#if x.destino}<small>{x.destino}</small>{/if}</td><td class="tres"><button class="nome" onclick={() => onclinica(x.clinica.id)}>{x.clinica.nome}</button></td><td class="quatro"><span class={x.situacao}>{DIZ[x.situacao]}</span><small>{x.erro ?? (x.status ? `Respondeu ${x.status}` : '')}{x.tentativa > 1 ? `${x.erro || x.status ? '. ' : ''}Tentativa ${x.tentativa}` : ''}</small></td><td class="larga num">{x.ms === null ? '' : x.ms >= 1000 ? `${(x.ms / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s` : `${x.ms} ms`}</td><td class="num dois">{quando(x.quando)}</td></tr>{/each}{/snippet}
  </Tabela>{:else if v}<p class="apoio">{ver === 'todas' ? 'Nenhum aviso saiu ainda.' : 'Nenhum aviso assim.'}</p>{/if}
  {#if cursor}<button class="bt solto todo" onclick={() => olha(true)}>Mostrar mais</button>{/if}
</div>

<style>
  .alto {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 14px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .errada {
    color: var(--critico);
    font-weight: 600;
  }
  .espera {
    color: var(--atencao);
    font-weight: 600;
  }
  .nome:hover {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-underline-offset: 4px;
  }
  .nome {
    text-align: left;
    overflow-wrap: anywhere;
  }
  @media (pointer: coarse) {
    .nome {
      min-width: 44px;
      margin-block: -12px;
      padding-block: 12px;
    }
  }
</style>
