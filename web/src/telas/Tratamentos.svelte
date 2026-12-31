<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import PopSessoes from '../areas/sessoes/PopSessoes.svelte';
  import { faltaOuFaz } from '../areas/tempo';
  import type { Tratamento } from '../areas/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { busca as com, le, recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import { telefone } from '../pacientes/diz';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';

  /** Quem está em tratamento e em que ponto. O fim do tratamento e o sumiço são as duas coisas que pedem alguém. */
  type Situacao = Tratamento['situacao'];
  interface Andamento { id: Id; paciente: { id: Id; nome: string }; telefone: string | null; /** Vazio para quem não lê prontuário. */ nome: string | null; area: string | null; profissional: { id: Id; nome: string } | null; total: number; feitas: number; faltas: number; restam: number; ultima: Instante | null; situacao: Situacao; meu: boolean; versao: number }
  const SUMIU = 14;
  /** Mais casas que isto não se contam no olho: a fila vira um traço só. */
  const CASAS = 20;
  /** Quem trabalha sozinho não tem de quem separar: todos são dele. */
  const atende = !pal.sozinho && Boolean(sessao.eu?.usuario.profissional_id) && sessao.pode('EditarProntuario');
  const abreSessoes = sessao.pode('VerProntuario');
  const marca = sessao.pode('EditarAgenda');
  let situacao = $state<Situacao>('andando');
  let meus = $state(atende);
  let l = $state.raw<Andamento[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ x: Andamento; de: Origem } | null>(null);
  let n = 0;
  const pagina = (c: string | null): Promise<{ itens: Andamento[]; cursor: string | null }> => le(`/tratamentos${com({ situacao, meus: meus ? 'true' : null, cursor: c })}`);
  /** Com `mais`, soma uma página. Sem, lê de novo tudo que já estava aberto: marcar uma sessão não encurta a lista. */
  async function busca(mais = false): Promise<void> {
    const v = ++n, quero = mais ? 0 : (l?.length ?? 0);
    indo = true;
    try {
      let r = await pagina(mais ? cursor : null);
      const itens = [...(mais ? (l ?? []) : []), ...r.itens];
      while (r.cursor && itens.length < quero && v === n) {
        r = await pagina(r.cursor);
        itens.push(...r.itens);
      }
      if (v !== n) return;
      l = itens;
      cursor = r.cursor;
      erro = '';
    } catch (e) {
      if (v === n) erro = recado(e);
    }
    if (v === n) indo = false;
  }
  function troca(s: Situacao, so: boolean): void {
    situacao = s;
    meus = so;
    l = null;
    cursor = null;
    void busca();
  }
  onMount(() => {
    void busca();
    return vigia(['tratamento'], () => void busca());
  });
  const faz = (q: Instante): number => Math.round((Date.parse(sessao.hoje) - Date.parse(partes(q, sessao.fuso).dia)) / 86_400_000);
  const sumiu = (x: Andamento): boolean => x.situacao === 'andando' && x.restam > 0 && x.ultima !== null && faz(x.ultima) > SUMIU;
  const veio = (x: Andamento): string => (!x.ultima ? 'ainda não começou' : sumiu(x) ? `não vem ${faltaOuFaz(partes(x.ultima, sessao.fuso).dia, sessao.hoje)}` : faltaOuFaz(partes(x.ultima, sessao.fuso).dia, sessao.hoje));
  const fim = (x: Andamento): string => (x.situacao !== 'andando' ? '' : x.restam <= 0 ? 'fez todas, falta encerrar' : x.restam === 1 ? 'só falta a última' : '');
  const conta = (x: Andamento): string => `${x.feitas} de ${x.total}`;
  const abre = (x: Andamento, e: Event): void => {
    if (abreSessoes) pop = { x, de: origemDe(e) };
    else rota.vai(`/pacientes/${x.paciente.id}`);
  };
  const VAZIO: Record<Situacao, { t: string; d: string }> = {
    andando: { t: 'Ninguém em tratamento', d: 'O tratamento nasce no atendimento, em Sessões. Dali em diante ele aparece aqui, com quem está acabando primeiro.' },
    parado: { t: 'Nenhum tratamento parado', d: 'Quando alguém interrompe antes do fim, fica aqui com as sessões guardadas, pronto para retomar.' },
    terminado: { t: 'Nenhum tratamento terminado', d: 'Quem fizer todas as sessões aparece aqui.' },
  };
</script>

<h1 class="so-leitor">Tratamentos</h1>
<Faixa>
  <Abas nome="Quais tratamentos" opcoes={[{ v: 'andando', t: 'Andando' }, { v: 'parado', t: 'Parados' }, { v: 'terminado', t: 'Terminados' }]} valor={situacao} onmuda={(s) => troca(s, meus)} naFaixa />
  <span class="cresce"></span>
  {#if atende}<button class="pilula" aria-pressed={meus} onclick={() => troca(situacao, !meus)}>Só os meus</button>{/if}
</Faixa>
<div class="pagina pilha">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !l}{#if !erro}<Osso n={8} alto={52} />{/if}
  {:else if !l.length}
    <div class="vazia"><h2>{VAZIO[situacao].t}{meus ? ' com você' : ''}</h2><p class="apoio">{VAZIO[situacao].d}</p>{#if meus}<button class="bt" onclick={() => troca(situacao, false)}>Ver os da clínica toda</button>{/if}</div>
  {:else}
    <div class="lista"><Tabela nome="Tratamentos" vez="{situacao}{meus}">
      {#snippet alto()}<th>Quem</th><th>Sessões</th><th>Última vez</th>{#if !meus}<th class="larga">Com quem</th>{/if}{#if marca}<th class="larga">Telefone</th><th></th>{/if}{/snippet}
      {#snippet linhas()}
        {#each l ?? [] as x (x.id)}
          <tr class="toca" data-id={x.id} onclick={naLinha((e) => abre(x, e))}>
            <td class="um"><button class="nome" onclick={(e) => abre(x, e)}>{x.paciente.nome}{#if x.nome}<small>{x.nome}</small>{/if}</button></td>
            <td class="inteira"><div class="ponto">
              {#if x.total <= CASAS}<span class="casas" aria-hidden="true">{#each { length: x.total } as _, i (i)}<i class={{ feita: i < x.feitas, vez: i === x.feitas && x.situacao === 'andando' }}></i>{/each}</span>
              {:else}<span class="traco" aria-hidden="true" style:--p="{(Math.min(x.feitas, x.total) / x.total) * 100}%"><i class={{ vez: x.situacao === 'andando' && x.restam > 0 }}></i></span>{/if}
              <span class="conta"><b>{conta(x)}</b>{#if x.faltas}<small>{plural(x.faltas, 'falta', 'faltas')}</small>{/if}</span>
              {#if fim(x)}<span class="etiqueta atencao">{fim(x)}</span>{/if}
            </div></td>
            <td class="quatro">{#if x.ultima && !sumiu(x)}<span class="veio">veio{' '}</span>{/if}<span class={{ sumiu: sumiu(x), vago: !x.ultima }}>{veio(x)}</span></td>
            {#if !meus}<td class="larga apagado">{x.profissional?.nome ?? 'sem profissional'}</td>{/if}
            {#if marca}<td class="larga">{#if x.telefone}<a href="tel:{x.telefone.replace(/[^\d+]/g, '')}">{telefone(x.telefone)}</a>{:else}<span class="vago">sem telefone</span>{/if}</td>
              <td class="acao dois">{#if situacao !== 'terminado'}<button class="bt" aria-label="Marcar horário para {x.paciente.nome}" onclick={() => { pedidos.marcar = { paciente: x.paciente }; rota.vai('/agenda'); }}>Marcar</button>{/if}</td>{/if}
          </tr>
        {/each}
      {/snippet}
    </Tabela></div>
    {#if cursor}<button class="bt" disabled={indo} onclick={() => busca(true)}>Mostrar mais</button>{/if}
  {/if}
</div>

{#if pop}{#key pop}<PopSessoes paciente={pop.x.paciente.id} nome={pop.x.paciente.nome} atendimento={null} de={pop.de} onfecha={() => (pop = null)} onmudou={() => void busca()} />{/key}{/if}

<style>
  .nome {
    text-align: left;
  }
  .nome small {
    display: block;
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    text-overflow: ellipsis;
  }
  .ponto {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .casas {
    display: flex;
    gap: 3px;
  }
  .casas i {
    width: 9px;
    height: 16px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px;
  }
  .casas .feita {
    border-color: var(--feito);
    background: var(--feito);
  }
  .casas .vez {
    border-color: var(--cor-funda);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .traco {
    position: relative;
    width: 180px;
    height: 16px;
    overflow: hidden;
    border: 1px solid var(--linha-forte);
    border-radius: 3px;
    background: linear-gradient(var(--feito), var(--feito)) no-repeat 0 / var(--p) 100%;
  }
  .traco .vez {
    position: absolute;
    inset: 0 auto 0 var(--p);
    width: 5px;
    background: var(--cor);
  }
  .conta b {
    font-weight: 600;
  }
  .conta small {
    margin-left: 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .sumiu {
    color: var(--atencao);
    font-weight: 600;
  }
  .vago {
    color: var(--tinta-3);
  }
  /* No celular não há cabeçalho de coluna para dizer do que é a data. */
  @media (min-width: 761px) {
    .veio {
      display: none;
    }
  }
  @media (max-width: 760px) {
    .lista tr.toca td.inteira {
      padding: 4px 0 2px 12px;
      grid-row: 2;
    }
    .lista tr.toca td.quatro {
      grid-area: 3 / 1 / 4 / -1;
      padding-left: 12px;
      text-align: left;
    }
    .ponto {
      flex-wrap: wrap;
      gap: 4px 10px;
    }
    .casas i {
      width: 8px;
    }
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 6px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .vazia .bt {
    margin-top: 8px;
  }
</style>
