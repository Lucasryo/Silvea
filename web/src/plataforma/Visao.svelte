<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { alta, horaDe } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { codigoDe, fala, ha, milhar, mudou, ORIGENS, quando, type OrigemErro, type Resumo } from './console';
  import { FUSO } from './dados';
  import Dia24 from './Dia24.svelte';
  import Folga from './Folga.svelte';
  import { difere } from './noSite';
  import { posso } from './posso.svelte';
  import { tempoDe } from './sistema';

  /** A primeira tela: uma frase que diz como está, a fila do que pede alguém e o dia passando. */
  const { planos }: { planos: Plano[] } = $props();
  let r = $state.raw<Resumo | null>(null);
  let erro = $state('');
  const olha = (): Promise<void> => le<Resumo>('/plataforma/resumo').then((v) => void ((r = v), (erro = '')), (e: unknown) => void (erro = recado(e)));
  deTempos(olha, 30_000);
  const mal = $derived(r?.incidentes.some((i) => i.nivel === 'mal') ?? false);
  const total = $derived(Object.values(r?.clientes ?? {}).reduce((a, b) => a + b, 0));
  /** Tudo o que espera uma pessoa, numa fila só: o grave primeiro, e cada linha leva aonde se resolve. */
  const fila = $derived.by(() => {
    if (!r) return [];
    const f: { t: string; s: string; h: string; faz: string; tom: string }[] = r.incidentes.map((i) => ({ t: i.titulo, s: `${i.texto} ${i.assumido ? 'Alguém já assumiu.' : `Aberto ${ha(i.abriu_em)}.`}`, h: `alertas/${i.id}`, faz: i.assumido || !posso('operacao') ? 'Acompanhar' : 'Assumir', tom: i.nivel }));
    if (r.erros.voltaram) f.push({ t: `${plural(r.erros.voltaram, 'erro resolvido voltou', 'erros resolvidos voltaram')}`, s: 'Aconteceu de novo depois de marcado como resolvido.', h: 'erros', faz: 'Ver os erros', tom: 'olhar' });
    if (r.erros.novos) f.push({ t: plural(r.erros.novos, 'erro novo em 24 horas', 'erros novos em 24 horas'), s: 'Nunca tinha acontecido antes.', h: 'erros/ordem=novo', faz: 'Ver os novos', tom: 'olhar' });
    const fogem = planos.filter((p) => difere(p)).map((p) => p.nome);
    if (fogem.length) f.push({ t: `${fogem.length > 1 ? 'Os planos' : 'O plano'} ${lista(fogem)} ${fogem.length > 1 ? 'estão diferentes' : 'está diferente'} do site`, s: 'Quem compra pela página de planos conta com uma coisa e recebe outra.', h: 'planos', faz: 'Ver os planos', tom: 'olhar' });
    if (r.pedidos) f.push({ t: plural(r.pedidos, 'pedido de recurso sem resposta', 'pedidos de recurso sem resposta'), s: 'Uma clínica quer usar algo que o plano dela não leva.', h: 'recursos', faz: posso('operacao') ? 'Responder' : 'Ver o pedido', tom: '' });
    if (r.atrasadas) f.push({ t: plural(r.atrasadas, 'mensalidade atrasada', 'mensalidades atrasadas'), s: 'Venceu neste mês e ainda não foi marcada como paga.', h: 'cobranca', faz: 'Ver a cobrança', tom: '' });
    if (r.paradas) f.push({ t: plural(r.paradas, 'clínica parada', 'clínicas paradas'), s: 'Está ativa, e ninguém entra há cinco dias ou mais.', h: 'uso/ordem=parada', faz: 'Ver quem', tom: '' });
    return f;
  });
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
      <div class="cresce"><h2 class={{ mal }}>{mal ? 'Algo precisa de alguém agora.' : r.incidentes.length ? 'No ar, com algo para olhar.' : 'Tudo no ar.'}</h2>
        <p class="diz">{plural(r.hoje.pessoas, 'pessoa', 'pessoas')} de {plural(r.hoje.clinicas, 'clínica', 'clínicas')} usaram a Silvea hoje{r.telas ? `, com ${plural(r.telas, 'tela aberta', 'telas abertas')} agora` : ''}.{#if r.versao}{' '}Versão {r.versao.nome.slice(0, 12)} no ar desde {quando(r.versao.desde).toLowerCase()}.{/if}</p>
        <p class="apoio">{total} clínicas no total{r.clientes.implantacao ? `, ${r.clientes.implantacao} chegando` : ''}{r.clientes.suspensa ? `, ${plural(r.clientes.suspensa, 'suspensa', 'suspensas')}` : ''}.{#if erro} <span class="erro">Sem notícia nova: {erro}</span>{/if}</p>
      </div>
      <a class="folga carta" href="#sistema/disponibilidade" aria-label="Ver a disponibilidade"><Folga f={r.meta} /></a>
    </section>

    <section aria-label="O que pede alguém"><h3>Pede alguém{#if fila.length}<span class="n">{fila.length}</span>{/if}</h3>
      {#if fila.length}<ul class="fila">{#each fila as f, i (f.h + f.t)}<li class={['sobe', f.tom]} style:--i={i}><a href="#{f.h}"><span class="cresce"><b>{f.t}</b><small>{f.s}</small></span><span class="faz">{f.faz}</span></a></li>{/each}</ul>
      {:else}<p class="nada">Nada espera por você agora.</p>{/if}
    </section>

    <Dia24 {planos} />

    <dl class="numeros">{#each NUMEROS as n (n.t)}{const m = $derived(mudou(n.v(r!.antes), n.v(r!.hoje)))}
      <a href="#{n.h}"><dt>{n.t}</dt><dd>{n.d(n.v(r!.hoje))}</dd><small class={{ ruim: m && n.bom && Math.abs(m.d) >= 20 && (n.bom === 'mais' ? m.d < 0 : m.d > 0) }}>{m ? alta(m.t) : 'Ainda sem semana para comparar'}</small></a>{/each}</dl>

    <div class="dois-lados">
      <section class="bandeja"><header><h3 class="cresce">Erros que mais acontecem</h3><a class="bt solto" href="#erros">Ver todos</a></header><div class="miolo solto">
        {#if r.piores.length}<ul class="lista">{#each r.piores as e (e.id)}<li><a href="#erros/{e.id}"><span class="cresce"><b class="corta">{e.titulo}</b><small class="corta">{ORIGENS[e.origem as OrigemErro]}, {e.onde}</small></span><span class="fim"><b>{milhar(e.vezes)}</b><small>{e.clinicas ? plural(e.clinicas, 'clínica', 'clínicas') : ha(e.ultima)}</small></span></a></li>{/each}</ul>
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
  .alto {
    display: flex;
    align-items: center;
    gap: 32px;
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
    flex: none;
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
  .n {
    display: inline-block;
    min-width: 20px;
    margin-left: 8px;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 12px;
    line-height: 20px;
    text-align: center;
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
  section > .nada {
    padding: 0;
  }
  .numeros {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border-block: 1px solid var(--linha);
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
    .alto {
      flex-direction: column;
      align-items: stretch;
      gap: 18px;
    }
    .dois-lados {
      grid-template-columns: minmax(0, 1fr);
    }
    .numeros {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .numeros a:nth-child(3) {
      border-left: 0;
    }
    .numeros a:nth-child(n + 3) {
      border-top: 1px solid var(--linha);
    }
  }
</style>
