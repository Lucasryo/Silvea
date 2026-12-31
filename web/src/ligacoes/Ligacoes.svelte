<script lang="ts">
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Fio from './Fio.svelte';
  import PopLigacao from './PopLigacao.svelte';
  import Registro from './Registro.svelte';
  import { propria, quandoFoi, saudeDe, separa, type Ligacao } from './tipos';

  /** A clínica ligada a outros sistemas: o que está ligado e como vai, no alto; o que dá para ligar, embaixo. */
  const f = new Fonte<{ itens: Ligacao[] }>(() => '/ligacoes');
  deTempos(() => (sessao.tem('api') ? f.olha() : Promise.resolve()), 60_000);
  const parte = $derived(rota.pedacos[1] ?? '');
  /** Os aparelhos têm módulo próprio: a clínica pode ter só eles, sem o resto das ligações. */
  const temApi = $derived(sessao.tem('api')), temImagem = $derived(sessao.tem('imagens'));
  const aba = $derived(parte === 'aparelhos' || !temApi ? 'aparelhos' : parte === 'registro' ? 'registro' : 'todas');
  const v = $derived(separa(f.v?.itens ?? []));
  const aberta = $derived(f.v?.itens.map(propria).find((x) => x.id === parte && x.estado !== 'espera_contrato'));
  const mal = $derived(v.ligadas.filter((x) => x.estado === 'com_problema'));
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  let de = $state.raw<Origem | undefined>();
  const abre = (id: string) => (e: Event): void => {
    de = origemDe(e);
    rota.vai(`/ligacoes/${id}`);
  };
</script>

<Faixa><Abas nome="Ligações" opcoes={[...(temApi ? [{ v: 'todas' as const, t: 'Ligações', ponto: mal.length > 0 }] : []), ...(temImagem ? [{ v: 'aparelhos' as const, t: 'Ligar aparelhos' }] : []), ...(temApi ? [{ v: 'registro' as const, t: 'O que passou' }] : [])]} valor={aba} onmuda={(x) => rota.vai(x === 'todas' ? '/ligacoes' : `/ligacoes/${x}`)} naFaixa /></Faixa>
{#if aba === 'aparelhos'}{#await import('../imagens/Aparelhos.svelte') then { default: Aparelhos }}<Aparelhos />{/await}
{:else if aba === 'registro'}<Registro ligacoes={f.v?.itens ?? []} qual={rota.parametros.get('de')} />
{:else}<div class="pagina">
  <Espera {f} n={6} />
  {#if f.v}
    <p class="frase">{#if mal.length}{mal.length === 1 ? `1 ligação precisa de você: ${mal[0]!.nome}.` : `${mal.length} ligações precisam de você.`} <span>O trabalho segue, e a fila espera.</span>{:else if v.ligadas.length}{plural(v.ligadas.length, 'ligação funcionando', 'ligações funcionando')}. <span>Nenhuma leva prontuário, receita nem exame.</span>{:else}Nada ligado ainda. <span>A Silvea não fala com ninguém de fora sem você mandar.</span>{/if}</p>
    {#if v.ligadas.length}<ul class="ligadas">{#each v.ligadas as l, i (l.id)}<li class="sobe" style:--i={i} style:--d="{300 + i * 140}ms"><button class={{ mal: l.estado === 'com_problema' }} onclick={abre(l.id)}><Fio estado={l.parada ? 'com_problema' : l.estado} /><span class="cresce"><b>{l.nome}</b><small>{#if l.parada}<em>Parada pela Silvea. {l.parada}</em>{:else if l.estado === 'com_problema' && l.saude?.ultimo_erro}<em>{l.saude.ultimo_erro}</em>{:else}{saudeDe(l, quando)}{/if}</small></span><span class="abre">{l.estado === 'com_problema' ? 'Ver o que houve' : 'Abrir'}</span></button></li>{/each}</ul>{/if}
    {#if v.paraLigar.length}<section aria-label="Para ligar"><h2>Para ligar</h2><div class="grupos">{#each v.paraLigar as g (g.t)}<div class="grupo"><h3>{g.t}</h3><ul>{#each g.v as l (l.id)}<li><button onclick={abre(l.id)}><Fio estado="desligada" /><span class="cresce"><b>{l.nome}</b><small>{l.texto}</small></span><span class="abre">{l.id === 'automacao' ? 'Ver como' : 'Ligar'}</span></button></li>{/each}</ul></div>{/each}</div></section>{/if}
    {#if v.esperam.length}<section class="esperam" aria-label="Ainda não dá"><h2>Ainda não dá</h2><ul>{#each v.esperam as l (l.id)}<li><b>{l.nome}</b><span>{l.texto}</span></li>{/each}</ul><p class="apoio">Cada uma depende de um contrato com quem está do outro lado. Quer que alguma venha antes? <a href="/ajuda?assunto=Quero%20ligar" {@attach liga}>Conte para a Silvea</a>.</p></section>{/if}
  {/if}
</div>{/if}
{#if aberta}{#key aberta.id}<PopLigacao l={aberta} {de} onmudou={f.olha} onfecha={() => { de = undefined; if (rota.pedacos[1] === aberta?.id) rota.vai('/ligacoes', true); }} />{/key}{/if}

<style>
  .frase {
    max-width: 60ch;
    margin-bottom: 20px;
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.35;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  h2 {
    margin: 34px 0 6px;
    font-size: 15px;
    font-weight: 600;
  }
  button {
    display: flex;
    align-items: center;
    gap: 18px;
    width: 100%;
    min-height: 60px;
    padding: 10px 14px;
    text-align: left;
  }
  button:hover,
  button:focus-visible {
    background: var(--nevoa);
  }
  button b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.4;
  }
  em {
    color: var(--atencao);
    font-style: normal;
  }
  .abre {
    flex: none;
    color: var(--tinta-2);
    font-weight: 500;
  }
  button:hover .abre {
    color: var(--tinta);
  }
  .ligadas {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    overflow: hidden;
  }
  .ligadas li + li {
    border-top: 1px solid var(--linha);
  }
  .ligadas .mal {
    background: var(--atencao-suave);
  }
  .grupo {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    border-top: 1px solid var(--linha);
  }
  h3 {
    padding: 21px 0 0;
    color: var(--tinta-2);
    font-weight: 500;
  }
  .grupo li + li {
    border-top: 1px solid var(--linha);
  }
  .esperam li {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    padding: 11px 0;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  .esperam b {
    padding-right: 12px;
    font-weight: 500;
  }
  .esperam p {
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  .esperam a {
    color: var(--tinta);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  @media (max-width: 760px) {
    .grupo,
    .esperam li {
      grid-template-columns: 1fr;
      gap: 2px;
    }
    h3 {
      padding-top: 12px;
    }
    button {
      gap: 14px;
      padding-inline: 12px;
    }
    .grupo button {
      padding-inline: 0;
    }
    .grupo :global(svg) {
      display: none;
    }
  }
</style>
