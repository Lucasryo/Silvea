<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { quando } from './console';
  import { posso } from './posso.svelte';

  /** Quem assina numa clínica, perdeu o PIN e não tem como provar que é ela. Ligou dizendo que não pediu, para aqui. */
  interface Espera { clinica_id: Id; clinica: string; id: Id; nome: string; cargo: string; registro: string | null; por: string | null; libera_em: Instante }
  let l = $state.raw<Espera[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ e: Espera; de: Origem } | null>(null);
  const olha = (): Promise<void> => le<{ itens: Espera[] }>('/plataforma/esperas').then((r) => void ((l = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  async function cancela(e: Espera, sai: () => void): Promise<void> {
    indo = true;
    try {
      await pede('POST', `/plataforma/esperas/${e.clinica_id}/${e.id}/cancelar`, undefined, { repete: false });
      sai();
      avisos.mostra(`A espera de ${e.nome} parou, e a conta saiu de todos os aparelhos.`);
    } catch (x) {
      avisos.ruim(recado(x));
    }
    indo = false;
    await olha();
  }
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
{#if l?.length}
  <section>
    <h3>{plural(l.length, 'pessoa espera', 'pessoas esperam')} um PIN novo sem o antigo</h3>
    <p class="apoio">Todos que atendem na clínica foram avisados. Se a pessoa ligar dizendo que não pediu, cancele.</p>
    <Tabela nome="Pessoas que esperam um PIN novo">
      {#snippet alto()}<th>Pessoa</th><th class="larga">Clínica</th><th>Quem deu a senha</th><th>Vale a partir de</th><th><span class="so-leitor">Ação</span></th>{/snippet}
      {#snippet linhas()}{#each l! as e (e.clinica_id + e.id)}<tr><td class="um"><b>{e.nome}</b>{#if e.registro}&nbsp;<small>{e.registro}</small>{/if}</td><td class="larga"><a class="nome dedo" href="#clinicas/{e.clinica_id}">{e.clinica}</a></td><td class="tres">{e.por ?? 'Ela, que esqueceu o PIN'}</td><td class="quatro apagado">{quando(e.libera_em)}</td><td class="acao dois">{#if posso('clientes')}<button class="bt solto" onclick={(x) => (pop = { e, de: origemDe(x) })}>Cancelar</button>{/if}</td></tr>{/each}{/snippet}
    </Tabela>
  </section>
{/if}
{#if pop}{const e = $derived(pop!.e)}<Pop titulo="Cancelar a espera de {e.nome}" sub="A conta sai de todos os aparelhos. Para pedir de novo, ela entra e a espera começa do zero, com os avisos." de={pop.de} largura={340} onfecha={() => (pop = null)}>{#snippet children(sai)}<button class="bt critico todo" data-foco disabled={indo} onclick={() => cancela(e, sai)}>Cancelar a espera</button>{/snippet}</Pop>{/if}

<style>
  .apoio {
    margin-bottom: 10px;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 14px;
    font-weight: 600;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
