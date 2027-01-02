<script lang="ts">
  import type { Snippet } from 'svelte';
  import { enderecoDe, quisDizer, telefoneBonito, type Endereco } from './dados';
  import type { Escrito } from './guarda';

  /** O que se escreve depois das três perguntas: a clínica, o acesso e, na fila, o contato. Desce enquanto a pessoa responde a primeira. */
  interface Props {
    onde: 'clinica' | 'acesso' | 'pedido';
    f: Escrito;
    jeito: 'sozinho' | 'equipe';
    /** O nome que vale: o da clínica, ou o da própria pessoa. */
    nome: string;
    end: Endereco | null;
    conferindo: boolean;
    trocaEnd: boolean;
    /** A pessoa escreveu o próprio endereço. */
    meu: boolean;
    senha: string;
    aceito: boolean;
    erro: string;
    falta: (senha: string, email: string, nomes?: string[]) => string;
    oPlano: Snippet<[number, boolean?]>;
    confere: (ja?: number) => void;
    onler: (e: MouseEvent & { currentTarget: HTMLElement }) => void;
  }
  let { onde, f = $bindable(), jeito, nome, end, conferindo, trocaEnd = $bindable(), meu = $bindable(), senha = $bindable(), aceito = $bindable(), erro, falta, oPlano, confere, onler }: Props = $props();
  let ve = $state(false);
  const quis = $derived(quisDizer(f.email));
  function endereco(e: Event & { currentTarget: HTMLInputElement }): void {
    const v = e.currentTarget.value.toLowerCase().normalize('NFD').replace(/[^a-z0-9-]/g, '');
    e.currentTarget.value = f.slug = v;
    meu = v !== '';
    confere();
  }
</script>

{#snippet zap(i: number, para = '')}<label class="campo sobe" style:--i={i}><span>WhatsApp, com DDD</span><input class="entrada" type="tel" inputmode="tel" autocomplete="tel-national" value={f.telefone} oninput={(e) => { f.telefone = telefoneBonito(e.currentTarget.value); e.currentTarget.value = f.telefone; }} />{#if para}<span class="diz">{para}</span>{/if}</label>{/snippet}
{#if onde === 'clinica'}
  {@render oPlano(1)}
  <label class="campo sobe" style:--i="2"><span>Seu nome</span><input class="entrada" data-foco maxlength="120" autocomplete="name" bind:value={f.pessoa} oninput={() => { if (!f.nome.trim()) confere(); }} /></label>
  {#if jeito === 'equipe'}
    <div class="escolha sobe" style:--i="3" role="radiogroup" aria-label="Você também atende?">
      <button type="button" role="radio" class="pilula" aria-checked={f.atende} onclick={() => (f.atende = true)}>Também atendo</button>
      <button type="button" role="radio" class="pilula" aria-checked={!f.atende} onclick={() => (f.atende = false)}>Só cuido da clínica</button>
    </div>
  {/if}
  <div class="campo sobe" style:--i="4">
    <label for="nome">{jeito === 'sozinho' ? 'Nome da clínica, se tiver um' : 'Nome da clínica'}</label>
    <input id="nome" class="entrada" maxlength="80" autocomplete="organization" placeholder={nome} aria-describedby="diz-end" bind:value={f.nome} oninput={() => confere()} />
    {#if trocaEnd}
      <label class="rotulo" for="end">O endereço dela</label>
      <span class={['juntos', { ruim: !!f.slug && !conferindo && end && !end.livre }]}><input id="end" maxlength="40" autocomplete="off" autocapitalize="none" spellcheck="false" aria-describedby="diz-end" value={f.slug} oninput={endereco} {@attach (e) => { if (!erro) e.focus(); }} /><small>{enderecoDe('')}</small></span>
    {/if}
    <span id="diz-end" class={['diz', { ruim: end && !end.livre && !conferindo }]} role="status">
      {#if nome.length < 2}O endereço para entrar todo dia sai do nome.
      {:else if conferindo}Conferindo o endereço
      {:else if end?.livre}{#if trocaEnd}Está livre. É por ele que você entra todo dia.{:else}Você entra por <b class="ende">{enderecoDe(f.slug)}</b>{/if}
      {:else if end}{end.motivo}{#if end.sugestao}{' '}<button type="button" class="trecho" onclick={() => { f.slug = end!.sugestao!; meu = true; confere(0); }}>{end.sugestao}</button> está livre.{/if}{/if}
      {#if !trocaEnd && nome.length > 1 && end && !conferindo}<button type="button" class="trecho" onclick={() => (trocaEnd = true)}>Trocar</button>{/if}
    </span>
  </div>
{:else if onde === 'acesso'}
  <label class="campo sobe" style:--i="1"><span>E-mail</span><input class="entrada" data-foco type="email" maxlength="200" autocomplete="username" autocapitalize="none" spellcheck="false" bind:value={f.email} /><span class="diz">Confira letra por letra. É por ele que você entra, e é nele que chega o endereço da clínica.</span></label>
  {#if quis}<p class="diz quis surge" role="status">Quis dizer <button type="button" class="trecho" onclick={() => (f.email = quis)}>{quis}</button>?</p>{/if}
  {@render zap(2, 'Só para uma pessoa da Silvea ajudar você a começar. Sem propaganda.')}
  <div class="campo sobe" style:--i="3">
    <div class="linha larga"><label class="rotulo" for="senha">Senha</label><button type="button" class="ve" aria-pressed={ve} onclick={() => (ve = !ve)}>{ve ? 'Esconder' : 'Mostrar'}</button></div>
    <input id="senha" class="entrada" type={ve ? 'text' : 'password'} maxlength="200" autocomplete="new-password" aria-describedby="diz-senha" bind:value={senha} />
    <span id="diz-senha" class="diz" role="status">{senha ? falta(senha, f.email.trim(), [f.pessoa, nome]) || 'Serve.' : 'Pelo menos 10 letras. Uma frase curta é fácil de lembrar.'}</span>
  </div>
  {@render oPlano(4, true)}
  <div class="aceite sobe" style:--i="5"><input id="aceito" type="checkbox" bind:checked={aceito} /><label for="aceito">Li e aceito os termos em nome da clínica.</label><button type="button" class="trecho" onclick={onler}>Ler os termos</button></div>
{:else}
  <label class="campo sobe" style:--i="1"><span>Seu nome</span><input class="entrada" data-foco maxlength="120" autocomplete="name" bind:value={f.pessoa} /></label>
  <label class="campo sobe" style:--i="2"><span>Nome da clínica</span><input class="entrada" maxlength="80" autocomplete="organization" bind:value={f.nome} /></label>
  {@render zap(3)}
  {@render oPlano(4)}
{/if}

<style>
  .ende {
    font-weight: 600;
    overflow-wrap: anywhere;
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
  .quis {
    margin-top: -8px;
    color: var(--atencao);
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
  .ve {
    padding: 4px 0;
    color: var(--tinta-2);
    font-size: 13px;
    text-decoration: underline;
    text-underline-offset: 3px;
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
</style>
