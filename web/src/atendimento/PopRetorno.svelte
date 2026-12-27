<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { busca, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { cria } from '../interno/tarefas';
  import { alta, diaCurto, diaLongo, horaDe, partes, semDomingo, somaDias } from '../nucleo/tempo';
  import type { Atendimento, Compromisso, Dia, Vaga } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Horários livres perto da data pedida. Quem marca é a recepção; quem atende deixa o horário escrito. */
  interface Props { a: Atendimento; dias: number; de: Origem; onfecha: () => void; onescreve: (t: string, dia: Dia) => void }
  const { a, dias: pedido, de, onfecha, onescreve }: Props = $props();
  // svelte-ignore state_referenced_locally
  let dias = $state(pedido);
  let vagas = $state.raw<Vaga[] | null>(null);
  let erro = $state('');
  let qual = $state.raw<Vaga | null>(null);
  let indo = $state(false);
  const alvo = $derived(semDomingo(somaDias(sessao.hoje, dias)));
  const longe = (v: Vaga): number => Math.abs(Date.parse(v.inicio) - Date.parse(`${alvo}T15:00:00Z`));
  const tipo = $derived(agenda.tipos.find((t) => /retorno/i.test(t.nome)) ?? agenda.tipos[0]);
  $effect(() => {
    if (!tipo) return;
    const q = busca({ profissional_id: a.profissional.id, tipo_id: tipo.id, de: somaDias(alvo, -2), dias: 7 });
    const c = new AbortController();
    const t = setTimeout(() => {
      vagas = null;
      qual = null;
      le<{ itens: Vaga[] }>(`/agenda/vagas${q}`, { sinal: c.signal }).then(
        (r) => {
          // Uma vaga por meio período: perto da data, sem uma lista de cinquenta horários.
          const visto = new Set<string>();
          vagas = r.itens.filter((v) => {
            const p = partes(v.inicio, sessao.fuso);
            const k = `${p.dia}${p.min < 720}`;
            return visto.has(k) ? false : visto.add(k);
          })
            .sort((x, y) => longe(x) - longe(y))
            .slice(0, 6)
            .sort((x, y) => (x.inicio < y.inicio ? -1 : 1));
        },
        (e) => c.signal.aborted || (erro = recado(e)),
      );
    }, 250);
    return () => {
      clearTimeout(t);
      c.abort();
    };
  });
  // svelte-ignore state_referenced_locally
  const naLista = Boolean(a.compromisso_id) && sessao.tem('retorno_no_prazo');
  /** O mesmo pedido que o Assistente faz: o prazo mora na visita, e a recepção vê em Hoje. Sem visita na agenda, vira tarefa dela. */
  async function pedeRetorno(dia: Dia): Promise<void> {
    if (naLista) {
      const agora = await le<Compromisso>(`/agenda/compromissos/${a.compromisso_id}`);
      agenda.aplica(await pede<Compromisso>('POST', `/agenda/compromissos/${a.compromisso_id}/retorno`, { versao: agora.versao, em: dia }));
    } else if (sessao.tem('recados')) await cria({ texto: `Marcar o retorno de ${a.paciente.nome} até ${diaCurto(dia)}${qual ? `, de preferência às ${horaDe(qual.inicio, sessao.fuso)}` : ''}`, prazo: null, paciente_id: a.paciente.id, para_cargo: 'Recepcao' });
  }
  const temPedido = naLista || sessao.tem('recados');
  async function manda(fecha: () => void): Promise<void> {
    indo = true;
    const dia = qual ? partes(qual.inicio, sessao.fuso).dia : alvo;
    const t = qual ? `Retorno sugerido: ${fala(qual)}.` : `Retorno por volta de ${diaLongo(alvo)}.`;
    try {
      await pedeRetorno(dia);
      fecha();
      setTimeout(() => onescreve(t, dia), 150);
      if (temPedido) avisos.mostra('O pedido está com a recepção');
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const fala = (v: Vaga): string => `${diaLongo(partes(v.inicio, sessao.fuso).dia)}, ${horaDe(v.inicio, sessao.fuso)}`;
</script>

<Pop capa="agenda" titulo="Retorno" sub="Perto de {diaLongo(alvo)}" {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <Passo nome="Daqui a quantos dias" texto="{dias} {dias === 1 ? 'dia' : 'dias'}" menos={dias > 1} mais={dias < 180} onmenos={() => (dias -= dias > 14 ? 5 : 1)} onmais={() => (dias += dias >= 14 ? 5 : 1)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !vagas}{#if !erro}<p class="apoio" role="status">Procurando horário livre</p>{/if}
      {:else}
        <div class="vagas" role="radiogroup" aria-label="Horários livres">
          {#each vagas as v, i (v.inicio)}
            {const p = $derived(partes(v.inicio, sessao.fuso))}
            <button class="carta sobe" style:--i={i} role="radio" aria-checked={qual === v} onclick={() => (qual = qual === v ? null : v)}><b>{horaDe(v.inicio, sessao.fuso)}</b><span>{alta(diaLongo(p.dia))}</span></button>
          {:else}<p class="apoio">Nada livre nessa semana. Mude os dias.</p>{/each}
        </div>
      {/if}
      {#if sessao.pode('EditarAgenda')}
        <button class="bt tinta todo" onclick={() => { pedidos.marcar = { paciente: { id: a.paciente.id, nome: a.paciente.nome }, ...(tipo && { tipo_id: tipo.id }), desde: qual ? partes(qual.inicio, sessao.fuso).dia : alvo, ...(qual && { vaga: { profissional_id: a.profissional.id, inicio: qual.inicio } }) }; fecha(); rota.vai('/agenda'); }}>Marcar na agenda</button>
      {:else}
        <button class="bt tinta todo" disabled={indo} onclick={() => manda(fecha)}>{temPedido ? 'Pedir à recepção e escrever' : 'Escrever nas orientações'}</button>
        <p class="miudo">Isto não reserva o horário. {temPedido ? `A recepção vê o pedido ${naLista ? 'em Hoje, na lista de retornos' : 'nas tarefas'}, e marca.` : 'Quem cuida da agenda marca na saída.'}</p>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .vagas {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .carta {
    display: grid;
    gap: 1px;
    min-height: 50px;
    padding: 9px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .carta b {
    font-size: 15px;
    font-weight: 600;
    color: var(--tinta);
  }
  .carta[aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
</style>
