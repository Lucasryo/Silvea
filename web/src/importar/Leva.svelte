<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { guardaNoAparelho, pega, tamanho } from '../nucleo/envio';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { dizArquivos, dizFechado, type Previa } from './leva';

  /** Tudo o que é da clínica, num arquivo. O que a pessoa não lê vai fechado, e isso se diz antes do PIN. */
  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  let p = $state.raw<Previa | null>(null);
  let arquivos = $state(false);
  let cheio = $state('');
  const fechado = $derived(p && dizFechado(p));
  // Sem a prévia ainda dá para baixar: o arquivo explica tudo por dentro.
  onMount(() => void le<Previa>('/levar/previa').then((x) => (p = x), () => {}));
  async function baixa(pin: string, fecha: () => void): Promise<void> {
    cheio = '';
    let saiu: Awaited<ReturnType<typeof pega>>;
    try {
      saiu = await pega('/levar', { pin, arquivos });
    } catch (e) {
      // Não é o PIN: é a vez. O recado fica calmo e diz que nada se perdeu.
      if (!ehErro(e, 'levar_ocupado', 'ja_levando')) throw e;
      return void (cheio = recado(e));
    }
    const { blob, nome } = saiu;
    guardaNoAparelho(blob, nome || 'dados-da-clinica.zip');
    avisos.mostra(`Pronto: ${tamanho(blob.size)} baixados. Guarde em lugar seguro.${p?.fechadas.length ? ' Peça a senha do prontuário a quem atende.' : ''}`);
    fecha();
  }
</script>

<Pop capa="traz" titulo="Baixar todos os dados?" sub="O arquivo tem nome, telefone e dinheiro de todo mundo. Quem tiver o arquivo lê." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if fechado}<p class={['diz surge', { grave: fechado.grave }]} role="status"><b>{fechado.titulo}.</b> {fechado.texto}</p>{/if}
      {#if p?.arquivos}<label class="leva"><input type="checkbox" bind:checked={arquivos} /><span><b>Levar também os arquivos</b><small>{dizArquivos(p)}. Pode demorar: deixe esta tela aberta.</small></span></label>{/if}
      <p class="apoio">O download fica no histórico com o seu nome.</p>
      {#if cheio}<p class="diz grave surge" role="status"><b>O PIN está certo.</b> {cheio}</p>{/if}
      <Pin acao={cheio ? 'Tentar de novo' : 'Baixar agora'} foco onassina={(pin) => baixa(pin, fecha)} />
    </div>
  {/snippet}
</Pop>

<style>
  b {
    font-weight: 600;
  }
  .diz {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .grave {
    background: var(--atencao-suave);
  }
  .leva {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo);
    padding: 10px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    cursor: pointer;
  }
  .leva input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
