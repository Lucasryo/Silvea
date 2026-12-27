<script lang="ts">
  import { passos } from '../desfazer/passos.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Id } from '../nucleo/tipos';
  import { origemDe } from '../pecas/lugar';
  import { corpo, falta, mostra, procura, type AParte, type Escolha, type Feito, type Servico } from './regra';

  /** O que se fez além da consulta: um toque no nome, e o valor da tabela já está na conta. */
  interface Props { /** O horário. Sem ele, a ficha da pessoa. */ compromisso?: Id | undefined; paciente?: Id | undefined; titulo?: string; /** Os já anotados, para conferir e tirar. */ lista?: boolean; /** Sem nenhum serviço à parte na tabela: diz, em vez de sumir. */ vazio?: boolean; onfez?: ((f: Feito) => void) | undefined }
  const { compromisso, paciente, titulo = 'Feito à parte', lista = true, vazio = false, onfez }: Props = $props();
  const uid = $props.id();
  let d = $state.raw<AParte | null>(null);
  let busca = $state('');
  let e = $state.raw<Escolha | null>(null);
  let id = uuid7();
  let indo = $state('');
  let erro = $state('');
  const busque = (): void =>
    void le<AParte>(`/producao/a-parte?${compromisso ? `compromisso_id=${compromisso}` : `paciente_id=${paciente}`}`).then(
      (x) => { d = x; },
      // Quem não anota nesta visita não vê nada, nem um erro.
      (x) => { if (!d && !(x instanceof ErroApi && (x.status === 403 || x.status === 404))) erro = recado(x); },
    );
  $effect(() => {
    void passos.vez;
    void compromisso;
    void paciente;
    busque();
    return vigia(['caixa', 'producao'], busque);
  });
  const vistos = $derived(d ? mostra(d.servicos, busca) : []);
  const pergunta = $derived(d && e ? falta(d, e) : null);

  function toca(servico: Servico): void {
    id = uuid7();
    responde({ servico });
  }
  /** Sem mais nada a perguntar, anota. O recado com Desfazer vem do próprio passo. */
  function responde(x: Escolha): void {
    e = x;
    erro = '';
    if (d && !falta(d, x)) void anota(d, x);
  }
  async function anota(de: AParte, x: Escolha): Promise<void> {
    indo = x.servico.id;
    try {
      const f = await pede<Feito>('POST', '/producao/a-parte', { id, ...(compromisso ? { compromisso_id: compromisso } : { paciente_id: paciente }), ...corpo(de, x) }, { repete: true });
      e = null;
      busca = '';
      onfez?.(f);
    } catch (y) {
      erro = recado(y);
    } finally {
      indo = '';
    }
  }
  async function tira(f: Feito, ev: MouseEvent): Promise<void> {
    if (!(await passos.voltaDa(f.id, origemDe(ev)))) erro = `Quem anotou ${f.nome}, ou a gerência, é que tira.`;
  }
  const quanto = (f: Feito): string => [f.valor === null ? '' : reais(f.valor), f.convenio ? 'o convênio paga' : f.pago ? 'pago' : 'na conta'].filter(Boolean).join(', ');
  const foca = (n: HTMLElement): void => n.focus();
</script>

{#if d && (d.servicos.length || (lista && d.feitos.length) || vazio)}
  <div class="campo" role="group" aria-labelledby="{uid}t">
    <span id="{uid}t">{titulo}</span>
    {#if lista && d.feitos.length}
      <ul>{#each d.feitos as f (f.id)}<li class="sobe"><span class="cresce"><b>{f.nome}</b><small>{quanto(f)}</small></span>{#if !f.pago}<button type="button" class="bt solto" aria-label="Tirar {f.nome}" onclick={(ev) => tira(f, ev)}>Tirar</button>{/if}</li>{/each}</ul>
    {/if}
    {#if e && pergunta}
      <div class="pergunta sobe" role="group" aria-labelledby="{uid}p" tabindex="-1" {@attach foca}>
        <p id="{uid}p"><b>{e.servico.nome}.</b> {pergunta === 'quem' ? 'Quem fez?' : 'Quem paga?'}</p>
        <div class="linha quebra">
          {#if pergunta === 'quem'}{#each d.quem ?? [] as q (q.id)}<button type="button" class="pilula" onclick={() => responde({ ...e!, quem: q.id })}>{q.nome}</button>{/each}
          {:else}<button type="button" class="pilula" onclick={() => responde({ ...e!, convenio: true })}>{d.convenio?.nome}</button><button type="button" class="pilula" onclick={() => responde({ ...e!, convenio: false })}>Particular</button>{/if}
          <button type="button" class="bt link" onclick={() => (e = null)}>Deixar para lá</button>
        </div>
      </div>
    {:else}
      {#if vistos.length}
        <div class="linha quebra">{#each vistos as s (s.id)}<button type="button" class="pilula nome" disabled={Boolean(indo)} onclick={() => toca(s)}>{s.nome}{#if s.preco !== null}<small>{reais(s.preco)}</small>{/if}</button>{/each}</div>
      {:else if busca.trim()}<p class="apoio">Nada na tabela com esse nome.</p>
      {:else if !d.servicos.length}<p class="apoio">A tabela de preços ainda não tem serviço cobrado à parte.</p>{/if}
      {#if procura(d.servicos)}<input class="entrada" type="search" autocomplete="off" placeholder="Procurar na tabela" aria-label="Procurar serviço na tabela" bind:value={busca} onkeydown={(ev) => { if (ev.key === 'Enter') { ev.preventDefault(); if (busca.trim() && vistos.length === 1) toca(vistos[0]!); } }} />{/if}
    {/if}
  </div>
{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  ul {
    display: grid;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li b {
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }
  .nome {
    max-width: 100%;
    padding-block: 5px;
    text-align: left;
    white-space: normal;
  }
  .nome small {
    font-weight: 400;
  }
  .pergunta {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13px;
  }
  .pergunta:focus {
    outline: none;
  }
</style>
