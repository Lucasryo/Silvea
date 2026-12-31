<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { busca as comBusca, le, recado } from '../nucleo/api';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { filtroDe, ha, milhar, type Erro, type EstadoErro, type Eu, type OrigemErro } from './console';
  import { plural } from '../nucleo/texto';
  import { tituloDe } from './explica';
  import Fio from './Fio.svelte';

  /** O mesmo defeito, mil vezes, é uma linha só. O que está aberto espera alguém; o que foi resolvido e aconteceu de novo volta sozinho. */
  const { qual, eu, planos }: { qual: string | null; eu: Eu; planos: Plano[] } = $props();
  type Ordem = 'ultima' | 'vezes' | 'novo' | 'clinicas';
  // svelte-ignore state_referenced_locally
  let ordem = $state<Ordem>((filtroDe(qual).ordem as Ordem) ?? 'ultima');
  let estado = $state<EstadoErro>('aberto');
  let origem = $state<'' | OrigemErro>('');
  let acha = $state('');
  /** A palavra que vai ao servidor: espera a pessoa parar de escrever. */
  let procura = $state('');
  let v = $state.raw<Erro[] | null>(null);
  let somas = $state.raw<Partial<Record<EstadoErro, number>>>({});
  let erro = $state('');
  let de = $state.raw<Origem>();
  let pedido = 0;
  const aberto = $derived(qual && !qual.includes('=') ? qual : null);
  async function olha(): Promise<void> {
    const n = ++pedido;
    try {
      const r = await le<{ itens: Erro[]; somas: typeof somas }>(`/plataforma/erros${comBusca({ estado, origem, ordem, busca: procura })}`);
      if (n === pedido) [v, somas, erro] = [r.itens, r.somas, ''];
    } catch (e) {
      if (n === pedido) erro = recado(e);
    }
  }
  $effect(() => {
    const t = acha.trim();
    const espera = setTimeout(() => (procura = t), t ? 250 : 0);
    return () => clearTimeout(espera);
  });
  deTempos(olha, 30_000);
  /** Consulta demorada não é falha: fica no fim, fechada, para não esconder o que é. */
  const falhas = $derived((v ?? []).filter((e) => !e.lento));
  const lentas = $derived((v ?? []).filter((e) => e.lento));
  function abre(e: Event, id: string): void {
    de = origemDe(e);
    location.hash = `erros/${id}`;
  }
  const VAZIO: Record<EstadoErro, [string, string]> = {
    aberto: ['Nenhum erro aberto', 'Quando algo quebrar no servidor, na tela de uma clínica ou numa tarefa de fundo, aparece aqui sozinho.'],
    resolvido: ['Nada resolvido ainda', 'O que for marcado como resolvido fica aqui, e volta sozinho se acontecer de novo.'],
    ignorado: ['Nada ignorado', 'O que não é defeito nosso pode ser ignorado, e para de pedir atenção.'],
  };
</script>

<Faixa>
  <Abas nome="Estado" opcoes={[{ v: 'aberto', t: 'Abertos', n: somas.aberto ?? 0 }, { v: 'resolvido', t: 'Resolvidos', n: somas.resolvido ?? 0 }, { v: 'ignorado', t: 'Ignorados', n: somas.ignorado ?? 0 }]} valor={estado} onmuda={(x) => (estado = x)} naFaixa />
  <span class="cresce"></span>
  <Acha nome="Procurar erro" dica="Texto ou caminho" bind:valor={acha} />
</Faixa>
<div class="pagina-p">
  <div class="linha quebra filtros"><Segmento nome="De onde veio" opcoes={[{ v: '', t: 'Tudo' }, { v: 'servidor', t: 'Servidor' }, { v: 'tela', t: 'Tela' }, { v: 'tarefa', t: 'Tarefas' }]} valor={origem} onmuda={(x) => (origem = x)} /><span class="cresce"></span><Segmento nome="Ordem" opcoes={[{ v: 'ultima', t: 'Mais recentes' }, { v: 'vezes', t: 'Mais frequentes' }, { v: 'clinicas', t: 'Mais clínicas' }, { v: 'novo', t: 'Mais novos' }]} valor={ordem} onmuda={(x) => (ordem = x)} /></div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={6} alto={60} />{/if}
  {:else if !v.length}<Vazio titulo={procura ? `Nenhum erro com "${procura}"` : VAZIO[estado][0]} texto={procura ? '' : VAZIO[estado][1]} />
  {:else}
    {#if falhas.length}{@render tabela('Erros', falhas)}{:else}<p class="so">{procura ? 'Só busca demorada.' : 'Nada falhou. Só teve busca demorada.'}</p>{/if}
    {#if lentas.length}<details class="lentas" open={!!procura}><summary><b>{plural(lentas.length, 'busca demorada', 'buscas demoradas')}</b><span>A resposta chegou, só que devagar. Ninguém perdeu nada, e isto não abre alerta.</span></summary>{@render tabela('Buscas demoradas', lentas)}</details>{/if}
  {/if}
</div>
{#snippet tabela(nome: string, l: Erro[])}<Tabela {nome} vez={l}>
      {#snippet alto()}<th>Erro</th><th class="larga">Últimas 24 horas</th><th class="num">Vezes</th><th class="num larga">Clínicas</th><th>Última vez</th><th class="larga">Com quem está</th>{/snippet}
      {#snippet linhas()}{#each l as e (e.id)}
        <tr class="toca" data-id={e.id} onclick={naLinha((x) => abre(x, e.id))}><td class="um"><button class="nomeia" onclick={(x) => abre(x, e.id)}><b class="corta">{tituloDe(e)}</b><small class="corta">{#if e.voltou_em}<i class="atencao">Voltou</i>{:else if e.novo}<i>Novo</i>{/if}{e.titulo}</small></button></td>
          <td class="larga"><Fio v={e.horas} nome="{e.horas.reduce((a, b) => a + b, 0)} vezes em 24 horas" /></td><td class="num dois">{milhar(e.vezes)}</td><td class="num larga">{e.clinicas || ''}</td><td class="quatro apagado">{ha(e.ultima)}</td><td class="larga">{e.dono?.nome ?? ''}</td></tr>
      {/each}{/snippet}
    </Tabela>{/snippet}
{#if aberto}{#await import('./PopErro.svelte') then { default: PopErro }}{#key aberto}<PopErro id={aberto} {de} {eu} {planos} onmudou={olha} onfecha={() => (location.hash = 'erros')} />{/key}{/await}{/if}

<style>
  .filtros {
    margin-bottom: 14px;
  }
  .so {
    padding: 8px 0 18px;
    color: var(--tinta-2);
  }
  .lentas {
    margin-top: 20px;
    border-top: 1px solid var(--linha);
  }
  summary {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 12px;
    padding: 14px 4px;
    border-radius: 6px;
    cursor: pointer;
  }
  summary span {
    color: var(--tinta-2);
  }
  .nomeia {
    display: block;
    width: 100%;
    min-width: 0;
    border-radius: 6px;
  }
  .nomeia b,
  .nomeia small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  small i {
    margin-right: 7px;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--suave);
    color: var(--tinta);
    font-size: 12px;
    font-style: normal;
    font-weight: 600;
  }
  small .atencao {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  @media (max-width: 760px) {
    .filtros .cresce {
      display: none;
    }
    .filtros {
      overflow-x: auto;
    }
  }
</style>
