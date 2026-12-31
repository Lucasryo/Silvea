<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { dizPrazo } from '../nucleo/texto';
  import { origemDe } from '../pecas/lugar';
  import { recadoDe, type Conta } from './assinatura';

  /** O recado do teste e o do pagamento, no alto das telas. Só chega aqui quem cuida do sistema: ninguém mais lê sobre o dinheiro da Silvea. */
  const VISTO = 'silvea.pagamento-visto';
  const eu = $derived(sessao.eu!);
  const r = $derived(recadoDe(eu.assinatura, sessao.fuso));
  let visto = $state(noAparelho.le(VISTO));
  /** Só no fim do teste vale perguntar se já dá para assinar. Enquanto não se sabe, o caminho é falar com alguém. */
  let ligada = $state(false);
  onMount(() => {
    if (eu.teste?.perto && !eu.teste.avisada) void le<Conta>('/assinatura').then((c) => (ligada = c.ligada), () => {});
  });
  function some(): void {
    visto = sessao.hoje;
    noAparelho.poe(VISTO, sessao.hoje);
  }
  /** Quem cuida do sistema viu que o teste está no fim. Sem isso, ninguém da Silvea pode deixar a clínica só para leitura. */
  async function viuPrazo(): Promise<void> {
    try {
      await pede('POST', '/teste/visto');
      if (sessao.eu?.teste) sessao.eu = { ...sessao.eu, teste: { ...sessao.eu.teste, avisada: true } };
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#if r}
  {#if !(r.some && visto === sessao.hoje)}<p class="recado sem-papel surge" role="status"><span class="cresce"><b>{r.forte}</b> {r.texto}</span><button class="bt solto" onclick={() => rota.vai('/meu-plano')}>{r.botao}</button>{#if r.some}<button class="bt solto" onclick={some}>Entendi</button>{/if}</p>{/if}
{:else if eu.teste?.perto && !eu.teste.avisada}
  <p class="recado sem-papel surge" role="status"><span class="cresce"><b>O teste {dizPrazo(eu.teste.dias)}.</b> Nada se apaga e nada é cobrado sozinho. {ligada ? '' : 'Quer seguir, ou levar os seus dados? Fale com a Silvea.'}</span>{#if ligada}<button class="bt solto" onclick={() => rota.vai('/meu-plano')}>Assinar</button>{:else}<button class="bt solto" onclick={(e) => ajuda.abre({ assunto: 'O fim do teste', de: origemDe(e) })}>Falar</button>{/if}<button class="bt solto" onclick={viuPrazo}>Entendi</button></p>
{/if}

<style>
  .recado {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 24px;
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  @media (max-width: 900px) {
    .recado {
      flex-wrap: wrap;
      gap: 0 10px;
      padding: 6px 8px 6px 16px;
    }
    .cresce {
      min-width: 170px;
    }
  }
</style>
