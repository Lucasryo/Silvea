<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { instante, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Dia, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Atende } from '../primeiro/passos';
  import { quantosDias } from './turno';

  /** Férias, folga ou licença de uma pessoa: do primeiro ao último dia, a agenda dela não recebe ninguém. */
  interface Props { quem: Atende[]; de: Origem; onfecha: () => void; onpronto: () => void }
  const { quem, de, onfecha, onpronto }: Props = $props();
  const meu = sessao.eu?.usuario.profissional_id;
  // svelte-ignore state_referenced_locally
  let prof = $state<Id>((quem.find((p) => p.id === meu) ?? quem[0])?.id ?? '');
  let ini = $state<Dia>(somaDias(sessao.hoje, 1));
  let fim = $state<Dia>(somaDias(sessao.hoje, 1));
  let motivo = $state('Férias');
  let erro = $state('');
  let indo = $state(false);
  let tem = $state(0);
  const id = uuid7();
  const dias = $derived(quantosDias(ini, fim));
  const PRONTOS = ['Férias', 'Folga', 'Congresso', 'Licença'];
  // A leitura da agenda vai até seis semanas. Mais longe que isso, quem confere é o servidor, na hora de fechar.
  $effect(() => {
    const p = prof, a = ini, b = fim;
    tem = 0;
    if (!p || !a || !b || b < a) return;
    const ate = b > somaDias(a, 41) ? somaDias(a, 41) : b;
    let vale = true;
    void le<AgendaResposta>(`/agenda?de=${a}&ate=${ate}`).then((r) => { if (vale) tem = r.compromissos.filter((c) => c.profissional_id === p && ['marcado', 'confirmado', 'chegou', 'atendimento'].includes(c.situacao)).length; }, () => {});
    return () => (vale = false);
  });
  async function fechaDias(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!ini || !fim || fim < ini) return void (erro = 'O último dia vem depois do primeiro.');
    if (!motivo.trim()) return void (erro = 'Diga o motivo. Ele aparece na agenda.');
    indo = true;
    erro = '';
    const x = await agenda.fechaHorario({ id, profissional_id: prof, sala_id: null, inicio: instante(ini, 0, sessao.fuso), fim: instante(somaDias(fim, 1), 0, sessao.fuso), motivo: motivo.trim(), ...(tem && { manter: true }) });
    indo = false;
    if (x) {
      // Alguém marcou enquanto a janela estava aberta, ou há gente depois das seis semanas: a pessoa vê e decide.
      if (x.codigo === 'tem_compromisso') tem = Math.max(1, tem);
      return void (erro = x.message);
    }
    fecha();
    onpronto();
  }
</script>

<Pop capa="fecha" titulo="Férias ou folga" sub="Ninguém marca {dias > 1 ? 'nesses dias' : 'nesse dia'}." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => fechaDias(e, fecha)}>
      {#if quem.length > 1}<label class="campo"><span>De quem</span><select class="entrada" bind:value={prof}>{#each quem as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>{/if}
      <div class="dois">
        <label class="campo"><span>Primeiro dia</span><input class="entrada" type="date" required min={sessao.hoje} data-foco bind:value={() => ini, (v) => { ini = v; if (fim < v) fim = v; erro = ''; }} /></label>
        <label class="campo"><span>Último dia</span><input class="entrada" type="date" required min={ini} bind:value={() => fim, (v) => { fim = v; erro = ''; }} /></label>
      </div>
      <div class="linha quebra" role="group" aria-label="Quanto tempo">{#each [1, 7, 15, 30] as n (n)}<button type="button" class="pilula" aria-pressed={dias === n} onclick={() => (fim = somaDias(ini, n - 1))}>{plural(n, 'dia', 'dias')}</button>{/each}</div>
      <label class="campo"><span>Motivo</span><input class="entrada" maxlength="120" list="motivos-folga" bind:value={motivo} /></label>
      <datalist id="motivos-folga">{#each PRONTOS as m (m)}<option value={m}></option>{/each}</datalist>
      {#if tem}<p class="gente surge" role="status"><b>{plural(tem, `${pal.pessoa} está marcada`, `${pal.pessoas} estão marcadas`)} {dias > 1 ? 'nesses dias' : 'nesse dia'}.</b> {tem === 1 ? 'Fica' : 'Ficam'} em Hoje, em Espera por você, até alguém remarcar.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class={['bt todo', { tinta: !tem }]} disabled={indo}>{tem ? 'Fechar mesmo assim' : `Fechar ${dias > 1 ? `${dias} dias` : 'este dia'}`}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .gente {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
