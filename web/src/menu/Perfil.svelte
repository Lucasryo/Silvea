<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { app } from '../nucleo/app.svelte';
  import { diz, noAndroid } from '../nucleo/noapp';
  import { parado } from '../nucleo/parado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Cargo, Eu } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  const { eu, de, onfecha, oninstala }: { eu: Eu; de: Origem | undefined; onfecha: () => void; oninstala: () => void } = $props();
  const CARGO: Record<Cargo, string> = { Recepcao: 'Recepção', Profissional: 'Quem atende', Enfermagem: pal.apoio, Financeiro: 'Financeiro', Gerencia: 'Gerência' };
  const assina = $derived(sessao.pode('Prescrever') || sessao.pode('EditarProntuario'));
</script>

<Pop titulo={eu.usuario.nome} limpo {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="linha quem">
        <Rosto nome={eu.usuario.nome} t={52} />
        <div class="cresce"><h2>{eu.usuario.nome}</h2><p class="apoio">{CARGO[eu.usuario.cargo]}</p><p class="miudo corta">{eu.usuario.email}</p></div>
      </div>
      <div class="lista">
        <button data-foco onclick={() => { fecha(); rota.vai('/conta'); }}><span>Minha conta<small>{assina ? 'Assinatura, PIN, senha e tela escura' : 'PIN, senha, aparelhos e tela escura'}</small></span></button>
        {#if parado.limite}<button onclick={() => { fecha(); setTimeout(() => parado.trava(), 160); }}><span>Travar a tela<small>Volta com o seu PIN, do jeito que estava</small></span></button>{/if}
        <button onclick={() => { fecha(); setTimeout(() => (ajuda.respostas ? rota.vai('/ajuda') : ajuda.abre()), 160); }}><span>{ajuda.respostas ? 'A Silvea respondeu' : 'Pedir ajuda'}<small>{ajuda.respostas ? 'Abra para ler e responder' : 'Uma pessoa da Silvea responde aqui dentro'}</small></span></button>
        {#if noAndroid}<button onclick={() => { fecha(); setTimeout(() => diz({ t: 'trava' }), 160); }}><span>Abrir com a digital<small>Escolha se a Silvea pede o dedo ou o rosto</small></span></button>{/if}
        {#if app.jeito}<button onclick={() => { fecha(); setTimeout(oninstala, 160); }}><span>Instalar neste aparelho<small>Ícone próprio e tela cheia, sem loja</small></span></button>{/if}
        <button onclick={() => sessao.sai()}><span>Sair</span></button>
      </div>
    </div>
  {/snippet}
</Pop>

<style>
  .quem {
    gap: 14px;
    padding-top: 12px;
  }
  .lista {
    margin: 0 -10px -8px;
    padding-top: 8px;
    border-top: 1px solid var(--linha);
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 46px;
    padding: 6px 12px;
    border-radius: var(--r);
    font-weight: 600;
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  small {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
</style>
