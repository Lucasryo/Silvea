<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { centesimos, desdeQuando, porcento } from './regra';
  import type { Config, Respostas } from './tipos';

  /** As perguntas do contador, uma vez só. As que quase ninguém precisa ficam dobradas. */
  const { de, onfecha, onmudou }: { de: Origem | undefined; onfecha: () => void; onmudou: () => void } = $props();
  const VAZIA: Config = { ambiente: 2, serie: 1, simples: 'nao', simples_apuracao: null, regime_especial: 0, servico: '', servico_municipal: null, aliquota: null, tributos_federais: 0, tributos_estaduais: 0, tributos_municipais: 0, leva_inscricao: false, descricao: null, ibscbs_regular: false, iss_retido_empresa: false, nbs: null, classe: null, versao: 0 };
  const REGIMES = ['Nenhum', 'Cooperativa', 'Estimativa', 'Microempresa municipal', 'Cartório', 'Profissional autônomo', 'Sociedade de profissionais'];
  let c = $state<Config>({ ...VAZIA });
  let nova = $state(true);
  let r = $state.raw<Respostas | null>(null);
  const servicos = $derived(r?.servicos ?? null);
  /** Só vai com o sim do contador. A que já estava confirmada chega marcada. */
  let certo = $state(false);
  let p = $state({ federais: '', estaduais: '', municipais: '', aliquota: '' });
  let erro = $state('');
  let indo = $state(false);
  async function busca(): Promise<void> {
    try {
      const x = await le<Respostas>('/notas/configuracao');
      c = { ...VAZIA, servico: x.proposto ?? '', ...x.config };
      nova = !x.config;
      certo = Boolean(c.classe);
      p = { federais: porcento(c.tributos_federais), estaduais: porcento(c.tributos_estaduais), municipais: porcento(c.tributos_municipais), aliquota: porcento(c.aliquota) };
      r = x;
      propoe();
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  const daLista = $derived(servicos?.find((s) => s.codigo === c.servico));
  const escolhida = $derived(daLista?.classes.find((x) => x.nbs === c.nbs && x.classe === c.classe));
  const desde = $derived(r ? desdeQuando(c, r.ibscbs) : '');
  const jaVale = $derived(desde !== '' && desde <= sessao.hoje);
  /** Trocou o serviço, a classificação de antes não serve mais: propõe a primeira, e pede o sim de novo. */
  function propoe(): void {
    if (escolhida) return;
    c.nbs = daLista?.classes[0]?.nbs ?? null;
    c.classe = daLista?.classes[0]?.classe ?? null;
    certo = false;
  }
  onMount(() => void busca());
  const mei = $derived(c.simples === 'mei');
  const semRegime = $derived(mei || (c.simples === 'me_epp' && c.simples_apuracao === 1));
  const n = $derived({ federais: centesimos(p.federais), estaduais: centesimos(p.estaduais), municipais: centesimos(p.municipais), aliquota: centesimos(p.aliquota) });
  const semRetencao = $derived(mei || (!semRegime && c.regime_especial !== 0));
  const comRegime = $derived(!semRegime && c.regime_especial !== 0);
  const pedeAliquota = $derived(c.iss_retido_empresa && !semRetencao && c.simples === 'me_epp' && c.simples_apuracao === 1 && (n.aliquota ?? 0) < 180);
  const vale = $derived(!pedeAliquota && c.servico !== '' && (c.simples !== 'me_epp' || c.simples_apuracao !== null) && Object.values(n).every((x) => x !== null) && (n.aliquota ?? 0) <= 500 && c.serie >= 1 && c.serie <= 49_999);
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
        ibscbs_regular: c.simples === 'me_epp' && c.ibscbs_regular,
        iss_retido_empresa: !semRetencao && c.iss_retido_empresa,
        nbs: certo && escolhida ? c.nbs : null, classe: certo && escolhida ? c.classe : null,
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

<Pop capa="papel" titulo="Como a nota sai" sub="São perguntas para o seu contador. Responda uma vez, e mude quando ele pedir." tipo="gaveta" {de} largura={480} {onfecha}>
  {#snippet children(fecha)}
    {#if !servicos}{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{:else}<Osso n={5} />{/if}
    {:else}
      <form id="config" class="pilha" onsubmit={(e) => manda(e, fecha)}>
        <div><Chips nome="A nota vale?" opcoes={[{ v: '2', t: 'Não, é teste' }, { v: '1', t: 'Sim, de verdade' }]} valor={String(c.ambiente)} onmuda={(v) => (c.ambiente = v === '1' ? 1 : 2)} />
          <small class="apoio">{c.ambiente === 2 ? 'Vai para o ambiente de teste do governo e não conta imposto.' : 'Cada nota emitida conta para o imposto da clínica.'}</small></div>
        <Chips nome="A clínica está no Simples?" opcoes={[{ v: 'nao', t: 'Não' }, { v: 'me_epp', t: 'Sim' }, { v: 'mei', t: 'É MEI' }]} valor={c.simples} onmuda={(v) => { c.simples = v as Config['simples']; if (v !== 'me_epp') c.simples_apuracao = null; }} />
        {#if c.simples === 'me_epp'}<div class="surge"><Chips nome="O que ela paga pelo Simples?" opcoes={[{ v: '1', t: 'Tudo' }, { v: '2', t: 'Só os federais, ISS à parte' }, { v: '3', t: 'Nada, tudo à parte' }]} valor={c.simples_apuracao ? String(c.simples_apuracao) : null} onmuda={(v) => (c.simples_apuracao = Number(v))} /></div>{/if}
        <label class="campo"><span>Que serviço a clínica presta?</span><select class="entrada" bind:value={c.servico} onchange={propoe}><option value="" disabled>Escolher</option>{#each servicos as s (s.codigo)}<option value={s.codigo}>{s.nome}</option>{/each}</select></label>
        {#if c.servico}
          <section class="reforma" aria-labelledby="t-ibs">
            <h3 id="t-ibs">IBS e CBS</h3>
            <p class="apoio">{jaVale ? `Obrigatório nas notas desta clínica desde ${diaCheio(desde)}.` : `Entra nas notas desta clínica em ${diaCheio(desde)}. Dá para deixar pronto agora.`}</p>
            {#if c.simples === 'me_epp'}<Chips nome="Ela escolheu pagar IBS e CBS fora do Simples?" opcoes={[{ v: 'nao', t: 'Não' }, { v: 'sim', t: 'Sim' }]} valor={c.ibscbs_regular ? 'sim' : 'nao'} onmuda={(v) => (c.ibscbs_regular = v === 'sim')} />{/if}
            {#if daLista?.classes.length}
              <fieldset><legend>Como o governo classifica este serviço?</legend>
                <div class="classes">
                  {#each daLista.classes as x, i (x.nbs + x.classe)}
                    <label class={{ vez: x === escolhida }}><input type="radio" name="classe" checked={x === escolhida} onchange={() => { c.nbs = x.nbs; c.classe = x.classe; certo = false; }} /><span class="cresce"><b>{x.nome}</b><small>{x.efeito}. NBS {x.nbs}, classificação {x.classe}</small></span>{#if i === 0 && daLista.classes.length > 1}<span class="etiqueta">Proposta</span>{/if}</label>
                  {/each}
                </div>
              </fieldset>
              {#if escolhida}<p class="apoio">{escolhida.porque} Vem da tabela do governo de 26/10/2026.</p>{/if}
              <label class="marca"><input type="checkbox" bind:checked={certo} /><span>O contador confirmou esta classificação{#if certo && c.classe_por && c.classe_em && r?.config?.nbs === c.nbs && r?.config?.classe === c.classe}<small>{c.classe_por}, {diaCheio(partes(c.classe_em, sessao.fuso).dia)}</small>{/if}</span></label>
              {#if !certo}<p class={['apoio', { falta: jaVale }]}>{jaVale ? 'Sem confirmar, a nota não sai: o governo recusaria.' : 'Pode guardar sem confirmar. A tela lembra antes do dia.'}</p>{/if}
            {:else}<p class="apoio">Este serviço não tem classificação conferida aqui. Veja com o contador se é ele mesmo.</p>{/if}
          </section>
        {/if}
        <label class="campo"><span>O que sai escrito na nota</span><input class="entrada" maxlength="500" placeholder="Serviços de saúde" bind:value={() => c.descricao ?? '', (v) => (c.descricao = v)} /><small class="apoio">Dá para mudar em cada nota. Evite dizer qual foi o exame.</small></label>
        <fieldset><legend>Quanto do valor é imposto, em média?</legend><div class="tres">{@render parte('Federal', 'federais')}{@render parte('Estadual', 'estaduais')}{@render parte('Municipal', 'municipais')}</div><small class="apoio">Só informa o {pal.dono}, não muda o que a clínica paga.</small></fieldset>
        <details open={!nova && (c.regime_especial !== 0 || c.leva_inscricao || c.iss_retido_empresa || Boolean(c.servico_municipal) || c.aliquota !== null)}>
          <summary>Só se o contador pedir</summary>
          <div class="pilha">
            <div class="tres">
              <label class="campo"><span>Série</span><input class="entrada" type="number" min="1" max="49999" bind:value={c.serie} /></label>
              {#if !mei}<label class="campo"><span>Código da cidade</span><input class="entrada" inputmode="numeric" maxlength="3" placeholder="000" bind:value={() => c.servico_municipal ?? '', (v) => (c.servico_municipal = v.replace(/\D/g, ''))} /></label>{#if !comRegime}{@render parte('ISS', 'aliquota')}{/if}{/if}
            </div>
            {#if !semRegime}<label class="campo"><span>Regime especial</span><select class="entrada" bind:value={c.regime_especial}>{#each REGIMES as r, i (r)}<option value={i}>{r}</option>{/each}<option value={9}>Outro</option></select></label>{/if}
            {#if !semRetencao}<label class="marca"><input type="checkbox" bind:checked={c.iss_retido_empresa} /><span>A cidade manda a empresa que paga reter o ISS<small>{pedeAliquota ? 'Diga o ISS aí em cima, de 1,8% a 5%.' : 'A nota para CNPJ nasce assim. Dá para mudar em cada uma.'}</small></span></label>{/if}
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
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .reforma {
    display: grid;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .reforma h3 + .apoio {
    margin-top: -8px;
  }
  .classes {
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .classes label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 52px;
    padding: 7px 12px;
    cursor: pointer;
  }
  .classes label + label {
    border-top: 1px solid var(--linha);
  }
  .classes b {
    font-weight: 550;
  }
  .classes small,
  .marca small {
    margin-top: 1px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vez {
    background: var(--nevoa);
  }
  .falta {
    color: var(--atencao);
  }
  .classes input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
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
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
</style>
