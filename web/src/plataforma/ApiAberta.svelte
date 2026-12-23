<script lang="ts">
  import { onMount } from 'svelte';
  import type { Id } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { plural } from '../nucleo/texto';
  import { milhar } from './console';
  import type { Dev } from './empresa';
  import Entregas from './Entregas.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** O que outros sistemas pedem à Silvea, por caminho, e o que a Silvea conta para eles. */
  const { aba, qual, onclinica }: { aba: 'api' | 'entregas'; qual: string | null; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<Dev>(() => '/plataforma/dev');
  onMount(() => void f.olha());
  const rotas = $derived([...(f.v?.api.por_rota ?? [])].sort((a, b) => b.chamadas - a.chamadas));
  const topo = $derived(Math.max(1, ...rotas.map((r) => r.chamadas)));
</script>

<Faixa><Abas nome="API aberta" opcoes={[{ v: 'api', t: 'O que pedem' }, { v: 'entregas', t: 'O que avisamos' }]} valor={aba} onmuda={(x) => (location.hash = x)} naFaixa /></Faixa>
{#if aba === 'entregas'}<Entregas {qual} {onclinica} />
{:else}<div class="pagina-p tudo">
  <Espera {f} n={6} />
  {#if f.v}{const a = $derived(f.v!.api)}
    <p class="frase">{#if a.chamadas_24h}{milhar(a.chamadas_24h)} {a.chamadas_24h === 1 ? 'chamada' : 'chamadas'} nas últimas 24 horas, de {plural(a.chaves_ativas, 'chave', 'chaves')}. <span>{a.erradas ? `${milhar(a.erradas)} deram erro.` : 'Nenhuma deu erro.'}</span>{:else}Ninguém chamou nas últimas 24 horas. <span>{a.chaves_ativas ? `${plural(a.chaves_ativas, 'chave pode', 'chaves podem')} chamar.` : 'Nenhuma clínica criou chave ainda.'}</span>{/if}</p>
    {#if rotas.length}<table><thead><tr><th>Caminho</th><th class="largo">Quanto pedem</th><th class="num">Chamadas</th><th class="num">Com erro</th><th class="num">Demora</th></tr></thead><tbody>{#each rotas as r (r.rota)}<tr><td><code>{r.rota}</code></td><td class="largo"><i style:--p={r.chamadas / topo}></i></td><td class="num"><b>{milhar(r.chamadas)}</b></td><td class={['num', { mal: r.erradas }]}>{r.erradas ? milhar(r.erradas) : ''}</td><td class="num">{Math.round(r.ms)} ms</td></tr>{/each}</tbody></table>{:else}<p class="apoio">Nenhum sistema de fora chamou ainda. Quando uma clínica criar uma chave e alguém usar, aparece aqui.</p>{/if}
    <p class="apoio">Cada clínica cria as próprias chaves em Ligações. O contrato para máquina está em <code>/api/v1/aberta/openapi.json</code>, no endereço de qualquer clínica.</p>
  {/if}
</div>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    max-width: 1100px;
  }
  .frase {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  table {
    width: 100%;
    border-spacing: 0;
  }
  th,
  td {
    height: 44px;
    padding: 0 16px 0 0;
    border-bottom: 1px solid var(--linha);
    text-align: left;
  }
  th {
    height: 34px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .largo {
    width: 26%;
  }
  td b {
    font-weight: 600;
  }
  i {
    display: block;
    height: 8px;
    border-radius: 3px;
    background: #a9aaad;
    transform: scaleX(var(--p));
    transform-origin: 0;
  }
  .mal {
    color: var(--critico);
    font-weight: 600;
  }
  code {
    overflow-wrap: anywhere;
  }
  @media (max-width: 760px) {
    .largo,
    th:last-child,
    td:last-child {
      display: none;
    }
  }
</style>
