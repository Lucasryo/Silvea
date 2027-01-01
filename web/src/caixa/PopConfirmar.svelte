<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import OutroDia from '../dinheiro/OutroDia.svelte';
  import { qualParcela, type Forma, type Lancamento } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Centavos, Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Caiu } from '../pix/chave';
  import Codigo from '../pix/Codigo.svelte';
  import Credito from '../pix/Credito.svelte';
  import Recebido from '../recibos/Recebido.svelte';
  import { FORMAS, temTaxa } from './rio';
  import Taxa from './Taxa.svelte';

  /** Quem confirma é uma pessoa que viu o dinheiro. No Pix, com o banco ligado, a janela se fecha sozinha quando cai. */
  const { l, de, onfecha, onmudou }: { l: Lancamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  // svelte-ignore state_referenced_locally
  let forma = $state<Forma | null>(l.forma ?? (l.convenio ? 'convenio' : null));
  let taxa = $state<Centavos | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let semChave = $state(false);
  let entrou = $state(false);
  /** A conta de agora: a que abriu, ou o que falta dela depois de um Pix menor. */
  // svelte-ignore state_referenced_locally
  let k = $state.raw<{ id: string; versao: number; valor: Centavos }>(l);
  let saldo = $state<Centavos>(0);
  let sobrou = $state<Centavos>(0);
  let ficou = $state<Centavos>(0);
  let doCredito = $state(false);
  /** O dia em que o dinheiro entrou ou saiu. */
  let dia = $state<Dia>(sessao.hoje);
  // svelte-ignore state_referenced_locally
  if (l.tipo === 'entrada' && l.paciente && !l.convenio) void le<Caiu>(`/caixa/${l.id}/caiu`).then((x) => (saldo = x.saldo), () => {});
  async function usaCredito(): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<{ lancamento: Lancamento; falta: Lancamento | null; credito: Centavos }>('POST', `/caixa/${k.id}/credito`, { versao: k.versao }, { repete: true });
      saldo = r.credito;
      if (r.falta) k = r.falta;
      else {
        k = r.lancamento;
        dia = r.lancamento.dia;
        doCredito = entrou = true;
      }
      onmudou();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) onmudou();
    } finally {
      indo = false;
    }
  }
  /** Quem paga pode entregar outro valor: menos deixa o resto aberto, mais vira crédito da pessoa. Só na conta de paciente. */
  const reparte = $derived(entra && Boolean(l.paciente) && !l.convenio);
  /** A conta da clínica quase nunca vem no valor previsto: ela passa a valer o que saiu. */
  const acerta = $derived(!entra && !l.paciente && !['repasses', 'devolucoes'].includes(l.categoria));
  let quanto = $state<Centavos | null | undefined>(undefined);
  const valor = $derived(reparte || acerta ? (quanto === undefined ? k.valor : (quanto ?? 0)) : k.valor);
  const dif = $derived(valor - k.valor);
  const cobra = $derived(entra && temTaxa(forma));
  /** O que entrou de taxa, dito aqui ou posto pelo servidor. */
  let tira = $state<Centavos>(0);
  const falta = $derived(!valor ? `Escreva quanto ${entra ? 'entrou' : 'saiu'}.` : !forma ? (entra ? 'Diga como entrou.' : 'Diga como saiu.') : cobra && taxa !== null && taxa > valor ? 'A taxa passou do valor.' : '');
  const vale = $derived(!falta && !indo);
  async function confirma(fecha: () => void): Promise<void> {
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      const r = await pede<Lancamento & { falta: { valor: Centavos } | null; credito: Centavos }>('POST', `/caixa/${k.id}/confirmar`, { versao: k.versao, forma, ...(cobra && taxa !== null && { taxa }), ...(dif && { valor }), ...(dia !== sessao.hoje && { dia }) }, { repete: true });
      tira = r.taxa;
      if (dif > 0) sobrou = dif;
      if (dif < 0) [ficou, k] = [-dif, { ...r }];
      onmudou();
      // O que o convênio paga não leva recibo para o paciente.
      if (entra && forma !== 'convenio') return void (entrou = true);
      fecha();
      avisos.mostra(`${l.descricao}: ${entra ? 'recebimento' : 'pagamento'} confirmado, ${reais(entra ? k.valor : valor)}`);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) onmudou();
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="recebe" titulo={doCredito ? 'Conta paga' : entrou ? 'Dinheiro no caixa' : entra ? 'O dinheiro entrou?' : 'O pagamento saiu?'} sub="{l.descricao}{l.paciente ? `, ${l.paciente.nome}` : ''}" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if entrou}<Recebido p={{ id: k.id, valor: k.valor, dia, paciente: l.paciente, credito: doCredito }} diz={[l.paciente?.nome ?? l.descricao, tira ? `${reais(k.valor - tira)} no caixa, ${reais(tira)} de taxa` : '', doCredito ? 'Nada entrou de novo no caixa' : '', ficou ? `Faltam ${reais(ficou)}, em aberto` : '', sobrou ? `Pagou ${reais(sobrou)} a mais, e ficou de crédito` : ''].filter(Boolean).join('. ')} {fecha} />
    {:else}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void confirma(fecha); }}>
      <p class="valor">{reais(k.valor)}<small>{k.id !== l.id ? `falta de ${reais(l.valor)}, ` : ''}{l.vence_em < sessao.hoje ? 'venceu' : 'vence'} em {diaCheio(l.vence_em)}{qualParcela(l) ? `, ${qualParcela(l)}` : ''}</small></p>
      {#if saldo}<Credito credito={saldo} valor={k.valor} {indo} onusa={usaCredito} />{/if}
      <Chips nome={entra ? 'Como entrou' : 'Como saiu'} opcoes={entra ? FORMAS : FORMAS.filter((f) => f.v !== 'convenio')} valor={forma} onmuda={(f) => { forma = f; taxa = null; }} />
      {#if acerta}
        <CampoReais rotulo="Quanto saiu" valor={quanto === undefined ? k.valor : quanto} onmuda={(v) => (quanto = v === k.valor ? undefined : v)} />
        {#if valor && dif}<p class="apoio" role="status">Estava previsto {reais(k.valor)}. Só esta conta muda.</p>{/if}
      {/if}
      {#if reparte}
        <CampoReais rotulo="Quanto entrou" valor={quanto === undefined ? k.valor : quanto} onmuda={(v) => (quanto = v === k.valor ? undefined : v)} />
        {#if valor && dif}<p class="apoio" role="status">{#if dif < 0}Faltam <b>{reais(-dif)}</b>, e a conta continua aberta.{:else}Sobram <b>{reais(dif)}</b>, de crédito para {l.paciente?.nome}.{/if}</p>{/if}
      {/if}
      {#if cobra && valor}{#key forma}<Taxa forma={forma!} {valor} {taxa} onmuda={(v) => (taxa = v)} />{/key}{/if}
      {#if entra && forma === 'pix' && !dif}
        {#if semChave}<p class="miudo sobe">Com a chave Pix da clínica cadastrada, o QR aparece aqui.{#if sessao.pode('ConfigurarFaturamento')} <a href="/clinica?em=chave-pix">Cadastrar a chave</a>{/if}</p>
        {:else}<Codigo id={k.id} onsem={() => (semChave = true)} onfalta={(f) => { k = f; onmudou(); }} onpago={(_, foi) => { if (indo || entrou) return; sobrou = foi?.credito ?? 0; dia = sessao.hoje; entrou = true; onmudou(); }} />{/if}
      {/if}
      <OutroDia {dia} {entra} onmuda={(d) => (dia = d)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{entra ? 'Vi o dinheiro, confirmar' : 'Paguei, confirmar'}</button>
      {#if falta && !indo}<p class="miudo" role="status">{falta}</p>{/if}
    </form>{/if}
  {/snippet}
</Pop>

<style>
  .valor {
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  small {
    display: block;
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
    color: var(--tinta-2);
  }
</style>
