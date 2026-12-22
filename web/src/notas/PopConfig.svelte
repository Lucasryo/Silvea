<script lang="ts">
  import { onMount } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { centesimos, porcento } from './regra';
  import type { Config, Respostas } from './tipos';

  /** As perguntas do contador, uma vez só. As que quase ninguém precisa ficam dobradas. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const VAZIA: Config = { ambiente: 2, serie: 1, simples: 'nao', simples_apuracao: null, regime_especial: 0, servico: '', servico_municipal: null, aliquota: null, tributos_federais: 0, tributos_estaduais: 0, tributos_municipais: 0, leva_inscricao: false, descricao: null, versao: 0 };
  const REGIMES = ['Nenhum', 'Cooperativa', 'Estimativa', 'Microempresa municipal', 'Cartório', 'Profissional autônomo', 'Sociedade de profissionais'];
  let c = $state<Config>({ ...VAZIA });
  let nova = $state(true);
  let servicos = $state.raw<Respostas['servicos'] | null>(null);
  let p = $state({ federais: '', estaduais: '', municipais: '', aliquota: '' });
  let erro = $state('');
  let indo = $state(false);
  async function busca(): Promise<void> {
    try {
      const r = await le<Respostas>('/notas/configuracao');
      c = { ...VAZIA, ...r.config };
      nova = !r.config;
      p = { federais: porcento(c.tributos_federais), estaduais: porcento(c.tributos_estaduais), municipais: porcento(c.tributos_municipais), aliquota: porcento(c.aliquota) };
      servicos = r.servicos;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  const mei = $derived(c.simples === 'mei');
  const semRegime = $derived(mei || (c.simples === 'me_epp' && c.simples_apuracao === 1));
  const n = $derived({ federais: centesimos(p.federais), estaduais: centesimos(p.estaduais), municipais: centesimos(p.municipais), aliquota: centesimos(p.aliquota) });
  const comRegime = $derived(!semRegime && c.regime_especial !== 0);
  const vale = $derived(c.servico !== '' && (c.simples !== 'me_epp' || c.simples_apuracao !== null) && Object.values(n).every((x) => x !== null) && (n.aliquota ?? 0) <= 500 && c.serie >= 1 && c.serie <= 49_999);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale || indo) return;
    indo = true;
    erro = '';
    try {
      await pede('PUT', '/notas/configuracao', {
        ...c,
        simples_apuracao: c.simples === 'me_epp' ? c.simples_apuracao : null,
        regime_especial: semRegime ? 0 : c.regime_especial,
        servico_municipal: mei ? null : c.servico_municipal?.trim() || null,
        aliquota: mei || comRegime ? null : n.aliquota || null,
        tributos_federais: n.federais, tributos_estaduais: n.estaduais, tributos_municipais: n.municipais,
        descricao: c.descricao?.trim() || null,
      });
      onmudou();
      fecha();
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Outra pessoa mudou isto agora. Feche, confira e tente de novo.' : recado(x);
    }
    indo = false;
  }
</script>

{#snippet parte(nome: string, k: keyof typeof p)}
  <label class="campo"><span>{nome}</span><span class="por"><input class="entrada" inputmode="decimal" placeholder="0" maxlength="6" aria-invalid={n[k] === null ? 'true' : undefined} bind:value={p[k]} /><i>%</i></span></label>
{/snippet}

<Pop titulo="Como a nota sai" sub="São perguntas para o seu contador. Responda uma vez, e mude quando ele pedir." tipo="gaveta" {de} largura={480} {onfecha}>
  {#snippet children(fecha)}
    {#if !servicos}{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{:else}<Osso n={5} />{/if}
    {:else}
      <form id="config" class="pilha" onsubmit={(e) => manda(e, fecha)}>
        <div><Chips nome="A nota vale?" opcoes={[{ v: '2', t: 'Não, é teste' }, { v: '1', t: 'Sim, de verdade' }]} valor={String(c.ambiente)} onmuda={(v) => (c.ambiente = v === '1' ? 1 : 2)} />
          <small class="apoio">{c.ambiente === 2 ? 'Vai para o ambiente de teste do governo e não conta imposto.' : 'Cada nota emitida conta para o imposto da clínica.'}</small></div>
        <Chips nome="A clínica está no Simples?" opcoes={[{ v: 'nao', t: 'Não' }, { v: 'me_epp', t: 'Sim' }, { v: 'mei', t: 'É MEI' }]} valor={c.simples} onmuda={(v) => { c.simples = v as Config['simples']; if (v !== 'me_epp') c.simples_apuracao = null; }} />
        {#if c.simples === 'me_epp'}<div class="surge"><Chips nome="O que ela paga pelo Simples?" opcoes={[{ v: '1', t: 'Tudo' }, { v: '2', t: 'Só os federais, ISS à parte' }, { v: '3', t: 'Nada, tudo à parte' }]} valor={c.simples_apuracao ? String(c.simples_apuracao) : null} onmuda={(v) => (c.simples_apuracao = Number(v))} /></div>{/if}
        <label class="campo"><span>Que serviço a clínica presta?</span><select class="entrada" bind:value={c.servico}><option value="" disabled>Escolher</option>{#each servicos as s (s.codigo)}<option value={s.codigo}>{s.nome}</option>{/each}</select></label>
        <label class="campo"><span>O que sai escrito na nota</span><input class="entrada" maxlength="500" placeholder="Serviços de saúde" bind:value={() => c.descricao ?? '', (v) => (c.descricao = v)} /><small class="apoio">Dá para mudar em cada nota. Evite dizer qual foi o exame.</small></label>
        <fieldset><legend>Quanto do valor é imposto, em média?</legend><div class="tres">{@render parte('Federal', 'federais')}{@render parte('Estadual', 'estaduais')}{@render parte('Municipal', 'municipais')}</div><small class="apoio">Só informa o paciente, não muda o que a clínica paga.</small></fieldset>
        <details open={!nova && (c.regime_especial !== 0 || c.leva_inscricao || Boolean(c.servico_municipal) || c.aliquota !== null)}>
          <summary>Só se o contador pedir</summary>
          <div class="pilha">
            <div class="tres">
              <label class="campo"><span>Série</span><input class="entrada" type="number" min="1" max="49999" bind:value={c.serie} /></label>
              {#if !mei}<label class="campo"><span>Código da cidade</span><input class="entrada" inputmode="numeric" maxlength="3" placeholder="000" bind:value={() => c.servico_municipal ?? '', (v) => (c.servico_municipal = v.replace(/\D/g, ''))} /></label>{#if !comRegime}{@render parte('ISS', 'aliquota')}{/if}{/if}
            </div>
            {#if !semRegime}<label class="campo"><span>Regime especial</span><select class="entrada" bind:value={c.regime_especial}>{#each REGIMES as r, i (r)}<option value={i}>{r}</option>{/each}<option value={9}>Outro</option></select></label>{/if}
            <label class="marca"><input type="checkbox" bind:checked={c.leva_inscricao} />Levar a inscrição municipal na nota</label>
          </div>
        </details>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </form>
    {/if}
  {/snippet}
  {#snippet pe()}<span class="cresce"></span><button class="bt tinta" form="config" disabled={!vale || indo || !servicos}>Guardar</button>{/snippet}
</Pop>

<style>
  small {
    display: block;
    margin-top: 4px;
  }
  fieldset {
    min-width: 0;
    padding: 0;
    border: 0;
  }
  legend,
  summary {
    padding: 0;
    margin-bottom: 6px;
    font-weight: 550;
    font-size: 13px;
  }
  summary {
    display: flex;
    align-items: center;
    min-height: var(--alvo);
    margin: 0;
    color: var(--link);
    cursor: pointer;
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .por {
    position: relative;
  }
  .por .entrada {
    width: 100%;
    padding-right: 28px;
  }
  .por i {
    position: absolute;
    right: 11px;
    top: 50%;
    color: var(--tinta-2);
    font-style: normal;
    transform: translateY(-50%);
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
  }
  .marca input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
</style>
