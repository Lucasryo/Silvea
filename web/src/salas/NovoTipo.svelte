<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { leReais } from '../nucleo/dinheiro';
  import { duracao } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Catalogo } from './catalogo.svelte';
  import { CORES } from './catalogo';

  /** Nome, tempo e preço. O resto nasce pronto, e todos que atendem já fazem: tirar é mais raro que pôr. */
  interface Props { c: Catalogo; de: Origem; onfecha: () => void; onpronto: (id: Id) => void }
  const { c, de, onfecha, onpronto }: Props = $props();
  const TEMPOS = [15, 30, 45, 60, 90];
  let nome = $state('');
  let dura = $state(30);
  let preco = $state('');
  let erro = $state('');
  let indo = $state(false);
  const repetido = $derived([...c.em('tipos'), ...c.fora('tipos')].find((t) => semAcento(t.nome) === semAcento(nome.trim())));
  const cor = $derived(CORES.find((x) => !c.em('tipos').some((t) => t.cor?.toLowerCase() === x.v.toLowerCase()))?.v ?? null);
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const p = preco.trim() ? leReais(preco) : null;
    if (preco.trim() && p === null) return void (erro = 'Escreva só o valor, como 400 ou 80,50.');
    if (repetido) return void (erro = repetido.ativo ? 'Já existe um com este nome.' : 'Já existe, fora de uso. Feche aqui e traga de volta no pé da lista.');
    indo = true;
    const t = await c.cria('tipos', nome, { duracao_min: dura, cor, preparo: null, preco: p, retorno_dias: null, online: false, por_video: false, profissionais: agenda.profissionais.map((x) => ({ id: x.id, duracao_min: null, preco: null })) }, `${nome.trim()} entrou na lista.`);
    indo = false;
    if (!t) return;
    onpronto(t.id);
    fecha();
  }
</script>

<Pop titulo="Atendimento novo" sub="Aparece na hora de marcar, com todos que atendem." {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => cria(e, fecha)}>
      <label class="campo"><span>Nome</span><input class="entrada" data-foco required minlength="2" maxlength="80" autocomplete="off" placeholder="Primeira consulta" bind:value={nome} oninput={() => (erro = '')} /></label>
      <div class="campo"><span>Quanto dura</span><div class="linha quebra" role="group" aria-label="Quanto dura">{#each TEMPOS as m (m)}<button type="button" class="pilula" aria-pressed={dura === m} onclick={() => (dura = m)}>{duracao(m)}</button>{/each}</div></div>
      <label class="campo"><span>Preço</span><input class="entrada" inputmode="decimal" maxlength="14" autocomplete="off" placeholder="Pode ficar para depois" bind:value={preco} oninput={() => (erro = '')} /></label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Criar atendimento</button>
    </form>
  {/snippet}
</Pop>
