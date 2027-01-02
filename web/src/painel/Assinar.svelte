<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { porQueAMao } from '../certificado/regra';
  import { le } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { assinaLote, type Foi } from './lote';

  /** O que ficou sem assinar. A pessoa confere a lista, tira o que não quer, e um PIN só assina cada papel. */
  interface Papel { tipo: 'receita' | 'infusao' | 'documento'; id: Id; versao: number; titulo: string; dentro: string | null; /** Na receita, cada item com a frase do papel. */ saem?: string[]; /** Pedaços do texto da consulta que ninguém respondeu: esta não entra no PIN. */ faltam?: string[]; quando: Instante; paciente: { id: Id; nome: string } }
  let itens = $state.raw<Papel[]>([]);
  let de = $state.raw<Origem | null>(null);
  const fora = new SvelteSet<Id>();
  /** Sem o módulo, a lista continua: papel esquecido aparece, e cada um se abre e se assina no lugar dele. */
  const lote = $derived(sessao.tem('assinar_lote'));
  let feito = $state.raw<Record<Id, Foi>>({});
  let aviso = $state('');
  /** Quantos vão neste PIN, enquanto eles saem. */
  let indo = $state(0);
  const vao = $derived(itens.filter((x) => !x.faltam?.length && !fora.has(x.id) && !feito[x.id]?.assinado));
  const pessoas = $derived(new Set(itens.map((x) => x.paciente.id)).size);
  const busca = (): Promise<void> => le<{ itens: Papel[] }>('/para-assinar').then((r) => void (itens = r.itens), () => {});
  $effect(() => void busca());

  async function assina(pin: string): Promise<void> {
    const vez = vao.map(({ tipo, id, versao }) => ({ tipo, id, versao }));
    indo = vez.length;
    try {
      const r = await assinaLote(pin, vez, (foi) => (feito = { ...feito, ...Object.fromEntries(foi.map((i) => [i.id, i])) }));
      aviso = porQueAMao(r.aviso);
      if (assinados === itens.length) festa.mostra('Tudo assinado', plural(assinados, 'papel pronto', 'papéis prontos'));
    } finally {
      indo = 0;
    }
  }
  /** Depois do PIN: o que o servidor não assinou, com o motivo ao lado de cada um. */
  const sobraram = $derived(itens.filter((x) => feito[x.id]?.erro));
  const assinados = $derived(itens.filter((x) => feito[x.id]?.assinado).length);
  const diz = $derived(
    assinados && vao.length && (indo || !sobraram.length) ? `${assinados} de ${assinados + vao.length} assinados. ${indo ? 'O resto segue sozinho.' : 'O resto ainda espera o seu PIN.'}` : sobraram.length ? `${assinados ? `${plural(assinados, 'assinado', 'assinados')}. ` : ''}${plural(sobraram.length, 'ainda precisa', 'ainda precisam')} de você.` : lote ? 'Confira a lista. Toque no nome para abrir e ler antes.' : 'Toque no nome para abrir, ler e assinar.',
  );
  const abre = (x: Papel): void => rota.vai(`${x.tipo === 'receita' && !sessao.sistema.receita ? '/prescricao' : ONDE[x.tipo]}/${x.id}`);
  const ONDE = { receita: '/receita', infusao: '/infusao', documento: '/documentos' } as const;
  function fecha(): void {
    de = null;
    feito = {};
    fora.clear();
    void busca();
  }
</script>

{#if itens.length}
  <button class="cartao falta sobe" onclick={(e) => (de = origemDe(e))}>
    <svg viewBox="0 0 64 28" width="64" height="28" aria-hidden="true"><path pathLength="1" d="M3 20c6-14 12-18 13-12 1 5-8 14-4 14s8-12 12-12-2 10 2 10 5-8 9-8 0 7 4 7 6-6 10-6 6 4 12 1" /></svg>
    <span class="cresce"><b>{plural(itens.length, 'papel espera', 'papéis esperam')} a sua assinatura</b><small>De {plural(pessoas, pal.um, pal.uns)}. {lote ? 'Um PIN assina tudo.' : 'Toque para ver quais.'}</small></span>
    
  </button>
{/if}

{#if de}
  <Pop capa="assina" titulo={lote ? 'Assinar tudo de uma vez' : 'Esperam a sua assinatura'} sub={diz} tipo="centro" largura={470} {de} onfecha={fecha}>
    {#snippet children(sai)}
      <ul>
        {#each itens as x, i (x.id)}
          {const r = $derived(feito[x.id])}
          <li class={['sobe', { pronto: r?.assinado, um: !lote }]} style:--i={i}>
            {#if r?.assinado}<span class="ok"><Icone nome="certo" /></span>
            {:else if r?.erro || x.faltam?.length}<i class="ponto"></i>
            {:else if lote}<Caixinha nome="Assinar {x.titulo} de {x.paciente.nome}" sim={!fora.has(x.id)} onmuda={() => void (fora.has(x.id) ? fora.delete(x.id) : fora.add(x.id))} />{/if}
            <button class="nome" onclick={() => { sai(); abre(x); }}>
              <b>{x.paciente.nome}</b><span class={{ corta: !x.saem?.length }}>{x.titulo}{x.dentro && !x.saem?.length ? `: ${x.dentro}` : ''}</span>
              {#each x.saem ?? [] as s, n (n)}<span class="sai">{s}</span>{/each}
              {#if x.faltam?.length && !r?.assinado}<small class="ruim">Falta a sua resposta: {x.faltam.map((f) => `“${f}”`).join(', ')}. Toque para responder e assinar.</small>{/if}
              {#if r?.erro}<small class="ruim">{r.erro.mensagem}</small>{:else if r?.em_papel}<small class="ruim">Falta imprimir e assinar à mão. A farmácia só aceita no papel.</small>{/if}
            </button>
            <time datetime={x.quando}>{alta(diaFalado(partes(x.quando, sessao.fuso).dia, sessao.hoje))}</time>
          </li>
        {/each}
      </ul>
      {#if aviso}<p class="aviso">{aviso}</p>{/if}
    {/snippet}
    {#snippet pe(sai)}
      {#if lote && vao.length && (indo || !sobraram.length)}<div class="assina"><Pin acao="Assinar {plural(vao.length, 'papel', 'papéis')}" foco onassina={assina} /></div>
      {:else if sobraram[0]}{const x = $derived(sobraram[0])}<button class="bt solto" onclick={sai}>Depois</button><button class="bt tinta cresce" data-foco onclick={() => { sai(); abre(x); }}>Abrir {x.titulo.toLowerCase()} de {primeiro(x.paciente.nome)}</button>
      {:else}<button class="bt tinta todo" onclick={sai}>Pronto</button>{/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .falta {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    padding: 14px 16px;
    text-align: left;
  }
  .falta b,
  .falta small {
    display: block;
  }
  .falta b {
    font-weight: 600;
  }
  small,
  time {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  path {
    fill: none;
    stroke: var(--cor);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-dasharray: 1;
    animation: escreve 1.3s 250ms var(--curva) backwards;
  }
  .falta:hover path {
    animation: escreve 900ms var(--curva);
  }
  @keyframes escreve {
    from {
      stroke-dashoffset: 1;
    }
  }
  li {
    display: grid;
    grid-template-columns: var(--alvo) 1fr auto;
    gap: 8px;
    align-items: center;
    min-height: 58px;
    border-bottom: 1px solid var(--linha);
  }
  .um {
    grid-template-columns: 1fr auto;
  }
  .nome {
    display: grid;
    min-width: 0;
    padding: 9px 0;
    text-align: left;
    line-height: 1.4;
  }
  .nome b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .nome span {
    color: var(--tinta-2);
  }
  .nome .sai {
    color: var(--tinta);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .ruim {
    color: var(--critico);
  }
  .ok {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin: auto;
    border-radius: 50%;
    background: var(--feito);
    color: var(--papel);
    animation: surge 280ms var(--curva);
  }
  .ponto {
    width: 8px;
    height: 8px;
    margin: auto;
    border-radius: 50%;
    background: var(--critico);
  }
  .pronto b {
    color: var(--tinta-2);
  }
  .assina {
    flex: 1;
    min-width: 0;
  }
  .aviso {
    margin-top: 14px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
