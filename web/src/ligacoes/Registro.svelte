<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { busca, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Lista } from '../nucleo/tipos';
  import Segmento from '../pecas/Segmento.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import type { Ligacao, Passou } from './tipos';

  /** Tudo que saiu e tudo que entrou, por 30 dias. A palavra diz o sentido, e a frase diz o quê, sem mostrar de quem. */
  const { ligacoes, qual }: { ligacoes: Ligacao[]; qual: string | null } = $props();
  let so = $state<'' | 'errada'>('');
  let l = $state.raw<Passou[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let n = 0;
  async function olha(mais = false): Promise<void> {
    const eu = ++n;
    try {
      const r = await le<Lista<Passou>>(`/ligacoes/registro${busca({ ligacao: qual ?? '', situacao: so, cursor: mais ? (cursor ?? '') : '' })}`);
      if (eu !== n) return;
      l = mais ? [...(l ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      if (eu === n) erro = recado(e);
    }
  }
  $effect(() => {
    void [qual, so];
    l = null;
  });
  deTempos(() => {
    void [qual, so];
    return untrack(() => (l && l.length > 50 ? undefined : olha()));
  }, 20_000);
  const nome = (id: string): string => ligacoes.find((x) => x.id === id)?.nome ?? alta(id.replaceAll('_', ' '));
  const dias = $derived(Object.entries(Object.groupBy(l ?? [], (x) => partes(x.quando, sessao.fuso).dia)));
</script>

<div class="pagina">
  <div class="linha quebra filtro"><label class="so-leitor" for="qual">Qual ligação</label><select id="qual" class="entrada" value={qual ?? ''} onchange={(e) => rota.vai(`/ligacoes/registro${e.currentTarget.value ? `?de=${e.currentTarget.value}` : ''}`, true)}><option value="">Todas as ligações</option>{#each ligacoes.filter((x) => x.estado !== 'espera_contrato') as x (x.id)}<option value={x.id}>{x.nome}</option>{/each}</select><Segmento nome="O que mostrar" opcoes={[{ v: '', t: 'Tudo' }, { v: 'errada', t: 'Só o que falhou' }]} valor={so} onmuda={(x) => (so = x)} /></div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => olha()}>Tentar de novo</button></p>{/if}
  {#if !l}{#if !erro}<Osso n={6} />{/if}
  {:else if !l.length}<p class="vazio">{so ? 'Nada falhou nos últimos 30 dias.' : 'Nada passou por aqui nos últimos 30 dias. Leitura de outro sistema que deu certo não vira linha: só entra na conta da ligação. A de uma IA vira sempre.'}</p>
  {:else}{#each dias as [dia, itens] (dia)}<h2>{alta(diaFalado(dia, sessao.hoje))}</h2><ul>{#each itens ?? [] as x (x.id)}<li><time>{horaDe(x.quando, sessao.fuso)}</time><span class="sentido">{x.sentido === 'saiu' ? 'Enviado' : 'Recebido'}</span><span class="cresce"><b>{x.o_que}</b><small>{nome(x.ligacao)}{x.erro && x.situacao !== 'certa' ? `. ${x.erro}` : ''}</small></span><span class={['como', { mal: x.situacao === 'errada' }]}>{x.situacao === 'certa' ? 'Certo' : x.situacao === 'espera' ? 'Na fila' : x.situacao === 'retirada' ? 'Desfeito' : `Falhou${x.status ? `, ${x.status}` : ''}`}</span></li>{/each}</ul>{/each}
    {#if cursor}<button class="bt todo mais" onclick={() => olha(true)}>Ver mais antigas</button>{:else}<p class="apoio mais">É tudo. O registro guarda 30 dias, sem o que foi escrito e sem nome de {pal.um}. Leitura de outro sistema que deu certo só entra na conta da ligação. A de uma IA vira sempre linha.</p>{/if}{/if}
</div>

<style>
  .filtro {
    margin-bottom: 8px;
  }
  select {
    width: auto;
    max-width: 100%;
  }
  h2 {
    margin: 22px 0 6px;
    font-size: 14px;
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 48px;
    padding: 7px 0;
    border-top: 1px solid var(--linha);
  }
  time {
    flex: none;
    width: 44px;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  .sentido {
    flex: none;
    width: 52px;
    color: var(--tinta-2);
  }
  b {
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .como {
    flex: none;
    color: var(--tinta-2);
  }
  .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  .vazio {
    padding: 40px 0;
    color: var(--tinta-2);
  }
  .mais {
    margin-top: 16px;
  }
  @media (max-width: 480px) {
    li {
      gap: 8px;
    }
  }
</style>
