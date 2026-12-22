<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano, RegistroPlataforma } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { conta, FUSO } from './dados';

  const { planos }: { planos: Plano[] } = $props();
  let v = $state.raw<RegistroPlataforma[]>([]);
  let cursor = $state<string | null>(null);
  let casa = $state.raw<{ id: Id; nome: string } | null>(null);
  let erro = $state('');
  let indo = $state(true);
  async function busca(mais = false): Promise<void> {
    indo = true;
    const p = new URLSearchParams();
    if (casa) p.set('clinica_id', casa.id);
    if (mais && cursor) p.set('cursor', cursor);
    try {
      const r = await le<Lista<RegistroPlataforma>>(`/plataforma/historico?${p}`);
      v = mais ? [...v, ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  onMount(() => void busca());
  const so = (c: typeof casa): void => {
    casa = c;
    void busca();
  };
  const hoje = partes(Date.now(), FUSO).dia;
  const dia = (r: RegistroPlataforma): string => partes(r.quando, FUSO).dia;
</script>

<div class="pagina-p">
  <p class="apoio">{casa ? `Só o que foi feito em ${casa.nome}.` : 'Toda mudança em contrato de clínica, com o nome de quem fez.'} {#if casa}<button class="bt link" onclick={() => so(null)}>Ver todas</button>{/if}</p>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>
  {:else if !v.length}{#if !indo}<Vazio titulo="Nada feito ainda" texto="Criar, suspender, trocar plano e avançar um passo aparecem aqui." />{/if}
  {:else}<Tabela nome="Histórico da equipe Silvea">
      {#snippet alto()}<th>Hora</th><th>O que foi feito</th><th class="larga">Quem</th><th>Clínica</th>{/snippet}
      {#snippet linhas()}{#each v as r, i (r.id)}
        {#if i === 0 || dia(r) !== dia(v[i - 1]!)}<tr class="dia"><td class="inteira" colspan="4">{alta(diaFalado(dia(r), hoje))}</td></tr>{/if}
        <tr><td class="dois apagado">{horaDe(r.quando, FUSO)}</td><td class="um faz">{alta(conta(r, planos))}</td><td class="larga">{r.quem ?? 'O servidor'}</td><td class="tres">{#if r.clinica}<button class="trecho" onclick={() => so(r.clinica)}>{r.clinica.nome}</button>{:else}<span class="miudo">{r.quem ?? 'O servidor'}</span>{/if}</td></tr>
      {/each}{/snippet}
    </Tabela>{/if}
  {#if cursor}<button class="bt mais" disabled={indo} onclick={() => busca(true)}>Ver mais cedo</button>{/if}
</div>

<style>
  .apoio {
    margin-bottom: 14px;
  }
  /* Vence o "não quebra" que a tabela dá a toda célula. */
  td.faz.faz {
    white-space: normal;
  }
  .mais {
    margin-top: 14px;
  }
</style>
