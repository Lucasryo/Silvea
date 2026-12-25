<script lang="ts">
  import { mesFalado } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { busca, le, pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto } from '../nucleo/tempo';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { lado, nomeDe, type Fatia } from './regra';

  /** De onde vem o número: cada linha do banco, com o porquê. Corrigiu uma, a Silvea oferece as iguais. */
  interface Linha { id: Id; dia: Dia; valor: Centavos; quem: string; grupo: string; texto: string; porque: string | null; fechada: boolean; iguais: number }
  const { mes, f, de, onfecha, onmudou }: { mes: Mes; f: Fatia; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let linhas = $state.raw<Linha[] | null>(null);
  let erro = $state('');
  let abre = $state<Id | null>(null);
  let nova = $state('');
  let indo = $state(false);
  const edita = sessao.pode('EditarFinanceiro');
  const vem = async (): Promise<void> => {
    try {
      linhas = (await le<{ itens: Linha[] }>(`/extrato/linhas${busca({ mes, entrou: String(f.entrou), categoria: f.categoria ?? undefined })}`)).itens;
    } catch (e) {
      erro = recado(e);
    }
  };
  // svelte-ignore state_referenced_locally
  void vem();
  async function muda(l: Linha, todas: boolean): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', '/extrato/responder', todas ? { grupo: l.grupo, categoria: nova } : { ids: [l.id], categoria: nova });
      abre = null;
      nova = '';
      onmudou();
      await vem();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={nomeDe(f.categoria)} sub="{reais(f.valor)} em {mesFalado(mes, sessao.hoje)}" tipo="gaveta" {de} largura={480} {onfecha}>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if linhas}
    <ul>
      {#each linhas as l (l.id)}
        <li>
          <div class="linha"><span class="dia">{diaCurto(l.dia)}</span><span class="cresce"><b>{l.quem}</b><small>{l.fechada ? 'Já está no caixa' : (l.porque ?? 'Ninguém disse o que é')}</small></span><span class="v">{reais(Math.abs(l.valor))}</span>
            {#if edita && !l.fechada}<button class="bt solto" aria-expanded={abre === l.id} onclick={() => { abre = abre === l.id ? null : l.id; nova = ''; }}>{f.categoria ? 'Não é isto' : 'Dizer o que é'}</button>{/if}</div>
          {#if abre === l.id}
            <div class="muda surge">
              <p class="miudo">{l.texto}</p>
              <div class="chips">{#each lado(l.valor > 0).filter((c) => c.v !== f.categoria) as c (c.v)}<button class="bt" aria-pressed={nova === c.v} onclick={() => (nova = c.v)}>{c.t}</button>{/each}</div>
              {#if nova}<div class="qual surge">{#if l.iguais > 1}<button class="bt tinta" disabled={indo} onclick={() => muda(l, true)}>As {l.iguais} de {l.quem}, e as próximas</button><button class="bt" disabled={indo} onclick={() => muda(l, false)}>Só esta</button>{:else}<button class="bt tinta" disabled={indo} onclick={() => muda(l, true)}>Mudar, e lembrar de {l.quem}</button><button class="bt" disabled={indo} onclick={() => muda(l, false)}>Só desta vez</button>{/if}</div>{/if}
            </div>
          {/if}
        </li>
      {:else}<li class="apoio">{alta('nada aqui agora.')}</li>{/each}
    </ul>
  {:else if !erro}<Osso n={5} />{/if}
</Pop>

<style>
  li {
    border-bottom: 1px solid var(--linha);
  }
  .linha {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
    min-height: 54px;
    padding: 6px 0;
  }
  .dia {
    width: 42px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .cresce {
    min-width: 130px;
  }
  b {
    display: block;
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .v {
    font-weight: 600;
  }
  .muda {
    display: grid;
    gap: 10px;
    padding: 4px 0 14px;
  }
  .chips,
  .qual {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips .bt {
    box-shadow: none;
    font-weight: 500;
  }
  [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  .qual .bt {
    height: auto;
    min-height: var(--alvo);
    padding-block: 6px;
  }
</style>
