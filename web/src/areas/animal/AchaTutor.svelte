<script lang="ts">
  import { le, recado } from '../../nucleo/api';
  import { lista } from '../../nucleo/texto';
  import { telefone } from '../../pacientes/diz';
  import type { Tutor } from '../tipos';

  /** Procura quem já é tutor pelo nome ou telefone. Não achou, o que foi digitado já vira o cadastro novo. */
  interface Props { escolhido: Tutor | null; onescolhe: (t: Tutor | null) => void; onnovo?: ((digitado: string) => void) | undefined; fora?: string; /** O que está escrito e ainda não virou escolha. */ texto?: string }
  let { escolhido, onescolhe, onnovo, fora = '', texto = $bindable('') }: Props = $props();
  const id = $props.id();
  let campo = $state<HTMLInputElement>();
  /** Volta ao campo com a lista aberta. */
  export const abre = (): void => campo?.focus();
  let itens = $state.raw<Tutor[] | null>(null);
  let vez = $state(0);
  let erro = $state('');
  let t: ReturnType<typeof setTimeout>;
  let n = 0;
  function digita(): void {
    clearTimeout(t);
    const b = texto.trim(), v = ++n;
    if (b.length < 2) return void (itens = null);
    t = setTimeout(() => le<{ itens: Tutor[] }>(`/tutores?busca=${encodeURIComponent(b)}`).then((r) => { if (v !== n) return; itens = r.itens.filter((x) => x.id !== fora).slice(0, 5); vez = 0; erro = ''; }, (e: unknown) => (erro = recado(e))), 160);
  }
  const total = $derived((itens?.length ?? 0) + (itens && onnovo ? 1 : 0));
  function escolhe(i: number): void {
    const x = itens?.[i];
    if (x) onescolhe(x);
    else onnovo?.(texto.trim());
    itens = null;
    texto = '';
  }
  function tecla(e: KeyboardEvent): void {
    if (!itens) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + total) % Math.max(1, total);
    else if (e.key === 'Enter' && total) escolhe(vez);
    else if (e.key === 'Escape') (e.stopPropagation(), (itens = null));
    else return;
    e.preventDefault();
  }
</script>

{#if escolhido}
  <div class="campo"><span>Tutor</span>
    <div class="dono"><span class="cresce"><b>{escolhido.nome}</b><small>{escolhido.telefone ? telefone(escolhido.telefone) : 'Sem telefone'}{#if escolhido.animais.length}. Já traz {lista(escolhido.animais.map((a) => a.nome))}{/if}</small></span><button type="button" class="bt solto" onclick={() => onescolhe(null)}>Trocar</button></div>
  </div>
{:else}
  <div class="campo acha">
    <label for={id}>Tutor</label>
    <input {id} bind:this={campo} class="entrada" role="combobox" aria-expanded={Boolean(itens)} aria-controls="{id}-l" aria-activedescendant={itens ? `${id}-${vez}` : undefined} autocomplete="off" placeholder="Nome ou telefone" bind:value={texto} oninput={digita} onkeydown={tecla} onfocus={() => !itens && digita()} onblur={() => { n++; clearTimeout(t); itens = null; }} />
    {#if itens}
      <ul id="{id}-l" role="listbox" aria-label="Tutores">
        {#each itens as x, i (x.id)}<li id="{id}-{i}" role="option" aria-selected={vez === i} class={{ vez: vez === i }} onpointerdown={(e) => { e.preventDefault(); escolhe(i); }} onpointermove={() => (vez = i)}><b>{x.nome}</b><small>{[x.telefone && telefone(x.telefone), x.animais.length ? `traz ${lista(x.animais.map((a) => a.nome))}` : 'sem animal ainda'].filter(Boolean).join(', ')}</small></li>{/each}
        {#if onnovo}<li id="{id}-{itens.length}" role="option" aria-selected={vez === itens.length} class={{ vez: vez === itens.length }} onpointerdown={(e) => { e.preventDefault(); escolhe(itens!.length); }} onpointermove={() => (vez = itens!.length)}><b>Novo tutor: {texto}</b><small>{itens.length ? 'Nenhum destes é a pessoa' : 'Ninguém com esse nome ou telefone'}</small></li>
        {:else if !itens.length}<li class="apoio">Ninguém com esse nome ou telefone.</li>{/if}
      </ul>
    {/if}
    {#if erro}<small class="erro">{erro}</small>{/if}
  </div>
{/if}

<style>
  .dono {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 6px 7px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .acha {
    position: relative;
  }
  label {
    font-size: 13px;
  }
  ul {
    position: absolute;
    top: calc(100% + 4px);
    z-index: 5;
    width: 100%;
    padding: 5px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra-pop, 0 12px 32px rgb(23 24 26 / 0.14));
  }
  li {
    padding: 7px 9px;
    border-radius: var(--r-p);
    cursor: pointer;
  }
  .vez {
    background: var(--nevoa);
    box-shadow: inset 3px 0 0 var(--cor);
  }
</style>
