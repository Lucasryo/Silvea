<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';

  /** Quanto entra por mês e quem está perto de não caber no plano. */
  const { planos, casas, inteiro }: { planos: Plano[]; casas: ClinicaDaPlataforma[]; inteiro: boolean } = $props();
  const pagam = $derived(casas.filter((c) => c.situacao === 'ativa' || c.situacao === 'atencao'));
  const preco = (id: string): number => planos.find((p) => p.id === id)?.preco ?? 0;
  const mes = $derived(pagam.reduce((s, c) => s + preco(c.plano.id), 0));
  const vem = $derived(casas.filter((c) => c.situacao === 'implantacao').reduce((s, c) => s + preco(c.plano.id), 0));
  const cheias = $derived(casas.filter((c) => { const p = planos.find((x) => x.id === c.plano.id); return p?.usuarios_ate && c.usuarios >= p.usuarios_ate * 0.8 && c.situacao !== 'encerrada'; }));
</script>

<h1>{reais(mes)} por mês</h1>
<p class="apoio">{plural(pagam.length, 'clínica ativa', 'clínicas ativas')}{vem ? `. Mais ${reais(vem)} quando a implantação terminar` : ''}. {inteiro ? 'É a soma dos planos, não o que já foi pago.' : 'Conta só as clínicas já carregadas na lista.'}</p>
<div class="cartas">{#each planos as p, i (p.id)}{const suas = $derived(casas.filter((c) => c.plano.id === p.id && c.situacao !== 'encerrada'))}
  <article class="cartao carta sobe" style:--i={i}><h2>{p.nome}</h2><p class="preco">{reais(p.preco)}<small>por mês</small></p><p class="apoio">{p.usuarios_ate === null ? 'Sem limite de pessoas' : `Até ${plural(p.usuarios_ate, 'pessoa', 'pessoas')}`}</p>
    <div class="quem">{#each suas.slice(0, 6) as c (c.id)}<span class="selo" style:background={c.cor} title={c.nome}>{c.nome[0]}</span>{/each}<span class="apoio">{suas.length ? plural(suas.length, 'clínica', 'clínicas') : 'Ninguém neste plano'}</span></div></article>{/each}</div>
{#if cheias.length}<h2 class="perto">Perto do limite de pessoas</h2><ul>{#each cheias as c (c.id)}<li><Icone nome="gente" t={18} /><b>{c.nome}</b><span class="apoio">{c.usuarios} de {planos.find((p) => p.id === c.plano.id)?.usuarios_ate}, no plano {c.plano.nome}</span></li>{/each}</ul>{/if}

<style>
  h1 {
    font-size: clamp(27px, 3.2vw, 40px);
    letter-spacing: -0.035em;
  }
  .cartas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 16px;
    margin: 28px 0 36px;
  }
  article {
    display: grid;
    gap: 4px;
    padding: 24px;
  }
  .preco {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  small {
    margin-left: 8px;
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
    color: var(--tinta-2);
  }
  .quem {
    display: flex;
    align-items: center;
    min-height: 34px;
    margin-top: 18px;
  }
  .selo {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    margin-right: -8px;
    border: 2px solid #fff;
    border-radius: 50%;
    color: #fff;
    font-size: 13px;
    font-weight: 600;
  }
  .quem .apoio:not(:first-child) {
    margin-left: 20px;
  }
  .perto {
    margin-bottom: 8px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
    min-height: 44px;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
</style>
