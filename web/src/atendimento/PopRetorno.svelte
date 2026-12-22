<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { busca, le, recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, partes, somaDias } from '../nucleo/tempo';
  import type { Atendimento, Vaga } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Horários livres perto da data pedida. Quem marca é a recepção; quem atende deixa o horário escrito. */
  interface Props { a: Atendimento; dias: number; de: Origem; onfecha: () => void; onescreve: (t: string, dias: number) => void }
  const { a, dias: pedido, de, onfecha, onescreve }: Props = $props();
  // svelte-ignore state_referenced_locally
  let dias = $state(pedido);
  let vagas = $state.raw<Vaga[] | null>(null);
  let erro = $state('');
  let qual = $state<Vaga | null>(null);
  const alvo = $derived(somaDias(sessao.hoje, dias));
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
  const fala = (v: Vaga): string => `${diaLongo(partes(v.inicio, sessao.fuso).dia)}, ${horaDe(v.inicio, sessao.fuso)}`;
</script>

<Pop titulo="Retorno" sub="Perto de {diaLongo(alvo)}" {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <Passo nome="Daqui a quantos dias" texto="{dias} dias" menos={dias > 1} mais={dias < 180} onmenos={() => (dias -= dias > 14 ? 5 : 1)} onmais={() => (dias += dias >= 14 ? 5 : 1)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>
      {:else if !vagas}<p class="apoio" role="status">Procurando horário livre</p>
      {:else}
        <div class="vagas" role="radiogroup" aria-label="Horários livres">
          {#each vagas as v, i (v.inicio)}
            {const p = $derived(partes(v.inicio, sessao.fuso))}
            <button class="carta sobe" style:--i={i} role="radio" aria-checked={qual === v} onclick={() => (qual = v)}><b>{horaDe(v.inicio, sessao.fuso)}</b><span>{alta(diaLongo(p.dia))}</span></button>
          {:else}<p class="apoio">Nada livre nessa semana. Mude os dias.</p>{/each}
        </div>
      {/if}
      {#if sessao.pode('EditarAgenda')}
        <button class="bt tinta todo" onclick={() => { pedidos.marcar = { paciente: { id: a.paciente.id, nome: a.paciente.nome }, ...(tipo && { tipo_id: tipo.id }), desde: qual ? partes(qual.inicio, sessao.fuso).dia : alvo, ...(qual && { vaga: { profissional_id: a.profissional.id, inicio: qual.inicio } }) }; fecha(); rota.vai('/agenda'); }}><Icone nome="agenda" t={18} />Marcar na agenda</button>
      {:else}
        <button class="bt tinta todo" onclick={() => { const t = qual ? `Retorno sugerido: ${fala(qual)}.` : `Retorno por volta de ${diaLongo(alvo)}.`; fecha(); setTimeout(() => onescreve(t, dias), 150); }}>Escrever nas orientações</button>
        <p class="miudo">Isto não reserva o horário. A recepção marca na saída.</p>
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
