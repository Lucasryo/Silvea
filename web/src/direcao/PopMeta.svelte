<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { nomeMes } from '../dinheiro/mes';
  import type { Direcao } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { eSe } from './leitura';
  /** A previsão aberta em partes, e dois controles para testar o que mudaria. Só a meta se grava. */
  const { d, de, onfecha, onmudou }: { d: Direcao; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let entra = $state(100);
  let fecha = $state(0);
  // svelte-ignore state_referenced_locally
  let meta = $state<Centavos | null>(d.meta?.valor ?? null);
  let erro = $state('');
  let indo = $state(false);
  const pode = $derived(sessao.pode('DefinirMetas') && !d.acabou);
  const fim = $derived(d.acabou ? d.sobra.valor : eSe(d, entra, fecha));
  const alvo = $derived(d.meta?.valor ?? 0);
  const teto = $derived(Math.max(1, alvo, fim, d.previsao) * 1.08);
  const mexeu = $derived(entra !== 100 || fecha !== 0);
  const partes = $derived<[string, number][]>([...((d.acabou ? [['Entrou', d.entrou.valor], ['Taxas do cartão', -d.taxas.valor], ['Saiu', -d.saiu.valor]] : [['Sobra até ontem', d.sobra.valor]]) as [string, number][]), ...(d.hoje ? ([['Hoje, até agora', d.hoje.entrou - d.hoje.saiu]] as [string, number][]) : []), ...((d.acabou ? [] : [['Vai entrar', d.vai_entrar.valor], ['Vai sair', -d.vai_sair.valor]]) as [string, number][])]);
  async function guarda(): Promise<void> {
    if (!meta || indo) return;
    indo = true;
    erro = '';
    try {
      await pede('PUT', `/metas/${d.mes}`, { versao: d.meta?.versao ?? 0, valor: meta });
      onmudou();
      avisos.mostra(`Meta de ${nomeMes(d.mes)}: sobrar ${reais(meta)}`);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) onmudou();
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="grafico" titulo={d.acabou ? `${d.sobra.valor < 0 ? 'Faltou' : 'Sobrou'}: ${reais(Math.abs(d.sobra.valor))}` : mexeu ? `E se: ${reais(fim)}` : `Previsão: ${reais(d.previsao)}`} sub={d.acabou ? `O que ficou em ${nomeMes(d.mes)}, só com o que foi confirmado` : `Quanto deve sobrar em ${nomeMes(d.mes)}`} tipo="gaveta" largura={480} {de} {onfecha}>
  {#snippet children()}
    <div class="vista" aria-live="polite">
      <Tubo p={Math.max(0, fim) / teto} marca={alvo ? alvo / teto : null} alto={22} cor={alvo && fim >= alvo ? 'var(--feito)' : 'var(--cor)'} />
      <p>{#if !alvo}Sem meta neste mês.{:else if fim >= alvo}<b>Passa da meta em {reais(fim - alvo)}.</b>{:else}<b>Faltam {reais(alvo - fim)}</b> para a meta de {reais(alvo)}.{/if}{#if mexeu} <span class="previa">Simulação</span>{/if}</p>
    </div>
    {#if !d.acabou}
      <h3>E se...</h3>
      <label class="se"><span class="linha larga"><span>Do que falta entrar, entra</span><b>{entra}%</b></span><input class="puxador" type="range" min="0" max="100" step="10" data-foco bind:value={entra} style:--p="{entra}%" aria-valuetext="{entra}%, {reais(Math.round((d.vai_entrar.valor * entra) / 100))}" /><small>{reais(Math.round((d.vai_entrar.valor * entra) / 100))} de {reais(d.vai_entrar.valor)}</small></label>
      {#if d.orcamentos_parados.n}<label class="se"><span class="linha larga"><span>Dos orçamentos parados, fecha</span><b>{fecha}%</b></span><input class="puxador" type="range" min="0" max="100" step="10" bind:value={fecha} style:--p="{fecha}%" aria-valuetext="{fecha}%, {reais(Math.round((d.orcamentos_parados.valor * fecha) / 100))}" /><small>{reais(Math.round((d.orcamentos_parados.valor * fecha) / 100))} de {reais(d.orcamentos_parados.valor)}, pagos ainda neste mês</small></label>{/if}
      {#if mexeu}<button class="bt link" onclick={() => { entra = 100; fecha = 0; }}>Voltar à previsão</button>{/if}
    {/if}
    <h3>{d.acabou ? 'A conta do mês' : 'De onde vem a previsão'}</h3>
    <dl>{#each partes as [k, v] (k)}<div><dt>{k}</dt><dd>{v < 0 ? comSinal(v) : reais(v)}</dd></div>{/each}<div class="soma"><dt>{d.acabou ? 'Sobrou' : 'Previsão'}</dt><dd>{reais(d.acabou ? d.sobra.valor : d.previsao)}</dd></div></dl>
    {#if pode}
      <form onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
        <CampoReais rotulo="Meta: quanto a clínica quer que sobre" valor={meta} onmuda={(v) => (meta = v)} />
        <button class="bt tinta" disabled={!meta || meta === d.meta?.valor || indo}>Guardar</button>
      </form>
      {#if !meta}<p class="miudo" role="status">A meta é quanto deve sobrar, em um valor maior que zero.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  .vista {
    display: grid;
    gap: 12px;
    padding: 18px 16px 14px;
    border-radius: var(--r-g);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  .previa {
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--papel);
    font-size: 12.5px;
    font-weight: 600;
  }
  h3 {
    margin: 22px 0 10px;
  }
  .se {
    display: grid;
    margin-bottom: 14px;
  }
  .se input {
    width: 100%;
    height: var(--alvo);
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .link {
    margin: -8px 0 0 -10px;
  }
  dl {
    display: grid;
    gap: 9px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
  }
  dt {
    color: var(--tinta-2);
  }
  .soma {
    padding-top: 10px;
    border-top: 1.5px solid var(--tinta);
    font-weight: 600;
  }
  .soma dt {
    color: inherit;
  }
  form {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: end;
    gap: 10px;
    margin-top: 24px;
  }
  form .bt {
    min-height: 44px;
  }
</style>
