<script lang="ts">
  import { onMount } from 'svelte';
  import { ErroApi, le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../../nucleo/tempo';
  import type { Dia, Id, Instante } from '../../nucleo/tipos';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { Animal, Internado, Obito } from '../tipos';

  /** O óbito do animal. Antes de confirmar, diz tudo que vai parar: ninguém liga para a família lembrando de vacina. */
  const { paciente, nome, de, onfecha, onpronto }: { paciente: Id; nome: string; de: Origem; onfecha: () => void; onpronto: () => void } = $props();
  interface Horario { id: Id; quando: Instante; titulo: string }
  let ja = $state.raw<Obito | null | undefined>(undefined);
  let horarios = $state.raw<Horario[] | null>(null);
  let box = $state('');
  let quando = $state<Dia>(sessao.hoje);
  let como = $state<Obito['como'] | null>(null);
  let nota = $state('');
  let erro = $state('');
  let indo = $state(false);
  /** Voltou, mas estes horários já eram de outro. */
  let perdidos = $state.raw<{ id: Id; inicio: Instante }[] | null>(null);
  const COMO: { v: Obito['como']; t: string }[] = [{ v: 'natural', t: 'Natural' }, { v: 'eutanasia', t: 'Eutanásia' }, { v: 'outro', t: 'Outro' }];
  const falada = (q: Instante): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`;
  onMount(() => {
    le<Animal>(`/pacientes/${paciente}/animal`).then((a) => (ja = a.obito ?? null), (e: unknown) => ((ja = null), e instanceof ErroApi && e.status === 404 ? undefined : (erro = recado(e))));
    le<{ itens: (Horario & { tipo: string; situacao: string })[] }>(`/pacientes/${paciente}/movimentos`).then((r) => (horarios = r.itens.filter((x) => x.tipo === 'horario' && Date.parse(x.quando) > sessao.agora && x.situacao !== 'cancelado').reverse()), () => (horarios = []));
    if (sessao.tem('internacao')) le<{ itens: Internado[] }>('/internacao').then((r) => (box = r.itens.find((x) => x.paciente.id === paciente)?.box ?? ''), () => {});
  });
  async function registra(fecha: () => void): Promise<void> {
    if (!como) return void (erro = 'Escolha como foi.');
    indo = true;
    erro = '';
    try {
      const r = await pede<{ desmarcados: Id[] }>('POST', `/pacientes/${paciente}/obito`, { quando, como, nota: nota.trim() || null });
      const n = r.desmarcados.length;
      avisos.mostra(`Registrado na ficha de ${nome}.${n ? ` ${n === 1 ? '1 horário saiu' : `${n} horários saíram`} da agenda.` : ''}`);
      onpronto();
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function volta(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<{ voltaram: unknown[]; nao_voltaram: { id: Id; inicio: Instante }[] }>('POST', `/pacientes/${paciente}/obito/voltar`, { versao: ja!.versao });
      const n = r.voltaram.length;
      avisos.mostra(`A ficha de ${nome} voltou a ser usada.${n ? ` ${n === 1 ? '1 horário voltou' : `${n} horários voltaram`} para a agenda.` : ''}`);
      onpronto();
      if (r.nao_voltaram.length) perdidos = r.nao_voltaram;
      else fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={ja ? `${nome}, óbito em ${diaCheio(ja.quando)}` : `Óbito de ${nome}`} sub="A ficha continua inteira, para leitura." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if ja === undefined}<Osso n={3} alto={44} />
    {:else if perdidos}
      <div class="pilha"><p>{perdidos.length === 1 ? 'Este horário já é de outra pessoa e não voltou:' : 'Estes horários já são de outras pessoas e não voltaram:'}</p><ul>{#each perdidos as h (h.id)}<li>{falada(h.inicio)}</li>{/each}</ul><button class="bt tinta todo" onclick={fecha}>Entendi</button></div>
    {:else if ja}
      <div class="pilha">
        <p>{COMO.find((c) => c.v === ja!.como)?.t}{ja.por ? `. Anotado por ${ja.por}` : ''}.</p>
        {#if ja.nota}<p class="nota">{ja.nota}</p>{/if}
        {#if sessao.pode('EditarProntuario') && ja.versao}<p class="apoio">Se foi engano, a ficha volta a ser usada, e os horários que ainda estiverem livres voltam para a agenda. A alta da internação e as mensagens não voltam.</p>
          <button class="bt todo" disabled={indo} onclick={() => volta(fecha)}>Foi engano, voltar a usar a ficha</button>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </div>
    {:else}
      <form class="pilha" onsubmit={(e) => { e.preventDefault(); void registra(fecha); }}>
        <label class="campo"><span>Dia</span><input class="entrada" type="date" max={sessao.hoje} required bind:value={quando} /></label>
        <div class="campo"><span id="como-foi">Como foi</span><div class="linha" role="radiogroup" aria-labelledby="como-foi">{#each COMO as c (c.v)}<button type="button" class="pilula cresce" role="radio" aria-checked={como === c.v} onclick={() => { como = c.v; erro = ''; }}>{c.t}</button>{/each}</div></div>
        <label class="campo"><span>O que anotar, se quiser</span><textarea class="entrada" rows="2" maxlength="4000" bind:value={nota}></textarea></label>
        <section aria-label="O que para"><h3>O que para</h3>
          <ul>
            {#if !horarios}<li><Osso n={1} alto={20} /></li>
            {:else}{#each horarios as h (h.id)}<li>{falada(h.quando)}<small>{h.titulo}, sai da agenda</small></li>{/each}{/if}
            {#if box}<li>Internação<small>{nome} recebe alta e {box} fica livre</small></li>{/if}
            <li>Lembretes de vacina, prevenção e retorno<small>e as mensagens que ainda não saíram</small></li>
          </ul></section>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={fecha}>Agora não</button><button class="bt tinta cresce" disabled={indo || !quando}>Registrar</button></div>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  section {
    padding: 12px 14px 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  h3 {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  li {
    padding: 7px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .nota {
    white-space: pre-line;
  }
</style>
