<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import Cartao from '../agenda/Cartao.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, instante } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import type { Tipo } from './catalogo';

  /** Um pedaço da agenda com o cartão deste tipo dentro, do tamanho que ele ocupa. É a mesma peça da grade. */
  const { t }: { t: Tipo } = $props();
  const PX = 1.4;
  const prof = $derived(t.profissionais.map((p) => agenda.prof(p.id)).find(Boolean) ?? agenda.profissionais[0]);
  const dura = $derived(t.profissionais.find((p) => p.id === prof?.id)?.duracao_min ?? t.duracao_min);
  const alto = $derived(Math.max(150, Math.min(dura, 150) * PX + 66));
  const c = $derived<Compromisso>({
    id: 'previa', paciente: { id: '', nome: pal.Um }, profissional_id: prof?.id ?? '', sala_id: null, tipo_id: t.id,
    inicio: instante(sessao.hoje, 600, sessao.fuso), fim: instante(sessao.hoje, 600 + dura, sessao.fuso), situacao: 'confirmado', encaixe: false, nota: null, chegou_em: null, comecou_em: null, terminou_em: null, versao: 1,
  });
</script>

<div class="previa" role="img" aria-label="Na agenda, {t.nome} das {hora(600)} às {hora(600 + dura)}{prof ? `, com ${prof.curto}` : ''}">
  <div class="papel" inert aria-hidden="true" style:height="{alto}px">
    {#each [0, 30, 60, 90, 120, 150] as m (m)}{#if m * PX + 18 < alto}<span class={['h', { meia: m % 60 }]} style:top="{m * PX + 18}px">{m % 60 ? '' : hora(600 + m)}</span><i class={{ meia: m % 60 }} style:top="{m * PX + 18}px"></i>{/if}{/each}
    <div class="lugar" style:height="{Math.min(dura, 150) * PX - 2}px"><Cartao {c} tipo={{ nome: t.nome, cor: t.cor }} alt={dura * PX} largo parte={0} movel={false} levando={false} onabre={() => {}} onpega={() => {}} /></div>
  </div>
</div>

<style>
  .previa {
    border: 1px solid var(--linha);
    border-radius: 10px;
    background: var(--papel);
    overflow: hidden;
  }
  .papel {
    position: relative;
    transition: height 280ms var(--curva);
  }
  .h {
    position: absolute;
    left: 9px;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 12px;
  }
  i {
    position: absolute;
    left: 48px;
    right: 0;
    height: 1px;
    background: var(--linha);
  }
  i.meia {
    background: repeating-linear-gradient(90deg, var(--linha) 0 3px, transparent 3px 7px);
  }
  .lugar {
    position: absolute;
    top: 19px;
    left: 52px;
    right: 8px;
    transition: height 280ms var(--curva);
  }
</style>
