<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Frase from '../config/Frase.svelte';
  import { AREAS, faladas } from '../config/frase';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import type { Regra, Regras } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { ehRotina, type Lido } from '../rotinas/regra';
  import Rotinas from '../rotinas/Rotinas.svelte';

  /** De um lado o que o relógio faz, as rotinas. Do outro o que a tela decide na hora, em ordem: vence a de cima. */
  let v = $state.raw<Regras | null>(null);
  let erro = $state('');
  let aberta = $state.raw<{ id: Id | 'nova'; de: Origem; lida?: Lido } | null>(null);
  let parte = $state<'rotinas' | 'tela'>('rotinas');
  const vendo = $derived(v?.rotinas ? parte : 'tela');
  let area = $state('');
  let indo = $state<string[]>([]);
  let leva = $state<Id | null>(null);
  let fixa = $state.raw<{ r: Regras['fixas'][number]; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      v = faladas(await le<Regras>('/regras'));
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  const areaDe = (r: Regra): string => v!.pecas.quando.find((q) => q.id === r.quando)?.area ?? '';
  /** Só a regra que o sistema cumpre. A que ainda não vale não se mostra como ligada. */
  const daTela = (r: Regra): boolean => r.cumpre && !ehRotina(r);
  const valem = $derived((v?.itens ?? []).filter(daTela));
  const vista = $derived(valem.filter((r) => !area || areaDe(r) === area));
  const n = (id: Id): number => valem.findIndex((r) => r.id === id) + 1;
  const tem = $derived(new Set(valem.map(areaDe)));
  async function vira(r: Regra, volta = false): Promise<void> {
    indo = [...indo, r.id];
    try {
      const novo = await pede<Regra>('PATCH', `/regras/${r.id}`, { versao: r.versao, ligada: !r.ligada });
      await busca();
      if (!volta) avisos.mostra(novo.ligada ? 'Regra ligada.' : 'Regra desligada.', () => void vira(novo, true));
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) await busca();
      avisos.ruim(recado(e));
    }
    indo = indo.filter((x) => x !== r.id);
  }
  async function ordena(ids: Id[], conta = true): Promise<void> {
    const antes = valem.map((r) => r.id);
    // As que não aparecem ficam no lugar em que estavam.
    const fila = [...ids];
    const todas = v!.itens.map((r) => (daTela(r) ? fila.shift()! : r.id));
    v = { ...v!, itens: todas.map((i) => v!.itens.find((r) => r.id === i)!) };
    try {
      await pede('PUT', '/regras/ordem', { ids: todas });
      if (conta) avisos.mostra('Ordem guardada.', () => void ordena(antes, false));
    } catch (e) {
      avisos.ruim(recado(e));
    }
    await busca();
  }
  function move(id: Id, para: number, conta = true): void {
    const ids = valem.map((r) => r.id).filter((x) => x !== id);
    ids.splice(para, 0, id);
    void ordena(ids, conta);
  }
  /** Separa o que acontece do que o sistema faz, para o olho achar a ação. */
  const separa = (r: { frase: string }): [string, string] => {
    const i = r.frase.indexOf(', ');
    return [r.frase.slice(0, i + 2), r.frase.slice(i + 2)];
  };
  const atual = $derived(v?.itens.find((r) => r.id === aberta?.id) ?? null);
</script>

<Faixa>
  {#if v?.rotinas}<Abas nome="O que ver" opcoes={[{ v: 'rotinas', t: 'Rotinas', n: v.itens.filter((r) => ehRotina(r) && r.ligada).length || undefined }, { v: 'tela', t: 'Na hora da decisão', n: valem.length }]} valor={vendo} onmuda={(x) => (parte = x)} naFaixa />
  {:else}<Abas nome="Assunto" opcoes={[{ v: '', t: 'Todas', n: v ? valem.length : undefined }, ...AREAS.filter((a) => tem.has(a.v))]} valor={area} onmuda={(x) => (area = x)} naFaixa />{/if}
  <span class="cresce"></span>
  {#if vendo === 'tela'}<button class="bt tinta" disabled={!v} onclick={(e) => (aberta = { id: 'nova', de: origemDe(e) })}>Regra nova</button>{/if}
</Faixa>
<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={8} />{/if}
  {:else if vendo === 'rotinas'}<Rotinas {v} cat={v.rotinas!} onmudou={busca} onregra={(lida, de) => (aberta = { id: 'nova', de, lida })} />
  {:else}
    {#if v.rotinas}<div class="linha quebra assunto" role="group" aria-label="Assunto">{#each [{ v: '', t: 'Todas' }, ...AREAS.filter((a) => tem.has(a.v))] as a (a.v)}<button class="pilula" aria-pressed={area === a.v} onclick={() => (area = a.v)}>{a.t}</button>{/each}</div>{/if}
    {#if vista.length}
      <Tabela nome="Regras escritas pela clínica" vez={v}>
        {#snippet alto()}<th class="ordem">Ordem</th><th>Regra</th><th class="larga">Situação</th><th class="acao">Ligada</th>{/snippet}
        {#snippet linhas()}
          {#each vista as r (r.id)}
            {const p = $derived(separa(r))}
            <tr data-id={r.id} class={['toca', { off: !r.ligada, leva: leva === r.id }]} onclick={naLinha((e) => (aberta = { id: r.id, de: origemDe(e) }))}
              ondragover={(e) => { if (leva) e.preventDefault(); }} ondrop={(e) => { e.preventDefault(); if (leva && leva !== r.id) move(leva, n(r.id) - 1); leva = null; }}>
              <td class="marca ordem"><button class="punho" draggable="true" aria-label="Regra {n(r.id)}. Arraste ou use as setas para mudar a ordem" ondragstart={(e) => { leva = r.id; e.dataTransfer?.setData('text/plain', r.id); }} ondragend={() => (leva = null)}
                onkeydown={(e) => { const d = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0; const para = n(r.id) - 1 + d; if (d && para >= 0 && para < valem.length) { e.preventDefault(); move(r.id, para); } }}>{n(r.id)}</button></td>
              <td class="um frase"><button onclick={(e) => (aberta = { id: r.id, de: origemDe(e) })}>{p[0]}<b>{p[1]}</b></button></td>
              <td class="larga">{#if r.vencida_por && r.ligada}<button class="bt solto briga" aria-label="A regra {n(r.vencida_por)} manda o contrário e vence. Pôr esta antes dela" onclick={() => move(r.id, n(r.vencida_por!) - 1)}>A {n(r.vencida_por)} vence. Pôr antes</button>{:else if !r.cumpre}<span class="apoio">Ainda sem efeito</span>{:else if r.ligada}<span class="apoio">Valendo</span>{:else}<span class="apoio">Desligada</span>{/if}</td>
              <td class="acao dois"><Chave nome={r.frase} on={r.ligada} espera={indo.includes(r.id)} onmuda={() => vira(r)} /></td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
      <p class="miudo pe">Quando duas mandam o contrário, vale a de cima. Arraste pelo número para mudar a ordem.</p>
    {:else}<Vazio titulo="Nenhuma regra aqui" texto="A primeira pode ser avisar {pal.sozinho ? 'você' : 'quem atende'} quando a espera passa de 20 minutos." />{/if}
    {#if !area}
      <div class="fixas"><Grupo titulo="Protegem o {pal.um}" sub="Sempre ligadas">{#each v.fixas as f (f.id)}<Item nome={f.frase.replace(/\.$/, '')} onabre={(e) => (fixa = { r: f, de: origemDe(e) })} />{/each}</Grupo></div>
    {/if}
  {/if}
</div>
{#if aberta && v && (aberta.id === 'nova' || atual)}
  <Pop capa="regra" titulo={atual ? `Regra ${n(atual.id)}` : 'Regra nova'} sub="Toque no que está sublinhado para mudar." de={aberta.de} tipo="centro" largura={500} onfecha={() => (aberta = null)}>
    {#snippet children()}{#key `${aberta!.id} ${atual?.versao}`}<Frase regra={atual} lida={aberta!.lida ?? null} pecas={v!.pecas} onvelha={busca} onpronto={(r) => { const de = aberta?.de; void busca().then(() => { parte = 'tela'; if (de) aberta = { id: r.id, de }; }); }} />{/key}{/snippet}
  </Pop>
{/if}
{#if fixa}<Pop titulo="Esta não desliga" de={fixa.de} largura={360} onfecha={() => (fixa = null)}>{#snippet children()}<p>{fixa!.r.frase}</p><p class="apoio porque">{fixa!.r.porque}</p>{/snippet}</Pop>{/if}

<style>
  .ordem {
    width: 64px;
  }
  td.ordem {
    padding: 0 0 0 6px;
  }
  .punho {
    min-width: var(--alvo);
    min-height: var(--alvo);
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-weight: 600;
    text-align: center;
    cursor: grab;
  }
  .punho:hover {
    background: var(--linha);
  }
  .leva {
    opacity: 0.5;
  }
  td.frase {
    white-space: normal;
  }
  .frase button {
    padding: 5px 0;
    line-height: 1.4;
    text-align: left;
  }
  .off .frase {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  .briga {
    margin-left: -13px;
    color: var(--atencao);
  }
  .acao :global(button) {
    margin-left: auto;
  }
  .assunto {
    margin-bottom: 14px;
  }
  .pe {
    margin: 12px 0 0;
  }
  .fixas {
    margin-top: 22px;
  }
  .porque {
    margin-top: 10px;
  }
</style>
