<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { CORES } from '../pecas/capas/capas';
  import luz from '../pecas/capas/luz.avif';
  import mar from '../pecas/capas/mar.avif';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { comeco, type Marco } from './chegada.svelte';
  import { CHAVE } from './nova';
  import { vez } from './vez';

  /** Um cartão só, nos primeiros dias: a próxima coisa que vale a pena. Sai sozinho quando ela acontece, e dispensado não volta. */
  const { onabre }: { onabre: (q: 'pin' | 'fecha', de: Origem) => void } = $props();
  const u = $derived(sessao.eu!.usuario);
  const v = $derived(comeco.v && vez(comeco.v, {
    gerencia: sessao.pode('ConfigurarModulos') && sessao.pode('GerenciarUsuarios'),
    balcao: sessao.pode('EditarAgenda'), assina: Boolean(u.profissional_id) && sessao.pode('EditarProntuario'),
    recebe: sessao.pode('EditarAgenda') && (sessao.pode('ReceberNoBalcao') || sessao.pode('VerFinanceiro')),
    semPin: u.tem_pin === false, semRegistro: u.tem_conselho === false, tem: (m) => sessao.tem(m), receita: pal.receita,
  }));
  let registra = $state(false);
  const TITULO: Record<number, string> = { 7: 'Uma semana de Silvea', 14: 'Duas semanas de Silvea', 30: 'Um mês de Silvea' };
  const numeros = (m: Marco): { n: string; t: string }[] => [
    { n: String(m.horarios), t: m.horarios === 1 ? 'horário marcado' : 'horários marcados' },
    { n: String(m.consultas), t: m.consultas === 1 ? `${pal.ato} encerrada` : `${pal.ato === 'sessão' ? 'sessões' : 'consultas'} encerradas` },
    { n: String(m.papeis), t: m.papeis === 1 ? 'papel entregue' : 'papéis entregues' },
    ...(m.recebido ? [{ n: reais(m.recebido).replace(/,\d\d$/, ''), t: 'recebidos' }] : []),
  ].filter((x) => x.n !== '0');
  onMount(() => {
    // Na primeira vez que a gerência abre Hoje neste aparelho, o primeiro dia vem sozinho.
    const vista = `${CHAVE}.${sessao.clinica!.id}`;
    if (v?.id === 'comecar' && comeco.v!.dia! < 2 && !noAparelho.le(vista)) {
      noAparelho.poe(vista, '1');
      rota.vai('/comecar', true);
    }
  });
  function faz(e: MouseEvent): void {
    const f = v!.faz;
    if ('vai' in f) return rota.vai(f.vai);
    if (f.abre === 'registro') return void (registra = true);
    // Abriu o fim do dia uma vez, já sabe onde ele mora.
    if (f.abre === 'fecha') comeco.vi('caixa');
    onabre(f.abre, origemDe(e));
  }
</script>

{#if v && !sessao.clinica?.suspensa}
  {#key v.id}
    <article class={['vez sobe', { marco: v.marco }]} aria-label={v.marco ? TITULO[v.marco.dia] : v.t}>
      <img src={v.marco ? mar : luz} alt="" style:background-color={v.marco ? CORES.mar : CORES.luz} />
      <div class="dentro">
        {#if v.marco}
          <h2>{TITULO[v.marco.dia]}</h2>
          <dl>{#each numeros(v.marco) as x, i (x.t)}<div class="sobe" style:--i={i}><dd>{x.n}</dd><dt>{x.t}</dt></div>{/each}</dl>
          <p><small>Só você vê estes números.</small> {v.d}</p>
        {:else}<h2>{v.t}</h2><p>{v.d}</p>{/if}
        {#if registra && v.id === 'registro'}{#await import('../cadastro/MeuRegistro.svelte') then { default: MeuRegistro }}<div class="registra"><MeuRegistro foco /></div>{/await}
        {:else}
          <div class="gestos">
            {#if v.botao}<button class="bt tinta" onclick={faz}>{v.botao}</button>{/if}
            {#if !v.fica}<button class="bt solto" onclick={() => { const i = v.ideia; comeco.vi(v.id); if (i) comeco.vi(i); }}>{v.botao ? 'Agora não' : 'Entendi'}</button>{/if}
            <button class="bt solto fala" onclick={(e) => ajuda.abre({ assunto: 'Primeiros dias', texto: `Em Hoje aparece "${v.t || TITULO[v.marco!.dia]}" e `, de: origemDe(e) })}>Falar com a Silvea</button>
          </div>
        {/if}
      </div>
    </article>
  {/key}
{/if}

<style>
  .vez {
    display: grid;
    grid-template-columns: 168px minmax(0, 1fr);
    margin-bottom: 18px;
    border: 1px solid var(--linha);
    border-radius: 18px;
    background: var(--papel);
    box-shadow: var(--sombra-p);
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    min-height: 130px;
    object-fit: cover;
  }
  .dentro {
    display: grid;
    gap: 6px;
    padding: 18px 20px 16px;
    align-content: center;
  }
  h2 {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.3;
  }
  p {
    max-width: 62ch;
    color: var(--tinta-2);
    line-height: 1.5;
  }
  p small {
    font-size: inherit;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 30px;
    margin: 6px 0 4px;
  }
  dl div {
    display: flex;
    flex-direction: column;
  }
  dd {
    margin: 0;
    font-size: 27px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .gestos {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }
  .fala {
    margin-left: auto;
  }
  .registra {
    margin-top: 8px;
  }
  @media (max-width: 760px) {
    .vez {
      grid-template-columns: minmax(0, 1fr);
    }
    img {
      height: 84px;
      min-height: 0;
    }
    .dentro {
      padding: 14px 16px 12px;
    }
    dl {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .fala {
      margin-left: 0;
    }
  }
</style>
