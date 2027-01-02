<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import { ErroApi, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';
  import { LUGAR_DA_SAIDA, perguntaDaConta, type MudaConta, type Troca } from './mudaConta';

  /** O atendimento já aconteceu: antes de trocar, a pessoa lê o que muda na conta, o que fica e o que dá para fazer com isso. */
  interface Props { c: Compromisso; m: Troca; diz: string; onvolta: () => void; onfeito: () => void }
  const { c, m, diz, onvolta, onfeito }: Props = $props();
  let guia = $state<'refaz' | 'fica' | null>(null);
  let perguntou = $state(false);
  let v = $state.raw<MudaConta | null>(null);
  let erro = $state('');
  /** A Silvea disse não: perguntar outra vez daria a mesma resposta. */
  let recusa = $state(false);
  let indo = $state(false);
  let feito = $state(false);
  let vez = 0;
  async function pergunta(): Promise<void> {
    const esta = ++vez;
    erro = '';
    try {
      const r = await le<MudaConta>(`/agenda/compromissos/${c.id}/conta?${perguntaDaConta(m, guia)}`);
      if (esta !== vez) return;
      if (r.escolhe_guia) perguntou = true;
      // Nada na conta depende disto: troca direto, como antes.
      if (!r.muda.length && !r.fica.length && !r.escolhe_guia) return void (await troca());
      v = r;
    } catch (e) {
      if (esta !== vez) return;
      recusa = e instanceof ErroApi && e.status === 409;
      erro = recado(e);
    }
  }
  async function troca(): Promise<void> {
    if (indo) return;
    indo = true;
    const ok = await agenda.ajusta(c.id, m, diz, { conferido: true, ...(guia && { guia }) });
    indo = false;
    if (!ok) onvolta();
    else if (v?.saidas.some((s) => vai(s.id))) feito = true;
    else onfeito();
  }
  const vai = (id: string): (typeof LUGAR_DA_SAIDA)[string] | undefined => {
    const l = LUGAR_DA_SAIDA[id];
    return l && l.pede.some((p) => sessao.pode(p)) ? l : undefined;
  };
  // svelte-ignore state_referenced_locally
  void pergunta();
</script>

<div class="pilha sobe" aria-live="polite">
  {#if erro}
    <p class="erro" role="alert">{erro}</p>
    <div class="linha"><button type="button" class="bt cresce" onclick={onvolta}>Voltar</button>{#if !recusa}<button type="button" class="bt tinta cresce" onclick={pergunta}>Tentar de novo</button>{/if}</div>
  {:else if !v}<p class="apoio">Conferindo a conta deste atendimento.</p>
  {:else if feito}
    <p><b>Trocado.</b> Falta uma coisa:</p>
    {#each v.saidas as s (s.diz)}{const l = $derived(vai(s.id))}
      <p class="apoio">{s.diz}</p>
      {#if l}<button type="button" class="bt todo" onclick={() => rota.vai(l.href)}>{l.t}</button>{/if}
    {/each}
    <button type="button" class="bt tinta todo" data-foco onclick={onfeito}>Pronto</button>
  {:else}
    <p><b>Este atendimento já aconteceu.</b> Confira antes de trocar.</p>
    {#if perguntou}
      <Chips nome="O que fazer com a guia" opcoes={[{ v: 'refaz', t: 'Fazer outra guia' }, { v: 'fica', t: 'Deixar a que foi' }]} valor={guia} onmuda={(x) => { guia = x; void pergunta(); }} />
    {/if}
    {#if v.muda.length}<section><h3>Muda</h3><ul>{#each v.muda as t (t)}<li>{t}</li>{/each}</ul></section>{/if}
    {#if v.fica.length}<section class="fica"><h3>Fica como está</h3><ul>{#each v.fica as t (t)}<li>{t}</li>{/each}</ul></section>{/if}
    {#if v.saidas.length}<section><h3>Depois</h3><ul>{#each v.saidas as s (s.diz)}<li>{s.diz}</li>{/each}</ul></section>{/if}
    <div class="linha"><button type="button" class="bt cresce" onclick={onvolta}>Não trocar</button><button type="button" class="bt tinta cresce" data-foco disabled={indo || v.escolhe_guia} onclick={troca}>{indo ? 'Trocando' : 'Trocar'}</button></div>
  {/if}
</div>

<style>
  section {
    display: grid;
    gap: 4px;
  }
  h3 {
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 550;
  }
  ul {
    display: grid;
    gap: 6px;
    font-size: 13.5px;
    line-height: 1.45;
  }
  .fica {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--suave);
  }
</style>
