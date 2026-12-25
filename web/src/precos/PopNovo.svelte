<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { duracao } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id, Procedimento } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Catalogo } from '../salas/catalogo.svelte';
  import { CORES } from '../salas/catalogo';

  /** Uma pergunta decide tudo: isto ocupa um horário? A pessoa não precisa saber que são duas listas. */
  interface Props { c: Catalogo; tabela: Procedimento[]; nome?: string; marca: boolean; aparte: boolean; de: Origem; onfecha: () => void; ontipo: (id: Id) => void; onprocedimento: (p: Procedimento) => void }
  const { c, tabela, nome: deInicio = '', marca, aparte, de, onfecha, ontipo, onprocedimento }: Props = $props();
  const TEMPOS = [15, 30, 45, 60, 90];
  // svelte-ignore state_referenced_locally
  let nome = $state(deInicio);
  // svelte-ignore state_referenced_locally
  let naAgenda = $state(marca && !(aparte && deInicio));
  let dura = $state(30);
  let preco = $state('');
  let erro = $state('');
  let indo = $state(false);
  const igual = (x: { nome: string }): boolean => semAcento(x.nome) === semAcento(nome.trim());
  const tipo = $derived([...c.em('tipos'), ...c.fora('tipos')].find(igual));
  const proc = $derived(tabela.find(igual));
  const cor = $derived(CORES.find((x) => !c.em('tipos').some((t) => t.cor?.toLowerCase() === x.v.toLowerCase()))?.v ?? null);
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const n = nome.trim(), v = preco.trim() ? leReais(preco) : null;
    if (preco.trim() && v === null) return void (erro = 'Escreva só o valor, como 400 ou 80,50.');
    if (!naAgenda && v === null) return void (erro = 'Escreva o preço. Pode ser 0, se não é cobrado.');
    const ja = naAgenda ? tipo : proc;
    if (ja) return void (erro = ja.ativo === false ? 'Já existe, fora de uso. Feche aqui e traga de volta na lista.' : 'Já existe um com este nome.');
    indo = true;
    erro = '';
    try {
      if (naAgenda) {
        const t = await c.cria('tipos', n, { duracao_min: dura, cor, preparo: null, preco: v, retorno_dias: null, online: false, por_video: false, profissionais: agenda.profissionais.map((x) => ({ id: x.id, duracao_min: null, preco: null })) }, `${n} já pode ser marcado na agenda.`);
        if (!t) return;
        ontipo(t.id);
      } else {
        const p = await pede<Procedimento>('PUT', `/procedimentos/${uuid7()}`, { versao: 0, nome: n, preco: v });
        onprocedimento(p);
        avisos.mostra(`${p.nome} entrou na tabela, ${reais(p.preco)}.`);
      }
      fecha();
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="preco" titulo="Serviço novo" {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => cria(e, fecha)}>
      <label class="campo"><span>Nome</span><input class="entrada" data-foco={deInicio ? undefined : ''} required minlength="2" maxlength="80" autocomplete="off" placeholder="Como aparece na conta" bind:value={nome} oninput={() => (erro = '')} /></label>
      {#if marca && aparte}
        <div class="modos" role="radiogroup" aria-label="Ocupa um horário na agenda?">
          <button type="button" role="radio" aria-checked={naAgenda} onclick={() => (naAgenda = true)}><b>Com hora marcada</b><small>Ocupa um horário na agenda</small></button>
          <button type="button" role="radio" aria-checked={!naAgenda} onclick={() => (naAgenda = false)}><b>Cobrado à parte</b><small>Entra no orçamento ou na conta</small></button>
        </div>
      {/if}
      {#if naAgenda}<div class="campo surge"><span>Quanto dura</span><div class="linha quebra" role="group" aria-label="Quanto dura">{#each TEMPOS as m (m)}<button type="button" class="pilula" aria-pressed={dura === m} onclick={() => (dura = m)}>{duracao(m)}</button>{/each}</div></div>{/if}
      <label class="campo"><span>Preço, em reais</span><input class="entrada" data-foco={deInicio ? '' : undefined} inputmode="decimal" maxlength="14" autocomplete="off" placeholder={naAgenda ? 'Pode ficar para depois' : 'Só o valor'} bind:value={preco} oninput={() => (erro = '')} /></label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || nome.trim().length < 2}>Criar serviço</button>
    </form>
  {/snippet}
</Pop>

<style>
  .modos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .modos button {
    display: grid;
    gap: 2px;
    align-content: start;
    padding: 10px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    text-align: left;
    transition: border-color 160ms, box-shadow 160ms;
  }
  .modos [aria-checked='true'] {
    border-color: var(--cor);
    box-shadow: inset 0 0 0 1px var(--cor);
  }
  b {
    font-size: 13.5px;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
