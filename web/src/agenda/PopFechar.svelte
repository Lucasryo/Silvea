<script lang="ts">
  import type { FecharPedido } from '../nucleo/pedidos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { instante } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import CampoHora from './CampoHora.svelte';
  import { agenda } from './estado.svelte';
  import Marcados from './Marcados.svelte';
  import { visao } from './visao.svelte';

  /** Fecha um pedaço do dia: reunião, manutenção, feriado. */
  const { dia: comeco, de, onfecha, inicial }: { dia: Dia; de: Origem; onfecha: () => void; inicial?: FecharPedido | undefined } = $props();
  // svelte-ignore state_referenced_locally
  let dia = $state(comeco);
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
    if (ruim || fim <= ini) return void (erro = 'Confira as horas: o fim vem depois do começo.');
    indo = true;
    const x = await agenda.fechaHorario({ id: desta, profissional_id: tipo === 'p' ? alvo! : null, sala_id: tipo === 's' ? alvo! : null, inicio: instante(dia, ini, sessao.fuso), fim: instante(dia, fim, sessao.fuso), motivo: motivo.trim(), ...(tem && { manter: true }) });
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
      <label class="campo"><span>Motivo</span><input class="entrada" data-mao data-foco maxlength="120" placeholder="Reunião da equipe" bind:value={motivo} /></label>
      <label class="campo"><span>De quem</span>
        <select class="entrada" data-mao bind:value={quem}><option value="">Clínica inteira</option>
          <optgroup label="Pessoa">{#each agenda.profissionais as p (p.id)}<option value="p:{p.id}">{p.nome}</option>{/each}</optgroup>
          <optgroup label="Sala">{#each agenda.salas as s (s.id)}<option value="s:{s.id}">{s.nome}</option>{/each}</optgroup>
        </select></label>
      <label class="campo"><span>Dia</span><input class="entrada" data-mao type="date" bind:value={() => dia, (v) => v && (dia = v)} /></label>
      <div class="dois" data-mao>
        <CampoHora nome="Das" min={ini} ate={1410} onmuda={(m) => { ini = m; if (fim <= m) fim = m + 15; erro = ''; }} onruim={(x) => (ruim = x)} />
        <CampoHora nome="Às" min={fim} de={ini + 5} onmuda={(m) => { fim = m; erro = ''; }} onruim={(x) => (ruim = x)} />
      </div>
      <button type="button" class="bt" aria-pressed={tudo} onclick={() => { ini = visao.regua.de; fim = visao.regua.ate; }}>O dia inteiro</button>
      <Marcados {dia} de={ini} ate={fim} prof={tipo === 'p' ? alvo! : null} sala={tipo === 's' ? alvo! : null} onconta={(n) => (tem = n)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button data-mao-fim class={['bt todo', { tinta: !tem }]} disabled={indo}>{tem ? 'Fechar mesmo assim' : 'Fechar horário'}</button>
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
