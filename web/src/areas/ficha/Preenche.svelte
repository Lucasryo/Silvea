<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ehErro, le as le_, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../../nucleo/tempo';
  import { especie as nomeEspecie } from '../dados';
  import Duvida from '../Duvida.svelte';
  import { deMetros, diferenca, escreve } from '../numero';
  import { pal } from '../palavras.svelte';
  import type { Animal, Avaliacao, Campo, Ficha } from '../tipos';
  import { Folha } from './estado.svelte';
  import Fio from './Fio.svelte';
  import { anterior, conta, erroDe, le, numeroDe, pontosDe, resumo, type Celula } from './regra';

  /**
   * A ficha como planilha: uma coluna de números para o teclado, e do lado o que era da última vez.
   * Enter desce, seta anda, e = repete o valor de antes. Ninguém precisa do mouse.
   */
  interface Props { ficha: Ficha; paciente: string; atendimento?: string | null; onpronto: (a: Avaliacao, texto: string | null) => void; comTexto?: boolean; /** o que está digitado e o que veio antes, para quem desenha ao lado */ onvivo?: (valores: Record<string, unknown>, antes: Avaliacao[]) => void }
  const { ficha, paciente, atendimento = null, onpronto, comTexto = false, onvivo }: Props = $props();
  // svelte-ignore state_referenced_locally
  const s = new Folha(ficha, paciente, atendimento);
  let erro = $state('');
  /** O número estranho, e o botão que a pessoa tocou, para seguir de onde parou. Mexeu na ficha, a pergunta some. */
  let duvida = $state.raw<{ diz: string; texto: boolean } | null>(null);
  $effect(() => { void JSON.stringify(s.t); duvida = null; });
  let indo = $state(false);
  let caixa: HTMLElement;
  onMount(() => void s.busca().catch((e: unknown) => (erro = recado(e))));
  $effect(() => {
    if (!s.n) return void (s.conta = { contas: {}, faltou: {} });
    void JSON.stringify(s.valores);
    const t = setTimeout(() => void s.calcula().catch(() => {}), 160);
    return () => clearTimeout(t);
  });
  $effect(() => { if (s.leu) onvivo?.(s.valores, s.antes); });
  const dia = (q: string): string => diaCurto(partes(q, sessao.fuso).dia);
  /** Os dias diferem quando uma medida não foi feita na última vez: aí a data vai na linha, não no alto. */
  const ultimo = $derived(s.antes[0]?.quando);

  const tecla1 = (v: string | number, j: number): string => (/^\d$/.test(String(v)) ? String(v) : j < 9 ? String(j + 1) : '');
  /** O que é comum na espécie só aparece com a fonte do lado. */
  let especie = $state('');
  onMount(() => void (pal.bicho && le_<Animal>(`/pacientes/${paciente}/animal`).then((a) => (especie = a.especie), () => {})));
  const comumDe = (c: Campo): string => {
    const x = c.comum?.find((q) => q.especie === especie);
    return x ? `Comum em ${nomeEspecie(x.especie as Animal['especie']).toLowerCase()}: ${escreve(x.de)} a ${escreve(x.ate)}` : '';
  };
  const fontes = $derived([...new Set(ficha.partes.flatMap((p) => p.campos).flatMap((c) => c.comum?.filter((q) => q.especie === especie).map((q) => q.fonte) ?? []))]);
  const nomeDe = (c: Celula): string => `${c.campo.nome}${c.lado ? (c.lado === 'd' ? ', direito' : ', esquerdo') : ''}`;
  const leAntes = (c: Celula): string => { const b = anterior(s.antes, c); return b ? le(c, b.v) : ''; };

  function anda(k: string, d: number): void {
    const l = [...caixa.querySelectorAll<HTMLElement>('[data-cel]')];
    const i = l.findIndex((n) => n.dataset.cel === k);
    const alvo = l[i + d];
    if (alvo) {
      alvo.focus();
      if (alvo instanceof HTMLInputElement) alvo.select();
      alvo.scrollIntoView({ block: 'nearest' });
    } else if (d > 0) caixa.querySelector<HTMLElement>('[data-guarda]')?.focus();
  }
  function tecla(e: KeyboardEvent, c: Celula): void {
    const a = anterior(s.antes, c);
    if (e.key === 'Enter') {
      if (c.campo.tipo === 'texto' && !e.ctrlKey) return;
      anda(c.k, e.shiftKey ? -1 : 1);
    } else if (e.currentTarget instanceof HTMLSelectElement && e.key.startsWith('Arrow')) return;
    else if (e.key === 'ArrowDown' && c.campo.tipo !== 'texto') anda(c.k, 1);
    else if (e.key === 'ArrowUp' && c.campo.tipo !== 'texto') anda(c.k, -1);
    else if (e.key === '=' && a) {
      s.poe(c.k, le({ ...c, campo: { ...c.campo, casas: 4 } }, a.v).replace(/\./g, ''));
      anda(c.k, 1);
    } else return;
    e.preventDefault();
  }
  /** Numa escolha, o número da opção escolhe e já desce. */
  function teclaEscolha(e: KeyboardEvent, c: Celula): void {
    const o = c.campo.opcoes;
    const i = o.findIndex((x) => String(x.v) === (s.t[c.k] ?? ''));
    if (/^\d$/.test(e.key)) {
      const x = o.find((q) => String(q.v) === e.key) ?? (o.some((q) => /^\d$/.test(String(q.v))) ? undefined : o[Number(e.key) - 1]);
      if (!x) return;
      s.poe(c.k, String(x.v));
      anda(c.k, 1);
    } else if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') s.poe(c.k, String(o[(i + (e.key === 'ArrowRight' ? 1 : -1) + o.length) % o.length]!.v));
    else if (e.key === 'Backspace' || e.key === 'Delete') s.poe(c.k, '');
    else if (e.key === '=' && anterior(s.antes, c)) (s.poe(c.k, String(anterior(s.antes, c)!.v)), anda(c.k, 1));
    else return tecla(e, c);
    e.preventDefault();
  }

  async function guarda(texto: boolean, conferido = false): Promise<void> {
    if (s.erros[0]) {
      caixa.querySelector<HTMLElement>(`[data-cel="${s.erros[0].k}"]`)?.focus();
      return;
    }
    indo = true;
    erro = '';
    duvida = null;
    try {
      const a = await s.guarda(conferido);
      await tick();
      avisos.mostra(`${ficha.nome}: guardado`);
      onpronto(a, texto ? resumo(ficha, a.valores, a) : null);
    } catch (e) {
      if (ehErro(e, 'confira_medida')) duvida = { diz: recado(e), texto };
      else erro = recado(e);
    }
    indo = false;
  }
</script>

{#snippet opcoes(c: Celula, primeiro: boolean, nome: string)}
  <select class="entrada" data-cel={c.k} data-foco={primeiro || undefined} aria-label={nome} value={s.t[c.k] ?? ''} onchange={(x) => s.poe(c.k, x.currentTarget.value)} onkeydown={(x) => tecla(x, c)}>
    <option value=""></option>{#each c.campo.opcoes as o (o.v)}<option value={String(o.v)}>{o.t}</option>{/each}
  </select>
{/snippet}
{#snippet campo(c: Celula, primeiro: boolean, nome: string)}
  {const e = $derived(erroDe(c.campo, s.t[c.k]))}
  <span class={['num', { ruim: e }]}>
    <input data-cel={c.k} data-foco={primeiro || undefined} inputmode={c.campo.min !== null && c.campo.min < 0 ? 'text' : 'decimal'} enterkeyhint="next" autocomplete="off" aria-label="{nome}{c.campo.unidade ? `, ${c.campo.unidade}` : ''}" aria-invalid={e ? 'true' : undefined} title={c.campo.ajuda ?? undefined}
      value={s.t[c.k] ?? ''} oninput={(x) => s.poe(c.k, x.currentTarget.value.replace('=', ''))} onkeydown={(x) => tecla(x, c)} onfocus={(x) => x.currentTarget.select()} onblur={() => { const m = deMetros(c.campo.id, s.t[c.k] ?? ''); if (m !== null) s.poe(c.k, escreve(m)); }} />
    {#if c.campo.unidade}<i>{c.campo.unidade}</i>{/if}
  </span>
{/snippet}

<div class="lugar"><div class="ficha" bind:this={caixa}>
  <div class="partes">
    {#each ficha.partes as parte, i (parte.nome)}
      <section aria-label={parte.nome}>
        <header><h3>{parte.nome}</h3>{#if i === 0 && ultimo}<span class="cab">Em {dia(ultimo)}</span>{/if}</header>
        {#each parte.campos as c (c.id)}
          {const cels = $derived(s.celulas.filter((x) => x.campo.id === c.id))}
          {const a = $derived(anterior(s.antes, cels[0]!))}
          {const n = $derived(numeroDe(c, s.t[cels[0]!.k] ?? ''))}
          {const valido = $derived(n !== null && !Number.isNaN(n) && !erroDe(c, s.t[cels[0]!.k]))}
          {const primeira = $derived(s.celulas[0]!.campo.id === c.id)}
          {#if c.tipo === 'escolha' || c.tipo === 'escala'}
            {const ops = $derived(c.tipo === 'escala' ? Array.from({ length: (c.max ?? 10) - (c.min ?? 0) + 1 }, (_, j) => ({ v: String((c.min ?? 0) + j), t: String((c.min ?? 0) + j) })) : c.opcoes)}
            {const cel = $derived({ k: c.id, campo: { ...c, opcoes: ops } })}
            <div class={['larga', { longa: parte.campos.some((x) => (x.tipo === 'escolha' || x.tipo === 'escala') && x.nome.length > 34) }]}>
              <span class="nome">{c.nome}{#if c.ajuda}<small>{c.ajuda}</small>{/if}</span>
              <div class={['ops', { escala: c.tipo === 'escala' }]} role="radiogroup" aria-label={c.nome} tabindex="0" data-cel={c.id} data-foco={primeira || undefined} onkeydown={(e) => teclaEscolha(e, cel)}>
                {#each ops as o, j (o.v)}{const sim = $derived(s.t[c.id] === String(o.v))}<button type="button" role="radio" tabindex="-1" aria-checked={sim} class={{ antes: a && String(a.v) === String(o.v) }} onclick={() => s.poe(c.id, sim ? '' : String(o.v))}>{#if c.tipo === 'escolha'}{const n = $derived(tecla1(o.v, j))}{#if n}<kbd>{n}</kbd>{/if}{/if}{o.t}</button>{/each}
              </div>
            </div>
          {:else if c.tipo === 'dia'}
            <label class="larga"><span class="nome">{c.nome}{#if c.ajuda}<small>{c.ajuda}</small>{/if}</span><input class="entrada" type="date" data-cel={c.id} data-foco={primeira || undefined} value={s.t[c.id] ?? ''} oninput={(e) => s.poe(c.id, e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && tecla(e, cels[0]!)} /></label>
          {:else if c.tipo === 'texto'}
            <label class="larga"><span class="nome">{c.nome}</span><textarea class="entrada" rows="2" maxlength={c.max ?? 1000} data-cel={c.id} value={s.t[c.id] ?? ''} oninput={(e) => s.poe(c.id, e.currentTarget.value)} onkeydown={(e) => tecla(e, cels[0]!)}></textarea></label>
          {:else}
            <div class={['item', { lado: c.tipo === 'lado', opc: c.opcoes.length }]}>
              <span class="nome">{c.nome}{#if c.ajuda && c.opcoes.length}<small>{c.ajuda}</small>{/if}{#if comumDe(c)}<small>{comumDe(c)}</small>{/if}</span>
              {#each cels as cel, j (cel.k)}
                <span class="dupla">{#if cel.lado}<em>{cel.lado === 'd' ? 'D' : 'E'}</em>{/if}{#if c.opcoes.length}{@render opcoes(cel, primeira && j === 0, nomeDe(cel))}{:else}{@render campo(cel, primeira && j === 0, nomeDe(cel))}{/if}{#if cel.lado}<small class="antes">{leAntes(cel)}</small>{/if}</span>
              {/each}
              {#if c.tipo === 'lado'}{const e = $derived(cels.map((q) => erroDe(c, s.t[q.k])).find(Boolean))}{#if e}<b class="ruim dos-lados" role="alert">{e}</b>{/if}{/if}
              {#if c.tipo === 'numero'}
                {const e = $derived(erroDe(c, s.t[c.id]))}
                {const m = $derived(deMetros(c.id, s.t[c.id] ?? ''))}
                <span class="antes" title={a ? `Medido em ${dia(a.quando)}. Tecla = repete` : undefined}>{#if e}<b class="ruim" role="alert">{e}</b>{:else if m !== null}<b class="metros" role="status">São {escreve(m)} cm</b>{:else if a}{le(cels[0]!, a.v)}{#if a.quando !== ultimo}<small>{dia(a.quando)}</small>{/if}{/if}</span>
                <span class="dif">{valido && typeof a?.v === 'number' ? diferenca(n!, a.v, c.casas ?? 1) || 'igual' : ''}</span>
                <span class="fio"><Fio pontos={pontosDe(s.antes, cels[0]!)} agora={valido ? n : null} /></span>
              {/if}
            </div>
          {/if}
        {/each}
      </section>
    {/each}
    {#each s.conta.avisos ?? [] as x (x)}<p class="aviso sobe" role="alert">{x}</p>{/each}
    {#if fontes.length}<p class="miudo">O que é comum vem de {fontes.join('. ')}.</p>{/if}
    {#if ficha.credito}<p class="miudo">{ficha.credito}</p>{/if}
    <label class="larga"><span class="nome">Nota</span><textarea class="entrada" rows="2" maxlength="2000" value={s.nota} oninput={(e) => s.escreveNota(e.currentTarget.value)} placeholder="Se quiser"></textarea></label>
  </div>

  <aside>
    {#if ficha.contas.length}
      <div class="bandeja">
        <header>Contas de agora</header>
        <dl class="miolo" aria-live="polite">
          {#each ficha.contas as c (c.id)}
            {const v = $derived(s.conta.contas[c.id])}
            {const b = $derived(s.antes.find((x) => typeof x.contas[c.id] === 'number')?.contas[c.id])}
            <div class={{ falta: v === undefined || v === null }}>
              <dt>{c.nome}</dt>
              <dd>{#if v !== undefined && v !== null}<b>{conta(c, v)}</b>{#if c.unidade}<i>{c.unidade}</i>{/if}{#if typeof v === 'number' && typeof b === 'number'}<span>{diferenca(v, b, c.casas ?? 1) || 'igual'}</span>{/if}{:else}<em>{s.conta.faltou[c.id] ?? (s.n ? '' : 'Espera as medidas')}</em>{/if}</dd>
              <dd class="fonte">{c.formula}. {c.fonte}</dd>
            </div>
          {/each}
        </dl>
      </div>
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if duvida}<Duvida texto={duvida.diz} sim="Está certo, guardar" {indo} onsim={() => guarda(duvida!.texto, true)} />{/if}
    {#if s.erros[0]}<p class="miudo">Antes de guardar, confira {nomeDe(s.erros[0]).toLowerCase()}.</p>{:else if !s.n}<p class="miudo">Preencha um campo para guardar.</p>{/if}
    <button class="bt tinta todo" data-guarda disabled={indo || !s.n} onclick={() => guarda(false)}>Guardar</button>
    {#if comTexto}<button class="bt todo" disabled={indo || !s.n} onclick={() => guarda(true)}>Guardar e pôr no texto</button>{/if}
    <p class="miudo so-mouse"><kbd>Enter</kbd> desce, <kbd>↑</kbd> volta{#if s.antes.length}, <kbd>=</kbd> repete o de antes{/if}.</p>
  </aside>
</div></div>

<style>
  /* A ficha mora em pop-out largo, na folha da consulta e no celular: quem manda é o lugar, não a janela. */
  .lugar {
    container-type: inline-size;
  }
  .ficha {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 264px;
    gap: 24px;
    align-items: start;
  }
  aside {
    position: sticky;
    top: 0;
    display: grid;
    gap: 9px;
  }
  .partes {
    display: grid;
    gap: 18px;
  }
  section > header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding-bottom: 5px;
    border-bottom: 1px solid var(--linha-forte);
  }
  h3 {
    font-size: 13px;
  }
  .cab {
    width: 246px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 118px 84px 46px 92px;
    gap: 12px;
    align-items: center;
    min-height: 38px;
    border-bottom: 1px solid var(--linha);
  }
  .item:focus-within {
    background: linear-gradient(90deg, transparent, var(--suave) 30%, transparent);
  }
  .nome small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .num {
    position: relative;
    display: block;
  }
  input {
    width: 100%;
    height: 32px;
    padding: 0 44px 0 8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
    font-weight: 600;
    text-align: right;
  }
  input:focus {
    outline: none;
    border-color: var(--tinta);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .num.ruim input {
    border-color: var(--critico);
  }
  .num i {
    position: absolute;
    right: 9px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 12px;
    font-style: normal;
    pointer-events: none;
  }
  .antes {
    color: var(--tinta-2);
    white-space: nowrap;
  }
  .antes small {
    margin-left: 6px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .dos-lados {
    flex-basis: 100%;
    grid-column: 1 / -1;
  }
  b.ruim {
    color: var(--critico);
    font-size: 12.5px;
    font-weight: 550;
  }
  b.metros {
    font-size: 12.5px;
    font-weight: 550;
  }
  .dif {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .lado {
    grid-template-columns: minmax(0, 1fr) 176px 176px;
  }
  .dupla {
    display: grid;
    grid-template-columns: 14px 104px 1fr;
    gap: 7px;
    align-items: center;
  }
  .opc {
    grid-template-columns: minmax(0, 0.8fr) repeat(2, minmax(0, 1fr));
    padding: 4px 0;
  }
  .opc .dupla {
    grid-template-columns: 14px minmax(0, 1fr);
  }
  /* Aqui o de antes é uma frase inteira, não um número: pode quebrar. */
  .opc .antes {
    grid-column: 2;
    white-space: normal;
    line-height: 1.3;
  }
  .opc .antes:empty {
    display: none;
  }
  .opc select {
    min-height: var(--alvo);
    padding: 4px 8px;
  }
  .item:not(.lado) .dupla {
    display: block;
  }
  em {
    color: var(--tinta-3);
    font-style: normal;
    font-size: 12.5px;
  }
  .larga {
    display: grid;
    grid-template-columns: minmax(0, 170px) minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    padding: 7px 0;
    border-bottom: 1px solid var(--linha);
  }
  .larga.longa {
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  label.larga {
    border: 0;
  }
  .ops {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    border-radius: var(--r);
  }
  .ops button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    font-size: 13px;
    transition: background-color 160ms, border-color 160ms;
  }
  .ops button:hover {
    background: var(--nevoa);
  }
  .ops button[aria-checked='true'] {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
    font-weight: 600;
  }
  /* O que era da última vez fica sublinhado, sem parecer escolhido. */
  .ops .antes {
    color: inherit;
    text-decoration: underline;
    text-decoration-color: var(--tinta-3);
    text-underline-offset: 4px;
  }
  .escala button {
    flex: 1;
    justify-content: center;
    min-width: 30px;
    padding: 0;
  }
  kbd {
    padding: 0 4px;
    border: 1px solid var(--linha);
    border-radius: 4px;
    background: var(--nevoa);
    color: var(--tinta-3);
    font: inherit;
    font-size: 11px;
  }
  .ops kbd {
    border: 0;
    background: none;
    padding: 0;
  }
  [aria-checked='true'] kbd {
    color: inherit;
  }
  .miolo {
    padding: 4px 14px;
  }
  dl > div {
    padding: 9px 0;
  }
  dl > div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }
  dd b {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  dd i {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-style: normal;
  }
  dd span {
    margin-left: auto;
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd em {
    font-size: 13px;
  }
  dd.fonte {
    color: var(--tinta-3);
    font-size: 12px;
    line-height: 1.35;
  }
  .falta .fonte {
    display: none;
  }
  .aviso {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  @media (pointer: coarse) {
    .so-mouse,
    .ops kbd {
      display: none;
    }
    input {
      height: 44px;
      font-size: 16px;
    }
    .ops button {
      min-height: 44px;
    }
  }
  @container (max-width: 860px) {
    .ficha {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    aside {
      position: static;
    }
  }
  @container (max-width: 560px) {
    .item {
      grid-template-columns: minmax(0, 1fr) 112px 88px;
      gap: 10px;
      min-height: 50px;
    }
    .cab {
      width: 88px;
    }
    .dif,
    .fio {
      display: none;
    }
    .lado {
      grid-template-columns: 1fr 1fr;
      padding: 7px 0;
    }
    .lado .nome {
      grid-column: 1 / -1;
    }
    .dupla {
      grid-template-columns: 12px minmax(0, 1fr) 32px;
    }
    .larga {
      grid-template-columns: minmax(0, 1fr);
      gap: 6px;
    }
    .escala {
      display: grid;
      grid-template-columns: repeat(6, 1fr);
    }
  }
  @container (max-width: 330px) {
    .item:not(.lado, .opc) {
      grid-template-columns: minmax(0, 1fr) 100px;
      padding: 7px 0;
    }
    .item > .nome {
      grid-column: 1 / -1;
    }
  }
</style>
