<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { AreaId } from '../areas/tipos';
  import { ehErro, recado } from '../nucleo/api';
  import { primeiro } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Nascendo from './Nascendo.svelte';
  import PopTermos from './PopTermos.svelte';
  import { resolve } from './conta';
  import { enderecoDe, entradaDe, faltaNaSenha, jeitoDe, manda, pinFraco, telefoneBonito, UFS, type Comeco, type Endereco } from './dados';

  /** A clínica nasce em quatro perguntas, e ao lado ela vai se formando com o que se escreve. */
  type Onde = 'area' | 'clinica' | 'pessoa' | 'acesso' | 'pedido' | 'pediu' | 'pronta';
  const GUARDA = 'silvea.abrir';
  const PASSOS: Onde[] = ['area', 'clinica', 'pessoa', 'acesso'];

  let c = $state.raw<Comeco | null>(null);
  let fora = $state('');
  let vencido = $state(false);
  let onde = $state<Onde>('area');
  let f = $state({ area: null as AreaId | null, jeito: null as 'sozinho' | 'equipe' | null, nome: '', slug: '', pessoa: '', atende: true, conselho: '', numero: '', uf: '', email: '', telefone: '' });
  let senha = $state('');
  let pin = $state('');
  let ve = $state(false);
  let aceito = $state(false);
  let termos = $state('');
  let lendo = $state<Origem | null>(null);
  let erro = $state('');
  let indo = $state(false);
  /** O endereço conferido por último, e de quem ele é resposta. */
  let end = $state.raw<Endereco | null>(null);
  let conferindo = $state(false);
  let meu = $state(false);
  let conta: Promise<number> | null = null;
  let titulo = $state<HTMLElement>();

  const area = $derived(c?.areas?.find((a) => a.id === f.area) ?? null);
  const jeito = $derived(c?.jeito ?? f.jeito ?? jeitoDe(f.area));
  const atende = $derived(jeito === 'sozinho' || f.atende);
  const conselho = $derived(area?.conselhos.includes(f.conselho) ? f.conselho : (area?.conselhos[0] ?? ''));
  const pedeRegistro = $derived(atende && !!area?.conselhos.length);
  const passos = $derived((c?.area ? PASSOS.slice(1) : PASSOS).slice(0, c?.porta === 'fila' ? 1 : 4));
  const n = $derived(c && c.porta !== 'fechada' ? passos.indexOf(onde) : -1);
  const serve = $derived<Record<Onde, boolean>>({
    area: !!f.area,
    clinica: f.nome.trim().length > 1 && !!end?.livre && end.slug === f.slug && !conferindo,
    pessoa: f.pessoa.trim().length > 1 && (!pedeRegistro || (!!f.numero.trim() && !!f.uf)),
    acesso: /^\S+@\S+$/.test(f.email.trim()) && !faltaNaSenha(senha, f.email.trim()) && /^\d{4,6}$/.test(pin) && aceito,
    pedido: f.pessoa.trim().length > 1 && f.nome.trim().length > 1 && f.telefone.replace(/\D/g, '').length >= 10,
    pediu: false,
    pronta: false,
  });

  onMount(async () => {
    // O segredo sai da barra de endereço logo: ela aparece em foto de tela.
    let g: { segredo?: string; f?: typeof f } = {};
    try {
      g = JSON.parse(sessionStorage.getItem(GUARDA) ?? '{}') as typeof g;
    } catch { /* guarda de outra versão */ }
    const veio = location.hash.slice(1);
    const segredo = veio || g.segredo || '';
    if (g.f && (!veio || veio === g.segredo)) Object.assign(f, g.f);
    if (veio) {
      history.replaceState(null, '', location.pathname);
      // Já guardado: se a rede cair agora, tentar de novo ainda sabe qual é o convite.
      sessionStorage.setItem(GUARDA, JSON.stringify({ ...(veio === g.segredo ? g : {}), segredo }));
    }
    try {
      c = await manda<Comeco>('comeco', { convite: segredo || null }, true);
    } catch (e) {
      vencido = ehErro(e, 'convite_nao_vale');
      if (vencido) sessionStorage.removeItem(GUARDA);
      return void (fora = recado(e));
    }
    if (c.enigma) conta = resolve(c.enigma.sal, c.enigma.bits);
    if (c.area) f.area = c.area;
    onde = c.area ? 'clinica' : 'area';
    guarda = segredo;
    if (f.nome) void confere();
  });
  let guarda = $state<string | null>(null);
  // Recarregar a página não apaga o que já foi escrito. Senha e PIN não ficam guardados.
  $effect(() => {
    if (guarda !== null && onde !== 'pronta') sessionStorage.setItem(GUARDA, JSON.stringify({ segredo: guarda, f }));
  });

  let espera: ReturnType<typeof setTimeout>;
  let vez = 0;
  /** Confere quando a pessoa para de escrever. Só a última resposta vale. */
  function confere(ja = 350): void {
    clearTimeout(espera);
    conferindo = true;
    const minha = ++vez;
    espera = setTimeout(async () => {
      if (!c || f.nome.trim().length < 2) return void (conferindo = false);
      try {
        const r = await manda<Endereco>('endereco', { visita: c.visita, slug: meu ? f.slug : null, nome: f.nome, area: f.area }, true);
        if (minha !== vez) return;
        if (!meu) {
          // Ninguém pediu este endereço: se tem dono, a página já mostra o que está livre.
          const s = r.livre ? r.slug : (r.sugestao ?? r.slug);
          f.slug = s;
          end = r.livre ? r : { slug: s, livre: !!r.sugestao, sugestao: null, motivo: r.sugestao ? null : r.motivo };
        } else end = { ...r, slug: f.slug };
      } catch (e) {
        if (minha === vez) end = { slug: f.slug, livre: false, sugestao: null, motivo: recado(e) };
      }
      if (minha === vez) conferindo = false;
    }, ja);
  }
  function escolhe(a: AreaId): void {
    f.area = a;
    f.jeito = null;
  }
  async function vai(para: Onde): Promise<void> {
    erro = '';
    onde = para;
    const passo = PASSOS.indexOf(para) + 1;
    if (c && passo > 1) void manda('passo', { visita: c.visita, passo, area: f.area }).catch(() => {});
    scrollTo({ top: 0 });
    await tick();
    (document.querySelector<HTMLElement>('main [data-foco]') ?? titulo)?.focus({ preventScroll: true });
  }
  async function segue(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || !serve[onde]) return;
    if (onde === 'area' && c?.porta === 'fila') return vai('pedido');
    if (onde === 'pedido') return pedeEntrada();
    if (onde !== 'acesso') return vai(PASSOS[PASSOS.indexOf(onde) + 1]!);
    indo = true;
    erro = '';
    if (c) void manda('passo', { visita: c.visita, passo: 5 }).catch(() => {});
    try {
      const r = await manda<{ slug: string; passe: string | null }>('criar', {
        visita: c!.visita, area: f.area, jeito, nome: f.nome, slug: f.slug, pessoa: f.pessoa, atende,
        registro: pedeRegistro ? { conselho, numero: f.numero, uf: f.uf } : null,
        email: f.email, senha, pin, termos, conta: conta ? await conta : null,
      }, true);
      guarda = null;
      sessionStorage.removeItem(GUARDA);
      senha = pin = '';
      onde = 'pronta';
      const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;
      setTimeout(() => location.assign(entradaDe(r.slug, r.passe)), parado ? 600 : 1900);
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'slug_repetido', 'slug_reservado', 'slug_invalido')) {
        await vai('clinica');
        meu = true;
        confere(0);
      } else if (ehErro(x, 'falta_conselho')) await vai('pessoa');
      else if (ehErro(x, 'so_fila')) await vai('pedido');
      else if (ehErro(x, 'termos_mudaram')) aceito = false;
      erro = recado(x);
    }
    indo = false;
  }
  async function pedeEntrada(): Promise<void> {
    indo = true;
    try {
      await manda('pedido', { visita: c!.visita, nome: f.pessoa, telefone: f.telefone, clinica: f.nome, area: f.area, conta: conta ? await conta : null }, true);
      guarda = null;
      sessionStorage.removeItem(GUARDA);
      await vai('pediu');
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  function endereco(e: Event & { currentTarget: HTMLInputElement }): void {
    const v = e.currentTarget.value.toLowerCase().normalize('NFD').replace(/[^a-z0-9-]/g, '');
    e.currentTarget.value = f.slug = v;
    meu = v !== '';
    confere();
  }
</script>

{#snippet voltar(para: Onde)}<button type="button" class="bt solto" onclick={() => vai(para)}>Voltar</button>{/snippet}
{#snippet pergunta(t: string, p: string)}<div class="sobe"><h1 tabindex="-1" bind:this={titulo}>{t}</h1><p class="apoio">{p}</p></div>{/snippet}

<header class="alto">
  <span class="linha"><Gota t={24} /><b>Silvea</b></span>
  {#if n >= 0 && passos.length > 1}<span class="miudo" role="status">Passo {n + 1} de {passos.length}</span>{/if}
</header>
{#if n >= 0 && passos.length > 1}<div class="trilha" aria-hidden="true"><i style:scale="{(n + (serve[onde] ? 1 : 0.35)) / passos.length} 1"></i></div>{/if}

{#if fora || c?.porta === 'fechada'}
  <main class="so">
    <Gota t={44} />
    <h1>{vencido ? 'Este convite não vale mais' : fora ? 'Este link não abriu' : 'A Silvea abre por convite'}</h1>
    <p class="apoio">{vencido ? 'Ele venceu ou já foi usado. Peça outro a quem mandou.' : fora || 'Quem conversa com você na Silvea manda um link pelo WhatsApp. É por ele que a sua clínica nasce.'}</p>
    {#if fora && !vencido}<button class="bt" onclick={() => location.reload()}>Tentar de novo</button>{/if}
  </main>
{:else if c}
  <main class={['dupla', onde]}>
    <form onsubmit={segue} novalidate aria-busy={indo}>
      {#key onde}
        {#if onde === 'area'}
          {@render pergunta('Qual é a sua profissão?', 'O sistema inteiro vem dela: o menu, a consulta e as palavras.')}
          <div class="areas" role="radiogroup" aria-label="Profissão">
            {#each c.areas as a, i (a.id)}
              <button type="button" class="pilula sobe" style:--i={i} role="radio" aria-checked={f.area === a.id} onclick={() => escolhe(a.id)}>{a.nome}</button>
            {/each}
          </div>
          <p class="texto" aria-live="polite">{area?.texto ?? ''}</p>
        {:else if onde === 'clinica'}
          {@render pergunta('Como se chama?', jeito === 'sozinho' ? 'Pode ser o seu nome. Dá para mudar depois.' : 'O nome que está na porta. Dá para mudar depois.')}
          <label class="campo sobe" style:--i="1"><span>Nome da clínica</span><input class="entrada" data-foco maxlength="80" autocomplete="organization" bind:value={f.nome} oninput={() => confere()} /></label>
          <div class="campo sobe" style:--i="2">
            <label for="end">O endereço dela</label>
            <span class={['juntos', { ruim: !!f.slug && !conferindo && end && !end.livre }]}><input id="end" maxlength="40" autocomplete="off" autocapitalize="none" spellcheck="false" aria-describedby="diz-end" value={f.slug} oninput={endereco} /><small>{enderecoDe('')}</small></span>
            <span id="diz-end" class={['diz', { ruim: end && !end.livre && !conferindo }]} role="status">
              {#if !f.nome.trim()}É por ele que a equipe entra.
              {:else if conferindo}Conferindo
              {:else if end?.livre}Está livre. É por ele que você entra todo dia.
              {:else if end}{end.motivo}{#if end.sugestao}{' '}<button type="button" class="trecho" onclick={() => { f.slug = end!.sugestao!; meu = true; confere(0); }}>{end.sugestao}</button> está livre.{/if}{/if}
            </span>
          </div>
          {#if !c.jeito}
            <div class="campo sobe" style:--i="3"><span id="jeito">Quem trabalha nela</span>
              <div class="escolha" role="radiogroup" aria-labelledby="jeito">
                <button type="button" role="radio" class="pilula" aria-checked={jeito === 'sozinho'} onclick={() => (f.jeito = 'sozinho')}>Só eu</button>
                <button type="button" role="radio" class="pilula" aria-checked={jeito === 'equipe'} onclick={() => (f.jeito = 'equipe')}>Eu e uma equipe</button>
              </div>
              <span class="diz">{jeito === 'sozinho' ? 'Sem recados, salas nem equipe no menu.' : 'Recepção, recados e salas entram no menu.'}</span>
            </div>
          {/if}
        {:else if onde === 'pessoa'}
          {@render pergunta('E você, quem é?', atende ? 'Seu nome e seu registro saem no papel que você assina.' : 'Você cuida da clínica. Quem atende entra depois, com o próprio registro.')}
          <label class="campo sobe" style:--i="1"><span>Seu nome</span><input class="entrada" data-foco maxlength="120" autocomplete="name" bind:value={f.pessoa} /></label>
          {#if jeito === 'equipe'}
            <div class="escolha sobe" style:--i="2" role="radiogroup" aria-label="Você também atende?">
              <button type="button" role="radio" class="pilula" aria-checked={f.atende} onclick={() => (f.atende = true)}>Também atendo</button>
              <button type="button" role="radio" class="pilula" aria-checked={!f.atende} onclick={() => (f.atende = false)}>Só cuido da clínica</button>
            </div>
          {/if}
          {#if pedeRegistro}
            <div class="registro sobe" style:--i="3">
              {#if area!.conselhos.length > 1}<label class="campo"><span>Conselho</span><select class="entrada" value={conselho} onchange={(e) => (f.conselho = e.currentTarget.value)}>{#each area!.conselhos as s (s)}<option>{s}</option>{/each}</select></label>{/if}
              <label class="campo cresce"><span>{area!.conselhos.length > 1 ? 'Número' : `Número no ${conselho}`}</span><input class="entrada" maxlength="20" autocomplete="off" bind:value={f.numero} /></label>
              <label class="campo"><span>Estado</span><select class="entrada" bind:value={f.uf}><option value="" disabled hidden></option>{#each UFS as u (u)}<option>{u}</option>{/each}</select></label>
            </div>
          {/if}
        {:else if onde === 'acesso'}
          {@render pergunta('Como você vai entrar?', 'A senha abre o sistema. O PIN assina.')}
          <label class="campo sobe" style:--i="1"><span>E-mail</span><input class="entrada" data-foco type="email" maxlength="200" autocomplete="username" autocapitalize="none" spellcheck="false" bind:value={f.email} /><span class="diz">Confira letra por letra: nenhum e-mail sai agora para conferir.</span></label>
          <div class="campo sobe" style:--i="2">
            <div class="linha larga"><label class="rotulo" for="senha">Senha</label><button type="button" class="ve" aria-pressed={ve} onclick={() => (ve = !ve)}>{ve ? 'Esconder' : 'Mostrar'}</button></div>
            <input id="senha" class="entrada" type={ve ? 'text' : 'password'} maxlength="200" autocomplete="new-password" aria-describedby="diz-senha" bind:value={senha} />
            <span id="diz-senha" class="diz" role="status">{senha ? faltaNaSenha(senha, f.email.trim()) || 'Serve.' : 'Pelo menos 10 letras. Uma frase curta é fácil de lembrar.'}</span>
          </div>
          <label class="campo sobe" style:--i="3"><span>PIN, de 4 a 6 números</span><input class="entrada pin" type={ve ? 'text' : 'password'} inputmode="numeric" maxlength="6" autocomplete="off" value={pin} oninput={(e) => { pin = e.currentTarget.value.replace(/\D/g, ''); e.currentTarget.value = pin; }} /><span class="diz">{pinFraco(pin) ? 'Este é o primeiro que alguém tentaria. Serve, mas pense em outro.' : 'Pedido para assinar e para o que não tem volta.'}</span></label>
          <div class="aceite sobe" style:--i="4"><input id="aceito" type="checkbox" bind:checked={aceito} disabled={!termos} /><label for="aceito">Li e aceito os termos em nome da clínica.</label><button type="button" class="trecho" onclick={(e) => (lendo = origemDe(e))}>Ler os termos</button></div>
          {#if !termos}<p class="diz">Abra os termos para poder aceitar.</p>{/if}
        {:else if onde === 'pedido'}
          {@render pergunta('Deixe o seu contato', 'Uma pessoa da Silvea lê e responde pelo WhatsApp com o seu link. Nada sai sozinho.')}
          <label class="campo sobe" style:--i="1"><span>Seu nome</span><input class="entrada" data-foco maxlength="120" autocomplete="name" bind:value={f.pessoa} /></label>
          <label class="campo sobe" style:--i="2"><span>Nome da clínica</span><input class="entrada" maxlength="80" autocomplete="organization" bind:value={f.nome} /></label>
          <label class="campo sobe" style:--i="3"><span>WhatsApp, com DDD</span><input class="entrada" type="tel" inputmode="tel" autocomplete="tel-national" value={f.telefone} oninput={(e) => { f.telefone = telefoneBonito(e.currentTarget.value); e.currentTarget.value = f.telefone; }} /></label>
        {:else if onde === 'pediu'}
          {@render pergunta('Recebemos', `${primeiro(f.pessoa.trim())}, o link da ${f.nome.trim()} chega no seu WhatsApp quando alguém da Silvea aprovar. Pode fechar esta página.`)}
        {:else}
          <div class="sobe" role="status"><h1>A {f.nome.trim()} está no ar</h1><p class="apoio">Abrindo {enderecoDe(f.slug)}</p></div>
        {/if}
      {/key}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if onde !== 'pediu' && onde !== 'pronta'}
        <div class="pe">
          {#if onde === 'pedido'}{@render voltar('area')}{:else if n > 0}{@render voltar(passos[n - 1]!)}{/if}
          <button class="bt tinta" disabled={indo || !serve[onde]}>{#if indo}<span class="girando"></span>{onde === 'pedido' ? 'Mandando' : 'Montando a clínica'}{:else}{onde === 'acesso' ? 'Abrir a clínica' : onde === 'pedido' ? 'Pedir o link' : 'Continuar'}{/if}</button>
        </div>
      {/if}
    </form>
    <Nascendo area={area} {jeito} nome={f.nome.trim()} endereco={f.slug ? enderecoDe(f.slug) : ''} pessoa={onde === 'area' || onde === 'clinica' ? '' : f.pessoa.trim()} registro={pedeRegistro && f.numero && f.uf ? `${conselho} ${f.numero.trim().toUpperCase()} ${f.uf}` : ''} {atende} pronta={onde === 'pronta'} teste={c.teste_dias} {onde} />
  </main>
{:else}
  <main class="so espera" role="status"><Gota t={44} /><span class="so-leitor">Abrindo</span></main>
{/if}

<footer class="fim">
  <details>
    <summary>Créditos das imagens</summary>
    <p>Modelos 3D modificados: coração (Freddan755), dentes (dewa), cachorro (Yury Misiyuk), joelho (Kayla Carter), mão (kevinruiz), rosto (Alexander Antipov), pé (mitch.harvey) e ossos do pé (IRevans), todos do Sketchfab. Licença <a href="https://creativecommons.org/licenses/by/4.0/deed.pt-br" target="_blank" rel="noreferrer">CC BY 4.0</a>.</p>
  </details>
</footer>

{#if lendo}<PopTermos de={lendo} onleu={(v) => (termos = v)} onaceita={() => (aceito = true)} onfecha={() => (lendo = null)} />{/if}

<style>
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 60px;
    padding: 0 28px;
  }
  .alto b {
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .trilha {
    height: 2px;
    background: var(--linha);
  }
  .trilha i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0 0;
    transition: scale 520ms var(--curva);
  }
  main {
    min-height: calc(100dvh - 118px);
  }
  .so {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    padding: 0 24px;
    text-align: center;
  }
  .so p {
    max-width: 380px;
  }
  .espera {
    animation: surge 300ms 500ms backwards;
  }
  .dupla {
    display: grid;
    grid-template-columns: minmax(0, 440px) minmax(0, 460px);
    justify-content: center;
    align-items: center;
    gap: clamp(32px, 7vw, 110px);
    padding: 24px 28px 40px;
  }
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    align-content: center;
  }
  h1 {
    margin-bottom: 6px;
    font-size: 29px;
    letter-spacing: -0.032em;
    outline: none;
  }
  form .apoio {
    font-size: 15px;
  }
  .areas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .areas .pilula {
    min-height: 42px;
    padding: 0 16px;
    font-size: 14.5px;
  }
  .texto {
    min-height: 21px;
    color: var(--tinta-2);
  }
  .escolha {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .escolha .pilula {
    min-height: 40px;
    padding: 0 15px;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .diz.ruim {
    color: var(--critico);
  }
  .juntos {
    display: flex;
    align-items: center;
    min-height: var(--alvo-g);
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .juntos:focus-within {
    border-color: var(--tinta);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .juntos.ruim {
    border-color: var(--critico);
  }
  .juntos input {
    flex: 1;
    width: 0;
    min-width: 0;
    align-self: stretch;
    padding: 0 0 0 12px;
    border: 0;
    outline: 0;
    background: none;
  }
  .juntos small {
    padding: 0 12px 0 2px;
    color: var(--tinta-2);
    font-size: 13px;
    white-space: nowrap;
  }
  .registro {
    display: flex;
    gap: 10px;
  }
  .ve {
    padding: 4px 0;
    color: var(--tinta-2);
    font-size: 13px;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .pin {
    max-width: 160px;
    letter-spacing: 0.22em;
  }
  .aceite {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
  }
  .aceite input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .pe {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .pe .tinta {
    min-width: 168px;
    min-height: 44px;
    padding-inline: 22px;
    font-size: 15px;
  }
  .pe .solto {
    order: 1;
    min-height: 44px;
  }
  .fim {
    padding: 0 28px 20px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .fim summary {
    width: fit-content;
    padding: 6px 0;
    cursor: pointer;
  }
  .fim p {
    max-width: 620px;
  }
  .fim a {
    text-decoration: underline;
  }
  @media (max-width: 860px) {
    .alto {
      padding: 0 18px;
    }
    .dupla {
      grid-template-columns: minmax(0, 520px);
      align-content: start;
      gap: 18px;
      padding: 14px 18px 28px;
    }
    .dupla > :global(aside) {
      order: -1;
    }
    form {
      gap: 17px;
    }
    h1 {
      font-size: 25px;
    }
    .pe .tinta {
      flex: 1;
    }
    .fim {
      padding: 0 18px 18px;
    }
  }
  @media (max-width: 360px) {
    .registro {
      flex-wrap: wrap;
    }
  }
</style>
