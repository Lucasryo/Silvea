<script lang="ts">
  import { onMount } from 'svelte';
  import { ErroApi, pede, recado } from '../nucleo/api';
  import { alta, horaDe } from '../nucleo/tempo';
  import type { Clinica, Id } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import { faltou, fotografa, nivel, pega, toca, varias, vira, type Falta, type Lente } from '../video/aparelho';
  import Fluxo from '../video/Fluxo.svelte';
  import { Ligacao } from '../video/ligacao.svelte';
  import { fora } from '../video/quadro';
  import type { Dito, Entrada, Escuta, VideoDoLink } from '../video/tipos';
  import { cabecalho, chama, insiste } from './porta';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Vez } from './tipos';

  /** Preparar, esperar a vez já se vendo, e conversar. Um passo por vez, com letra grande. */
  interface Props { clinica: Clinica; d: VideoDoLink; vez: Vez; frente: number; telefone?: string | null; onentra: () => Promise<void>; onsai: () => void }
  const { clinica, d, vez, frente, telefone = null, onentra, onsai }: Props = $props();
  let passo = $state<'camera' | 'termo' | 'dentro' | 'fim'>('camera');
  let fluxo = $state.raw<MediaStream | null>(null);
  let falta = $state<Falta | null>(null);
  let semCamera = $state<Falta | null>(null);
  let voz = $state(0);
  let ouviu = $state(false);
  let lugar = $state('');
  let erro = $state('');
  let indo = $state(false);
  let lig = $state.raw<Ligacao | null>(null);
  let lente = $state<Lente>('user');
  let duas = $state(false);
  let eu = $state<HTMLVideoElement>();
  let mostra = $state<HTMLVideoElement>();
  let dedo = $state.raw<{ x: number; y: number } | null>(null);
  let aponta = $state(false);
  /** Fechou o corpo: quem atende para de esperar um ponto. */
  const pronto = (): void => {
    aponta = false;
    lig?.diz({ t: 'aponta', pede: false });
  };
  let foto = $state.raw<{ id: Id; fase: 'tirar' | 'ver' | 'indo'; b?: Blob; url?: string; parte: number } | null>(null);
  let comandos = $state(true);
  const ato = $derived(d.ato);
  const nomeDele = $derived(quem(d.profissional));
  const DIZ: Record<Falta, string> = {
    nao_deixou: 'O celular não deixou usar a câmera e o microfone. Abra as permissões deste site no navegador, libere os dois e volte aqui.',
    ocupado: 'Outro aplicativo está usando o microfone. Feche-o e tente de novo.',
    nao_tem: 'Este aparelho não tem microfone que o navegador alcance. Abra o endereço no celular.',
    sem_https: 'Abra o endereço no navegador do celular, sem ser por dentro de outro aplicativo.',
  };

  async function abreCamera(): Promise<void> {
    indo = true;
    falta = null;
    try {
      const p = await pega(lente, d.area === 'fono');
      fluxo = p.fluxo;
      semCamera = p.semCamera;
      duas = await varias().catch(() => false);
    } catch (e) {
      falta = faltou(e);
    }
    indo = false;
  }
  $effect(() => (fluxo && passo !== 'dentro' ? nivel(fluxo, (n) => (voz = Math.max(n, voz * 0.8))) : undefined));
  async function virar(): Promise<void> {
    const s = lig?.meu ?? fluxo;
    if (!s) return;
    const nova: Lente = lente === 'user' ? 'environment' : 'user';
    try {
      const n = await vira(s, nova);
      lente = nova;
      if (lig) await lig.veste(n);
      else fluxo = n;
    } catch {
      // A outra câmera não abriu: volta para a que estava.
      const n = await vira(s, lente).catch(() => null);
      if (n && lig) await lig.veste(n);
      else if (n) fluxo = n;
    }
  }
  async function entra(): Promise<void> {
    if (indo || !fluxo) return;
    indo = true;
    erro = '';
    try {
      // Só daqui para a frente a clínica sabe que a pessoa está aqui.
      await onentra();
      const e = await insiste(() => chama<Entrada>('POST', '/video/entrar', { termo: d.termo.resumo, aceito: true, lugar }), (x) => (tela.semRede = x));
      const l = new Ligacao('paciente', {
        manda: (passe, sinais) => chama('POST', '/video/sinais', { passe, sinais }, { tentativas: 1 }),
        ouve: (passe, depois, versao, sinal) => chama<Escuta>('POST', '/video/ouvir', { passe, depois, versao }, { tentativas: 1, sinal }),
      }, e, fluxo);
      l.ouve(ouviuDito);
      lig = l;
      fluxo = null;
      passo = 'dentro';
      tela.passo = true;
      scrollTo(0, 0);
    } catch (e) {
      erro = recado(e);
      if (e instanceof ErroApi && e.codigo === 'termo_mudou') onsai();
    }
    indo = false;
  }
  function ouviuDito(q: Dito): void {
    if (q.t === 'ponteiro') {
      const r = mostra?.getBoundingClientRect();
      dedo = r && q.vivo ? fora(q.x, q.y, r, mostra!.videoWidth, mostra!.videoHeight) : null;
    } else if (q.t === 'aponta') {
      aponta = q.pede;
      if (q.pede) navigator.vibrate?.(30);
    } else if (q.t === 'foto' && !foto) {
      foto = { id: q.id, fase: 'tirar', parte: 0 };
      navigator.vibrate?.(30);
    } else if (q.t === 'outra_camera') pedeVirar = true;
  }
  let pedeVirar = $state(false);
  // O dedo de lá some quando para de mostrar.
  $effect(() => {
    if (!lig?.outro.mostra) dedo = null;
  });
  // A sala acabou, ou abriu em outro lugar.
  $effect(() => {
    if (lig?.estado === 'acabou' || lig?.estado === 'outro') passo = 'fim';
  });
  async function tira(): Promise<void> {
    if (!foto || !eu || !lig?.meu) return;
    try {
      const b = await fotografa(eu, lig.meu);
      foto = { ...foto, fase: 'ver', b, url: URL.createObjectURL(b) };
    } catch {
      lig.diz({ t: 'foto_nao', id: foto.id, porque: 'sem_camera' });
      largaFoto();
    }
  }
  function largaFoto(): void {
    if (foto?.url) URL.revokeObjectURL(foto.url);
    foto = null;
    erro = '';
  }
  /** O sim fica no servidor antes de a foto sair: sem ele, nada vai. */
  async function mandaFoto(): Promise<void> {
    if (!foto?.b || !lig) return;
    const f = foto;
    foto = { ...f, fase: 'indo' };
    erro = '';
    try {
      await chama('POST', '/video/foto', { passe: lig.passe, id: f.id });
      await lig.mandaFoto(f.id, f.b!, (parte) => foto && (foto = { ...foto, parte }));
      largaFoto();
    } catch (e) {
      erro = e instanceof ErroApi ? recado(e) : 'A conexão caiu antes de a foto sair. Tente de novo.';
      foto = { ...f, fase: 'ver' };
    }
  }
  function sai(): void {
    const l = lig;
    if (l) void chama('POST', '/video/sair', { passe: l.passe }, { tentativas: 1 }).catch(() => {});
    l?.larga();
    fluxo?.getTracks().forEach((t) => t.stop());
  }
  onMount(() => {
    // Fechou o navegador: quem atende fica sabendo na hora, sem esperar o tempo passar.
    const some = (): void => void (lig && pede('POST', '/p/video/sair', { passe: lig.passe }, { publica: true, segura: true, tentativas: 1, cabecalhos: cabecalho() }).catch(() => {}));
    addEventListener('pagehide', some);
    return () => {
      removeEventListener('pagehide', some);
      tela.passo = false;
      lig?.larga();
      fluxo?.getTracks().forEach((t) => t.stop());
      if (foto?.url) URL.revokeObjectURL(foto.url);
    };
  });
  const estado = $derived(
    !lig ? ''
    : lig.estado === 'esperando' ? (lig.sala.comecou_em ? `${alta(nomeDele)} saiu por um instante. Fique aqui.` : '')
    : lig.estado === 'ligando' ? 'Ligando'
    : lig.estado === 'voltando' ? 'A conexão caiu. Voltando sozinha'
    : lig.estado === 'ligada' && lig.outro.rede ? 'A internet está fraca. Por enquanto, só a voz'
    : lig.estado === 'ligada' && !lig.outro.camera ? `${alta(nomeDele)} está sem câmera agora`
    : '',
  );
</script>

{#if passo === 'camera'}
  <div class="corpo sobe">
    <h1>{fluxo ? 'Você aparece bem?' : 'Vamos ver a câmera e o som.'}</h1>
    {#if !fluxo}
      <p class="diz">O celular vai perguntar se pode usar a câmera e o microfone. Toque em permitir. Por enquanto, só você se vê.</p>
      {#if falta}<p class="erro" role="alert">{DIZ[falta]}</p>{/if}
    {:else}
      <div class="espelho">{#if semCamera}<p>Sem câmera. Dá para conversar só pela voz.</p>{:else}<Fluxo {fluxo} mudo espelho={lente === 'user'} rotulo="Você, como vai aparecer" bind:el={eu} />{/if}{#if duas && !semCamera}<button class="bt" onclick={virar}>Virar</button>{/if}</div>
      <div class="teste"><p><b>{voz > 0.12 || ouviu ? 'Sua voz está chegando.' : 'Diga alguma coisa.'}</b></p><p class="nivel" role="img" aria-label="Nível da sua voz"><i style:transform="scaleX({voz})"></i></p></div>
      <button class="bt link" onclick={() => { toca(); ouviu = true; }}>{ouviu ? 'Tocar de novo' : 'Tocar um som para testar'}</button>
      {#if ouviu}<p class="apoio sobe">Não ouviu? Aumente o volume, ou ponha um fone.</p>{/if}
    {/if}
    <div class="chao">
      {#if fluxo}<button class="bt tinta todo" onclick={() => { passo = 'termo'; scrollTo(0, 0); }}>Está tudo certo</button>
      {:else}<button class="bt tinta todo" disabled={indo} onclick={abreCamera}>{indo ? 'Abrindo' : falta ? 'Tentar de novo' : 'Abrir a câmera'}</button>{/if}
      <button class="bt link" onclick={() => { sai(); onsai(); }}>Voltar</button>
    </div>
  </div>
{:else if passo === 'termo'}
  <form class="corpo sobe" onsubmit={(e) => { e.preventDefault(); void entra(); }}>
    <h1>Leia antes de entrar.</h1>
    <dl>{#each d.termo.pontos as p, i (p.titulo)}<div class="sobe" style:--i={i}><dt>{p.titulo}</dt><dd>{p.texto}</dd></div>{/each}</dl>
    <label class="campo"><span>Onde você está agora?</span><input class="entrada" autocomplete="off" maxlength="120" placeholder="Cidade e bairro" bind:value={lugar} /><span class="apoio">Se você passar mal, é para lá que mandam ajuda.</span></label>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao">
      <button class="bt tinta todo" disabled={indo || lugar.trim().length < 2}>{indo ? 'Entrando' : 'Li, aceito e quero entrar'}</button>
      <button type="button" class="bt link" onclick={() => { sai(); onsai(); }}>Não quero por vídeo</button>
      {#if telefone}<p class="apoio">Prefere vir pessoalmente? <a href="tel:{telefone.replace(/\D/g, '')}">Ligue para a {clinica.nome}</a>.</p>{/if}
    </div>
  </form>
{:else if passo === 'dentro' && lig}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <section class={['sala', { mostra: lig.mostrado && lig.outro.mostra, quieta: !comandos }]} aria-label="Conversa por vídeo" onclick={(e) => !(e.target as Element).closest('button, .folha') && (comandos = !comandos)}>
    {#if lig.mostrado && lig.outro.mostra}
      <div class="exame"><Fluxo fluxo={lig.mostrado} mudo inteiro rotulo={lig.outro.mostra} bind:el={mostra} />{#if dedo}<i class="dedo" style:transform="translate({dedo.x}px, {dedo.y}px)"></i>{/if}<p>{lig.outro.mostra}</p></div>
    {/if}
    <div class={['dele', { apagado: lig.estado !== 'ligada' || !lig.outro.camera }]}><Fluxo fluxo={lig.dele} rotulo={d.profissional} /></div>
    {#if lig.estado === 'esperando' && !lig.sala.comecou_em}
      <div class="fila surge" role="status"><Gota t={44} />
        {#if frente}<h1>{frente === 1 ? 'Tem uma pessoa na sua frente.' : `Tem ${frente} pessoas na sua frente.`}</h1>{:else}<h1>{lig.sala.equipe_aqui ? `${alta(nomeDele)} está entrando.` : 'A próxima vez é sua.'}</h1>{/if}
        <p>{#if vez.previsao && Date.parse(vez.previsao) > Date.now()}Deve ser perto das {horaDe(vez.previsao, clinica.fuso)}.{' '}{/if}Deixe esta tela aberta. {alta(nomeDele)} aparece aqui.</p></div>
    {:else if lig.estado === 'sem_caminho'}
      <div class="fila surge" role="alert"><h1>A internet não deixou os dois se verem.</h1><p>Se estiver no wifi, troque para a internet do celular. Se estiver nela, troque para o wifi. Estamos tentando de novo.</p>{#if telefone}<a class="bt" href="tel:{telefone.replace(/\D/g, '')}">Ligar para a clínica</a>{/if}</div>
    {:else if estado}<p class="diz-estado surge" role="status">{estado}.</p>{/if}
    {#if lig.estado === 'ligada' && !lig.outro.som}<p class="diz-estado baixo" role="status">{alta(nomeDele)} está com o som desligado.</p>{/if}
    <header><span><b>{d.profissional}</b>{#if d.conselho}<small>{d.conselho}</small>{/if}</span></header>
    <div class={['eu', { fora: !lig.camera }]}><Fluxo fluxo={lig.meu} mudo espelho={lente === 'user'} rotulo="Você" bind:el={eu} />{#if !lig.camera}<p>Sem câmera</p>{/if}</div>
    <div class="mandos" role="toolbar" aria-label="Conversa" inert={Boolean(foto) || aponta}>
      <button aria-pressed={!lig.som} onclick={() => lig!.poeSom(!lig!.som)}>{lig.som ? 'Mudo' : 'Falar'}</button>
      <button aria-pressed={!lig.camera} disabled={!lig.meu?.getVideoTracks().length} onclick={() => void lig!.poeCamera(!lig!.camera)}>{lig.camera ? 'Câmera' : 'Ligar câmera'}</button>
      {#if duas}<button class={{ pede: pedeVirar }} onclick={() => { pedeVirar = false; void virar(); }}>Virar</button>{/if}
      <button aria-pressed={lig.soVoz} onclick={() => void lig!.poeSoVoz(!lig!.soVoz)}>{lig.soVoz ? 'Com imagem' : 'Só voz'}</button>
      <button class="sair" onclick={() => { sai(); passo = 'fim'; }}>Sair</button>
    </div>
    {#if foto}
      <div class="folha sobe" role="dialog" aria-label="Foto para {nomeDele}">
        {#if foto.fase === 'tirar'}<h2>{alta(nomeDele)} pediu uma foto.</h2><p>Aponte a câmera para o lugar, com luz. Você vê a foto antes de mandar.</p>
          <div class="linha">{#if duas}<button class="bt" onclick={virar}>Virar a câmera</button>{/if}<button class="bt tinta cresce" disabled={!lig.camera || !lig.meu?.getVideoTracks().length} onclick={tira}>Tirar a foto</button></div>
        {:else}<img src={foto.url} alt="A foto que você tirou" /><h2>Mandar esta foto?</h2><p>Se você disser sim, ela fica guardada na sua ficha na {clinica.nome}.</p>
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <div class="linha"><button class="bt" disabled={foto.fase === 'indo'} onclick={() => { const f = foto!; if (f.url) URL.revokeObjectURL(f.url); foto = { id: f.id, fase: 'tirar', parte: 0 }; }}>Tirar outra</button><button class="bt tinta cresce" disabled={foto.fase === 'indo'} onclick={mandaFoto}>{foto.fase === 'indo' ? `Mandando ${Math.round(foto.parte * 100)}%` : 'Sim, mandar'}</button></div>{/if}
        <button class="bt link" disabled={foto.fase === 'indo'} onclick={() => { lig!.diz({ t: 'foto_nao', id: foto!.id, porque: 'nao_quis' }); largaFoto(); }}>Não quero mandar</button>
      </div>
    {:else if aponta}
      <div class="folha alta sobe" role="dialog" aria-label="Aponte onde dói">{#await import('./Aponta.svelte')}<Gota t={30} />{:then m}<m.default onmarca={(q) => lig!.diz({ t: 'marca', ...q })} onfecha={pronto} />{:catch}<p>O corpo não carregou. Conte com palavras onde dói.</p><button class="bt" onclick={pronto}>Fechar</button>{/await}</div>
    {/if}
  </section>
{:else}
  <div class="corpo sobe">
    <h1>{lig?.estado === 'outro' ? 'O vídeo abriu em outro aparelho.' : lig?.sala.encerrado_em ? 'A conversa terminou.' : 'Você saiu do vídeo.'}</h1>
    <p class="diz">{lig?.estado === 'outro' ? 'Continue por lá, ou traga de volta para cá.' : lig?.sala.encerrado_em ? `Se ficou alguma dúvida, fale com a ${clinica.nome}.` : `Dá para voltar enquanto a ${ato} estiver aberta.`}</p>
    <div class="chao">{#if !lig?.sala.encerrado_em}<button class="bt tinta todo" onclick={() => { lig = null; passo = 'camera'; tela.passo = false; void abreCamera(); }}>Voltar para o vídeo</button>{/if}<button class="bt link" onclick={onsai}>Fechar</button></div>
  </div>
{/if}

<style>
  .espelho {
    position: relative;
    aspect-ratio: 4 / 3;
    overflow: hidden;
    border-radius: var(--r-g);
    background: #202124;
    color: #fff;
  }
  .espelho > p {
    display: grid;
    place-items: center;
    height: 100%;
    padding: 20px;
    text-align: center;
  }
  .espelho .bt {
    position: absolute;
    right: 10px;
    bottom: 10px;
    min-height: 44px;
    padding: 0 18px;
    border: 0;
    color: var(--tinta);
  }
  .nivel {
    height: 12px;
    margin-top: 8px;
    overflow: hidden;
    border-radius: 6px;
    background: rgb(20 20 22 / 0.09);
  }
  .nivel i {
    display: block;
    height: 100%;
    border-radius: 6px;
    background: var(--cor);
    transform-origin: 0 0;
    transition: transform 100ms linear;
  }
  b {
    font-weight: 600;
  }
  dl {
    display: grid;
    gap: 16px;
  }
  dt {
    font-weight: 600;
  }
  .chao a {
    font-weight: 600;
    text-decoration: underline;
  }
  /* A conversa ocupa a tela toda. */
  .sala {
    position: fixed;
    inset: 0;
    z-index: 10;
    overflow: hidden;
    background: #202124;
    color: #fff;
    font-size: 16px;
  }
  .sala > .dele {
    position: absolute;
    inset: 0;
    transition: opacity 280ms;
  }
  .sala > .apagado {
    opacity: 0;
  }
  /* O exame em cima, o rosto embaixo. Deitado, um ao lado do outro. */
  .exame {
    position: absolute;
    inset: calc(64px + env(safe-area-inset-top)) 0 38%;
    background: #fff;
    color: var(--tinta);
  }
  .exame p {
    position: absolute;
    left: 12px;
    top: 10px;
    padding: 3px 9px;
    border-radius: 7px;
    background: rgb(255 255 255 / 0.9);
    font-size: 13px;
    font-weight: 600;
  }
  .dedo {
    position: absolute;
    left: -13px;
    top: -13px;
    width: 26px;
    height: 26px;
    border: 3px solid #fff;
    border-radius: 50%;
    background: var(--cor);
    box-shadow: 0 2px 10px rgb(20 20 22 / 0.45);
    transition: transform 90ms linear;
  }
  .sala.mostra > .dele {
    inset: 62% 0 0;
  }
  @media (orientation: landscape) {
    .exame {
      inset: 0 36% 0 0;
    }
    .sala.mostra > .dele {
      inset: 0 0 0 64%;
    }
  }
  .sala header {
    position: absolute;
    inset: 0 0 auto;
    padding: max(14px, env(safe-area-inset-top)) 18px 34px;
    background: linear-gradient(rgb(20 20 22 / 0.62), transparent);
    pointer-events: none;
  }
  @media (orientation: landscape) {
    .sala.mostra header {
      left: 64%;
    }
  }
  .sala header span,
  .sala header b,
  .sala header small {
    display: block;
  }
  .sala header small {
    font-size: 13px;
    color: #e6e7e8;
  }
  .fila {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 16px;
    padding: 90px 28px 150px;
    text-align: center;
  }
  .fila h1 {
    font-size: 27px;
  }
  .fila p {
    max-width: 340px;
    color: #dcddde;
  }
  .fila .bt {
    color: var(--tinta);
  }
  .diz-estado {
    position: absolute;
    left: 50%;
    top: 44%;
    width: max-content;
    max-width: calc(100% - 48px);
    padding: 9px 15px;
    border-radius: var(--r);
    background: rgb(20 20 22 / 0.8);
    font-weight: 600;
    text-align: center;
    translate: -50% 0;
  }
  .diz-estado.baixo {
    top: auto;
    bottom: calc(120px + env(safe-area-inset-bottom));
  }
  .eu {
    position: absolute;
    right: 14px;
    top: calc(68px + env(safe-area-inset-top));
    width: 27%;
    max-width: 150px;
    aspect-ratio: 3 / 4;
    overflow: hidden;
    border-radius: 12px;
    background: #37393d;
    box-shadow: 0 0 0 1.5px rgb(255 255 255 / 0.55);
  }
  .sala.mostra .eu {
    top: auto;
    bottom: calc(96px + env(safe-area-inset-bottom));
    width: 20%;
  }
  .eu p {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: #37393d;
    font-size: 13px;
    text-align: center;
  }
  .mandos {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: max(16px, env(safe-area-inset-bottom));
    display: flex;
    gap: 4px;
    max-width: 480px;
    margin: 0 auto;
    padding: 6px;
    border-radius: 16px;
    background: rgb(20 20 22 / 0.8);
    transition: opacity 180ms, transform 260ms var(--curva);
  }
  .quieta:not(:focus-within) .mandos {
    opacity: 0;
    transform: translateY(20px);
  }
  /* Há uma folha por cima: os comandos saem do caminho até ela fechar. */
  .mandos[inert] {
    visibility: hidden;
  }
  .mandos button {
    flex: 1 1 auto;
    min-height: 52px;
    padding: 0 6px;
    border-radius: 11px;
    font-size: 15px;
    font-weight: 600;
    text-align: center;
  }
  .mandos button:disabled {
    opacity: 0.45;
  }
  .mandos button[aria-pressed='true'] {
    background: #fff;
    color: var(--tinta);
  }
  .mandos .pede {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .mandos .sair {
    background: #fff;
    color: var(--critico);
  }
  .folha {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 2;
    display: grid;
    gap: 12px;
    max-width: 520px;
    max-height: 88dvh;
    margin: 0 auto;
    padding: 20px 20px max(16px, env(safe-area-inset-bottom));
    overflow: auto;
    border-radius: 18px 18px 0 0;
    background: #fff;
    color: var(--tinta);
  }
  .folha h2 {
    font-size: 19px;
  }
  .folha img {
    justify-self: center;
    max-width: 100%;
    max-height: 42dvh;
    border-radius: var(--r-g);
  }
  .folha .bt {
    min-height: 50px;
    color: var(--tinta);
  }
  /* Celular deitado: o corpo de um lado, as palavras do outro. */
  @media (orientation: landscape) and (max-height: 500px) {
    .folha.alta {
      grid-template-columns: 1fr 1fr;
      grid-auto-rows: min-content;
      column-gap: 20px;
      max-width: 720px;
    }
    .folha.alta :global(.palco) {
      grid-row: 1 / span 6;
      height: 76dvh;
    }
  }
  @media (max-width: 350px) {
    .mandos button {
      padding: 0 2px;
      font-size: 13.5px;
    }
  }
</style>
