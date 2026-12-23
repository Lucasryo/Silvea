<script lang="ts">
  import { quando } from '../areas/cuidado/regra';
  import { diaCheio, partes } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import Pdfs from './Pdfs.svelte';
  import { por } from './respostas';
  import { tela } from './tela.svelte';
  import type { Receita } from './tipos';

  /** A prescrição da psicologia no celular: o que foi combinado, para reler em casa. */
  const { clinica, nome, r }: { clinica: Clinica; nome: string; r: Receita } = $props();
  $effect(() => tela.agua(0.16));
</script>

<div class="corpo">
  <div class="sobe"><h1>{nome}, o que vocês combinaram.</h1><p class="diz">Escrito {por(r.profissional.nome)}, em {diaCheio(partes(r.assinada_em, clinica.fuso).dia)}.</p></div>
  <ol>
    {#each r.itens as i, k (k)}<li class="sobe" style:--i={k + 1}><h2>{i.nome}</h2><p>{i.instrucao}</p>{#if quando(i)}<span class="apoio">{quando(i)}</span>{/if}</li>{/each}
  </ol>
  {#if r.pdfs?.length}<Pdfs pdfs={r.pdfs} principal />{/if}
  <p class="aviso">Se algo fizer mal ou ficar difícil, pare e fale com a {clinica.nome}. Em emergência, ligue 192. Para conversar a qualquer hora, o CVV atende no 188.</p>
  <button class="bt todo sem-papel" onclick={() => print()}>Imprimir ou guardar</button>
</div>

<style>
  ol {
    display: grid;
    gap: 12px;
  }
  li {
    padding: 16px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  li p {
    margin: 4px 0;
    white-space: pre-line;
  }
  .aviso {
    padding: 14px 18px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
</style>
