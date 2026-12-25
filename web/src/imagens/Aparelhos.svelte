<script lang="ts">
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Parear from './Parear.svelte';
  import PopLigado, { type Coisa } from './PopLigado.svelte';
  import SemDono from './SemDono.svelte';
  import { tipoDe } from './regra';
  import type { Aparelho, Ponte, Teste, Tela } from './tipos';

  /**
   * O caminho da imagem, desenhado: aparelho, Ponte, prontuário. Cada fio diz se está passando, e o que falta em cada
   * ponta se resolve tocando nela.
   */
  const f = new Fonte<Tela>(() => '/imagens/aparelhos');
  deTempos(f.olha, 20_000);
  onMount(() => vigia(['aparelho'], () => void f.olha()));
  type Aberto = { q: 'parear'; de: Origem } | { q: 'sem'; de: Origem } | { q: 'coisa'; c: Coisa; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  let indo = $state('');
  const v = $derived(f.v);
  /** A Ponte bate a cada 30 segundos. Passou de dois minutos calada, está fora. */
  const noAr = (p: Ponte): boolean => Boolean(p.vista_em && sessao.agora - Date.parse(p.vista_em) < 120_000);
  const viva = $derived(v?.pontes.find(noAr));
  const esperam = $derived(v?.aparelhos.filter((a) => a.situacao === 'esperando') ?? []);
  const aceitos = $derived(v?.aparelhos.filter((a) => a.situacao === 'aceito') ?? []);
  const recusados = $derived(v?.aparelhos.filter((a) => a.situacao === 'recusado') ?? []);
  function quando(q: string | null): string {
    if (!q) return 'Ainda não mandou nada';
    const s = (sessao.agora - Date.parse(q)) / 1000;
    if (s < 120) return 'Falou agora há pouco';
    if (s < 3600) return `Falou há ${Math.round(s / 60)} min`;
    return `Falou ${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)} às ${horaDe(q, sessao.fuso)}`;
  }
  const saude = (a: Aparelho): string => a.erro ?? `${quando(a.visto_em)}${a.recebidos ? `, ${plural(a.recebidos, 'imagem', 'imagens')} até hoje` : ''}`;
  const testando = (t: Teste | null): boolean => Boolean(t && t.certo === null && sessao.agora - Date.parse(t.pedido_em) < 90_000);
  const doTeste = (t: Teste | null): string => (!t ? '' : testando(t) ? 'A Ponte está testando. Leva até meio minuto.' : (t.texto ?? 'A Ponte não respondeu ao teste. Veja se ela está no ar.'));
  async function manda(id: string, metodo: 'POST' | 'PATCH', caminho: string, corpo: unknown, dito = ''): Promise<void> {
    if (indo) return;
    indo = id;
    try {
      f.v = await pede<Tela>(metodo, caminho, corpo);
      if (dito) avisos.mostra(dito);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) void f.olha();
    }
    indo = '';
  }
  /** Aceitar prende o aparelho ao endereço que está na tela. Sem endereço nenhum, a pessoa diz qual é antes. */
  function decide(a: Aparelho, situacao: 'aceito' | 'recusado', de: Origem): void {
    const ip = a.ip ?? a.visto_ip;
    if (situacao === 'aceito' && !ip) pop = { q: 'coisa', c: { q: 'aparelho', a, aceita: true }, de };
    else void manda(a.id, 'PATCH', `/imagens/aparelhos/${a.id}`, { versao: a.versao, situacao, ...(situacao === 'aceito' ? { ip } : {}) }, situacao === 'aceito' ? `${a.nome} já pode mandar, só de ${ip}.` : `${a.nome} não entra.`);
  }
  /** O roteador deu outro número para o aparelho, ou é outra máquina com o nome dele. Quem confere é gente. */
  const mudouDeLugar = (a: Aparelho): boolean => a.situacao === 'aceito' && Boolean(a.ip && a.visto_ip && a.ip !== a.visto_ip);
  const testa = (tipo: 'aparelho' | 'pacs', id: string): Promise<void> => manda(id, 'POST', '/imagens/testar', { tipo, alvo_id: id });
  const abre = (c: Coisa) => (e: Event): void => void (pop = { q: 'coisa', c, de: origemDe(e) });
</script>

{#snippet teste(t: Teste | null)}{#if t && sessao.agora - Date.parse(t.pedido_em) < 300_000}<small class={['teste', { certo: t.certo, falhou: t.certo === false }]} aria-live="polite">{doTeste(t)}</small>{/if}{/snippet}

<div class="pagina">
  <Espera {f} n={5} />
  {#if v}
    <p class="frase">
      {#if !v.pontes.length}Ligue os aparelhos à Silvea. <span>O exame sai do aparelho e entra sozinho na ficha certa.</span>
      {:else if !viva}A Ponte está fora do ar. <span>As imagens esperam no computador dela e entram quando ele voltar.</span>
      {:else if esperam.length}{plural(esperam.length, 'aparelho novo quer', 'aparelhos novos querem')} entrar. <span>Confira o nome na tela dele antes de aceitar.</span>
      {:else if aceitos.length}Tudo passando. <span>{plural(aceitos.length, 'aparelho ligado', 'aparelhos ligados')}{viva.fila ? `, ${plural(viva.fila, 'imagem', 'imagens')} a caminho` : ''}.</span>
      {:else}A Ponte está no ar. <span>Agora ponha os dados dela no menu do aparelho e mande um teste de lá.</span>{/if}
    </p>
    {#if v.sem_dono}<button class="sem" onclick={(e) => (pop = { q: 'sem', de: origemDe(e) })}><b class="cresce">{plural(v.sem_dono, 'exame chegou', 'exames chegaram')} sem dono</b><span>Dizer de quem é</span></button>{/if}

    <div class={['mapa', { viva }]}>
      <section aria-label="Aparelhos" class="lado">
        <h2>Aparelhos</h2>
        <ul>
          {#each [...esperam, ...aceitos] as a, i (a.id)}
            <li class={['sobe', a.situacao, { passa: viva && a.situacao === 'aceito' && !a.erro, mal: a.erro }]} style:--i={i}>
              <button class="abre" onclick={abre({ q: 'aparelho', a })}><b class="corta">{a.nome}</b><small>{a.situacao === 'esperando' ? `Chama-se ${a.ae} na rede${a.visto_ip ? `, em ${a.visto_ip}` : ''}` : `${a.modalidade ? `${tipoDe(a.modalidade)}. ` : ''}${saude(a)}`}</small></button>
              {#if mudouDeLugar(a)}<small class="teste falhou">Alguém com este nome chamou de {a.visto_ip}, e ele está preso a {a.ip}. Confira o endereço na tela do aparelho.</small>{/if}
              {@render teste(a.teste)}
              <p class="acoes">{#if a.situacao === 'esperando'}<button class="bt tinta" disabled={indo === a.id} onclick={(e) => decide(a, 'aceito', origemDe(e))}>Aceitar</button><button class="bt" disabled={indo === a.id} onclick={(e) => decide(a, 'recusado', origemDe(e))}>Não é nosso</button>{:else}<button class="bt" disabled={!viva || indo === a.id || testando(a.teste)} onclick={() => testa('aparelho', a.id)}>Testar</button>{#if mudouDeLugar(a)}<button class="bt" disabled={indo === a.id} onclick={(e) => decide({ ...a, ip: a.visto_ip }, 'aceito', origemDe(e))}>É ele, usar {a.visto_ip}</button>{/if}{/if}</p>
            </li>
          {/each}
          {#each v.pastas as p (p.id)}
            <li class={['sobe', { passa: viva }]}><button class="abre" onclick={abre({ q: 'pasta', p })}><b class="corta">Pasta vigiada</b><small class="caminho">{p.caminho}</small></button></li>
          {/each}
        </ul>
        {#if !esperam.length && !aceitos.length && !v.pastas.length}<p class="apoio">{viva ? 'Nenhum aparelho falou ainda. Quando um bater na porta, ele aparece aqui pedindo para entrar.' : 'Ultrassom, raio-x, tomógrafo, endoscópio, ECG. Eles aparecem aqui sozinhos depois que a Ponte ligar.'}</p>{/if}
        <p class="mais"><button class="bt" onclick={abre({ q: 'aparelho', a: null })}>Cadastrar à mão</button><button class="bt" onclick={abre({ q: 'pasta', p: null })}>Pasta vigiada</button></p>
        {#if recusados.length}<details><summary>{plural(recusados.length, 'recusado', 'recusados')}</summary><ul>{#each recusados as a (a.id)}<li class="recusado"><b>{a.nome}</b><button class="bt" onclick={(e) => decide(a, 'aceito', origemDe(e))}>Aceitar agora</button></li>{/each}</ul></details>{/if}
      </section>

      <section aria-label="A Ponte" class="meio">
        <h2>Ponte</h2>
        {#each v.pontes as p (p.id)}
          <article class={{ fora: !noAr(p) }}>
            <button class="abre" onclick={abre({ q: 'ponte', p })}><span class="gota" aria-hidden="true"></span><b>{p.maquina}</b><small>{noAr(p) ? 'No ar' : p.vista_em ? `Fora do ar. ${quando(p.vista_em)}` : 'Ainda não falou'}{p.fila ? `, ${plural(p.fila, 'imagem na fila', 'imagens na fila')}` : ''}</small></button>
            {#if noAr(p)}<dl><dt>Nome (AE title)</dt><dd>{p.escuta.ae ?? v.ajustes.ae}</dd><dt>Endereço</dt><dd>{p.escuta.ip ?? 'veja na Ponte'}</dd><dt>Porta</dt><dd>{p.escuta.porta ?? v.ajustes.porta}</dd></dl><small class="apoio">É o que o menu do aparelho pede, no envio de imagem e na lista de pacientes.</small>{/if}
          </article>
        {:else}<p class="apoio">Um programa pequeno, num computador que fica ligado perto dos aparelhos. Nada se abre na internet da clínica.</p>{/each}
        <p class="mais"><button class={['bt', { tinta: !v.pontes.length }]} onclick={(e) => (pop = { q: 'parear', de: origemDe(e) })}>{v.pontes.length ? 'Ligar outro computador' : 'Ligar um computador'}</button>{#if v.pontes.length}<button class="bt solto" onclick={abre({ q: 'ajustes' })}>Ajustes</button>{/if}</p>
      </section>

      <section aria-label="Para onde vai" class="lado fim">
        <h2>Para onde vai</h2>
        <ul>
          <li class={['sobe', { passa: viva }]}><div class="abre"><b>Prontuário</b><small>Na ficha certa, pelo número do pedido</small></div></li>
          {#each v.pacs as p, i (p.id)}
            <li class={['sobe', { passa: viva && p.certo, mal: p.certo === false }]} style:--i={i + 1}>
              <button class="abre" onclick={abre({ q: 'pacs', p })}><b class="corta">{p.nome}</b><small>{p.certo === false ? (p.erro ?? 'Não está respondendo') : p.certo ? 'Recebe uma cópia de tudo' : 'Ainda não testado'}</small></button>
              {@render teste(p.teste)}
              <p class="acoes"><button class="bt" disabled={!viva || indo === p.id || testando(p.teste)} onclick={() => testa('pacs', p.id)}>Testar</button></p>
            </li>
          {/each}
        </ul>
        <p class="mais"><button class="bt" onclick={abre({ q: 'pacs', p: null })}>Copiar para um PACS</button></p>
      </section>
    </div>
  {/if}
</div>

{#if pop?.q === 'parear'}<Parear de={pop.de} pontes={v?.pontes ?? []} onolha={f.olha} onfecha={() => (pop = null)} />
{:else if pop?.q === 'sem'}<SemDono de={pop.de} onfecha={() => (pop = null)} onmudou={() => void f.olha()} />
{:else if pop?.q === 'coisa' && v}<PopLigado c={pop.c} tela={v} de={pop.de} onmudou={(t) => (t ? (f.v = t) : void f.olha())} onfecha={() => (pop = null)} />{/if}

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
    margin-bottom: 10px;
    font-size: 15px;
  }
  .mapa {
    --vao: 72px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(210px, 260px) minmax(0, 1fr);
    gap: var(--vao);
    align-items: start;
  }
  .mapa li,
  .meio article {
    position: relative;
    padding: 12px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .mapa li + li,
  .meio article + article {
    margin-top: 10px;
  }
  .mapa li.esperando {
    border-color: var(--cor);
    background: var(--suave);
  }
  .mapa li.mal,
  .fora {
    border-color: var(--atencao);
  }
  .mal small,
  .fora small {
    color: var(--atencao);
  }
  /* O fio até a Ponte. Tracejado enquanto nada passa; inteiro, com a gota andando, quando passa. */
  .lado > ul > li::after {
    content: '';
    position: absolute;
    top: 28px;
    left: 100%;
    width: var(--vao);
    height: 0;
    border-top: 2px dashed var(--linha-forte);
  }
  .fim > ul > li::after {
    right: 100%;
    left: auto;
  }
  .lado > ul > li.passa::after {
    border-top: 2px solid var(--tinta-3);
  }
  .lado > ul > li.passa::before {
    content: '';
    position: absolute;
    z-index: 1;
    top: 24px;
    left: 100%;
    width: 10px;
    height: 10px;
    border-radius: 50% 2px 50% 50%;
    background: var(--cor);
    rotate: 45deg;
    animation: corre 2.6s var(--curva) infinite;
    animation-delay: calc(var(--i, 0) * 340ms);
  }
  .fim > ul > li.passa::before {
    left: calc(var(--vao) * -1);
  }
  @keyframes corre {
    from {
      translate: 0;
      opacity: 0;
    }
    20%,
    80% {
      opacity: 1;
    }
    to {
      translate: calc(var(--vao) - 10px);
      opacity: 0;
    }
  }
  .abre {
    display: block;
    width: 100%;
    text-align: left;
  }
  .abre b {
    display: block;
    font-weight: 600;
  }
  button.abre:hover b {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }
  .acoes,
  .mais {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .teste {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--linha);
    color: var(--tinta);
  }
  .falhou {
    color: var(--atencao);
  }
  .meio article {
    padding: 16px;
  }
  .meio .abre {
    position: relative;
    padding-left: 26px;
  }
  .gota {
    position: absolute;
    top: 3px;
    left: 0;
    width: 14px;
    height: 14px;
    border-radius: 50% 2px 50% 50%;
    background: var(--cor);
    rotate: -45deg;
    animation: bate 3s var(--curva) infinite;
  }
  .fora .gota {
    border: 2px solid var(--atencao);
    background: none;
    animation: none;
  }
  @keyframes bate {
    12% {
      scale: 1.3;
    }
    30% {
      scale: 1;
    }
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    margin: 12px 0 6px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    margin: 0;
    font-weight: 600;
    text-align: right;
    user-select: all;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  .sem {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: var(--alvo-g);
    margin-bottom: 22px;
    padding: 10px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
    text-align: left;
  }
  details {
    margin-top: 14px;
    color: var(--tinta-2);
  }
  summary {
    min-height: var(--alvo);
    align-content: center;
    cursor: pointer;
  }
  .recusado {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .recusado::after {
    display: none;
  }
  /* Na vertical, o fio desce. */
  @media (max-width: 1000px) {
    .mapa {
      --vao: 34px;
      grid-template-columns: minmax(0, 1fr);
      max-width: 560px;
    }
    .lado > ul > li::after,
    .lado > ul > li::before {
      display: none !important;
    }
    .meio,
    .fim {
      position: relative;
    }
    .meio::before,
    .fim::before {
      content: '';
      position: absolute;
      top: calc(var(--vao) * -1 + 4px);
      left: 22px;
      height: calc(var(--vao) - 8px);
      border-left: 2px dashed var(--linha-forte);
    }
    .viva .meio::before,
    .viva .fim::before {
      border-left-style: solid;
      border-color: var(--cor);
    }
  }
</style>
