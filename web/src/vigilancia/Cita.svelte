<script lang="ts">
  import { diaCheio } from '../nucleo/tempo';
  import type { Norma } from './dados';
  /** De onde vem a regra, e o dia em que alguém abriu o texto e viu que ela valia. */
  const { norma, onde = '' }: { norma: Norma; onde?: string } = $props();
</script>

<span class="miudo"><a href={norma.endereco} target="_blank" rel="noopener noreferrer">{norma.nome}</a>{onde ? `, ${onde[0]!.toLowerCase()}${onde.slice(1)}` : ''}. Conferida em {diaCheio(norma.conferida_em)}.</span>

<style>
  a {
    padding-block: 8px;
    color: var(--tinta-2);
    font-weight: 550;
    text-decoration: underline;
    text-decoration-color: var(--linha-forte);
    text-underline-offset: 3px;
  }
  a:hover {
    text-decoration-color: var(--cor);
  }
</style>
