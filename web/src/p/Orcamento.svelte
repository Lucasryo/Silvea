<script lang="ts">
  import { recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { diaCheio } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { chama, insiste } from './porta';
  import Pagar from './Pagar.svelte';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Orcamento, Vontade } from './tipos';

  const { clinica, nome, o }: { clinica: Clinica; nome: string; o: Orcamento } = $props();
  // svelte-ignore state_referenced_locally
  let foi = $state<Vontade | null>(o.resposta?.resposta ?? null);
  // svelte-ignore state_referenced_locally
  let qual = $state<Vontade | null>(foi);
  // svelte-ignore state_referenced_locally
  let texto = $state(o.resposta?.texto ?? '');
  let muda = $state(false);
  let indo = $state(false);
  let erro = $state('');
  const pagar = $derived(o.total - o.desconto);
  const OPCOES: [Vontade, string][] = [['quero', 'Quero fazer'], ['pensando', 'Ainda estou pensando'], ['nao_quero', 'Agora não']];
  const DEPOIS: Record<Vontade, [string, string]> = {
    quero: ['Que bom.', 'fala com você para combinar o dia e o pagamento. Nada foi cobrado.'],
    pensando: ['Sem pressa.', 'sabe que você está pensando. Este endereço continua abrindo.'],
    nao_quero: ['Tudo bem.', 'já sabe. Se mudar de ideia, é só responder de novo.'],
  };
  $effect(() => tela.agua(foi && !muda ? 0.42 : 0.16));
  async function manda(): Promise<void> {
    if (!qual || indo) return;
    indo = true;
    erro = '';
    try {
      await insiste(() => chama('POST', '/orcamento/resposta', { resposta: qual, ...(texto.trim() && { texto: texto.trim() }) }), (e) => (tela.semRede = e));
      foi = qual;
      muda = false;
      scrollTo({ top: 0, behavior: 'smooth' });
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<div class="corpo">
  {#if foi && !muda && !o.a_pagar}<div class="sobe" role="status"><h1>{DEPOIS[foi][0]}</h1><p class="diz">A {clinica.nome} {DEPOIS[foi][1]}</p>{#if o.situacao === 'enviado'}<button class="bt link" onclick={() => (muda = true)}>Mudar minha resposta</button>{/if}</div>
  {:else if o.a_pagar}<div class="sobe"><h1>{nome}, está tudo combinado.</h1><p class="diz">{o.titulo}{o.profissional ? `, com ${quem(o.profissional)}` : ''}</p></div>
  {:else}<div class="sobe"><h1>{nome}, seu orçamento.</h1><p class="diz">{o.titulo}{o.profissional ? `, com ${quem(o.profissional)}` : ''}</p></div>{/if}
  {#if o.a_pagar}<Pagar a={o.a_pagar} clinica={clinica.nome} />{/if}
  <section class="conta sobe" style:--i={1}>
    <ul>
      {#each o.itens as i, k (k)}<li><span class="cresce"><b>{i.descricao}</b>{#if i.detalhe || i.quantidade > 1}<span class="apoio">{[i.detalhe, i.quantidade > 1 ? `${i.quantidade} de ${reais(i.preco)}` : ''].filter(Boolean).join(', ')}</span>{/if}</span><b>{reais(i.preco * i.quantidade)}</b></li>{/each}
      {#if o.desconto}<li><span class="cresce">Desconto</span><b>menos {reais(o.desconto)}</b></li>{/if}
    </ul>
    <p class="total"><span>Total</span><b>{reais(pagar)}</b></p>
    {#if o.parcelas > 1}<p class="apoio">Em até {o.parcelas} vezes de {reais(Math.ceil(pagar / o.parcelas))}</p>{/if}
    {#if o.valido_ate}<p class="apoio">Vale até {diaCheio(o.valido_ate)}</p>{/if}
  </section>
  {#if o.situacao === 'fechado'}<p class="apoio">{o.a_pagar ? 'Combinado com a clínica.' : 'Este orçamento já foi combinado com a clínica.'}</p>
  {:else if !foi || muda}
    <section class="sobe resp" style:--i={2} aria-labelledby="t-r">
      <h2 id="t-r">O que você prefere?</h2>
      <div class="resp" role="radiogroup" aria-labelledby="t-r">{#each OPCOES as [v, t] (v)}<button class="op" role="radio" aria-checked={qual === v} onclick={() => (qual = v)}>{t}{#if qual === v}<Icone nome="certo" />{/if}</button>{/each}</div>
      <label class="campo"><span>Quer dizer algo? Se quiser.</span><textarea class="entrada" rows="2" maxlength="500" bind:value={texto} placeholder="Uma dúvida, um dia melhor"></textarea></label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!qual || indo} onclick={manda}>{indo ? 'Enviando' : 'Responder'}</button>
      <p class="miudo">Responder não fecha nem cobra nada.</p>
    </section>
  {/if}
</div>

<style>
  .conta {
    padding: 8px 20px 18px;
    margin: 0 -8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  li {
    display: flex;
    gap: 16px;
    padding: 14px 0;
    border-bottom: 1px solid var(--linha);
  }
  li span span {
    display: block;
  }
  b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .total {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding-top: 14px;
  }
  .total b {
    font-size: 1.7em;
    letter-spacing: -0.03em;
  }
  .resp {
    display: grid;
    gap: 12px;
  }
  textarea {
    resize: vertical;
  }
</style>
