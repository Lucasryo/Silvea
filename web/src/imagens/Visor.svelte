<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, tick } from 'svelte';
  import { escreve } from '../areas/numero';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { guardaNoAparelho, paraVer, pega } from '../nucleo/envio';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, partes } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import { dentroDaElipse } from './decodifica';
  import type { Dela } from './dela.svelte';
  import Fita from './Fita.svelte';
  import Lamina, { type Ferramenta } from './Lamina.svelte';
  import { anterior, conta, diz, frase, nomeDo, NOME_TIPO, temEscala, type Janela, type Olho } from './regra';
  import type { Curto, Estudo, Marca, Ponto, TipoMarca } from './tipos';
  import { Vista } from './vista.svelte';

  /**
   * O palco. A imagem ocupa tudo; as ferramentas são palavras, com a letra do teclado ao lado. Embaixo, o filme corre
   * com a gota, e a linha do tempo troca de visita ou põe a anterior ao lado.
   */
  interface Props {
    dela: Dela;
    abre: { estudo: string; imagem?: string | undefined; quadro?: number | undefined };
    nome: string;
    de?: Origem | undefined;
    leitura?: boolean;
    ontexto?: ((t: string) => void) | undefined;
    onmudou?: () => void;
    onfecha: () => void;
  }
  const { dela, abre, nome, de, leitura = false, ontexto, onmudou, onfecha }: Props = $props();
  const pode = $derived(!leitura && sessao.pode('EditarProntuario'));

  let dlg = $state() as HTMLDialogElement;
  let saindo = $state(false);
  let a = $state.raw<Vista | null>(null);
  let b = $state.raw<Vista | null>(null);
  let qual = $state(0);
  let juntos = $state(true);
  let erro = $state('');
  let comparando = $state(false);
  let ferramenta = $state<Ferramenta>('brilho');
  let rascunho = $state.raw<{ tipo: TipoMarca; pontos: Ponto[] } | null>(null);
  let nomeNovo = $state('');
  let acesa = $state('');
  let indo = $state(false);
  let papel = $state<{ url: string } | null>(null);
  let ajuda = $state(false);
  let mostraMedidas = $state(false);
  /** As marcas do que está aberto. Ficam fora do exame para a tela mudar na hora em que se mede. */
  let marcas = $state.raw<Record<string, Marca[]>>({});
  let folhas = $state<(Lamina | null)[]>([null, null]);

  const v = $derived(qual === 1 && b ? b : a);
  const outra = $derived(qual === 1 && b ? a : b);
  const dia = (q: string): string => diaCheio(partes(q, sessao.fuso).dia);
  const legenda = (x: Vista): string => `${nomeDo(x.estudo)}, ${dia(x.estudo.feito_em)} às ${horaDe(x.estudo.feito_em, sessao.fuso)}`;
  const daqui = $derived(v ? (marcas[v.estudo.id] ?? []) : []);
  const FERR: { v: Ferramenta; t: string; k: string }[] = [
    { v: 'brilho', t: 'Brilho', k: 'B' }, { v: 'mover', t: 'Mover', k: 'V' }, { v: 'distancia', t: 'Distância', k: 'D' },
    { v: 'angulo', t: 'Ângulo', k: 'A' }, { v: 'elipse', t: 'Área', k: 'E' }, { v: 'nota', t: 'Nota', k: 'N' },
  ];

  async function traz(id: string, imagem?: string, quadro?: number): Promise<Vista> {
    const e = await le<Estudo>(`/imagens/estudos/${id}`);
    marcas = { ...marcas, [e.id]: e.marcas };
    return new Vista(e, imagem, quadro);
  }
  let vez = 0;
  async function vai(id: string, imagem?: string, quadro?: number): Promise<void> {
    const n = ++vez;
    erro = '';
    rascunho = null;
    try {
      const x = await traz(id, imagem, quadro);
      if (n !== vez) return x.larga();
      if (qual === 1 && b) {
        b.larga();
        b = x;
      } else {
        a?.larga();
        a = x;
      }
    } catch (e) {
      if (n === vez) erro = recado(e);
    }
  }
  async function naFita(c: Curto): Promise<void> {
    if (!comparando || !a) return vai(c.id);
    if (c.id === a.estudo.id) return avisos.mostra('Este já está na tela. Escolha outra visita.');
    comparando = false;
    try {
      const x = await traz(c.id);
      b?.larga();
      b = x;
      // Os dois nascem do mesmo jeito: a comparação começa justa.
      if (juntos) x.olho = a.olho;
      qual = 0;
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  function compara(): void {
    if (b) {
      b.larga();
      b = null;
      qual = 0;
      return;
    }
    const l = dela.estudos, i = l.findIndex((e) => e.id === a?.estudo.id);
    // O mesmo exame na visita anterior é quase sempre o que se quer; depois, o mesmo tipo. Sem ela, a pessoa escolhe na fita.
    const igual = (e: Curto): boolean => e.modalidade === a?.estudo.modalidade;
    const antes = l.slice(i + 1).find((e) => igual(e) && semAcento(nomeDo(e)) === semAcento(nomeDo(l[i]!))) ?? l.slice(i + 1).find(igual) ?? l.find((e) => e.id !== a?.estudo.id && igual(e));
    comparando = true;
    if (antes) void naFita(antes);
  }
  function larga(): void {
    a?.larga();
    b?.larga();
    if (papel) URL.revokeObjectURL(papel.url);
  }
  onMount(() => {
    dlg.showModal();
    const cx = de ? de.x + de.w / 2 : innerWidth / 2, cy = de ? de.y + de.h / 2 : innerHeight / 2;
    dlg.style.setProperty('--gx', `${cx}px`);
    dlg.style.setProperty('--gy', `${cy}px`);
    dlg.focus({ preventScroll: true });
    void vai(abre.estudo, abre.imagem, abre.quadro);
    return larga;
  });
  function fecha(): void {
    if (saindo) return;
    saindo = true;
    setTimeout(() => {
      dlg?.close();
      onfecha();
    }, 140);
  }

  function olho(i: number, o: Olho): void {
    const [x, y] = i ? [b, a] : [a, b];
    if (x) x.olho = o;
    if (juntos && y) y.olho = { ...y.olho, zoom: o.zoom, x: o.x, y: o.y };
  }
  function janela(i: number, j: Janela): void {
    const [x, y] = i ? [b, a] : [a, b];
    if (!x) return;
    x.minha = j;
    if (juntos && y) y.segue(j, x.dela);
  }
  function passa(d: number): void {
    v?.passa(d);
    if (juntos && outra && outra.n > 1 && (v?.n ?? 1) > 1) outra.passa(d);
    rascunho = null;
  }
  function toca(): void {
    const l = juntos && b ? [a, b] : [v];
    const parado = !v?.tocando;
    rascunho = null;
    for (const x of l) if (parado) x?.toca(); else x?.para();
  }
  const muda = (faz: (o: Olho) => Olho): void => void [a, b].forEach((x) => x && (x === v || juntos) && (x.olho = faz(x.olho)));
  const gira = (): void => muda((o) => ({ ...o, giro: ((o.giro + 1) % 4) as Olho['giro'], x: 0, y: 0 }));
  const espelha = (): void => muda((o) => ({ ...o, espelho: !o.espelho }));
  const inverte = (): void => void [a, b].forEach((x) => x && (x === v || juntos) && (x.inverte = !x.inverte));
  const inteira = (): void => void [a, b].forEach((x) => x && (x === v || juntos) && x.inteira());

  // Medir.
  const completo = $derived(Boolean(rascunho && rascunho.pontos.length === { nota: 1, distancia: 2, elipse: 2, angulo: 3 }[rascunho.tipo] && (rascunho.tipo === 'nota' || Math.hypot(rascunho.pontos[1]![0] - rascunho.pontos[0]![0], rascunho.pontos[1]![1] - rascunho.pontos[0]![1]) > 1)));
  const valor = $derived(rascunho && v && completo ? conta(rascunho.tipo, v.dados, rascunho.pontos) : null);
  const cinza = $derived(rascunho?.tipo === 'elipse' && completo && v?.atual ? dentroDaElipse(v.atual, v.dados, rascunho.pontos[0]!, rascunho.pontos[1]!) : null);
  /** Os nomes que esta pessoa já teve em medidas iguais. Usar o mesmo nome é o que faz a linha no tempo. */
  const nomes = $derived(rascunho && valor ? dela.medidas.filter((m) => m.unidade === valor.unidade).map((m) => m.nome).slice(0, 5) : []);
  const parecido = $derived(nomes.find((n) => semAcento(n) === semAcento(nomeNovo.trim())));
  function pegaFerramenta(f: Ferramenta, teclado = false): void {
    ferramenta = f;
    rascunho = null;
    v?.para();
    outra?.para();
    if (teclado && f !== 'brilho' && f !== 'mover' && v?.atual) folhas[qual]?.nasceNoMeio(f);
  }
  async function guarda(): Promise<void> {
    if (!rascunho || !completo || indo || !v?.imagem) return;
    const r = rascunho, x = v, estudo = x.estudo.id, titulo = (parecido ?? nomeNovo).trim();
    if (r.tipo === 'nota' && !titulo) return void dlg.querySelector<HTMLInputElement>('.novo input')?.focus();
    indo = true;
    try {
      const m = await pede<Marca>('POST', `/imagens/estudos/${estudo}/marcas`, { id: uuid7(), instancia_id: x.imagem!.id, quadro: x.q, tipo: r.tipo, pontos: r.pontos.map(([p, q]) => [Math.round(p * 100) / 100, Math.round(q * 100) / 100]), nome: titulo || null, media: cinza?.media ?? null, desvio: cinza?.desvio ?? null });
      marcas = { ...marcas, [estudo]: [...(marcas[estudo] ?? []), m] };
      rascunho = null;
      nomeNovo = '';
      acesa = m.id;
      mostraMedidas = true;
      void dela.busca();
      onmudou?.();
      dlg.focus({ preventScroll: true });
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
  async function apaga(m: Marca): Promise<void> {
    try {
      await pede('DELETE', `/imagens/marcas/${m.id}`, { versao: m.versao });
      marcas = Object.fromEntries(Object.entries(marcas).map(([k, l]) => [k, l.filter((x) => x.id !== m.id)]));
      avisos.mostra('Medida apagada.');
      void dela.busca();
      onmudou?.();
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga', 'nao_encontrado')) void rele(v!.estudo.id);
    }
  }
  /** Desfeito, refeito ou medido em outro computador: as marcas daqui seguem. */
  async function rele(id: string): Promise<void> {
    try {
      marcas = { ...marcas, [id]: (await le<Estudo>(`/imagens/estudos/${id}`)).marcas };
    } catch {
      /* A tela continua com o que tem. */
    }
  }
  let antesMedidas = '';
  $effect(() => {
    // A lista da pessoa andou por outro motivo que não esta tela: vale conferir as marcas abertas.
    const agora = JSON.stringify([a?.estudo.id, b?.estudo.id].map((id) => dela.estudos.find((e) => e.id === id)?.marcas));
    if (antesMedidas && agora !== antesMedidas) [a, b].forEach((x) => x && (marcas[x.estudo.id]?.length ?? 0) !== dela.estudos.find((e) => e.id === x.estudo.id)?.marcas && void rele(x.estudo.id));
    antesMedidas = agora;
  });
  function mostra(m: Marca): void {
    if (!v) return;
    acesa = m.id;
    const i = v.imagens.findIndex((x) => x.id === m.instancia_id);
    if (i >= 0 && (i !== v.i || m.quadro !== v.q)) {
      v.para();
      v.troca(i, m.quadro);
    }
  }
  function noTexto(m: Marca): void {
    const x = v!, p = anterior(dela.medidas, m.nome, m.unidade, x.estudo.id);
    ontexto?.(frase(m, nomeDo(x.estudo), dia(x.estudo.feito_em), p && { valor: p.valor, dia: dia(p.feito_em) }));
    avisos.mostra(`Entrou no texto da ${pal.ato}.`);
  }
  const mudouDesde = (m: Marca): string => {
    const p = v && anterior(dela.medidas, m.nome, m.unidade, v.estudo.id);
    return p ? `Em ${dia(p.feito_em)}: ${diz(p.valor, m.unidade)}` : '';
  };
  async function baixa(): Promise<void> {
    if (!v?.imagem) return;
    try {
      const f = await pega(`/imagens/instancias/${v.imagem.id}/arquivo`);
      guardaNoAparelho(f.blob, f.nome || `imagem.${v.imagem.formato === 'dicom' ? 'dcm' : v.imagem.formato}`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  // Exame em papel (PDF solto ou dentro do DICOM).
  $effect(() => {
    const i = v?.ehPapel ? v.imagem : null;
    let vivo = true;
    papel = null;
    if (!i) return;
    const p = i.dados.pdf;
    void pega(`/imagens/instancias/${i.id}/arquivo${p ? `?de=${p[0]}&n=${p[1]}` : ''}`).then(async ({ blob }) => {
      const x = await paraVer(blob);
      if (x && vivo) papel = x;
      else if (x) URL.revokeObjectURL(x.url);
      else erro = 'Este arquivo não abriu. Baixe para ver.';
    }, (e: unknown) => (erro = recado(e)));
    return () => {
      vivo = false;
      if (papel) URL.revokeObjectURL(papel.url);
    };
  });

  function tecla(e: KeyboardEvent): void {
    const t = e.target as HTMLElement;
    if (t.closest('input, textarea, select') || e.ctrlKey || e.metaKey || e.altKey) return;
    const noBotao = t.closest('button') && (e.key === 'Enter' || e.key === ' ');
    if (noBotao && !(e.key === 'Enter' && t.closest('.ponta'))) return;
    const k = e.key.toLowerCase();
    const f = FERR.find((x) => x.k.toLowerCase() === k);
    const faz: Record<string, () => void> = {
      arrowleft: () => passa(-1), arrowright: () => passa(1), arrowup: () => v?.troca(v.i - 1), arrowdown: () => v?.troca(v.i + 1),
      home: () => void v?.vai(0), end: () => void v?.vai(v.n - 1), ' ': toca, '+': () => folhas[qual]?.perto(1.25), '=': () => folhas[qual]?.perto(1.25), '-': () => folhas[qual]?.perto(0.8),
      0: inteira, g: gira, s: espelha, i: inverte, c: compara, enter: () => void guarda(), '?': () => (ajuda = !ajuda),
    };
    if (f) {
      if (f.v === 'brilho' || f.v === 'mover' || pode) pegaFerramenta(f.v, true);
    } else if (t.closest('.fita, .medidas') && k.startsWith('arrow')) return;
    else if (faz[k]) faz[k]();
    else return;
    e.preventDefault();
  }
  function esc(e: Event): void {
    e.preventDefault();
    if (ajuda) ajuda = false;
    else if (rascunho) {
      rascunho = null;
      dlg.focus({ preventScroll: true });
    } else if (comparando) comparando = false;
    else if (ferramenta !== 'brilho') ferramenta = 'brilho';
    else fecha();
  }
  // Mediu: o nome é a próxima coisa a dizer. No dedo o teclado não sobe sozinho por cima da imagem.
  let foi = false;
  $effect(() => {
    if (completo && !foi && matchMedia('(pointer: fine)').matches && rascunho?.tipo === 'nota') void tick().then(() => dlg.querySelector<HTMLInputElement>('.novo input')?.focus());
    foi = completo;
  });
  const conto = $derived(v && v.n > 1 ? `Quadro ${v.q + 1} de ${v.n}` : v && v.imagens.length > 1 ? `Imagem ${v.i + 1} de ${v.imagens.length}` : '');
  const quanto = (m: { media: number; desvio: number }): string => `média ${escreve(m.media, 0)}, variação ${escreve(m.desvio, 0)}`;
  const nota = $derived(!v || v.motivo || v.ehPapel || !v.atual ? '' : !temEscala(v.dados) ? 'Sem escala: o aparelho não disse o tamanho do ponto. O ângulo continua valendo.' : v.dados.no_detector ? 'Medida no detector: o osso de verdade é um pouco menor, conforme a distância.' : '');
</script>

{#snippet quem(x: Vista, i: number)}
  <div class={['metade', { escolhida: b && qual === i }]}>
    <Lamina bind:this={folhas[i]} v={x} {ferramenta} rascunho={qual === i ? rascunho : null} marcas={marcas[x.estudo.id] ?? []} {acesa} nome="{legenda(x)}. {conto}" onolho={(o) => olho(i, o)} onjanela={(j) => janela(i, j)} onpega={() => { if (qual !== i) { qual = i; rascunho = null; } }} onrascunho={(r) => (rascunho = r)} onpassa={passa} onmarca={(m) => { acesa = m.id; mostraMedidas = true; }} />
    {#if b}<button class="rotulo corta" aria-pressed={qual === i} onclick={() => (qual = i)}>{legenda(x)}</button>{/if}
    {#if x.dados.lado}<span class="lado">{x.dados.lado === 'L' ? 'Esquerdo' : 'Direito'}</span>{/if}
    {#if x.erro || x.motivo}<div class="nada"><p>{x.erro || x.motivo}</p><p>{#if x.erro}<button class="bt" onclick={() => x.vai(x.q)}>Tentar de novo</button>{/if}<button class="bt" onclick={baixa}>Baixar o arquivo</button></p></div>
    {:else if !x.atual && !x.ehPapel}<div class="espera" role="status"><span class="so-leitor">Abrindo a imagem</span></div>{/if}
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dlg} class={['sempre-claro', { saindo }]} aria-label="Exames de imagem de {nome}" tabindex="-1" oncancel={esc} onkeydown={tecla}>
  <span class="gota" aria-hidden="true"></span>
  <div class="palco">
    <header>
      <div class="cresce titulo"><h2 class="corta">{v ? nomeDo(v.estudo) : 'Abrindo'}</h2><p class="corta">{nome}{v ? `, ${dia(v.estudo.feito_em)} às ${horaDe(v.estudo.feito_em, sessao.fuso)}` : ''}{v?.estudo.aparelho ? `, ${v.estudo.aparelho}` : ''}</p></div>
      {#if dela.estudos.length > 1}<button class="t" onclick={compara} disabled={!a}>{b ? 'Ver um só' : 'Comparar'}</button>{/if}
      {#if b}<button class="t" aria-pressed={juntos} onclick={() => (juntos = !juntos)}>Juntos</button>{/if}
      <button class="t grande" onclick={baixa} disabled={!v?.imagem}>Baixar</button>
      <button class="t grande" aria-expanded={ajuda} onclick={() => (ajuda = !ajuda)}>Teclas</button>
      <button class="t" onclick={fecha}>Fechar</button>
    </header>

    <nav class="ferramentas" aria-label="Ferramentas">
      {#each FERR as f (f.v)}{#if f.v === 'brilho' || f.v === 'mover' || pode}<button class="t" aria-pressed={ferramenta === f.v} disabled={!v?.atual} onclick={(e) => pegaFerramenta(f.v, e.detail === 0)}><span>{f.t}</span><kbd aria-hidden="true">{f.k}</kbd></button>{/if}{/each}
      <hr />
      {#each [{ t: 'Girar', k: 'G', faz: gira }, { t: 'Espelhar', k: 'S', faz: espelha }, { t: 'Inverter', k: 'I', faz: inverte }, { t: 'Voltar', k: '0', faz: inteira }] as x (x.t)}<button class="t" disabled={!v?.atual} onclick={x.faz} title={x.t === 'Voltar' ? 'A imagem inteira, com o brilho do aparelho' : undefined}><span>{x.t}</span><kbd aria-hidden="true">{x.k}</kbd></button>{/each}
    </nav>

    <main class={{ dois: b }}>
      {#if papel}<iframe src={papel.url} title={v ? nomeDo(v.estudo) : 'Documento'}></iframe>
      {:else if erro}<div class="nada"><p>{erro}</p><p><button class="bt" onclick={() => vai(v?.estudo.id ?? abre.estudo)}>Tentar de novo</button></p></div>
      {:else}
        {#if a}{@render quem(a, 0)}{:else}<div class="espera" role="status"><span class="so-leitor">Abrindo o exame</span></div>{/if}
        {#if b}{@render quem(b, 1)}{/if}
      {/if}
      {#if rascunho && completo}
        <form class="novo" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
          <p aria-live="polite"><b>{rascunho.tipo === 'nota' ? 'Nota' : diz(valor?.valor ?? null, valor?.unidade ?? null)}</b>{#if cinza}<small>{quanto(cinza)}</small>{/if}</p>
          <input bind:value={nomeNovo} maxlength="60" placeholder={rascunho.tipo === 'nota' ? 'O que é isto?' : 'O que você mediu?'} aria-label={rascunho.tipo === 'nota' ? 'Texto da nota' : 'Nome da medida'} autocomplete="off" />
          {#if nomes.length && !parecido}<div class="prontos">{#each nomes as n (n)}<button type="button" onclick={() => { nomeNovo = n; void guarda(); }}>{n}</button>{/each}</div>{/if}
          <button class="bt tinta" disabled={indo}>Guardar</button><button type="button" class="t" onclick={() => (rascunho = null)}>Descartar</button>
        </form>
      {:else if ferramenta !== 'brilho' && ferramenta !== 'mover' && v?.atual}<p class="dica">{ferramenta === 'nota' ? 'Toque onde quer anotar' : ferramenta === 'angulo' ? 'Arraste a primeira perna e toque na ponta da outra' : 'Arraste de uma ponta à outra'}</p>
      {:else if comparando}<p class="dica">Escolha a outra visita na linha do tempo</p>{/if}
    </main>

    <aside class={['medidas', { aberta: mostraMedidas }]} aria-label="Medidas e notas">
      <button class="puxa" aria-expanded={mostraMedidas} onclick={() => (mostraMedidas = !mostraMedidas)}>Medidas{daqui.length ? ` (${daqui.length})` : ''}</button>
      <div class="rola">
        <h3>Medidas</h3>
        {#each daqui as m (m.id)}
          <article class={['sobe', { acesa: acesa === m.id }]}>
            <button class="ver" onclick={() => mostra(m)}><b>{m.nome ?? NOME_TIPO[m.tipo]}</b>{#if m.tipo !== 'nota'}<span class="valor">{diz(m.valor, m.unidade)}</span>{/if}{#if m.media !== null && m.desvio !== null}<small>{quanto({ media: m.media, desvio: m.desvio })}</small>{/if}{#if mudouDesde(m)}<small>{mudouDesde(m)}</small>{/if}<small>{m.minha ? 'Você' : m.por}, {dia(m.quando)}</small></button>
            {#if (ontexto && !leitura) || (m.minha && pode)}<p class="acoes">{#if ontexto && !leitura}<button onclick={() => noTexto(m)}>Pôr no texto</button>{/if}{#if m.minha && pode}<button onclick={() => apaga(m)}>Apagar</button>{/if}</p>{/if}
          </article>
        {:else}<p class="vazio">{pode ? 'O que você medir fica aqui, com o seu nome. Dê o mesmo nome em cada visita e a linha do tempo mostra o quanto mudou.' : 'Ninguém mediu nada neste exame.'}</p>{/each}
        {#if v?.estudo.pedido?.indicacao}<h3>Por que foi pedido</h3><p class="vazio">{v.estudo.pedido.indicacao}</p>{/if}
        {#if nota}<p class="aviso">{nota}</p>{/if}
        <p class="aviso">Visor para consulta. Não é estação de laudo.</p>
      </div>
    </aside>

    <footer>
      {#if v && conto && !v.motivo && !v.ehPapel}
        <div class="filme">
          {#if v.n > 1}
            <button class="toca" onclick={toca}>{v.tocando ? 'Parar' : 'Tocar'}</button>
            <div class="trilho" style:--p={v.n > 1 ? v.q / (v.n - 1) : 0} data-chegaram={v.chegaram}>
              <svg aria-hidden="true" viewBox="0 0 {v.n} 1" preserveAspectRatio="none">{#key v.chegaram}{#each v.quadros?.tem ?? [] as t, i (i)}{#if t}<rect x={i} width="1.02" height="1" />{/if}{/each}{/key}</svg>
              <i aria-hidden="true"></i>
              <input type="range" min="0" max={v.n - 1} value={v.q} aria-label="Quadro" aria-valuetext={conto} oninput={(e) => { v!.para(); rascunho = null; void v!.vai(+e.currentTarget.value); }} />
            </div>
          {:else}<button class="t" disabled={v.i === 0} onclick={() => v!.troca(v!.i - 1)}>Anterior</button><button class="t" disabled={v.i === v.imagens.length - 1} onclick={() => v!.troca(v!.i + 1)}>Próxima</button>{/if}
          <span class="conto">{conto}{#if v.n > 1}<small>{v.ritmo.dele ? `${escreve(1000 / v.ritmo.ms, 0)} por segundo, como no aparelho` : 'O aparelho não disse a velocidade'}</small>{/if}</span>
          {#if v.n > 1 && v.imagens.length > 1}<button class="t" disabled={v.i === 0} onclick={() => v!.troca(v!.i - 1)}>Anterior</button><button class="t" disabled={v.i === v.imagens.length - 1} onclick={() => v!.troca(v!.i + 1)}>Próximo</button>{/if}
        </div>
      {/if}
      {#if dela.estudos.length > 1}<div class={['naFita', { chama: comparando }]}><Fita escuro estudos={dela.estudos} qual={v?.estudo.id ?? ''} outra={outra?.estudo.id ?? ''} onabre={(c) => void naFita(c)} /></div>{/if}
    </footer>

    {#if ajuda}
      <div class="ajuda" role="note">
        <h3>No teclado</h3>
        <dl>{#each [['Setas para os lados', 'passam os quadros'], ['Setas para cima e para baixo', 'trocam de imagem'], ['Espaço', 'toca e para o filme'], ['+ e -', 'aproximam e afastam'], ['D, A, E, N', 'medem no meio da tela; as setas levam cada ponta'], ['Enter', 'guarda a medida'], ['C', 'põe a visita anterior ao lado'], ['0', 'volta a imagem ao começo'], ['Esc', 'larga a ferramenta, depois fecha']] as [t, d] (t)}<dt>{t}</dt><dd>{d}</dd>{/each}</dl>
        <button class="t" onclick={() => (ajuda = false)}>Entendi</button>
      </div>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    --painel: #17181a;
    --borda: #2c2d30;
    --claro: #f1f1ef;
    --meio: #b4b5b8;
    position: fixed;
    inset: 0;
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--claro);
    outline: none;
  }
  dialog::backdrop {
    background: none;
  }
  .palco {
    display: grid;
    grid-template: 'alto alto alto' auto 'ferr meio lado' minmax(0, 1fr) 'ferr pe lado' auto / 116px minmax(0, 1fr) 264px;
    width: 100%;
    height: 100%;
    background: #0b0b0c;
    /* O palco se abre da gota, no ponto em que a imagem foi tocada. */
    animation: abre 460ms var(--curva);
  }
  .saindo .palco {
    opacity: 0;
    transition: opacity 140ms;
  }
  .gota {
    position: fixed;
    z-index: 1;
    top: var(--gy);
    left: var(--gx);
    width: 30px;
    height: 30px;
    margin: -15px;
    border-radius: 50% 4px 50% 50%;
    background: var(--cor);
    pointer-events: none;
    animation: some 420ms var(--curva) forwards;
  }
  @keyframes abre {
    from {
      clip-path: circle(12px at var(--gx) var(--gy));
    }
    to {
      clip-path: circle(150vmax at var(--gx) var(--gy));
    }
  }
  @keyframes some {
    from {
      rotate: -45deg;
    }
    to {
      rotate: -45deg;
      scale: 5;
      opacity: 0;
    }
  }
  header {
    grid-area: alto;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 10px 8px 18px;
    border-bottom: 1px solid var(--borda);
    background: var(--painel);
  }
  .titulo {
    min-width: 0;
  }
  h2 {
    font-size: 15px;
    line-height: 1.3;
  }
  header p {
    color: var(--meio);
    font-size: 13px;
  }
  .t {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 34px;
    padding: 0 11px;
    border-radius: var(--r);
    color: var(--claro);
    font-weight: 550;
    white-space: nowrap;
    transition: background-color 140ms;
  }
  .t:hover {
    background: #26272a;
  }
  .t[aria-pressed='true'] {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  dialog :global(.bt:not(.tinta)) {
    color: var(--tinta);
  }
  .t:disabled {
    color: #6d6f73;
  }
  .ferramentas {
    grid-area: ferr;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 8px;
    border-right: 1px solid var(--borda);
    background: var(--painel);
    overflow: auto;
    scrollbar-width: none;
  }
  .ferramentas hr {
    margin: 8px 4px;
    border: 0;
    border-top: 1px solid var(--borda);
  }
  kbd {
    color: #8d8f93;
    font: 500 12px/1 inherit;
    font-family: inherit;
  }
  [aria-pressed='true'] kbd {
    color: inherit;
  }
  main {
    grid-area: meio;
    position: relative;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    min-height: 0;
    background: #000;
  }
  main.dois {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 2px;
    background: var(--borda);
  }
  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    background: #fff;
  }
  .metade {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .dois .metade {
    animation: chega 320ms var(--curva);
  }
  @keyframes chega {
    from {
      opacity: 0;
      translate: 24px 0;
    }
  }
  .rotulo {
    position: absolute;
    top: 8px;
    left: 8px;
    max-width: calc(100% - 16px);
    min-height: 30px;
    padding: 0 10px;
    border-radius: var(--r-p);
    background: rgb(23 24 26 / 0.86);
    font-size: 13px;
  }
  .escolhida .rotulo {
    box-shadow: inset 0 -2px var(--cor);
  }
  .lado {
    position: absolute;
    right: 12px;
    bottom: 10px;
    color: var(--meio);
    font-size: 13px;
  }
  .espera {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .espera::after {
    content: '';
    width: 18px;
    height: 18px;
    border-radius: 50% 3px 50% 50%;
    background: var(--cor);
    rotate: -45deg;
    animation: pulsa 1.1s ease-in-out infinite;
  }
  @keyframes pulsa {
    50% {
      scale: 0.6;
      opacity: 0.5;
    }
  }
  .nada {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 14px;
    padding: 24px;
    text-align: center;
  }
  .nada p {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    max-width: 420px;
  }
  .novo,
  .dica {
    position: absolute;
    bottom: 14px;
    left: 50%;
    translate: -50%;
    border: 1px solid var(--borda);
    border-radius: var(--r-g);
    background: rgb(23 24 26 / 0.95);
    animation: sobe 220ms var(--curva);
  }
  .dica {
    padding: 8px 14px;
    color: var(--claro);
    white-space: nowrap;
    pointer-events: none;
  }
  @keyframes sobe {
    from {
      opacity: 0;
      translate: -50% 10px;
    }
  }
  .novo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    width: max-content;
    max-width: calc(100% - 20px);
    padding: 10px 12px;
  }
  .novo b {
    display: block;
    color: var(--cor);
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }
  .novo small,
  .medidas small {
    display: block;
    color: var(--meio);
    font-size: 12.5px;
  }
  .novo input {
    flex: 1 1 170px;
    min-width: 0;
    height: 36px;
    padding: 0 11px;
    border: 1px solid #46474b;
    border-radius: var(--r);
    background: #0b0b0c;
    color: #fff;
  }
  .prontos {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .prontos button {
    min-height: 34px;
    padding: 0 11px;
    border: 1px solid #46474b;
    border-radius: 99px;
    white-space: nowrap;
  }
  .prontos button:hover {
    border-color: var(--cor);
  }
  .medidas {
    grid-area: lado;
    min-height: 0;
    border-left: 1px solid var(--borda);
    background: var(--painel);
  }
  .puxa {
    display: none;
  }
  .rola {
    height: 100%;
    padding: 14px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: #46474b transparent;
  }
  .medidas h3 {
    margin-bottom: 8px;
    font-size: 13.5px;
  }
  .medidas article + article {
    margin-top: 6px;
  }
  .medidas article {
    border: 1px solid var(--borda);
    border-radius: var(--r);
    transition: border-color 180ms;
  }
  .medidas .acesa {
    border-color: var(--cor);
  }
  .ver {
    display: block;
    width: 100%;
    padding: 9px 11px;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .valor {
    display: block;
    font-size: 18px;
    font-weight: 600;
    line-height: 1.35;
    font-variant-numeric: tabular-nums;
  }
  .acoes {
    display: flex;
    gap: 2px;
    padding: 0 4px 4px;
  }
  .acoes button {
    min-height: 34px;
    padding: 0 8px;
    border-radius: var(--r-p);
    color: var(--claro);
    font-weight: 550;
    text-decoration: underline;
    text-decoration-color: #6d6f73;
    text-underline-offset: 3px;
  }
  .acoes button:hover {
    background: #26272a;
  }
  .vazio {
    color: var(--meio);
    line-height: 1.5;
  }
  .medidas .vazio + h3 {
    margin-top: 18px;
  }
  .aviso {
    margin-top: 16px;
    color: #a3a5a9;
    font-size: 12.5px;
    line-height: 1.45;
  }
  footer {
    grid-area: pe;
    min-width: 0;
    border-top: 1px solid var(--borda);
    background: var(--painel);
  }
  .filme {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px;
  }
  .toca {
    flex: none;
    min-width: 72px;
    min-height: 34px;
    padding: 0 14px;
    text-align: center;
    border-radius: var(--r);
    background: var(--cor);
    color: var(--sobre-cor);
    font-weight: 600;
  }
  .conto {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .conto small {
    display: block;
    color: var(--meio);
    font-size: 12px;
  }
  .trilho {
    position: relative;
    flex: 1;
    min-width: 80px;
    height: 34px;
  }
  .trilho svg {
    position: absolute;
    top: 15px;
    left: 0;
    width: 100%;
    height: 4px;
    border-radius: 4px;
    background: #37383c;
  }
  .trilho rect {
    fill: #85878b;
  }
  .trilho i {
    position: absolute;
    top: 9px;
    left: calc(var(--p) * 100%);
    width: 16px;
    height: 16px;
    margin-left: -8px;
    border-radius: 50% 3px 50% 50%;
    background: var(--cor);
    rotate: -45deg;
    pointer-events: none;
  }
  .trilho input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  .trilho:focus-within {
    outline: 2px solid var(--cor);
    outline-offset: 2px;
    border-radius: var(--r-p);
  }
  .naFita {
    padding: 10px 14px 6px;
  }
  .filme + .naFita {
    border-top: 1px solid var(--borda);
  }
  .chama {
    box-shadow: inset 0 2px var(--cor);
  }
  .ajuda {
    position: absolute;
    z-index: 2;
    top: 62px;
    right: 12px;
    width: min(400px, calc(100% - 24px));
    max-height: calc(100% - 80px);
    padding: 16px;
    border: 1px solid var(--borda);
    border-radius: var(--r-g);
    background: #1f2022;
    overflow-y: auto;
    animation: chega 220ms var(--curva);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 14px;
    margin: 10px 0;
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin: 0;
    color: var(--meio);
  }
  dialog :global(:focus-visible) {
    outline-color: var(--cor);
  }

  @media (max-width: 900px) {
    .palco {
      grid-template: 'alto' auto 'meio' minmax(0, 1fr) 'pe' auto 'lado' auto 'ferr' auto / minmax(0, 1fr);
    }
    header {
      padding: 6px 6px 6px 14px;
    }
    .grande {
      display: none;
    }
    .ferramentas {
      flex-direction: row;
      padding: 6px 8px calc(6px + env(safe-area-inset-bottom));
      border-top: 1px solid var(--borda);
      border-right: 0;
    }
    .ferramentas hr {
      margin: 6px 2px;
      border-top: 0;
      border-left: 1px solid var(--borda);
    }
    .t,
    .toca,
    .acoes button,
    .prontos button,
    .rotulo {
      min-height: 44px;
    }
    .t {
      flex: none;
    }
    kbd {
      display: none;
    }
    main.dois {
      grid-template: repeat(2, minmax(0, 1fr)) / minmax(0, 1fr);
    }
    .medidas {
      border-top: 1px solid var(--borda);
      border-left: 0;
    }
    .puxa {
      display: block;
      width: 100%;
      min-height: 44px;
      padding: 0 14px;
      font-weight: 600;
      text-align: left;
    }
    .rola {
      display: none;
      max-height: 34dvh;
      padding-top: 0;
    }
    .aberta .rola {
      display: block;
    }
    .rola > h3:first-child {
      display: none;
    }
    .filme {
      flex-wrap: wrap;
      gap: 4px 10px;
      padding: 6px 12px;
    }
    .trilho {
      flex: 1 1 calc(100% - 120px);
      height: 44px;
    }
    .conto {
      flex: 1;
    }
    .conto small {
      white-space: normal;
    }
    .trilho svg {
      top: 20px;
    }
    .trilho i {
      top: 14px;
    }
    .naFita {
      padding: 6px 12px 0;
    }
    .novo {
      right: 8px;
      bottom: 8px;
      left: 8px;
      width: auto;
      max-width: none;
      translate: none;
      animation: none;
    }
    .novo input {
      height: 44px;
      font-size: 16px;
    }
    .novo .bt {
      min-height: 44px;
    }
    .dica {
      max-width: calc(100% - 16px);
      width: max-content;
      white-space: normal;
      text-align: center;
    }
  }
  @media (max-width: 1100px) and (min-width: 901px) {
    .palco {
      grid-template-columns: 108px minmax(0, 1fr) 224px;
    }
  }
  /* Tela baixa: a altura é da imagem. A fita só aparece quando é ela que se está usando. */
  @media (max-height: 620px) and (max-width: 1000px) {
    .naFita:not(.chama) {
      display: none;
    }
    .novo .prontos {
      order: 5;
    }
  }
  /* Celular deitado: as ferramentas de um lado, as medidas do outro. */
  @media (max-height: 480px) and (min-width: 560px) {
    .palco {
      grid-template: 'alto alto alto' auto 'ferr meio lado' minmax(0, 1fr) 'ferr pe lado' auto / 104px minmax(0, 1fr) auto;
    }
    header {
      padding: 0 6px 0 14px;
    }
    header p {
      display: none;
    }
    .ferramentas {
      flex-direction: column;
      padding: 4px 6px;
      border-top: 0;
      border-right: 1px solid var(--borda);
    }
    .ferramentas hr {
      margin: 6px 4px;
      border-top: 1px solid var(--borda);
      border-left: 0;
    }
    main.dois {
      grid-template: minmax(0, 1fr) / repeat(2, minmax(0, 1fr));
    }
    .medidas {
      display: flex;
      border-top: 0;
      border-left: 1px solid var(--borda);
    }
    .puxa {
      width: 44px;
      padding: 14px 0;
      writing-mode: vertical-rl;
    }
    .rola {
      width: 210px;
      max-height: none;
      padding-top: 14px;
    }
    .filme {
      flex-wrap: nowrap;
      padding: 0 10px;
    }
    .trilho {
      flex: 1;
    }
    .conto {
      flex: none;
    }
    .conto small {
      display: none;
    }
    .dica {
      bottom: 6px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .palco,
    .metade,
    .novo,
    .dica,
    .ajuda {
      animation: none !important;
    }
    .gota {
      display: none;
    }
  }
</style>
