<script lang="ts">
  import { levaDe } from './tipos';
  /** O que sai e o que nunca sai, no lugar em que se decide. */
  const { id }: { id: string } = $props();
  const l = $derived(levaDe(id));
</script>

<dl><div><dt>Sai daqui</dt><dd>{l.sai}</dd></div><div><dt>Nunca sai</dt><dd>{l.nunca}</dd></div></dl>

<style>
  dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  div {
    padding: 11px 14px;
  }
  div + div {
    border-left: 1px solid var(--linha);
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.45;
  }
  @media (max-width: 480px) {
    dl {
      grid-template-columns: 1fr;
    }
    div + div {
      border: 0;
      border-top: 1px solid var(--linha);
    }
  }
</style>
