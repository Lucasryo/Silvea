<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { parteDe, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Codigo from '../pix/Codigo.svelte';
  import Recebido from '../recibos/Recebido.svelte';
  import { FORMAS, temTaxa } from './rio';

  /** Quem confirma é uma pessoa que viu o dinheiro. No Pix, com o banco ligado, a janela se fecha sozinha quando cai. */
  const { l, de, onfecha, onmudou }: { l: Lancamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  // svelte-ignore state_referenced_locally
  let forma = $state<Forma | null>(l.forma ?? (l.convenio ? 'convenio' : null));
  let taxa = $state<Centavos | null>(0);
  let erro = $state('');
  let indo = $state(false);
  let semChave = $state(false);
  let entrou = $state(false);
  const cobra = $derived(entra && temTaxa(forma));
  const tira = $derived(cobra ? (taxa ?? 0) : 0);
  const vale = $derived(Boolean(forma) && !indo && (!cobra || (taxa !== null && taxa <= l.valor)));
  async function confirma(fecha: () => void): Promise<void> {
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      await pede<Lancamento>('POST', `/caixa/${l.id}/confirmar`, { versao: l.versao, forma, ...(tira && { taxa: tira }) }, { repete: true });
      onmudou();
      // O que o convênio paga não leva recibo para o paciente.
      if (entra && forma !== 'convenio') return void (entrou = true);
      fecha();
      avisos.mostra(`${l.descricao}: ${entra ? 'recebimento' : 'pagamento'} confirmado, ${reais(l.valor)}`);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) onmudou();
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="recebe" titulo={entrou ? 'Dinheiro no caixa' : entra ? 'O dinheiro entrou?' : 'O pagamento saiu?'} sub="{l.descricao}{l.paciente ? `, ${l.paciente.nome}` : ''}" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if entrou}<Recebido p={{ id: l.id, valor: l.valor, dia: sessao.hoje, paciente: l.paciente }} diz={[l.paciente?.nome ?? l.descricao, tira ? `${reais(l.valor - tira)} no caixa, ${reais(tira)} de taxa` : ''].filter(Boolean).join('. ')} {fecha} />
    {:else}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void confirma(fecha); }}>
      <p class="valor">{reais(l.valor)}<small>{l.vence_em < sessao.hoje ? 'venceu' : 'vence'} em {diaCheio(l.vence_em)}{l.parcelas && l.parcelas > 1 ? `, parcela ${l.parcela} de ${l.parcelas}` : ''}</small></p>
      <Chips nome={entra ? 'Como entrou' : 'Como saiu'} opcoes={entra ? FORMAS : FORMAS.filter((f) => f.v !== 'convenio')} valor={forma} onmuda={(f) => (forma = f)} />
      {#if cobra}
        <div class="taxa sobe">
          <CampoReais rotulo="Taxa cobrada" valor={taxa} onmuda={(v) => (taxa = v)} apoio="Está no extrato da maquininha. Sem taxa, deixe 0." />
          <div class="linha atalhos">{#each [200, 300, 400] as p (p)}<button type="button" class="bt" onclick={() => (taxa = parteDe(l.valor, p))}>{p / 100}%</button>{/each}</div>
        </div>
        {#if taxa}<p class="apoio">Prévia: {taxa > l.valor ? 'a taxa passou do valor' : `ficam ${reais(l.valor - taxa)} para a clínica`}.</p>{/if}
      {/if}
      {#if entra && forma === 'pix'}
        {#if semChave}<p class="miudo sobe">Com a chave Pix da clínica cadastrada, o QR aparece aqui.{#if sessao.pode('ConfigurarFaturamento')} <a href="/clinica?em=chave-pix">Cadastrar a chave</a>{/if}</p>
        {:else}<Codigo id={l.id} onsem={() => (semChave = true)} onpago={() => { if (indo || entrou) return; entrou = true; onmudou(); }} />{/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{entra ? 'Vi o dinheiro, confirmar' : 'Paguei, confirmar'}</button>
      <p class="miudo">Conta no caixa de hoje.</p>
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
  .taxa {
    display: grid;
    gap: 8px;
  }
  .atalhos .bt {
    flex: 1;
    padding: 8px;
  }
</style>
