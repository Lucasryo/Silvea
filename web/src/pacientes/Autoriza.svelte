<script lang="ts">
  import { onMount } from 'svelte';
  import type { Consentimento, Consentimentos, Finalidade } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { AUTORIZA } from './diz';

  /** O que a pessoa autorizou. Sem resposta não é sim, e a tela diz isso com todas as letras. */
  const { paciente }: { paciente: Id } = $props();
  let c = $state.raw<Consentimentos | null>(null);
  let falhou = $state('');
  let pop = $state.raw<{ q: (typeof AUTORIZA)[number]; de: Origem } | null>(null);
  /** Pergunta que só serve a uma parte da Silvea não se faz em quem não a tem. O que já foi respondido continua à vista. */
  const PARA: Partial<Record<Finalidade, string[]>> = { gravacao: ['consulta_falada'], campanhas: ['campanhas', 'rotinas'] };
  const COMO = ['No balcão', 'Por telefone', 'No papel'];
  let como = $state(COMO[0]!);
  let indo = $state(false);
  let erro = $state('');
  const pode = $derived(sessao.pode('EditarPaciente'));
  const busca = (): Promise<void> => le<Consentimentos>(`/pacientes/${paciente}/consentimentos`).then((r) => { c = r; falhou = ''; }, (e) => void (falhou = recado(e)));
  onMount(() => void busca());
  const quando = (x: Consentimento): string => `${diaCheio(partes(x.quando, sessao.fuso).dia)}, ${x.origem.toLowerCase()}`;
  const historia = $derived(pop && c ? c.itens.filter((x) => x.finalidade === pop!.q.v) : []);

  async function responde(aceita: boolean, fecha: () => void): Promise<void> {
    const q = pop!.q;
    indo = true;
    erro = '';
    try {
      await pede('POST', `/pacientes/${paciente}/consentimentos`, { id: uuid7(), finalidade: q.v, aceita, origem: como }, { repete: true });
      fecha();
      avisos.mostra(`${q.t}: ${aceita ? 'aceitou' : 'não quer'}.`);
      await busca();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<ul>
  {#each AUTORIZA.filter((q) => c?.atual[q.v] || !PARA[q.v] || PARA[q.v]!.some((m) => sessao.tem(m))) as q (q.v)}
    {const x = $derived(c?.atual[q.v])}
    <li><button disabled={!c || (!pode && !x)} onclick={(e) => { erro = ''; pop = { q, de: origemDe(e) }; }}>
      <i class={{ sim: x?.aceita, nao: x && !x.aceita }}><Icone nome={x ? (x.aceita ? 'certo' : 'x') : 'duvida'} /></i>
      <span class="cresce"><b>{q.t}</b><small>{x ? `${x.aceita ? 'Aceitou' : 'Não quer'}. ${quando(x)}` : c ? 'Ninguém perguntou ainda' : ''}</small></span>
    </button></li>
  {/each}
</ul>
{#if falhou}<p class="erro">{falhou}</p>{/if}

{#if pop}
  <Pop titulo={pop.q.t} de={pop.de} largura={400} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <p class="fala">{pop!.q.pergunta}</p>
        {#if pode}
          <div class="como" role="radiogroup" aria-label="Como veio a resposta">{#each COMO as o (o)}<button role="radio" aria-checked={como === o} class="pilula" onclick={() => (como = o)}>{o}</button>{/each}</div>
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <div class="dois"><button class="bt tinta" data-foco disabled={indo} onclick={() => responde(true, fecha)}>Aceitou</button><button class="bt" disabled={indo} onclick={() => responde(false, fecha)}>Não quer</button></div>
        {/if}
        {#if historia.length}
          <section><h3>O que já respondeu</h3><ol>{#each historia as h (h.id)}<li>{h.aceita ? 'Aceitou' : 'Não quis'}<small>{quando(h)}{h.usuario ? `, com ${h.usuario}` : ', pelo celular'}</small></li>{/each}</ol></section>
        {:else}<p class="miudo">Enquanto ninguém perguntar, o sistema trata como não.</p>{/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: calc(100% + 20px);
    min-height: 46px;
    margin: 0 -10px;
    padding: 4px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  ul button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  ul button:disabled {
    cursor: default;
  }
  i {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    flex: none;
    border-radius: 50%;
    background: var(--nevoa);
    color: var(--tinta-3);
  }
  i.sim {
    background: var(--feito-suave);
    color: var(--feito);
  }
  i.nao {
    background: var(--critico-suave);
    color: var(--critico);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .fala {
    padding: 14px 16px;
    border-radius: var(--r-g) var(--r-g) var(--r-g) 4px;
    background: var(--suave);
    font-size: 15px;
  }
  .como {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  ol {
    display: grid;
    gap: 10px;
    margin-top: 10px;
  }
</style>
