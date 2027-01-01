<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import OutroDia from '../dinheiro/OutroDia.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { parteDe, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { quem, type Feito } from './lista';
  import { formaDe, FORMAS, temTaxa } from './rio';
  import { combinadas, deUma, type Combinada } from './taxas';
  /** Vários de uma vez. A pessoa vê a soma e o que falta dizer antes de confirmar. */
  const { v, faz, de, onfecha, onpronto }: { v: Lancamento[]; faz: 'confirmar' | 'cancelar'; de: Origem; onfecha: () => void; onpronto: (v: Feito[]) => void } = $props();
  // svelte-ignore state_referenced_locally
  const itens = v;
  const soma = (t: Lancamento['tipo']): number => itens.filter((l) => l.tipo === t).reduce((s, l) => s + l.valor, 0);
  const [entra, sai] = [soma('entrada'), soma('saida')];
  const sabida = (l: Lancamento): Forma | null => l.forma ?? (l.convenio ? 'convenio' : null);
  const sem = itens.filter((l) => !sabida(l));
  let forma = $state<Forma | null>(null);
  let taxa = $state('0');
  /** Um dia para todos: o do extrato que a pessoa está olhando. */
  let dia = $state<Dia>(sessao.hoje);
  let todas = $state.raw<Combinada[]>([]);
  const formaCerta = (l: Lancamento): Forma | null => sabida(l) ?? forma;
  const cartao = $derived(itens.filter((l) => l.tipo === 'entrada' && temTaxa(formaCerta(l))));
  /** Só oferece a combinada quando ela existe para todos os cartões marcados. */
  const temCombinada = $derived(cartao.length > 0 && cartao.every((l) => deUma(todas, formaCerta(l))));
  const opcoes = $derived([...(temCombinada ? [{ v: 'combinada', t: 'A combinada' }] : []), { v: '0', t: 'Sem taxa' }, { v: '200', t: '2%' }, { v: '300', t: '3%' }, { v: '400', t: '4%' }]);
  let mexeu = false;
  $effect(() => {
    if (temCombinada && !mexeu) taxa = 'combinada';
    else if (!temCombinada && taxa === 'combinada') taxa = '0';
  });
  // svelte-ignore state_referenced_locally
  if (faz === 'confirmar') void combinadas().then((v) => (todas = v));
  const daVez = (f: Forma): number => (taxa === 'combinada' ? (deUma(todas, f)?.taxa ?? 0) : Number(taxa));
  const MOTIVOS = ['Lançado errado', 'Lançado duas vezes', 'Não vai acontecer', 'Outro'];
  let motivo = $state<string | null>(null);
  let texto = $state('');
  const dito = $derived([motivo && motivo !== 'Outro' ? motivo : '', texto.trim()].filter(Boolean).join(': '));
  const falta = $derived(faz === 'confirmar' ? (sem.length && !forma ? 'Diga como entrou o que ainda não tem forma.' : '') : !motivo ? 'Escolha o motivo.' : dito.length < 5 ? 'Conte o motivo com um pouco mais de detalhe.' : '');
  const vale = $derived(faz === 'confirmar' ? !sem.length || Boolean(forma) : dito.length >= 5);
  function pronto(fecha: () => void): void {
    if (!vale) return;
    onpronto(itens.map((l): Feito => {
      if (faz === 'cancelar') return { l, faz, motivo: dito };
      const f = formaCerta(l)!;
      return { l, faz, forma: f, taxa: l.tipo === 'entrada' && temTaxa(f) ? parteDe(l.valor, daVez(f)) : 0, dia };
    }));
    fecha();
  }
</script>

<Pop capa={faz === 'confirmar' ? 'recebe' : undefined} titulo={faz === 'confirmar' ? `Confirmar ${itens.length} de uma vez` : `Cancelar ${itens.length} previstos`} sub={faz === 'confirmar' ? 'Só confirme o que você viu no extrato ou no caixa.' : 'Ficam na lista, riscados, com o motivo.'} tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); pronto(fecha); }}>
      <ul class="rola">{#each itens as l (l.id)}<li><span class="cresce corta">{quem(l)}</span><small>{sabida(l) ? formaDe(sabida(l)) : faz === 'confirmar' ? (forma ? formaDe(forma) : 'sem forma') : ''}</small><b>{l.tipo === 'saida' ? '\u2212 ' : ''}{reais(l.valor)}</b></li>{/each}</ul>
      <p class="soma">{[entra && `${faz === 'confirmar' ? 'Entram' : 'Deixam de entrar'} ${reais(entra)}`, sai && `${faz === 'confirmar' ? 'saem' : 'deixam de sair'} ${reais(sai)}`].filter(Boolean).join(' e ').replace(/^s|^d/, (c) => c.toUpperCase())}</p>
      {#if faz === 'cancelar'}
        <Chips nome="Por quê?" opcoes={MOTIVOS.map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(m) => (motivo = m)} />
        <label class="campo"><span>{motivo === 'Outro' ? 'Conte o motivo' : 'Algo mais?'}</span><input class="entrada" maxlength="170" bind:value={texto} /></label>
      {:else}
        {#if sem.length}<Chips nome={sem.length === itens.length ? 'Como foi pago' : `Como foi pago, nos ${sem.length} sem forma`} opcoes={FORMAS.filter((f) => f.v !== 'convenio')} valor={forma} onmuda={(f) => (forma = f)} />{/if}
        {#if cartao.length}<div class="sobe"><Chips nome="Taxa em {plural(cartao.length, 'pagamento', 'pagamentos')} de cartão ou boleto" {opcoes} valor={taxa} onmuda={(t) => { mexeu = true; taxa = t; }} /><p class="miudo dica">Taxa diferente em cada um? Confirme esses separados.</p></div>{/if}
      {/if}
      {#if faz === 'confirmar'}<OutroDia {dia} entra={entra > 0} onmuda={(d) => (dia = d)} />{/if}
      {#if falta}<p class="miudo" role="status">{falta}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{faz === 'confirmar' ? `Confirmar ${itens.length}` : `Cancelar ${itens.length}`}</button>
      <p class="miudo">Você tem alguns segundos para desfazer o conjunto.</p>
    </form>
  {/snippet}
</Pop>

<style>
  ul {
    max-height: 204px;
    margin-inline: -18px;
    padding-inline: 18px;
    border-bottom: 1px solid var(--linha);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 34px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  b,
  .soma {
    font-weight: 600;
  }
  .dica {
    margin-top: 6px;
  }
</style>
