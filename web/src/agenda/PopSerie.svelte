<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, horaDe, partes, SEMANA } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Id, Instante } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Datas from './Datas.svelte';
  import { agenda, type Lugar } from './estado.svelte';
  import { movel } from './grade';
  import { chaveDe, anda, impede, minutosDe, porJeito, type Ponto } from './serie';

  /** Um horário de uma série mudou de lugar: só ele, dali em diante, ou todos. Mostra onde cada um cai antes. */
  interface Props { c: Compromisso; l: Lugar; choca: Compromisso | null; de: Origem; onfecha: () => void; onso: (c: Compromisso, l: Lugar, choca: Compromisso | null, de: Origem) => void }
  const { c, l, choca, de, onfecha, onso }: Props = $props();
  type Quais = 'este' | 'adiante' | 'todos';
  let quais = $state<Quais>('este');
  let irmaos = $state.raw<Compromisso[]>([]);
  let erro = $state('');
  let indo = $state(false);
  let vez = $state(0);
  const trocas = new SvelteMap<Id, Instante>();
  const pontos = new SvelteMap<Instante, Ponto>();
  // svelte-ignore state_referenced_locally
  void agenda.serie(c.serie_id!).then((v) => (irmaos = v), (e: unknown) => void (erro = recado(e)));

  const faltam = $derived(irmaos.filter((x) => movel(x.situacao)));
  const adiante = $derived(faltam.filter((x) => (x.serie_n ?? 0) >= (c.serie_n ?? 0)));
  const vao = $derived(quais === 'todos' ? faltam : adiante);
  const novos = $derived(anda(vao, c.inicio, l.inicio, sessao.fuso));
  /** Cada horário anda com o próprio serviço e o próprio tempo: a primeira conversa é mais longa que a sessão. */
  const jeitos = $derived(new Map(vao.map((x) => [x.id, { tipo: x.tipo_id, dur: minutosDe(x), aparelho: x.equipamento_id ?? null }])));
  const itens = $derived(novos.map((x) => ({ chave: x.id, inicio: trocas.get(x.id) ?? x.inicio, trocada: trocas.has(x.id), ...jeitos.get(x.id)! })));
  const presas = $derived(itens.filter((x) => impede(pontos.get(x.inicio))).length);
  const lendo = $derived(quais !== 'este' && !itens.every((x) => pontos.has(x.inicio)));
  const opcoes = $derived([{ v: 'este', t: 'Só este' }, ...(adiante.length > 1 ? [{ v: 'adiante', t: `Daqui em diante, ${adiante.length}` }] : []), ...(faltam.length > adiante.length ? [{ v: 'todos', t: `Todos, ${faltam.length}` }] : [])] as { v: Quais; t: string }[]);
  const quando = (i: Instante): string => `${SEMANA[diaDaSemana(partes(i, sessao.fuso).dia)]} às ${horaDe(i, sessao.fuso)}`;

  $effect(() => {
    void vez;
    if (quais === 'este' || !vao.length) return;
    let vale = true;
    const comum = { profissional_id: l.profissional_id, sala_id: l.sala_id, a_partir: vao[0]!.id };
    Promise.all(porJeito(itens).map((g) => pede<{ itens: Ponto[] }>('POST', '/agenda/series/ver', { ...comum, ...g }))).then(
      (v) => { if (vale) v.forEach((r) => r.itens.forEach((p) => pontos.set(chaveDe(p.inicio), p))); },
      (e: unknown) => { if (vale && !ehErro(e, 'sem_sessao')) erro = recado(e); },
    );
    return () => void (vale = false);
  });
  async function muda(fecha: () => void): Promise<void> {
    const [ancora, lugar] = [vao[0], novos[0]];
    if (!ancora || !lugar) return;
    indo = true;
    erro = '';
    const x = await agenda.mudaSerie(c.serie_id!, { a_partir: ancora.id, versao: agenda.comps.get(ancora.id)?.versao ?? ancora.versao, inicio: lugar.inicio, profissional_id: l.profissional_id, sala_id: l.sala_id, trocas: [...trocas].filter(([id]) => vao.some((v) => v.id === id)).map(([id, inicio]) => ({ id, inicio })) }, `${c.paciente.nome}: ${plural(vao.length, 'horário mudou', 'horários mudaram')} para ${quando(l.inicio)}.`);
    indo = false;
    if (!x) return fecha();
    erro = x.message;
    if (ehErro(x, 'versao_antiga')) irmaos = await agenda.serie(c.serie_id!).catch(() => irmaos);
    vez++;
  }
</script>

<Pop titulo="Mudar quais horários?" sub="{c.paciente.nome}: de {quando(c.inicio)} para {quando(l.inicio)}." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <Segmento nome="Quais mudar" cheio {opcoes} valor={quais} onmuda={(v) => { quais = v; trocas.clear(); erro = ''; }} />
      {#if quais === 'este'}
        <p class="apoio">Os outros horários da série ficam onde estão.</p>
      {:else}
        <p class={{ apoio: !presas, chama: presas }} role="status">{lendo ? 'Conferindo onde cada um cai' : presas ? `${presas === 1 ? 'Uma data não cabe' : `${presas} datas não cabem`}. Escolha outra ou deixe onde está.` : 'Todos cabem na hora nova.'}</p>
        <Datas {itens} {pontos} prof={l.profissional_id} tipo={c.tipo_id} dur={minutosDe(c)} pula="Deixar onde está" deixa="Usar a hora nova"
          ontroca={(k, i) => { if (i) trocas.set(k, chaveDe(i)); else trocas.delete(k); }}
          onpula={(k) => { const x = vao.find((v) => v.id === k); if (x) trocas.set(k, chaveDe(x.inicio)); }} />
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if quais === 'este'}<button class="bt tinta todo" data-foco onclick={() => { const [f, a, b, x, d] = [onso, c, l, choca, de]; fecha(); setTimeout(() => f(a, b, x, d), 150); }}>Mudar só este</button>
      {:else}<button class="bt tinta todo" disabled={indo || lendo || presas > 0} onclick={() => muda(fecha)}>Mudar {vao.length} horários</button>{/if}
      <button class="bt todo" onclick={fecha}>Deixar como está</button>
    </div>
  {/snippet}
</Pop>

<style>
  .chama {
    color: var(--atencao);
    font-size: 13px;
    font-weight: 550;
  }
</style>
