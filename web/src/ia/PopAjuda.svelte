<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import type { Ficha } from '../atendimento/ficha.svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { AjudaIa } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { dizUso } from './ajuda';
  import { anota } from './pede.svelte';

  /** O que o prontuário diz da ajuda da IA, enquanto dá para mudar: tirar o que saiu do texto e dizer que a pessoa soube. */
  interface Props { f: Ficha; de: Origem; onfecha: () => void }
  const { f, de, onfecha }: Props = $props();
  let indo = $state('');
  let erro = $state('');
  const contada = $derived(f.dados.ajuda_ia_contada_em);
  async function faz(q: string, x: () => Promise<void>): Promise<void> {
    indo = q;
    erro = '';
    try {
      await x();
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
  const tira = (u: AjudaIa, fecha: () => void): Promise<void> => faz(u.pedido_id, async () => {
    f.ajudou(await anota(u.pedido_id, 0));
    if (!f.dados.ajuda_ia.length) fecha();
    avisos.mostra('O prontuário não diz mais isto', () => void anota(u.pedido_id, u.linhas).then((a) => f.ajudou(a), (e: unknown) => avisos.ruim(recado(e))));
  });
</script>

<Pop titulo="A IA ajudou neste texto" sub="Fica escrito no prontuário, no papel e na ficha que o {pal.dono} leva." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <ul>
        {#each f.dados.ajuda_ia as u, i (u.pedido_id)}
          <li class="linha sobe" style:--i={i}><span class="cresce"><b>{dizUso(u)}</b><small>Você conferiu às {horaDe(u.em, sessao.fuso)}</small></span><button class="bt" disabled={Boolean(indo)} onclick={() => void tira(u, fecha)}>Tirei do texto</button></li>
        {/each}
      </ul>
      <blockquote class="sobe" style:--i={1}>Usei uma inteligência artificial para organizar as anotações. Eu li e conferi tudo.</blockquote>
      <div class="linha quebra">
        <button class="pilula" data-foco aria-pressed={Boolean(contada)} disabled={Boolean(indo)} onclick={() => void faz('conta', () => f.contaDaIa(!contada))}>Contei ao {pal.dono}</button>
        <span class="miudo cresce">{contada ? `Contado às ${horaDe(contada, sessao.fuso)}` : sessao.sistema.id === 'medica' ? 'Pede a Resolução CFM 2.454, de 2026' : 'Se quiser deixar registrado'}</span>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    gap: 12px;
  }
  li b {
    font-weight: 600;
  }
  li small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  blockquote {
    margin: 0;
    padding: 14px 16px;
    border-radius: 6px var(--r-g) var(--r-g) var(--r-g);
    background: var(--suave);
    font-size: 14px;
    line-height: 1.5;
  }
</style>
