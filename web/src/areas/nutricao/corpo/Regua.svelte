<script lang="ts">
  import { CORTES, faixa } from './conta';

  /** O IMC numa régua de cinzas. Diz onde está e de que tabela veio. Não chama ninguém de nada. */
  interface Props { v: number | null; antes?: number | null; nome: string; de?: string; idade: number | null; falta: string }
  const { v, antes = null, nome, de = 'era', idade, falta }: Props = $props();
  const [DE, ATE] = [15, 45];
  const x = (n: number): number => ((Math.max(DE, Math.min(ATE, n)) - DE) / (ATE - DE)) * 100;
  const n = (a: number): string => a.toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  /** A tabela de adulto da OMS vale a partir dos 20 anos. */
  const adulto = $derived(idade !== null && idade >= 20);
</script>

<div class="imc">
  <p class="alto"><span>IMC{nome ? `, ${nome}` : ''}</span>{#if v}<b>{n(v)}</b><small>kg/m²</small>{#if antes && antes !== v}<small class="era">{de} {n(antes)}</small>{/if}{:else}<small>{falta}</small>{/if}</p>
  {#if adulto}
    <div class="regua" aria-hidden="true">
      {#each [DE, ...CORTES] as c, i (c)}<span class={{ aqui: v && v >= (i ? c : 0) && v < (CORTES[i] ?? 999) }} style:left="{x(c)}%" style:width="{x(CORTES[i] ?? ATE) - x(c)}%"></span>{/each}
      {#if antes}<i class="antes" style:left="{x(antes)}%"></i>{/if}
      {#if v}<i style:left="{x(v)}%"></i>{/if}
    </div>
    <div class="cortes" aria-hidden="true">{#each CORTES as c (c)}<span style:left="{x(c)}%">{c.toLocaleString('pt-BR')}</span>{/each}</div>
    <p class="fonte">{#if v}Faixa {faixa(v)} na tabela da OMS para adultos.{:else}Tabela da OMS para adultos.{/if}{#if idade! >= 60} Depois dos 60 anos há outras tabelas.{/if}</p>
  {:else if idade !== null}<p class="fonte">A tabela de adulto da OMS vale a partir dos 20 anos. Antes disso o IMC se lê pela idade.</p>{/if}
</div>

<style>
  .alto {
    display: flex;
    align-items: baseline;
    gap: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  b {
    color: var(--tinta);
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .era {
    margin-left: auto;
  }
  .regua {
    position: relative;
    height: 8px;
    margin: 10px 0 4px;
  }
  .regua span {
    position: absolute;
    inset: 0 auto;
    border-right: 2px solid var(--papel);
    background: var(--linha);
    transition: background-color 200ms;
  }
  .regua span:first-child {
    border-radius: 4px 0 0 4px;
  }
  .regua span:nth-of-type(6) {
    border: 0;
    border-radius: 0 4px 4px 0;
  }
  .regua .aqui {
    background: var(--fio, #c9c9c5);
  }
  .regua i {
    position: absolute;
    top: 50%;
    width: 16px;
    height: 16px;
    margin: -8px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
    box-shadow: var(--sombra);
    transition: left 520ms var(--curva);
  }
  .regua .antes {
    width: 10px;
    height: 10px;
    margin: -5px;
    border: 2px solid var(--tinta-3);
    background: var(--papel);
    box-shadow: none;
  }
  .cortes {
    position: relative;
    height: 17px;
    color: var(--tinta-3);
    font-size: 11.5px;
  }
  .cortes span {
    position: absolute;
    transform: translateX(-50%);
  }
  .fonte {
    color: var(--tinta-3);
    font-size: 12px;
  }
  @media (prefers-reduced-motion: reduce) {
    .regua i {
      transition: none;
    }
  }
</style>
