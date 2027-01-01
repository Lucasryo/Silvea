<script lang="ts">
  import { tick } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import Pop from '../pecas/Pop.svelte';

  /**
   * Tela de configurar com mudança por guardar: sair por aba, menu, busca ou Voltar pergunta antes. Fechar a janela do
   * navegador também, com a pergunta dele. `guarda` diz se ficou guardado; se não ficou, ninguém sai.
   */
  interface Props { sujo: boolean; guarda: () => Promise<boolean>; oque: string }
  const { sujo, guarda, oque }: Props = $props();
  let segue = $state.raw<(() => void) | null>(null);
  let indo = $state(false);
  $effect(() => {
    if (!sujo) return;
    const solta = rota.segura((vai) => (segue = vai));
    const fecha = (e: BeforeUnloadEvent): void => e.preventDefault();
    addEventListener('beforeunload', fecha);
    return () => {
      solta();
      removeEventListener('beforeunload', fecha);
    };
  });
  async function sai(antes: boolean): Promise<void> {
    if (indo) return;
    indo = true;
    const vai = segue, pode = !antes || (await guarda());
    indo = false;
    segue = null;
    // A janela sai da página antes de a tela trocar: com ela aberta, Voltar só a fecharia.
    await tick();
    if (pode) vai?.();
  }
</script>

{#if segue}
  <Pop capa="regra" titulo="Guardar antes de sair?" sub="Você mudou {oque} e ainda não guardou." tipo="centro" largura={400} onfecha={() => (segue = null)}>
    <div class="pilha">
      <button class="bt tinta todo" data-foco disabled={indo} onclick={() => sai(true)}>{#if indo}<span class="girando"></span>{/if}Guardar e sair</button>
      <div class="linha"><button class="bt cresce" disabled={indo} onclick={() => sai(false)}>Sair sem guardar</button><button class="bt solto cresce" disabled={indo} onclick={() => (segue = null)}>Ficar aqui</button></div>
    </div>
  </Pop>
{/if}
