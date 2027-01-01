<script lang="ts">
  import type { Compromisso, Id } from '../nucleo/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import { partes } from '../nucleo/tempo';
  import { agenda } from './estado.svelte';
  import { movel } from './grade';
  import { quanto } from './quanto.svelte';
  import { quemSao } from './quem.svelte';
  import QuemPaga from './QuemPaga.svelte';
  import Servico from './Servico.svelte';

  /** Era retorno e marcaram consulta, a sala ficou apertada, o aparelho está em uso: troca sem mexer na hora. */
  const { c, onvolta }: { c: Compromisso; onvolta: () => void } = $props();
  $effect(() => void quemSao.busca(c.paciente.id));
  const ficha = $derived(quemSao.de(c.paciente.id)?.convenio);
  const quer = $derived(c.particular ? null : (c.convenio_id ?? undefined));
  const convenio = $derived(quer !== undefined ? quer : (ficha?.id ?? null));
  const dia = $derived(partes(c.inicio, sessao.fuso).dia);
  $effect(() => void quanto.busca(convenio, dia));
  const precos = $derived(quer === undefined && ficha && !ficha.id ? null : quanto.de(convenio, dia));
  const nome = $derived(c.paciente.nome);
  function paga(v: Id | null | undefined): void {
    if (v === quer) return;
    troca({ convenio_id: v ?? null, particular: v === null }, v === undefined ? `${nome}: volta a valer quem paga na ficha.` : v ? `${nome}: outro convênio paga desta vez.` : `${nome}: particular desta vez.`);
  }
  const lugar = $derived(movel(c.situacao));
  const troca = (m: { tipo_id?: Id; sala_id?: Id | null; equipamento_id?: Id | null; por_video?: boolean; convenio_id?: Id | null; particular?: boolean }, diz: string): void => void agenda.ajusta(c.id, m, diz);
</script>

<div class="pilha sobe">
  <Servico so prof={c.profissional_id} tipo={c.tipo_id} {precos} onescolhe={(t) => { if (t !== c.tipo_id) troca({ tipo_id: t }, `${nome}: agora é ${agenda.nomeTipo(t)}. O horário reservado não mudou.`); }} />
  {#if sessao.eu?.convenios && c.situacao !== 'finalizado'}<QuemPaga {ficha} {quer} onmuda={paga} />{/if}
  {#if lugar && sessao.tem('telemedicina')}<div class="campo"><span>Onde</span><div class="linha quebra" role="group" aria-label="Onde">{#each [false, true] as q (q)}<button type="button" class="pilula" aria-pressed={(c.por_video ?? false) === q} onclick={() => { if ((c.por_video ?? false) !== q) troca({ por_video: q }, q ? `${c.paciente.nome}: agora é por vídeo. Mande o endereço de novo, para ficar sabendo.` : `${c.paciente.nome}: agora é na clínica. Avise, para vir.`); }}>{q ? 'Por vídeo' : 'Na clínica'}</button>{/each}</div></div>{/if}
  {#if lugar}
    {#if agenda.temSala}<label class="campo"><span>Sala</span><select class="entrada" value={c.sala_id ?? ''} onchange={(e) => { const x = e.currentTarget.value || null; troca({ sala_id: x }, x ? `${c.paciente.nome}: ${agenda.nomeSala(x)}.` : `${c.paciente.nome}: sem sala.`); }}><option value="">Sem sala</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
    {#if agenda.equipamentos.length}<label class="campo"><span>Aparelho</span><select class="entrada" value={c.equipamento_id ?? ''} onchange={(e) => { const x = e.currentTarget.value || null; troca({ equipamento_id: x }, x ? `${c.paciente.nome}: ${agenda.nomeAparelho(x)} reservado.` : `${c.paciente.nome}: sem aparelho.`); }}><option value="">Nenhum</option>{#each agenda.equipamentos as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
  {/if}
  <button type="button" class="bt todo" onclick={onvolta}>Pronto</button>
</div>
