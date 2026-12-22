<script lang="ts">
  import { onMount } from 'svelte';
  import { CARGOS } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { QuemLiga } from './tipos';

  /** De quais cargos a clínica exige a segunda chave. Vale na próxima entrada de cada um. */
  let r = $state.raw<QuemLiga | null>(null);
  let indo = $state(false);
  const manda = $derived(sessao.eu?.usuario.cargo === 'Gerencia');
  const busca = (): Promise<void> => le<QuemLiga>('/acessos/fator').then((x) => void (r = x), () => {});
  onMount(() => void busca());
  async function troca(cargos: string[]): Promise<void> {
    const antes = r!.cargos;
    indo = true;
    try {
      r = await pede<QuemLiga>('PUT', '/acessos/fator', { versao: r!.versao, cargos });
      avisos.mostra(cargos.length ? `A segunda chave é pedida para ${lista(cargos.map((c) => CARGOS.find((x) => x.v === c)!.t.toLowerCase()))}.` : 'A segunda chave voltou a ser escolha de cada um.', () => void troca(antes));
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await busca();
    }
    indo = false;
  }
</script>

{#if r}
  <section class="cartao">
    <h2><Icone nome="escudo" t={20} />Quem precisa da segunda chave</h2>
    <p class="apoio">Além da senha, um código do celular. Vale na próxima vez que a pessoa entrar{manda ? '' : '. Só a gerência muda'}.</p>
    <div class="linha quebra">{#each CARGOS as c (c.v)}{const on = $derived(r.cargos.includes(c.v))}<button class="pilula" aria-pressed={on} disabled={!manda || indo} onclick={() => troca(on ? r!.cargos.filter((x) => x !== c.v) : [...r!.cargos, c.v])}>{#if on}<Icone nome="certo" t={15} />{/if}{c.t}</button>{/each}</div>
    {#if r.cargos.length}<p class="apoio">{r.faltam_ligar ? `${plural(r.faltam_ligar, 'pessoa ainda vai ligar', 'pessoas ainda vão ligar')}, com ajuda na própria entrada.` : 'Todos já ligaram.'}</p>{/if}
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: 12px;
    margin-top: 28px;
    padding: 20px;
  }
  h2 {
    display: flex;
    gap: 9px;
    font-size: 15px;
  }
  .pilula {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .pilula:disabled {
    cursor: default;
  }
</style>
