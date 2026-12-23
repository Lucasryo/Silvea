<script lang="ts">
  import { tick } from 'svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Segmento from '../pecas/Segmento.svelte';
  import { FUSO } from './dados';
  import { SITUACOES_CHAMADO, type Chamado, type SituacaoChamado } from './empresa';
  import type { Eu } from './papel';
  import { posso } from './posso.svelte';

  /** A conversa de um chamado. A nota da equipe tem fundo riscado e diz que a clínica não vê, para ninguém escrever no lugar errado. */
  type Mexe = { situacao?: SituacaoChamado; dono?: Id | null };
  interface Props { c: Chamado; eu: Eu; onvolta: () => void; onmuda: (m: Mexe, disse: string, volta?: Mexe) => Promise<void>; onmanda: (texto: string, interna: boolean) => Promise<boolean> }
  const { c, eu, onvolta, onmuda, onmanda }: Props = $props();
  let texto = $state('');
  let como = $state<'resposta' | 'nota'>('resposta');
  let indo = $state(false);
  let campo = $state<HTMLTextAreaElement>();
  let fim: HTMLElement;
  const manda = $derived(posso('clientes', 'operacao'));
  const hoje = $derived(partes(Date.now(), FUSO).dia);
  export function escreve(nota: boolean): void {
    como = nota ? 'nota' : 'resposta';
    void tick().then(() => campo?.focus());
  }
  const quando = (t: string): string => `${alta(diaFalado(partes(t, FUSO).dia, hoje))}, ${horaDe(t, FUSO)}`;
  $effect(() => {
    void c.mensagens?.length;
    void tick().then(() => fim?.scrollIntoView({ block: 'nearest' }));
  });
  async function envia(e?: SubmitEvent): Promise<void> {
    e?.preventDefault();
    if (indo || !texto.trim()) return;
    indo = true;
    if (await onmanda(texto.trim(), como === 'nota')) {
      texto = '';
      como = 'resposta';
    }
    indo = false;
  }
</script>

<section class="conversa" aria-label="Chamado {c.n}">
  <header><button class="bt solto volta" onclick={onvolta}>Voltar à fila</button><div class="cresce"><h2>{c.assunto}</h2><p class="apoio">Número {c.n}, {SITUACOES_CHAMADO[c.situacao].toLowerCase()}{c.dono ? `. Com ${c.dono.id === eu.id ? 'você' : c.dono.nome}` : '. Sem ninguém cuidando'}</p></div>
    {#if manda}<div class="linha">{#if c.dono?.id !== eu.id && c.situacao !== 'resolvido'}<button class="bt" onclick={() => onmuda({ dono: eu.id }, 'O chamado está com você.', { dono: c.dono?.id ?? null })}>Pegar para mim</button>{/if}<button class="bt" onclick={() => onmuda({ situacao: c.situacao === 'resolvido' ? 'andando' : 'resolvido' }, c.situacao === 'resolvido' ? 'Aberto de novo.' : 'Resolvido.', { situacao: c.situacao })}>{c.situacao === 'resolvido' ? 'Abrir de novo' : 'Resolver'}</button></div>{/if}
  </header>
  <div class="rolo"><ol>{#each c.mensagens ?? [] as m, i (i)}<li class={m.de}><span class="quem"><b>{m.quem}</b> <time>{quando(m.quando)}</time>{#if m.de === 'nota'}<em>A clínica não vê</em>{/if}</span><p>{m.texto}</p></li>{/each}</ol>{#if c.nota}<p class="nota-final">{primeiro(c.quem)} deu nota {c.nota} de 5.</p>{/if}<i bind:this={fim}></i></div>
  {#if manda}<form class={{ nota: como === 'nota' }} onsubmit={envia}>
    <textarea bind:this={campo} bind:value={texto} rows="3" maxlength="4000" aria-label={como === 'nota' ? 'Nota só para a equipe' : `Resposta para ${c.quem}`} placeholder={como === 'nota' ? 'Só a equipe Silvea lê isto' : `Responder para ${primeiro(c.quem)}`} onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void envia(); if (e.key === 'Escape') campo?.blur(); }}></textarea>
    <div class="linha"><Segmento nome="Quem lê" opcoes={[{ v: 'resposta', t: 'A clínica lê' }, { v: 'nota', t: 'Só a equipe' }]} valor={como} onmuda={(x) => (como = x)} /><span class="cresce"></span><kbd>Ctrl Enter</kbd><button class="bt tinta" disabled={indo || !texto.trim()}>{como === 'nota' ? 'Anotar' : 'Responder'}</button></div>
  </form>{/if}
</section>

<style>
  .conversa {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 22px;
    border-bottom: 1px solid var(--linha);
  }
  h2 {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.3;
  }
  .volta {
    display: none;
  }
  .rolo {
    flex: 1;
    overflow-y: auto;
    padding: 20px 22px;
    overscroll-behavior: contain;
  }
  ol {
    display: grid;
    gap: 18px;
  }
  li {
    max-width: 66ch;
  }
  li p {
    margin-top: 3px;
    padding: 11px 14px;
    border-radius: var(--r-g);
    background: var(--bandeja);
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .silvea,
  li.nota {
    justify-self: end;
    min-width: 40%;
  }
  .silvea p {
    border: 1px solid var(--linha-forte);
    background: #fff;
  }
  li.nota p {
    border: 1px dashed var(--linha-forte);
    background: repeating-linear-gradient(135deg, var(--nevoa) 0 6px, #fff 6px 12px);
  }
  .quem {
    display: flex;
    gap: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quem b {
    color: var(--tinta);
    font-weight: 600;
  }
  em {
    font-style: normal;
    font-weight: 600;
  }
  .nota-final {
    margin-top: 18px;
    color: var(--tinta-2);
  }
  form {
    margin: 0 22px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  form:focus-within {
    border-color: var(--tinta-2);
  }
  form.nota {
    border-style: dashed;
    background: var(--nevoa);
  }
  textarea {
    display: block;
    width: 100%;
    padding: 12px 14px 4px;
    border: 0;
    outline: 0;
    background: none;
    line-height: 1.5;
    resize: none;
  }
  form .linha {
    padding: 8px;
  }
  kbd {
    font: inherit;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  @media (max-width: 1180px) {
    .conversa {
      grid-area: 2 / 2;
    }
  }
  @media (max-width: 760px) {
    .volta {
      display: inline-flex;
      margin: -6px 0 0 -10px;
    }
    header {
      flex-wrap: wrap;
      padding-inline: 16px;
    }
    header .cresce {
      flex-basis: 100%;
      order: 3;
    }
    header > .linha {
      margin-left: auto;
    }
    .rolo {
      padding-inline: 16px;
    }
    form {
      margin-inline: 12px;
    }
    kbd {
      display: none;
    }
  }
</style>
