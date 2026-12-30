<script lang="ts">
  import { onMount } from 'svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import type { Conta } from './assinatura';
  import Assinatura from './Assinatura.svelte';
  import { folgaDe, LIMITES, parte, quanto, resta, so, type Limite } from './limites';

  /** A assinatura no alto, quando a Silvea já cobra por aqui, e embaixo o que o plano dá e quanto já foi usado. Nada daqui para o atendimento. */
  const f = new Fonte<{ plano: { id: string; nome: string } | null; limites: (Limite & { texto?: string })[] }>(() => '/plano');
  const a = new Fonte<Conta>(() => '/assinatura');
  /** As duas respostas entram juntas: a tela não pula quando a segunda chega. */
  let veio = $state(false);
  onMount(() => void Promise.all([f.olha(), a.olha()]).then(() => (veio = true)));
  const conta = $derived(a.v?.ligada ? a.v : null);
  let mudar = $state<{ gente: boolean; de?: Origem } | null>(null);
  /** Mudou o plano ou quantos cabem: os limites de baixo são outros. */
  function chegou(n: Conta): void {
    const era = a.v;
    a.v = n;
    if (era?.plano?.id !== n.plano?.id || era?.a_mais?.tem !== n.a_mais?.tem || era?.troca?.em !== n.troca?.em) void f.olha();
  }
  const PESO = { cheio: 0, perto: 1, cabe: 2, livre: 3 } as const;
  const com = $derived((f.v?.limites ?? []).filter((l) => l.teto !== null).sort((a, b) => PESO[folgaDe(a)] - PESO[folgaDe(b)] || parte(b.usado, b.teto) - parte(a.usado, a.teto)));
  /** Sem limite naquilo que a clínica não tem seria promessa: quem não leva chaves não ouve falar de chamada de outro sistema. */
  const DE: Partial<Record<Limite['id'], string[]>> = { mensagens_mes: ['rotinas', 'campanhas'], chamadas_dia: ['api'], avisos: ['api'], ia_mes: ['ia_conversa', 'ia_escrita', 'ia_numeros', 'consulta_falada'] };
  const livres = $derived((f.v?.limites ?? []).filter((l) => l.teto === null && (DE[l.id]?.some((m) => sessao.tem(m)) ?? true)));
  const apertado = $derived(com.filter((l) => folgaDe(l) !== 'cabe'));
  const nome = (l: Limite): string => LIMITES[l.id]?.t ?? l.nome;
  function renova(l: Limite): string {
    if (!l.renova_em) return '';
    const dia = l.renova_em.length > 10 ? partes(l.renova_em, sessao.fuso).dia : l.renova_em;
    return `Recomeça ${diaFalado(dia, sessao.hoje)}.`;
  }
</script>

<div class="pagina">
  {#if veio}
    {#if conta}<Assinatura c={conta} bind:mudar onmudou={chegou} />{:else if a.erro}<Espera f={a} />{/if}
  {/if}
  <Espera f={{ v: veio ? f.v : null, erro: f.erro, olha: f.olha }} n={5} />
  {#if veio && f.v}
    {#if conta}<h2 class="dado">O que o plano dá</h2>{/if}
    <p class={conta ? 'apoio' : 'frase'}>{conta ? '' : f.v.plano ? `Plano ${f.v.plano.nome}.` : 'Sem plano marcado.'} <span>{apertado.length ? `${apertado.length === 1 ? 'Um item está perto do limite, e vem' : `${apertado.length} itens estão perto do limite, e vêm`} primeiro.` : 'Cabe tudo com folga.'} Nenhum limite impede atender, ler, prescrever, assinar nem cobrar.</span></p>
    <ul>{#each com as l, i (l.id)}{const g = $derived(folgaDe(l))}<li class={['sobe', g]} style:--i={i}><div class="nome"><h2>{nome(l)}</h2><p>{resta(l)}.{renova(l) ? ` ${renova(l)}` : ''}</p></div><div class="conta"><div class="barra" role="img" aria-label="{quanto(l.id, l.usado)} de {so(l.id, l.teto!)}"><i style:--p={parte(l.usado, l.teto)}></i></div><p><b>{so(l.id, l.usado)}</b> de {quanto(l.id, l.teto!)}</p></div>{#if g !== 'cabe'}<div class="passou linha quebra"><p class="cresce">{LIMITES[l.id]?.passou ?? ''}</p>{#if l.id === 'pessoas' && conta?.muda}<button class="bt" onclick={(e) => (mudar = { gente: true, de: origemDe(e) })}>Aumentar o plano</button>{/if}</div>{/if}</li>{/each}</ul>
    {#if livres.length}<p class="livres"><b>Sem limite:</b> {lista(livres.map((l) => nome(l).toLowerCase().replace(/\bia\b/, 'IA')))}.</p>{/if}
    <div class="linha quebra fala"><p class="cresce">{conta?.muda ? 'Precisa de mais espaço, ou ficou com dúvida?' : 'Precisa de mais espaço, ou de menos plano?'} Uma pessoa responde, e nada muda sem você concordar.</p><button class="bt" onclick={(e) => ajuda.abre({ assunto: 'Mudar o plano', de: origemDe(e) })}>Falar sobre o plano</button></div>
  {/if}
</div>

<style>
  .dado {
    margin-top: 6px;
  }
  .apoio {
    max-width: 62ch;
    margin: 4px 0 14px;
  }
  .frase {
    max-width: 62ch;
    margin-bottom: 22px;
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.35;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr);
    gap: 4px 28px;
    align-items: center;
    padding: 15px 0;
    border-top: 1px solid var(--linha);
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
  li p {
    color: var(--tinta-2);
  }
  .conta b {
    color: var(--tinta);
    font-weight: 600;
  }
  .barra {
    height: 8px;
    margin-bottom: 6px;
    border-radius: 4px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--cor);
    transform: translateX(calc((var(--p) - 1) * 100%));
    animation: enche 700ms var(--curva) backwards;
  }
  .cheio .barra i {
    background: var(--atencao);
  }
  .passou {
    grid-column: 1 / -1;
    padding: 9px 12px;
    border-radius: var(--r-p);
    background: var(--nevoa);
  }
  .passou .cresce {
    min-width: 200px;
  }
  .livres {
    padding: 15px 0;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  .livres b {
    color: var(--tinta);
    font-weight: 600;
  }
  .fala {
    margin-top: 8px;
    padding: 14px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  @keyframes enche {
    from {
      transform: translateX(-100%);
    }
  }
  @media (max-width: 760px) {
    li {
      grid-template-columns: 1fr;
      gap: 8px;
    }
    .fala .cresce {
      flex-basis: 100%;
    }
  }
</style>
