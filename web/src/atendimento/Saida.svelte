<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { ErroApi } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Atendimento, Id } from '../nucleo/tipos';
  import { lista } from '../nucleo/texto';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { cienciaDe, tituloDe } from '../receita/avisa';
  import { registraAlergia } from './alergia';
  import { assina as assinaTodos, papeisDaConsulta, type Papel } from './saida';

  /**
   * O que sai com a pessoa: receita, exame e atestado prontos entram no mesmo PIN que encerra, cada um com o que vai
   * escrito nele. Desmarcar deixa como rascunho. O que tem alergia, dado faltando ou CID só se assina na folha dele.
   */
  interface Props { a: Atendimento; /** Quantos vão assinar agora. */ quantos: number; /** Ainda não se sabe o que há para assinar. */ lendo: boolean; onabre: (p: Papel) => void; /** Guardou uma alergia daqui: a consulta lê de novo. */ onalergia: () => Promise<void> }
  let { a, quantos = $bindable(), lendo = $bindable(), onabre, onalergia }: Props = $props();
  let papeis = $state.raw<Papel[]>([]);
  let falhou = $state(false);
  const fora = new SvelteSet<Id>();
  const viu = new SvelteSet<string>();
  let nao = $state.raw<Record<Id, string>>({});
  const visto = (p: Papel): boolean => p.avisos.every((x) => viu.has(`${p.id}${x.id}`));
  const vao = $derived(papeis.filter((p) => !p.prende && !fora.has(p.id) && visto(p)));
  $effect(() => void (quantos = vao.length));
  const receita = $derived(papeis.some((p) => p.tipo === 'receita'));
  const nome = $derived(a.paciente.nome_social ?? a.paciente.nome);
  async function busca(): Promise<void> {
    lendo = true;
    falhou = false;
    try {
      papeis = await papeisDaConsulta(a);
    } catch {
      falhou = true;
    }
    lendo = false;
  }
  $effect(() => void untrack(busca));
  /** Assina o que está marcado. Se um não sai, a consulta continua aberta, e a linha dele diz por quê. */
  export async function assina(pin: string): Promise<number> {
    const vez = vao;
    if (!vez.length) return 0;
    nao = await assinaTodos(pin, vez, sessao.tem('assinar_lote'));
    const sobra = vez.filter((p) => nao[p.id]);
    papeis = papeis.filter((p) => !vez.includes(p) || sobra.includes(p));
    if (sobra[0]) {
      for (const p of sobra) fora.add(p.id);
      throw new ErroApi(409, 'papel_nao_saiu', `${sobra[0].titulo} não saiu: ${nao[sobra[0].id]} A consulta continua aberta.`);
    }
    return vez.length;
  }
</script>

{#if falhou}<p class="nada" role="alert"><span class="cresce">Não deu para ver os papéis desta consulta. Encerrar não assina nenhum.</span><button class="bt link" onclick={() => void busca()}>Tentar de novo</button></p>
{:else if lendo}<p class="miudo" role="status">Vendo o que está pronto para assinar.</p>
{:else if papeis.length}
  <section aria-label="Papéis que saem com este PIN">
    <h3>Sai assinado com este PIN</h3>
    <ul>
      {#each papeis as p, i (p.id)}
        {const preso = $derived(p.prende || nao[p.id] || '')}
        <li class={['sobe', { preso }]} style:--i={i}>
          {#if p.prende}<span></span>{:else}<Caixinha nome="Assinar {p.titulo}" sim={!fora.has(p.id) && visto(p)} onmuda={() => { if (fora.has(p.id)) fora.delete(p.id); else if (visto(p)) fora.add(p.id); }} />{/if}
          <div>
            <p class="linha larga"><b>{p.titulo}</b><button class="bt link" onclick={() => onabre(p)}>Abrir</button></p>
            {#each p.linhas as l, n (n)}<p class="vai">{alta(l)}</p>{/each}
            {#if p.fora.length}<p class="ruim">{lista(p.fora)} {p.fora.length > 1 ? 'não estão' : 'não está'} no catálogo. Os avisos podem não reconhecer: confira a alergia você.</p>{/if}
            {#if preso}<p class="ruim">{alta(preso).replace(/\.$/, '')}.{p.prende ? ' Não entra neste PIN.' : ''}</p>{/if}
            {#if !p.prende}{#each p.avisos as x (x.id)}
              <div class="aviso"><p><b>{tituloDe(x)}</b><br />{x.texto}</p><label><input type="checkbox" checked={viu.has(`${p.id}${x.id}`)} onchange={(e) => void (e.currentTarget.checked ? viu.add(`${p.id}${x.id}`) : viu.delete(`${p.id}${x.id}`))} />{cienciaDe(x)}</label></div>
            {/each}{/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if receita && !a.alergias.length && !a.alergia_perguntada && registraAlergia()}{#await import('./AlergiaAqui.svelte') then { default: AlergiaAqui }}<AlergiaAqui paciente={a.paciente.id} {nome} onmuda={async () => { await onalergia(); await busca(); }} />{/await}{/if}
    {#if receita}{#await import('../cadastro/Falta.svelte') then { default: Falta }}<Falta paciente={a.paciente.id} {nome} papel="a receita" />{/await}{/if}
  </section>
{/if}

<style>
  .nada {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 13px;
    font-weight: 600;
  }
  li {
    display: grid;
    grid-template-columns: var(--alvo) minmax(0, 1fr);
    gap: 4px 6px;
    align-items: start;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  li > :global(label) {
    margin: 0;
  }
  li > div {
    padding-top: 6px;
  }
  b {
    font-weight: 600;
  }
  .vai {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .ruim {
    color: var(--atencao);
    font-size: 13px;
    font-weight: 600;
  }
  .aviso {
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .aviso label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    font-weight: 600;
    cursor: pointer;
  }
  .aviso input {
    width: 20px;
    height: 20px;
    accent-color: var(--tinta);
  }
</style>
