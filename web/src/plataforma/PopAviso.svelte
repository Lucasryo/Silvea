<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { diaFalado, horaDe, instante, partes, somaDias } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { FUSO } from './dados';

  /** Um recado no alto da tela de quem está usando. Embaixo do texto já se vê como a clínica vai ler. */
  interface Props { casas: ClinicaDaPlataforma[]; para?: Id | null; de?: Origem | undefined; onfecha: () => void }
  const { casas, para = null, de, onfecha }: Props = $props();
  interface Recado { id: Id; texto: string; de: Instante; ate: Instante; valendo: boolean; clinica: { id: Id; nome: string } | null }
  const hoje = partes(Date.now(), FUSO).dia;
  const PRAZOS = [{ n: 0, t: 'Até o fim de hoje' }, { n: 1, t: 'Até amanhã' }, { n: 7, t: 'Uma semana' }];
  const MOLDES = ['Hoje às 23h a Silvea para por 10 minutos, para uma melhoria.', 'Já corrigimos o problema de hoje cedo. Obrigado pela paciência.'];
  let texto = $state('');
  let prazo = $state(0);
  // svelte-ignore state_referenced_locally
  let quem = $state<string>(para ?? '');
  let erro = $state('');
  let indo = $state(false);
  let v = $state.raw<Recado[]>([]);
  const carrega = (): Promise<void> => le<{ itens: Recado[] }>('/plataforma/comunicados').then((r) => void (v = r.itens), () => {});
  onMount(() => void carrega());
  const valendo = $derived(v.filter((r) => r.valendo));
  const recolhe = (id: Id): Promise<void> => pede('POST', `/plataforma/comunicados/${id}/recolher`).then(() => (avisos.mostra('Recado recolhido.'), carrega()), (e: unknown) => avisos.ruim(recado(e)));
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    const id = uuid7();
    try {
      await pede('POST', '/plataforma/comunicados', { id, texto: texto.trim(), ate: instante(somaDias(hoje, prazo), 1439, FUSO), clinica_id: quem || null }, { repete: true });
      fecha();
      avisos.mostra(quem ? 'Recado na tela da clínica.' : 'Recado na tela de todas as clínicas.', () => void recolhe(id));
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="aviso" titulo={para ? `Avisar a ${casas.find((c) => c.id === para)?.nome ?? 'clínica'}` : 'Avisar as clínicas'} sub={para ? 'Só ela vê, no alto da tela, até o fim do prazo.' : 'Aparece agora no alto da tela e some sozinho no fim do prazo.'} tipo="centro" {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
        {#if !para}<label class="campo"><span>Para quem</span><select class="entrada" bind:value={quem}><option value="">Todas as clínicas</option>{#each casas as c (c.id)}<option value={c.id}>{c.nome}</option>{/each}</select></label>{/if}
        <label class="campo"><span>O recado</span><textarea class="entrada" rows="3" required minlength="5" maxlength="240" data-foco bind:value={texto}></textarea></label>
        <div class="linha quebra moldes">{#each MOLDES as m (m)}<button type="button" class="pilula" onclick={() => (texto = m)}>{m}</button>{/each}</div>
        <div class="linha quebra" role="group" aria-label="Até quando">{#each PRAZOS as p (p.n)}<button type="button" class="pilula" aria-pressed={prazo === p.n} onclick={() => (prazo = p.n)}>{p.t}</button>{/each}</div>
        {#if texto.trim()}<p class="previa surge"><b>Silvea</b>{texto.trim()}</p>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || texto.trim().length < 5}>Pôr na tela agora</button>
      </form>
      {#if valendo.length}<h2>Na tela agora</h2><ul>{#each valendo as r (r.id)}<li><span class="cresce">{r.texto}<small>{r.clinica?.nome ?? 'Todas as clínicas'}, até {diaFalado(partes(r.ate, FUSO).dia, hoje)} às {horaDe(r.ate, FUSO)}</small></span><button class="bt solto" onclick={() => recolhe(r.id)}>Recolher</button></li>{/each}</ul>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .moldes .pilula {
    height: auto;
    padding-block: 6px;
    text-align: left;
    white-space: normal;
  }
  .previa {
    padding: 9px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  b {
    margin-right: 8px;
    font-weight: 600;
  }
  h2 {
    margin-top: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
