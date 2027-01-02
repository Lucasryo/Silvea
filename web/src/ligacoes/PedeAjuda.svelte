<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import type { Tela } from '../nucleo/telas';
  import Pop from '../pecas/Pop.svelte';
  import { daParaMandar, pareceDado, type Ajuda } from './tipos';

  /** Escrever para a Silvea sem sair de onde se está. A tela e o código do erro vão sozinhos, e a pessoa vê que foram. */
  const { tela }: { tela: Tela | undefined } = $props();
  const p = untrack(() => ajuda.pedido!);
  let assunto = $state(p.assunto ?? '');
  let texto = $state(p.texto ?? '');
  let levaCodigo = $state(true);
  let erro = $state('');
  let indo = $state(false);
  let feito = $state.raw<Ajuda | null>(null);
  const id = uuid7();
  const cuidado = $derived(pareceDado(`${assunto} ${texto}`));
  async function manda(e?: SubmitEvent): Promise<void> {
    e?.preventDefault();
    if (indo || !daParaMandar(assunto, texto)) return;
    indo = true;
    erro = '';
    try {
      feito = await pede<Ajuda>('POST', '/ajuda', { id, assunto: assunto.trim(), texto: texto.trim(), ...(tela && { tela: tela.raiz }), ...(p.codigo && levaCodigo && { codigo: p.codigo }), ...(p.devolver && { devolver: true }) }, { repete: true });
      ajuda.mandou();
      p.mandou?.();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="aviso" titulo={feito ? 'Chegou na Silvea' : 'Pedir ajuda'} sub={feito ? '' : 'Uma pessoa da Silvea lê e responde aqui dentro.'} tipo="centro" largura={480} de={p.de} onfecha={() => (ajuda.pedido = null)}>
  {#snippet children(fecha)}
    {#if feito}
      <div class="pilha sobe"><p>É o pedido número {feito.n}. Pode fechar e seguir: quando responderem, você recebe um aviso.</p><div class="linha quebra"><button class="bt tinta" data-foco onclick={fecha}>Voltar ao trabalho</button><button class="bt" onclick={() => { fecha(); rota.vai(`/ajuda/${feito!.id}`); }}>Ver o pedido</button></div></div>
    {:else}
      <form class="pilha" onsubmit={manda}>
        <label class="campo"><span>Assunto</span><input class="entrada" data-foco={!p.assunto || undefined} maxlength="120" placeholder="A folha não imprime" bind:value={assunto} /></label>
        <label class="campo"><span>{p.rotulo ?? 'O que aconteceu'}</span><textarea class="entrada" rows="5" data-foco={p.assunto ? true : undefined} maxlength="4000" placeholder="O que você fez, e o que esperava que acontecesse" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void manda(); }}></textarea><small class={{ mal: cuidado }}>{cuidado || `Não escreva nome de ${pal.um}. Diga só o que houve.`}</small></label>
        {#if tela || p.codigo}<div class="vai"><b>Vai junto</b>{#if tela}<span>A tela em que você está: {tela.nome}.</span>{/if}{#if p.codigo}<label><input type="checkbox" bind:checked={levaCodigo} /><span>O código do erro que apareceu: <code>{p.codigo}</code></span></label>{/if}</div>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || !daParaMandar(assunto, texto)}>Mandar</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .pilha {
    gap: 16px;
  }
  textarea {
    height: auto;
    padding-block: 10px;
    line-height: 1.5;
    resize: vertical;
  }
  .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  .vai {
    display: grid;
    gap: 4px;
    padding: 11px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .vai b {
    color: var(--tinta);
    font-weight: 600;
  }
  .vai label {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    cursor: pointer;
  }
  .vai input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  code {
    font: 13px ui-monospace, 'SF Mono', Menlo, monospace;
    color: var(--tinta);
  }
</style>
