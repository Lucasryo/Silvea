<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { plural } from '../nucleo/texto';
  /** Levar os números para fora: planilha, texto separado ou papel. */
  interface Props { linhas: number; filtrado: boolean; arquivo: (formato: string) => string; de: Origem; onimprime: () => void; onfecha: () => void }
  const { linhas, filtrado, arquivo, de, onimprime, onfecha }: Props = $props();
</script>

<Pop titulo="Levar este relatório" sub={plural(linhas, 'linha', 'linhas')} largura={340} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="lista">
      <button onclick={() => { fecha(); setTimeout(onimprime, 200); }}><Icone nome="papel" t={18} /><span class="cresce"><b>Papel ou PDF</b><small>{filtrado ? 'Só o que o filtro deixou na tela' : 'Folha com a marca, a soma e o número da página'}</small></span></button>
      <a href={arquivo('xlsx')} download onclick={() => fecha()}><Icone nome="lista" t={18} /><span class="cresce"><b>Planilha</b><small>Excel, com soma e formato de cada coluna</small></span></a>
      <a href={arquivo('csv')} download onclick={() => fecha()}><Icone nome="baixa" t={18} /><span class="cresce"><b>CSV</b><small>Para outro sistema ler</small></span></a>
    </div>
    <p class="miudo">{filtrado ? 'A planilha leva todas as linhas do período, sem o filtro desta tela. ' : ''}Lista com nome de paciente fica no histórico: quem levou, qual e quando.</p>
  {/snippet}
</Pop>

<style>
  .lista {
    display: grid;
    gap: 2px;
    margin: 0 -10px 12px;
  }
  .lista > * {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 6px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  .lista > :hover {
    background: var(--nevoa);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
