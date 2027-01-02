<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { cabeNo, completa, planoPara, sabida, type Respostas as AsTres } from '../primeiro/respostas';
  import Respostas from '../primeiro/Respostas.svelte';
  import type { AreaId } from '../areas/tipos';
  import { ehErro, le, recado } from '../nucleo/api';
  import { primeiro } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import { WHATSAPP } from '../vitrine/contato';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type Plano from './OPlano.svelte';
  import { areaDoEndereco, cartoesDe, cupomDoEndereco, doSite, enderecoDe, entradaDe, faltaNaSenha, focoDe, fotoDe, jeitoDe, manda, planoDoEndereco, type Comeco, type CupomAberto, type Endereco, type Termos } from './dados';
  import { doAparelho, esqueceCriada, esqueceRascunho, guardaNaAba, guardaNoAparelho, jaCriada, lembraCriada, naAba, nada, type Escrito } from './guarda';

  /** A clínica nasce em quatro telas, e ao lado ela vai se formando com o que se escreve. O registro e o PIN ficam para depois de entrar. */
  type Onde = 'area' | 'jeito' | 'clinica' | 'acesso' | 'pedido' | 'pediu' | 'pronta';
  const PASSOS: Onde[] = ['area', 'jeito', 'clinica', 'acesso'];
  const NOMES: Partial<Record<Onde, string>> = { area: 'Profissão', jeito: 'Seu dia', clinica: 'Clínica', acesso: 'Acesso' };
  const NA_TELA: Partial<Record<Onde, string>> = { area: 'na escolha da profissão', jeito: 'nas três perguntas', clinica: 'nos dados da clínica', acesso: 'no e-mail e na senha' };
  /** O número que o painel conta. O 3 era de uma tela que não existe mais. */
  const DEGRAU: Partial<Record<Onde, number>> = { clinica: 2, acesso: 4 };

  let c = $state.raw<Comeco | null>(null);
  let fora = $state('');
  let vencido = $state(false);
  let onde = $state<Onde>('area');
  let f = $state<Escrito>(nada());
  let senha = $state('');
  let aceito = $state(false);
  let lendo = $state<Origem | null>(null);
  let erro = $state('');
  let indo = $state(false);
  /** O endereço conferido por último, e de quem ele é resposta. */
  let end = $state.raw<Endereco | null>(null);
  let conferindo = $state(false);
  let meu = $state(false);
  let trocaEnd = $state(false);
  /** O que se achou escrito de outro dia, e a clínica que já nasceu neste aparelho. */
  let voltou = $state(false);
  let criada = $state.raw(jaCriada());
  /** Veio do site com uma profissão que a compra ainda não aceita. */
  let quis = $state<AreaId | null>(null);
  let conta: Promise<number> | null = null;
  let titulo = $state<HTMLElement>();
  /** As telas de escrever. */
  let Depois = $state.raw<typeof import('./Depois.svelte').default>();
  /** Preço e cupom chegam logo depois da primeira pergunta: ninguém espera por eles para começar. */
  let OPlano = $state.raw<typeof Plano>();
  let cupom = $state.raw<CupomAberto | null>(null);
  let semCupom = $state('');

  const area = $derived(c?.areas?.find((a) => a.id === f.area) ?? null);
  /** Escolha guardada de outra visita só vale se ainda estiver na lista. */
  const plano = $derived(c?.planos?.find((p) => p.id === f.plano) ?? c?.planos?.find((p) => p.id === c!.plano) ?? null);
  /** Com quem trabalha, quem diz é a pessoa: o plano não muda a resposta. Só o convite de uma pessoa já vem respondido. */
  const umaSo = $derived(c?.jeito === 'sozinho');
  const tres = $derived(sabida({ com: f.com, recebe: f.recebe, vem: f.vem }, umaSo));
  const jeito = $derived(tres.com ? (tres.com === 'sozinho' ? 'sozinho' : 'equipe') : (c?.jeito ?? jeitoDe(f.area)));
  const cabe = $derived(cabeNo(plano, tres.com));
  /** O plano que a pessoa escolheu de propósito, no site ou aqui. */
  let dela = false;
  const atende = $derived(jeito === 'sozinho' || f.atende);
  /** Quem trabalha só costuma atender com o próprio nome: ele serve até a pessoa escrever outro. */
  const nome = $derived(f.nome.trim() || (jeito === 'sozinho' ? f.pessoa.trim() : ''));
  const passos = $derived((c?.area ? PASSOS.slice(1) : PASSOS).slice(0, c?.porta === 'fila' ? 1 : PASSOS.length));
  /** A conversa já começa dizendo em que tela a pessoa está. */
  const zap = $derived((c?.whatsapp || WHATSAPP).replace(/\D/g, ''));
  const falar = $derived(zap && onde !== 'pronta' ? `https://wa.me/${zap}?text=${encodeURIComponent(`Olá! Estou abrindo a minha clínica na Silvea, e parei ${NA_TELA[onde] ?? 'no começo'}. Podem me ajudar?`)}` : '');
  const n = $derived(c && c.porta !== 'fechada' ? passos.indexOf(onde) : -1);
  /** A regra da senha é a do servidor, com a lista das comuns: desce só na tela que a pede. */
  let falta = $state.raw(faltaNaSenha);
  $effect(() => {
    if (onde === 'acesso') void import('../acesso/senha').then((m) => void (falta = (s, e, n) => m.faltaNaSenha(s, '', e, n)), () => {});
  });
  const temTelefone = $derived(f.telefone.replace(/\D/g, '').length >= 10);
  const serve = $derived<Record<Onde, boolean>>({
    area: !!f.area,
    jeito: completa(tres),
    clinica: cabe && f.pessoa.trim().length > 1 && nome.length > 1 && !!end?.livre && end.slug === f.slug && !conferindo,
    acesso: /^\S+@\S+$/.test(f.email.trim()) && !falta(senha, f.email.trim(), [f.pessoa, nome]) && temTelefone && aceito,
    pedido: f.pessoa.trim().length > 1 && f.nome.trim().length > 1 && temTelefone,
    pediu: false,
    pronta: false,
  });

  onMount(async () => {
    // O segredo sai da barra de endereço logo: ela aparece em foto de tela.
    let g = naAba();
    const veio = location.hash.slice(1);
    // Convite novo não herda nada do que ficou de outro.
    if (veio && veio !== g.segredo) g = {};
    const segredo = veio || g.segredo || '';
    const busca = location.search || g.busca || '';
    const antes = g.f ?? doAparelho(segredo);
    if (antes) Object.assign(f, nada(), antes);
    if (veio || location.search) {
      history.replaceState(null, '', location.pathname);
      // Já guardado: se a rede cair agora, tentar de novo ainda sabe o convite, a profissão e o plano.
      // Aberta a página, a guarda passa a ser só o que se escreveu, e a busca sai dela.
      guardaNaAba({ ...g, segredo, busca });
    }
    try {
      const r = await manda<Comeco>('comeco', { convite: segredo || null }, true);
      // Uma profissão só não é pergunta.
      c = { ...r, area: r.area ?? (r.areas?.length === 1 && r.porta !== 'fila' ? r.areas[0]!.id : null) };
    } catch (e) {
      vencido = ehErro(e, 'convite_nao_vale');
      if (vencido) guardaNaAba(null);
      return void (fora = recado(e));
    }
    // Quase ninguém chega pedindo o que ainda não abriu: o nome de cada profissão só desce para quem pediu.
    const pediu = new URLSearchParams(busca).get('area');
    if (pediu && !segredo && !c.areas?.some((a) => a.id === pediu)) quis = await import('./aindanao').then((m) => m.aindaNao(busca, c!.areas ?? [], false), () => null);
    // Recarregar leva à lista: quem veio pela página errada escolhe a profissão certa.
    if (quis) guardaNaAba({ ...g, segredo, busca: '' });
    if (quis || c.porta === 'fechada') return;
    if (c.teste_dias !== null) void import('./OPlano.svelte').then((m) => (OPlano = m.default), () => {});
    void fazConta().catch(() => {});
    void traz().catch(() => {});
    if (c.area) f.area = c.area;
    onde = c.area ? 'jeito' : 'area';
    guarda = segredo;
    const noSite = planoDoEndereco(busca, c.planos ?? []);
    dela = noSite !== null;
    f.plano = noSite ?? f.plano;
    f.cupom = cupomDoEndereco(busca) || f.cupom;
    if (f.cupom && c.teste_dias !== null && c.porta !== 'fila') void poeCupom(f.cupom);
    // Quem escolheu a profissão no site não escolhe de novo, e pode voltar para trocar. Quem voltou segue de onde parou.
    if (!c.area) {
      f.area = areaDoEndereco(busca, c.areas ?? []) ?? c.areas?.find((a) => a.id === f.area)?.id ?? null;
      if (f.area) void vai(c.porta === 'fila' ? 'pedido' : 'jeito');
    }
    // Quem já tinha respondido volta para o que estava escrevendo.
    if (onde === 'jeito' && antes && completa(tres)) void vai('clinica');
    voltou = !!(antes?.nome || antes?.pessoa) && c.porta !== 'fila';
    if (nome) confere(0);
  });
  let guarda = $state<string | null>(null);
  // Recarregar, fechar a aba ou voltar outro dia não apaga o que já foi escrito. A senha não fica guardada.
  $effect(() => {
    if (guarda === null || onde === 'pronta') return;
    guardaNaAba({ segredo: guarda, f });
    guardaNoAparelho(guarda, f);
  });
  function doZero(): void {
    Object.assign(f, nada(), { area: c?.area ?? f.area, plano: f.plano, cupom: f.cupom, ...tres });
    end = null;
    meu = trocaEnd = voltou = false;
  }

  let espera: ReturnType<typeof setTimeout>;
  let vez = 0;
  /** Confere quando a pessoa para de escrever. Só a última resposta vale. */
  function confere(ja = 350): void {
    clearTimeout(espera);
    conferindo = true;
    const minha = ++vez;
    espera = setTimeout(async () => {
      if (!c || nome.length < 2) return void (conferindo = false);
      try {
        const r = await manda<Endereco>('endereco', { visita: c.visita, slug: meu ? f.slug : null, nome, area: f.area }, true);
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
  /** O código que não vale mostra o recado e sai do caminho: a clínica nasce do mesmo jeito, no preço cheio. */
  async function poeCupom(codigo: string): Promise<void> {
    f.cupom = codigo;
    cupom = null;
    semCupom = '';
    if (!codigo) return;
    try {
      const r = await manda<CupomAberto>('cupom', { visita: c!.visita, codigo }, true);
      if (f.cupom === codigo) f.cupom = (cupom = r).codigo;
    } catch (e) {
      if (f.cupom !== codigo) return;
      semCupom = recado(e);
      if (ehErro(e, 'cupom_nao_vale')) f.cupom = '';
    }
  }
  function escolhe(a: AreaId): void {
    f.area = a;
    void vai(c?.porta === 'fila' ? 'pedido' : 'jeito');
  }
  /** Quem diz com quem trabalha já escolheu o tamanho do plano. */
  function responde(r: AsTres): void {
    if (r.com && r.com !== f.com) f.plano = planoPara(c?.planos ?? [], r.com, plano, dela)?.id ?? f.plano;
    Object.assign(f, r);
  }
  function trocaPlano(id: string): void {
    dela = true;
    f.plano = id;
  }
  const ESCREVE: Onde[] = ['clinica', 'acesso', 'pedido'];
  const traz = async (): Promise<void> => void (Depois ??= (await import('./Depois.svelte')).default);
  /** Cada tela é uma volta do navegador: o gesto de voltar do celular vai para a anterior, e não para fora. */
  async function vai(para: Onde, anota = true): Promise<void> {
    erro = '';
    if (!Depois && ESCREVE.includes(para)) {
      try {
        await traz();
      } catch {
        return void (erro = 'A próxima tela não abriu. Confira a internet e toque de novo.');
      }
    }
    onde = para;
    if (anota) history.pushState({ onde: para }, '');
    const passo = DEGRAU[para];
    if (c && passo) void manda('passo', { visita: c.visita, passo, area: f.area }).catch(() => {});
    scrollTo({ top: 0 });
    await tick();
    (document.querySelector<HTMLElement>('main [data-foco]') ?? titulo)?.focus({ preventScroll: true });
  }
  function volta(e: PopStateEvent): void {
    if (!c || onde === 'pronta' || onde === 'pediu' || indo) return;
    const para = (e.state as { onde?: Onde } | null)?.onde ?? (c.area ? 'jeito' : 'area');
    void vai(para, false);
  }
  /** Começa junto com a tela e termina antes de mandar. Se o arquivo dela não veio, mandar tenta de novo. */
  function fazConta(): Promise<number | null> {
    if (!c?.enigma) return Promise.resolve(null);
    const { sal, bits } = c.enigma;
    return (conta ??= import('./conta').then((m) => m.resolve(sal, bits)).catch((x: unknown) => {
      conta = null;
      throw x;
    }));
  }
  async function segue(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || !serve[onde]) return;
    if (onde === 'area' && c?.porta === 'fila') return vai('pedido');
    if (onde === 'pedido') return pedeEntrada();
    if (onde !== 'acesso') {
      if (!f.nome.trim()) f.nome = nome;
      return vai(PASSOS[PASSOS.indexOf(onde) + 1]!);
    }
    indo = true;
    erro = '';
    if (c) void manda('passo', { visita: c.visita, passo: 5 }).catch(() => {});
    try {
      const r = await manda<{ slug: string; passe: string | null }>('criar', {
        visita: c!.visita, area: f.area, jeito, plano: plano?.id, cupom: c!.teste_dias === null ? null : f.cupom || null, nome: f.nome, slug: f.slug, pessoa: f.pessoa, atende,
        email: f.email, telefone: f.telefone, senha, termos: c!.termos, chegada: completa(tres) ? tres : null, conta: await fazConta(),
      }, true);
      guarda = null;
      guardaNaAba(null);
      esqueceRascunho();
      lembraCriada({ slug: r.slug, nome: f.nome.trim() });
      senha = '';
      onde = 'pronta';
      const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;
      setTimeout(() => location.assign(entradaDe(r.slug, r.passe)), parado ? 600 : 1900);
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'slug_repetido', 'slug_reservado', 'slug_invalido')) {
        await vai('clinica');
        meu = trocaEnd = true;
        confere(0);
      } else if (ehErro(x, 'so_fila')) await vai('pedido');
      else if (ehErro(x, 'termos_mudaram')) {
        // O texto trocou com a página aberta: a versão nova vem, e o aceite é outro.
        aceito = false;
        void le<Termos>('/abertura/termos', { publica: true }).then((t) => (c = { ...c!, termos: t.versao }), () => {});
      }
      else if (ehErro(x, 'cupom_nao_vale')) {
        cupom = null;
        f.cupom = '';
      }
      erro = recado(x) + (ehErro(x, 'cupom_nao_vale') ? ' Para seguir sem ele, no preço acima, é só tocar de novo.' : '');
    }
    indo = false;
  }
  async function pedeEntrada(): Promise<void> {
    indo = true;
    try {
      await manda('pedido', { visita: c!.visita, nome: f.pessoa, telefone: f.telefone, clinica: f.nome, area: f.area, plano: plano?.id, conta: await fazConta() }, true);
      guarda = null;
      guardaNaAba(null);
      esqueceRascunho();
      await vai('pediu');
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<svelte:window onpopstate={volta} />

{#snippet voltar(para: Onde)}<button type="button" class="bt solto" onclick={() => ((history.state as { onde?: Onde } | null)?.onde ? history.back() : void vai(para, false))}>Voltar</button>{/snippet}
{#snippet oPlano(i: number, fim = false)}{#if OPlano && c && plano}<OPlano {c} {plano} {fim} {i} {cupom} codigo={f.cupom} aviso={semCupom} {cabe} onsoeu={() => (f.com = 'sozinho')} onplano={trocaPlano} oncupom={poeCupom} />{/if}{/snippet}
{#snippet pergunta(t: string, p: string)}<div class="sobe"><h1 tabindex="-1" bind:this={titulo}>{t}</h1><p class="apoio">{p}</p></div>{/snippet}

{#snippet depois()}{#if Depois && (onde === 'clinica' || onde === 'acesso' || onde === 'pedido')}<Depois {onde} bind:f {jeito} {nome} {end} {conferindo} bind:trocaEnd bind:meu bind:senha bind:aceito {erro} {falta} {oPlano} {confere} onler={(e) => (lendo = origemDe(e))} />{/if}{/snippet}

<header class="alto">
  <a class="marca" href={doSite()}><Gota t={24} /><b>silvea</b></a>
  {#if n >= 0 && passos.length > 1}
    <ol class="trilha" aria-hidden="true">
      {#each passos as p, i (p)}<li class={{ feito: i < n, agora: i === n, pronto: i === n && serve[onde] }}>{NOMES[p]}</li>{/each}
    </ol>
    <span class="so-leitor" role="status">Passo {n + 1} de {passos.length}</span>
  {/if}
  {#if c && falar}<a class="bt solto fala" href={falar} target="_blank" rel="noopener"><span class="longo">Falar com uma pessoa</span><span class="breve">Ajuda</span></a>{/if}
  <a class="bt solto sai" href={doSite()}>Voltar ao site</a>
</header>

{#if fora || c?.porta === 'fechada' || quis}
  <main class="so">
    <img class="fundo" src={fotoDe(null, true)} alt="" />
    <div class="cartao sobe">
    <Gota t={44} />
    {#if fora}<h1>{vencido ? 'Este convite não vale mais' : 'Este link não abriu'}</h1><p class="apoio">{vencido ? 'Ele venceu ou já foi usado. Peça outro a quem mandou.' : fora}</p>
    {:else}{#await import('./AindaNao.svelte') then { default: AindaNao }}<AindaNao {quis} whatsapp={c?.whatsapp} />{:catch}<h1>Esta página não abriu</h1><p class="apoio">Confira a internet e atualize.</p>{/await}{/if}
    {#if fora && !vencido}<button class="bt" onclick={() => location.reload()}>Tentar de novo</button>{/if}
    {#if quis && c?.porta !== 'fechada'}<button class="bt solto" onclick={() => location.reload()}>Minha profissão é outra</button>{/if}
    <a class={['bt', fora ? 'tinta' : 'solto']} href={doSite()}>Conhecer a Silvea</a>
    </div>
  </main>
{:else if c}
  <main class={['dupla', onde]}>
    <form onsubmit={segue} novalidate aria-busy={indo}>
      {#key onde}
        {#if criada && (onde === 'area' || onde === 'jeito')}
          <!-- Quem parou no pagamento volta por aqui, sem lembrar do endereço. Do site, a profissão já vem escolhida e a primeira tela não aparece. -->
          <p class="recado surge" role="status"><span class="cresce">A {criada.nome} já foi criada neste aparelho.</span><a class="bt" href={entradaDe(criada.slug, null)}>Continuar nela</a><button type="button" class="bt solto" onclick={() => { esqueceCriada(); criada = null; }}>Abrir outra</button></p>
        {/if}
        {#if onde === 'area'}
          {@render pergunta('Qual é a sua profissão?', 'O sistema inteiro vem dela: o menu, a consulta e as palavras.')}
          <div class="areas" role="group" aria-label="Profissão">
            {#each c.areas as a, i (a.id)}
              <button type="button" class="opcao sobe" style:--i={i} aria-current={f.area === a.id} onclick={() => escolhe(a.id)}>
                <img sizes="(max-width: 397px) 45vw, 116px" srcset={cartoesDe(a.id)} style:object-position={focoDe(a.id)} alt="" width="480" height="480" />
                <span>{a.nome}</span>
              </button>
            {/each}
          </div>
          <p class="miudo">Já usa a Silvea? <a href="?achar">Achar o endereço da minha clínica</a></p>
        {:else if onde === 'jeito'}
          {@render pergunta('Como é o seu dia?', 'Três toques, e o primeiro dia já vem montado com o que é seu.')}
          <div class="sobe" style:--i="1"><Respostas r={tres} {umaSo} onmuda={responde} onpronto={() => void vai('clinica')} /></div>
        {:else if onde === 'clinica'}
          {@render pergunta('A sua clínica', area?.texto ?? 'Dá para mudar tudo depois.')}
          {#if voltou}<p class="recado surge" role="status"><span class="cresce">O que você já tinha escrito está aqui.</span><button type="button" class="bt solto" onclick={doZero}>Começar do zero</button></p>{/if}
          {@render depois()}
        {:else if onde === 'acesso'}
          {@render pergunta('Como você vai entrar?', c.teste_dias === 0 ? 'Depois daqui, só os dados da nota e o cartão.' : 'É a última tela.')}
          {@render depois()}
        {:else if onde === 'pedido'}
          {@render pergunta('Deixe o seu contato', 'Uma pessoa da Silvea lê e responde pelo WhatsApp com o seu link. Nada sai sozinho.')}
          {@render depois()}
        {:else if onde === 'pediu'}
          {@render pergunta('Recebemos', `${primeiro(f.pessoa.trim())}, o link da ${f.nome.trim()} chega no seu WhatsApp quando alguém da Silvea aprovar. Pode fechar esta página.`)}
        {:else}
          <div class="sobe" role="status"><h1>A {f.nome.trim()} está {c.teste_dias === 0 ? 'criada' : 'no ar'}</h1><p class="apoio">{c.teste_dias === 0 ? 'Falta só o pagamento. ' : ''}Abrindo {enderecoDe(f.slug)}</p></div>
        {/if}
      {/key}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if onde !== 'pediu' && onde !== 'pronta'}
        <div class="pe">
          {#if onde === 'pedido'}{@render voltar('area')}{:else if n > 0}{@render voltar(passos[n - 1]!)}{/if}
          {#if onde === 'jeito' ? serve.jeito : onde !== 'area' || f.area}<button class="bt tinta" disabled={indo || !serve[onde]}>{#if indo}<span class="girando"></span>{onde === 'pedido' ? 'Mandando' : 'Montando a clínica'}{:else}{onde === 'acesso' ? (c.teste_dias === 0 ? 'Criar e ir para o pagamento' : 'Abrir a clínica') : onde === 'pedido' ? 'Pedir o link' : 'Continuar'}{/if}</button>{/if}
        </div>
      {/if}
    </form>
    {#await import('./Nascendo.svelte')}<div class="lugar"></div>{:then { default: Nascendo }}<Nascendo area={area} {jeito} {nome} endereco={nome && f.slug ? enderecoDe(f.slug) : ''} pessoa={onde === 'area' ? '' : f.pessoa.trim()} {atende} pronta={onde === 'pronta'} teste={c.teste_dias} plano={plano?.nome ?? ''} {onde} tres={onde === 'jeito' && (f.com || f.recebe || f.vem) ? tres : null} respondido={onde !== 'jeito' || Boolean(f.com)} />{:catch}<div class="lugar"></div>{/await}
  </main>
{:else}
  <main class="so espera" role="status"><Gota t={44} /><span class="so-leitor">Abrindo</span></main>
{/if}

{#if lendo}{const de = $derived(lendo)}{#await import('./PopTermos.svelte') then { default: PopTermos }}<PopTermos {de} onleu={(v) => (c = { ...c!, termos: v })} onaceita={() => (aceito = true)} onfecha={() => (lendo = null)} />{:catch}<p class="erro" role="alert">Os termos não abriram. Recarregue a página: o que você escreveu continua aqui, menos a senha.</p>{/await}{/if}

<style>
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    height: 68px;
    padding: 0 clamp(18px, 3vw, 36px);
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }
  .marca b {
    font-size: 19px;
    font-weight: 650;
    letter-spacing: -0.03em;
  }
  .trilha {
    display: flex;
    gap: 6px;
  }
  .trilha li {
    position: relative;
    min-width: 92px;
    padding-top: 10px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 500;
  }
  .trilha li::before,
  .trilha li::after {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 3px;
    border-radius: 2px;
    background: var(--linha);
  }
  .trilha li::after {
    background: var(--cor);
    transform-origin: 0 0;
    scale: 0 1;
    transition: scale 520ms var(--curva);
  }
  .trilha .feito,
  .trilha .agora {
    color: var(--tinta);
  }
  .trilha .feito::after {
    scale: 1 1;
  }
  .trilha .agora::after {
    scale: 0.35 1;
  }
  .trilha .pronto::after {
    scale: 1 1;
  }
  main {
    min-height: calc(100dvh - 68px);
  }
  .so {
    position: relative;
    display: grid;
    place-items: center;
    margin: 0 12px 12px;
    min-height: calc(100dvh - 80px);
    padding: 24px;
    border-radius: 26px;
    overflow: hidden;
    text-align: center;
  }
  .so .fundo {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cartao {
    position: relative;
    display: grid;
    justify-items: center;
    gap: 12px;
    width: min(100%, 460px);
    padding: 36px 30px;
    border-radius: 24px;
    background: #fff;
    box-shadow: var(--sombra-alta);
  }
  .espera {
    animation: surge 300ms 500ms backwards;
  }
  .dupla {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: clamp(24px, 4vw, 64px);
    padding: 0 12px 12px clamp(18px, 3vw, 36px);
  }
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    align-content: center;
    justify-self: center;
    width: min(100%, 520px);
    padding: 24px 0 40px;
  }
  h1,
  .cartao :global(h1) {
    margin-bottom: 8px;
    font-family: Funnel, Inter, sans-serif;
    font-size: clamp(32px, 3.6vw, 46px);
    font-weight: 560;
    letter-spacing: -0.035em;
    line-height: 1.08;
    outline: none;
  }
  form .apoio {
    font-size: 15px;
  }
  .areas {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(116px, 1fr));
    gap: 10px;
  }
  .opcao {
    display: grid;
    gap: 7px;
    padding: 5px 5px 9px;
    border: 1px solid var(--linha);
    border-radius: 16px;
    text-align: left;
    font-size: 13px;
    font-weight: 500;
    line-height: 1.25;
    align-content: start;
    transition: translate 220ms var(--curva), box-shadow 220ms var(--curva), border-color 180ms;
  }
  .opcao:hover {
    translate: 0 -3px;
    box-shadow: var(--sombra);
  }
  .opcao[aria-current='true'] {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--cor);
    font-weight: 600;
  }
  .opcao img {
    width: 100%;
    height: 96px;
    object-fit: cover;
    border-radius: 11px;
  }
  .opcao span {
    padding: 0 5px;
  }
  .recado {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    padding: 10px 10px 10px 16px;
    border-radius: var(--r-g);
    background: var(--suave);
  }
  .recado .cresce {
    flex-basis: 220px;
  }
  .pe {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .pe .tinta {
    min-width: 180px;
    min-height: 48px;
    padding-inline: 24px;
    font-size: 15px;
  }
  .pe .solto {
    order: 1;
    min-height: 44px;
  }
  .fala {
    margin-left: auto;
  }
  .breve {
    display: none;
  }
  /* Guarda o espaço da foto enquanto ela vem: no celular ela é uma faixa em cima da pergunta. */
  @media (max-width: 860px) {
    .lugar {
      height: 132px;
    }
    .alto {
      gap: 12px;
    }
    .longo,
    .fala + .sai {
      display: none;
    }
    .breve {
      display: inline;
    }
    /* A trilha cede o lugar: em 320 o link de voltar saía da tela. */
    .trilha {
      flex: 0 1 154px;
      min-width: 0;
    }
    .trilha li {
      flex: 1;
      min-width: 0;
      padding-top: 3px;
      font-size: 0;
    }
    .sai {
      white-space: nowrap;
      font-size: 13px;
      padding-inline: 8px;
    }
    .dupla {
      grid-template-columns: minmax(0, 1fr);
      align-content: start;
      gap: 6px;
      padding: 0 12px 24px;
    }
    .dupla > :global(aside) {
      order: -1;
    }
    form {
      gap: 17px;
      padding: 14px 6px 24px;
    }
    .pe .tinta {
      flex: 1;
    }
  }
</style>
