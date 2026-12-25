<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { somaDias } from '../nucleo/tempo';
  import type { Dia, Id } from '../nucleo/tipos';
  import VerPapel from '../papel/VerPapel.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { Dados } from './dados.svelte';
  import Hoje from './Hoje.svelte';
  import PopLeitura from './PopLeitura.svelte';

  /** A vigilância na rotina: o que falta agora na frente, e a pasta do fiscal sempre pronta. */
  type Parte = 'hoje' | 'temperatura' | 'ocorrencias' | 'esterilizacao' | 'roteiros' | 'validades';
  const d = new Dados();
  const parte = $derived<Parte>(((p) => (p === 'pacote' ? 'esterilizacao' : (['temperatura', 'ocorrencias', 'esterilizacao', 'roteiros', 'validades'] as const).find((x) => x === p) ?? 'hoje'))(rota.pedacos[1]));
  const vai = (p: Parte, busca = ''): void => rota.vai(`/vigilancia${p === 'hoje' ? '' : `/${p}`}${busca}`);
  const abertas = $derived(d.hoje?.itens.filter((i) => i.tipo === 'ocorrencia').length);
  const PARTES = $derived([
    { v: 'hoje' as const, t: 'Hoje' }, { v: 'temperatura' as const, t: 'Temperatura' }, { v: 'ocorrencias' as const, t: 'Ocorrências', n: abertas || undefined },
    ...(sessao.tem('esterilizacao') ? [{ v: 'esterilizacao' as const, t: 'Esterilização' }] : []), { v: 'roteiros' as const, t: 'Roteiros' }, { v: 'validades' as const, t: 'Validades' },
  ]);
  onMount(() => {
    void d.busca();
    // Quem volta do balcão com a tela aberta encontra o que a colega já fez.
    const volta = (): void => void (!document.hidden && d.busca());
    document.addEventListener('visibilitychange', volta);
    const para = vigia(['vigilancia'], () => void d.busca());
    const t = setInterval(volta, 60_000);
    return () => {
      document.removeEventListener('visibilitychange', volta);
      clearInterval(t);
      para();
    };
  });
  let ler = $state.raw<{ id?: Id; de: Origem } | null>(null);
  let pasta = $state.raw<Origem | null>(null);
  // svelte-ignore state_referenced_locally
  let de = $state<Dia>(somaDias(sessao.hoje, -29));
  // svelte-ignore state_referenced_locally
  let ate = $state<Dia>(sessao.hoje);
</script>

<h1 class="so-leitor">Vigilância</h1>
<Faixa>
  <Abas naFaixa nome="Partes da vigilância" opcoes={PARTES} valor={parte} onmuda={(p) => vai(p)} />
  <span class="cresce"></span>
  <span class="mesa">{@render botao()}</span>
</Faixa>
{#snippet botao()}<button class="bt" onclick={(e) => (pasta = origemDe(e))}>Pasta do fiscal</button>{/snippet}

<div class="pagina">
  {#if d.erro}<p class="erro" role="alert">{d.erro} <button class="bt link" onclick={() => d.busca()}>Tentar de novo</button></p>{/if}
  {#if parte === 'hoje'}<Hoje {d} onler={(id, o) => (ler = { id, de: o })} onvai={vai} />
  {:else if parte === 'temperatura'}{#await import('./Temperatura.svelte') then m}<m.default {d} onler={(id, o) => (ler = { id, de: o })} />{/await}
  {:else if parte === 'ocorrencias'}{#await import('./Ocorrencias.svelte') then m}<m.default {d} />{/await}
  {:else if parte === 'esterilizacao'}{#await import('./Esterilizacao.svelte') then m}<m.default {d} />{/await}
  {:else if parte === 'roteiros'}{#await import('./Roteiros.svelte') then m}<m.default {d} />{/await}
  {:else}{#await import('./Validades.svelte') then m}<m.default {d} />{/await}{/if}
  <p class="fim">{@render botao()}</p>
</div>

{#if ler && d.aparelhos}{#key ler}<PopLeitura fila={d.ronda(ler.id)} turno={d.aparelhos.turno} de={ler.de} onmudou={(a) => d.troca(a)} onfecha={() => { ler = null; void d.busca(); }} />{/key}{/if}
{#if pasta}
  <VerPapel titulo="Pasta do fiscal" sub="Temperatura, faltas, ocorrências, roteiros e validades. Sem nome de {pal.um}." folhas={[{ nome: 'Pasta', caminho: `/vigilancia/pasta?de=${de}&ate=${ate}` }]} de={pasta} onfecha={() => (pasta = null)}>
    {#snippet escolha()}<div class="linha quebra"><span class="apoio">De</span><Data nome="Começo" valor={de} max={ate} min={somaDias(ate, -185)} curto onmuda={(x) => (de = x)} /><span class="apoio">a</span><Data nome="Fim" valor={ate} max={sessao.hoje} curto onmuda={(x) => { ate = x; if (de > x || de < somaDias(x, -185)) de = somaDias(x, -29); }} /><button class="bt solto" onclick={() => { ate = sessao.hoje; de = somaDias(sessao.hoje, -89); }}>Últimos 90 dias</button></div>{/snippet}
  </VerPapel>
{/if}

<style>
  /* No telefone a pasta espera embaixo: em cima fica o que se faz de luva. */
  .fim {
    display: none;
  }
  @media (max-width: 760px) {
    .mesa {
      display: none;
    }
    .fim {
      display: grid;
      margin-top: 28px;
    }
  }
</style>
