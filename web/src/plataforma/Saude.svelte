<script lang="ts">
  import type { Saude } from './dados';
  /** Um ponto e o motivo por escrito: a cor nunca fala sozinha. */
  const { s }: { s: Saude } = $props();
</script>

<span class="saude {s.nivel}" title={s.t}><i></i><span class="corta">{s.t}</span></span>

<style>
  .saude {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
    min-width: 0;
  }
  i {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--feito);
  }
  .olhar i {
    background: transparent;
    box-shadow: inset 0 0 0 2.5px var(--atencao);
  }
  .mal {
    color: var(--critico);
    font-weight: 550;
  }
  .mal i {
    border-radius: 2px;
    background: var(--critico);
  }
  .fora {
    color: var(--tinta-2);
  }
  .fora i {
    height: 2px;
    background: var(--tinta-3);
  }
</style>
