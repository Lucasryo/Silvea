<script lang="ts">
  import { recado } from '../nucleo/api';
  import Icone from './Icone.svelte';
  import type { Origem } from './lugar';
  import Pin from './Pin.svelte';
  import Pop from './Pop.svelte';

  /**
   * Antes de voltar um passo, a pessoa vê o que volta, o que vai junto e o que fica. Nada em cadeia sem aparecer aqui.
   * Quando a ação não se desfaz, `naoVolta` diz isso e o que fazer no lugar, e o botão some.
   * O aviso na hora, com "Desfazer", é o `avisos.mostra(texto, desfaz)`. Este cartão é para depois da hora.
   */
  interface Props {
    titulo: string;
    sub?: string;
    volta: string[];
    /** O título da primeira lista, quando o que se faz não é voltar um passo. */
    rotulo?: string;
    junto?: string[];
    fica?: string[];
    naoVolta?: string;
    pede?: 'nada' | 'motivo' | 'pin' | undefined;
    acao?: string;
    de?: Origem | undefined;
    onfaz: (o: { motivo: string; pin: string }) => Promise<void>;
    onfecha: () => void;
  }
  const { titulo, sub = '', volta, rotulo = 'O que volta', junto = [], fica = [], naoVolta = '', pede = 'nada', acao = 'Desfazer', de, onfaz, onfecha }: Props = $props();
  // O servidor pede de 5 a 200 letras.
  let motivo = $state('');
  let indo = $state(false);
  let erro = $state('');
  const pronto = $derived(pede === 'nada' || motivo.trim().length > 4);

  async function faz(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await onfaz({ motivo: motivo.trim(), pin: '' });
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#snippet lista(nome: string, itens: string[], tom: 'volta' | 'junto' | 'fica', i: number)}
  {#if itens.length}
    <section class="sobe" style:--i={i}>
      <h3>{nome}</h3>
      <ul>{#each itens as t (t)}<li><i class={tom}><Icone nome={tom === 'fica' ? 'cadeado' : 'historia'} t={15} /></i>{t}</li>{/each}</ul>
    </section>
  {/if}
{/snippet}

<Pop {titulo} {sub} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if naoVolta}<p class="nao"><Icone nome="alerta" t={20} />{naoVolta}</p>
      {:else}
        {@render lista(rotulo, volta, 'volta', 0)}
        {@render lista('Vai junto', junto, 'junto', 1)}
        {@render lista('O que fica', fica, 'fica', 2)}
        {#if pede !== 'nada'}<label class="campo"><span>Por quê?</span><input class="entrada" maxlength="200" data-foco bind:value={motivo} /></label>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if pede === 'pin'}<Pin {acao} {pronto} onassina={async (pin) => { await onfaz({ motivo: motivo.trim(), pin }); fecha(); }} />
        {:else}<button class="bt tinta todo" data-foco={pede === 'nada' || undefined} disabled={!pronto || indo} onclick={() => faz(fecha)}><Icone nome="historia" t={18} />{acao}</button>{/if}
      {/if}
      <button class="bt solto todo" onclick={fecha}>Deixar como está</button>
    </div>
  {/snippet}
</Pop>

<style>
  h3 {
    margin-bottom: 8px;
    font-size: 13px;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    gap: 10px;
    line-height: 1.4;
  }
  i {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    margin-top: -2px;
    border-radius: var(--r-p);
    background: var(--suave);
    color: var(--link);
  }
  i.junto {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  i.fica {
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .nao {
    display: flex;
    gap: 12px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
