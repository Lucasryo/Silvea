<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { le, pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** A senha do prontuário que saiu com quem não o lê. Só aparece quando houve um arquivo desses. */
  interface Guardada { id: Id; area: string | null; criada_em: Instante; por: string }
  let l = $state.raw<Guardada[]>([]);
  let pop = $state.raw<{ g: Guardada; de: Origem } | null>(null);
  let senha = $state('');
  onMount(() => void le<{ itens: Guardada[] }>('/levar/senhas').then((r) => (l = r.itens), () => {}));
  const quando = (g: Guardada): string => diaFalado(partes(g.criada_em, sessao.fuso).dia, sessao.hoje);
  const copia = (): void => void navigator.clipboard?.writeText(senha).then(() => avisos.mostra('Senha copiada.'), () => avisos.ruim('Não deu para copiar. Anote à mão.'));
</script>

{#if l.length}
  <Grupo id="senhas" titulo="Senhas do prontuário baixado" sub="Anote e guarde: sem a senha ninguém abre o arquivo">
    {#each l as g (g.id)}<Item nome="{alta(quando(g))}, por {g.por}" diz={g.area ? `A pasta de ${g.area.toLowerCase()}.` : 'A pasta prontuario, dentro do arquivo da clínica.'}><button class="bt" aria-label="Ver a senha do arquivo de {quando(g)}" onclick={(e) => { senha = ''; pop = { g, de: origemDe(e) }; }}>Ver a senha</button></Item>{/each}
  </Grupo>
{/if}
{#if pop}{const g = $derived(pop.g)}
  <Pop capa="papel" titulo="Senha do prontuário" sub="Arquivo de {quando(g)}, baixado por {g.por}." de={pop.de} largura={400} onfecha={() => { pop = null; senha = ''; }}>
    <div class="pilha">
      {#if senha}
        <code class="surge">{senha}</code>
        <p class="apoio">Abre com o 7-Zip no Windows ou o Keka no Mac. O Windows sozinho não abre.</p>
        <button class="bt tinta todo" onclick={copia}>Copiar</button>
      {:else}
        <p class="apoio">Quem tiver o arquivo e a senha lê o prontuário de todo mundo. Fica no histórico que você viu.</p>
        <Pin acao="Mostrar a senha" foco onassina={async (pin) => { senha = (await pede<{ senha: string }>('POST', `/levar/senhas/${g.id}`, { pin })).senha; }} />
      {/if}
    </div>
  </Pop>
{/if}

<style>
  code {
    padding: 16px 10px;
    border-radius: var(--r);
    background: var(--bandeja);
    font: 600 18px/1.5 ui-monospace, monospace;
    letter-spacing: 0.02em;
    text-align: center;
    user-select: all;
  }
</style>
