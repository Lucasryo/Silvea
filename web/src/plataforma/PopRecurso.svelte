<script lang="ts">
  import { posso } from './posso.svelte';
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { lista, plural, semAcento } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { FUSO } from './dados';
  import Fileira from './Fileira.svelte';
  import { dizAlcance, ficaria, porMil, porque, type Alcance, type Dada, type Detalhe, type Fila } from './recursos';
  import UmRecurso from './UmRecurso.svelte';

  /** Um recurso por inteiro. Antes de confirmar, a fileira mostra exatamente quem passa a ter e quem perde. */
  interface Props { id: string; de?: Origem | undefined; onfecha: () => void; onmudou: () => void }
  const { id, de, onfecha, onmudou }: Props = $props();
  let r = $state.raw<Detalhe | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let quer = $state<Alcance>('todas');
  let por = $state(10);
  let motivo = $state('');
  let busca = $state('');
  const MOTIVOS = ['Estamos corrigindo um defeito. Volta em breve.', 'Em manutenção até amanhã.'];
  function recebe(d: Detalhe): void {
    r = d;
    quer = d.alcance;
    if (d.alcance === 'parte') por = d.porcentagem;
    motivo = d.motivo ?? '';
  }
  async function carrega(): Promise<void> {
    try {
      recebe(await le<Detalhe>(`/plataforma/recursos/${id}`));
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());

  const regra = $derived({ alcance: quer, porcentagem: quer === 'parte' ? por : quer === 'todas' ? 100 : 0 });
  const mexeu = $derived(!!r && (quer !== r.alcance || (quer === 'parte' && por !== r.porcentagem)));
  /** Na ordem em que entram: quem já tem primeiro, depois a fila. Assim o controle enche da esquerda para a direita. */
  const fila = $derived([...(r?.clinicas ?? [])].sort((a, b) => Number(b.excecao === 'ligado') - Number(a.excecao === 'ligado') || Number(b.no_plano && b.excecao !== 'fora') - Number(a.no_plano && a.excecao !== 'fora') || a.lugar - b.lugar));
  const depois = $derived(fila.map((c) => ({ c, tem: ficaria(c, regra) })));
  const mapa = $derived(depois.map(({ c, tem }) => (!tem ? 'f' : c.usa || c.fora ? 'u' : 'p')).join(''));
  const ganham = $derived(depois.filter((x) => x.tem && x.c.fora).map((x) => x.c));
  const perdem = $derived(depois.filter((x) => !x.tem && !x.c.fora).map((x) => x.c));
  const diz = (v: Fila[]): string => (v.length <= 3 ? lista(v.map((c) => c.nome)) : `${v.slice(0, 2).map((c) => c.nome).join(', ')} e mais ${v.length - 2}`);

  async function grava(alcance: Alcance, porcentagem: number, motivo: string | null, versao: number): Promise<Detalhe | null> {
    indo = true;
    try {
      const d = await pede<Detalhe>('PUT', `/plataforma/recursos/${id}`, { versao, alcance, porcentagem, motivo }, { repete: false });
      recebe(d);
      onmudou();
      return d;
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega();
      return null;
    } finally {
      indo = false;
    }
  }
  async function confirma(): Promise<void> {
    const antes = r!;
    const d = await grava(quer, por, quer === 'nenhuma' ? motivo.trim() : null, antes.versao);
    if (d) avisos.mostra(`${d.nome}: ${dizAlcance(d).toLowerCase()}.`, () => void grava(antes.alcance, antes.porcentagem, antes.motivo, d.versao));
  }
  async function da(c: Fila, d: Dada, volta = true): Promise<void> {
    indo = true;
    try {
      await pede('PUT', `/plataforma/clinicas/${c.id}/recursos/${id}`, { versao: c.versao, ...d }, { repete: false });
      await carrega();
      onmudou();
      const n = r?.clinicas.find((x) => x.id === c.id);
      if (n) avisos.mostra(`${c.nome}: ${porque(n).toLowerCase()}.`, volta ? () => void da(n, { estado: c.excecao, ate: c.ate }, false) : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega();
    }
    indo = false;
  }
  const listadas = $derived([...(r?.clinicas ?? [])].filter((c) => semAcento(c.nome).includes(semAcento(busca.trim()))).sort((a, b) => Number(!!b.pediu) - Number(!!a.pediu)));
  const [antes, desde] = $derived(r?.saude ? [porMil(r.saude.antes), porMil(r.saude.depois)] : [null, null]);
  const piorou = $derived(desde !== null && r!.saude!.depois.falhas >= 10 && desde > 3 * Math.max(antes ?? 0, 0.5));
  const mil = (n: number): string => (n < 0.05 ? 'nenhuma falha' : `${n.toLocaleString('pt-BR', { maximumFractionDigits: 1 })} falhas`);
</script>

<Pop titulo={r?.nome ?? 'Recurso'} sub={r?.texto ?? ''} {de} tipo="gaveta" largura={560} {onfecha}>
  {#snippet children()}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
    {:else if !r}<Osso n={7} />
    {:else}
      <div class="tudo">
        <section>
          <h2>Até onde vai</h2>
          {#if posso('operacao')}<Segmento nome="Até onde vai" opcoes={[{ v: 'todas', t: 'Em todas' }, { v: 'parte', t: 'Aos poucos' }, { v: 'nenhuma', t: 'Parar' }]} valor={quer} onmuda={(x) => (quer = x)} cheio />
          {:else}<p>{r.alcance === 'todas' ? 'Em todas as clínicas.' : r.alcance === 'nenhuma' ? 'Parado em todas.' : `Em ${r.porcentagem}% das clínicas.`}</p>{/if}
          {#if quer === 'parte' && posso('operacao')}
            <label class="corre surge"><span><b>{por}%</b> das clínicas</span><input type="range" min="1" max="99" bind:value={por} style:--v="{por}%" aria-label="Porcentagem das clínicas" /></label>
          {/if}
          <div class="quem"><Fileira {mapa} nomes={fila.map((c) => c.nome)} grande /></div>
          {#if quer === 'nenhuma' && r.alcance !== 'nenhuma'}
            <label class="campo surge"><span>Por que parou. A gerência das clínicas lê isto</span><input class="entrada" maxlength="200" bind:value={motivo} /></label>
            <div class="linha quebra moldes">{#each MOTIVOS as m (m)}<button class="pilula" onclick={() => (motivo = m)}>{m}</button>{/each}</div>
          {/if}
          {#if mexeu}
            <p class="muda surge" aria-live="polite">{#if ganham.length}<span><b>Passam a ter:</b> {diz(ganham)}.</span>{/if}{#if perdem.length}<span class="perde"><b>Perdem agora:</b> {diz(perdem)}. O que já fizeram continua guardado.</span>{/if}{#if !ganham.length && !perdem.length}<span>Com as clínicas de hoje, nada muda.</span>{/if}</p>
            <div class="linha"><button class="bt" onclick={() => recebe(r!)}>Desistir</button><button class={['bt cresce', quer === 'nenhuma' ? 'critico' : 'tinta']} disabled={indo || (quer === 'nenhuma' && motivo.trim().length < 3)} onclick={confirma}>{quer === 'nenhuma' ? 'Parar em todas agora' : quer === 'todas' ? 'Liberar em todas' : `Liberar para ${plural(depois.filter((x) => x.tem).length, 'clínica', 'clínicas')}`}</button></div>
          {:else if r.alcance === 'nenhuma'}<p class="apoio">As clínicas leem: {r.motivo}</p>
          {:else if posso('operacao')}<p class="apoio">{quer === 'parte' ? 'Subir a porcentagem nunca tira de quem já tem.' : 'Cada clínica recebe conforme o plano dela, e a gerência liga e desliga.'}</p>{/if}
        </section>
        {#if r.saude && desde !== null}
          <p class={['saude', { mal: piorou }]}><b>{piorou ? 'Piorou desde a última mudança.' : 'Sem piora desde a última mudança.'}</b> {alta(mil(desde))} em cada mil pedidos de quem usa, desde {diaFalado(partes(r.saude.desde, FUSO).dia, partes(Date.now(), FUSO).dia)} às {horaDe(r.saude.desde, FUSO)}{antes === null ? '.' : `. No dia antes, ${mil(antes)}.`}</p>
        {/if}
        <Grupo titulo="Clínica por clínica">
          {#if r.clinicas.length > 8}<div class="acha"><Acha bind:valor={busca} nome="Achar clínica" dica="Achar clínica" /></div>{/if}
          <ul>{#each listadas as c (c.id)}<li><UmRecurso nome={c.nome} de={r.nome} n={c} regra={r} parado={indo} onmuda={(d) => da(c, d)} /></li>{/each}</ul>
        </Grupo>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }
  section {
    display: grid;
    gap: 12px;
  }
  h2 {
    font-size: 14px;
    font-weight: 600;
  }
  b {
    font-weight: 600;
  }
  .corre {
    display: grid;
    gap: 6px;
  }
  .corre b {
    font-size: 21px;
    font-variant-numeric: tabular-nums;
  }
  input[type='range'] {
    width: 100%;
    height: 34px;
    margin: 0;
    appearance: none;
    background: linear-gradient(90deg, var(--cor) var(--v), var(--linha-forte) var(--v)) center / 100% 6px no-repeat;
    cursor: grab;
  }
  input[type='range']::-webkit-slider-thumb {
    width: 24px;
    height: 24px;
    appearance: none;
    border: 0;
    border-radius: 0 50% 50%;
    background: var(--cor);
    box-shadow:
      0 0 0 3px #fff,
      0 0 0 4px var(--linha-forte);
    rotate: 45deg;
  }
  input[type='range']::-moz-range-thumb {
    width: 24px;
    height: 24px;
    border: 3px solid #fff;
    border-radius: 0 50% 50%;
    background: var(--cor);
    rotate: 45deg;
  }
  .quem {
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .moldes .pilula {
    height: auto;
    padding-block: 6px;
    text-align: left;
    white-space: normal;
  }
  .muda {
    display: grid;
    gap: 4px;
  }
  .perde b {
    color: var(--critico);
  }
  .saude {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .saude.mal {
    background: var(--critico-suave);
  }
  .saude.mal b {
    color: var(--critico);
  }
  .acha {
    padding: 10px 14px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
</style>
