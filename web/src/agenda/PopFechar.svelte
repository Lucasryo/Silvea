<script lang="ts">
  import type { FecharPedido } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, instante } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';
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
  let tem = $state(false);

  async function salva(e: SubmitEvent, fecha: () => void, manter: boolean): Promise<void> {
    e.preventDefault();
    if (!motivo.trim()) return void (erro = 'Diga o motivo. Ele aparece na grade.');
    const [t, id] = quem.split(':');
    const x = await agenda.fechaHorario({ profissional_id: t === 'p' ? id! : null, sala_id: t === 's' ? id! : null, inicio: instante(dia, ini, sessao.fuso), fim: instante(dia, fim, sessao.fuso), motivo: motivo.trim(), ...(manter && { manter }) });
    if (!x) return fecha();
    erro = x.message;
    tem = x.codigo === 'tem_compromisso';
  }
  const tudo = $derived(ini === visao.regua.de && fim === visao.regua.ate);
</script>

<Pop capa="fecha" titulo="Fechar um horário" sub="Ninguém marca enquanto estiver fechado." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => salva(e, fecha, tem)}>
      <label class="campo"><span>Motivo</span><input class="entrada" data-mao data-foco maxlength="120" placeholder="Reunião da equipe" bind:value={motivo} /></label>
      <label class="campo"><span>De quem</span>
        <select class="entrada" data-mao bind:value={quem}><option value="">Clínica inteira</option>
          <optgroup label="Pessoa">{#each agenda.profissionais as p (p.id)}<option value="p:{p.id}">{p.nome}</option>{/each}</optgroup>
          <optgroup label="Sala">{#each agenda.salas as s (s.id)}<option value="s:{s.id}">{s.nome}</option>{/each}</optgroup>
        </select></label>
      <label class="campo"><span>Dia</span><input class="entrada" data-mao type="date" bind:value={() => dia, (v) => v && (dia = v)} /></label>
      <div class="dois" data-mao>
        <div class="campo"><span>Das</span><Passo nome="Começo" texto={hora(ini)} onmenos={() => (ini -= 15)} onmais={() => { ini += 15; if (fim <= ini) fim = ini + 15; }} menos={ini >= 15} mais={ini < 1410} /></div>
        <div class="campo"><span>Às</span><Passo nome="Fim" texto={hora(fim)} onmenos={() => (fim -= 15)} onmais={() => (fim += 15)} menos={fim > ini + 15} mais={fim < 1425} /></div>
      </div>
      <button type="button" class="bt" aria-pressed={tudo} onclick={() => { ini = visao.regua.de; fim = visao.regua.ate; }}>O dia inteiro</button>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button data-mao-fim class={['bt todo', { tinta: !tem }]}>{tem ? 'Fechar assim mesmo e manter quem está marcado' : 'Fechar horário'}</button>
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
