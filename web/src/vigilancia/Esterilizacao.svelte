<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import type { Lote, Lotes } from './dados';
  import type { Dados } from './dados.svelte';
  import NovoLote from './NovoLote.svelte';
  import PopLote from './PopLote.svelte';
  import PopPacote from './PopPacote.svelte';

  /** Do lote ao paciente. O número da etiqueta abre o pacote; o lote diz se já pode usar. */
  const { d }: { d: Dados } = $props();
  let v = $state.raw<Lotes | null>(null);
  let erro = $state('');
  let codigo = $state('');
  let mais = $state(false);
  type Aberto = { q: 'lote'; id: Id; novo?: boolean; de: Origem } | { q: 'novo'; de: Origem } | { q: 'pacote'; codigo: string; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const autoclaves = $derived((d.aparelhos?.itens ?? []).filter((a) => a.tipo === 'autoclave' && a.ativo));
  async function busca(continua = false): Promise<void> {
    mais = continua;
    try {
      const r = await le<Lotes>(`/ciclos${continua && v?.cursor ? `?cursor=${v.cursor}` : ''}`);
      v = continua && v ? { ...r, itens: [...v.itens, ...r.itens] } : r;
      erro = '';
    } catch (e) {
      erro = recado(e);
    } finally {
      mais = false;
    }
  }
  $effect(() => {
    void d.vez;
    untrack(() => void busca());
  });
  onMount(() => {
    // O endereço que o QR da etiqueta abre.
    const [, parte, c] = rota.pedacos;
    const l = rota.parametros.get('lote');
    if (parte === 'pacote' && c) pop = { q: 'pacote', codigo: c, de: origemDe(null) };
    else if (l) pop = { q: 'lote', id: l, de: origemDe(null) };
    if (pop) rota.vai('/vigilancia/esterilizacao', true);
  });
  const estado = (l: Lote): { t: string; tom: string } =>
    l.situacao === 'reprovado' ? { t: 'Reprovado', tom: 'critico' } : l.situacao === 'liberado' ? (l.indicador.biologico === 'incubando' ? { t: 'Liberado, biológico incubando', tom: '' } : { t: 'Liberado', tom: 'feito' }) : { t: !l.indicador.quimico ? 'Falta o indicador' : l.implante && l.indicador.biologico === 'incubando' ? 'Espera o biológico' : 'Falta liberar', tom: 'atencao' };
  const dia = (x: Dia): string => (x === sessao.hoje || x === somaDias(sessao.hoje, -1) ? alta(diaFalado(x, sessao.hoje)) : diaCurto(x));
  const conta = (l: Lote): string => {
    const c = l.conta;
    return [plural(c.total, 'pacote', 'pacotes'), c.pronto && `${c.pronto} ${c.pronto === 1 ? 'pronto' : 'prontos'}`, c.usado && `${c.usado} ${c.usado === 1 ? 'usado' : 'usados'}`, c.vencido && `${c.vencido} ${c.vencido === 1 ? 'vencido' : 'vencidos'}`, c.recolhido && `${c.recolhido} ${c.recolhido === 1 ? 'recolhido' : 'recolhidos'}`].filter(Boolean).join(', ');
  };
</script>

<div class="linha quebra alto">
  <form onsubmit={(e) => { e.preventDefault(); if (/\d+\D+\d+/.test(codigo)) pop = { q: 'pacote', codigo: codigo.trim(), de: origemDe(e.submitter) }; }}>
    <label><span class="so-leitor">Número da etiqueta</span><input class="entrada" inputmode="text" autocomplete="off" placeholder="Número da etiqueta, 214-03" bind:value={codigo} /></label><button class="bt" disabled={!/\d+\D+\d+/.test(codigo)}>Abrir pacote</button>
  </form>
  <span class="cresce"></span>
  {#if autoclaves.length}<button class="bt tinta" disabled={!v} onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}>Começar lote</button>{/if}
</div>
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
{#if v?.itens.length}
  <Tabela nome="Lotes de esterilização" vez={v.itens}>
    {#snippet alto()}<th>Lote</th><th>Quando</th><th class="larga">Método</th><th class="larga">Quem preparou</th><th>Situação</th>{/snippet}
    {#snippet linhas()}
      {#each v!.itens as l (l.id)}
        {const e1 = $derived(estado(l))}
        {const p = $derived(partes(l.quando, sessao.fuso))}
        <tr data-id={l.id} class="toca" onclick={naLinha((e) => (pop = { q: 'lote', id: l.id, de: origemDe(e.target as Element) }))}>
          <td class="um"><button class="nome" onclick={(e) => (pop = { q: 'lote', id: l.id, de: origemDe(e) })}>Lote {l.numero}<span>{conta(l)}</span></button></td>
          <td class="dois apagado">{dia(p.dia)}, {horaDe(l.quando, sessao.fuso)}</td>
          <td class="larga apagado">{l.metodo}</td>
          <td class="larga apagado">{l.por.nome}</td>
          <td class="quatro"><span class={['etiqueta', e1.tom]}>{e1.t}</span></td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
  {#if v.cursor}<button class="bt mais" disabled={mais} onclick={() => busca(true)}>Ver mais</button>{/if}
{:else if v}
  <p class="apoio nada">{autoclaves.length ? 'Comece pelo que vai entrar na autoclave agora. A etiqueta sai do registro, com o lote, a validade e o QR.' : sessao.pode('ConfigurarModulos') ? 'Falta cadastrar a autoclave.' : 'A gerência ainda não cadastrou a autoclave.'}</p>
  {#if !autoclaves.length && sessao.pode('ConfigurarModulos')}<button class="bt tinta" onclick={() => rota.vai('/vigilancia/temperatura?novo=1')}>Cadastrar autoclave</button>{/if}
{:else if !erro}<Osso />{/if}

{#if pop?.q === 'novo' && v}<NovoLote {autoclaves} antes={v.antes} metodos={v.metodos} de={pop.de} onfecha={() => pop?.q === 'novo' && (pop = null)} onfez={(l) => { pop = { q: 'lote', id: l.id, novo: true, de: origemDe(null) }; void d.busca(); }} />
{:else if pop?.q === 'lote'}{#key pop}<PopLote id={pop.id} novo={pop.novo} de={pop.de} onmudou={() => void d.busca()} onpacote={(c, de) => (pop = { q: 'pacote', codigo: c, de })} onfecha={() => pop?.q === 'lote' && (pop = null)} />{/key}
{:else if pop?.q === 'pacote'}{#key pop}<PopPacote codigo={pop.codigo} de={pop.de} onmudou={() => void d.busca()} onlote={(id, de) => (pop = { q: 'lote', id, de })} onfecha={() => pop?.q === 'pacote' && (pop = null)} />{/key}{/if}

<style>
  .alto {
    margin-bottom: 14px;
  }
  form {
    display: flex;
    gap: 6px;
  }
  form .entrada {
    width: 230px;
    min-height: var(--alvo);
  }
  .nada {
    max-width: 520px;
    padding: 12px 0;
  }
  .mais {
    margin-top: 12px;
  }
  @media (max-width: 760px) {
    form,
    form label {
      flex: 1 1 100%;
    }
    form .entrada {
      width: 100%;
    }
    form .bt {
      flex: none;
    }
    .alto > .tinta {
      width: 100%;
      min-height: 52px;
      font-size: 16px;
    }
  }
</style>
