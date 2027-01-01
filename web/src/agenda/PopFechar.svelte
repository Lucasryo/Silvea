<script lang="ts">
  import { untrack } from 'svelte';
  import type { FecharPedido } from '../nucleo/pedidos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { instante, somaDias } from '../nucleo/tempo';
  import PorQue from '../dinheiro/PorQue.svelte';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import CampoHora from './CampoHora.svelte';
  import { agenda } from './estado.svelte';
  import Marcados from './Marcados.svelte';
  import { visao } from './visao.svelte';

  /** Fecha um pedaço do dia, ou vários dias seguidos: reunião, conserto, recesso. */
  const { dia: comeco, de, onfecha, inicial }: { dia: Dia; de: Origem; onfecha: () => void; inicial?: FecharPedido | undefined } = $props();
  // svelte-ignore state_referenced_locally
  let dia = $state(comeco);
  /** O último dia, quando são vários seguidos. Aí não há hora: fecha cada um inteiro. */
  let ultimo = $state<Dia | null>(null);
  const MAXIMO = 60;
  /** Férias e recesso não duram uma hora: a janela já pede o último dia. Quem já escolheu a hora fica com ela. */
  $effect(() => {
    if (/^(férias|recesso)$/i.test(motivo.trim())) untrack(() => !ultimo && !inicial && ini === 720 && fim === 780 && (ultimo = somaDias(dia, 1)));
  });
  // svelte-ignore state_referenced_locally
  let quem = $state(inicial ? inicial.quem : sessao.eu?.usuario.profissional_id ? `p:${sessao.eu.usuario.profissional_id}` : '');
  // svelte-ignore state_referenced_locally
  let ini = $state(inicial?.ini ?? 720);
  // svelte-ignore state_referenced_locally
  let fim = $state(inicial?.fim ?? 780);
  // svelte-ignore state_referenced_locally
  let motivo = $state(inicial?.motivo ?? '');
  let erro = $state('');
  /** Quantas pessoas estão no horário que vai fechar: a tela mostra antes, e o botão já diz que elas ficam. */
  let tem = $state(0);
  let indo = $state(false);
  let ruim = $state(false);
  /** Um por janela: tocar duas vezes fecha uma. */
  const desta = uuid7();
  const [tipo, alvo] = $derived(quem.split(':'));

  async function salva(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!motivo.trim()) return void (erro = 'Diga o motivo. Ele aparece na grade.');
    if (ultimo && (ultimo <= dia || ultimo > somaDias(dia, MAXIMO))) return void (erro = ultimo <= dia ? 'O último dia vem depois do primeiro.' : `Dá para fechar até ${MAXIMO} dias de uma vez.`);
    if (!ultimo && (ruim || fim <= ini)) return void (erro = 'Confira as horas: o fim vem depois do começo.');
    indo = true;
    const x = await agenda.fechaHorario({ id: desta, profissional_id: tipo === 'p' ? alvo! : null, sala_id: tipo === 's' ? alvo! : null, inicio: instante(dia, ultimo ? 0 : ini, sessao.fuso), fim: ultimo ? instante(somaDias(ultimo, 1), 0, sessao.fuso) : instante(dia, fim, sessao.fuso), motivo: motivo.trim(), ...(tem && { manter: true }) });
    indo = false;
    if (!x) return fecha();
    // Alguém marcou enquanto esta janela estava aberta: a lista se atualiza, e a pessoa decide de novo.
    if (x.codigo === 'tem_compromisso') void agenda.recarrega();
    erro = x.message;
  }
  const tudo = $derived(ini === visao.regua.de && fim === visao.regua.ate);
</script>

<Pop capa="fecha" titulo="Fechar um horário" sub="Ninguém marca enquanto estiver fechado." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => salva(e, fecha)}>
      <PorQue motivos={['Reunião', 'Almoço', 'Compromisso fora', 'Férias', 'Recesso']} bind:valor={motivo} maximo={120} />
      <label class="campo"><span>De quem</span>
        <select class="entrada" data-mao bind:value={quem}><option value="">Clínica inteira</option>
          <optgroup label="Pessoa">{#each agenda.profissionais as p (p.id)}<option value="p:{p.id}">{p.nome}</option>{/each}</optgroup>
          {#if agenda.temSala}<optgroup label="Sala">{#each agenda.salas as s (s.id)}<option value="s:{s.id}">{s.nome}</option>{/each}</optgroup>{/if}
        </select></label>
      <div class="dois">
        <label class="campo"><span>{ultimo ? 'Do dia' : 'Dia'}</span><input class="entrada" data-mao type="date" bind:value={() => dia, (v) => { if (!v) return; if (ultimo && ultimo <= v) ultimo = somaDias(v, 1); dia = v; erro = ''; }} /></label>
        {#if ultimo}<label class="campo sobe"><span>Até o dia, inclusive</span><input class="entrada" data-mao type="date" min={somaDias(dia, 1)} max={somaDias(dia, MAXIMO)} bind:value={() => ultimo ?? '', (v) => { if (v) ultimo = v; erro = ''; }} /></label>{/if}
      </div>
      {#if !ultimo}<div class="dois" data-mao>
        <CampoHora nome="Das" min={ini} ate={1410} onmuda={(m) => { ini = m; if (fim <= m) fim = m + 15; erro = ''; }} onruim={(x) => (ruim = x)} />
        <CampoHora nome="Às" min={fim} de={ini + 5} onmuda={(m) => { fim = m; erro = ''; }} onruim={(x) => (ruim = x)} />
      </div>
      <div class="dois">
        <button type="button" class="bt" aria-pressed={tudo} onclick={() => { ini = visao.regua.de; fim = visao.regua.ate; erro = ''; }}>O dia inteiro</button>
        <button type="button" class="bt" onclick={() => { ultimo = somaDias(dia, 1); erro = ''; }}>Vários dias</button>
      </div>
      {:else}<button type="button" class="bt" onclick={() => { ultimo = null; erro = ''; }}>É um dia só</button>{/if}
      <Marcados {dia} ultimo={ultimo && ultimo <= somaDias(dia, MAXIMO) ? ultimo : null} de={ultimo ? 0 : ini} ate={ultimo ? 1440 : fim} prof={tipo === 'p' ? alvo! : null} sala={tipo === 's' ? alvo! : null} onconta={(n) => (tem = n)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button data-mao-fim class={['bt todo', { tinta: !tem }]} disabled={indo}>{tem ? 'Fechar mesmo assim' : ultimo ? 'Fechar estes dias' : 'Fechar horário'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
</style>
