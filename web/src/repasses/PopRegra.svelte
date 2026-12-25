<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { tudo } from '../dinheiro/fonte.svelte';
  import { mesFalado, primeiroDia, somaMes } from '../dinheiro/mes';
  import Quando from '../dinheiro/Quando.svelte';
  import type { Convenio, Curto, LinhaRepasse, Mes, Regra, SemRegra, TipoRegra } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { cento, leCento, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Centavos, Dia, Procedimento } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { emPalavras, igual, previa } from './conta';
  /** A regra nova mostra, antes de valer, o que faria com o mês. A antiga da mesma família acaba na véspera. */
  interface Props { quem: Curto[]; regras: Regra[]; procs: Procedimento[]; convs: Convenio[]; mes: Mes; para?: { quem: string; falta?: SemRegra } | undefined; de: Origem; onfecha: () => void; onmudou: () => void }
  const { quem, regras, procs, convs, mes, para, de, onfecha, onmudou }: Props = $props();
  const id = uuid7();
  /* svelte-ignore state_referenced_locally */
  let prof = $state(para?.quem ?? quem[0]?.id ?? '');
  /* svelte-ignore state_referenced_locally */
  let proc = $state(para?.falta?.procedimento_id ?? '');
  let paga = $state(''); // '' qualquer, 'particular', ou o id do convênio
  let tipo = $state<TipoRegra>('percentual');
  let pc = $state('50');
  let fixo = $state<Centavos | null>(null);
  /* svelte-ignore state_referenced_locally */
  let desde = $state<Dia>(para?.falta ? primeiroDia(mes) : sessao.hoje);
  let linhas = $state.raw<LinhaRepasse[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  $effect(() => {
    const q = prof;
    const a = new AbortController();
    linhas = null;
    void tudo<LinhaRepasse>(`/repasses/${q}/linhas?mes=${mes}`, a.signal).then((r) => (linhas = r.itens), () => {});
    return () => a.abort();
  });
  const valor = $derived(tipo === 'fixo' ? fixo : leCento(pc));
  const nova = $derived({ profissional_id: prof, procedimento_id: proc || null, convenio_id: paga && paga !== 'particular' ? paga : null, particular: paga === 'particular', tipo, valor: valor ?? 0, de: desde });
  const antiga = $derived(regras.find((r) => igual(r, nova) && (!r.ate || r.ate >= desde)));
  const preso = $derived(antiga && antiga.de >= desde ? `Já existe uma igual desde ${diaCheio(antiga.de)}. Escolha um dia depois dela.` : '');
  const p = $derived(linhas && valor !== null ? previa(linhas, regras, nova) : null);
  const vale = $derived(Boolean(prof) && valor !== null && valor > 0 && !preso && !indo);
  async function cria(fecha: () => void): Promise<void> {
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      if (antiga && !antiga.ate) await pede('POST', `/repasses/regras/${antiga.id}/encerrar`, { ate: somaDias(desde, -1) }, { repete: true });
      await pede<Regra>('POST', '/repasses/regras', { id, ...nova }, { repete: true });
      fecha();
      onmudou();
      avisos.mostra(`Regra de ${quem.find((q) => q.id === prof)?.curto ?? 'repasse'} valendo desde ${diaCurto(desde)}`);
    } catch (e) {
      erro = recado(e);
      onmudou();
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="regra" titulo="Nova regra" sub={para?.falta ? `${para.falta.procedimento ?? 'Atendimento'} de ${para.falta.paciente ?? 'paciente'}, ${reais(para.falta.valor)}, está sem regra` : 'Vale para atendimentos do dia escolhido em diante'} tipo="centro" largura={480} {de} {onfecha}>
  {#snippet children(fecha)}
    <form id="regra" class="pilha" onsubmit={(e) => { e.preventDefault(); void cria(fecha); }}>
      <label class="campo"><span>Quem recebe</span><select class="entrada" bind:value={prof}>{#each quem as q (q.id)}<option value={q.id}>{q.nome}</option>{/each}</select></label>
      <div class="dois">
        <label class="campo"><span>Fazendo o quê</span><select class="entrada" bind:value={proc}><option value="">Qualquer coisa</option>{#each procs as q (q.id)}<option value={q.id}>{q.nome}</option>{/each}</select></label>
        <label class="campo"><span>Quem paga</span><select class="entrada" bind:value={paga}><option value="">Qualquer um</option><option value="particular">Só particular</option>{#each convs as c (c.id)}<option value={c.id}>{c.nome}</option>{/each}</select></label>
      </div>
      <Segmento nome="Como calcula" cheio opcoes={[{ v: 'percentual', t: 'Uma parte' }, { v: 'fixo', t: 'Valor fixo' }]} valor={tipo} onmuda={(t) => (tipo = t)} />
      {#if tipo === 'percentual'}
        <div class="parte"><label class="campo"><span>Parte da pessoa, em %</span><input class="entrada" inputmode="decimal" data-foco maxlength="6" bind:value={pc} aria-invalid={leCento(pc) === null ? 'true' : undefined} /></label><input class="puxador" type="range" style:--p="{(leCento(pc) ?? 0) / 100}%" min="0" max="100" step="5" aria-label="Parte da pessoa" value={(leCento(pc) ?? 0) / 100} oninput={(e) => (pc = e.currentTarget.value)} /></div>
        <div class="barra" aria-hidden="true"><i style:flex-grow={leCento(pc) ?? 0}>{#if (leCento(pc) ?? 0) > 1500}pessoa{/if}</i><u style:flex-grow={10000 - (leCento(pc) ?? 0)}>{#if (leCento(pc) ?? 0) < 8500}clínica{/if}</u></div>
      {:else}<CampoReais rotulo="Quanto por atendimento" valor={fixo} foco onmuda={(v) => (fixo = v)} apoio="Conta pelo atendimento feito, mesmo que o dinheiro ainda não tenha entrado." />{/if}
      <Quando nome="Começa em" opcoes={[{ v: primeiroDia(mes), t: `1º de ${mesFalado(mes, sessao.hoje)}` }, { v: sessao.hoje, t: 'Hoje' }, { v: primeiroDia(somaMes(mes, 1)), t: `1º de ${mesFalado(somaMes(mes, 1), sessao.hoje)}` }]} valor={desde} onmuda={(d) => d && (desde = d)} />
      <div class="previa" aria-live="polite">
        {#if preso}<b>{preso}</b>
        {:else if !p}<b>{linhas ? 'Escreva quanto, e a prévia aparece aqui.' : 'Buscando os atendimentos do mês'}</b>
        {:else if p.muda.length}<b>Prévia: muda {plural(p.muda.length, 'atendimento', 'atendimentos')} de {mesFalado(mes, sessao.hoje)}</b><span>De {reais(p.antes)} para {reais(p.depois)}, contando o que ainda não entrou.</span>
          <small>{p.muda.slice(0, 3).map((l) => `${l.paciente.nome}, ${l.procedimento.nome}`).join('. ')}{p.muda.length > 3 ? ` e mais ${p.muda.length - 3}` : ''}</small>
        {:else}<b>Prévia: não muda nada em {mesFalado(mes, sessao.hoje)}</b><span>Ou nenhum atendimento é assim, ou outra regra mais específica ganha.</span>{/if}
        {#if antiga && !preso}<span>A de hoje, {emPalavras(antiga)}, acaba em {diaCurto(somaDias(desde, -1))}.</span>{/if}
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </form>
  {/snippet}
  {#snippet pe()}<button class="bt tinta todo" form="regra" disabled={!vale}>{valor ? `Criar: ${tipo === 'fixo' ? `${reais(valor)} por atendimento` : cento(valor)}` : 'Criar a regra'}</button>{/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 14px;
  }
  .parte {
    display: grid;
    grid-template-columns: 170px 1fr;
    align-items: end;
    gap: 16px;
  }
  input[type='range'] {
    height: var(--alvo-g);
    min-width: 0;
  }
  .barra {
    display: flex;
    height: 30px;
    border-radius: var(--r-p);
    overflow: hidden;
    font-size: 12.5px;
    font-weight: 600;
    line-height: 30px;
  }
  i,
  u {
    flex-basis: 0;
    padding-inline: 0;
    text-align: center;
    font-style: normal;
    text-decoration: none;
    overflow: hidden;
  }
  i {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  u {
    background: color-mix(in srgb, var(--cor) 17%, var(--papel));
    color: var(--link);
  }
  .previa {
    display: grid;
    gap: 4px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--suave);
    font-size: 13.5px;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
