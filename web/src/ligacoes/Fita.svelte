<script lang="ts">
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, horaDe, instante, partes } from '../nucleo/tempo';
  import type { AgendaResposta, Dia, Id, Instante } from '../nucleo/tipos';

  /**
   * O dia de quem atende, deitado numa fita: onde o horário cai, com o que já está marcado em volta. Acertando a hora,
   * os livres aparecem embaixo e a gota anda até o escolhido.
   */
  interface Props { quando: Instante; profissional: Id; tipo: Id | null; alvo: Id | null; /** Sai da agenda em vez de entrar. */ sai?: boolean; acerta?: boolean; onescolhe?: (t: Instante) => void }
  const { quando, profissional, tipo, alvo, sai = false, acerta = false, onescolhe }: Props = $props();
  let a = $state.raw<AgendaResposta | null>(null);
  let livres = $state.raw<Instante[] | null>(null);
  const dia = $derived<Dia>(partes(quando, sessao.fuso).dia);
  $effect(() => {
    const d = dia, c = new AbortController();
    le<AgendaResposta>(`/agenda?de=${d}&ate=${d}`, { sinal: c.signal }).then((r) => (a = r), () => {});
    return () => c.abort();
  });
  $effect(() => {
    if (!acerta || !tipo) return;
    const c = new AbortController();
    livres = null;
    le<{ itens: { inicio: Instante }[] }>(`/agenda/vagas?profissional_id=${profissional}&tipo_id=${tipo}&de=${dia}&dias=1`, { sinal: c.signal }).then((r) => (livres = [...new Set(r.itens.map((x) => x.inicio))]), () => (livres = []));
    return () => c.abort();
  });
  const min = (t: Instante): number => partes(t, sessao.fuso).min;
  const prof = $derived(a?.profissionais.find((p) => p.id === profissional));
  const dura = $derived(prof?.tipos.find((t) => t.id === tipo)?.duracao_min ?? a?.tipos.find((t) => t.id === tipo)?.duracao_min ?? 30);
  const deles = $derived((a?.compromissos ?? []).filter((c) => c.profissional_id === profissional && c.situacao !== 'cancelado' && c.id !== alvo));
  const semana = $derived(new Date(`${dia}T12:00:00Z`).getUTCDay());
  const horas = $derived.by(() => {
    const e = prof?.expediente.filter((x) => x.dia === semana) ?? [];
    const m = [min(quando), min(quando) + dura, ...e.flatMap((x) => [x.de_min, x.ate_min]), ...deles.flatMap((c) => [min(c.inicio), min(c.fim)])];
    return { de: Math.floor(Math.min(...m) / 60) * 60, ate: Math.ceil(Math.max(...m) / 60) * 60 };
  });
  const x = (m: number): number => ((m - horas.de) / Math.max(60, horas.ate - horas.de)) * 100;
  const passo = $derived(horas.ate - horas.de > 480 ? 120 : 60);
  const marcas = $derived(Array.from({ length: Math.floor((horas.ate - horas.de) / passo) + 1 }, (_, i) => horas.de + i * passo));
  const vizinhos = $derived(deles.map((c) => ({ de: min(c.inicio), ate: min(c.fim), nome: c.paciente.nome })).sort((p, q) => p.de - q.de));
  const m0 = $derived(min(quando));
  const antes = $derived(vizinhos.findLast((v) => v.ate <= m0));
  const depois = $derived(vizinhos.find((v) => v.de >= m0 + dura));
  /** O mesmo que a fita mostra, para quem não vê a fita. */
  const conta = $derived(`${antes ? `Antes, ${antes.nome} até ${hora(antes.ate)}` : 'Ninguém antes'}. ${depois ? `Depois, ${depois.nome} às ${hora(depois.de)}` : 'Ninguém depois'}.`);
</script>

{#if a}<div class="surge">
  <div class="fita" aria-hidden="true">
    {#each marcas as m (m)}<i class="hora" style:left="{x(m)}%"><span>{hora(m)}</span></i>{/each}
    {#each vizinhos as v (`${v.de} ${v.nome}`)}<i class="ocupado" style:left="{x(v.de)}%" style:width="{x(v.ate) - x(v.de)}%"></i>{/each}
    <i class={['este', { sai }]} style:left="{x(m0)}%" style:width="{x(m0 + dura) - x(m0)}%"></i>
  </div>
  <p class="apoio">{conta}</p>
  {#if acerta}{#if livres === null}<p class="apoio">Vendo os horários livres</p>{:else if !livres.length}<p class="apoio">Nenhum outro horário livre neste dia.</p>{:else}<div class="livres" role="radiogroup" aria-label="Outro horário">{#each livres as t (t)}<button type="button" class="pilula" role="radio" aria-checked={partes(t, sessao.fuso).min === m0} onclick={() => onescolhe?.(instante(dia, min(t), sessao.fuso))}>{horaDe(t, sessao.fuso)}</button>{/each}</div>{/if}{/if}
</div>{/if}

<style>
  .fita {
    position: relative;
    height: 48px;
    margin: 2px 14px 6px;
    border-radius: 6px;
    background: linear-gradient(var(--bandeja) 0 0) no-repeat 0 0 / 100% 26px;
  }
  i {
    position: absolute;
    top: 0;
    height: 26px;
  }
  .hora {
    width: 1px;
    background: var(--linha-forte);
  }
  .hora span {
    position: absolute;
    top: 30px;
    left: 0;
    translate: -50% 0;
    color: var(--tinta-2);
    font-size: 12px;
    font-style: normal;
  }
  .ocupado {
    border: 1px solid var(--bandeja);
    border-radius: 5px;
    background: var(--fio, #c9c9c6);
  }
  .este {
    min-width: 6px;
    border-radius: 5px;
    background: var(--cor);
    box-shadow: 0 0 0 2px var(--papel);
    transition: left 320ms var(--curva);
    animation: cai 420ms var(--curva) backwards;
  }
  .sai {
    background: repeating-linear-gradient(135deg, var(--papel) 0 4px, var(--atencao) 4px 5px);
    box-shadow: inset 0 0 0 1px var(--atencao), 0 0 0 2px var(--papel);
  }
  .livres {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: 168px;
    margin-top: 8px;
    overflow: auto;
  }
  @keyframes cai {
    from {
      opacity: 0;
      transform: translateY(-14px);
    }
  }
</style>
