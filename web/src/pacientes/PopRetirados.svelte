<script lang="ts">
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Exame } from './exames';

  /** Exames que saíram da linha do tempo, com o porquê e o caminho de volta. */
  const { paciente, de, onfecha, onmudou }: { paciente: Id; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let l = $state.raw<Exame[] | null>(null);
  let erro = $state('');
  const busca = (): Promise<void> => le<Lista<Exame>>(`/pacientes/${paciente}/exames`).then((r) => void (l = r.itens.filter((e) => e.retirado_em)), (e: unknown) => void (erro = recado(e)));
  void busca();
  async function volta(e: Exame): Promise<void> {
    try {
      await pede('POST', `/exames/${e.id}/voltar`, { versao: e.versao });
      onmudou();
      avisos.mostra(`${e.nome} voltou para a linha do tempo.`);
      await busca();
    } catch (x) {
      erro = recado(x);
    }
  }
</script>

<Pop titulo="Exames retirados" {de} largura={420} {onfecha}>
  {#snippet children()}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <ul>{#each l ?? [] as e, i (e.id)}<li class="sobe" style:--i={i}><span class="cresce"><b>{e.nome}, {diaCheio(e.feito_em)}</b><small>{e.retirado_motivo}. Tinha {lista(e.itens.slice(0, 3).map((x) => x.nome))}{e.itens.length > 3 ? ` e mais ${e.itens.length - 3}` : ''}.</small></span><button class="bt" onclick={() => volta(e)}>Trazer de volta</button></li>{:else}{#if l}<li class="apoio">Nenhum exame retirado.</li>{/if}{/each}</ul>
  {/snippet}
</Pop>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 60px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border: 0;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13.5px;
  }
</style>
