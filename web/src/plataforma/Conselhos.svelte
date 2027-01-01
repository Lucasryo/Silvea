<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { ha } from './console';
  import { posso } from './posso.svelte';

  /** Registros de quem atende, para conferir à mão no site do conselho. Mudou o número na clínica, volta para cá. */
  interface Registro { clinica_id: Id; clinica: string; id: Id; nome: string; conselho: string; numero: string; uf: string; desde: Instante; certo: boolean | null; quem: string | null }
  let l = $state.raw<Registro[] | null>(null);
  let erro = $state('');
  let indo = $state<Id | null>(null);
  const olha = (): Promise<void> => le<{ itens: Registro[] }>('/plataforma/registros-de-conselho').then((r) => void ((l = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const esperam = $derived((l ?? []).filter((r) => r.certo === null).length);
  async function diz(r: Registro, certo: boolean | null): Promise<void> {
    indo = r.id;
    try {
      await pede('POST', `/plataforma/registros-de-conselho/${r.clinica_id}/${r.id}`, { numero: r.numero, certo }, { repete: false });
      if (certo === null) avisos.mostra(`${r.nome} voltou para a fila.`);
      else avisos.mostra(certo ? `O registro de ${r.nome} confere.` : 'Marcado. Fale com a clínica.', () => void diz(r, null));
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = null;
    await olha();
  }
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
{#if l?.length}
  <section>
    <h3>{esperam ? `${plural(esperam, 'registro', 'registros')} de conselho para conferir` : 'Registros de conselho que não conferem'}</h3>
    <p class="apoio">Procure a pessoa no site do conselho. Nome e número batem, marque Confere.</p>
    <Tabela nome="Registros de conselho para conferir">
      {#snippet alto()}<th>Pessoa</th><th>Registro</th><th class="larga">Clínica</th><th>Desde</th><th><span class="so-leitor">Ação</span></th>{/snippet}
      {#snippet linhas()}{#each l! as r (r.clinica_id + r.id)}<tr><td class="um"><b>{r.nome}</b></td><td class="tres">{r.conselho} {r.numero} {r.uf}{#if r.certo === false}&nbsp;<span class="etiqueta atencao">Não confere</span>{/if}</td><td class="larga"><a class="nome dedo" href="#clinicas/{r.clinica_id}">{r.clinica}</a></td><td class="quatro apagado">{ha(r.desde)}</td><td class="acao inteira">{#if posso('clientes')}<button class="bt solto" disabled={indo === r.id} onclick={() => diz(r, true)}>Confere</button>{#if r.certo === null}<button class="bt solto" disabled={indo === r.id} onclick={() => diz(r, false)}>Não confere</button>{/if}{/if}</td></tr>{/each}{/snippet}
    </Tabela>
  </section>
{/if}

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
</style>
