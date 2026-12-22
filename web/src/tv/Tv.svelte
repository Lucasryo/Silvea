<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { ehErro, pede } from '../nucleo/api';
  import { desenhoQr, qr } from '../nucleo/qr';
  import { hora, partes, saudacao } from '../nucleo/tempo';
  import Logo from '../pecas/Logo.svelte';
  import { novas, separa, type NaTela, type Tv } from './regra';
  import { falado, ligaSom, toca } from './som';

  /** Lida do fundo da sala, por quem está sem óculos: uma coisa de cada vez, letra enorme, e o âmbar é a hora. */
  const CHAVE = 'silvea.tela';
  let segredo = localStorage.getItem(CHAVE);
  let t = $state.raw<Tv | null>(null);
  let agora = $state(Date.now());
  let anuncia = $state.raw<NaTela | null>(null);
  let semRede = $state(false);
  let som = $state(false);
  let salto = 0;
  const ja = new Set<string>();
  const fila: NaTela[] = [];
  let falando = false;

  async function busca(): Promise<void> {
    try {
      if (!segredo) {
        const n = await pede<{ segredo: string; codigo: string }>('POST', '/tv', {}, { publica: true });
        segredo = n.segredo;
        localStorage.setItem(CHAVE, segredo);
      }
      const r = await pede<Tv>('GET', '/tv', undefined, { publica: true, cabecalhos: { 'x-tela': segredo } });
      semRede = false;
      if (r.ligada) {
        salto = Date.parse(r.agora) - Date.now();
        agora = Date.now() + salto;
        for (const n of novas(r, ja, agora)) fila.push(n);
        for (const c of r.chamadas) ja.add(c.id);
        void anda();
      }
      t = r;
    } catch (e) {
      // Código vencido, ou alguém desligou esta tela na clínica: começa de novo.
      if (ehErro(e, 'nao_encontrado')) {
        segredo = null;
        localStorage.removeItem(CHAVE);
        t = null;
      } else semRede = true;
    }
  }
  async function anda(): Promise<void> {
    if (falando) return;
    falando = true;
    for (let n = fila.shift(); n; n = fila.shift()) {
      anuncia = n;
      toca(falado(n.nome, n.sala, n.profissional));
      await new Promise((f) => setTimeout(f, 7000));
      anuncia = null;
      await new Promise((f) => setTimeout(f, 500));
    }
    falando = false;
  }
  onMount(() => {
    let vive = true;
    let trava: WakeLockSentinel | undefined;
    const acorda = (): void => void navigator.wakeLock?.request('screen').then((x) => (trava = x), () => {});
    acorda();
    document.addEventListener('visibilitychange', acorda);
    const relogio = setInterval(() => (agora = Date.now() + salto), 1000);
    void (async () => {
      while (vive) {
        await busca();
        await new Promise((f) => setTimeout(f, semRede ? 6000 : 2600 + Math.random() * 800));
      }
    })();
    return () => {
      vive = false;
      clearInterval(relogio);
      document.removeEventListener('visibilitychange', acorda);
      void trava?.release();
    };
  });
  function liga(): void {
    ligaSom();
    som = true;
    toca('');
    void document.documentElement.requestFullscreen?.().catch(() => {});
  }
  const d = $derived(t?.ligada ? t : null);
  const p = $derived(d ? partes(agora, d.fuso) : null);
  const x = $derived(d ? separa(d, agora) : null);
  const vez = $derived(x?.vez && x.vez.id !== anuncia?.id && !fila.some((f) => f.id === x.vez?.id) ? x.vez : null);
  const porta = $derived(d ? `${location.origin}/p#aqui-${d.id}-${d.porta}` : '');
  const desenho = $derived(porta ? qr(porta) : null);
  const linha = $derived(p ? Math.max(0, Math.min(100, ((p.min - 420) / 780) * 100)) : 0);
</script>

<main>
  {#if d && p && x}
    <header><span class="casa">{d.clinica}</span><time>{hora(p.min)}</time></header>
    <section class="centro">
      {#if vez}
        {#key vez.id}<div class="vez"><p>{vez.sala ? 'Pode entrar' : 'É a sua vez'}</p><h1>{vez.nome}</h1><strong>{vez.sala ?? vez.profissional}</strong>{#if vez.sala}<small>{vez.profissional}</small>{/if}</div>{/key}
      {:else}<div class="calmo"><h1>{saudacao(p.min)}.</h1><p>{d.recado ?? 'Quando for a sua vez, o seu nome aparece aqui.'}</p></div>{/if}
    </section>
    <aside>
      {#if x.outras.length}
        <h2>Chamados há pouco</h2>
        <ul>{#each x.outras as c (c.id)}<li animate:flip={{ duration: 400 }}><b>{c.nome}</b><span>{c.sala ?? c.profissional}</span><time>{hora(partes(c.quando, d.fuso).min)}</time></li>{/each}</ul>
      {/if}
      <div class="porta">
        {#if desenho}<svg viewBox="-1.5 -1.5 {desenho.length + 3} {desenho.length + 3}" role="img" aria-label="Código para avisar a chegada"><path d={desenhoQr(desenho)} /></svg>{/if}
        <p><b>Chegou agora?</b>Aponte a câmera do celular e avise a recepção sem sair da cadeira.</p>
      </div>
    </aside>
    <footer>{#if vez && d.recado}<p>{d.recado}</p>{/if}<div class="dia"><i style:width="{linha}%"></i></div><Logo t={20} /></footer>
    {#if anuncia}
      {#key anuncia.id}
        <div class="anuncio" role="alert"><i class="gota"></i><div><p>{anuncia.sala ? 'Pode entrar' : 'É a sua vez'}</p><h1>{anuncia.nome}</h1><strong>{anuncia.sala ?? anuncia.profissional}</strong>{#if anuncia.sala}<small>com {anuncia.profissional}</small>{/if}</div></div>
      {/key}
    {/if}
  {:else if t && !t.ligada}
    <section class="liga"><Logo t={34} /><h1>{t.codigo.slice(0, 3)} {t.codigo.slice(3)}</h1><p>Na Silvea, abra a Agenda, toque nos três pontos, depois em Tela da sala e escreva este número.</p></section>
  {:else}<section class="liga"><Logo t={34} /></section>{/if}
  {#if d && !som}<button class="som" onclick={liga}>Ligar o som e encher a tela</button>{/if}
  {#if semRede}<p class="rede" role="status">Sem internet. Volta sozinho.</p>{/if}
</main>

<style>
  /* Tudo na medida da tela: a mesma página serve numa TV de 32 e numa de 65 polegadas. */
  main {
    --u: min(1vw, 1.78vh);
    position: relative;
    display: grid;
    grid-template: auto 1fr auto / 1fr calc(34 * var(--u));
    width: 100vw;
    height: 100dvh;
    overflow: hidden;
    background: #17181a;
    color: #fff;
    font-size: calc(1.7 * var(--u));
    line-height: 1.3;
  }
  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: calc(2.4 * var(--u)) calc(3.4 * var(--u)) 0;
  }
  .casa {
    font-size: calc(2.1 * var(--u));
    font-weight: 600;
  }
  header time {
    font-size: calc(4 * var(--u));
    font-weight: 600;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .centro {
    display: grid;
    align-items: center;
    min-width: 0;
    padding: 0 calc(3.4 * var(--u));
  }
  h1 {
    font-size: calc(10.5 * var(--u));
    font-weight: 650;
    letter-spacing: -0.045em;
    line-height: 1.02;
    overflow-wrap: anywhere;
  }
  .vez,
  .calmo {
    animation: chega 700ms var(--curva) backwards;
  }
  .vez > p,
  .anuncio p {
    color: rgb(255 255 255 / 0.72);
    font-size: calc(2.6 * var(--u));
  }
  .vez strong,
  .anuncio strong {
    display: block;
    margin-top: calc(1.6 * var(--u));
    font-size: calc(5.2 * var(--u));
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.1;
  }
  .vez small,
  .anuncio small {
    display: block;
    margin-top: calc(0.8 * var(--u));
    color: rgb(255 255 255 / 0.72);
    font-size: calc(2.4 * var(--u));
  }
  .calmo h1 {
    font-size: calc(8 * var(--u));
  }
  .calmo p {
    max-width: 24em;
    margin-top: calc(1.6 * var(--u));
    color: rgb(255 255 255 / 0.8);
    font-size: calc(2.7 * var(--u));
  }
  aside {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: calc(1.4 * var(--u));
    min-height: 0;
    padding: calc(1.6 * var(--u)) calc(3.4 * var(--u)) calc(1.2 * var(--u)) 0;
  }
  h2 {
    color: rgb(255 255 255 / 0.66);
    font-size: calc(1.6 * var(--u));
    font-weight: 500;
  }
  li {
    display: grid;
    grid-template-columns: 1fr auto;
    padding: calc(0.9 * var(--u)) 0;
    border-top: 1px solid rgb(255 255 255 / 0.14);
  }
  li b {
    font-size: calc(2.3 * var(--u));
    font-weight: 600;
  }
  li span {
    grid-row: 2;
    color: rgb(255 255 255 / 0.72);
  }
  li time {
    grid-row: 1 / 3;
    align-self: center;
    grid-column: 2;
    color: rgb(255 255 255 / 0.72);
    font-variant-numeric: tabular-nums;
  }
  .porta {
    display: flex;
    align-items: center;
    gap: calc(1.6 * var(--u));
    margin-top: auto;
    padding: calc(1.2 * var(--u));
    border-radius: calc(1.4 * var(--u));
    background: #fff;
    color: var(--tinta);
    font-size: calc(1.45 * var(--u));
  }
  .porta svg {
    flex: none;
    width: calc(13 * var(--u));
    height: calc(13 * var(--u));
    fill: #17181a;
    shape-rendering: crispEdges;
  }
  .porta b {
    display: block;
    margin-bottom: calc(0.4 * var(--u));
    font-size: calc(2 * var(--u));
    font-weight: 650;
  }
  footer {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: calc(2.4 * var(--u));
    padding: calc(1.6 * var(--u)) calc(3.4 * var(--u)) calc(2 * var(--u));
  }
  footer :global(*) {
    color: #fff;
  }
  .dia {
    position: relative;
    flex: 1;
    height: 3px;
    border-radius: 2px;
    background: rgb(255 255 255 / 0.16);
  }
  .dia i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 2px;
    background: var(--ambar);
    transition: width 1s linear;
  }
  /* A gota cai no meio da sala e se abre: quem está olhando para o celular percebe o movimento. */
  .anuncio {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    text-align: center;
    animation: some 420ms 6700ms var(--curva) forwards;
  }
  .anuncio .gota {
    position: absolute;
    left: 50%;
    top: 50%;
    width: calc(6 * var(--u));
    height: calc(6 * var(--u));
    margin: calc(-3 * var(--u));
    border-radius: 50%;
    background: #26272a;
    animation: cai 620ms cubic-bezier(0.5, 0, 0.9, 0.6), abre 900ms 560ms var(--curva) forwards;
  }
  .anuncio > div {
    position: relative;
    padding: 0 calc(4 * var(--u));
    animation: chega 760ms 860ms var(--curva) backwards;
  }
  .anuncio h1 {
    font-size: calc(14 * var(--u));
  }
  .anuncio strong {
    font-size: calc(7 * var(--u));
  }
  @keyframes cai {
    from {
      background: var(--ambar);
      transform: translateY(-70vh);
    }
    to {
      background: var(--ambar);
    }
  }
  @keyframes abre {
    0% {
      background: var(--ambar);
    }
    35% {
      background: #26272a;
    }
    to {
      background: #26272a;
      transform: scale(42);
    }
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(calc(3 * var(--u)));
    }
  }
  @keyframes some {
    to {
      opacity: 0;
    }
  }
  .liga {
    grid-area: 1 / 1 / -1 / -1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: calc(2 * var(--u));
    text-align: center;
  }
  .liga :global(*) {
    color: #fff;
  }
  .liga h1 {
    font-size: calc(16 * var(--u));
    font-variant-numeric: tabular-nums;
  }
  .liga p {
    max-width: 26em;
    font-size: calc(2.2 * var(--u));
  }
  .som {
    position: absolute;
    left: 50%;
    bottom: calc(6 * var(--u));
    z-index: 6;
    min-height: 48px;
    padding: 0 22px;
    border-radius: var(--r);
    background: #fff;
    color: var(--tinta);
    font-size: 16px;
    font-weight: 600;
    transform: translateX(-50%);
  }
  .rede {
    position: absolute;
    top: calc(3.4 * var(--u));
    left: 50%;
    padding: 6px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    transform: translateX(-50%);
  }
  @media (prefers-reduced-motion: reduce) {
    .anuncio {
      background: #26272a;
    }
    .anuncio .gota {
      display: none;
    }
  }
  @media (orientation: portrait) {
    main {
      --u: min(1.7vw, 1vh);
      grid-template: auto 1fr auto auto / 1fr;
    }
    aside {
      padding: 0 calc(3.4 * var(--u));
    }
  }
</style>
