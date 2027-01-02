<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, hora, horaDe, partes } from '../nucleo/tempo';
  import type { Compromisso, Dia, Id, Situacao } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { confirmacoes, faixaDe, falaPedido } from './confirmacoes.svelte';
  import { agenda } from './estado.svelte';
  import { buracos, espera } from './grade';
  import { pasta } from './pasta';
  import { nomesDe, quemEspera } from './vaga';
  import { visao } from './visao.svelte';
  import FaltaReceber from '../pix/FaltaReceber.svelte';
  import { saida } from '../pix/saida.svelte';
  import Vez from '../sala/Vez.svelte';

  /** O que pede uma mão agora, na ordem em que a recepção resolve: quem chegou, quem está dentro, quem saiu sem pagar, quem falta confirmar, quem cabe. */
  interface Props {
    onabre: (c: Compromisso, de: Origem) => void;
    onlista: (l: { titulo: string; sub: string; ids: Id[]; passo: [Situacao, string] | null; telefone?: boolean; de: Origem }) => void;
    onburaco: (b: { nome: string; ids: Id[]; prof: Id; dia: Dia; min: number; de: Origem }) => void;
  }
  const { onabre, onlista, onburaco }: Props = $props();
  $effect(() => saida.liga());
  const edita = $derived(sessao.pode('EditarAgenda'));
  const dia = $derived(agenda.doDia(visao.dia));
  const de = (s: Situacao): Compromisso[] => dia.filter((c) => c.situacao === s);
  const chegou = $derived(de('chegou').sort((a, b) => (a.chegou_em ?? '').localeCompare(b.chegou_em ?? '')));
  /** Só o próximo pela hora marcada tem o botão âmbar: chegar cedo não passa na frente. */
  const vez = $derived(chegou.reduce<Compromisso | null>((a, b) => (a && a.inicio <= b.inicio ? a : b), null)?.id);
  const dentro = $derived(de('atendimento'));
  const tarde = $derived(dia.filter((c) => c.atraso_min && espera(c)));
  // Quem ainda não foi chamado vem antes: o resto espera a resposta da pessoa.
  const pedido = (c: Compromisso): string => { const u = confirmacoes.de(c.id)?.ultimo; return u ? falaPedido(u) : ''; };
  const falta = $derived(de('marcado').sort((a, b) => Number(Boolean(pedido(a))) - Number(Boolean(pedido(b)))));
  const olha = $derived(visao.dia >= sessao.hoje && falta.length > 0);
  $effect(() => (olha ? confirmacoes.mostra(...faixaDe(visao.dia)) : undefined));
  const passou = (iso: string | null): number => Math.max(0, Math.round((sessao.agora - Date.parse(iso ?? '')) / 60_000) || 0);
  const curto = (c: Compromisso): string => agenda.prof(c.profissional_id)?.curto ?? '';

  /** Vãos que servem para alguém da lista. Só soma e compara: nada é marcado sozinho. */
  const cabem = $derived(
    visao.colunas
      .flatMap((c) => {
        const p = agenda.prof(c.profissional_id);
        if (!p || c.dia < sessao.hoje) return [];
        const vem = new Set(agenda.doDia(c.dia).map((x) => x.paciente.id));
        const q = { dia: c.dia, hoje: sessao.hoje, agora: sessao.minuto };
        return buracos(c.livres, c.dia === sessao.hoje ? sessao.minuto : 0, 10).flatMap((b) => quemEspera(p, b, agenda.espera, vem, q).map((x) => ({ c, p, b: { de: x.min, ate: b.ate }, quem: x.quem })));
      })
      .slice(0, 3),
  );
</script>

{#snippet pessoa(c: Compromisso, lado: string, sub: string, alerta = false)}
  <button class="p" style:--p={pasta(c.profissional_id)} onclick={(e) => onabre(c, origemDe(e))}>
    <span class="cresce"><b class="corta">{c.paciente.nome}</b><small class="corta">{sub}</small></span><strong class={{ alerta }}>{lado}</strong>
  </button>
{/snippet}

<aside aria-label="Agora na clínica">
  {#if visao.dia === sessao.hoje}
    <section>
      <h2>{pal.Espera}<span>{chegou.length}</span></h2>
      {#each chegou as c (c.id)}
        <div class="com sobe">
          {@render pessoa(c, duracao(passou(c.chegou_em)), `${horaDe(c.inicio, sessao.fuso)} com ${curto(c)}`, passou(c.chegou_em) >= 20)}
          {#if edita || sessao.pode('MovimentarFila')}<Vez {c} forte={c.id === vez} />{/if}
        </div>
      {:else}<p>Ninguém esperando.</p>{/each}
    </section>
    <section>
      <h2>Em {pal.ato}<span>{dentro.length}</span></h2>
      {#each dentro as c (c.id)}
        {const fim = $derived(partes(c.fim, sessao.fuso).min - sessao.minuto)}
        {@render pessoa(c, fim >= 0 ? `até ${horaDe(c.fim, sessao.fuso)}` : `passou ${duracao(-fim)}`, `${curto(c)}${agenda.temSala ? `, ${agenda.nomeSala(c.sala_id)}` : ''}`, fim < 0)}
      {:else}<p>{agenda.temSala ? 'Nenhuma sala ocupada.' : 'Ninguém agora.'}</p>{/each}
    </section>
  {/if}
  {#if (saida.itens.length || saida.recebendo) && visao.dia === sessao.hoje}
    <section>
      <h2>Falta receber<span>{saida.itens.length}</span></h2>
      <FaltaReceber cabem={4} onabre={(id, o) => { const c = agenda.comps.get(id); if (c) onabre(c, o); }} />
    </section>
  {/if}
  {#if tarde.length && visao.dia === sessao.hoje}
    <section>
      <h2>Vem atrasado<span>{tarde.length}</span></h2>
      {#each tarde as c (c.id)}<div class="sobe">{@render pessoa(c, `perto das ${horaDe(new Date(Date.parse(c.inicio) + c.atraso_min! * 60_000).toISOString(), sessao.fuso)}`, `era ${horaDe(c.inicio, sessao.fuso)} com ${curto(c)}`)}</div>{/each}
    </section>
  {/if}
  {#if falta.length}
    <section>
      <h2>Falta confirmar<span>{falta.length}</span></h2>
      {#each falta.slice(0, 4) as c (c.id)}{@render pessoa(c, horaDe(c.inicio, sessao.fuso), pedido(c) || `${curto(c)}, ${agenda.nomeTipo(c.tipo_id)}`, confirmacoes.de(c.id)?.passou)}{/each}
      <button class="bt todo" onclick={(e) => onlista({ titulo: 'A confirmar', sub: 'Ligue e marque quem confirmou.', ids: falta.map((c) => c.id), passo: ['confirmado', 'Confirmou'], telefone: true, de: origemDe(e) })}>Ligar e confirmar</button>
    </section>
  {/if}
  {#if cabem.length}
    <section>
      <h2>Vaga para quem espera<span>{agenda.espera.length} na espera</span></h2>
      {#each cabem as x (`${x.c.chave}${x.b.de}`)}
        <button class="p" style:--p={pasta(x.p.id)} onclick={(e) => onburaco({ nome: `Cabem às ${hora(x.b.de)}`, ids: x.quem.map((q) => q.id), prof: x.p.id, dia: x.c.dia, min: x.b.de, de: origemDe(e) })}>
          <span class="cresce"><b>{hora(x.b.de)} às {hora(x.b.ate)}</b><small class="corta">{nomesDe(x.quem)}</small></span>
        </button>
      {/each}
    </section>
  {/if}
</aside>

<style>
  aside {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 4px;
    padding: 4px 16px 24px;
    border-left: 1px solid var(--linha);
  }
  section {
    padding: 10px 0 8px;
  }
  section + section {
    border-top: 1px solid var(--linha);
  }
  h2 {
    display: flex;
    justify-content: space-between;
    padding: 2px 2px 6px;
    font-size: 13px;
  }
  h2 span {
    color: var(--tinta-3);
    font-weight: 500;
  }
  section > p {
    padding: 0 2px 6px;
    color: var(--tinta-3);
    font-size: 13px;
  }
  .p {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 46px;
    padding: 5px 8px 5px 13px;
    border-radius: var(--r);
    line-height: 1.35;
    transition: background-color 140ms;
  }
  .p::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 3px;
    background: var(--p);
  }
  .p:hover {
    background: var(--nevoa);
  }
  .com {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .com .p {
    flex: 1;
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  strong {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
    white-space: nowrap;
  }
  .alerta {
    color: var(--atencao);
  }
  .todo {
    margin-top: 6px;
  }
  .p :global(svg) {
    color: var(--tinta-3);
  }
</style>
