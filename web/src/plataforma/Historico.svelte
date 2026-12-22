<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano, RegistroPlataforma } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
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

<h1>O que a Silvea fez</h1>
<p class="apoio">Toda mudança em contrato de clínica fica aqui, com o nome de quem fez.{#if casa} Só {casa.nome}. <button class="bt link" onclick={() => so(null)}>Ver todas</button>{/if}</p>
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
<ol aria-busy={indo}>{#each v as r, i (r.id)}
  {#if i === 0 || dia(r) !== dia(v[i - 1]!)}<li class="dia">{alta(diaFalado(dia(r), hoje))}</li>{/if}
  <li class="sobe" style:--i={Math.min(i, 10)}><time>{horaDe(r.quando, FUSO)}</time><i></i><p><b>{r.quem ?? 'O servidor'}</b> {conta(r, planos)}{#if r.clinica}<button class="trecho" onclick={() => so(r.clinica)}>{r.clinica.nome}</button>{/if}</p></li>
{:else}{#if !indo}<li class="dia apoio">Nada por aqui ainda.</li>{/if}{/each}</ol>
{#if cursor}<button class="bt" disabled={indo} onclick={() => busca(true)}>Ver mais cedo</button>{/if}

<style>
  h1 {
    font-size: clamp(27px, 3.2vw, 40px);
    letter-spacing: -0.035em;
  }
  ol {
    max-width: 760px;
    margin: 24px 0;
  }
  .dia {
    padding: 16px 0 6px;
    font-weight: 600;
  }
  li:not(.dia) {
    display: grid;
    grid-template-columns: 48px 20px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    min-height: var(--alvo-g);
  }
  time {
    font-size: 13px;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  i {
    position: relative;
    align-self: stretch;
    background: linear-gradient(var(--linha), var(--linha)) center / 2px 100% no-repeat;
  }
  i::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 11px;
    height: 11px;
    border: 2px solid var(--ambar);
    border-radius: 50%;
    background: #fff;
    transform: translate(-50%, -50%);
  }
  b {
    font-weight: 600;
  }
  .trecho {
    min-height: var(--alvo);
    margin-left: 8px;
  }
</style>
