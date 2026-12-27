<script lang="ts">
  import { tick } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { temVoz } from '../atendimento/voz.svelte';
  import Fala from '../faz/Fala.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { QuemAssina } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import { aceita, ajusta, confere, desenha, exemplos, type Folha, type Parte } from './ajuste';
  import { ASSINA, exemplo, pedacos, sozinho } from './texto';

  /**
   * A folha do modelo que se muda por frase. O que sai fica riscado e o que entra fica marcado no próprio papel, com
   * uma nota por vez embaixo da linha. Aceitar muda só o rascunho: quem grava é Guardar modelo.
   */
  interface Props { texto: string; nome: string; assina: QuemAssina; conhecidos: string[]; norma?: Folha['norma']; esperam?: number }
  let { texto = $bindable(), nome, assina, conhecidos, norma, esperam = $bindable(0) }: Props = $props();
  const f = $derived<Folha>({ texto, conhecidos, norma });
  let frase = $state('');
  let ouvindo = $state('');
  let r = $state.raw<{ base: string; partes: Parte[]; nao: string[]; notas: string[] }>({ base: '', partes: [], nao: [], notas: [] });
  let viva = $state(0);
  let mao = $state<string | null>(null);
  let erro = $state('');
  let feitas = $state.raw<{ antes: string; depois: string }[]>([]);
  let papel = $state<HTMLElement>();
  let caixa = $state<HTMLInputElement>();
  // Mexer no texto à mão desfaz a proposta: ela era para o texto de antes.
  const partes = $derived(r.base === texto ? r.partes : []);
  $effect(() => void (esperam = partes.length));
  const v = $derived(Math.min(viva, partes.length - 1));
  const tracos = $derived(desenha(texto, partes, v));
  const dicas = $derived(exemplos(f, pal.dono));
  const volta = $derived(feitas.at(-1)?.depois === texto ? feitas.at(-1) : undefined);
  const leva = (x: Parte): string => (x.entra || texto.slice(x.ini, x.fim)).trim();

  async function foca(): Promise<void> {
    mao = null;
    erro = '';
    await tick();
    const b = papel?.querySelector<HTMLElement>('[data-aceita]');
    if (b) {
      b.focus({ preventScroll: true });
      b.closest('.nota')?.scrollIntoView({ block: 'nearest' });
    } else caixa?.focus({ preventScroll: true });
  }
  function pedeAjuste(t: string): void {
    if (!t.trim()) return;
    frase = t;
    r = { base: texto, ...ajusta(t, f) };
    viva = 0;
    if (r.partes.length) {
      frase = '';
      void foca();
    }
  }
  function poe(entra?: string): void {
    const antes = texto;
    const n = aceita(texto, partes, v, entra);
    r = { ...r, base: n.texto, partes: n.partes };
    texto = n.texto;
    feitas = [...feitas, { antes, depois: texto }];
    void foca();
  }
  function poeMao(): void {
    const p = partes[v]!, molde = p.entra || texto.slice(p.ini, p.fim);
    const t = mao!.trim();
    const entra = t && /^\s*/.exec(molde)![0] + t + /\s*$/.exec(molde.trimStart())![0];
    erro = confere(p, entra);
    if (!erro) poe(entra);
  }
  function recusa(): void {
    r = { ...r, partes: partes.filter((_, i) => i !== v) };
    void foca();
  }
  function todas(): void {
    const antes = texto;
    let n = { texto, partes };
    while (n.partes.length) n = aceita(n.texto, n.partes, 0);
    r = { ...r, base: n.texto, partes: [] };
    texto = n.texto;
    feitas = [...feitas, { antes, depois: texto }];
    void foca();
  }
  function desfaz(): void {
    texto = volta!.antes;
    feitas = feitas.slice(0, -1);
    r = { base: '', partes: [], nao: [], notas: [] };
    void foca();
  }
</script>

{#snippet escrito(t: string)}{#each pedacos(t) as p, i (i)}{#if 't' in p}{p.t}{:else}<span class={['campo-dela', { cor: sozinho(p.campo) }]}>{sozinho(p.campo) ? p.campo : exemplo(p.campo, sessao.areas[0])}</span>{/if}{/each}{/snippet}

<section class="ajuste" aria-label="Mudar por frase">
  <form onsubmit={(e) => { e.preventDefault(); pedeAjuste(frase); }}>
    <label for="frase-modelo">Diga o que mudar na folha</label>
    <div class="pede">
      <input id="frase-modelo" class="entrada" type="text" maxlength="400" autocomplete="off" enterkeyhint="go" data-foco placeholder="Escreva como falaria" bind:this={caixa} value={ouvindo || frase} oninput={(e) => (frase = e.currentTarget.value)} />
      {#if temVoz && sessao.tem('ditado')}<Fala ondito={pedeAjuste} onvindo={(t) => (ouvindo = t)} />{/if}
      {#if frase.trim()}<button class="bt surge">Mostrar</button>{/if}
    </div>
  </form>
  <div class="diz" aria-live="polite">
    {#each [...r.nao, ...(partes.length ? r.notas : [])] as t (t)}<p class="surge">{t}</p>{/each}
    {#if !partes.length && !r.nao.length && !volta && dicas.length}<div class="dicas">{#each dicas as d (d)}<button type="button" onclick={() => pedeAjuste(d)}>{d}</button>{/each}</div>{/if}
    {#if partes.length}<div class="conta"><b>{plural(partes.length, 'mudança espera', 'mudanças esperam')} a sua resposta</b>{#if partes.length > 1 && !partes.some((p) => p.aviso)}<button type="button" class="bt" onclick={todas}>Aceitar todas</button>{/if}</div>
    {:else if volta}<div class="conta"><span>Pronto na folha. Só vale depois de guardar.</span><button type="button" class="bt solto" onclick={desfaz}>Voltar esta</button></div>{/if}
  </div>
  <article class="folha sempre-claro" bind:this={papel} aria-label="Como fica a folha">
    <header><Logo t={16} /><span>{sessao.eu?.clinica.nome}</span></header>
    <h4>{nome || 'Modelo novo'}</h4>
    <div class="texto">{#each tracos as p, k (k)}{#if 'nota' in p}{const x = $derived(partes[p.nota] ?? partes[0]!)}{#key x}<div class="nota" role="group" aria-label="Mudança {v + 1} de {partes.length}">
          <p>{x.porque}{#if x.aviso}{' '}<strong>{x.aviso}</strong>{/if}</p>
          {#if mao !== null}<textarea class="entrada" rows={mao.length > 60 ? 3 : 1} aria-label="Como deve ficar" bind:value={mao} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); poeMao(); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); void foca(); } }} {@attach (n) => n.focus()}></textarea>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}{/if}
          <div class="bts">
            {#if mao === null}<button type="button" class="bt tinta" data-aceita onclick={() => poe()}>Aceitar</button><button type="button" class="bt" onclick={() => (mao = leva(x))}>Ajustar</button><button type="button" class="bt solto" onclick={recusa}>Recusar</button>
            {:else}<button type="button" class="bt tinta" onclick={poeMao}>Pôr assim</button><button type="button" class="bt solto" onclick={foca}>Voltar</button>{/if}
            {#if partes.length > 1 && mao === null}<button type="button" class="bt solto passa" onclick={() => { viva = (v + 1) % partes.length; void foca(); }}>Próxima, {v + 1} de {partes.length}</button>{/if}
          </div>
        </div>{/key}
      {:else if 'i' in p}<span class={['parte', { viva: p.i === v }]} role="button" tabindex={p.i === v ? -1 : 0} aria-label="{p.sai.trim() ? `Sai ${p.sai.trim()}. ` : ''}{p.entra.trim() ? `Entra ${p.entra.trim()}.` : ''}" onclick={() => { viva = p.i; void foca(); }} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); viva = p.i; void foca(); } }}>{#if p.sai}<del>{@render escrito(p.sai)}</del>{/if}{#if p.sai.trim() && p.entra.trim()}{' '}{/if}{#if p.entra}<ins>{@render escrito(p.entra)}</ins>{/if}</span>
      {:else if 't' in p}{p.t}{:else}{@render escrito(`[${p.campo}]`)}{/if}{/each}</div>
    <footer>{ASSINA[assina]}</footer>
  </article>
</section>

<style>
  .ajuste {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  form {
    display: grid;
    gap: 6px;
  }
  label {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .pede {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .pede .entrada {
    flex: 1 1 150px;
    min-width: 0;
  }
  .diz {
    display: grid;
    gap: 6px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .diz:empty {
    display: none;
  }
  .dicas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dicas button {
    min-height: var(--alvo);
    padding: 6px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
    text-align: left;
  }
  .dicas button:hover {
    background: var(--bandeja);
    color: var(--tinta);
  }
  .conta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: var(--alvo);
  }
  .conta b {
    color: var(--tinta);
    font-weight: 600;
  }
  .folha {
    padding: clamp(18px, 5vw, 32px);
    border: 1px solid var(--linha-forte);
    border-radius: 6px;
    background: #fff;
    box-shadow: var(--sombra);
    line-height: 1.75;
  }
  .folha header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 12px;
    border-bottom: 2px solid var(--cor);
    font-size: 13px;
    color: var(--tinta-2);
  }
  h4 {
    margin: 22px 0 12px;
    font-size: 16px;
    font-weight: 650;
  }
  .texto {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .campo-dela {
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--atencao-suave);
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
  }
  .campo-dela.cor {
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  .parte {
    border-radius: 4px;
    cursor: pointer;
  }
  del {
    color: var(--tinta-3);
    text-decoration: line-through 1.5px;
    transition: background-color 220ms;
  }
  del .campo-dela,
  del .campo-dela.cor {
    background: none;
    color: inherit;
    text-decoration: line-through 1.5px;
  }
  /* O que entra é sublinhado pela gota, da esquerda para a direita, como quem escreve. */
  ins {
    text-decoration: none;
    font-weight: 550;
    background: linear-gradient(var(--cor), var(--cor)) 0 100% / 100% 2px no-repeat;
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
    animation: escreve 420ms var(--curva);
  }
  @keyframes escreve {
    from {
      background-size: 0 2px;
    }
  }
  ins .campo-dela,
  ins .campo-dela.cor {
    background: none;
    color: inherit;
  }
  .viva del {
    background: var(--bandeja);
  }
  .viva ins {
    background-color: var(--suave);
  }
  .nota {
    display: grid;
    gap: 10px;
    margin: 8px 0 14px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-top: 2px solid var(--cor);
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 13px;
    line-height: 1.5;
    white-space: normal;
    transform-origin: 24px 0;
    animation: nasce 280ms var(--curva);
  }
  @keyframes nasce {
    from {
      opacity: 0;
      transform: scale(0.9, 0.6);
    }
  }
  .nota strong {
    color: var(--atencao);
    font-weight: 550;
  }
  .bts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .passa {
    margin-left: auto;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  .folha footer {
    width: 60%;
    margin: 44px auto 0;
    padding-top: 6px;
    border-top: 1px solid var(--tinta);
    text-align: center;
    font-size: 13px;
  }
</style>
