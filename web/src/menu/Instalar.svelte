<script lang="ts">
  import { app } from '../nucleo/app.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Gota from '../pecas/Gota.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { de, onfecha }: { de: Origem | undefined; onfecha: () => void } = $props();
  // O jeito de quando abriu: a oferta do navegador some no meio do caminho, e a janela não pode virar outra.
  const jeito = app.jeito;
  const dedo = matchMedia('(pointer: coarse)').matches;
  const PASSOS: Record<string, { faz: string; se?: string }[]> = {
    iphone: [
      { faz: 'Toque em Compartilhar', se: 'É o quadrado com a seta para cima. Se não aparecer, toque antes nos três pontos.' },
      { faz: 'Escolha Adicionar à Tela de Início', se: 'Role a lista para baixo se precisar.' },
      { faz: 'Toque em Adicionar', se: 'Se aparecer Abrir como App Web, deixe ligado.' },
    ],
    android: [
      { faz: 'Abra o menu do navegador', se: 'São os três pontos ou os três traços, no alto ou no pé da tela.' },
      { faz: 'Toque em Instalar ou Adicionar à tela inicial' },
      { faz: 'Confirme' },
    ],
    mac: [{ faz: 'No alto da tela, abra o menu Arquivo do Safari' }, { faz: 'Escolha Adicionar ao Dock' }, { faz: 'Clique em Adicionar' }],
  };
  const passos = jeito ? (PASSOS[jeito] ?? []) : [];
  let indo = $state(false);
  async function instala(fecha: () => void): Promise<void> {
    indo = true;
    const foi = await app.instala().catch(() => false);
    indo = false;
    if (foi || !app.jeito) fecha();
  }
</script>

<Pop capa="aparelho" titulo="Silvea neste aparelho" sub="Ícone próprio e tela cheia, sem passar por loja." tipo="centro" largura={420} {de} {onfecha}>
  <div class="pilha">
    <div class={['tela', { mesa: !dedo }]} aria-hidden="true">
      {#each { length: !dedo ? 6 : passos.length ? 4 : 8 } as _, i (i)}
        {#if i === (!dedo ? 3 : passos.length ? 1 : 5)}<span class="lugar"><i class="nosso"><Gota t={30} /></i><small>Silvea</small></span>
        {:else}<span class="lugar"><i></i><small class="risco"></small></span>{/if}
      {/each}
    </div>
    {#if passos.length}
      <ol>{#each passos as p, i (p.faz)}<li class="sobe" style:--i={i + 4}><b>{i + 1}</b><span>{p.faz}{#if p.se}<small>{p.se}</small>{/if}</span></li>{/each}</ol>
    {/if}
    <p class="apoio">{jeito === 'iphone' ? 'Pelo ícone, ela pede a sua senha na primeira vez.' : `Abre direto em ${sessao.clinica?.nome ?? 'sua clínica'}, com a mesma senha.`} Precisa de internet, e as fichas não ficam guardadas no aparelho.</p>
  </div>
  {#snippet pe(fecha)}
    {#if jeito === 'toque'}<button class="bt" onclick={fecha}>Agora não</button><button class="bt tinta" data-foco disabled={indo} onclick={() => instala(fecha)}>Instalar</button>
    {:else}<button class="bt tinta" onclick={() => { app.dispensa(); fecha(); }}>Entendi</button>{/if}
  {/snippet}
</Pop>

<style>
  /* A tela inicial do aparelho, com o lugar da Silvea esperando a gota. */
  .tela {
    display: grid;
    grid-template-columns: repeat(4, 56px);
    place-content: center;
    gap: 16px 20px;
    padding: 22px 0 18px;
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .mesa {
    grid-template-columns: repeat(6, 44px);
    gap: 14px;
    padding: 34px 0 26px;
  }
  .lugar {
    display: grid;
    justify-items: center;
    gap: 7px;
    height: 74px;
  }
  .mesa .lugar {
    height: 62px;
  }
  i {
    display: grid;
    place-items: center;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 24%;
    background: var(--linha);
  }
  .risco {
    width: 60%;
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
  }
  small {
    font-size: 11.5px;
    line-height: 1;
  }
  .nosso {
    background: var(--papel);
    box-shadow: var(--sombra);
    animation: pousa 620ms var(--curva) 260ms backwards;
  }
  .nosso + small {
    font-weight: 600;
    animation: surge 220ms ease-out 720ms backwards;
  }
  @keyframes pousa {
    from {
      opacity: 0;
      transform: translateY(-70px) scale(0.5);
    }
    60% {
      opacity: 1;
      transform: translateY(0) scale(1.08);
    }
  }
  ol {
    display: grid;
    gap: 14px;
  }
  li {
    display: flex;
    gap: 12px;
    font-weight: 600;
  }
  li b {
    display: grid;
    place-items: center;
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 12.5px;
  }
  li span {
    padding-top: 2px;
  }
  li small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.4;
  }
</style>
