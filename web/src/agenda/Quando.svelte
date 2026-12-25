<script lang="ts">
  import { SEMANA } from '../nucleo/tempo';
  import type { Periodo } from '../nucleo/tipos';
  import type { Quando } from './estado.svelte';

  /** Quando a pessoa da espera pode vir, em toques: dias, parte do dia e o aviso de que ela precisa. */
  let { v = $bindable() }: { v: Quando } = $props();
  const AVISOS = [{ v: 0, t: 'Vem na hora' }, { v: 60, t: '1 hora' }, { v: 120, t: '2 horas' }, { v: 240, t: '4 horas' }, { v: 1440, t: '1 dia' }, { v: 2880, t: '2 dias' }];
  const PARTES: { v: Periodo; t: string }[] = [{ v: 'manha', t: 'Manhã' }, { v: 'tarde', t: 'Tarde' }, { v: 'noite', t: 'Noite' }];
  const alterna = <T,>(l: T[] | null | undefined, x: T): T[] | null => {
    const n = l?.includes(x) ? l.filter((y) => y !== x) : [...(l ?? []), x];
    return n.length ? n : null;
  };
</script>

<fieldset>
  <legend class="rotulo">Dias em que pode <small>sem escolher, qualquer um</small></legend>
  <div class="semana">{#each [1, 2, 3, 4, 5, 6, 0] as d (d)}<button type="button" class="pilula" aria-label={SEMANA[d]} aria-pressed={v.dias?.includes(d) ?? false} onclick={() => (v = { ...v, dias: alterna(v.dias, d) })}>{SEMANA[d]!.slice(0, 3)}</button>{/each}</div>
</fieldset>
<fieldset>
  <legend class="rotulo">Parte do dia</legend>
  <div class="tres">{#each PARTES as p (p.v)}<button type="button" class="pilula" aria-pressed={v.periodos?.includes(p.v) ?? false} onclick={() => (v = { ...v, periodos: alterna(v.periodos, p.v) })}>{p.t}</button>{/each}</div>
</fieldset>
<label class="campo"><span>De quanto aviso precisa</span><select class="entrada" value={v.aviso_min ?? ''} onchange={(e) => (v = { ...v, aviso_min: e.currentTarget.value === '' ? null : Number(e.currentTarget.value) })}><option value="">Não perguntei</option>{#each AVISOS as a (a.v)}<option value={a.v}>{a.t}</option>{/each}</select></label>
<label class="campo"><span>Outra coisa que a pessoa disse</span><input class="entrada" maxlength="200" placeholder="Só se for no térreo" bind:value={() => v.preferencia ?? '', (t) => (v = { ...v, preferencia: t })} /></label>

<style>
  .semana {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 6px;
    margin-top: 6px;
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
    margin-top: 6px;
  }
  .pilula {
    min-width: 0;
    padding: 0;
    text-align: center;
  }
  small {
    color: var(--tinta-3);
    font-weight: 400;
  }
</style>
