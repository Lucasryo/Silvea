<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import type { Lancamento } from '../dinheiro/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { dizAcerto } from './mes';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  /** Cancelar não apaga: fica riscado, com o motivo e quem fez. Se o dinheiro já contava, pede PIN. */
  const { l, de, onfecha, onmudou }: { l: Lancamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const conta = $derived(l.situacao === 'confirmado');
  /** Conta que se repete ou parcelada: dá para parar daqui em diante, num passo só. */
  const vem = $derived(!conta && l.tipo === 'saida' && l.parcela && l.parcelas && !l.orcamento_id ? l.parcelas - l.parcela : 0);
  let quais = $state<'esta' | 'seguintes'>('esta');
  const MOTIVOS = $derived([...(!conta && l.tipo === 'saida' ? ['Não vamos mais ter'] : []), 'Lançado errado', 'Valor errado', 'Outro']);
  let motivo = $state<string | null>(null);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const dito = $derived([motivo && motivo !== 'Outro' ? motivo : '', texto.trim()].filter(Boolean).join(': '));
  const falta = $derived(!motivo ? 'Escolha o motivo.' : dito.length < 5 ? 'Conte o motivo com um pouco mais de detalhe.' : '');
  const vale = $derived(!falta && dito.length <= 200 && !indo);
  async function cancela(fecha: () => void, pin?: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<Lancamento>('POST', `/caixa/${l.id}/cancelar`, { versao: l.versao, motivo: dito, ...(pin && { pin }), ...(vem && quais === 'seguintes' && { seguintes: true }) }, { repete: !pin });
      fecha();
      onmudou();
      if (r.acerto) return void avisos.mostra(dizAcerto(l.descricao, r.acerto.dia, reais(r.acerto.valor)));
      avisos.mostra(vem && quais === 'seguintes' ? `${l.descricao}: esta e as próximas saíram da previsão` : `${l.descricao}: cancelado. Fica na lista, riscado, com o motivo`);
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) onmudou();
      if (pin) throw e;
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<Pop titulo="Cancelar {reais(l.valor)}?" sub="{l.descricao}. {conta ? `Este dinheiro já ${l.tipo === 'entrada' ? 'entrou' : 'saiu'} na conta do mês.` : 'Ainda não contava como dinheiro.'}" tipo="centro" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if vem}<Chips nome="Quais" opcoes={[{ v: 'esta', t: 'Só esta' }, { v: 'seguintes', t: vem === 1 ? 'Esta e a próxima' : `Esta e as próximas ${vem}` }]} valor={quais} onmuda={(v) => (quais = v as typeof quais)} />{/if}
      <Chips nome="Por quê?" opcoes={MOTIVOS.map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(m) => (motivo = m)} />
      <label class="campo"><span>{motivo === 'Outro' ? 'Conte o motivo' : 'Algo mais?'}</span><input class="entrada" maxlength="170" bind:value={texto} /></label>
      {#if conta && l.tipo === 'entrada'}<p class="aviso">{#if sessao.tem('repasses')}Se um repasse já contava com este valor, ele volta a esperar. Em mês fechado, vira um ajuste no próximo.{' '}{/if}Se o dinheiro voltou para a pessoa, use Devolver.</p>{/if}
      {#if falta}<p class="miudo" role="status">{falta}</p>{/if}
      {#if conta}<Pin acao="Cancelar com meu PIN" pronto={vale || indo} onassina={(p) => cancela(fecha, p)} />
      {:else}{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt cresce" data-foco onclick={fecha}>Deixar como está</button><button class="bt tinta cresce" disabled={!vale} onclick={() => cancela(fecha)}>Cancelar lançamento</button></div>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .aviso {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
</style>
