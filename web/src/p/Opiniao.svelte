<script lang="ts">
  import { recado } from '../nucleo/api';
  import type { Clinica } from '../nucleo/tipos';
  import { chama, insiste } from './porta';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Opiniao } from './tipos';

  /** Uma pergunta só. A água sobe com a nota, e a frase é opcional. */
  const { clinica, nome, inicial }: { clinica: Clinica; nome: string; inicial: Opiniao } = $props();
  // svelte-ignore state_referenced_locally
  let nota = $state<number | null>(inicial.nota);
  let texto = $state('');
  // svelte-ignore state_referenced_locally
  let foi = $state(inicial.nota !== null);
  let indo = $state(false);
  let erro = $state('');
  let caixa: HTMLDivElement | undefined = $state();
  $effect(() => tela.agua(foi ? 1.06 : nota === null ? 0.16 : 0.12 + nota * 0.045));
  async function manda(): Promise<void> {
    if (nota === null || indo) return;
    indo = true;
    erro = '';
    try {
      await insiste(() => chama('POST', '/opiniao', { nota, texto: texto.trim() || null }), (e) => (tela.semRede = e));
      foi = true;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    nota = Math.max(0, Math.min(10, (nota ?? 5) + d));
    caixa?.querySelectorAll<HTMLElement>('button')[nota]?.focus();
  }
  /** O dedo pode escorregar pela régua: a água acompanha até soltar. */
  function escorrega(e: PointerEvent): void {
    if (!e.buttons) return;
    const b = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-n]');
    if (b && caixa?.contains(b) && Number(b.dataset.n) !== nota) {
      nota = Number(b.dataset.n);
      navigator.vibrate?.(8);
    }
  }
  const pede = $derived(nota === null ? '' : nota <= 6 ? 'O que deu errado?' : nota <= 8 ? 'O que faltou para ser 10?' : 'O que foi bom?');
</script>

{#if foi}
  <div class="corpo sobe" aria-live="polite">
    <h1 class="grande">Obrigado, {nome}.</h1>
    <p class="diz">{(nota ?? 10) <= 6 ? `Sentimos muito. Sua resposta já está com a gerência da ${clinica.nome}.` : `Sua resposta ajuda a ${clinica.nome} a cuidar melhor.`}</p>
  </div>
{:else}
  <form class="corpo sobe" onsubmit={(e) => { e.preventDefault(); void manda(); }}>
    <div><h1 id="pergunta">De 0 a 10, quanto você recomendaria a {clinica.nome} para alguém de quem gosta?</h1><p class="diz">Pense na consulta com {quem(inicial.profissional)}.</p></div>
    <div>
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <div bind:this={caixa} class="notas" role="radiogroup" aria-labelledby="pergunta" onkeydown={anda} onpointermove={escorrega}>{#each { length: 11 }, n (n)}<button type="button" class="op" data-n={n} role="radio" aria-checked={nota === n} tabindex={(nota ?? 0) === n ? 0 : -1} onclick={() => (nota = n)}>{n}</button>{/each}</div>
      <p class="pontas apoio"><span>0, não recomendaria</span><span>10, com certeza</span></p>
    </div>
    {#if nota !== null}<label class="campo sobe"><span>{pede} Se quiser contar.</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={texto}></textarea></label>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao"><button class="bt tinta todo" disabled={nota === null || indo}>{indo ? 'Enviando' : 'Enviar'}</button><p class="miudo">A gerência lê o que você escreveu, com o seu nome. Quem atendeu você vê só a nota média.</p></div>
  </form>
{/if}

<style>
  .notas {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 8px;
  }
  .notas .op:last-child {
    grid-column: span 2;
  }
  .notas {
    touch-action: pan-y;
  }
  .notas .op {
    justify-content: center;
    padding: 0;
    min-height: 44px;
    font-size: 1.15em;
  }
  .pontas {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 12px;
    margin-top: 10px;
  }
  textarea {
    resize: vertical;
  }
</style>
