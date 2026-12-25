<script lang="ts">
  import { diaCheio, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import { comoTomar, unidades } from '../receita/leitura';
  import { MOMENTOS, momentos } from './marca';
  import Pdfs from './Pdfs.svelte';
  import { por } from './respostas';
  import { tela } from './tela.svelte';
  import type { Receita } from './tipos';

  /** Para lembrar em casa. Na farmácia vale a folha assinada, e a tela não finge outra coisa. */
  const { clinica, nome, r }: { clinica: Clinica; nome: string; r: Receita } = $props();
  $effect(() => tela.agua(0.16));
  /** O dia na ordem em que ele acontece. O que a frase não diz fica em "Ao longo do dia", com a frase inteira. */
  const dia = $derived(MOMENTOS.map((m, k) => ({ m, itens: r.itens.filter((i) => momentos(i).includes(k)) })).filter((x) => x.itens.length));
  const alta = (t: string): string => t.charAt(0).toUpperCase() + t.slice(1);
</script>

<div class="corpo">
  <div class="sobe"><h1>{nome}, como tomar.</h1><p class="diz">{plural(r.itens.length, 'remédio', 'remédios')}, {por(r.profissional.nome)}, em {diaCheio(partes(r.assinada_em, clinica.fuso).dia)}.</p></div>
  <ol>
    {#each dia as d, k (d.m)}
      <li class="sobe" style:--i={k + 1}>
        <h2>{d.m}</h2>
        {#each d.itens as i (i)}
          <div class="item">
            <b>{i.nome}</b>
            <p>{comoTomar(i) ? alta(comoTomar(i)) : 'Veja como tomar na folha assinada.'}</p>
            <span class="apoio">{[i.dose ? '' : i.continuo ? 'Uso contínuo' : i.dias ? `Por ${plural(i.dias, 'dia', 'dias')}` : '', i.quantidade ? `${i.quantidade} ${unidades(i.unidade, i.quantidade)} no total` : ''].filter(Boolean).join('. ')}</span>
          </div>
        {/each}
      </li>
    {/each}
  </ol>
  {#if r.pdfs?.length}<Pdfs pdfs={r.pdfs} principal />{/if}
  <p class="aviso">{r.pdfs?.length ? 'Na farmácia, mostre o PDF: a assinatura digital vale no arquivo, não na folha impressa.' + (r.no_papel ? ' Uma das folhas não está no PDF: leve também o papel assinado que a clínica entregou.' : '') : 'Para comprar na farmácia, leve a folha com a assinatura à mão.'} Se algo fizer mal, pare e fale com a {clinica.nome}.</p>
  <button class="bt todo sem-papel" onclick={() => print()}>{r.pdfs?.length ? 'Imprimir como tomar' : 'Imprimir ou guardar'}</button>
</div>

<style>
  ol {
    display: grid;
  }
  li {
    position: relative;
    padding: 0 0 22px 26px;
  }
  /* O fio do dia: uma parada em cada hora de tomar. */
  li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0.42em;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--cor);
  }
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    left: 5px;
    top: calc(0.42em + 16px);
    bottom: calc(4px - 0.42em);
    width: 2px;
    background: color-mix(in srgb, var(--cor) 28%, white);
  }
  h2 {
    color: var(--link);
  }
  .item {
    margin-top: 8px;
    padding: 14px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  .item b {
    font-size: 1.12em;
    font-weight: 600;
  }
  .item p {
    margin: 2px 0 4px;
    font-size: 1.12em;
  }
  .aviso {
    padding: 14px 18px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
</style>
