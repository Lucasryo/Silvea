<script lang="ts">
  import type { Teste } from './tipos';
  /** O teste contado passo a passo: onde passou, e onde falta. */
  const { t }: { t: Teste } = $props();
</script>

<div class={['provas', { mal: !t.certo }]} role="status"><p>{t.texto}</p><ol>{#each t.passos as p, i (p.nome)}<li class={['sobe', { mal: !p.certo }]} style:--i={i}><b>{p.nome}</b><span>{p.texto}</span></li>{/each}</ol></div>

<style>
  .provas {
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .provas > p {
    font-weight: 600;
  }
  .mal > p {
    color: var(--atencao);
  }
  ol {
    margin-top: 10px;
  }
  li {
    position: relative;
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr);
    gap: 10px;
    padding: 5px 0 5px 20px;
    color: var(--tinta-2);
  }
  li::before,
  li:not(:last-child)::after {
    position: absolute;
    content: '';
  }
  li::before {
    left: 1px;
    top: 11px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--feito, #45474b);
  }
  li:not(:last-child)::after {
    left: 5px;
    top: 20px;
    bottom: -11px;
    width: 1px;
    background: var(--linha-forte);
  }
  li.mal::before {
    background: var(--atencao);
  }
  li b {
    color: var(--tinta);
    font-weight: 500;
  }
</style>
