<script lang="ts">
  /** Em que passo do fluxo a pessoa está. Passo feito é tocável para voltar. */
  const { passos, vez, onvai }: { passos: string[]; vez: number; onvai: (i: number) => void } = $props();
</script>

<ol aria-label="Passo {vez + 1} de {passos.length}">
  {#each passos as p, i (p)}<li class={{ foi: i < vez, aqui: i === vez }} aria-current={i === vez ? 'step' : undefined}><button type="button" class="dedo" disabled={i >= vez} onclick={() => onvai(i)}><span>{p}</span></button></li>{/each}
</ol>

<style>
  ol {
    display: flex;
    gap: 6px;
  }
  li {
    flex: 1;
  }
  button {
    width: 100%;
    padding: 0 0 4px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 550;
  }
  button::before {
    content: '';
    display: block;
    height: 3px;
    margin-bottom: 7px;
    border-radius: 3px;
    background: linear-gradient(var(--cor), var(--cor)) no-repeat left / 0 100% var(--linha);
    transition: background-size 320ms var(--curva);
  }
  .foi button::before,
  .aqui button::before {
    background-size: 100% 100%;
  }
  .aqui button {
    color: var(--tinta);
  }
  .foi button {
    color: var(--tinta);
  }
</style>
