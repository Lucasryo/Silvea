<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { tudo } from '../dinheiro/fonte.svelte';
  import OutroDia from '../dinheiro/OutroDia.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import type { Convenio, Forma, Lancamento } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { divide, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { LancaPedido } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, diaFalado, somaDias } from '../nucleo/tempo';
  import type { Centavos, Dia } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { CATEGORIAS, datas, FORMAS } from './rio';
  /** Lançar é prever: nada conta como dinheiro até alguém confirmar. */
  const { de, dia, onfecha, onmudou, inicial }: { de: Origem; dia: Dia; onfecha: () => void; onmudou: (l: Lancamento) => void; inicial?: LancaPedido | undefined } = $props();
  // svelte-ignore state_referenced_locally
  const ja = inicial;
  const id = uuid7();
  let tipo = $state<'entrada' | 'saida'>(ja?.tipo ?? 'saida');
  let descricao = $state(ja?.descricao ?? '');
  let valor = $state<Centavos | null>(ja?.valor ?? null);
  // svelte-ignore state_referenced_locally
  let vence = $state<Dia>(ja?.vence ?? (dia < sessao.hoje ? sessao.hoje : dia));
  let parcelas = $state(ja?.parcelas ?? 1);
  /** Parcelada divide o valor. Todo mês repete o mesmo: aluguel, luz, sistema. */
  let vezes = $state<'uma' | 'parcelas' | 'mes'>(ja?.mensal ? 'mes' : (ja?.parcelas ?? 1) > 1 ? 'parcelas' : 'uma');
  const mensal = $derived(vezes === 'mes');
  function muda(v: 'uma' | 'parcelas' | 'mes'): void {
    vezes = v;
    parcelas = v === 'uma' ? 1 : v === 'mes' ? 12 : 2;
  }
  let categoria = $state<string>(ja?.categoria ?? 'outros');
  let forma = $state<Forma | null>(ja?.forma ?? null);
  let paciente = $state.raw<{ id: string; nome: string } | null>(ja?.paciente ?? null);
  /** Já saiu ou já entrou: é o que a pessoa viu acontecer, e entra confirmado sem abrir outra janela. */
  let pago = $state(false);
  let pagoEm = $state<Dia>(sessao.hoje);
  let convenio = $state<string | null>(null);
  let convenios = $state.raw<Convenio[]>([]);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => void tudo<Convenio>('/convenios').then((r) => (convenios = r.itens.filter((c) => c.ativo)), () => {}));
  const total = $derived(mensal && !pago ? (valor ?? 0) * parcelas : (valor ?? 0));
  const cada = $derived(divide(total, parcelas));
  const quando = $derived(datas(vence, parcelas));
  const falta = $derived(!valor ? 'Escreva um valor maior que zero.' : descricao.trim().length < 2 ? 'Diga o que é.' : pago && !forma ? `Diga como ${tipo === 'saida' ? 'saiu' : 'entrou'}.` : '');
  const vale = $derived(!falta && !indo);
  async function lanca(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      const r = await pede<{ itens: Lancamento[] }>('POST', '/caixa', { id, tipo, descricao: descricao.trim(), categoria, valor: total, ...(pago ? { vence_em: pagoEm, pago } : { vence_em: vence, parcelas }), ...(forma && { forma }), ...(paciente && { paciente_id: paciente.id }), ...(tipo === 'entrada' && convenio && { convenio_id: convenio }) }, { repete: true });
      fecha();
      onmudou(r.itens[0]!);
      const l = r.itens[0]!;
      avisos.mostra(pago ? `${l.descricao}: ${reais(l.valor)} ${tipo === 'saida' ? 'saíram' : 'entraram'} no caixa de ${diaFalado(pagoEm, sessao.hoje)}` : r.itens.length > 1 ? `${r.itens.length} ${mensal ? 'meses previstos, o primeiro' : 'parcelas previstas, a primeira'} em ${diaCurto(r.itens[0]!.vence_em)}` : `Previsto para ${diaCurto(r.itens[0]!.vence_em)}`);
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="recebe" titulo="Lançar no caixa" sub={pago ? 'O que já aconteceu entra confirmado.' : 'Entra como previsto. Conta quando alguém confirmar.'} tipo="centro" {de} largura={480} {onfecha}>
  {#snippet children(fecha)}
    <form id="lancar" class="pilha" onsubmit={(e) => lanca(e, fecha)}>
      <Segmento nome="Entra ou sai" cheio opcoes={[{ v: 'saida', t: 'Vai sair' }, { v: 'entrada', t: 'Vai entrar' }]} valor={tipo} onmuda={(v) => { tipo = v; categoria = v === 'entrada' ? 'atendimentos' : 'outros'; }} />
      <div data-mao><CampoReais rotulo={mensal && !pago ? 'Valor de cada mês' : 'Valor total'} valor={valor} foco onmuda={(v) => (valor = v)} /></div>
      <label class="campo"><span>O que é</span><input class="entrada" data-mao maxlength="160" placeholder={tipo === 'saida' ? 'Conta de luz' : 'Consulta, sala alugada'} bind:value={descricao} /></label>
      <div data-mao><Chips nome="Tipo" opcoes={CATEGORIAS[tipo]} valor={categoria} onmuda={(c) => (categoria = c)} /></div>
      <label class="marca"><input type="checkbox" bind:checked={pago} />{tipo === 'saida' ? 'Já foi paga' : 'O dinheiro já entrou'}</label>
      {#if pago}<div data-mao><OutroDia dia={pagoEm} entra={tipo === 'entrada'} onmuda={(d) => (pagoEm = d)} /></div>{/if}
      {#if !pago}
        <div data-mao><Quando nome={mensal ? 'O primeiro vence em' : parcelas > 1 ? 'Primeira em' : 'Vence em'} opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: somaDias(sessao.hoje, 7), t: 'Em uma semana' }, { v: somaDias(sessao.hoje, 30), t: 'Em 30 dias' }]} valor={vence} onmuda={(d) => d && (vence = d)} /></div>
        <div data-mao><Chips nome="Quantas vezes" opcoes={[{ v: 'uma', t: 'Uma vez' }, { v: 'parcelas', t: 'Parcelada' }, { v: 'mes', t: 'Todo mês' }]} valor={vezes} onmuda={(v) => muda(v as typeof vezes)} /></div>
        {#if vezes !== 'uma'}<div class="campo sobe"><span>{mensal ? 'Por quantos meses' : 'Parcelas'}</span><Passo nome={mensal ? 'Meses' : 'Parcelas'} texto={mensal ? `${parcelas} meses` : `${parcelas} vezes`} menos={parcelas > 2} mais={parcelas < 24} onmenos={() => parcelas--} onmais={() => parcelas++} /></div>{/if}
      {/if}
      {#if mensal && valor && !pago}<p class="apoio sobe">{reais(valor)} por mês, de {diaCurto(quando[0]!)} a {diaCurto(quando.at(-1)!)}. Se um mês vier com outro valor, mude na hora de confirmar.</p>
      {:else if parcelas > 1 && valor && !pago}
        <ol class="sobe" aria-label="Prévia das parcelas">{#each quando as d, i (d)}<li><small>{diaCurto(d)}</small><b>{reais(cada[i]!)}</b></li>{/each}</ol>
      {/if}
      <Chips nome={tipo === 'entrada' ? (pago ? 'Como entrou' : 'Como deve entrar') : pago ? 'Como saiu' : 'Como deve sair'} opcoes={tipo === 'entrada' ? FORMAS : FORMAS.filter((f) => f.v !== 'convenio')} valor={forma} onmuda={(f) => (forma = f)} />
      {#if tipo === 'entrada'}
        {#key paciente?.id}<AchaPaciente rotulo="De quem (se for de {pal.dono})" escolhido={paciente} onescolhe={(p) => (paciente = p && { id: p.id, nome: p.nome_social ?? p.nome })} />{/key}
        {#if forma === 'convenio' && convenios.length}<Chips nome="Convênio" opcoes={convenios.map((c) => ({ v: c.id, t: c.nome }))} valor={convenio} onmuda={(c) => (convenio = c)} />{/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </form>
  {/snippet}
  {#snippet pe()}{#if falta}<p class="miudo" role="status">{falta}</p>{/if}<button class="bt tinta todo" data-mao-fim form="lancar" disabled={!vale}>{pago ? `Lançar ${valor ? `${reais(valor)} ` : ''}como ${tipo === 'saida' ? 'pago' : 'recebido'}` : valor ? `Prever ${reais(valor)}${mensal ? ' por mês' : ''}` : 'Prever'}</button>{/snippet}
</Pop>

<style>
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
    font-weight: 550;
    cursor: pointer;
  }
  ol {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
    gap: 8px;
  }
  li {
    display: grid;
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--suave);
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  b {
    font-size: 13.5px;
    font-weight: 600;
  }
</style>
