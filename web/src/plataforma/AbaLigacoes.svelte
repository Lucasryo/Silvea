<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { busca } from '../nucleo/api';
  import type { Lista } from '../nucleo/tipos';
  import { ha, quando } from './console';
  import type { Entrega, LigacaoNossa } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** O que está caído nesta clínica e os últimos avisos que saíram dela. O segredo e o conteúdo são da clínica, e não chegam aqui. */
  const { c }: { c: ClinicaDaPlataforma } = $props();
  const f = new Fonte<{ itens: LigacaoNossa[] }>(() => '/plataforma/ligacoes');
  const e = new Fonte<Lista<Entrega>>(() => `/plataforma/dev/entregas${busca({ clinica: c.id })}`);
  onMount(() => void Promise.all([f.olha(), e.olha()]));
  const caidas = $derived((f.v?.itens ?? []).flatMap((l) => l.com_problema.filter((p) => p.clinica.id === c.id).map((p) => ({ l, p }))));
  const paradas = $derived((f.v?.itens ?? []).filter((l) => l.parada));
  const saiu = $derived((e.v?.itens ?? []).filter((x) => x.clinica.id === c.id).slice(0, 8));
</script>

<Espera {f} n={3} />
{#if f.v}
  <section>{#if !c.modulos.includes('api')}<p>O recurso Ligações está desligado nesta clínica. Se o plano dela alcança, quem liga é a gerência, em Configurações.</p>
    {:else if caidas.length}<ul>{#each caidas as { l, p } (l.id)}<li><b>{l.nome}</b><span class="mal">{p.erro ?? 'Só falha'}{p.desde ? `. A última tentativa foi ${ha(p.desde)}` : ''}</span></li>{/each}</ul>
    {:else}<p>Nada caído agora.</p>{/if}
    {#if paradas.length}<p class="apoio">Paradas por nós em todas as clínicas: {paradas.map((l) => l.nome).join(', ')}.</p>{/if}</section>
  <section><h2>Últimos avisos que saíram</h2>{#if saiu.length}<ul>{#each saiu as x (x.id)}<li><b>{x.evento}</b><span class={x.situacao}>{x.situacao === 'certa' ? 'Chegou' : x.situacao === 'espera' ? 'Vai tentar de novo' : `Não chegou${x.erro ? `. ${x.erro}` : ''}`}</span><time>{quando(x.quando)}</time></li>{/each}</ul><a class="bt" href="#entregas/clinica={c.id}">Ver todos</a>{:else if e.v}<p class="apoio">Nenhum nos últimos 30 dias.</p>{:else}<Espera f={e} n={3} />{/if}</section>
{/if}

<style>
  section + section {
    margin-top: 24px;
  }
  h2 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 12px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  li span {
    grid-row: 2;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mal,
  li .errada {
    color: var(--critico);
  }
  time {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .bt {
    margin-top: 12px;
  }
</style>
