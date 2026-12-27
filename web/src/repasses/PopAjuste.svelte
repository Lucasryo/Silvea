<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { nomeMes } from '../dinheiro/mes';
  import type { Mes, Repasse } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  /** Ajuste é à mão e fica escrito. */
  const { r, mes, aberto, de, onfecha, onmudou }: { r: Repasse; mes: Mes; aberto: boolean; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const id = uuid7();
  let lado = $state<'soma' | 'tira'>('soma');
  let valor = $state<Centavos | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  const pode = $derived(aberto && sessao.pode('EditarFinanceiro'));
  const v = $derived((valor ?? 0) * (lado === 'soma' ? 1 : -1));
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!v || motivo.trim().length < 5 || indo) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', '/repasses/ajustes', { id, profissional_id: r.profissional.id, mes, valor: v, motivo: motivo.trim() }, { repete: true });
      fecha();
      onmudou();
      avisos.mostra(`${r.profissional.curto}: ajuste de ${comSinal(v)} guardado`);
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'mes_fechado')) onmudou();
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="soma" titulo="Ajuste de {r.profissional.curto}" sub={aberto ? `No repasse de ${nomeMes(mes)}` : `${nomeMes(mes)} já fechou`} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    {#if r.ajustes.length}<ul>{#each r.ajustes as a (a.id)}<li class="linha larga"><span><b>{a.motivo}</b><small>{[a.por, diaCurto(partes(a.em, sessao.fuso).dia)].filter(Boolean).join(', ')}</small></span><b class="v">{comSinal(a.valor)}</b></li>{/each}</ul>
    {:else if !pode}<p class="apoio">Ninguém mexeu neste repasse.</p>{/if}
    {#if pode}
      <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
        <Segmento nome="Somar ou descontar" cheio opcoes={[{ v: 'soma', t: 'Somar' }, { v: 'tira', t: 'Descontar' }]} valor={lado} onmuda={(x) => (lado = x)} />
        <CampoReais rotulo="Quanto" {valor} foco onmuda={(x) => (valor = x)} />
        <label class="campo"><span>Por quê</span><input class="entrada" maxlength="300" placeholder="Cobriu um plantão" bind:value={motivo} /></label>
        <p class="previa" aria-live="polite">Prévia: {r.a_receber < 0 ? 'fica devendo' : 'a receber'} de <b>{reais(r.a_receber)}</b> para <b>{reais(r.a_receber + v)}</b></p>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if !v || motivo.trim().length < 5}<p class="miudo" role="status">{!v ? 'Escreva um valor maior que zero.' : 'Conte o motivo com um pouco mais de detalhe.'}</p>{/if}
        <button class="bt tinta todo" disabled={!v || motivo.trim().length < 5 || indo}>Guardar o ajuste</button>
        <p class="miudo">A pessoa vê o ajuste, o motivo e o seu nome.</p>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 10px;
    margin-bottom: 18px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .v {
    white-space: nowrap;
  }
  .previa {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
</style>
