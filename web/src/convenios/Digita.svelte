<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { diaCheio } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import { origemDe } from '../pecas/lugar';
  import EditaCampo from './EditaCampo.svelte';
  import { camposDe, copiaveis, daSecao, naFila, proximo, type Guia, type Tabelas } from './guia';

  /**
   * Uma guia para digitar no portal da operadora: um campo por vez, na ordem dela. O botão de baixo copia o próximo, e o
   * Enter repete. Com `sozinho`, voltar do portal para cá já deixa o próximo copiado.
   */
  interface Props { g: Guia; tabelas: Tabelas; temOutra: boolean; onmudou: (g: Guia | null) => void; ondigitou: (sim: boolean) => Promise<void>; onpapel: (de: Origem) => void }
  const { g, tabelas, temOutra, onmudou, ondigitou, onpapel }: Props = $props();
  const CHAVE = 'silvea:guia:sozinho';
  const feitos = new SvelteSet<string>();
  let vez = $state<string | null>(null);
  let edita = $state<string | null>(null);
  let tudo = $state(false);
  let indo = $state(false);
  let sozinho = $state(false);
  let raiz = $state<HTMLElement>();
  let botao = $state<HTMLButtonElement>();
  const fila = $derived(copiaveis(g));
  const falta = $derived(g.faltam.length);
  const vazios = $derived(camposDe(g).filter((c) => !naFila(c)).length);
  const quantos = $derived(fila.filter((c) => feitos.has(c.n)).length);
  const aqui = $derived(vez && fila.some((c) => c.n === vez) && !feitos.has(vez) ? vez : proximo(fila, feitos, vez));
  const campo = $derived(fila.find((c) => c.n === aqui) ?? null);
  onMount(() => {
    try {
      sozinho = localStorage.getItem(CHAVE) === '1';
    } catch { /* Sem guardar no navegador, a escolha vale só agora. */ }
  });
  function liga(sim: boolean): void {
    sozinho = sim;
    try {
      localStorage.setItem(CHAVE, sim ? '1' : '0');
    } catch { /* Igual acima. */ }
  }
  async function copia(n: string, calado = false): Promise<void> {
    const c = fila.find((x) => x.n === n);
    if (!c) return;
    try {
      await navigator.clipboard.writeText(c.valor);
    } catch {
      if (calado) return;
      return avisos.ruim('O navegador não deixou copiar. Selecione o texto e copie.');
    }
    feitos.add(n);
    vez = n;
    await tick();
    const e = raiz?.querySelector<HTMLElement>('.vez');
    if (e) e.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  /** Voltou do portal: o que foi colado já foi, e o próximo fica pronto para colar. */
  function voltou(): void {
    if (sozinho && quantos && aqui && !edita && !document.querySelector('dialog[open]')) void copia(aqui, true);
  }
  async function marca(sim: boolean): Promise<void> {
    if (indo) return;
    indo = true;
    await ondigitou(sim);
    indo = false;
  }
  export function preenche(nome: string): void {
    edita = g.secoes.flatMap(daSecao).find((c) => c.nome === nome && c.muda)?.n ?? null;
  }
  export function foca(): void {
    botao?.focus({ preventScroll: true });
  }
</script>

<svelte:window onfocus={voltou} />
<article class="guia" bind:this={raiz} aria-label="Guia {g.numero}, {g.paciente}">
  <header>
    <div class="cresce"><h2>{g.paciente}</h2><p class="apoio">{g.consulta ? 'Guia de consulta' : 'Guia de serviço, SP/SADT'} {g.numero}. {g.servico} em {diaCheio(g.dia)}, com {g.profissional}. {reais(g.valor)}</p></div>
    <button class="bt" onclick={(e) => onpapel(origemDe(e))}>Imprimir</button>
  </header>
  {#if falta}<p class="branco">{plural(falta, 'campo sai', 'campos saem')} em branco. Toque em Falta preencher.</p>{/if}
  {#each g.secoes as s, i (i)}
    {const linhas = $derived(daSecao(s).filter((c) => tudo || naFila(c)))}
    {#if linhas.length}<section>
      {#if s.titulo}<h3>{s.titulo}</h3>{/if}
      <div class="campos">
        {#each linhas as c (c.n)}
          {#if edita === c.n}<EditaCampo {c} {g} {tabelas} onpronto={onmudou} onsai={() => (edita = null)} />
          {:else}<div class={['campo-g', { vez: c.n === aqui, feito: feitos.has(c.n), falta: c.falta, largo: c.valor.length > 24 }]}>
            <button type="button" class="valor-g" disabled={!c.valor && !c.muda} aria-label={c.valor ? `Copiar ${c.nome}: ${c.valor}` : `Preencher ${c.nome}`} onclick={() => (c.valor ? copia(c.n) : (edita = c.n))}>
              <small><i>{c.n}</i>{c.nome}</small>
              <b>{c.valor || (c.falta ? 'Falta preencher' : 'Em branco')}</b>{#if c.diz}<span class="diz">{c.diz}</span>{/if}
              {#if c.confira}<span class="diz olhe">A Silvea supôs. Confira.</span>{:else if c.mudou}<span class="diz">Escrito só nesta guia</span>{/if}
            </button>
            {#if feitos.has(c.n)}<span class="foi" aria-hidden="true">Copiado</span>{/if}
            {#if c.muda && c.valor}<button type="button" class="muda" aria-label="Mudar {c.nome}" onclick={() => (edita = c.n)}>Mudar</button>{/if}
          </div>{/if}
        {/each}
      </div>
    </section>{/if}
  {/each}
  {#if vazios}<button class="bt link" aria-expanded={tudo} onclick={() => (tudo = !tudo)}>{tudo ? 'Esconder os que ficam em branco' : `Ver ${plural(vazios, 'campo', 'campos')} que ${vazios === 1 ? 'fica' : 'ficam'} em branco`}</button>{/if}

  <footer>
    <i class="fio" style:--p={fila.length ? quantos / fila.length : 0}></i>
    <p class="conta" role="status">{#if g.digitada_em}Digitada{g.digitada_por ? ` por ${g.digitada_por}` : ''}{:else}{quantos} de {fila.length} copiados{/if}</p>
    <label class="so-vai"><input type="checkbox" checked={sozinho} onchange={(e) => liga(e.currentTarget.checked)} /><span>Copiar o próximo quando eu voltar do portal</span></label>
    <div class="acoes">
      {#if g.digitada_em}<button class="bt" disabled={indo} onclick={() => marca(false)}>Ainda não digitei</button>{#if temOutra}<button bind:this={botao} class="bt tinta" onclick={() => marca(true)}>Próxima guia</button>{/if}
      {:else if campo}<button class="bt" disabled={indo} onclick={() => marca(true)}>Já digitei esta</button><button bind:this={botao} class="bt tinta copia" onclick={() => copia(campo.n)}><span class="corta">Copiar {campo.nome.charAt(0).toLowerCase() === campo.nome.charAt(0) || /^[A-Z]{2}|^Nº/.test(campo.nome) ? campo.nome : campo.nome.charAt(0).toLowerCase() + campo.nome.slice(1)}</span></button>
      {:else}<button bind:this={botao} class="bt tinta" disabled={indo} onclick={() => marca(true)}>{temOutra ? 'Digitei, próxima guia' : 'Digitei esta guia'}</button>{/if}
    </div>
  </footer>
</article>

<style>
  .guia {
    display: grid;
    align-content: start;
    gap: 18px;
    min-width: 0;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 10px 16px;
  }
  header .cresce {
    flex-basis: 240px;
    min-width: 0;
  }
  h3 {
    margin-bottom: 8px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  .branco {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
    font-weight: 550;
  }
  .campos {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 190px), 1fr));
    gap: 8px;
  }
  .campo-g {
    position: relative;
    min-width: 0;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    /* O alto e o rodapé ficam parados: o campo da vez para entre os dois. */
    scroll-margin: 90px 0 120px;
    transition: border-color 180ms var(--curva), background 180ms var(--curva), box-shadow 180ms var(--curva);
  }
  .largo {
    grid-column: span 2;
  }
  .valor-g {
    display: grid;
    align-content: start;
    gap: 2px;
    width: 100%;
    height: 100%;
    min-height: 58px;
    padding: 9px 12px;
    border-radius: inherit;
    text-align: left;
  }
  .valor-g:disabled {
    cursor: default;
  }
  small {
    display: flex;
    gap: 6px;
    padding-right: 48px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  small i {
    color: var(--tinta-3);
    font-style: normal;
    font-variant-numeric: tabular-nums;
  }
  .valor-g b {
    font-size: 15px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .olhe {
    color: var(--atencao);
  }
  .feito {
    border-color: transparent;
    background: var(--nevoa);
  }
  .feito b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .falta {
    border-color: transparent;
    background: var(--atencao-suave);
  }
  .falta b {
    color: var(--atencao);
  }
  .vez {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--suave);
  }
  .foi,
  .muda {
    position: absolute;
    top: 0;
    right: 0;
    padding: 9px 12px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .foi {
    pointer-events: none;
  }
  .muda {
    min-height: var(--alvo);
    border-radius: var(--r);
    background: inherit;
    color: var(--tinta);
    font-weight: 550;
  }
  @media (hover: hover) {
    .muda {
      opacity: 0;
    }
    .campo-g:hover {
      border-color: var(--linha-forte);
    }
    .vez:hover {
      border-color: var(--cor);
    }
    .campo-g:hover .muda,
    .muda:focus-visible {
      opacity: 1;
    }
    .campo-g:hover .foi {
      opacity: 0;
    }
  }
  @media (hover: none) {
    .campo-g:has(.muda) .foi {
      top: auto;
      bottom: 0;
    }
  }
  footer {
    position: sticky;
    bottom: calc(14px + var(--menu));
    z-index: 3;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
    /* O canto de baixo é da gota. */
    margin-right: 72px;
    padding: 12px 12px 12px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    overflow: hidden;
  }
  .fio {
    position: absolute;
    inset: 0 0 auto;
    height: 3px;
    background: var(--cor);
    transform: scaleX(var(--p));
    transform-origin: 0 50%;
    transition: transform 320ms var(--curva);
  }
  .conta {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .so-vai {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 8px;
    min-width: 200px;
    min-height: var(--alvo);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .so-vai input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .acoes {
    display: flex;
    gap: 8px;
    min-width: 0;
  }
  .copia {
    min-width: 0;
    max-width: 300px;
  }
  @media (max-width: 760px) {
    .largo {
      grid-column: 1 / -1;
    }
    .campo-g {
      scroll-margin-bottom: 240px;
    }
    footer {
      bottom: calc(78px + var(--menu));
      margin-right: 0;
    }
    /* No celular não há portal do lado para voltar dele. */
    .so-vai {
      display: none;
    }
    .acoes {
      flex: 1 1 100%;
    }
    .acoes .tinta {
      flex: 1;
      max-width: none;
    }
  }
</style>
