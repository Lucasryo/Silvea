<script lang="ts">
  import { diaCheio, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { unidades } from '../receita/leitura';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Receita } from './tipos';

  /** Para lembrar em casa. Na farmácia vale a folha assinada, e a tela não finge outra coisa. */
  const { clinica, nome, r }: { clinica: Clinica; nome: string; r: Receita } = $props();
  $effect(() => tela.agua(0.16));
  const alta = (t: string): string => t.charAt(0).toUpperCase() + t.slice(1);
</script>

<div class="corpo">
  <div class="sobe"><h1>{nome}, como tomar.</h1><p class="diz">{plural(r.itens.length, 'remédio', 'remédios')}, por {quem(r.profissional.nome)}, em {diaCheio(partes(r.assinada_em, clinica.fuso).dia)}.</p></div>
  <ol>
    {#each r.itens as i, k (k)}
      <li class="sobe" style:--i={k + 1}>
        <b>{i.nome}</b>
        <p>{i.instrucao ? alta(i.instrucao) : 'Veja como tomar na folha assinada.'}</p>
        <span class="apoio">{[i.se_precisar ? 'Só se precisar' : i.continuo ? 'Uso contínuo' : i.dias ? `Por ${plural(i.dias, 'dia', 'dias')}` : '', i.quantidade ? `${i.quantidade} ${unidades(i.unidade, i.quantidade)} no total` : ''].filter(Boolean).join('. ')}</span>
      </li>
    {/each}
  </ol>
  <p class="aviso">Para comprar na farmácia, leve a folha com a assinatura à mão. Se algo fizer mal, pare e fale com a {clinica.nome}.</p>
  <button class="bt todo sem-papel" onclick={() => print()}><Icone nome="papel" />Imprimir ou guardar</button>
</div>

<style>
  ol {
    display: grid;
    gap: 12px;
    margin: 0 -8px;
  }
  li {
    padding: 18px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  li b {
    font-size: 1.12em;
    font-weight: 600;
  }
  li p {
    margin: 4px 0 6px;
    font-size: 1.12em;
  }
  .aviso {
    padding: 14px 18px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
</style>
