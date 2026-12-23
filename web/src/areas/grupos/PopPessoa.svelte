<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { anos, diaCheio, idade, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { escreve } from '../numero';
  import PopNovo from '../nutricao/PopNovo.svelte';
  import { faltaOuFaz } from '../tempo';
  import { passoDe, rascunhoDe } from './regra';
  import type { Pessoa } from './tipos';

  /** Uma pessoa da turma: o que falta para ela é o primeiro botão. */
  const { p, grupo, edita, de, onfecha, onmede, onsaiu }: { p: Pessoa; grupo: Id; edita: boolean; de: Origem; onfecha: () => void; onmede: () => void; onsaiu: () => void } = $props();
  let erro = $state('');
  let indo = $state(false);
  let novo = $state(false);
  const nome = $derived(p.paciente.nome);
  const passo = $derived(passoDe(p));
  const r = $derived(rascunhoDe(p));
  const vale = $derived(p.plano?.situacao === 'valendo' ? p.plano : null);
  const dia = $derived(p.ultima_avaliacao ? partes(p.ultima_avaliacao.quando, sessao.fuso).dia : null);
  const kcal = (n: number | null): string => (n === null ? 'sem energia somada' : `${escreve(n, 0)} kcal`);
  async function tira(fecha: () => void): Promise<void> {
    indo = true;
    try {
      await pede('DELETE', `/grupos/${grupo}/pessoas/${p.paciente.id}`, undefined, { repete: true });
      fecha();
      onsaiu();
      avisos.mostra(`${nome} saiu do grupo. A ficha continua igual`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if novo}<PopNovo paciente={p.paciente.id} {nome} {de} {onfecha} />
{:else}
  <Pop titulo={nome} sub={[anos(idade(p.paciente.nascimento, sessao.hoje)), `no grupo desde ${diaCheio(partes(p.entrou_em, sessao.fuso).dia)}`].filter(Boolean).join(', ')} {de} largura={360} {onfecha}>
    {#snippet children(fecha)}
      <dl>
        <div><dt>Última medida</dt><dd>{#if dia}{#if p.ultima_avaliacao!.peso !== null}<b>{escreve(p.ultima_avaliacao!.peso, 1)} kg</b>{:else}<b>Sem peso</b>{/if}<small>{faltaOuFaz(dia, sessao.hoje)}, em {diaCheio(dia)}</small>{:else}Sem medida ainda{/if}</dd></div>
        <div><dt>Plano</dt><dd>{#if vale}<b>Valendo</b><small>{kcal(vale.kcal)}</small>{:else if !r}Nenhum ainda{/if}{#if r}<b>{vale ? 'Outro em rascunho' : 'Rascunho'}</b><small>{kcal(r.kcal)}</small>{/if}</dd></div>
      </dl>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="acoes">
        {#if passo === 'medir' && edita}<button class="bt tinta" data-foco onclick={() => { fecha(); onmede(); }}>Medir agora</button>
        {:else if passo === 'plano' && edita}<button class="bt tinta" data-foco onclick={() => (novo = true)}>Montar o plano</button>
        {:else if r}<button class="bt tinta" data-foco onclick={() => rota.vai(`/plano/${r.id}`)}>Abrir o rascunho</button>{/if}
        {#if vale}<button class="bt" onclick={() => rota.vai(`/plano/${vale.id}`)}>Abrir o plano que vale</button>{/if}
        {#if passo !== 'medir' && edita}<button class="bt" onclick={() => { fecha(); onmede(); }}>Medir de novo</button>{/if}
        <button class="bt" onclick={() => rota.vai(`/pacientes/${p.paciente.id}`)}>Ver a ficha</button>
        {#if edita}<button class="bt solto" disabled={indo} onclick={() => tira(fecha)}>Tirar do grupo</button>{/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  dl > div {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr);
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  small + b {
    display: block;
    margin-top: 6px;
  }
  .acoes {
    display: grid;
    gap: 6px;
    margin-top: 14px;
  }
</style>
