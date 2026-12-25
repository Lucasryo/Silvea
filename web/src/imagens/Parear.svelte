<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { pede } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Ponte } from './tipos';

  /** O código que liga um computador. Vale dez minutos e uma vez só; a tela percebe sozinha quando ele foi usado. */
  const { de, pontes, onolha, onfecha }: { de: Origem; pontes: Ponte[]; onolha: () => unknown; onfecha: () => void } = $props();
  let c = $state.raw<{ codigo: string; expira_em: string } | null>(null);
  let agora = $state(Date.now());
  const antes = untrack(() => new Set(pontes.map((p) => p.id)));
  const nova = $derived(c && pontes.find((p) => !antes.has(p.id)));
  const falta = $derived(c ? Math.max(0, Math.round((Date.parse(c.expira_em) - agora) / 1000)) : 0);
  onMount(() => {
    let n = 0;
    const t = setInterval(() => {
      agora = Date.now();
      if (c && !nova && falta > 0 && ++n % 3 === 0) void onolha();
    }, 1000);
    return () => clearInterval(t);
  });
</script>

<Pop capa="aparelho" titulo="Ligar um computador" {de} tipo="centro" largura={480} {onfecha}>
  {#snippet children(fecha)}
    {#if nova}
      <div class="pronto surge" role="status"><span class="gota" aria-hidden="true"></span><h3>{nova.maquina} está ligado</h3><p>Agora ponha os três dados da Ponte no menu do aparelho e mande um teste de lá. Ele vai aparecer aqui pedindo para entrar.</p><button class="bt tinta" onclick={fecha}>Ver os dados</button></div>
    {:else if c && falta > 0}
      <p>No computador que fica ligado perto dos aparelhos, abra a Ponte e digite:</p>
      <p class="codigo surge" aria-label="Código {c.codigo.split('').join(' ')}">{#each c.codigo.split('') as l, i (i)}<span style:--i={i}>{l}</span>{/each}</p>
      <dl><dt>Endereço da clínica</dt><dd>{location.host}</dd></dl>
      <p class="apoio" role="timer">Vale por mais {Math.floor(falta / 60)}:{String(falta % 60).padStart(2, '0')}, uma vez só. Esta tela avisa quando ligar.</p>
    {:else}
      {#if c}<p class="venceu">O código venceu. Peça outro.</p>{/if}
      <p>A Ponte é um programa pequeno: recebe as imagens do ultrassom, do raio-x e do PACS e entrega na ficha certa. Ela só fala para fora, por conexão segura.</p>
      <p class="apoio">Quem tiver o código liga um computador à clínica. Por isso ele pede o seu PIN.</p>
      <Pin acao="Gerar o código" foco onassina={async (pin) => { c = await pede('POST', '/imagens/pontes/codigo', { pin }, { repete: false }); agora = Date.now(); }} />
    {/if}
  {/snippet}
</Pop>

<style>
  .codigo {
    display: flex;
    gap: 6px;
    margin: 16px 0;
    user-select: all;
  }
  .codigo span {
    flex: 1;
    padding: 10px 0;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
    font-size: clamp(20px, 6vw, 30px);
    font-weight: 700;
    line-height: 1.2;
    text-align: center;
    animation: cai 320ms var(--curva) backwards;
    animation-delay: calc(var(--i) * 45ms);
  }
  .codigo span:nth-child(4) {
    margin-right: 10px;
  }
  @keyframes cai {
    from {
      opacity: 0;
      translate: 0 -14px;
    }
  }
  dl {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin: 0 0 12px;
    padding: 10px 0;
    border-block: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    font-weight: 600;
    user-select: all;
    overflow-wrap: anywhere;
  }
  p + p {
    margin-top: 10px;
  }
  .venceu {
    color: var(--atencao);
  }
  .pronto {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 14px 0;
    text-align: center;
  }
  .gota {
    width: 34px;
    height: 34px;
    border-radius: 50% 4px 50% 50%;
    background: var(--cor);
    rotate: -45deg;
  }
  @media (max-width: 400px) {
    .codigo {
      gap: 3px;
    }
    .codigo span:nth-child(4) {
      margin-right: 5px;
    }
  }
</style>
