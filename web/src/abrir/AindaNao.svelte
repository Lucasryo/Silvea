<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { numeroDe, OFICIOS } from './aindanao';
  import type { AreaId } from '../areas/tipos';

  /** A porta está fechada, ou a profissão ainda não abriu. Não é beco: a pessoa fala com alguém, ou deixa o e-mail para ser avisada. */
  interface Props { /** A profissão que a pessoa escolheu no site. */ quis: AreaId | null; whatsapp?: string | null }
  const { quis, whatsapp = null }: Props = $props();
  // svelte-ignore state_referenced_locally
  let area = $state<AreaId>(quis ?? 'medica');
  let email = $state('');
  let aceito = $state(false);
  let erro = $state('');
  let indo = $state(false);
  let feito = $state(false);
  const conversa = $derived(numeroDe(whatsapp, `Olá! Quero usar a Silvea${quis ? `, para ${OFICIOS[quis]}` : ''}. Como faço para entrar?`));
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      await pede('POST', '/interesse', { email: email.trim(), area, aceito }, { publica: true, repete: false });
      feito = true;
    } catch (x) {
      erro = ehErro(x, 'email_invalido') ? 'Confira o e-mail. Ele tem esta forma: nome@exemplo.com.' : recado(x);
    }
    indo = false;
  }
</script>

<h1>{quis ? `Ainda não abrimos para ${OFICIOS[quis]}` : 'A Silvea abre por convite'}</h1>
<p class="apoio">{quis ? 'A Silvea começa pela clínica médica, para cada profissão entrar pronta. Deixe o e-mail e a gente avisa.' : 'Quem conversa com você na Silvea manda um link pelo WhatsApp. É por ele que a sua clínica nasce.'}</p>
{#if conversa}<a class="bt tinta" href={conversa} target="_blank" rel="noopener">Falar com a Silvea</a>{/if}
{#if feito}<p class="feito surge" role="status">Anotado. A gente escreve uma vez, no dia em que abrir.</p>
{:else}<form class="pilha" onsubmit={guarda}>
  {#if !quis}<label class="campo"><span>Sua profissão</span><select class="entrada" bind:value={area}>{#each Object.entries(OFICIOS) as [id, t] (id)}<option value={id}>{t[0]!.toUpperCase()}{t.slice(1)}</option>{/each}</select></label>{/if}
  <label class="campo"><span>Seu e-mail</span><input class="entrada" type="email" required maxlength="200" autocomplete="email" bind:value={email} /></label>
  <label class="sim"><input type="checkbox" required bind:checked={aceito} /><span>Aceito receber um e-mail da Silvea quando ela abrir para a minha profissão. Só isso, e por até um ano.</span></label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class={['bt', { tinta: !conversa }]} disabled={indo}>{indo ? 'Guardando' : 'Avise quando abrir'}</button>
</form>{/if}

<style>
  form,
  .feito {
    width: 100%;
    padding-top: 16px;
    border-top: 1px solid var(--linha);
    text-align: left;
  }
  .sim {
    display: flex;
    gap: 10px;
    min-height: 44px;
    color: var(--tinta-2);
    font-size: 13.5px;
    line-height: 1.45;
  }
  .sim input {
    width: 18px;
    height: 18px;
    margin-top: 2px;
    flex: none;
    accent-color: var(--cor);
  }
</style>
