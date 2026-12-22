<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { semAcento } from '../nucleo/texto';
  import type { Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';

  /** Os primeiros preços. Os nomes que a agenda já usa vêm escritos: falta só o valor. */
  const { precos, onmudou }: { precos: Procedimento[]; onmudou: (p: Procedimento) => void } = $props();
  const vivos = $derived(precos.filter((p) => p.ativo !== false));
  const sugeridos = $derived(agenda.tipos.map((t) => t.nome).filter((n) => !vivos.some((p) => semAcento(p.nome) === semAcento(n))));
  let valor = $state<Record<string, string>>({});
  let outro = $state('');
  let erro = $state('');
  let indo = $state('');
  const muda = (p: Procedimento, ativo: boolean): Promise<void> => pede<Procedimento>('PUT', `/procedimentos/${p.id}`, { nome: p.nome, preco: p.preco, ativo, versao: p.versao }).then(onmudou, (e: unknown) => avisos.ruim(recado(e)));
  async function cria(e: SubmitEvent, nome: string, chave: string): Promise<void> {
    e.preventDefault();
    const preco = leReais(valor[chave] ?? '');
    if (nome.trim().length < 2) return void (erro = 'Escreva o nome do atendimento.');
    if (preco === null) return void (erro = `Quanto custa ${nome.toLowerCase()}? Escreva só o valor, como 400 ou 80,50.`);
    indo = chave;
    erro = '';
    try {
      const p = await pede<Procedimento>('PUT', `/procedimentos/${uuid7()}`, { versao: 0, nome: nome.trim(), preco });
      onmudou(p);
      delete valor[chave];
      if (!chave) outro = '';
      avisos.mostra(p.preco ? `${p.nome} por ${reais(p.preco)}.` : `${p.nome} sem custo.`, () => void muda(p, false));
    } catch (x) {
      erro = recado(x);
    }
    indo = '';
  }
</script>

{#each vivos as p (p.id)}<div class="preco feito surge"><Icone nome="certo" t={16} /><span class="cresce">{p.nome}</span><b>{p.preco ? reais(p.preco) : 'Sem custo'}</b><button class="bt solto so" aria-label="Tirar {p.nome}" onclick={() => muda(p, false).then(() => avisos.mostra(`${p.nome} saiu da tabela.`, () => { const x = precos.find((y) => y.id === p.id); if (x) void muda(x, true); }))}><Icone nome="x" t={16} /></button></div>{/each}
{#each sugeridos as n (n)}<form class="preco" onsubmit={(e) => cria(e, n, n)}><span class="cresce">{n}</span><label class="reais"><span>R$</span><input inputmode="decimal" aria-label="Preço de {n}" placeholder="0" autocomplete="off" bind:value={valor[n]} /></label><button class="bt" disabled={indo === n || !valor[n]?.trim()}>Pôr</button></form>{/each}
<form class="preco" onsubmit={(e) => cria(e, outro, '')}><input class="cresce nome" maxlength="80" aria-label="Outro atendimento" placeholder="Outro atendimento" autocomplete="off" bind:value={outro} /><label class="reais"><span>R$</span><input inputmode="decimal" aria-label="Preço do outro atendimento" placeholder="0" autocomplete="off" bind:value={valor['']} /></label><button class="bt" disabled={indo === '' && !outro.trim()}>Pôr</button></form>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  .preco {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    padding: 6px 14px;
  }
  .preco + .preco {
    border-top: 1px solid var(--linha);
  }
  .feito :global(svg:first-child) {
    color: var(--feito);
  }
  b {
    font-weight: 600;
  }
  .reais {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 116px;
    padding: 0 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    color: var(--tinta-2);
  }
  .reais:focus-within {
    outline: 2px solid var(--cor);
    outline-offset: -1px;
  }
  input {
    min-width: 0;
    height: var(--alvo);
    padding: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
  }
  .reais input {
    width: 100%;
    text-align: right;
    font-weight: 600;
  }
  .nome:focus {
    box-shadow: 0 2px 0 -1px var(--cor);
  }
  .erro {
    padding: 0 14px 12px;
  }
</style>
