<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { alta, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import type { Assinantes } from './assinaturas';
  import { codigoDe, fala, ha, milhar, mudou, quando, type Resumo } from './console';
  import { FUSO } from './dados';
  import Dia24 from './Dia24.svelte';
  import { nomeMes, type Financeiro, type Implantacao } from './empresa';
  import { tituloDe } from './explica';
  import Folga from './Folga.svelte';
  import { espera } from './manha';
  import { posso } from './posso.svelte';
  import { tempoDe } from './sistema';
  import type { Venda } from './venda';

  /** A primeira tela, na ordem de quem abre o painel de manhã: o que pede alguém, o dinheiro do mês, e só depois a máquina. */
  const { planos }: { planos: Plano[] } = $props();
  let r = $state.raw<Resumo | null>(null);
  let erro = $state('');
  const olha = (): Promise<void> => le<Resumo>('/plataforma/resumo').then((v) => void ((r = v), (erro = '')), (e: unknown) => void (erro = recado(e)));
  deTempos(olha, 30_000);
  // O que muda poucas vezes por dia não precisa ser perguntado a cada meio minuto.
  const venda = new Fonte<Venda>(() => '/plataforma/venda');
  const assinam = new Fonte<Assinantes>(() => '/plataforma/assinaturas');
  const chegando = new Fonte<Implantacao>(() => '/plataforma/implantacao');
  const dinheiro = new Fonte<Financeiro>(() => '/plataforma/financeiro');
  deTempos(() => Promise.all([venda, assinam, chegando, dinheiro].map((f) => f.olha())), 300_000);
  const mal = $derived(r?.incidentes.some((i) => i.nivel === 'mal') ?? false);
  const total = $derived(Object.values(r?.clientes ?? {}).reduce((a, b) => a + b, 0));
  const fila = $derived(r ? espera({ r, planos, venda: venda.v, assinantes: assinam.v?.itens ?? [], chegando: chegando.v?.itens ?? [] }, posso) : []);
  const mes = $derived(dinheiro.v?.meses.at(-1));
  const proximo = $derived(dinheiro.v?.previsao[0]);
  const NUMEROS: { t: string; v: (s: Resumo['hoje']) => number; d: (n: number) => string; h: string; bom?: 'mais' | 'menos' }[] = [
    { t: 'Pessoas usando', v: (s) => s.pessoas, d: milhar, h: 'uso', bom: 'mais' },
    { t: 'Pedidos em 24 horas', v: (s) => s.pedidos, d: milhar, h: 'registros' },
    { t: 'Falhas em 24 horas', v: (s) => s.falhas, d: milhar, h: 'registros/nivel=erro', bom: 'menos' },
    { t: 'Resposta da maioria', v: (s) => s.p95_ms, d: tempoDe, h: 'sistema/rotas', bom: 'menos' },
  ];
</script>

<div class="pagina-p tudo">
  {#if erro && !r}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>
  {:else if !r}<Osso n={8} />
  {:else}
    <section class="alto">
      <h2 class={{ mal }}>{mal ? 'Algo precisa de você agora.' : fila.length ? `${plural(fila.length, 'coisa pede', 'coisas pedem')} você.` : 'Nada espera por você.'}</h2>
      <p class="diz">{plural(r.hoje.pessoas, 'pessoa', 'pessoas')} de {plural(r.hoje.clinicas, 'clínica', 'clínicas')} usaram a Silvea hoje. {total} clínicas no total{r.clientes.implantacao ? `, ${r.clientes.implantacao} chegando` : ''}{r.clientes.a_pagar ? `, ${r.clientes.a_pagar} no primeiro pagamento` : ''}{r.clientes.suspensa ? `, ${plural(r.clientes.suspensa, 'suspensa', 'suspensas')}` : ''}.{#if erro} <span class="erro">Sem notícia nova: {erro}</span>{/if}</p>
    </section>

    {#if fila.length}<section aria-label="O que pede você"><ul class="fila">{#each fila as f, i (f.h + f.t)}<li class={['sobe', f.tom]} style:--i={i}><a href="#{f.h}"><span class="cresce"><b>{f.t}</b><small>{f.s}</small></span><span class="faz">{f.faz}</span></a></li>{/each}</ul></section>{/if}

    {#if mes}<section><h3>O dinheiro de {nomeMes(mes.mes)}</h3><dl class="numeros tres">
      <a href="#cobranca"><dt>Entrou</dt><dd>{reais(mes.recebido)}</dd><small>{mes.gasto ? `Gastos do mês: ${reais(mes.gasto)}` : 'Mensalidades já pagas'}</small></a>
      <a href="#cobranca"><dt>Falta entrar</dt><dd>{reais(dinheiro.v!.hoje.a_receber + dinheiro.v!.hoje.atrasado)}</dd><small class={{ ruim: dinheiro.v!.hoje.atrasado > 0 }}>{dinheiro.v!.hoje.atrasado ? `${reais(dinheiro.v!.hoje.atrasado)} já ${dinheiro.v!.hoje.atrasado === 100 ? 'venceu' : 'venceram'}` : 'Nada atrasado'}</small></a>
      {#if proximo}<a href="#receita/adiante"><dt>Vai entrar em {nomeMes(proximo.mes)}</dt><dd>{reais(proximo.certo)}</dd><small>Com quem já está hoje</small></a>{/if}</dl></section>
    {:else if dinheiro.erro}<p class="erro" role="alert">{dinheiro.erro} <button class="bt link" onclick={dinheiro.olha}>Tentar de novo</button></p>{/if}

    <section class="maquina"><div class="cresce"><h3>O sistema</h3><p class="apoio">{r.incidentes.length ? 'No ar, com algo para olhar' : 'Tudo no ar'}{r.telas ? `, com ${plural(r.telas, 'tela aberta', 'telas abertas')} agora` : ''}.{#if r.versao}{' '}Versão {r.versao.nome.slice(0, 12)} desde {quando(r.versao.desde).toLowerCase()}.{/if}</p></div>
      <a class="folga carta" href="#sistema/disponibilidade" aria-label="Ver a disponibilidade"><Folga f={r.meta} /></a></section>

    <Dia24 {planos} />

    <dl class="numeros">{#each NUMEROS as n (n.t)}{const m = $derived(mudou(n.v(r!.antes), n.v(r!.hoje)))}
      <a href="#{n.h}"><dt>{n.t}</dt><dd>{n.d(n.v(r!.hoje))}</dd><small class={{ ruim: m && n.bom && Math.abs(m.d) >= 20 && (n.bom === 'mais' ? m.d < 0 : m.d > 0) }}>{m ? alta(m.t) : 'Ainda sem semana para comparar'}</small></a>{/each}</dl>

    <div class="dois-lados">
      <section class="bandeja"><header><h3 class="cresce">Erros que mais acontecem</h3><a class="bt solto" href="#erros">Ver todos</a></header><div class="miolo solto">
        {#if r.piores.length}<ul class="lista">{#each r.piores as e (e.id)}<li><a href="#erros/{e.id}"><span class="cresce"><b class="corta">{tituloDe(e)}</b><small class="corta">{e.titulo}</small></span><span class="fim"><b>{milhar(e.vezes)}</b><small>{e.clinicas ? plural(e.clinicas, 'clínica', 'clínicas') : ha(e.ultima)}</small></span></a></li>{/each}</ul>
        {:else}<p class="nada">Nenhum erro aberto em 24 horas.</p>{/if}
      </div></section>
      <section class="bandeja"><header><h3 class="cresce">O que a equipe mudou</h3><a class="bt solto" href="#auditoria">Ver a auditoria</a></header><div class="miolo solto">
        {#if r.fatos.length}<ul class="lista">{#each r.fatos as f (f.id)}<li><span class="fato"><span class="cresce">{fala(f, planos)}</span><small title={codigoDe(f.id)}>{ha(f.quando) === 'agora' ? 'agora' : Date.now() - Date.parse(f.quando) < 86_400_000 ? horaDe(f.quando, FUSO) : ha(f.quando)}</small></span></li>{/each}</ul>
        {:else}<p class="nada">Nada mudou ainda.</p>{/if}
      </div></section>
    </div>
  {/if}
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
    max-width: 1320px;
    padding-top: 28px;
  }
  .maquina {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 32px;
    padding-top: 24px;
    border-top: 1px solid var(--linha);
  }
  .maquina .cresce {
    min-width: 220px;
  }
  .maquina h3 {
    margin-bottom: 2px;
  }
  h2 {
    font-size: clamp(26px, 3.2vw, 38px);
    font-weight: 600;
    letter-spacing: -0.035em;
    line-height: 1.1;
  }
  .mal {
    color: var(--critico);
  }
  .diz {
    max-width: 60ch;
    margin: 10px 0 6px;
    font-size: 16px;
    line-height: 1.5;
  }
  .folga {
    max-width: 100%;
    padding: 14px 20px 14px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .bandeja h3 {
    margin: 0;
    font-size: 13.5px;
  }
  .fila {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .fila li + li {
    border-top: 1px solid var(--linha);
  }
  .fila a {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 60px;
    padding: 9px 16px;
    transition: background-color 140ms;
  }
  .fila a:hover,
  .lista a:hover {
    background: var(--nevoa);
  }
  .fila b,
  .lista b {
    display: block;
    font-weight: 600;
  }
  .fila .mal b {
    color: var(--critico);
  }
  .fila .mal {
    background: var(--critico-suave);
  }
  .fila .olhar b {
    color: var(--atencao);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .faz {
    flex: none;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 5px;
  }
  .nada {
    padding: 14px;
    color: var(--tinta-2);
  }
  .numeros {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border-block: 1px solid var(--linha);
  }
  .tres {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .numeros a {
    padding: 16px 18px;
    transition: background-color 140ms;
  }
  .numeros a:hover {
    background: var(--nevoa);
  }
  .numeros a + a {
    border-left: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    margin: 2px 0;
    font-size: 26px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .ruim {
    color: var(--atencao);
    font-weight: 550;
  }
  .dois-lados {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .miolo.solto {
    padding: 0;
    overflow: hidden;
  }
  .lista li + li {
    border-top: 1px solid var(--linha);
  }
  .lista a,
  .fato {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    padding: 7px 14px;
  }
  .lista .cresce,
  .fila .cresce {
    min-width: 0;
  }
  .lista small.corta {
    display: block;
  }
  .fim {
    flex: none;
    text-align: right;
  }
  .fato small {
    flex: none;
  }
  @media (max-width: 1000px) {
    .dois-lados {
      grid-template-columns: minmax(0, 1fr);
    }
    .numeros:not(.tres) {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .numeros:not(.tres) a:nth-child(3) {
      border-left: 0;
    }
    .numeros:not(.tres) a:nth-child(n + 3) {
      border-top: 1px solid var(--linha);
    }
  }
  @media (max-width: 760px) {
    .tres {
      grid-template-columns: minmax(0, 1fr);
    }
    .tres a {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      align-items: baseline;
      padding: 10px 4px;
    }
    .tres a + a {
      border-top: 1px solid var(--linha);
      border-left: 0;
    }
    .tres dd {
      grid-row: span 2;
      font-size: 21px;
    }
  }
</style>
