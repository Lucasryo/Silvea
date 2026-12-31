<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** Os termos mudaram desde o último aceite. Uma linha no alto, só para quem cuida do sistema, que não impede nada. */
  interface Novos { versao: Dia; novos: boolean; mudou: string[]; partes: [string, string][] }
  /** O dia em que vale perguntar de novo. Em dia, amanhã; deixou para depois, na semana que vem. */
  const ATE = 'silvea.termos';
  let t = $state.raw<Novos | null>(null);
  let de = $state.raw<Origem | null>(null);
  let tudo = $state(false), indo = $state(false), erro = $state('');
  const chave = `${ATE}.${sessao.eu!.usuario.id}`;
  const espera = (dias: number): void => noAparelho.poe(chave, somaDias(sessao.hoje, dias));
  onMount(() => {
    if ((noAparelho.le(chave) ?? '') > sessao.hoje) return;
    void pergunta();
  });
  const pergunta = (): Promise<void> => le<Novos>('/termos').then((x) => (x.novos ? void (t = x) : espera(1)), () => {});
  function depois(): void {
    espera(7);
    t = null;
  }
  async function aceita(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', '/termos/aceitar', { versao: t!.versao });
      espera(1);
      fecha();
      t = null;
      avisos.mostra('Anotado. O aceite fica no histórico da clínica.');
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'termos_mudaram')) await pergunta();
    }
    indo = false;
  }
</script>

{#if t}{const x = $derived(t)}
  <p class="recado sem-papel surge" role="status"><span class="cresce"><b>Os termos de uso mudaram.</b> {x.mudou.length ? 'Veja em um minuto o que ficou diferente.' : ''}</span><button class="bt solto" onclick={(e) => { tudo = false; de = origemDe(e); }}>Ver o que mudou</button><button class="bt solto" onclick={depois}>Depois</button></p>
  {#if de}
    {#snippet pe(fecha: () => void)}<button class="bt" onclick={fecha}>Agora não</button><button class="bt tinta cresce" data-foco disabled={indo} onclick={() => aceita(fecha)}>Aceitar em nome da clínica</button>{/snippet}
    <Pop capa="papel" titulo="O que mudou nos termos" sub="Versão de {diaCheio(x.versao)}" tipo="centro" largura={560} {de} onfecha={() => (de = null)} {pe}>
      <div class="pilha">
        <ul>{#each x.mudou as m (m)}<li>{m}</li>{/each}</ul>
        <button class="bt link" aria-expanded={tudo} onclick={() => (tudo = !tudo)}>{tudo ? 'Esconder o texto inteiro' : 'Ler o texto inteiro'}</button>
        {#if tudo}{#each x.partes as [titulo, texto] (titulo)}<section class="surge"><h3>{titulo}</h3><p>{texto}</p></section>{/each}{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </div>
    </Pop>
  {/if}
{/if}

<style>
  .recado {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 24px;
    background: var(--suave);
  }
  .recado b {
    font-weight: 600;
  }
  ul {
    display: grid;
    gap: 10px;
    padding-left: 18px;
    list-style: disc;
  }
  .link {
    justify-self: start;
    padding-inline: 0;
  }
  section p {
    white-space: pre-line;
    color: var(--tinta-2);
  }
  h3 {
    margin-bottom: 4px;
    font-size: 15px;
  }
  @media (max-width: 900px) {
    .recado {
      flex-wrap: wrap;
      gap: 0 10px;
      padding: 6px 8px 6px 16px;
    }
    .recado .cresce {
      min-width: 170px;
    }
  }
  @media (max-width: 560px) {
    .recado .cresce {
      flex-basis: 100%;
    }
    .recado .bt {
      margin-left: -14px;
    }
    .recado .bt + .bt {
      margin-left: 0;
    }
  }
</style>
