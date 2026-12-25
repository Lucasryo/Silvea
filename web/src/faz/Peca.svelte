<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { linhaDe } from '../atendimento/linha';
  import { sessao } from '../nucleo/sessao.svelte';
  import { costuma, esquece, exemplos } from './moldes';
  import { contexto, quemAberto, type Aberto } from './mundo';

  /** O que dá para pedir daqui, com gente de verdade da agenda, e o que esta pessoa sempre pede. */
  const { tela, onescolhe }: { tela: string; onescolhe: (frase: string, faltaNome: boolean) => void } = $props();
  const eu = sessao.eu!.usuario;
  let meus = $state.raw(costuma(eu.id));
  const outro = agenda.doDia(sessao.hoje).find((c) => ['chegou', 'confirmado', 'marcado'].includes(c.situacao) && (!eu.profissional_id || c.profissional_id === eu.profissional_id));
  let aberto = $state.raw<Aberto | null>(null);
  /** Só oferece repetir a receita de quem tem uma: exemplo que não anda ensina errado. */
  let repete = $state(false);
  void quemAberto().then(async (x) => {
    aberto = x;
    const id = x?.id ?? outro?.paciente.id;
    if (id && sessao.pode('Prescrever') && sessao.sistema.receita) repete = (await linhaDe(id).catch(() => [])).some((i) => i.tipo === 'receita' && i.situacao === 'assinada');
  });
  const vez = Math.floor(Date.now() / 20_000);
  const v = $derived(exemplos(contexto(), tela, aberto?.nome ?? null, outro?.paciente.nome ?? null, vez, repete));
</script>

{#if meus.length}
  <div class="peca" role="group" aria-labelledby="denovo"><p class="miudo" id="denovo">Você pede sempre{aberto ? `, para ${aberto.nome}` : ''}</p>
    <div>{#each meus as x, i (x.frase)}<button class="bt sobe" style:--i={i} onclick={() => onescolhe(x.frase, x.quem && !aberto)}>{x.frase}</button>{/each}<button class="bt solto" onclick={() => { esquece(eu.id); meus = []; }}>Esquecer</button></div></div>
{/if}
{#if v.length}
  <div class="peca" role="group" aria-labelledby="peca"><p class="miudo" id="peca">Peça assim</p>
    <div>{#each v as x, i (x)}<button class="sobe frase" style:--i={i} onclick={() => onescolhe(x, false)}>{x}</button>{/each}</div></div>
{/if}

<style>
  .peca {
    padding: 12px 0 2px;
  }
  .peca > div {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-top: 6px;
  }
  .frase {
    min-height: var(--alvo);
    padding: 5px 13px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px 14px 14px;
    background: var(--papel);
    text-align: left;
  }
  .frase:hover {
    border-color: var(--cor-funda);
    background: var(--suave);
  }
  /* No celular, as pessoas de agora continuam à vista: das perguntas prontas ficam duas. */
  @media (max-width: 760px) {
    :global(.peca ~ .exemplos button:nth-child(n + 3)) {
      display: none;
    }
  }
</style>
