<script lang="ts">
  import Grupo from '../config/Grupo.svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import Acha from '../pecas/novas/Acha.svelte';
  import { porque, seAdministra, type DaClinica, type Dada } from './recursos';
  import UmRecurso from './UmRecurso.svelte';

  /** Os recursos desta clínica. Primeiro o que ela pediu e o que foge do plano; o resto abre a um toque. */
  const { c, todos = false, onmudou }: { c: ClinicaDaPlataforma; /** Chega com a lista inteira aberta, para quem veio liberar um. */ todos?: boolean; onmudou: () => void } = $props();
  let v = $state.raw<DaClinica[] | null>(null);
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  let tudo = $state(todos);
  let busca = $state('');
  let indo = $state(false);
  const recebe = (r: { itens: DaClinica[] }): void => void ((v = r.itens.filter(seAdministra)), (erro = ''));
  const carrega = (): Promise<void> => le<{ itens: DaClinica[] }>(`/plataforma/clinicas/${c.id}/recursos`).then(recebe, (e: unknown) => void (erro = recado(e)));
  $effect(() => {
    void c.plano.id;
    void carrega();
  });
  const foge = (r: DaClinica): boolean => !!r.pediu || r.excecao !== 'plano' || !!r.fora;
  const vistos = $derived((v ?? []).filter((r) => (busca.trim() ? semAcento(r.nome).includes(semAcento(busca.trim())) : tudo || foge(r))).sort((a, b) => Number(!!b.pediu) - Number(!!a.pediu)));
  async function da(r: DaClinica, d: Dada, volta = true): Promise<void> {
    indo = true;
    try {
      recebe(await pede('PUT', `/plataforma/clinicas/${c.id}/recursos/${r.id}`, { versao: r.versao, ...d }, { repete: false }));
      const n = v!.find((x) => x.id === r.id)!;
      avisos.mostra(`${r.nome}: ${porque(n).toLowerCase()}.`, volta ? () => void da(n, { estado: r.excecao, ate: r.ate }, false) : undefined);
      onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega();
    }
    indo = false;
  }
</script>

<Grupo titulo="Recursos" sub={v ? `${v.filter((r) => r.usa).length} de ${v.length} em uso` : ''}>
  {#snippet acao()}{#if v}<button class="bt solto" onclick={() => (tudo = !tudo)}>{tudo ? 'Só o que foge do plano' : 'Ver todos'}</button>{/if}{/snippet}
  {#if erro}<p class="erro vazia" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
  {:else if v}
    {#if tudo}<div class="acha"><Acha bind:valor={busca} nome="Achar recurso" dica="Achar recurso" /></div>{/if}
    <ul>{#each vistos as r (r.id)}<li><UmRecurso nome={r.nome} de={c.nome} n={r} regra={r} parado={indo} onmuda={(d) => da(r, d)} /></li>{/each}</ul>
    {#if !vistos.length}<p class="vazia">{busca.trim() ? 'Nenhum recurso com este nome.' : `Segue o plano ${c.plano.nome} em tudo. ${plural(v.length, 'recurso', 'recursos')} ao todo.`}</p>{/if}
  {/if}
</Grupo>

<style>
  .acha {
    padding: 10px 14px;
  }
  .vazia {
    padding: 14px;
    color: var(--tinta-2);
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
</style>
