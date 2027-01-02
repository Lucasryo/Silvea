<script lang="ts">
  import { untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import Grupo from '../config/Grupo.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { CARGOS } from '../modulos/regra';
  import { sessao } from '../nucleo/sessao.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { primeiro, semAcento } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import { FEITO, semNinguem, type Atende, type Casa } from './passos';

  /** Duas listas: quem tem agenda e quem entra no sistema. Quase sempre a mesma pessoa está nas duas, e uma puxa a outra. */
  interface Props { casa: Casa; onatende: (a: Atende) => void; onpessoa: (p: PessoaDaEquipe) => void; /** Era só a secretária que faltava, e o acesso dela está entregue. */ onfim: () => void }
  const { casa, onatende, onpessoa, onfim }: Props = $props();
  let pop = $state.raw<{ q: 'pessoa'; de: Origem; dela: boolean } | { q: 'atende'; de: Origem; quem: PessoaDaEquipe | null; pronto?: { nome: string; registro: string } | null } | null>(null);
  let veio = $state.raw<PessoaDaEquipe | null>(null);
  /** O registro foi dito junto com o acesso, ou fica para ela: a pergunta da agenda já tem resposta. */
  let jaAtende = false;
  const atendem = $derived(casa.atendem.filter((a) => a.ativo));
  const dentro = $derived(casa.equipe.filter((p) => p.ativo));
  const livres = $derived(dentro.filter((p) => (p.cargo === 'Profissional' || p.cargo === 'Enfermagem') && !casa.atendem.some((a) => a.usuario?.id === p.id)));
  /** A dona que também atende é o caso mais comum. Quem já disse nome e registro no primeiro passo não digita de novo. */
  const eu = $derived(dentro.find((p) => p.id === sessao.eu?.usuario.id && p.cargo === 'Gerencia' && !casa.atendem.some((a) => a.usuario?.id === p.id)) ?? null);
  const tecnico = $derived({ nome: String(casa.dados?.responsavel_nome ?? '').trim(), registro: String(casa.dados?.responsavel_registro ?? '') });
  const partesDe = (n: string): string[] => semAcento(n).split(/\s+/).filter((x) => x && !x.endsWith('.'));
  const mesma = (a: string, b: string): boolean => { const [x, y] = [partesDe(a), partesDe(b)]; return x.length > 0 && x[0] === y[0] && x.at(-1) === y.at(-1); };
  const souEu = $derived(Boolean(eu && mesma(eu.nome, tecnico.nome)));
  const falta = $derived(tecnico.nome && !souEu && !casa.atendem.some((a) => mesma(a.nome, tecnico.nome)) ? tecnico : null);
  const so = $derived(semNinguem(casa));
  /** Médico com secretária: o passo é ela, e o cargo já vem escolhido. */
  const dela = $derived(casa.respostas?.com === 'secretaria' && so);
  // Voltou de aumentar o plano: o cadastro que ficou no meio abre de novo.
  $effect(() => {
    if (rota.parametros.has('nova')) untrack(() => { rota.colhe('nova'); pop = { q: 'pessoa', de: origemDe(null), dela }; });
  });
  const cargo = (c: string): string => CARGOS.find((x) => x.v === c)?.t ?? c;
</script>

{#snippet dar()}<button class={['bt', { tinta: !FEITO.equipe(casa) && atendem.length }]} onclick={(e) => (pop = { q: 'pessoa', de: origemDe(e), dela })}>{dela ? 'Dar acesso a ela' : 'Dar acesso'}</button>{/snippet}
<div class={['pilha', { dela: dela && atendem.length }]}>
  <Grupo titulo={pal.sozinho ? 'Você' : 'Quem atende'} sub={pal.sozinho ? 'O registro vai em tudo o que você assina' : 'Uma coluna na agenda para cada um'}>
    {#snippet acao()}{#if !pal.sozinho}<button class="bt" onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: livres[0] ?? null })}>Pôr na agenda</button>{/if}{/snippet}
    {#each atendem as a, i (a.id)}<div class="gente surge"><i style:background="var(--pasta-{(i % 8) + 1})"></i><span class="cresce"><b>{a.nome}</b><small>{a.conselho ?? 'Sem registro no conselho ainda'}</small></span>{#if !a.usuario}<small>Não entra no sistema</small>{/if}</div>
    {:else}<p class="nada">{pal.sozinho ? 'Falta o registro. Com ele você marca, atende e escreve o prontuário.' : 'Ninguém ainda. Sem isto a agenda não tem onde marcar.'}</p>{/each}
    {#if eu || (falta && !pal.sozinho)}<div class="atalho surge">
      {#if eu}<button class={['bt', { tinta: !atendem.length }]} onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: eu, pronto: souEu ? tecnico : null })}>{pal.sozinho ? 'Pôr o meu registro' : 'Eu também atendo'}</button>{/if}
      {#if falta && !pal.sozinho}<button class={['bt', { tinta: !eu && !atendem.length }]} onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: null, pronto: falta })}>Pôr {primeiro(falta.nome)} na agenda</button>{/if}
    </div>{/if}
  </Grupo>
  {#if !pal.sozinho}<Grupo titulo="Quem entra no sistema" sub="Cada um com a própria senha">
    {#snippet acao()}{#if !so}{@render dar()}{/if}{/snippet}
    {#each dentro as p (p.id)}<div class="gente surge"><Rosto nome={p.nome} t={30} /><span class="cresce"><b>{p.nome}{p.id === sessao.eu?.usuario.id ? ', você' : ''}</b><small>{p.falta_registro && livres.includes(p) ? 'Falta o registro. Ela preenche ao entrar, ou você põe agora' : cargo(p.cargo)}</small></span>{#if livres.includes(p)}<button class="bt solto" onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: p })}>Pôr na agenda</button>{/if}</div>{/each}
    {#if so}<div class="gente chama surge"><span class="cresce"><b>{dela ? 'A sua secretária' : 'Quem mais trabalha aqui?'}</b><small>{dela ? 'Ela marca, recebe e manda recado. Prontuário, ela não abre.' : 'Recepção, financeiro ou quem atende. Cada pessoa vê só o que é dela.'}</small></span>{@render dar()}</div>{/if}
  </Grupo>{/if}
</div>

{#if pop?.q === 'atende'}{#await import('../cadastro/PopAtende.svelte') then { default: PopAtende }}<PopAtende livres={pop.quem?.cargo === 'Gerencia' ? [] : livres} comeca={pop.quem} pronto={pop.pronto ?? null} de={pop.de} onfecha={() => (pop = null)} onpronto={onatende} />{/await}
{:else if pop}
  {const de = $derived(pop.de)}
  <!-- Deu acesso a quem atende: a próxima pergunta é a agenda dessa pessoa. -->
  {#await import('../acesso/PopPessoa.svelte') then { default: PopPessoa }}<PopPessoa {de} comeca={pop.dela ? 'Recepcao' : null} onpronto={(p, a, depois) => { veio = p; jaAtende = Boolean(a) || Boolean(depois); onpessoa(p); if (a) onatende(a); }} onfecha={() => { const p = veio, so = pop?.q === 'pessoa' && pop.dela; veio = null; pop = p && !jaAtende && (p.cargo === 'Profissional' || p.cargo === 'Enfermagem') ? { q: 'atende', de, quem: p } : null; jaAtende = false; if (p && !pop && so && FEITO.equipe(casa)) onfim(); }} />{/await}
{/if}

<style>
  /* Quem falta vem primeiro: a agenda de quem atende já nasceu com a clínica. */
  .dela {
    display: flex;
    flex-direction: column-reverse;
  }
  .atalho {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 4px 14px 14px;
  }
  .gente {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 54px;
    padding: 8px 14px;
  }
  .gente + .gente {
    border-top: 1px solid var(--linha);
  }
  .chama {
    flex-wrap: wrap;
    padding-block: 12px;
  }
  .chama .cresce {
    min-width: 200px;
  }
  i {
    width: 4px;
    height: 30px;
    flex: none;
    border-radius: 2px;
  }
  b,
  .cresce small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nada {
    padding: 16px 14px;
    color: var(--tinta-2);
  }
</style>
