<script lang="ts">
  import type { Fonte } from '../dinheiro/fonte.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Centavos, Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** A tabela de preços se edita onde está: toca, escreve, Enter. Grava uma linha por vez e dá para desfazer. */
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  interface Props { f: Fonte<Procedimento[]>; busca: string; sugere: string[]; marcados: { nome: string; preco: Centavos | null }[]; onnovo: (nome: string, de: Origem) => void; onmexe: (mexendo: boolean) => void }
  const { f, busca, sugere, marcados, onnovo, onmexe }: Props = $props();
  /** O mesmo serviço nas duas listas pode ter ficado com dois preços: a tela diz e iguala. */
  const naAgenda = $derived(new Map(marcados.map((t) => [semAcento(t.nome.trim()), t])));
  let edita = $state<{ id: string; campo: 'nome' | 'preco'; texto: string } | null>(null);
  let indo = $state<string | null>(null);
  // Enquanto alguém escreve, a lista não troca debaixo da mão.
  $effect(() => onmexe(edita !== null));
  const ordena = <T extends { nome: string }>(v: T[]): T[] => [...v].sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR'));
  const vistos = $derived(ordena(f.dado ?? []).filter((p) => semAcento(p.nome).includes(semAcento(busca.trim()))));
  const vivos = $derived((f.dado ?? []).filter((p) => p.ativo !== false).length);

  async function grava(p: Procedimento, muda: { nome?: string; preco?: Centavos; ativo?: boolean }, diz: string): Promise<void> {
    indo = p.id;
    const antes = { nome: p.nome, preco: p.preco, ativo: p.ativo !== false };
    const troca = (x: Procedimento): void => void (f.dado = (f.dado ?? []).map((y) => (y.id === x.id ? x : y)));
    troca({ ...p, ...muda });
    try {
      const r = await pede<Procedimento>('PUT', `/procedimentos/${p.id}`, { ...antes, ...muda, versao: p.versao });
      troca(r);
      avisos.mostra(diz);
    } catch (e) {
      troca(p);
      if (ehErro(e, 'versao_antiga')) {
        await f.busca();
        avisos.ruim(`${p.nome} mudou em outro computador. Mostrei como está agora.`);
      } else avisos.ruim(recado(e));
    } finally {
      indo = null;
    }
  }
  function fim(p: Procedimento, vale: boolean): void {
    const e = edita;
    if (!e || e.id !== p.id) return;
    if (!vale) return void (edita = null);
    if (e.campo === 'preco') {
      const v = leReais(e.texto);
      if (v === null) return avisos.ruim('Escreva só o valor, como 400 ou 80,50.');
      edita = null;
      if (v !== p.preco) void grava(p, { preco: v }, `${p.nome}: de ${reais(p.preco)} para ${reais(v)}`);
    } else {
      const n = e.texto.trim();
      edita = null;
      if (n.length > 1 && n !== p.nome) void grava(p, { nome: n }, `Agora se chama ${n}`);
    }
  }
  const tecla = (e: KeyboardEvent, p: Procedimento): void => {
    if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); fim(p, e.key === 'Enter'); }
  };
  const foca = (n: HTMLInputElement): void => { n.focus(); n.select(); };
</script>

<section aria-label="Cobrados à parte">
  <div class="topo"><h2>Cobrados à parte</h2><p class="apoio">{vivos ? `${plural(vivos, 'serviço', 'serviços')} que entram no orçamento ou na conta, sem hora marcada. ` : 'O que entra no orçamento ou na conta, sem hora marcada. '}{pode ? 'Toque no nome ou no preço para mudar.' : 'Quem cuida do faturamento muda os preços.'}</p></div>
  {#if vistos.length}
  <ul class="lista">
      {#each vistos as p, i (p.id)}
        {const guardado = $derived(p.ativo === false)}{const par = $derived(guardado ? undefined : naAgenda.get(semAcento(p.nome.trim())))}
        <li class={['sobe', { guardado, indo: indo === p.id }]} style:--i={Math.min(i, 12)}>
          {#if edita?.id === p.id && edita.campo === 'nome'}<input class="entrada cresce" maxlength="120" aria-label="Nome de {p.nome}" bind:value={edita.texto} onkeydown={(e) => tecla(e, p)} onblur={() => fim(p, true)} {@attach foca} />
          {:else if pode && !guardado}<button class="cresce nome" aria-label="Mudar o nome de {p.nome}" onclick={() => (edita = { id: p.id, campo: 'nome', texto: p.nome })}>{p.nome}</button>
          {:else}<span class="cresce nome">{p.nome}{#if guardado}<small>fora da tabela</small>{/if}</span>{/if}
          {#if par?.preco && par.preco !== p.preco}{const certo = $derived(par.preco)}<span class="par">na agenda, {reais(certo)}</span>{#if pode}<button class="bt solto" onclick={() => grava(p, { preco: certo }, `${p.nome}: ${reais(certo)}, igual à agenda`)}>Igualar</button>{/if}{:else if par}<span class="par igual">também na agenda</span>{/if}
            {#if edita?.id === p.id && edita.campo === 'preco'}<input class="entrada preco" inputmode="decimal" aria-label="Preço de {p.nome}" bind:value={edita.texto} onkeydown={(e) => tecla(e, p)} onblur={() => fim(p, true)} {@attach foca} />
          {:else if pode && !guardado}<button class="preco" aria-label="Mudar o preço de {p.nome}, hoje {reais(p.preco)}" onclick={() => (edita = { id: p.id, campo: 'preco', texto: noCampo(p.preco) })}>{reais(p.preco)}</button>
          {:else}<span class="preco">{reais(p.preco)}</span>{/if}
          {#if pode}<button class="bt solto so" disabled={indo === p.id} aria-label={guardado ? `Voltar ${p.nome} para a tabela` : `Tirar ${p.nome} da tabela`} onclick={() => grava(p, { ativo: guardado }, guardado ? `${p.nome}: de volta à tabela` : `${p.nome}: fora da tabela. O histórico continua`)}><Icone nome={guardado ? 'volta' : 'x'} /></button>{/if}
        </li>
      {/each}
    </ul>
  {:else if busca.trim()}<p class="apoio">Nada com esse nome.</p>
  {:else}<p class="apoio vazia">Nenhum ainda. Toque numa sugestão, ou escreva o seu em Serviço novo.</p>{/if}
  {#if pode && sugere.length && !busca.trim()}
    <div class="sugere" role="group" aria-label="Comuns na sua profissão"><span>Comuns na sua profissão</span>{#each sugere as n (n)}<button class="pilula" onclick={(e) => onnovo(n, origemDe(e))}>{n}</button>{/each}</div>
  {/if}
</section>

<style>
  .topo {
    margin-bottom: 12px;
  }
  h2 {
    font-size: 14px;
  }
  .lista {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .lista .so {
    color: var(--tinta-3);
  }
  .lista .so:hover {
    color: var(--tinta);
  }
  .lista .entrada {
    min-height: var(--alvo);
  }
  .lista li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
    padding: 4px 8px 4px 10px;
    transition: opacity 180ms;
  }
  .lista li + li {
    border-top: 1px solid var(--linha);
  }
  .nome,
  .preco {
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r-p);
  }
  span.nome,
  span.preco {
    display: grid;
    align-content: center;
  }
  .preco {
    width: 128px;
    flex: none;
    text-align: right;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  button.nome:hover,
  button.preco:hover {
    background: var(--suave);
    color: var(--link);
  }
  .guardado > span {
    color: var(--tinta-3);
  }
  .indo {
    opacity: 0.6;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
  }
  .par {
    color: var(--atencao);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .par.igual {
    color: var(--tinta-3);
  }
  .vazia {
    padding: 14px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .sugere {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
  }
  .sugere span {
    margin-right: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 480px) {
    .par.igual {
      display: none;
    }
    /* O preço da agenda desce para a linha de baixo: nome, preço e tirar nunca saem da tela. */
    .lista li:has(.par:not(.igual)) {
      flex-wrap: wrap;
      padding-bottom: 6px;
    }
    .lista li:has(.par:not(.igual)) > .cresce {
      flex: 1 1 calc(100% - 172px);
    }
    .par:not(.igual) {
      order: 1;
      margin-left: 10px;
    }
    .par + .bt {
      order: 2;
    }
    .preco {
      width: 104px;
    }
  }
  @media (max-width: 360px) {
    .nome {
      min-width: 0;
      padding: 0 4px;
      overflow-wrap: anywhere;
    }
    .preco {
      width: 84px;
      padding: 0 4px;
    }
  }
</style>
