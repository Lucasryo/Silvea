<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaCheio, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { faltaOuFaz } from '../tempo';
  import { nomeDe, onde, TIPOS, voltou, type Achado, type Lado, type TipoAchado, type Vista } from './regra';

  /** Um achado: o que é, o tamanho e a história dele naquele lugar. Marcar é um toque no desenho e um no nome. */
  type Novo = { lado: Lado; vista: Vista; x: number; y: number };
  interface Props { paciente: Id; atendimento: Id | null; a: Achado | null; ponto: Novo; todos: Achado[]; edita: boolean; de: Origem; onfecha: () => void; onpronto: (a: Achado) => void }
  const { paciente, atendimento, a, ponto, todos, edita, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let tipo = $state<TipoAchado | null>(a?.tipo ?? null);
  // svelte-ignore state_referenced_locally
  let mm = $state(a?.tamanho_mm ? String(a.tamanho_mm) : '');
  // svelte-ignore state_referenced_locally
  let nota = $state(a?.nota ?? '');
  let erro = $state('');
  let indo = $state(false);
  // svelte-ignore state_referenced_locally
  let mexe = $state(!a);
  const antes = $derived(voltou(a ?? { ...ponto, tipo: tipo ?? 'outro', id, quando: new Date(sessao.agora).toISOString() } as Achado, todos));
  const quando = (t: string): string => { const d = partes(t, sessao.fuso).dia; return `${diaCheio(d)}, ${faltaOuFaz(d, sessao.hoje)}`; };
  async function manda(corpo: Record<string, unknown>, diz: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = a ? await pede<Achado>('PATCH', `/pes/${a.id}`, { versao: a.versao, ...corpo }) : await pede<Achado>('POST', `/pacientes/${paciente}/pes`, { id, atendimento_id: atendimento, ...ponto, ...corpo }, { repete: true });
      avisos.mostra(diz);
      onpronto(r);
      fecha();
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
  function guarda(e: SubmitEvent, fecha: () => void): void {
    e.preventDefault();
    const n = mm.trim() ? Number(mm) : null;
    if (!tipo) return void (erro = 'Escolha o que é.');
    if (n !== null && (!Number.isInteger(n) || n < 1 || n > 300)) return void (erro = 'O tamanho vai de 1 a 300 mm.');
    void manda({ tipo, tamanho_mm: n, nota: nota.trim() || null }, `${nomeDe(tipo)} ${a ? 'mudou' : 'no mapa'}`, fecha);
  }
</script>

<Pop titulo={a ? nomeDe(a.tipo) : 'Marcar aqui'} sub={alta(onde(a ?? ponto))} {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    {#if a && !mexe}
      <div class="pilha">
        {#if a.nota}<p class="nota">{a.nota}</p>{/if}
        <ol>
          {#if antes}<li class="cinza"><b>Já teve aqui</b><small>{quando(antes.quando)}. Sarou em {diaCheio(partes(antes.resolvido_em!, sessao.fuso).dia)}</small></li>{/if}
          <li><b>{a.tamanho_mm ? `Marcado com ${a.tamanho_mm} mm` : 'Marcado'}</b><small>{quando(a.quando)}{a.por ? `, por ${a.por}` : ''}</small></li>
          {#if a.resolvido_em}<li class="cinza"><b>Sarou</b><small>{quando(a.resolvido_em)}</small></li>{:else}<li class="agora"><b>Aberto</b></li>{/if}
        </ol>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if edita}<div class="linha">{#if a.pode_mudar}<button class="bt cresce" onclick={() => (mexe = true)}>Mudar</button>{/if}
            {#if a.situacao === 'aberto'}<button class="bt tinta cresce" disabled={indo} onclick={() => manda({ situacao: 'resolvido' }, `${nomeDe(a!.tipo)}: sarou`, fecha)}>Sarou</button>
            {:else}<button class="bt cresce" disabled={indo} onclick={() => manda({ situacao: 'aberto' }, `${nomeDe(a!.tipo)}: aberto de novo`, fecha)}>Ainda não sarou</button>{/if}</div>{/if}
      </div>
    {:else}
      <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
        <div class="tipos" role="radiogroup" aria-label="O que é">{#each TIPOS as t (t.v)}<button type="button" class="pilula" role="radio" aria-checked={tipo === t.v} onclick={() => { tipo = t.v; erro = ''; }}>{t.t}</button>{/each}</div>
        {#if antes && tipo}<p class="apoio">Já teve {nomeDe(tipo).toLowerCase()} aqui, que sarou em {diaCheio(partes(antes.resolvido_em!, sessao.fuso).dia)}.</p>{/if}
        <label class="campo mm"><span>Tamanho, mm</span><input class="entrada" inputmode="numeric" maxlength="3" bind:value={mm} autocomplete="off" /></label>
        <label class="campo"><span>O que anotar, se quiser</span><textarea class="entrada" rows="2" maxlength="500" bind:value={nota}></textarea></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || !tipo}>{a ? 'Guardar' : 'Marcar'}</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .tipos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .mm {
    width: 130px;
  }
  .nota {
    white-space: pre-line;
  }
  li {
    position: relative;
    padding: 0 0 14px 22px;
  }
  li::before {
    content: '';
    position: absolute;
    top: 6px;
    left: 2px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--tinta-2);
  }
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 18px;
    bottom: -4px;
    left: 6px;
    width: 1px;
    background: var(--linha-forte);
  }
  li:last-child {
    padding-bottom: 0;
  }
  .cinza::before {
    background: var(--linha-forte);
  }
  .agora::before {
    background: var(--cor);
  }
  li b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
