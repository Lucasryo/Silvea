<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaCurto, diaFalado, partes } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import Acha from '../pecas/novas/Acha.svelte';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { exporta, filtroDe, milhar } from './console';
  import { cabem, FUSO } from './dados';
  import Fio from './Fio.svelte';
  import SenhasDivididas from './SenhasDivididas.svelte';
  import { tamanho } from './sistema';

  /** Quem usa, quanto, e quem está largando. É contagem: nunca diz quem da clínica fez o quê. */
  interface Casa { id: Id; nome: string; plano: string; situacao: string; pessoas: number; usuarios_ate: number | null; a_mais?: number; cabem?: number | null; com_fator: number; sessoes: number; arquivos_mb: number; dias: number; media: number; antes: number; linha: number[]; pedidos: number; falhas: number; ultima: Dia | null }
  const { qual }: { qual: string | null } = $props();
  const ate = (c: Casa): number | null => cabem(c, c.usuarios_ate);
  type Ordem = 'cai' | 'usa' | 'parada' | 'cheia';
  // svelte-ignore state_referenced_locally
  let ordem = $state<Ordem>((filtroDe(qual).ordem as Ordem) ?? 'usa');
  let v = $state.raw<{ itens: Casa[]; dias: { dia: Dia; pessoas: number; clinicas: number }[] } | null>(null);
  let erro = $state('');
  let acha = $state('');
  let em = $state<number | null>(null);
  const olha = (): Promise<void> => le<NonNullable<typeof v>>('/plataforma/uso').then((r) => void ((v = { ...r, dias: r.dias.slice(Math.min(60, Math.max(0, r.dias.findIndex((d) => d.pessoas)))) }), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const hoje = partes(Date.now(), FUSO).dia;
  const parada = (c: Casa): number => (c.ultima ? Math.round((Date.parse(hoje) - Date.parse(c.ultima)) / 86_400_000) : 999);
  const muda = (c: Casa): number | null => (c.antes ? Math.round(((c.media - c.antes) / c.antes) * 100) : null);
  const viva = (c: Casa): boolean => c.situacao === 'ativa' || c.situacao === 'atencao' || c.situacao === 'implantacao';
  const CONTA: Record<Ordem, (c: Casa) => number> = { usa: (c) => -c.media, cai: (c) => muda(c) ?? 999, parada: (c) => (viva(c) ? -parada(c) : 1), cheia: (c) => (ate(c) ? -c.pessoas / ate(c)! : 1) };
  const itens = $derived([...(v?.itens ?? [])].filter((c) => semAcento(c.nome).includes(semAcento(acha.trim()))).sort((a, b) => CONTA[ordem](a) - CONTA[ordem](b) || b.media - a.media));
  const topo = $derived(Math.max(1, ...(v?.dias ?? []).map((d) => d.pessoas)));
  const semana = $derived.by(() => {
    const d = v?.dias ?? [];
    const soma = (a: number, b: number): number => d.slice(a, b).reduce((t, x) => t + x.pessoas, 0);
    return { agora: Math.round(soma(-7, d.length) / 7), antes: Math.round(soma(-14, -7) / 7) };
  });
  const ponto = $derived(em === null ? null : v?.dias[em]);
  const leva = (): Promise<void> => exporta('uso', {}).catch((e: unknown) => avisos.ruim(recado(e)));
</script>

<Faixa><Abas nome="Saúde e uso" opcoes={[{ v: 'saude', t: 'Saúde' }, { v: 'uso', t: 'Uso' }]} valor="uso" onmuda={(x) => (location.hash = x)} naFaixa /><Acha nome="Procurar clínica" dica="Nome da clínica" bind:valor={acha} /><span class="cresce"></span><Segmento nome="Ordem" opcoes={[{ v: 'usa', t: 'Mais usam' }, { v: 'cai', t: 'Mais caíram' }, { v: 'parada', t: 'Paradas' }, { v: 'cheia', t: 'Plano cheio' }]} valor={ordem} onmuda={(o) => (ordem = o)} /><button class="bt" onclick={leva}>Baixar planilha</button></Faixa>
<div class="pagina-p tudo">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={8} />{/if}
  {:else}
    <section><h2>{plural(semana.agora, 'pessoa usa', 'pessoas usam')} a Silvea por dia</h2><p class="apoio">{ponto ? `${alta(diaFalado(ponto.dia, hoje))}, ${diaCurto(ponto.dia)}: ${plural(ponto.pessoas, 'pessoa', 'pessoas')} de ${plural(ponto.clinicas, 'clínica', 'clínicas')}.` : `Média dos últimos sete dias${semana.antes ? `. Na semana antes eram ${semana.antes}` : ''}. Cada barra é um dia, dos últimos ${v.dias.length}.`}</p>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="noventa" role="img" aria-label="Pessoas por dia, em {v.dias.length} dias. Pico de {topo}." onpointermove={(e) => { const r = e.currentTarget.getBoundingClientRect(); em = Math.max(0, Math.min(v!.dias.length - 1, Math.floor(((e.clientX - r.x) / r.width) * v!.dias.length))); }} onpointerleave={() => (em = null)}>{#each v.dias as d, i (d.dia)}<i class={{ vez: i === em, hoje: i === v!.dias.length - 1 }} style:height="{d.pessoas ? Math.max(4, (d.pessoas / topo) * 100) : 1.5}%"></i>{/each}</div></section>
    <Tabela nome="Uso por clínica" vez={itens}>
      {#snippet alto()}<th>Clínica</th><th class="larga">30 dias</th><th class="num">Por dia</th><th class="larga">Contra as semanas antes</th><th>Pessoas no plano</th><th class="num larga">Pedidos</th><th class="num larga">Arquivos</th><th>Último uso</th>{/snippet}
      {#snippet linhas()}{#each itens as c (c.id)}{const m = $derived(muda(c))}{const cabe = $derived(ate(c))}
        <tr class="toca" data-id={c.id} onclick={naLinha(() => (location.hash = `clinicas/${c.id}`))}><td class="um"><a class="nome" href="#clinicas/{c.id}">{c.nome}<span>{c.plano}{c.situacao === 'suspensa' ? ', suspensa' : c.situacao === 'implantacao' ? ', chegando' : ''}</span></a></td><td class="larga"><Fio v={c.linha} nome="Pessoas por dia de {c.nome}" largo={120} /></td><td class="num dois">{c.media.toLocaleString('pt-BR')}</td>
          <td class={['larga', { ruim: m !== null && m <= -30 }]}>{m === null ? '' : m === 0 ? 'Igual' : `${Math.abs(m)}% ${m > 0 ? 'a mais' : 'a menos'}`}</td><td class="tres">{#if cabe}<span class={['cabe', { cheio: c.pessoas >= cabe }]}><i style:width="{Math.min(100, (c.pessoas / cabe) * 100)}%"></i></span>{c.pessoas} de {cabe}{:else}{c.pessoas}{/if}</td><td class="num larga">{milhar(c.pedidos)}</td><td class="num larga">{c.arquivos_mb ? tamanho(c.arquivos_mb) : ''}</td><td class={['quatro', { ruim: viva(c) && parada(c) >= 5, apagado: parada(c) < 5 }]}>{c.ultima ? alta(diaFalado(c.ultima, hoje)) : 'Ninguém entrou'}</td></tr>{/each}{/snippet}
    </Tabela>
    <SenhasDivididas />
  {/if}
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }
  h2 {
    font-size: 21px;
    letter-spacing: -0.02em;
  }
  .apoio {
    min-height: 19px;
    margin-top: 4px;
  }
  .noventa {
    display: flex;
    align-items: flex-end;
    height: 120px;
    margin-top: 10px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .noventa i {
    flex: 1;
    margin: 0 0.12%;
    border-radius: 2px 2px 0 0;
    background: #c0c1c3;
  }
  .noventa .hoje {
    background: var(--cor);
  }
  .noventa .vez {
    background: var(--tinta);
  }
  .cabe {
    display: inline-block;
    width: 70px;
    height: 6px;
    margin-right: 10px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
    vertical-align: 1px;
  }
  .cabe i {
    display: block;
    height: 100%;
    background: #85878b;
  }
  .cabe.cheio i {
    background: var(--atencao);
  }
  .ruim {
    color: var(--atencao);
    font-weight: 600;
  }
</style>
