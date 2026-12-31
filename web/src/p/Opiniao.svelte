<script lang="ts">
  import { ehErro, recado } from '../nucleo/api';
  import type { Clinica } from '../nucleo/tipos';
  import { chama, insiste } from './porta';
  import Regua from './Regua.svelte';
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
  $effect(() => tela.agua(foi ? 1.06 : nota === null ? 0.16 : 0.12 + nota * 0.045));
  async function manda(): Promise<void> {
    if (nota === null || indo) return;
    indo = true;
    erro = '';
    try {
      await insiste(() => chama('POST', '/opiniao', { nota, texto: texto.trim() || null }), (e) => (tela.semRede = e));
      foi = true;
    } catch (e) {
      // A primeira tinha chegado, e só a resposta se perdeu.
      if (ehErro(e, 'ja_respondeu')) foi = true;
      else erro = recado(e);
    }
    indo = false;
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
    <Regua valor={nota} nomeada="pergunta" pontas={['0, não recomendaria', '10, com certeza']} onmuda={(n) => (nota = n)} />
    {#if nota !== null}<label class="campo sobe"><span>{pede} Se quiser contar.</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={texto}></textarea></label>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao"><button class="bt tinta todo" disabled={nota === null || indo}>{indo ? 'Enviando' : 'Enviar'}</button><p class="miudo">A gerência lê o que você escreveu, com o seu nome. Quem atendeu você vê só a nota média.</p></div>
  </form>
{/if}

<style>
  textarea {
    resize: vertical;
  }
</style>
