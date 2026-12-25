<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, partes } from '../../nucleo/tempo';
  import { plural } from '../../nucleo/texto';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { escreve, leNumero } from '../numero';
  import type { Aplicacao, Ponto } from '../tipos';
  import Corpo from './Corpo.svelte';
  import { comLote, emTexto, jeitoDe, semLote, somas } from './regra';
  import Rosto from './Rosto.svelte';

  /**
   * Primeiro o frasco na mão, depois os toques: cada toque no desenho põe um ponto com aquele produto, lote e quantidade.
   * A soma anda ao vivo, e a aplicação de antes fica apagada por baixo para comparar.
   */
  interface Props { paciente: string; nome: string; atendimento: string | null; de?: Origem | undefined; leitura?: boolean; onfecha: () => void; onmudou?: () => void; ontexto?: ((t: string) => void) | undefined }
  const { paciente, nome, atendimento, de, leitura = false, onfecha, onmudou, ontexto }: Props = $props();
  let l = $state.raw<Aplicacao[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let ver = $state('');
  let desenho = $state<'rosto' | 'corpo'>('rosto');
  let pontos = $state.raw<Ponto[]>([]);
  let pego = $state('');
  let limites = $state<Record<string, string>>({});
  const novoId = uuid7();
  const mao = $state({ produto: '', lote: '', validade: '', quantidade: '', unidade: 'U' as 'U' | 'ml' });
  onMount(() => void le<{ itens: Aplicacao[] }>(`/pacientes/${paciente}/aplicacoes`).then((r) => {
    l = r.itens;
    const a = r.itens[0];
    if (a) desenho = a.desenho;
    if (leitura && a) ver = a.id;
    for (const x of a?.limites ?? []) limites[x.produto.toLowerCase()] = escreve(x.maximo);
  }, (e: unknown) => (erro = recado(e))));
  const dia = (a: Aplicacao): string => partes(a.quando, sessao.fuso).dia;
  const olhada = $derived(l?.find((a) => a.id === ver));
  const antes = $derived(l?.find((a) => a.desenho === desenho && a.id !== ver));
  const naTela = $derived(olhada?.pontos ?? pontos);
  const folha = $derived(olhada?.desenho ?? desenho);
  const soma = $derived(somas(naTela));
  const produtos = $derived([...new Set((l ?? []).flatMap((a) => a.pontos.map((p) => p.produto)))]);
  const p = $derived(pontos.find((x) => x.id === pego));
  const passou = (s: { produto: string; total: number }): number | null => {
    const m = leNumero(limites[s.produto.toLowerCase()] ?? '');
    return m && s.total > m ? m : null;
  };
  const semLoteAinda = $derived([...new Set(pontos.filter((x) => !x.lote).map((x) => x.produto))]);
  const vencido = $derived(Boolean(mao.validade && mao.validade < sessao.hoje));

  function poe(x: number, y: number): void {
    const q = leNumero(mao.quantidade);
    erro = '';
    if (!mao.produto.trim()) return void (erro = 'Diga primeiro qual produto está na mão.');
    if (!q || Number.isNaN(q) || q <= 0) return void (erro = 'Diga quanto vai em cada ponto.');
    if (vencido) return void (erro = `Este lote venceu em ${diaCheio(mao.validade)}. Use outro.`);
    const n: Ponto = { id: uuid7(), x: Math.round(x * 1e4) / 1e4, y: Math.round(y * 1e4) / 1e4, produto: mao.produto.trim(), lote: mao.lote.trim() || null, validade: mao.validade || null, quantidade: q, unidade: mao.unidade, plano: null, nota: null };
    pontos = [...pontos, n];
    pego = n.id;
  }
  const muda = (id: string, m: Partial<Ponto>): void => void (pontos = pontos.map((x) => (x.id === id ? { ...x, ...m } : x)));
  function tira(id: string): void {
    pontos = pontos.filter((x) => x.id !== id);
    pego = '';
    quadro?.focus();
  }
  let quadro = $state<HTMLElement>();
  /** Pelo teclado, uma mira anda no desenho: setas movem, Enter põe. Com um ponto pego, as setas movem o ponto. */
  let mira = $state<{ x: number; y: number } | null>(null);
  const cabe = (n: number): number => Math.min(1, Math.max(0, n));
  function tecla(e: KeyboardEvent): void {
    if (olhada || leitura) return;
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    const passo = e.shiftKey ? 0.05 : 0.01;
    if (d) {
      const o = p ?? mira ?? { x: 0.5, y: 0.3 };
      const n = { x: cabe(o.x + d[0]! * passo), y: cabe(o.y + d[1]! * passo) };
      if (p) muda(p.id, n);
      mira = n;
    } else if (e.key === 'Enter' || e.key === ' ') poe((mira ?? { x: 0.5 }).x, (mira ?? { y: 0.3 }).y!);
    else if ((e.key === 'Delete' || e.key === 'Backspace') && p) tira(p.id);
    else if (e.key === 'Escape' && p) ((pego = ''), e.stopPropagation());
    else return;
    e.preventDefault();
  }
  // O navegador fecha a janela no Esc antes do teclado: solta o ponto na captura.
  function toque(e: PointerEvent): void {
    if (olhada || leitura || e.button) return;
    const r = quadro!.getBoundingClientRect();
    const alvo = (e.target as HTMLElement).closest<HTMLElement>('[data-p]');
    if (!alvo) return poe((e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height);
    const id = alvo.dataset.p!;
    pego = id;
    const move = (m: PointerEvent): void => muda(id, { x: cabe((m.clientX - r.x) / r.width), y: cabe((m.clientY - r.y) / r.height) });
    const solta = (): void => (removeEventListener('pointermove', move), removeEventListener('pointerup', solta));
    addEventListener('pointermove', move);
    addEventListener('pointerup', solta);
  }
  function repete(a: Aplicacao): void {
    pontos = semLote(a, uuid7);
    desenho = a.desenho;
    ver = pego = '';
    const x = a.pontos[0];
    if (x) Object.assign(mao, { produto: x.produto, unidade: x.unidade, quantidade: escreve(x.quantidade, 3), lote: '', validade: '' });
    avisos.mostra(`${plural(pontos.length, 'ponto', 'pontos')} de ${diaCurto(dia(a))}. Falta o lote de hoje`);
  }
  function lotePara(produto: string): void {
    if (vencido) return void (erro = `Este lote venceu em ${diaCheio(mao.validade)}. Use outro.`);
    pontos = comLote(pontos, produto, mao.lote.trim() || null, mao.validade || null);
  }
  async function guarda(fecha: () => void, texto: boolean): Promise<void> {
    indo = true;
    erro = '';
    try {
      const lim = soma.flatMap((s) => { const m = leNumero(limites[s.produto.toLowerCase()] ?? ''); return m ? [{ produto: s.produto, maximo: m, unidade: s.unidade }] : []; });
      const a = await pede<Aplicacao>('POST', `/pacientes/${paciente}/aplicacoes`, { id: novoId, desenho, pontos, limites: lim, atendimento_id: atendimento }, { repete: true });
      avisos.mostra('Mapa guardado');
      if (texto) ontexto?.(`Aplicação: ${emTexto(a.pontos)}.`);
      onmudou?.();
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const id = $props.id();
</script>

<Pop titulo="Mapa de aplicação" sub={nome} {de} tipo="gaveta" largura={900} {onfecha}>
  {#snippet children(fecha)}
    {#if !l && !erro}<Osso n={6} alto={48} />{:else}
    <div class="mesa">
      <div class="lado-a">
        <div class="linha larga quebra alto">
          {#if olhada}<b>Em {diaCheio(dia(olhada))}, por {olhada.por}</b>{:else}<Segmento nome="Desenho" opcoes={[{ v: 'rosto', t: 'Rosto' }, { v: 'corpo', t: 'Corpo' }]} valor={desenho} onmuda={(v) => (desenho = v)} />{/if}
          {#if antes && !olhada && !leitura && !pontos.length}<button class="bt" onclick={() => repete(antes)}>Repetir a de {diaCurto(dia(antes))}</button>{/if}
          {#if olhada && !leitura}<span class="linha"><button class="bt solto" onclick={() => (ver = '')}>Voltar à de hoje</button><button class="bt" onclick={() => repete(olhada)}>Repetir esta</button></span>{/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div class={['quadro', folha, { parado: olhada || leitura }]} bind:this={quadro} role="application" aria-label="Desenho do {folha}. Setas movem a mira, Enter põe um ponto" tabindex="0" onpointerdown={toque} onkeydown={tecla} onblur={() => (mira = null)}>
          {#if folha === 'rosto'}<Rosto />{:else}<Corpo />{/if}
          {#if !olhada && antes}{#each antes.pontos as q (q.id)}<i class="velho" style:left="{q.x * 100}%" style:top="{q.y * 100}%"></i>{/each}{/if}
          {#each naTela as q (q.id)}<span class={['ponto', `j${jeitoDe(soma, q)}`, { pego: q.id === pego }]} data-p={q.id} style:left="{q.x * 100}%" style:top="{q.y * 100}%" title="{q.produto}, {escreve(q.quantidade, 3)} {q.unidade}{q.lote ? `, lote ${q.lote}` : ''}">{escreve(q.quantidade, 3)}</span>{/each}
          {#if mira && !p}<i class="mira" style:left="{mira.x * 100}%" style:top="{mira.y * 100}%"></i>{/if}
        </div>
        {#if l && l.length}<div class="vezes" role="group" aria-label="Aplicações de antes"><span class="miudo">Antes</span>{#each l.slice(0, 8) as a (a.id)}<button class="pilula" aria-pressed={ver === a.id} onclick={() => { ver = ver === a.id && !leitura ? '' : a.id; pego = ''; }}>{diaCurto(dia(a))}</button>{/each}{#if !olhada && antes}<span class="miudo"><i class="velho mostra"></i>onde foi da última vez</span>{/if}</div>{/if}
      </div>

      <div class="lado-b">
        {#if !olhada && !leitura}
          <section class="mao" aria-label="Produto na mão">
            <h3>O que está aplicando</h3>
            <label class="campo"><span>Produto</span><input class="entrada" list="{id}-p" bind:value={mao.produto} data-foco autocomplete="off" maxlength="120" /><datalist id="{id}-p">{#each produtos as x (x)}<option value={x}></option>{/each}</datalist></label>
            <div class="dois"><label class="campo"><span>Lote</span><input class="entrada" bind:value={mao.lote} autocomplete="off" maxlength="40" /></label>
              <label class="campo"><span>Validade</span><input class="entrada" type="date" bind:value={mao.validade} aria-invalid={vencido ? 'true' : undefined} /></label></div>
            <div class="dois"><label class="campo"><span>Em cada ponto</span><input class="entrada" inputmode="decimal" bind:value={mao.quantidade} autocomplete="off" /></label>
              <div class="campo"><span>Medida</span><Segmento nome="Medida" cheio opcoes={[{ v: 'U', t: 'U' }, { v: 'ml', t: 'ml' }]} valor={mao.unidade} onmuda={(v) => (mao.unidade = v)} /></div></div>
            {#if vencido}<p class="erro" role="alert">Venceu em {diaCheio(mao.validade)}.</p>{/if}
          </section>
        {/if}
        {#if p}
          <section class="este sobe" aria-label="Este ponto"><div class="linha larga"><b class="corta">{p.produto}</b><button class="bt solto" onclick={() => tira(p.id)}>Tirar</button></div>
            <div class="dois"><label class="campo"><span>Quanto, em {p.unidade}</span><input class="entrada" inputmode="decimal" value={escreve(p.quantidade, 3)} oninput={(e) => { const n = leNumero(e.currentTarget.value); if (n && n > 0) muda(p.id, { quantidade: n }); }} /></label>
              <label class="campo"><span>Plano</span><input class="entrada" value={p.plano ?? ''} maxlength="60" placeholder="Intramuscular" oninput={(e) => muda(p.id, { plano: e.currentTarget.value.trim() || null })} /></label></div></section>
        {/if}
        <section class="bandeja" aria-label="Soma">
          <header><span class="cresce">Soma</span>{#if naTela.length}<span>{plural(naTela.length, 'ponto', 'pontos')}</span>{/if}</header>
          <div class="miolo">
            {#each soma as s, i (s.produto + s.unidade)}
              {const m = $derived(olhada ? null : passou(s))}
              <div class="soma"><span class={['ponto', 'amostra', `j${i % 4}`]}></span><span class="cresce"><b>{s.produto}</b><small>{[...new Set(naTela.filter((q) => q.produto.toLowerCase() === s.produto.toLowerCase()).map((q) => (q.lote ? `Lote ${q.lote}${q.validade ? `, vence ${diaCurto(q.validade)}/${q.validade.slice(2, 4)}` : ''}` : 'Sem lote')))].join('. ')}</small></span><strong>{escreve(s.total, 3)}<small>{s.unidade}</small></strong></div>
              {#if !olhada && !leitura}<label class={['limite', { passou: m }]}><span>{m ? `Passou do seu limite de ${escreve(m)} ${s.unidade}` : 'Seu limite por sessão'}</span><input inputmode="decimal" aria-label="Seu limite de {s.produto}" bind:value={limites[s.produto.toLowerCase()]} placeholder="sem" /></label>{/if}
            {:else}<p class="apoio">Toque no desenho onde aplicou. A soma aparece aqui.</p>{/each}
          </div>
        </section>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if !olhada && !leitura}
          {#if semLoteAinda.length}{#each semLoteAinda as x (x)}{#if mao.lote.trim() && x.toLowerCase() === mao.produto.trim().toLowerCase()}<button class="bt todo" onclick={() => lotePara(x)}>Pôr o lote {mao.lote.trim()} em {x}</button>{/if}{/each}{/if}
          <button class="bt tinta todo" disabled={indo || !pontos.length} onclick={() => guarda(fecha, false)}>Guardar o mapa</button>
          {#if ontexto}<button class="bt todo" disabled={indo || !pontos.length} onclick={() => guarda(fecha, true)}>Guardar e pôr no texto</button>{/if}
          {#if semLoteAinda.length}<p class="miudo">Falta o lote de {semLoteAinda.join(' e ')}. Dá para guardar assim, e o registro diz que ficou sem.</p>{/if}
        {/if}
      </div>
    </div>{/if}
  {/snippet}
</Pop>

<style>
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 292px;
    gap: 22px;
    align-items: start;
  }
  .alto {
    min-height: 40px;
    margin-bottom: 8px;
  }
  .quadro {
    position: relative;
    max-width: 100%;
    margin: 0 auto;
    border-radius: var(--r-g);
    cursor: crosshair;
    touch-action: manipulation;
    user-select: none;
  }
  .quadro.parado {
    cursor: default;
  }
  .rosto {
    aspect-ratio: 300 / 380;
    height: min(620px, calc(100dvh - 260px));
  }
  .corpo {
    aspect-ratio: 520 / 620;
    height: min(620px, calc(100dvh - 260px));
  }
  .ponto {
    position: absolute;
    display: grid;
    place-items: center;
    min-width: 24px;
    height: 24px;
    padding: 0 5px;
    translate: -50% -50%;
    border: 1.5px solid var(--tinta);
    border-radius: 12px;
    background: var(--tinta);
    color: var(--papel);
    font-size: 12px;
    font-weight: 650;
    cursor: grab;
    animation: surge 220ms var(--curva);
  }
  .j1 {
    background: var(--papel);
    color: var(--tinta);
  }
  .j2 {
    border-style: dashed;
    background: var(--papel);
    color: var(--tinta);
  }
  .j3 {
    border-radius: 4px;
  }
  .ponto.pego {
    border-color: var(--cor);
    border-style: solid;
    background: var(--cor);
    color: var(--sobre-cor);
    box-shadow: 0 0 0 4px rgb(249 181 43 / 0.3);
  }
  .amostra {
    position: static;
    flex: none;
    translate: none;
    min-width: 14px;
    width: 14px;
    height: 14px;
    padding: 0;
    animation: none;
  }
  .velho {
    position: absolute;
    width: 10px;
    height: 10px;
    translate: -50% -50%;
    border: 1.5px dashed var(--tinta-3);
    border-radius: 50%;
    pointer-events: none;
  }
  .velho.mostra {
    position: static;
    display: inline-block;
    margin: 0 6px 0 8px;
    translate: none;
    vertical-align: -1px;
  }
  .mira {
    position: absolute;
    width: 22px;
    height: 22px;
    translate: -50% -50%;
    border: 2px solid var(--cor);
    border-radius: 50%;
    pointer-events: none;
  }
  .vezes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
  }
  .lado-b {
    display: grid;
    gap: 12px;
  }
  .mao,
  .este {
    display: grid;
    gap: 10px;
  }
  .este {
    padding: 8px 12px 12px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
  }
  h3 {
    font-size: 13px;
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  .soma {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .soma b,
  .soma small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  .soma small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  strong {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  strong small {
    display: inline;
    margin-left: 3px;
    font-weight: 400;
  }
  .campo .entrada {
    width: 100%;
    min-width: 0;
  }
  .limite {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 4px 0 10px 24px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .limite input {
    width: 56px;
    height: 28px;
    padding: 0 6px;
    border: 1px solid var(--linha);
    border-radius: 6px;
    text-align: right;
  }
  .limite.passou {
    color: var(--atencao);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .ponto:not(.amostra) {
      min-width: 19px;
      height: 19px;
      padding: 0 3px;
      font-size: 11px;
    }
    /* O dedo pega em volta do ponto, que fica do tamanho do desenho. */
    .ponto:not(.amostra)::after {
      content: '';
      position: absolute;
      inset: -9px;
    }
    .mesa {
      grid-template-columns: minmax(0, 1fr);
    }
    .rosto,
    .corpo {
      width: 100%;
      height: auto;
    }
    .ponto {
      min-width: 28px;
      height: 28px;
    }
    .amostra {
      min-width: 14px;
      height: 14px;
    }
  }
</style>
