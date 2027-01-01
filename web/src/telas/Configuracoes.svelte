<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Secretaria from '../acesso/Secretaria.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { cabe, dizAjuste } from '../config/ajustes';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import PopAjuste from '../config/PopAjuste.svelte';
  import PopFeriado from '../config/PopFeriado.svelte';
  import QuemAtende from '../config/QuemAtende.svelte';
  import Semana from '../config/Semana.svelte';
  import type { Ajuste, Horarios } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { parado } from '../nucleo/parado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, MESES } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';

  /** Como a clínica funciona: quando abre, quando fecha e o que o sistema faz sozinho. */
  let ajustes = $state.raw<Ajuste[] | null>(null);
  let h = $state.raw<Horarios | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'ajuste'; a: Ajuste; de: Origem } | { q: 'feriado'; de: Origem } | null>(null);
  const cuida = $derived(sessao.pode('GerenciarEquipe'));
  /** O horário de cada um é da equipe: sem o acesso dela, a parte não aparece. */
  const pessoas = $derived(sessao.pode('GerenciarUsuarios'));
  let atendem = $state<ReturnType<typeof QuemAtende>>();
  const configura = $derived(sessao.pode('ConfigurarModulos'));
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<{ itens: Ajuste[] }>('/ajustes'), sessao.pode('VerAgenda') ? le<Horarios>('/horarios') : null]);
      ajustes = a.itens;
      h = b;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  // A busca pede a janela direto.
  $effect(() => {
    if (h && cuida && rota.parametros.get('faz') === 'fechar') untrack(() => { rota.colhe('faz'); pop = { q: 'feriado', de: origemDe(null) }; });
  });

  const grupos = $derived((['Rotina', 'Receita', 'Dados'] as const).map((g) => ({ g, v: (ajustes ?? []).filter((a) => { const d = dizAjuste(a.chave, a.nome); return a.cumpre && d.grupo === g && cabe(d); }) })).filter((x) => x.v.length));
  const TITULO = { Rotina: 'Rotina', Receita: 'Receita no papel', Dados: 'Dados pessoais' };
  async function guarda(a: Ajuste, valor: string | number): Promise<void> {
    const antes = a.valor;
    const troca = (n: Ajuste): void => void (ajustes = ajustes!.map((x) => (x.chave === n.chave ? { ...x, ...n } : x)));
    try {
      const n = await pede<Ajuste>('PUT', `/ajustes/${a.chave}`, { valor, versao: a.versao });
      troca(n);
      if (a.chave === 'parado_min') void parado.le();
      const f = dizAjuste(a.chave, a.nome);
      avisos.mostra(`${f.nome}: ${f.valor(valor)}.`, () => void guarda({ ...a, ...n }, antes).catch((e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) await busca();
      throw e;
    }
  }
  const data = (d: string): string => `${Number(d.slice(8))} de ${MESES[Number(d.slice(5, 7)) - 1]}`;
  async function reabre(f: { dia: string; nome: string }): Promise<void> {
    try {
      await pede('DELETE', `/feriados/${f.dia}`);
      h = { ...h!, feriados: h!.feriados.filter((x) => x.dia !== f.dia) };
      avisos.mostra(`${data(f.dia)} está aberto de novo.`, () => void pede('PUT', `/feriados/${f.dia}`, { nome: f.nome, manter: true }).then(() => poe(f), (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const poe = (f: { dia: string; nome: string }): void => void (h = { ...h!, feriados: [...h!.feriados.filter((x) => x.dia !== f.dia), f].sort((a, b) => (a.dia < b.dia ? -1 : 1)) });
</script>

<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !ajustes && !erro}<Osso n={8} alto={48} />{/if}
  {#if h}
    <div class="duas">
      <Grupo titulo="Quando abre">
        <div class="semana"><Semana v={h.dias} pode={cuida} junto={{ cada_um: true }} onmudou={(n) => { h = { ...h!, dias: n.dias }; void atendem?.busca(); }} />
          {#if cuida && !pal.sozinho}<p class="miudo">Quem atende no horário da clínica muda junto, cada um com a sua pausa. Quem tem horário próprio fica como está.</p>{/if}</div>
      </Grupo>
      <Grupo titulo="Dias fechados">
        {#snippet acao()}{#if cuida}<button class="bt solto" onclick={(e) => (pop = { q: 'feriado', de: origemDe(e) })}>Fechar um dia</button>{/if}{/snippet}
        {#each h.feriados as f, i (f.dia)}
          <Item nome={f.nome} diz="{data(f.dia)}, {diaFalado(f.dia, sessao.hoje).split(',')[0]}" id={i ? undefined : 'feriados'}>{#if cuida}<button class="bt solto" aria-label="Abrir em {data(f.dia)}" onclick={() => reabre(f)}>Abrir</button>{/if}</Item>
        {:else}<Item id="feriados" nome="Nenhum daqui para a frente" diz="Num dia fechado, a agenda não aceita horário." />{/each}
      </Grupo>
    </div>
  {/if}
  {#if h && pessoas}<div class="atendem"><QuemAtende bind:this={atendem} clinica={h.dias} onmudou={busca} /></div>{/if}
  {#if pal.sozinho && configura && pessoas}<div class="atendem"><Secretaria /></div>{/if}
  <div class="resto">
    {#each grupos as x (x.g)}
      <Grupo titulo={TITULO[x.g]}>
        {#each x.v as a (a.chave)}{const f = $derived(dizAjuste(a.chave, a.nome))}
          <Item id={a.chave} nome={f.nome} diz={f.diz} onabre={configura ? (e) => (pop = { q: 'ajuste', a, de: origemDe(e) }) : undefined}><span class="agora">{f.valor(a.valor)}</span></Item>
        {/each}
      </Grupo>
    {/each}
  </div>
</div>

{#if pop?.q === 'ajuste'}{const a = $derived(pop.a)}{const f = $derived(dizAjuste(a.chave, a.nome))}<PopAjuste {a} titulo={f.nome} diz={f.valor} de={pop.de} onfecha={() => (pop = null)} onguarda={(v) => guarda(a, v)} />
{:else if pop}<PopFeriado tem={h!.feriados.map((f) => f.dia)} de={pop.de} onfecha={() => (pop = null)} onpronto={(f) => { poe(f); avisos.mostra(`${data(f.dia)} fechado na agenda.`, () => void reabre(f)); }} />{/if}

<style>
  .duas,
  .resto {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 330px;
    gap: 16px;
    align-items: start;
  }
  .resto {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 400px), 1fr));
    margin-top: 16px;
  }
  .atendem {
    margin-top: 16px;
  }
  .semana {
    padding: 14px 16px 10px;
  }
  .agora {
    font-weight: 600;
    white-space: nowrap;
  }
  @media (max-width: 1240px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
