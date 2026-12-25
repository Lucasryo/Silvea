<script lang="ts">
  import type { Compromisso, Id } from '../nucleo/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import { agenda } from './estado.svelte';
  import { movel } from './grade';

  /** Era retorno e marcaram consulta, a sala ficou apertada, o aparelho está em uso: troca sem mexer na hora. */
  const { c, onvolta }: { c: Compromisso; onvolta: () => void } = $props();
  const tipos = $derived.by(() => {
    const v = agenda.prof(c.profissional_id)?.tipos.map((t) => ({ id: t.id, nome: agenda.nomeTipo(t.id) })) ?? [];
    return v.some((t) => t.id === c.tipo_id) ? v : [{ id: c.tipo_id, nome: agenda.nomeTipo(c.tipo_id) || 'O de agora' }, ...v];
  });
  const lugar = $derived(movel(c.situacao));
  const troca = (m: { tipo_id?: Id; sala_id?: Id | null; equipamento_id?: Id | null; por_video?: boolean }, diz: string): void => void agenda.ajusta(c.id, m, diz);
</script>

<div class="pilha sobe">
  <div class="campo"><span>Atendimento</span><div class="linha quebra" role="group" aria-label="Atendimento">{#each tipos as t (t.id)}<button type="button" class="pilula" aria-pressed={t.id === c.tipo_id} onclick={() => { if (t.id !== c.tipo_id) troca({ tipo_id: t.id }, `${c.paciente.nome}: agora é ${t.nome.toLowerCase()}. O horário reservado não mudou.`); }}>{t.nome}</button>{/each}</div></div>
  {#if lugar && sessao.tem('telemedicina')}<div class="campo"><span>Onde</span><div class="linha quebra" role="group" aria-label="Onde">{#each [false, true] as q (q)}<button type="button" class="pilula" aria-pressed={(c.por_video ?? false) === q} onclick={() => { if ((c.por_video ?? false) !== q) troca({ por_video: q }, q ? `${c.paciente.nome}: agora é por vídeo. Mande o endereço de novo, para ficar sabendo.` : `${c.paciente.nome}: agora é na clínica. Avise, para vir.`); }}>{q ? 'Por vídeo' : 'Na clínica'}</button>{/each}</div></div>{/if}
  {#if lugar}
    <label class="campo"><span>Sala</span><select class="entrada" value={c.sala_id ?? ''} onchange={(e) => { const x = e.currentTarget.value || null; troca({ sala_id: x }, x ? `${c.paciente.nome}: ${agenda.nomeSala(x)}.` : `${c.paciente.nome}: sem sala.`); }}><option value="">Sem sala</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>
    {#if agenda.equipamentos.length}<label class="campo"><span>Aparelho</span><select class="entrada" value={c.equipamento_id ?? ''} onchange={(e) => { const x = e.currentTarget.value || null; troca({ equipamento_id: x }, x ? `${c.paciente.nome}: ${agenda.nomeAparelho(x)} reservado.` : `${c.paciente.nome}: sem aparelho.`); }}><option value="">Nenhum</option>{#each agenda.equipamentos as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
  {/if}
  <button type="button" class="bt todo" onclick={onvolta}>Pronto</button>
</div>
