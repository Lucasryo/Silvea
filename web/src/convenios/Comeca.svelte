<script module lang="ts">
  import type { Centavos, Id } from '../nucleo/tipos';
  /** O que ficou guardado: os convênios que a clínica atende, com o que já se sabe de cada um. */
  export interface Pronto { convenios: { id: Id; nome: string; preco: Centavos | null; enviar_em: number | null; paga_em: number | null }[]; particular: boolean }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { pal } from '../areas/palavras.svelte';
  import { noCampo, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, semAcento } from '../nucleo/texto';
  import Osso from '../pecas/novas/Osso.svelte';
  import { aConsulta, CONHECIDOS, daPlanilha, leDias, maisPerto, pagaIgual, paraGravar, semResposta } from './comeca';
  import { opcoes } from './opcoes.svelte';
  import PorGuardar from './PorGuardar.svelte';
  import { corpoFicha } from './regra';
  import type { AVincular, Ficha } from './tipos';

  /**
   * O primeiro convênio, do começo: tocar em quem se atende, dizer quanto pagam pela consulta e os dois prazos. Só o nome é
   * preciso. Serve ao Primeiro dia e à tela de Convênios ainda vazia.
   */
  interface Props { onpronto?: (r: Pronto) => void; onsegue?: () => void; botoes?: boolean; /** Quem tem o catálogo aberto põe o preço no atendimento, e o serviço nasce dele. */ poepreco?: (valor: Centavos, acha: typeof aConsulta) => Promise<boolean> }
  const { onpronto, onsegue, botoes = true, poepreco }: Props = $props();
  interface Dele { nome: string; /** Já existe na clínica. */ f: Ficha | null; preco: Centavos | null; /** Paga o mesmo que o particular. */ mesmo: boolean; enviar: string; paga: string }
  let v = $state<Dele[] | null>(null);
  let citados = $state.raw<string[]>([]);
  /** O que as fichas dizem de convênio e ainda não se ligou a nenhum. */
  let soltos = $state.raw<AVincular[]>([]);
  /** "Unimed Curitiba" nas fichas, e a clínica marcou a Unimed: pode ser ela, e quem diz é gente. */
  const parecidos = $derived(soltos.flatMap((s) => {
    const dele = maisPerto(s.texto, (v ?? []).map((x) => x.nome));
    return dele ? [{ ...s, dele }] : [];
  }));
  let saoOsMesmos = $state<string[]>([]);
  /** Nenhum serviço tem preço ainda. O valor de um convênio é o do serviço, então a consulta precisa existir antes. */
  let semServico = $state(false);
  let particular = $state<Centavos | null>(null);
  const pedeParticular = $derived(semServico && Boolean(v?.some((x) => x.preco || x.mesmo)));
  let outro = $state('');
  let erro = $state('');
  let indo = $state(false);
  let raiz = $state<HTMLElement>();
  const texto = (n: number | null): string => (n === null ? '' : String(n));
  const deF = (f: Ficha): Dele => ({ nome: f.nome, f, preco: aConsulta(f.servicos)?.preco || null, mesmo: pagaIgual(aConsulta(f.servicos)), enviar: texto(f.enviar_em), paga: texto(f.paga_em) });
  const ficha = (id: Id): Promise<Ficha> => le<Ficha>(`/convenios/${id}`);
  async function busca(): Promise<void> {
    erro = '';
    try {
      await opcoes.busca();
      const l = (await Promise.all((opcoes.itens ?? []).slice(0, 20).map((o) => ficha(o.id)))).map(deF);
      semServico = l.length > 0 && l.every((x) => !x.f!.servicos.length);
      if (sessao.pode('ConfigurarFaturamento')) soltos = await le<{ itens?: AVincular[] }>('/convenios/a-vincular').then((r) => r.itens ?? []).catch(() => []);
      // Quem trouxe a planilha já disse de quais atende: vêm marcados, e um toque tira.
      if (!l.length && sessao.pode('ConfigurarFaturamento')) {
        semServico = await le<{ itens: unknown[] }>('/procedimentos').then((r) => r.itens.length === 0).catch(() => false);
        citados = daPlanilha(soltos.map((x) => x.texto));
        l.push(...citados.map((nome): Dele => ({ nome, f: null, preco: null, mesmo: false, enviar: '', paga: '' })));
      }
      v = l;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(busca);
  const consulta = uuid7();
  const igual = (a: string, b: string): boolean => semAcento(a).trim() === semAcento(b).trim();
  const tem = (n: string): Dele | undefined => v?.find((x) => igual(x.nome, n));
  const sugestoes = $derived(CONHECIDOS.filter((n) => !v?.some((x) => x.f && igual(x.nome, n))));
  const mudou = (x: Dele): boolean => !x.f || x.preco !== (aConsulta(x.f.servicos)?.preco || null) || x.mesmo !== pagaIgual(aConsulta(x.f.servicos)) || leDias(x.enviar) !== x.f.enviar_em || leDias(x.paga) !== x.f.paga_em;
  const sujo = $derived(Boolean(outro.trim()) || saoOsMesmos.length > 0 || Boolean(v?.some(mudou)));
  const ruim = (x: Dele): boolean => leDias(x.enviar) === undefined || leDias(x.paga) === undefined;
  /** De quem já se perguntou quanto paga: a pergunta vem uma vez, e guardar de novo segue sem o valor. */
  let perguntou = $state<string[]>([]);
  const calado = (x: Dele): boolean => (x.f ? semResposta(aConsulta(x.f.servicos), x.preco, x.mesmo) : !x.preco && !x.mesmo);
  /** A clínica já tem serviço com preço: aí dá para dizer quanto este paga. */
  const base = $derived(v?.find((x) => x.f)?.f ? aConsulta(v.find((x) => x.f)!.f!.servicos)?.tabela : undefined);

  async function poe(nome: string): Promise<void> {
    const n = nome.trim();
    if (n.length < 2 || !v) return;
    if (!tem(n)) v.push({ nome: n, f: null, preco: null, mesmo: false, enviar: '', paga: '' });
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
    if (!faz.length && !saoOsMesmos.length) return true;
    const pergunta = faz.filter((x) => calado(x) && !perguntou.includes(x.nome));
    if (pergunta.length) {
      perguntou = [...perguntou, ...pergunta.map((x) => x.nome)];
      erro = `Falta quanto ${lista(pergunta.map((x) => x.nome))} ${pergunta.length === 1 ? 'paga' : 'pagam'} pela consulta. Se ainda não sabe, toque de novo para guardar: a guia avisa que falta o valor.`;
      raiz?.querySelector<HTMLElement>(`[data-dele="${CSS.escape(pergunta[0]!.nome)}"] input`)?.focus();
      return false;
    }
    if (pedeParticular && particular === null) {
      erro = 'Diga também quanto a sua consulta custa sem convênio. Ponha 0 se não atende sem.';
      raiz?.querySelector<HTMLElement>('.semele input')?.focus();
      return false;
    }
    indo = true;
    erro = '';
    try {
      if (pedeParticular) {
        // Zero é "não atendo sem convênio", e não consulta de graça: o serviço existe para o convênio pagar, e o atendimento
        // da agenda continua sem preço.
        if (!poepreco || !particular) {
          const nome = poepreco ? (aConsulta((await le<{ tipos: { nome: string }[] }>('/agenda/catalogo')).tipos)?.nome ?? pal.Ato) : pal.Ato;
          await pede('PUT', `/procedimentos/${consulta}`, { versao: 0, nome, preco: particular }, { repete: true });
        }
        else if (!(await poepreco(particular, aConsulta))) return false;
        semServico = false;
        // A ficha que já estava aqui não conhece o serviço novo.
        for (const x of v) if (x.f) x.f = await ficha(x.f.id);
      }
      for (const x of faz) {
        // Cada passo que deu certo fica na linha: tentar de novo continua de onde parou.
        x.f ??= await ficha((await opcoes.cria(x.nome)).id);
        const enviar_em = leDias(x.enviar) ?? null, paga_em = leDias(x.paga) ?? null;
        if (enviar_em !== x.f.enviar_em || paga_em !== x.f.paga_em) x.f = await pede<Ficha>('PUT', `/convenios/${x.f.id}/ficha`, corpoFicha(x.f, { enviar_em, paga_em }));
        const c = aConsulta(x.f.servicos);
        const vale = paraGravar(x.preco, x.mesmo);
        if (c && vale !== (c.preco ?? (c.desde ? null : 0))) x.f = await pede<Ficha>('POST', `/convenios/${x.f.id}/precos`, { de: sessao.hoje, itens: [{ procedimento_id: c.procedimento_id, preco: vale }] });
      }
      for (const s of parecidos.filter((x) => saoOsMesmos.includes(x.texto))) {
        const convenio_id = v.find((x) => x.nome === s.dele)?.f?.id;
        // São até duas mil fichas por pedido.
        while (convenio_id && (await pede<{ faltam: number }>('POST', '/convenios/vincular', { texto: s.texto, convenio_id })).faltam > 0);
        soltos = soltos.filter((x) => x.texto !== s.texto);
        saoOsMesmos = saoOsMesmos.filter((t) => t !== s.texto);
      }
      onpronto?.({ convenios: v.flatMap((x) => (x.f ? [{ id: x.f.id, nome: x.f.nome, preco: aConsulta(x.f.servicos)?.preco || null, enviar_em: x.f.enviar_em, paga_em: x.f.paga_em }] : [])), particular: false });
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
      {#if citados.length}<small class="cita" role="status">A sua planilha cita {lista(citados)}. {citados.length === 1 ? 'Já veio marcado' : 'Já vieram marcados'}: toque para tirar.</small>{/if}
      <div class="outro"><input class="entrada" maxlength="120" autocomplete="off" placeholder="Outro convênio" aria-label="Nome de outro convênio" bind:value={outro} onkeydown={(e) => { if (e.key === 'Enter' && outro.trim()) { e.preventDefault(); void poe(outro); } }} /><button type="button" class="bt" disabled={outro.trim().length < 2} onclick={() => poe(outro)}>Incluir</button></div>
    </div>
    {#if v.length}
      <ul>
        {#each v as x (x.nome)}
          {const torto = $derived({ enviar: leDias(x.enviar) === undefined, paga: leDias(x.paga) === undefined })}
          <li class="sobe" data-dele={x.nome}>
            <b>{x.nome}{#if !x.f}<button type="button" class="bt link" onclick={() => toca(x.nome)}>Tirar</button>{/if}</b>
            <div class="tres">
              <CampoReais rotulo="Pagam pela consulta" vazio={x.mesmo && base ? noCampo(base) : 'não sei'} valor={x.preco} onmuda={(p) => { x.preco = p; if (p) x.mesmo = false; }} />
              <label class="campo"><span>Enviar a guia em até</span><span class="dias"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="não sei" aria-invalid={torto.enviar || undefined} bind:value={x.enviar} /><i>dias</i></span></label>
              <label class="campo"><span>Eles pagam em até</span><span class="dias"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="não sei" aria-invalid={torto.paga || undefined} bind:value={x.paga} /><i>dias</i></span></label>
            </div>
            {#if !x.preco}<label class="mesmo"><input type="checkbox" bind:checked={x.mesmo} /><span>Paga o mesmo que o particular{#if base}, {reais(base)}{/if}</span></label>{/if}
          </li>
        {/each}
      </ul>
      {#if parecidos.length}<div class="campo surge" role="group" aria-label="Nomes parecidos nas fichas">{#each parecidos as s (s.texto)}<label class="mesmo"><input type="checkbox" value={s.texto} bind:group={saoOsMesmos} /><span>{s.fichas === 1 ? '1 ficha diz' : `${s.fichas.toLocaleString('pt-BR')} fichas dizem`} “{s.texto}”. É o mesmo que {s.dele}</span></label>{/each}</div>{/if}
      {#if pedeParticular}<div class="semele surge"><CampoReais rotulo="Quanto a sua {pal.ato} custa sem convênio" vazio="0 se não atende sem" valor={particular} onmuda={(p) => (particular = p)} /></div>{/if}
      <p class="miudo">Sem o valor da consulta, a guia avisa o que falta e nada sai pelo preço do particular. Preço dos outros serviços, senha e dados da guia ficam em Convênios, quando você quiser.</p>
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
  .semele {
    max-width: 300px;
  }
  .cita {
    color: var(--tinta-2);
  }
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
  .mesmo {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    color: var(--tinta-2);
    font-size: 13px;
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
