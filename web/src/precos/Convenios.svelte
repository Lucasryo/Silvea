<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import type { Convenio } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { NO_PORTAL } from '../convenios/guia';
  import { opcoes } from '../convenios/opcoes.svelte';
  import PorGuardar from '../convenios/PorGuardar.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import Osso from '../pecas/novas/Osso.svelte';

  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const c = new Fonte(async () => (await tudo<Convenio>('/convenios')).itens);
  onMount(() => {
    void c.busca();
    return vigia(['convenio'], c.busca);
  });
  let nome = $state('');
  const vistos = $derived([...(c.dado ?? [])].sort((a, b) => Number(b.ativo) - Number(a.ativo) || a.nome.localeCompare(b.nome, 'pt-BR')));
  async function grava(x: Convenio | null, muda: Partial<Convenio>): Promise<boolean> {
    try {
      // O novo nasce no lugar comum a todas as telas.
      const r = x ? await pede<Convenio>('PUT', `/convenios/${x.id}`, { versao: x.versao, nome: x.nome, ativo: x.ativo, ...muda }) : await opcoes.cria(nome.trim());
      c.dado = x ? (c.dado ?? []).map((y) => (y.id === r.id ? r : y)) : [...(c.dado ?? []), r];
      if (!x) nome = '';
      // O primeiro convênio acende o menu dele, sem sair e entrar.
      if (sessao.eu) sessao.eu = { ...sessao.eu, convenios: c.dado.some((y) => y.ativo) };
      avisos.mostra(x ? `${r.nome}: ${r.ativo ? 'de volta à lista' : 'guardado, o histórico continua'}` : `${r.nome} entrou na lista. Diga quanto ele paga em Preços e prazos`);
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      void c.busca();
      return false;
    }
  }
</script>

<PorGuardar sujo={nome.trim().length > 1} guarda={() => grava(null, {})} oque="o nome do convênio novo" />
{#if c.dado}
  <section>
    <div class="topo"><h2>{vistos.length ? plural(vistos.filter((x) => x.ativo).length, 'convênio aceito', 'convênios aceitos') : 'Nenhum convênio ainda'}</h2><p class="apoio">Aparecem nas guias{sessao.tem('repasses') ? ', no caixa e nas regras de repasse' : ' e no caixa'}. Quem só atende particular não precisa de nenhum.</p></div>
    {#if vistos.length}<p class="miudo portal">{NO_PORTAL}</p>{/if}
    {#if vistos.length || pode}
      <ul class="lista">
        {#each vistos as x, i (x.id)}<li class={['sobe', { guardado: !x.ativo }]} style:--i={Math.min(i, 12)}><span class="cresce nome">{x.nome}{#if !x.ativo}<small>guardado</small>{/if}</span>{#if x.ativo && sessao.eu?.convenios && (sessao.pode('VerFaturamento') || sessao.pode('VerFinanceiro'))}<button class="bt solto combinado" onclick={() => rota.vai(`/convenios/${x.id}/regras`)}>Preços e prazos</button>{/if}{#if pode}<button class="bt solto so" aria-label={x.ativo ? `Guardar ${x.nome}` : `Voltar ${x.nome}`} onclick={() => grava(x, { ativo: !x.ativo })}><Icone nome={x.ativo ? 'x' : 'volta'} /></button>{/if}</li>{/each}
        {#if pode}<li><form class="novo" onsubmit={(e) => { e.preventDefault(); if (nome.trim().length > 1) void grava(null, {}); }}><input class="entrada" maxlength="120" placeholder="Novo convênio" aria-label="Nome do novo convênio" bind:value={nome} /><button class="bt">Incluir</button></form></li>{/if}
      </ul>
    {/if}
  </section>
{:else if c.erro}<p class="erro" role="alert">{c.erro} <button class="bt link" onclick={c.busca}>Tentar de novo</button></p>
{:else}<Osso n={5} />{/if}

<style>
  section {
    max-width: 620px;
  }
  .topo {
    margin-bottom: 12px;
  }
  h2 {
    font-size: 14px;
  }
  .portal {
    margin: -4px 0 12px;
  }
  .lista {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
    padding: 4px 8px 4px 20px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .so {
    color: var(--tinta-3);
  }
  .guardado > span {
    color: var(--tinta-3);
  }
  small {
    display: block;
    font-size: 12.5px;
  }
  .novo {
    display: flex;
    gap: 8px;
    width: 100%;
    margin-left: -10px;
    padding: 6px 0;
  }
  .entrada {
    min-height: var(--alvo);
  }
  /* No telefone estreito o nome fica inteiro, e o combinado desce para baixo dele. */
  @media (max-width: 420px) {
    li:has(.combinado) {
      flex-wrap: wrap;
    }
    li:has(.combinado) .nome {
      flex: 1 0 70%;
      max-width: calc(100% - 60px);
    }
    .combinado {
      order: 1;
      margin-left: -12px;
    }
  }
</style>
