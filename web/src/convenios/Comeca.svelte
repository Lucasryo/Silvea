<script module lang="ts">
  import type { Centavos, Id } from '../nucleo/tipos';
  /** O que ficou guardado: os convênios que a clínica atende, com o que já se sabe de cada um. */
  export interface Pronto { convenios: { id: Id; nome: string; preco: Centavos | null; enviar_em: number | null; paga_em: number | null }[]; particular: boolean }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { noCampo } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, semAcento } from '../nucleo/texto';
  import Osso from '../pecas/novas/Osso.svelte';
  import { aConsulta, CONHECIDOS, leDias } from './comeca';
  import { opcoes } from './opcoes.svelte';
  import PorGuardar from './PorGuardar.svelte';
  import { corpoFicha } from './regra';
  import type { Ficha } from './tipos';

  /**
   * O primeiro convênio, do começo: tocar em quem se atende, dizer quanto pagam pela consulta e os dois prazos. Só o nome é
   * preciso. Serve ao Primeiro dia e à tela de Convênios ainda vazia.
   */
  interface Props { onpronto?: (r: Pronto) => void; onsegue?: () => void; botoes?: boolean }
  const { onpronto, onsegue, botoes = true }: Props = $props();
  interface Dele { nome: string; /** Já existe na clínica. */ f: Ficha | null; preco: Centavos | null; enviar: string; paga: string }
  let v = $state<Dele[] | null>(null);
  let outro = $state('');
  let erro = $state('');
  let indo = $state(false);
  let raiz = $state<HTMLElement>();
  const texto = (n: number | null): string => (n === null ? '' : String(n));
  const deF = (f: Ficha): Dele => ({ nome: f.nome, f, preco: aConsulta(f.servicos)?.preco ?? null, enviar: texto(f.enviar_em), paga: texto(f.paga_em) });
  const ficha = (id: Id): Promise<Ficha> => le<Ficha>(`/convenios/${id}`);
  async function busca(): Promise<void> {
    erro = '';
    try {
      await opcoes.busca();
      v = (await Promise.all((opcoes.itens ?? []).slice(0, 20).map((o) => ficha(o.id)))).map(deF);
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(busca);
  const igual = (a: string, b: string): boolean => semAcento(a).trim() === semAcento(b).trim();
  const tem = (n: string): Dele | undefined => v?.find((x) => igual(x.nome, n));
  const sugestoes = $derived(CONHECIDOS.filter((n) => !v?.some((x) => x.f && igual(x.nome, n))));
  const mudou = (x: Dele): boolean => !x.f || x.preco !== (aConsulta(x.f.servicos)?.preco ?? null) || leDias(x.enviar) !== x.f.enviar_em || leDias(x.paga) !== x.f.paga_em;
  const sujo = $derived(Boolean(outro.trim()) || Boolean(v?.some(mudou)));
  const ruim = (x: Dele): boolean => leDias(x.enviar) === undefined || leDias(x.paga) === undefined;
  /** A clínica já tem serviço com preço: aí dá para dizer quanto este paga. */
  const base = $derived(v?.find((x) => x.f)?.f ? aConsulta(v.find((x) => x.f)!.f!.servicos)?.tabela : undefined);

  async function poe(nome: string): Promise<void> {
    const n = nome.trim();
    if (n.length < 2 || !v) return;
    if (!tem(n)) v.push({ nome: n, f: null, preco: null, enviar: '', paga: '' });
    outro = '';
    await tick();
    raiz?.querySelector<HTMLElement>(`[data-dele="${CSS.escape(n)}"] input`)?.focus();
  }
  function toca(n: string): void {
    const x = tem(n);
    if (!x) void poe(n);
    else if (!x.f) v = v!.filter((y) => y !== x);
  }
  /** Guarda o que está na tela. Falso quando algo pede conserto, e o cursor vai para lá. */
  export async function salva(): Promise<boolean> {
    if (indo) return false;
    if (!v) return !erro;
    if (outro.trim()) await poe(outro);
    const torto = v.find(ruim);
    if (torto) {
      erro = `O prazo de ${torto.nome} vai de 1 a 730 dias.`;
      raiz?.querySelector<HTMLElement>('input[aria-invalid="true"]')?.focus();
      return false;
    }
    const faz = v.filter(mudou);
    if (!faz.length) return true;
    indo = true;
    erro = '';
    try {
      for (const x of faz) {
        // Cada passo que deu certo fica na linha: tentar de novo continua de onde parou.
        x.f ??= await ficha((await opcoes.cria(x.nome)).id);
        const enviar_em = leDias(x.enviar) ?? null, paga_em = leDias(x.paga) ?? null;
        if (enviar_em !== x.f.enviar_em || paga_em !== x.f.paga_em) x.f = await pede<Ficha>('PUT', `/convenios/${x.f.id}/ficha`, corpoFicha(x.f, { enviar_em, paga_em }));
        const c = aConsulta(x.f.servicos);
        if (c && x.preco !== c.preco) x.f = await pede<Ficha>('POST', `/convenios/${x.f.id}/precos`, { de: sessao.hoje, itens: [{ procedimento_id: c.procedimento_id, preco: x.preco }] });
      }
      onpronto?.({ convenios: v.flatMap((x) => (x.f ? [{ id: x.f.id, nome: x.f.nome, preco: aConsulta(x.f.servicos)?.preco ?? null, enviar_em: x.f.enviar_em, paga_em: x.f.paga_em }] : [])), particular: false });
      await tick();
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function segue(): Promise<void> {
    if (await salva()) onsegue?.();
  }
  const nenhum = $derived(!v?.length && !outro.trim());
</script>

<PorGuardar {sujo} guarda={salva} oque="os convênios" />
{#if v}
  <form class="pilha" bind:this={raiz} onsubmit={(e) => { e.preventDefault(); void segue(); }}>
    <div class="campo">
      <span class="rotulo" id="quais-atende">Toque nos que você atende</span>
      <div class="nomes" role="group" aria-labelledby="quais-atende">
        {#each sugestoes as n (n)}<button type="button" aria-pressed={Boolean(tem(n))} onclick={() => toca(n)}>{n}</button>{/each}
      </div>
      <div class="outro"><input class="entrada" maxlength="120" autocomplete="off" placeholder="Outro convênio" aria-label="Nome de outro convênio" bind:value={outro} onkeydown={(e) => { if (e.key === 'Enter' && outro.trim()) { e.preventDefault(); void poe(outro); } }} /><button type="button" class="bt" disabled={outro.trim().length < 2} onclick={() => poe(outro)}>Incluir</button></div>
    </div>
    {#if v.length}
      <ul>
        {#each v as x (x.nome)}
          {const torto = $derived({ enviar: leDias(x.enviar) === undefined, paga: leDias(x.paga) === undefined })}
          <li class="sobe" data-dele={x.nome}>
            <b>{x.nome}{#if !x.f}<button type="button" class="bt link" onclick={() => toca(x.nome)}>Tirar</button>{/if}</b>
            <div class="tres">
              <CampoReais rotulo="Pagam pela consulta" vazio={base ? noCampo(base) : 'o da clínica'} valor={x.preco} onmuda={(p) => (x.preco = p)} />
              <label class="campo"><span>Enviar a guia em até</span><span class="dias"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="não sei" aria-invalid={torto.enviar || undefined} bind:value={x.enviar} /><i>dias</i></span></label>
              <label class="campo"><span>Eles pagam em até</span><span class="dias"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="não sei" aria-invalid={torto.paga || undefined} bind:value={x.paga} /><i>dias</i></span></label>
            </div>
          </li>
        {/each}
      </ul>
      <p class="miudo">Só o nome é preciso agora. Preço dos outros serviços, senha e dados da guia ficam em Convênios, quando você quiser.</p>
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="linha quebra">
      {#if botoes}<button class="bt tinta" disabled={indo || nenhum || !sujo}>{#if indo}<span class="girando"></span>{/if}Guardar{v.filter((x) => !x.f).length ? ` ${lista(v.filter((x) => !x.f).map((x) => x.nome).slice(0, 2))}` : ''}</button>{:else}<button class="so-leitor" tabindex="-1" aria-hidden="true">Guardar</button>{/if}
      {#if nenhum && onsegue}<button type="button" class="bt" onclick={() => { onpronto?.({ convenios: [], particular: true }); if (botoes) onsegue?.(); }}>Só atendo particular</button>{/if}
    </div>
  </form>
{:else if erro}<p class="erro" role="alert">{erro} <button type="button" class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else}<Osso n={3} />{/if}

<style>
  form {
    gap: 18px;
  }
  .nomes {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }
  .nomes button {
    min-height: var(--alvo);
    padding: 0 13px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    transition: background 180ms var(--curva), border-color 180ms var(--curva);
  }
  .nomes button[aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
    font-weight: 600;
  }
  .outro {
    display: flex;
    gap: 8px;
    max-width: 380px;
    margin-top: 2px;
  }
  .outro .entrada {
    min-width: 0;
  }
  ul {
    display: grid;
    gap: 10px;
  }
  li {
    display: grid;
    gap: 10px;
    padding: 14px 16px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li > b {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 150px), 1fr));
    gap: 10px 14px;
  }
  .dias {
    position: relative;
  }
  .dias .entrada {
    width: 100%;
    padding-right: 46px;
  }
  .dias i {
    position: absolute;
    top: 50%;
    right: 13px;
    color: var(--tinta-2);
    font-size: 13px;
    font-style: normal;
    translate: 0 -50%;
    pointer-events: none;
  }
</style>
