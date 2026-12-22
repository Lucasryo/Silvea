<script lang="ts">
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import { duracao } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Campo from '../salas/Campo.svelte';
  import type { Catalogo } from '../salas/catalogo.svelte';
  import { CORES } from '../salas/catalogo';
  import { guardaDuracao, guardaNome, guardaPreco } from '../salas/guarda';

  /** O que a clínica atende, já escrito com o que quase toda clínica tem. Falta só acertar o tempo e o preço. */
  const { c, atendem }: { c: Catalogo; atendem: Id[] } = $props();
  const v = $derived(c.em('tipos'));
  const semPreco = $derived(v.filter((t) => t.preco === null).length);
  let nome = $state('');
  let preco = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const n = nome.trim();
    const p = preco.trim() ? leReais(preco) : null;
    if (n.length < 2) return void (erro = 'Escreva o nome do atendimento.');
    if (preco.trim() && p === null) return void (erro = 'Escreva só o valor, como 400 ou 80,50.');
    if (v.some((t) => semAcento(t.nome) === semAcento(n))) return void (erro = `${n} já está na lista.`);
    indo = true;
    const cor = CORES.find((x) => !v.some((t) => t.cor?.toLowerCase() === x.v.toLowerCase()))?.v ?? null;
    if (await c.cria('tipos', n, { duracao_min: 30, cor, preparo: null, preco: p, retorno_dias: null, online: false, profissionais: atendem.map((id) => ({ id, duracao_min: null, preco: null })) }, `${n} já pode ser marcado.`)) nome = preco = erro = '';
    indo = false;
  }
</script>

{#each v as t (t.id)}
  <div class="preco">
    <span class="nome"><Campo valor={t.nome} nome="Nome de {t.nome}" onmuda={(x) => guardaNome(c, t, x)} /></span>
    <span class="dura"><Campo valor={duracao(t.duracao_min)} nome="Duração de {t.nome}" borda max={12} onmuda={(x) => guardaDuracao(c, t, x)} /></span>
    <span class="valor-curto"><Campo valor={noCampo(t.preco)} nome="Preço de {t.nome}, em reais" modo="decimal" borda dir vazio forte max={14} dica="Preço" onmuda={(x) => guardaPreco(c, t, x)} /></span>
    <button type="button" class="bt solto so" aria-label="Tirar {t.nome}" disabled={v.length < 2} onclick={() => c.muda('tipos', t, { ativo: false }, `${t.nome} saiu da lista.`)}><Icone nome="x" t={16} /></button>
  </div>
{/each}
<form class="preco" onsubmit={cria}>
  <input class="entrada nome" maxlength="80" aria-label="Outro atendimento" placeholder="Outro atendimento" autocomplete="off" bind:value={nome} oninput={() => (erro = '')} />
  <input class="entrada valor-curto" inputmode="decimal" aria-label="Preço do outro atendimento" placeholder="Preço" maxlength="14" autocomplete="off" bind:value={preco} oninput={() => (erro = '')} />
  <button class="bt" disabled={indo || nome.trim().length < 2}><Icone nome="mais" t={16} />Incluir</button>
</form>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
<p class="miudo">{semPreco ? 'Sem preço também dá para marcar. ' : ''}Escreva 0 no que não é cobrado.</p>

<style>
  .preco {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 52px;
    padding: 6px 8px 6px 6px;
    border-bottom: 1px solid var(--linha);
  }
  form.preco {
    padding-left: 10px;
    border: 0;
  }
  .entrada {
    min-height: var(--alvo);
  }
  .nome {
    flex: 1 1 90px;
    min-width: 0;
  }
  .dura {
    width: 82px;
    flex: none;
  }
  .valor-curto {
    width: 92px;
    flex: none;
  }
  input.valor-curto {
    text-align: right;
  }
  .so {
    color: var(--tinta-3);
  }
  form .bt {
    flex: none;
  }
  .erro,
  .miudo {
    padding: 0 14px 12px;
  }
  /* No celular o nome ganha a linha inteira: nome cortado não se confere. */
  @media (max-width: 480px) {
    div.preco {
      display: grid;
      grid-template-columns: 1fr 1fr var(--alvo);
      gap: 0 8px;
      padding-bottom: 10px;
    }
    div.preco .nome {
      grid-column: 1 / 3;
    }
    div.preco .so {
      grid-area: 1 / 3;
    }
    div.preco .dura,
    div.preco .valor-curto {
      width: auto;
    }
    div.preco .dura {
      margin-left: 8px;
    }
    form .valor-curto {
      width: 76px;
    }
    form .bt :global(svg) {
      display: none;
    }
  }
</style>
